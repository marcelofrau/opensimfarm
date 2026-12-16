use crate::SimWorld;
use bevy::camera::{CameraProjection, ScalingMode};
use bevy::input::mouse::{AccumulatedMouseMotion, MouseWheel};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use sf3k_sim::CellCoord;

pub const ELEVATION_RAD: f32 = std::f32::consts::FRAC_PI_6;
pub const ZOOM_STEPS: [f32; 9] = [0.10, 0.25, 0.5, 0.75, 1.0, 1.5, 2.25, 3.375, 6.0];
pub const BASE_VIEWPORT_HEIGHT: f32 = 24.0;

#[derive(Debug, Clone, PartialEq, Resource)]
pub struct IsoCamera {
    /// Focus point on the ground plane, stored as (world x, world z).
    pub target: Vec2,
    pub yaw_steps: i32,
    displayed_steps: f32,
    orbiting: bool,
    pub zoom_index: usize,
    pub zoom: f32,
}

impl Default for IsoCamera {
    fn default() -> Self {
        Self {
            target: Vec2::new(47.5, 47.5),
            yaw_steps: 0,
            displayed_steps: 0.0,
            orbiting: false,
            zoom_index: 4,
            zoom: 1.0,
        }
    }
}

impl IsoCamera {
    pub fn viewport_height(&self) -> f32 {
        BASE_VIEWPORT_HEIGHT / self.zoom
    }

    pub fn yaw_radians(&self) -> f32 {
        std::f32::consts::FRAC_PI_4 + self.displayed_steps * std::f32::consts::FRAC_PI_2
    }

    pub fn set_orbiting(&mut self, active: bool) {
        if self.orbiting && !active {
            // Smoothly settle onto the nearest clean 90-degree isometric heading when orbit stops.
            self.yaw_steps = self.displayed_steps.round() as i32;
        }
        self.orbiting = active;
    }

    pub fn orbit_step(&mut self, delta_steps: f32) {
        self.orbiting = true;
        self.displayed_steps = (self.displayed_steps + delta_steps).rem_euclid(4.0);
    }

    fn ground_delta(&self, screen: Vec2) -> Vec2 {
        let (sin, cos) = self.yaw_radians().sin_cos();
        let depth = screen.y / ELEVATION_RAD.sin();
        Vec2::new(screen.x * cos + depth * sin, -screen.x * sin + depth * cos)
    }

    fn pan(&mut self, screen: Vec2, map_size: Vec2) {
        // Keep the focus on the map even at maximum zoom and during rotation.
        self.target = (self.target + self.ground_delta(screen))
            .clamp(Vec2::ZERO, (map_size - Vec2::ONE).max(Vec2::ZERO));
    }

    fn animate(&mut self, dt: f32) {
        let blend = 1.0 - (-16.0 * dt).exp();
        if !self.orbiting {
            self.displayed_steps += (self.yaw_steps as f32 - self.displayed_steps) * blend;
            if (self.displayed_steps - self.yaw_steps as f32).abs() < 0.001 {
                self.displayed_steps = self.yaw_steps.rem_euclid(4) as f32;
                self.yaw_steps = self.yaw_steps.rem_euclid(4);
            }
        }
        let zoom = ZOOM_STEPS[self.zoom_index];
        self.zoom += (zoom - self.zoom) * blend;
        if (self.zoom - zoom).abs() < 0.0001 {
            self.zoom = zoom;
        }
    }

    pub fn transform(&self) -> Transform {
        let yaw = self.yaw_radians();
        let elevation = ELEVATION_RAD;
        let target = Vec3::new(self.target.x, 0.0, self.target.y);
        let offset = Vec3::new(
            yaw.sin() * elevation.cos(),
            elevation.sin(),
            yaw.cos() * elevation.cos(),
        ) * 80.0;
        let mut transform = Transform::from_translation(target + offset);
        transform.look_at(target, Dir3::Y);
        transform
    }

    /// Projects a ground cell to viewport pixels. Screen Y grows downward.
    pub fn cell_to_screen(&self, cell: CellCoord, viewport: Vec2) -> Vec2 {
        let scale = viewport.y / self.viewport_height();
        let dx = cell.x as f32 - self.target.x;
        let dz = cell.y as f32 - self.target.y;
        let yaw = self.yaw_radians();
        let sin_e = ELEVATION_RAD.sin();
        let screen_x = dx * yaw.cos() - dz * yaw.sin();
        let screen_y = (dx * yaw.sin() + dz * yaw.cos()) * sin_e;
        viewport * 0.5 + Vec2::new(screen_x, screen_y) * scale
    }

