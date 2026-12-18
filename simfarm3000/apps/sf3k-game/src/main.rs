use std::time::Instant;

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use sf3k_audio::AudioPlugin;
use sf3k_render::{
    FarmPaused, RenderPlugin, SimCommandIssued, SimWorld, SimWorldChanged, drag_input, sync_tiles,
};
use sf3k_sim::{CornStage, TICKS_PER_DAY, TICKS_PER_SECOND, WaterAlert, step};
use sf3k_ui::{DebugHud, UiPlugin};

#[derive(Resource)]
struct SetupStarted(Instant);

#[derive(Default)]
struct PerfSample {
    seconds: f64,
    frames: u32,
    first_tick: Option<u64>,
}

fn main() {
    // shortcut: dev builds load assets from the workspace; packaged builds set SF3K_ASSETS.
    let asset_root = std::env::var("SF3K_ASSETS")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").to_owned());
    let mut app = App::new();
    app.insert_resource(SetupStarted(Instant::now()));
    app.add_plugins(
        DefaultPlugins
            .set(AssetPlugin {
                file_path: asset_root,
                ..default()
            })
            .set(ImagePlugin::default_nearest()),
    )
    .add_plugins(RenderPlugin)
    .add_plugins(UiPlugin)
    .add_plugins(AudioPlugin)
    .insert_resource(Time::<Fixed>::from_hz(f64::from(TICKS_PER_SECOND)))
    .add_systems(PreUpdate, toggle_pause.after(bevy::input::InputSystems))
    .add_systems(FixedUpdate, advance_clock)
    .add_systems(PostStartup, record_scene_setup)
    .add_systems(Update, apply_commands.after(drag_input).before(sync_tiles))
    .add_systems(Update, sample_performance.after(sf3k_render::update_camera))
    .add_systems(Update, show_clock);
    if std::env::var_os("SF3K_FRAME_TIMES").is_some() {
        app.add_systems(Update, log_frame_time.after(sf3k_render::update_camera));
    }
    app.run();
}

fn record_scene_setup(
    started: Res<SetupStarted>,
    world: Res<SimWorld>,
    mut metrics: ResMut<DebugHud>,
) {
    metrics.setup_ms = started.0.elapsed().as_millis();
    metrics.map = (world.0.width, world.0.height);
    metrics.target_tps = TICKS_PER_SECOND;
    metrics.zoom = 1.0;
}

#[allow(clippy::too_many_arguments)]
fn sample_performance(
    time: Res<Time<Real>>,
    world: Res<SimWorld>,
    camera: Res<sf3k_render::IsoCamera>,
    paused: Res<FarmPaused>,
    preview: Option<Res<sf3k_render::SeasonPreview>>,
    debug: Option<Res<sf3k_render::DebugMode>>,
    mut sample: Local<PerfSample>,
    mut metrics: ResMut<DebugHud>,
) {
    let preview_override = preview.as_deref().and_then(|p| p.0);
    let active_season = preview_override
        .unwrap_or_else(|| world.0.season())
        .name();
    let season_label = if preview_override.is_some() {
        format!("{active_season} (Preview)")
    } else {
        active_season.to_owned()
    };
    let (debug_enabled, speed_multiplier, auto_orbit, sun_yaw_deg) = debug
        .as_deref()
        .map(|d| (d.enabled, d.speed_multiplier(), d.auto_orbit, d.sun_yaw_deg))
        .unwrap_or((false, 1, false, 0.0));
    let crop_status = format_crop_status(&world.0);
    if metrics.season_label != season_label
        || metrics.debug_enabled != debug_enabled
        || metrics.speed_multiplier != speed_multiplier
        || metrics.auto_orbit != auto_orbit
        || (metrics.sun_yaw_deg - sun_yaw_deg).abs() > 0.1
        || metrics.crop_status != crop_status
    {
        metrics.season_label = season_label;
        metrics.debug_enabled = debug_enabled;
        metrics.speed_multiplier = speed_multiplier;
        metrics.auto_orbit = auto_orbit;
        metrics.sun_yaw_deg = sun_yaw_deg;
        metrics.crop_status = crop_status;
    }
    if metrics.paused != paused.0 {
        metrics.paused = paused.0;
        metrics.tps = 0.0;
        *sample = PerfSample::default();
    }
    let Some(start_tick) = sample.first_tick else {
        sample.first_tick = Some(world.0.tick);
        return;
    };
    sample.seconds += time.delta_secs_f64();
    sample.frames += 1;
    if sample.seconds >= 1.0 {
        metrics.fps = f64::from(sample.frames) / sample.seconds;
        metrics.frame_ms = 1000.0 / metrics.fps;
        metrics.tps = world.0.tick.saturating_sub(start_tick) as f64 / sample.seconds;
        metrics.zoom = camera.zoom;
        *sample = PerfSample {
            first_tick: Some(world.0.tick),
            ..PerfSample::default()
        };
    }
}

