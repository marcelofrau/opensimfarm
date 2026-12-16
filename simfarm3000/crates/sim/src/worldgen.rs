use crate::{CellCoord, CellObject, Climate, OwnerId, PLOT_SIZE, Rng, TerrainKind, WorldState};

pub const START_FARM_SIZE: u32 = 16;
pub const TOWN_PLOT_SIZE: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerrainStyle {
    Flat,
    Rolling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldGen {
    pub seed: u64,
    pub style: TerrainStyle,
}

impl WorldGen {
    pub fn generate(self) -> WorldState {
        self.generate_in_climate(Climate::default())
    }

    pub fn generate_in_climate(self, climate: Climate) -> WorldState {
        let mut world = WorldState::new(self.seed);
        world.climate = climate;
        let width = world.grid.width();
        let height = world.grid.height();

        let mut rng = Rng::new(self.seed ^ 0xA5A5_A5A5_A5A5_A5A5);

        match self.style {
            TerrainStyle::Flat => carve_pond(&mut world, CellCoord::new(10, 10), 12, 10),
            TerrainStyle::Rolling => carve_river(&mut world, &mut rng),
        }

        for cell in collect_cells(&world) {
            if world.grid.terrain(cell) != TerrainKind::Grass {
                continue;
            }
            match rng.below(1000) {
                0..=7 => world.grid.set_object(cell, Some(CellObject::Tree)),
                8..=11 => world.grid.set_object(cell, Some(CellObject::Rock)),
                _ => {}
            }
        }

        let farm_x = (width - START_FARM_SIZE) / 2;
        let farm_y = (height - START_FARM_SIZE) / 2;
        for y in farm_y..farm_y + START_FARM_SIZE {
            for x in farm_x..farm_x + START_FARM_SIZE {
                let cell = CellCoord::new(x, y);
                world.grid.set_terrain(cell, TerrainKind::BareSoil);
                world.grid.set_object(cell, None);
                world.grid.set_owner(cell, OwnerId::Player);
                world.grid.set_moisture(cell, 128);
            }
        }

        let homestead = CellCoord::new(farm_x + 3, farm_y + 3);
        world
            .grid
            .set_object(homestead, Some(CellObject::Building(0)));

        // Keep the fence off the cultivable cells, with room before the town plot.
        let fence_east = farm_x + START_FARM_SIZE;
        let fence_south = farm_y + START_FARM_SIZE;
        let fence = (farm_x - 1..=fence_east)
            .flat_map(|x| {
                [
                    CellCoord::new(x, farm_y - 1),
                    CellCoord::new(x, fence_south),
                ]
            })
            .chain(
                (farm_y..fence_south)
                    .flat_map(|y| [CellCoord::new(farm_x - 1, y), CellCoord::new(fence_east, y)]),
            );
        for cell in fence {
            world.grid.set_terrain(cell, TerrainKind::Grass);
            world.grid.set_object(cell, Some(CellObject::Fence));
        }

        let town_x = fence_east + PLOT_SIZE;
        for y in farm_y..farm_y + TOWN_PLOT_SIZE {
            for x in town_x..town_x + TOWN_PLOT_SIZE {
                let cell = CellCoord::new(x, y);
                world.grid.set_terrain(cell, TerrainKind::Grass);
                world.grid.set_object(cell, None);
                world.grid.set_owner(cell, OwnerId::Town);
            }
        }
        let town_hall = CellCoord::new(town_x, farm_y);
        world
            .grid
            .set_object(town_hall, Some(CellObject::Building(1)));

        plant_groves(&mut world, &mut rng);
        world
    }
}

fn collect_cells(world: &WorldState) -> Vec<CellCoord> {
    world.grid.cells().collect()
}

fn plant_groves(world: &mut WorldState, rng: &mut Rng) {
    let width = world.grid.width();
    let height = world.grid.height();
    let groves: Vec<_> = (0..60)
        .map(|_| {
            let x = rng.below(u64::from(width)) as u32;
            let y = rng.below(u64::from(height)) as u32;
            let radius = 6 + rng.below(5) as u32;
            (x, y, radius.pow(2))
        })
        .collect();
    for cell in collect_cells(world) {
        if world.grid.ground(cell) == TerrainKind::Grass
            && world.grid.owner(cell) == OwnerId::Unowned
            && world.grid.feature(cell).is_none()
            && groves.iter().any(|&(x, y, radius_squared)| {
                cell.x.abs_diff(x).pow(2) + cell.y.abs_diff(y).pow(2) <= radius_squared
            })
            && rng.below(8) == 0
        {
            world.grid.set_object(cell, Some(CellObject::Tree));
        }
    }
}

fn carve_pond(world: &mut WorldState, origin: CellCoord, width: u32, height: u32) {
    for y in origin.y..origin.y + height {
        for x in origin.x..origin.x + width {
            world
                .grid
                .set_terrain(CellCoord::new(x, y), TerrainKind::Water);
        }
    }
}

fn carve_river(world: &mut WorldState, rng: &mut Rng) {
    let width = world.grid.width();
    let height = world.grid.height();
    let phase = rng.next_u64() as f64 / u64::MAX as f64 * std::f64::consts::TAU;
    for y in 0..height {
        let center = (width as f64 * 0.18 + (y as f64 * 0.07 + phase).sin() * 9.0) as i32;
        for dx in -1..=1 {
            let x = center + dx;
            if x >= 0 && (x as u32) < width {
                world
                    .grid
                    .set_terrain(CellCoord::new(x as u32, y), TerrainKind::Water);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_maps_have_four_times_the_original_area() {
        let world = WorldGen {
            seed: 1,
            style: TerrainStyle::Flat,
        }
        .generate();
        assert_eq!((world.width, world.height), (192, 192));
        assert_eq!((world.grid.width(), world.grid.height()), (192, 192));
        assert_eq!(world.grid.cells().count(), 4 * 96 * 96);
    }

    #[test]
    fn starting_farm_is_sixteen_by_sixteen() {
        let world = WorldGen {
            seed: 2,
            style: TerrainStyle::Rolling,
        }
        .generate();
        let owned = world
            .grid
            .cells()
            .filter(|cell| world.grid.owner(*cell) == OwnerId::Player)
            .count();
        assert_eq!(owned, (START_FARM_SIZE * START_FARM_SIZE) as usize);
        let town = world
            .grid
            .cells()
            .filter(|cell| world.grid.owner(*cell) == OwnerId::Town)
            .count();
        assert_eq!(town, (TOWN_PLOT_SIZE * TOWN_PLOT_SIZE) as usize);
    }

    #[test]
    fn fenced_farm_starts_with_three_usable_plots_and_room_to_expand() {
        use crate::{
            BuildTool, FieldBounds, LAND_PRICE, PlotCoord, SimCommand, preview_command, step,
        };
        for style in [TerrainStyle::Flat, TerrainStyle::Rolling] {
            let mut world = WorldGen { seed: 1, style }.generate();
            let origin = (world.width - START_FARM_SIZE) / 2;
            let plot = origin / PLOT_SIZE;
            let homestead = CellCoord::new(origin + 3, origin + 3);
            assert_eq!(world.grid.owner(homestead), OwnerId::Player);
            assert_eq!(world.grid.feature(homestead), Some(CellObject::Building(0)));
            let yard = CellCoord::new(origin, origin);
            let adjacent_plot = CellCoord::new(origin + PLOT_SIZE, origin);
            let road = SimCommand::BuildPath {
                tool: BuildTool::PavedRoad,
                cells: vec![yard, adjacent_plot],
            };
            let preview = preview_command(&world, &road);
            assert_eq!(preview.valid_cells, [adjacent_plot]);
            assert_eq!(preview.invalid_cells, [yard]);
            let blocked_road = SimCommand::BuildPath {
                tool: BuildTool::PavedRoad,
                cells: vec![yard],
            };
            assert!(step(&mut world, &[blocked_road]).is_empty());
            let demolition = SimCommand::Bulldoze {
                origin: homestead,
                size: [1, 1].into(),
            };
            assert_eq!(
                preview_command(&world, &demolition).invalid_cells,
                [homestead]
            );
            assert!(step(&mut world, &[demolition]).is_empty());

            let edge = origin + START_FARM_SIZE;
            for y in origin - 1..=edge {
                for x in origin - 1..=edge {
                    if x == origin - 1 || x == edge || y == origin - 1 || y == edge {
                        assert_eq!(
                            world.grid.feature(CellCoord::new(x, y)),
                            Some(CellObject::Fence)
                        );
                    }
                }
            }
            for (dx, dy) in [(1, 0), (0, 1), (1, 1)] {
                let bounds = FieldBounds::standard_plot(PlotCoord::new(plot + dx, plot + dy));
                assert_eq!(
                    preview_command(&world, &SimCommand::CreateField { bounds })
                        .valid_cells
                        .len(),
                    64,
                );
                step(&mut world, &[SimCommand::CreateField { bounds }]);
            }
            assert_eq!(world.fields().len(), 3);
            world.cash = LAND_PRICE;
            let buy = SimCommand::BuyLand {
                plot: PlotCoord::new(plot + 2, plot),
            };
            assert_eq!(preview_command(&world, &buy).valid_cells.len(), 64);
        }
    }

    #[test]
    fn water_exists_in_both_styles() {
        for style in [TerrainStyle::Flat, TerrainStyle::Rolling] {
            let world = WorldGen { seed: 3, style }.generate();
            let water = world
                .grid
                .cells()
                .any(|cell| world.grid.terrain(cell) == TerrainKind::Water);
            assert!(water, "{style:?} has no water");
        }
    }

    #[test]
    fn same_seed_replays_identically() {
        let generator = WorldGen {
            seed: 77,
            style: TerrainStyle::Rolling,
        };
        assert_eq!(
            generator.generate().state_hash(),
            generator.generate().state_hash()
        );
    }

    #[test]
    fn groves_add_trees_without_covering_water_or_settlements() {
        for style in [TerrainStyle::Flat, TerrainStyle::Rolling] {
            let world = WorldGen { seed: 1, style }.generate();
            let trees: Vec<_> = world
                .grid
                .cells()
                .filter(|&cell| world.grid.feature(cell) == Some(CellObject::Tree))
                .collect();
            assert!(
                (880..1920).contains(&trees.len()),
                "{style:?}: {}",
                trees.len()
            );
            assert!(trees.into_iter().all(|cell| {
                world.grid.ground(cell) == TerrainKind::Grass
                    && world.grid.owner(cell) == OwnerId::Unowned
            }));
        }
    }
}