    /// Inverse of `cell_to_screen`, snapped to the nearest grid cell.
    pub fn screen_to_cell(
        &self,
        pixel: Vec2,
        viewport: Vec2,
        grid_width: u32,
        grid_height: u32,
    ) -> Option<CellCoord> {
        if viewport.x <= 0.0 || viewport.y <= 0.0 {
            return None;
        }
        let scale = viewport.y / self.viewport_height();
        let position = (self.target + self.ground_delta((pixel - viewport * 0.5) / scale)).round();
        let x = position.x;
        let z = position.y;
        if x < 0.0 || z < 0.0 {
            return None;
        }
        let cell = CellCoord::new(x as u32, z as u32);
        if cell.x < grid_width && cell.y < grid_height {
            Some(cell)
        } else {
            None
        }
    }
}

pub fn setup_camera(mut commands: Commands, mut camera: ResMut<IsoCamera>, world: Res<SimWorld>) {
    let size = Vec2::new(world.0.grid.width() as f32, world.0.grid.height() as f32);
    camera.target = (size - Vec2::ONE) * 0.5;
    let clip_distance = (80.0 + size.length() * 0.5).max(200.0);
    commands.spawn((
        Camera3d::default(),
        camera.transform(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: BASE_VIEWPORT_HEIGHT,
            },
            scale: 1.0 / camera.zoom,
            near: -clip_distance,
            far: clip_distance,
            ..OrthographicProjection::default_3d()
        }),
    ));
}