fn format_crop_status(world: &sf3k_sim::WorldState) -> String {
    let day = world.tick / TICKS_PER_DAY;
    let weather = world.climate().weather(world.seed, day);
    let field_count = world.fields().len();
    let header = format!(
        "Farm: ${}  |  Temp {}F  |  Fields {field_count}",
        world.cash, weather.temperature_f
    );
    let Some(field) = world
        .fields()
        .iter()
        .find(|f| world.corn_stage(f.id).is_some())
        .or_else(|| world.fields().first())
    else {
        return header;
    };
    let stage = match world.corn_stage(field.id) {
        Some(CornStage::Seedling) => "Seedling",
        Some(CornStage::Sprout) => "Sprout",
        Some(CornStage::Growing) => "Growing",
        Some(CornStage::Mature) => "Mature",
        Some(CornStage::Ripe) => "RIPE!",
        None => "Tilled/Harvested",
    };
    let cells = field.bounds.cells();
    let avg_moisture = if cells.is_empty() {
        0
    } else {
        let sum: u32 = cells.iter().map(|&c| u32::from(world.grid.moisture(c))).sum();
        (sum / cells.len() as u32) * 100 / 255
    };
    let soil = world.field_soil(field.id).copied().unwrap_or_default();
    let mut flags = Vec::new();
    if weather.temperature_f < 50 && world.corn_stage(field.id).is_some() {
        flags.push("COLD<50F:press M");
    }
    if let Some(alerts) = world.field_alerts(field.id) {
        if alerts.water == WaterAlert::Dry {
            flags.push("DRY");
        } else if alerts.water == WaterAlert::Excess {
            flags.push("WET");
        }
        if alerts.low_nutrients {
            flags.push("LOW-N");
        }
        if alerts.toxic {
            flags.push("TOXIC");
        }
        if alerts.pests {
            flags.push("PESTS");
        }
        if alerts.weeds {
            flags.push("WEEDS");
        }
        if alerts.disease {
            flags.push("DISEASE");
        }
    }
    let alert_str = if flags.is_empty() {
        String::new()
    } else {
        format!("  [{}]", flags.join(" "))
    };
    format!(
        "{header}\nField #{}: {stage}  Moist {avg_moisture}%  NPK {}/{}/{}  Tox {}{alert_str}",
        field.id, soil.nitrogen, soil.phosphorus, soil.potassium, soil.toxicity
    )
}

fn log_frame_time(
    time: Res<Time<Real>>,
    camera: Res<sf3k_render::IsoCamera>,
    mut sample: Local<(f32, Vec<f64>)>,
) {
    if sample.0 != camera.zoom {
        sample.0 = camera.zoom;
        sample.1.clear();
        return;
    }
    sample.1.push(time.delta_secs_f64() * 1000.0);
    if sample.1.len() == 120 {
        sample.1.sort_unstable_by(f64::total_cmp);
        println!(
            "zoom {:.3}: p50 {:.2} ms, p95 {:.2} ms",
            camera.zoom, sample.1[60], sample.1[114]
        );
        sample.1.clear();
    }
}

