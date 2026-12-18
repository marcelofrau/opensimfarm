use bevy::prelude::*;

#[derive(Default, Resource)]
pub struct DebugHud {
    pub fps: f64,
    pub frame_ms: f64,
    pub tps: f64,
    pub target_tps: u32,
    pub zoom: f32,
    pub map: (u32, u32),
    pub setup_ms: u128,
    pub paused: bool,
    pub season_label: String,
    pub debug_enabled: bool,
    pub speed_multiplier: u32,
    pub auto_orbit: bool,
    pub sun_yaw_deg: f32,
    pub crop_status: String,
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DebugHud>()
            .add_systems(Startup, spawn_debug_hud)
            .add_systems(PostUpdate, update_debug_hud);
    }
}

#[derive(Component)]
struct DebugLabel;

fn spawn_debug_hud(mut commands: Commands, asset_server: Res<AssetServer>) {
    let font = asset_server.load("fonts/JetBrainsMono-Bold.ttf");
    commands.spawn((
        DebugLabel,
        Text::new("PERFORMANCE\nSampling..."),
        TextFont {
            font: font.into(),
            font_size: FontSize::Px(13.0),
            ..default()
        },
        TextColor(Color::srgb(0.94, 0.96, 0.90)),
        Node {
            position_type: PositionType::Absolute,
            top: px(12),
            left: px(12),
            padding: UiRect::axes(px(12), px(8)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.06, 0.09, 0.09, 0.86)),
    ));
}

fn update_debug_hud(metrics: Res<DebugHud>, mut label: Single<&mut Text, With<DebugLabel>>) {
    if !metrics.is_changed() {
        return;
    }
    let status = if metrics.paused { " (Paused)" } else { "" };
    let text = if metrics.fps > 0.0 {
        format!(
            "{:.1} FPS  |  {:.1} ms/frame",
            metrics.fps, metrics.frame_ms
        )
    } else {
        "Sampling frames...".to_owned()
    };
    let tps = if metrics.paused { 0.0 } else { metrics.tps };
    let speed = metrics.speed_multiplier.max(1);
    let season = if metrics.season_label.is_empty() {
        "Winter"
    } else {
        metrics.season_label.as_str()
    };
    let crop_line = if metrics.crop_status.is_empty() {
        String::new()
    } else {
        format!("\n{}", metrics.crop_status)
    };
    let debug_block = if metrics.debug_enabled {
        let orbit = if metrics.auto_orbit { "ON" } else { "OFF" };
        format!(
            "\nDEBUG [F12]  Speed {}x (-/=)  Sun {:.0}° (R)  Orbit {orbit} (T)\nSeason: {season} (]/[  \\=Auto)  +1d (N)  +1mo (M)\nCorn Pilot: Plant (P)  Grow+7d (G)  Fert (F)  Harvest (H){crop_line}",
            speed, metrics.sun_yaw_deg
        )
    } else {
        format!("\nSeason: {season}  |  F12: Debug  |  ] Next Season{crop_line}")
    };
    label.0 = format!(
        "PERFORMANCE\n{text}\n{tps:.1} / {} TPS{status}\nMap {} x {}  |  Zoom {:.2}x  |  Setup {:.2} s{debug_block}",
        metrics.target_tps,
        metrics.map.0,
        metrics.map.1,
        metrics.zoom,
        metrics.setup_ms as f64 / 1000.0,
    );
}