#[allow(clippy::too_many_arguments)]
pub fn update_camera(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut wheel: MessageReader<MouseWheel>,
    windows: Query<&Window, With<PrimaryWindow>>,
    time: Res<Time>,
    world: Res<SimWorld>,
    mut rig: ResMut<IsoCamera>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<Camera3d>>,
) {
    if keys.just_pressed(KeyCode::KeyQ) {
        rig.set_orbiting(false);
        rig.yaw_steps -= 1;
    }
    if keys.just_pressed(KeyCode::KeyE) {
        rig.set_orbiting(false);
        rig.yaw_steps += 1;
    }
    for scroll in wheel.read() {
        if scroll.y > 0.0 {
            rig.zoom_index = (rig.zoom_index + 1).min(ZOOM_STEPS.len() - 1);
        } else if scroll.y < 0.0 {
            rig.zoom_index = rig.zoom_index.saturating_sub(1);
        }
    }
    let viewport = windows
        .iter()
        .next()
        .map(|window| Vec2::new(window.width(), window.height()))
        .unwrap_or(Vec2::new(1280.0, 720.0));
    let dt = time.delta_secs();
    rig.animate(dt);
    let direction = Vec2::new(
        u8::from(keys.pressed(KeyCode::KeyD)) as f32 - u8::from(keys.pressed(KeyCode::KeyA)) as f32,
        u8::from(keys.pressed(KeyCode::KeyS)) as f32 - u8::from(keys.pressed(KeyCode::KeyW)) as f32,
    );
    let mut pan = direction.normalize_or_zero() * (14.0 * dt / rig.zoom);
    if mouse.pressed(MouseButton::Middle) {
        pan -= motion.delta * (rig.viewport_height() / viewport.y.max(1.0));
    }
    rig.pan(
        pan,
        Vec2::new(world.0.grid.width() as f32, world.0.grid.height() as f32),
    );
    let transform = rig.transform();
    let scale = 1.0 / rig.zoom;
    for (mut camera_transform, mut projection) in cameras.iter_mut() {
        *camera_transform = transform;
        let Projection::Orthographic(ref mut orthographic) = *projection else {
            continue;
        };
        orthographic.scale = scale;
        orthographic.update(viewport.x, viewport.y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expanded_map_fits_overview_and_picks_all_four_corners() {
        let size = sf3k_sim::DEFAULT_MAP_SIZE;
        let mut camera = IsoCamera {
            target: Vec2::splat((size - 1) as f32 * 0.5),
            zoom: ZOOM_STEPS[0],
            ..default()
        };
        for yaw in [0.0, 0.5, 1.0, 2.0, 3.0] {
            camera.displayed_steps = yaw;
            for viewport in [Vec2::new(800.0, 600.0), Vec2::new(1280.0, 720.0)] {
                for (x, y) in [(0, 0), (size - 1, 0), (0, size - 1), (size - 1, size - 1)] {
                    let cell = CellCoord::new(x, y);
                    let pixel = camera.cell_to_screen(cell, viewport);
                    assert!(pixel.cmpgt(Vec2::ZERO).all() && pixel.cmplt(viewport).all());
                    assert_eq!(
                        camera.screen_to_cell(pixel, viewport, size, size),
                        Some(cell)
                    );
                }
            }
        }
    }

    #[test]
    fn center_pixel_picks_focus_cell() {
        let camera = IsoCamera::default();
        let viewport = Vec2::new(1280.0, 720.0);
        assert_eq!(
            camera.screen_to_cell(viewport * 0.5, viewport, 96, 96),
            Some(CellCoord::new(48, 48))
        );
    }

    #[test]
    fn round_trip_holds_across_zoom_rotation_and_aspect() {
        for (zoom_index, zoom) in ZOOM_STEPS.iter().enumerate() {
            for yaw_steps in -1..=2 {
                for viewport in [
                    Vec2::new(1280.0, 720.0),
                    Vec2::new(800.0, 600.0),
                    Vec2::new(2560.0, 1080.0),
                ] {
                    let camera = IsoCamera {
                        zoom_index,
                        zoom: *zoom,
                        yaw_steps,
                        displayed_steps: yaw_steps as f32,
                        ..Default::default()
                    };
                    let cell = CellCoord::new(32, 61);
                    let pixel = camera.cell_to_screen(cell, viewport);
                    assert_eq!(
                        camera.screen_to_cell(pixel, viewport, 96, 96),
                        Some(cell),
                        "zoom={zoom_index} yaw={yaw_steps} viewport={viewport}"
                    );
                }
            }
        }
    }

    #[test]
    fn picks_pixel_projected_by_render_camera_transform() {
        let viewport = Vec2::new(1024.0, 768.0);
        let cell = CellCoord::new(46, 45);
        for displayed_steps in [0.0, 0.25, 0.5, 1.0, 2.0, 2.75, 3.0] {
            let rig = IsoCamera {
                displayed_steps,
                ..Default::default()
            };
            let transform = rig.transform();
            let position = Vec3::new(cell.x as f32, 0.0, cell.y as f32);
            let view = transform.rotation.inverse() * (position - transform.translation);
            let pixel =
                viewport * 0.5 + Vec2::new(view.x, -view.y) * viewport.y / rig.viewport_height();
            assert_eq!(rig.screen_to_cell(pixel, viewport, 96, 96), Some(cell));
        }
    }

    #[test]
    fn rotation_interpolates_and_pan_tracks_the_screen_axes() {
        let mut rig = IsoCamera {
            yaw_steps: -1,
            ..default()
        };
        let original = rig.yaw_radians();
        rig.animate(1.0 / 60.0);
        assert!(rig.yaw_radians() < original);
        assert!(rig.displayed_steps > -1.0);
        let viewport = Vec2::new(800.0, 600.0);
        let cell = CellCoord::new(48, 48);
        let before = rig.cell_to_screen(cell, viewport);
        rig.pan(Vec2::new(1.0, -1.0), Vec2::splat(96.0));
        let moved = rig.cell_to_screen(cell, viewport) - before;
        assert!((moved - Vec2::new(-25.0, 25.0)).length() < 0.01);
        rig.pan(Vec2::splat(10_000.0), Vec2::splat(96.0));
        assert!(rig.target.cmpge(Vec2::ZERO).all() && rig.target.cmple(Vec2::splat(95.0)).all());
    }

    #[test]
    fn outside_grid_is_rejected() {
        let camera = IsoCamera::default();
        let viewport = Vec2::new(1280.0, 720.0);
        assert_eq!(
            camera.screen_to_cell(Vec2::new(-5000.0, -5000.0), viewport, 96, 96),
            None
        );
    }

    #[test]
    fn elevation_gives_two_to_one_diamond() {
        let ratio = ELEVATION_RAD.sin().recip();
        assert!((ratio - 2.0).abs() < 0.001, "ratio {ratio}");
    }

    #[test]
    fn auto_orbit_advances_smoothly_without_fighting_snap_animation() {
        let mut rig = IsoCamera::default();
        let mut prev = rig.yaw_radians();
        for _ in 0..30 {
            rig.orbit_step(0.01);
            rig.animate(1.0 / 60.0);
            let now = rig.yaw_radians();
            assert!(
                now > prev,
                "orbit jittered backward: prev={prev} now={now}"
            );
            prev = now;
        }
        rig.set_orbiting(false);
        for _ in 0..120 {
            rig.animate(1.0 / 60.0);
        }
        assert!((rig.displayed_steps - rig.yaw_steps as f32).abs() < 0.002);
    }
}