fn toggle_pause(keys: Res<ButtonInput<KeyCode>>, mut paused: ResMut<FarmPaused>) {
    if keys.just_pressed(KeyCode::Space) {
        paused.0 = !paused.0;
    }
}

fn advance_clock(
    paused: Res<FarmPaused>,
    debug: Option<Res<sf3k_render::DebugMode>>,
    mut world: ResMut<SimWorld>,
) {
    if !paused.0 {
        let ticks = debug
            .as_deref()
            .map(|d| u64::from(d.speed_multiplier()))
            .unwrap_or(1);
        world.0.advance_ticks(ticks);
    }
}

fn show_clock(
    paused: Res<FarmPaused>,
    world: Res<SimWorld>,
    preview: Option<Res<sf3k_render::SeasonPreview>>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
) {
    let date = world.0.date();
    let preview_override = preview.as_deref().and_then(|p| p.0);
    let season = preview_override.unwrap_or_else(|| date.season()).name();
    let season_tag = if preview_override.is_some() {
        format!("{season} (Preview)")
    } else {
        season.to_string()
    };
    let status = if paused.0 { " | Paused" } else { "" };
    let title = format!(
        "SimFarm 3000 | Year {} · Month {} · Week {} · Day {} · {season_tag} []]: Season]{status}",
        date.year, date.month, date.week_of_month, date.day_of_week,
    );
    if window.title != title {
        window.title = title;
    }
}

fn apply_commands(
    mut issued: MessageReader<SimCommandIssued>,
    mut world: ResMut<SimWorld>,
    mut changes: MessageWriter<SimWorldChanged>,
) {
    let commands: Vec<_> = issued.read().map(|message| message.0.clone()).collect();
    if commands.is_empty() {
        return;
    }
    for event in step(&mut world.0, &commands) {
        changes.write(SimWorldChanged(event));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn hud_measures_actual_ticks_and_keeps_fps_when_paused() {
        let mut app = App::new();
        app.insert_resource(SimWorld(sf3k_sim::WorldState::new(1)))
            .init_resource::<Time<Real>>()
            .init_resource::<sf3k_render::IsoCamera>()
            .init_resource::<FarmPaused>()
            .init_resource::<DebugHud>()
            .add_systems(Update, sample_performance);
        app.update();
        let frame = |app: &mut App, ticks| {
            app.world_mut()
                .resource_mut::<SimWorld>()
                .0
                .advance_ticks(ticks);
            app.world_mut()
                .resource_mut::<Time<Real>>()
                .advance_by(Duration::from_millis(250));
            app.update();
        };
        for _ in 0..4 {
            frame(&mut app, 8);
        }
        let hud = app.world().resource::<DebugHud>();
        assert_eq!((hud.fps, hud.frame_ms, hud.tps), (4.0, 250.0, 32.0));

        app.world_mut().resource_mut::<FarmPaused>().0 = true;
        frame(&mut app, 0);
        let hud = app.world().resource::<DebugHud>();
        assert!(hud.paused);
        assert_eq!((hud.fps, hud.tps), (4.0, 0.0));
    }

    #[test]
    fn space_freezes_and_resumes_the_farm_clock() {
        let mut app = App::new();
        app.insert_resource(SimWorld(sf3k_sim::WorldState::new(1)))
            .init_resource::<FarmPaused>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_systems(Update, (toggle_pause, advance_clock, show_clock).chain());
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        app.update();
        assert_eq!(app.world().resource::<SimWorld>().0.tick, 1);
        for (expected, paused) in [(1, true), (2, false)] {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::Space);
            app.update();
            assert_eq!(app.world().resource::<SimWorld>().0.tick, expected);
            let title = &app.world().get::<Window>(window).unwrap().title;
            assert!(title.contains("Day 1"));
            assert_eq!(title.ends_with(" | Paused"), paused);
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset(KeyCode::Space);
        }
    }
}
