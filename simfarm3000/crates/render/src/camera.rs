use bevy::camera::{CameraProjection, ScalingMode};
use bevy::input::mouse::{AccumulatedMouseMotion, MouseWheel};
use bevy::prelude::*;
use sf3k_sim::CellCoord;

pub const ELEVATION_RAD: f32 = std::f32::consts::FRAC_PI_6;
pub const ZOOM_STEPS: [f32; 4] = [1.0, 1.5, 2.25, 3.375];
pub const BASE_VIEWPORT_HEIGHT: f32 = 24.0;

#[derive(Debug, Clone, PartialEq, Resource)]
pub struct IsoCamera {
    /// Focus point on the ground plane, stored as (world x, world z).
    pub target: Vec2,
    pub yaw_steps: i32,
    pub zoom_index: usize,
    pub zoom: f32,
}

impl Default for IsoCamera {
    fn default() -> Self {
        Self {
            target: Vec2::new(47.5, 47.5),
            yaw_steps: 0,
            zoom_index: 0,
            zoom: ZOOM_STEPS[0],
        }
    }
}

impl IsoCamera {
    pub fn viewport_height(&self) -> f32 {
        BASE_VIEWPORT_HEIGHT / self.zoom
    }

    pub fn yaw_radians(&self) -> f32 {
        std::f32::consts::FRAC_PI_4 + self.yaw_steps as f32 * std::f32::consts::FRAC_PI_2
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
        let screen_y = -(dx * yaw.sin() * sin_e + dz * yaw.cos() * sin_e);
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
        let screen_x = (pixel.x - viewport.x * 0.5) / scale;
        let screen_y = (pixel.y - viewport.y * 0.5) / scale;

        let yaw = self.yaw_radians();
        let sin_e = ELEVATION_RAD.sin();
        let determinant = -sin_e;
        if determinant.abs() < f32::EPSILON {
            return None;
        }
        let dx = (screen_x * (-yaw.cos() * sin_e) - (-yaw.sin()) * screen_y) / determinant;
        let dz = (yaw.cos() * screen_y - (-yaw.sin() * sin_e) * screen_x) / determinant;

        let x = (self.target.x + dx).round();
        let z = (self.target.y + dz).round();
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

pub fn setup_camera(mut commands: Commands, camera: Res<IsoCamera>) {
    commands.spawn((
        Camera3d::default(),
        camera.transform(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: BASE_VIEWPORT_HEIGHT,
            },
            scale: 1.0 / camera.zoom,
            near: -200.0,
            far: 200.0,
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
    windows: Query<&Window>,
    time: Res<Time>,
    mut rig: ResMut<IsoCamera>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<Camera3d>>,
) {
    let speed = 14.0 / rig.zoom;
    if keys.pressed(KeyCode::KeyW) {
        rig.target.y -= speed * time.delta_secs();
    }
    if keys.pressed(KeyCode::KeyS) {
        rig.target.y += speed * time.delta_secs();
    }
    if keys.pressed(KeyCode::KeyA) {
        rig.target.x -= speed * time.delta_secs();
    }
    if keys.pressed(KeyCode::KeyD) {
        rig.target.x += speed * time.delta_secs();
    }
    if mouse.pressed(MouseButton::Middle) {
        rig.target.x -= motion.delta.x * 0.02 / rig.zoom;
        rig.target.y -= motion.delta.y * 0.02 / rig.zoom;
    }
    if keys.just_pressed(KeyCode::KeyQ) {
        rig.yaw_steps -= 1;
    }
    if keys.just_pressed(KeyCode::KeyE) {
        rig.yaw_steps += 1;
    }
    for scroll in wheel.read() {
        if scroll.y > 0.0 {
            rig.zoom_index = (rig.zoom_index + 1).min(ZOOM_STEPS.len() - 1);
        } else if scroll.y < 0.0 {
            rig.zoom_index = rig.zoom_index.saturating_sub(1);
        }
    }
    let target_zoom = ZOOM_STEPS[rig.zoom_index];
    rig.zoom += (target_zoom - rig.zoom) * (time.delta_secs() * 10.0).min(1.0);

    let viewport = windows
        .iter()
        .next()
        .map(|window| Vec2::new(window.width(), window.height()))
        .unwrap_or(Vec2::new(1280.0, 720.0));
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
    fn outside_grid_is_rejected() {
        let camera = IsoCamera::default();
        let viewport = Vec2::new(1280.0, 720.0);
        assert_eq!(camera.screen_to_cell(Vec2::new(-5000.0, -5000.0), viewport, 96, 96), None);
    }

    #[test]
    fn elevation_gives_two_to_one_diamond() {
        let ratio = ELEVATION_RAD.sin().recip();
        assert!((ratio - 2.0).abs() < 0.001, "ratio {ratio}");
    }
}
