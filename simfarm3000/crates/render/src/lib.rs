pub mod camera;
mod crops3d;
mod details;
mod farmyard;
mod fauna;
mod ground;
mod road;
mod scenery;
mod season_fx;
pub mod seasons;
mod terrain_grid;
pub mod tiles;
pub mod tools;
mod trees;
mod water;

pub use camera::*;
pub use seasons::{DebugMode, SeasonBlend, SeasonPreview};
pub use tiles::*;
pub use tools::*;

use bevy::prelude::*;
use sf3k_sim::{CellCoord, SimCommand, SimEvent, TerrainStyle, WorldGen, WorldState};

#[derive(Debug, Resource)]
pub struct SimWorld(pub WorldState);

#[derive(Debug, Default, Resource)]
pub struct FarmPaused(pub bool);

impl Default for SimWorld {
    fn default() -> Self {
        let mut world = WorldGen {
            seed: 1,
            style: TerrainStyle::Rolling,
        }
        .generate();
        world.cash = 20_000;
        Self(world)
    }
}

#[derive(Debug, Default, PartialEq, Eq, Resource)]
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
            .init_resource::<FarmPaused>()
            .init_resource::<SeasonPreview>()
            .init_resource::<SeasonBlend>()
            .init_resource::<DebugMode>()
            .init_resource::<Time<fauna::FaunaClock>>()
            .add_message::<SimCommandIssued>()
            .add_message::<SimWorldChanged>()
            .add_systems(Startup, (setup_camera, setup_tiles, crops3d::setup.after(setup_tiles)))
            .add_systems(
                Update,
                (
                    camera::update_camera,
                    terrain_grid::update,
                    tools::select_tool,
                    tools::update_hovered,
                    tools::drag_input,
                    tools::spawn_preview,
                    tiles::sync_tiles,
                    seasons::debug_and_season_input,
                    seasons::sync_season,
                    season_fx::update_props,
                    season_fx::update_particles,
                    season_fx::update_sleigh,
                    (
                        crops3d::crop_pilot_input,
                        crops3d::sync_crops,
                        crops3d::sway_crops,
                    )
                        .chain(),
                    details::face_camera,
                    details::sway_grass,
                    details::drift_smoke,
                    trees::sway,
                    water::flow,
                    (
                        fauna::advance_clock,
                        fauna::animate_birds,
                        fauna::animate_deer,
                    )
                        .chain()
                        .run_if(fauna::is_running),
                )
                    .chain(),
            );
    }
}
