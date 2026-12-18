use crate::{IsoCamera, SimWorld};
use bevy::prelude::*;
use sf3k_sim::Season;

pub const TRANSITION_SECONDS: f32 = 3.8;
pub const SPEED_MULTIPLIERS: [u32; 5] = [1, 2, 5, 20, 60];

/// Optional visual season preview override (`None` = follows `SimWorld::season()`).
/// Press `]` for next season, `[` for previous, `\` for Auto (simulation calendar), or `F5` to cycle.
#[derive(Debug, Default, Resource, PartialEq, Eq)]
pub struct SeasonPreview(pub Option<Season>);

impl SeasonPreview {
    pub fn effective(&self, sim_season: Season) -> Season {
        self.0.unwrap_or(sim_season)
    }

    pub fn advance(&mut self, sim_season: Season) {
        self.0 = Some(self.effective(sim_season).next());
    }

    pub fn retreat(&mut self, sim_season: Season) {
        let prev = match self.effective(sim_season) {
            Season::Winter => Season::Autumn,
            Season::Spring => Season::Winter,
            Season::Summer => Season::Spring,
            Season::Autumn => Season::Summer,
        };
        self.0 = Some(prev);
    }

    pub fn cycle(&mut self) {
        self.0 = match self.0 {
            None => Some(Season::Spring),
            Some(Season::Spring) => Some(Season::Summer),
            Some(Season::Summer) => Some(Season::Autumn),
            Some(Season::Autumn) => Some(Season::Winter),
            Some(Season::Winter) => None,
        };
    }
}

/// Interactive debug controls for inspecting seasons, lighting, camera orbit, and sim time.
#[derive(Debug, Clone, Resource)]
pub struct DebugMode {
    pub enabled: bool,
    pub speed_index: usize,
    pub auto_orbit: bool,
    pub sun_yaw_deg: f32,
    displayed_sun_yaw_deg: f32,
}

impl Default for DebugMode {
    fn default() -> Self {
        Self {
            enabled: false,
            speed_index: 0,
            auto_orbit: false,
            sun_yaw_deg: 0.0,
            displayed_sun_yaw_deg: 0.0,
        }
    }
}

impl DebugMode {
    pub fn speed_multiplier(&self) -> u32 {
        SPEED_MULTIPLIERS[self.speed_index.min(SPEED_MULTIPLIERS.len() - 1)]
    }
}

/// Live cross-fade state shared by `seasons.rs` and `season_fx.rs`.
#[derive(Debug, Clone, Resource)]
pub struct SeasonBlend {
    pub from: Season,
    pub to: Season,
    /// Linear transition progress `0.0..=1.0`.
    pub progress: f32,
}

impl Default for SeasonBlend {
    fn default() -> Self {
        Self {
            from: Season::Winter,
            to: Season::Winter,
            progress: 1.0,
        }
    }
}

impl SeasonBlend {
    /// Quintic smootherstep for gentle whisper-soft seasonal beginnings and endings.
    pub fn smooth(&self) -> f32 {
        let t = self.progress.clamp(0.0, 1.0);
        t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
    }

    /// Smooth `0.0..=1.0` presence weight of `season` during cross-fades.
    pub fn weight(&self, season: Season) -> f32 {
        if self.from == self.to {
            if self.to == season { 1.0 } else { 0.0 }
        } else {
            let t = self.smooth();
            if self.to == season {
                t
            } else if self.from == season {
                1.0 - t
            } else {
                0.0
            }
        }
    }
}

#[derive(Component)]
pub(crate) struct MeadowCrossfade;

/// Marks leafy canopies of deciduous trees that shed their leaves via organic granular
/// alpha-mask dissolution in Winter, revealing their sculpted bare winter branches underneath.
#[derive(Component)]
pub(crate) struct WinterLeafCanopy(pub usize);

type SunQuery<'w, 's> = Query<
    'w,
    's,
    (&'static mut DirectionalLight, &'static mut Transform),
    Without<WinterLeafCanopy>,
