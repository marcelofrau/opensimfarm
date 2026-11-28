pub mod camera;
pub mod tiles;
pub mod tools;

pub use camera::*;
pub use tiles::*;
pub use tools::*;

use bevy::prelude::*;
use sf3k_sim::{CellCoord, SimCommand, SimEvent, TerrainStyle, WorldGen, WorldState};

#[derive(Debug, Resource)]
pub struct SimWorld(pub WorldState);

impl Default for SimWorld {
    fn default() -> Self {
        Self(
            WorldGen {
                seed: 1,
                style: TerrainStyle::Flat,
            }
            .generate(),
        )
    }
}

#[derive(Debug, Default, Resource)]
pub struct HoveredCell(pub Option<CellCoord>);

#[derive(Debug, Clone, Message)]
pub struct SimCommandIssued(pub SimCommand);

#[derive(Debug, Clone, Message)]
pub struct SimWorldChanged(pub SimEvent);

pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<IsoCamera>()
            .init_resource::<HoveredCell>()
            .init_resource::<ActiveTool>()
            .init_resource::<DragState>()
            .init_resource::<CurrentPreview>()
            .init_resource::<SimWorld>()
            .add_message::<SimCommandIssued>()
            .add_message::<SimWorldChanged>()
            .add_systems(Startup, (setup_camera, setup_tiles))
            .add_systems(
                Update,
                (
                    camera::update_camera,
                    tools::select_tool,
                    tools::update_hovered,
                    tools::drag_input,
                    tools::spawn_preview,
                    tiles::sync_tiles,
                )
                    .chain(),
            );
    }
}
