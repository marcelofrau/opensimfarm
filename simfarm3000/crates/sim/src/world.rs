use glam::UVec2;
use serde::{Deserialize, Serialize};

use crate::{
    CellCoord, CellObject, DEFAULT_MAP_SIZE, FieldBounds, PlotCoord, Rng, TerrainKind, WorldGrid,
};

pub const CURRENT_FORMAT_VERSION: u32 = 1;
pub const MAX_BULLDOZE_EXTENT: u32 = 64;
pub const LAND_PRICE: i64 = 9_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildTool {
    PavedRoad,
    DirtRoad,
    Fence,
    Gate,
    Ditch,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SimCommand {
    BuildPath {
        tool: BuildTool,
        cells: Vec<CellCoord>,
    },
    Bulldoze {
        origin: CellCoord,
        size: UVec2,
    },
    BuyLand {
        plot: PlotCoord,
    },
    CreateField {
        bounds: FieldBounds,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SimEvent {
    TileChanged {
        cell: CellCoord,
    },
    CashChanged {
        delta: i64,
    },
    FieldCreated {
        bounds: FieldBounds,
    },
    LandBought {
        plot: PlotCoord,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolPreview {
    pub valid_cells: Vec<CellCoord>,
    pub invalid_cells: Vec<CellCoord>,
    pub total_cost: i64,
    pub path: Vec<CellCoord>,
}

impl ToolPreview {
    pub fn is_empty(&self) -> bool {
        self.valid_cells.is_empty() && self.invalid_cells.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldState {
    pub format_version: u32,
    pub seed: u64,
    pub tick: u64,
    pub width: u32,
    pub height: u32,
    pub cash: i64,
    pub rng: Rng,
    pub grid: WorldGrid,
}

impl WorldState {
    pub fn new(seed: u64) -> Self {
        Self {
            format_version: CURRENT_FORMAT_VERSION,
            seed,
            tick: 0,
            width: DEFAULT_MAP_SIZE,
            height: DEFAULT_MAP_SIZE,
            cash: 0,
            rng: Rng::new(seed),
            grid: WorldGrid::new(DEFAULT_MAP_SIZE, DEFAULT_MAP_SIZE),
        }
    }

    pub fn state_hash(&self) -> [u8; 32] {
        let bytes = postcard::to_allocvec(self).expect("WorldState serialization cannot fail");
        blake3::hash(&bytes).into()
    }
}

/// Pure query used while dragging. Never mutates world state.
pub fn preview_command(world: &WorldState, command: &SimCommand) -> ToolPreview {
    // shortcut: tool cost tables arrive with catalogs in M2; only land price is fixed today.
    match command {
        SimCommand::BuildPath { cells, .. } => {
            let (valid_cells, invalid_cells) = partition_cells(world, cells);
            ToolPreview {
                path: cells.clone(),
                valid_cells,
                invalid_cells,
                total_cost: 0,
            }
        }
        SimCommand::Bulldoze { origin, size } => {
            let mut cells = Vec::new();
            if size.x <= MAX_BULLDOZE_EXTENT && size.y <= MAX_BULLDOZE_EXTENT {
                for y in 0..size.y {
                    for x in 0..size.x {
                        cells.push(CellCoord::new(origin.x + x, origin.y + y));
                    }
                }
            }
            let (valid_cells, invalid_cells) = partition_cells(world, &cells);
            ToolPreview {
                path: cells,
                valid_cells,
                invalid_cells,
                total_cost: 0,
            }
        }
        SimCommand::BuyLand { plot } => {
            let valid = plot.in_bounds(world.width, world.height);
            ToolPreview {
                valid_cells: if valid {
                    FieldBounds::standard_plot(*plot).cells()
                } else {
                    Vec::new()
                },
                invalid_cells: Vec::new(),
                total_cost: if valid { LAND_PRICE } else { 0 },
                path: Vec::new(),
            }
        }
        SimCommand::CreateField { bounds } => {
            let valid = bounds.in_bounds(world.width, world.height);
            ToolPreview {
                valid_cells: if valid { bounds.cells() } else { Vec::new() },
                invalid_cells: Vec::new(),
                total_cost: 0,
                path: Vec::new(),
            }
        }
    }
}

/// Applies commands in submission order and returns the resulting events.
pub fn step(world: &mut WorldState, commands: &[SimCommand]) -> Vec<SimEvent> {
    let mut events = Vec::new();
    for command in commands {
        match command {
            SimCommand::BuildPath { tool, cells } => {
                for cell in cells {
                    if !cell.in_bounds(world.width, world.height) {
                        continue;
                    }
                    match tool {
                        BuildTool::PavedRoad => world.grid.set_terrain(*cell, TerrainKind::PavedRoad),
                        BuildTool::DirtRoad => world.grid.set_terrain(*cell, TerrainKind::DirtRoad),
                        BuildTool::Fence | BuildTool::Gate => {
                            let object = if *tool == BuildTool::Gate {
                                CellObject::Gate
                            } else {
                                CellObject::Fence
                            };
                            world.grid.set_object(*cell, Some(object));
                        }
                        BuildTool::Ditch => world.grid.set_object(*cell, Some(CellObject::Ditch)),
                    }
                    events.push(SimEvent::TileChanged { cell: *cell });
                }
            }
            SimCommand::Bulldoze { .. } => {
                let preview = preview_command(world, command);
                for cell in preview.valid_cells {
                    world.grid.set_terrain(cell, TerrainKind::BareSoil);
                    world.grid.set_object(cell, None);
                    world.grid.set_field_id(cell, None);
                    events.push(SimEvent::TileChanged { cell });
                }
            }
            SimCommand::BuyLand { plot } => {
                let preview = preview_command(world, command);
                if preview.total_cost > 0 {
                    world.cash -= preview.total_cost;
                    events.push(SimEvent::CashChanged {
                        delta: -preview.total_cost,
                    });
                    events.push(SimEvent::LandBought { plot: *plot });
                }
            }
            SimCommand::CreateField { bounds } => {
                if bounds.in_bounds(world.width, world.height) {
                    events.push(SimEvent::FieldCreated { bounds: *bounds });
                }
            }
        }
    }
    events
}

fn partition_cells(world: &WorldState, cells: &[CellCoord]) -> (Vec<CellCoord>, Vec<CellCoord>) {
    let mut valid = Vec::new();
    let mut invalid = Vec::new();
    for cell in cells {
        if cell.in_bounds(world.width, world.height) {
            valid.push(*cell);
        } else {
            invalid.push(*cell);
        }
    }
    (valid, invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PlotCoord;

    #[test]
    fn preview_does_not_mutate_world() {
        let world = WorldState::new(7);
        let before = world.clone();
        let command = SimCommand::BuildPath {
            tool: BuildTool::PavedRoad,
            cells: vec![CellCoord::new(1, 1), CellCoord::new(96, 1)],
        };
        let preview = preview_command(&world, &command);
        assert_eq!(world, before);
        assert_eq!(preview.valid_cells.len(), 1);
        assert_eq!(preview.invalid_cells.len(), 1);
        assert_eq!(preview.path.len(), 2);
    }

    #[test]
    fn land_price_matches_config() {
        let world = WorldState::new(1);
        let preview = preview_command(
            &world,
            &SimCommand::BuyLand {
                plot: PlotCoord::new(0, 0),
            },
        );
        assert_eq!(preview.total_cost, LAND_PRICE);
        assert_eq!(preview.valid_cells.len(), 64);
    }

    #[test]
    fn bulldoze_extent_is_capped() {
        let world = WorldState::new(1);
        let preview = preview_command(
            &world,
            &SimCommand::Bulldoze {
                origin: CellCoord::new(0, 0),
                size: UVec2::new(65, 65),
            },
        );
        assert!(preview.is_empty());
    }

    #[test]
    fn step_changes_hash_and_emits_events() {
        let mut world = WorldState::new(3);
        world.cash = LAND_PRICE;
        let initial_hash = world.state_hash();
        let events = step(
            &mut world,
            &[SimCommand::BuyLand {
                plot: PlotCoord::new(1, 1),
            }],
        );
        assert_eq!(world.cash, 0);
        assert_eq!(events.len(), 2);
        assert_ne!(initial_hash, world.state_hash());
    }

    #[test]
    fn build_path_commits_to_grid() {
        let mut world = WorldState::new(5);
        let cell = CellCoord::new(4, 4);
        step(
            &mut world,
            &[SimCommand::BuildPath {
                tool: BuildTool::PavedRoad,
                cells: vec![cell],
            }],
        );
        assert_eq!(world.grid.terrain(cell), TerrainKind::PavedRoad);
        step(
            &mut world,
            &[SimCommand::BuildPath {
                tool: BuildTool::Fence,
                cells: vec![cell],
            }],
        );
        assert_eq!(world.grid.object(cell), &Some(CellObject::Fence));
    }

    #[test]
    fn identical_worlds_hash_identically() {
        assert_eq!(WorldState::new(99).state_hash(), WorldState::new(99).state_hash());
        assert_ne!(WorldState::new(99).state_hash(), WorldState::new(100).state_hash());
    }
}