>;
type LeafCanopyQuery<'w, 's> = Query<
    'w,
    's,
    (&'static WinterLeafCanopy, &'static mut Visibility),
    (Without<MeadowCrossfade>, Without<DirectionalLight>),
>;

#[derive(Resource)]
pub(crate) struct SeasonalPalette {
    pub meadow_material: Handle<StandardMaterial>,
    pub meadow_overlay_material: Handle<StandardMaterial>,
    pub meadow_green: Option<Handle<Image>>,
    pub meadow_autumn: Option<Handle<Image>>,
    pub meadow_winter: Option<Handle<Image>>,
    pub deciduous_trees: [Handle<StandardMaterial>; 6],
    pub shedding_deciduous_trees: [Handle<StandardMaterial>; 6],
    pub conifer_trees: [Handle<StandardMaterial>; 2],
    pub trunk_material: Handle<StandardMaterial>,
    pub leaf_sprig_material: Handle<StandardMaterial>,
    pub grass_material: Handle<StandardMaterial>,
    pub farmyard_lawn: Handle<StandardMaterial>,
    pub farmyard_lawn_overlay: Handle<StandardMaterial>,
    pub bare_soil_material: Option<Handle<StandardMaterial>>,
    pub water_material: Handle<StandardMaterial>,
    pub snow_roof_material: Handle<StandardMaterial>,
    pub initialized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SeasonStyle {
    pub meadow_tint: Color,
    pub deciduous_tints: [Color; 6],
    pub conifer_tints: [Color; 2],
    pub trunk_tint: Color,
    pub grass_tint: Color,
    pub lawn_tint: Color,
    pub water_tint: Color,
    pub sun_color: Color,
    pub sun_illuminance: f32,
    pub ambient_color: Color,
    pub ambient_brightness: f32,
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let la = a.to_linear();
    let lb = b.to_linear();
    Color::LinearRgba(LinearRgba::new(
        la.red + (lb.red - la.red) * t,
        la.green + (lb.green - la.green) * t,
        la.blue + (lb.blue - la.blue) * t,
        la.alpha + (lb.alpha - la.alpha) * t,
    ))
}

fn lerp_style(a: SeasonStyle, b: SeasonStyle, t: f32) -> SeasonStyle {
    SeasonStyle {
        meadow_tint: lerp_color(a.meadow_tint, b.meadow_tint, t),
        deciduous_tints: std::array::from_fn(|i| {
            lerp_color(a.deciduous_tints[i], b.deciduous_tints[i], t)
        }),
        conifer_tints: std::array::from_fn(|i| {
            lerp_color(a.conifer_tints[i], b.conifer_tints[i], t)
        }),
        trunk_tint: lerp_color(a.trunk_tint, b.trunk_tint, t),
        grass_tint: lerp_color(a.grass_tint, b.grass_tint, t),
        lawn_tint: lerp_color(a.lawn_tint, b.lawn_tint, t),
        water_tint: lerp_color(a.water_tint, b.water_tint, t),
        sun_color: lerp_color(a.sun_color, b.sun_color, t),
        sun_illuminance: a.sun_illuminance + (b.sun_illuminance - a.sun_illuminance) * t,
        ambient_color: lerp_color(a.ambient_color, b.ambient_color, t),
        ambient_brightness: a.ambient_brightness + (b.ambient_brightness - a.ambient_brightness) * t,
    }
}

fn lin(r: f32, g: f32, b: f32) -> Color {
    Color::LinearRgba(LinearRgba::new(r, g, b, 1.0))
}

pub(crate) fn style_for(season: Season) -> SeasonStyle {
    match season {
        // Spring: fresh tender greens + blooming Ipê-Roxo/Cherry Pink, Ipê-Amarelo Gold & Flamboyant Scarlet!
        Season::Spring => SeasonStyle {
            meadow_tint: Color::srgb(1.02, 1.09, 0.92),
            deciduous_tints: [
                Color::srgb(1.06, 1.15, 0.88), // fresh spring lime-green
                Color::srgb(0.96, 1.12, 0.90), // crisp spring green
                Color::srgb(1.10, 1.16, 0.84), // sunlit young leaves
                lin(3.45, 0.78, 3.35),         // Ipê-Roxo / Sakura blossom pink-magenta!
                lin(3.55, 1.72, 0.25),         // Ipê-Amarelo brilliant golden-yellow blossoms!
                lin(3.85, 0.68, 0.24),         // Flamboyant fiery vermilion-scarlet blossoms!
            ],
            conifer_tints: [
                Color::srgb(0.96, 1.06, 0.94),
                Color::srgb(1.02, 1.08, 0.96),
            ],
            trunk_tint: Color::WHITE,
            grass_tint: Color::srgb(1.04, 1.14, 0.92),
            lawn_tint: Color::srgb(0.96, 1.08, 0.88),
            water_tint: Color::srgb(0.98, 1.04, 1.04),
            sun_color: Color::srgb(1.00, 0.99, 0.93),
            sun_illuminance: 10_800.0,
            ambient_color: Color::srgb(0.86, 0.94, 1.00),
            ambient_brightness: 1720.0,
        },
        // Summer: LUSH, DEEP, VIVID GREEN everywhere!
        Season::Summer => SeasonStyle {
            meadow_tint: Color::srgb(0.90, 1.12, 0.84),
            deciduous_tints: [
                lin(0.76, 1.32, 0.62), // deep vibrant emerald
                lin(0.68, 1.24, 0.68), // rich forest green
                lin(0.86, 1.36, 0.56), // sunlit lush summer green
                lin(0.72, 1.28, 0.64), // full summer leaf green (Ipê)
                lin(0.82, 1.30, 0.60), // warm bright green (Ipê)
                lin(0.70, 1.34, 0.54), // deep lush parasol green (Flamboyant)
            ],
            conifer_tints: [
                lin(0.74, 1.22, 0.68), // rich deep pine / Araucária green
                lin(0.82, 1.26, 0.72), // lush sunlit conifer green
            ],
            trunk_tint: Color::WHITE,
            grass_tint: Color::srgb(0.88, 1.18, 0.80),
            lawn_tint: Color::srgb(0.86, 1.12, 0.80),
            water_tint: Color::srgb(0.96, 1.04, 1.02),
            sun_color: Color::srgb(1.00, 0.96, 0.87),
            sun_illuminance: 11_400.0,
            ambient_color: Color::srgb(0.88, 0.94, 1.00),
            ambient_brightness: 1770.0,
        },
        // Autumn: vibrant tapestry of Golden Yellow, Crimson Red, Burnt Orange, Ruby & Amber + Green Pines/Araucárias!
        Season::Autumn => SeasonStyle {
            meadow_tint: Color::srgb(1.04, 1.00, 0.94),
            deciduous_tints: [
                lin(3.25, 1.38, 0.16), // bright sunny golden yellow!
                lin(3.45, 0.36, 0.38), // vibrant crimson-scarlet red!
                lin(3.40, 0.74, 0.14), // glowing pumpkin / burnt orange!
                lin(2.75, 0.42, 0.58), // deep ruby / burgundy red!
                lin(3.10, 1.08, 0.22), // warm honey-amber bronze!
                lin(3.55, 0.52, 0.20), // fiery autumn scarlet-copper (Flamboyant)
            ],
            conifer_tints: [
                Color::srgb(0.84, 0.98, 0.82), // deep evergreen contrast
                Color::srgb(0.92, 1.02, 0.86),
            ],
            trunk_tint: Color::srgb(1.02, 0.96, 0.90),
            grass_tint: Color::srgb(1.26, 0.94, 0.54),
            lawn_tint: Color::srgb(1.04, 0.98, 0.90),
            water_tint: Color::srgb(0.86, 0.92, 0.98),
            sun_color: Color::srgb(1.00, 0.88, 0.72),
            sun_illuminance: 9_900.0,
            ambient_color: Color::srgb(0.94, 0.88, 0.84),
            ambient_brightness: 1610.0,
        },
        // Winter: shedding trees expose bare branches while remaining trees & snowy pines/Araucárias turn crisp snow-white!
        Season::Winter => SeasonStyle {
            meadow_tint: Color::WHITE,
            deciduous_tints: [
                lin(2.85, 1.65, 4.25), // crisp snow-frosted white crown
                lin(2.75, 1.60, 4.10), // cool pale winter frost
                lin(2.90, 1.68, 4.30), // bright snowy white crown
                lin(2.80, 1.64, 4.20), // snow-dusted crown
                lin(2.95, 1.72, 4.35), // luminous snow-white winter tree
                lin(2.85, 1.66, 4.25), // frosted winter crown
            ],
            conifer_tints: [
                Color::srgb(0.86, 0.98, 1.08), // frost-kissed dark evergreen pine
                lin(3.85, 2.10, 4.35),         // heavily snow-blanketed white winter pine!
            ],
            trunk_tint: Color::srgb(0.95, 0.98, 1.05),
            grass_tint: Color::srgb(1.24, 1.30, 1.38),
            lawn_tint: Color::srgb(0.98, 1.00, 1.04),
            water_tint: Color::srgb(0.84, 0.94, 1.08),
            sun_color: Color::srgb(1.00, 0.96, 0.90),
            sun_illuminance: 9_400.0,
            ambient_color: Color::srgb(0.78, 0.89, 1.00),
            ambient_brightness: 1820.0,
        },
    }
}

fn meadow_texture_for(palette: &SeasonalPalette, season: Season) -> Option<Handle<Image>> {
    match season {
        Season::Autumn => palette
            .meadow_autumn
            .clone()
            .or_else(|| palette.meadow_green.clone()),
        Season::Winter => palette
            .meadow_winter
            .clone()
            .or_else(|| palette.meadow_green.clone()),
        Season::Spring | Season::Summer => palette.meadow_green.clone(),
    }
}

pub(crate) fn debug_and_season_input(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut world: ResMut<SimWorld>,
    mut preview: ResMut<SeasonPreview>,
    mut debug: ResMut<DebugMode>,
    mut camera: ResMut<IsoCamera>,
) {
    if keys.just_pressed(KeyCode::F12) {
        debug.enabled = !debug.enabled;
        if !debug.enabled && debug.auto_orbit {
            debug.auto_orbit = false;
            camera.set_orbiting(false);
        }
    }

    // `]` advances to next season with smooth cross-fade; `[` goes previous; `\` returns to Auto.
    if keys.just_pressed(KeyCode::BracketRight) {
        preview.advance(world.0.season());
    } else if keys.just_pressed(KeyCode::BracketLeft) {
        preview.retreat(world.0.season());
    } else if keys.just_pressed(KeyCode::Backslash) {
        preview.0 = None;
    } else if keys.just_pressed(KeyCode::F5) {
        preview.cycle();
    }

    // Simulation speed controls: `-` slower, `=` faster
    if keys.just_pressed(KeyCode::Minus) || keys.just_pressed(KeyCode::NumpadSubtract) {
        debug.speed_index = debug.speed_index.saturating_sub(1);
    }
    if keys.just_pressed(KeyCode::Equal) || keys.just_pressed(KeyCode::NumpadAdd) {
        debug.speed_index = (debug.speed_index + 1).min(SPEED_MULTIPLIERS.len() - 1);
    }
    if !debug.enabled {
        return;
    }
    // Time jump shortcuts: `N` = +1 day, `M` = +1 month (28 days)
    if keys.just_pressed(KeyCode::KeyN) {
        world.0.advance_ticks(sf3k_sim::TICKS_PER_DAY);
    }
    if keys.just_pressed(KeyCode::KeyM) {
        world.0.advance_ticks(28 * sf3k_sim::TICKS_PER_DAY);
    }
    // `R` rotates sunlight azimuth +45° to inspect shadows & relief; `T` toggles smooth turntable orbit
    if keys.just_pressed(KeyCode::KeyR) {
        debug.sun_yaw_deg = (debug.sun_yaw_deg + 45.0) % 360.0;
    }
    if (keys.just_pressed(KeyCode::KeyQ) || keys.just_pressed(KeyCode::KeyE)) && debug.auto_orbit {
        debug.auto_orbit = false;
        camera.set_orbiting(false);
    }
    if keys.just_pressed(KeyCode::KeyT) {
        debug.auto_orbit = !debug.auto_orbit;
        camera.set_orbiting(debug.auto_orbit);
    }
    if debug.auto_orbit {
        camera.orbit_step(time.delta_secs() * 0.22);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_season(
    time: Res<Time>,
    world: Res<SimWorld>,
    preview: Res<SeasonPreview>,
    mut debug: ResMut<DebugMode>,
    mut blend: ResMut<SeasonBlend>,
    palette: Option<ResMut<SeasonalPalette>>,
    ground_fade: Option<Res<crate::ground::GroundCrossfadeState>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut ambient: Option<ResMut<GlobalAmbientLight>>,
    mut suns: SunQuery,
    mut overlays: Query<&mut Visibility, With<MeadowCrossfade>>,
    mut shedding_leaves: LeafCanopyQuery,
    added_leaves: Query<(), Added<WinterLeafCanopy>>,
) {
    let dt = time.delta_secs();
    let target = preview.effective(world.0.season());

    let Some(mut palette) = palette else {
        // Headless test fallback: keep `SeasonBlend` accurate without materials
        if blend.to != target {
            blend.from = blend.to;
            blend.to = target;
            blend.progress = 0.0;
        } else if blend.progress < 1.0 {
            blend.progress = (blend.progress + dt / TRANSITION_SECONDS).min(1.0);
        }
        return;
    };

    let mut dirty = false;
    if !palette.initialized {
        palette.initialized = true;
        blend.from = target;
        blend.to = target;
        blend.progress = 1.0;
        dirty = true;
    } else if blend.to != target {
        // Start a fresh smooth cross-fade from the current primary season to the new target
        blend.from = if blend.progress >= 0.5 {
            blend.to
        } else {
            blend.from
        };
        blend.to = target;
        blend.progress = 0.0;
        dirty = true;
    } else if blend.progress < 1.0 {
        blend.progress = (blend.progress + dt / TRANSITION_SECONDS).min(1.0);
        dirty = true;
    }

    // Smoothly interpolate debug sun azimuth rotation
    let sun_diff = debug.sun_yaw_deg - debug.displayed_sun_yaw_deg;
    let sun_moving = sun_diff.abs() > 0.05;
    if sun_moving {
        let step = 1.0 - (-8.0 * dt).exp();
        debug.displayed_sun_yaw_deg += sun_diff * step;
        if (debug.sun_yaw_deg - debug.displayed_sun_yaw_deg).abs() <= 0.05 {
            debug.displayed_sun_yaw_deg = debug.sun_yaw_deg;
        }
        dirty = true;
    }

    if !added_leaves.is_empty() {
        dirty = true;
    }

    if !dirty {
        return;
    }

    let t = blend.smooth();
    let style = lerp_style(style_for(blend.from), style_for(blend.to), t);
    let transitioning = blend.from != blend.to && blend.progress < 1.0;

    // Organic creeping patchy ground cross-fade (both world meadow and farmyard lawn!)
    let toward_winter = blend.to == Season::Winter && blend.from != Season::Winter;
    if transitioning {
        let from_style = style_for(blend.from);
        let to_style = style_for(blend.to);
        if let Some(mut base) = materials.get_mut(&palette.meadow_material) {
            base.base_color = from_style.meadow_tint;
            base.base_color_texture = meadow_texture_for(&palette, blend.from);
        }
        if let Some(mut over) = materials.get_mut(&palette.meadow_overlay_material) {
            over.base_color = to_style.meadow_tint;
            over.base_color_texture = meadow_texture_for(&palette, blend.to);
        }
        if let Some(state) = ground_fade.as_deref()
            && let Some(mut mesh) = meshes.get_mut(&state.mesh)
        {
            crate::ground::update_crossfade_mesh(&mut mesh, state, t, toward_winter);
        }
        let lawn_alpha = if toward_winter { t.powf(1.45) } else { t };
        if let Some(mut lawn) = materials.get_mut(&palette.farmyard_lawn) {
            lawn.base_color = from_style.lawn_tint;
            lawn.base_color_texture = meadow_texture_for(&palette, blend.from);
        }
        if let Some(mut lawn_over) = materials.get_mut(&palette.farmyard_lawn_overlay) {
            let mut tint = to_style.lawn_tint;
            tint.set_alpha(lawn_alpha);
            lawn_over.base_color = tint;
            lawn_over.base_color_texture = meadow_texture_for(&palette, blend.to);
        }
        for mut vis in &mut overlays {
            *vis = Visibility::Inherited;
        }
    } else {
        blend.from = blend.to;
        if let Some(mut base) = materials.get_mut(&palette.meadow_material) {
            base.base_color = style.meadow_tint;
            base.base_color_texture = meadow_texture_for(&palette, blend.to);
        }
        if let Some(mut lawn) = materials.get_mut(&palette.farmyard_lawn) {
            lawn.base_color = style.lawn_tint;
            lawn.base_color_texture = meadow_texture_for(&palette, blend.to);
        }
        for mut vis in &mut overlays {
            *vis = Visibility::Hidden;
        }
    }

    for (handle, tint) in palette
        .deciduous_trees
        .iter()
        .zip(style.deciduous_tints)
    {
        if let Some(mut mat) = materials.get_mut(handle) {
            mat.base_color = tint;
        }
    }
    // Granular leaf-by-leaf stipple dissolve on shedding deciduous trees (zero balloon shrinking!)
    let winter_w = blend.weight(Season::Winter);
    let mut slot_shed = [0.0_f32; 6];
    for (i, (handle, tint)) in palette
        .shedding_deciduous_trees
        .iter()
        .zip(style.deciduous_tints)
        .enumerate()
    {
        // Stagger shedding smoothly across the 6 groves so forests shed in a natural rolling wave
        let slot_offset = (i as f32 / 5.0) * 0.24;
        let raw = ((winter_w * 1.24 - slot_offset) / 1.0).clamp(0.0, 1.0);
        let shed = raw * raw * (3.0 - 2.0 * raw);
        slot_shed[i] = shed;
        if let Some(mut mat) = materials.get_mut(handle) {
            mat.base_color = tint;
            mat.alpha_mode = if shed <= 0.01 {
                AlphaMode::Opaque
            } else if shed >= 0.99 {
                AlphaMode::Mask(1.0)
            } else {
                AlphaMode::Mask(0.04 + shed * 0.955)
            };
        }
    }
    for (canopy_slot, mut vis) in &mut shedding_leaves {
        let shed = slot_shed[canopy_slot.0.min(5)];
        *vis = if shed >= 0.99 {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    if let Some(mut mat) = materials.get_mut(&palette.leaf_sprig_material) {
        let sprig_cutoff = (0.50 + winter_w * 0.50).clamp(0.50, 1.0);
        mat.alpha_mode = AlphaMode::Mask(sprig_cutoff);
    }
    for (handle, tint) in palette.conifer_trees.iter().zip(style.conifer_tints) {
        if let Some(mut mat) = materials.get_mut(handle) {
            mat.base_color = tint;
        }
    }
    if let Some(mut mat) = materials.get_mut(&palette.trunk_material) {
        mat.base_color = style.trunk_tint;
    }
    if let Some(mut mat) = materials.get_mut(&palette.grass_material) {
        mat.base_color = style.grass_tint;
    }
    if let Some(ref soil_handle) = palette.bare_soil_material
        && let Some(mut mat) = materials.get_mut(soil_handle)
    {
        // Subtle frost-dusting on bare farm soil in Winter so it harmonizes with snow
        let frost = winter_w * 0.35;
        mat.base_color = lerp_color(Color::WHITE, Color::srgb(0.92, 0.96, 1.04), frost);
    }
    if let Some(mut mat) = materials.get_mut(&palette.water_material) {
        mat.base_color = style.water_tint;
    }
    if let Some(mut mat) = materials.get_mut(&palette.snow_roof_material) {
        let snow_alpha = (blend.weight(Season::Winter) * 0.94).clamp(0.0, 0.94);
        mat.base_color = Color::srgba(0.95, 0.97, 1.0, snow_alpha);
    }
    if let Some(ref mut ambient) = ambient {
        ambient.color = style.ambient_color;
        ambient.brightness = style.ambient_brightness;
    }

    let sun_rot = Quat::from_rotation_y(debug.displayed_sun_yaw_deg.to_radians());
    let sun_pos = sun_rot * Vec3::new(-5.0, 7.2, 4.0);
    for (mut sun, mut transform) in &mut suns {
        sun.color = style.sun_color;
        sun.illuminance = style.sun_illuminance;
        *transform = Transform::from_translation(sun_pos).looking_at(Vec3::ZERO, Vec3::Y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn season_preview_cycles_all_four_seasons_and_back_to_auto() {
        let mut preview = SeasonPreview::default();
        assert_eq!(preview.effective(Season::Winter), Season::Winter);
        preview.advance(Season::Winter);
        assert_eq!(preview.0, Some(Season::Spring));
        preview.advance(Season::Winter);
        assert_eq!(preview.0, Some(Season::Summer));
        preview.retreat(Season::Winter);
        assert_eq!(preview.0, Some(Season::Spring));
        preview.0 = None;
        preview.cycle();
        assert_eq!(preview.0, Some(Season::Spring));
        preview.cycle();
        assert_eq!(preview.0, Some(Season::Summer));
        preview.cycle();
        assert_eq!(preview.0, Some(Season::Autumn));
        preview.cycle();
        assert_eq!(preview.0, Some(Season::Winter));
        preview.cycle();
        assert_eq!(preview.0, None);
    }

    #[test]
    fn season_blend_weights_cross_fade_smoothly() {
        let mid = SeasonBlend {
            from: Season::Autumn,
            to: Season::Winter,
            progress: 0.5,
        };
        assert!((mid.weight(Season::Autumn) - 0.5).abs() < 1e-5);
        assert!((mid.weight(Season::Winter) - 0.5).abs() < 1e-5);
        assert_eq!(mid.weight(Season::Spring), 0.0);
        assert_eq!(mid.weight(Season::Summer), 0.0);
    }

    #[test]
    fn all_four_seasons_have_distinct_visual_styles_and_varied_foliage() {
        let styles = Season::ALL.map(style_for);
        for i in 0..styles.len() {
            for j in i + 1..styles.len() {
                assert_ne!(styles[i], styles[j]);
            }
        }
        // Autumn must show multiple distinct tree colors (yellow, red, orange, ruby, amber)
        let autumn = style_for(Season::Autumn).deciduous_tints;
        assert_ne!(autumn[0], autumn[1]);
        assert_ne!(autumn[1], autumn[2]);
        // Spring includes flowering trees distinct from green foliage
        let spring = style_for(Season::Spring).deciduous_tints;
        assert_ne!(spring[0], spring[3]);
        assert_ne!(spring[3], spring[4]);
        // Winter includes both frosted dark pine and bright snow-white pine
        let winter = style_for(Season::Winter).conifer_tints;
        assert_ne!(winter[0], winter[1]);
    }
}
