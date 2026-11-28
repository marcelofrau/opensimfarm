use bevy::prelude::*;
use sf3k_audio::AudioPlugin;
use sf3k_render::{RenderPlugin, SimCommandIssued, SimWorld, SimWorldChanged};
use sf3k_sim::{step, TerrainStyle, WorldGen};
use sf3k_ui::UiPlugin;

fn main() {
    // shortcut: dev builds load assets from the workspace; packaged builds set SF3K_ASSETS.
    let asset_root = std::env::var("SF3K_ASSETS")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").to_owned());
    App::new()
        .add_plugins(DefaultPlugins.set(AssetPlugin {
            file_path: asset_root,
            ..default()
        }))
        .add_systems(Startup, setup_world)
        .add_plugins(RenderPlugin)
        .add_plugins(UiPlugin)
        .add_plugins(AudioPlugin)
        .add_systems(Update, apply_commands)
        .run();
}

fn setup_world(mut world: ResMut<SimWorld>) {
    world.0 = WorldGen {
        seed: 1,
        style: TerrainStyle::Rolling,
    }
    .generate();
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
