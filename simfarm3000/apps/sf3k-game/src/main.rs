use bevy::prelude::*;
use sf3k_audio::AudioPlugin;
use sf3k_render::RenderPlugin;
use sf3k_ui::UiPlugin;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(RenderPlugin)
        .add_plugins(UiPlugin)
        .add_plugins(AudioPlugin)
        .run();
}
