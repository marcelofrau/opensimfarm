use crate::{CellCoord, CellObject, OwnerId, Rng, TerrainKind, WorldState};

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
        let mut world = WorldState::new(self.seed);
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
                0..=7 => world.grid.set_terrain(cell, TerrainKind::Tree),
                8..=11 => world.grid.set_terrain(cell, TerrainKind::Rock),
                _ => {}
            }
        }

        let farm_x = (width - START_FARM_SIZE) / 2;
        let farm_y = (height - START_FARM_SIZE) / 2;
        for y in farm_y..farm_y + START_FARM_SIZE {
            for x in farm_x..farm_x + START_FARM_SIZE {
                let cell = CellCoord::new(x, y);
                world.grid.set_terrain(cell, TerrainKind::BareSoil);
                world.grid.set_owner(cell, OwnerId::Player);
                world.grid.set_moisture(cell, 128);
            }
        }

        let homestead = CellCoord::new(farm_x, farm_y);
        world
            .grid
            .set_object(homestead, Some(CellObject::Building(0)));

        let town_x = farm_x + START_FARM_SIZE;
        for y in farm_y..farm_y + TOWN_PLOT_SIZE {
            for x in town_x..town_x + TOWN_PLOT_SIZE {
                let cell = CellCoord::new(x, y);
                world.grid.set_terrain(cell, TerrainKind::Grass);
                world.grid.set_owner(cell, OwnerId::Town);
            }
        }
        let town_hall = CellCoord::new(town_x, farm_y);
        world
            .grid
            .set_object(town_hall, Some(CellObject::Building(1)));

        world
    }
}

fn collect_cells(world: &WorldState) -> Vec<CellCoord> {
    world.grid.cells().collect()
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
    use crate::DEFAULT_MAP_SIZE;

    #[test]
    fn default_grid_is_ninety_six_by_ninety_six() {
        let world = WorldGen {
            seed: 1,
            style: TerrainStyle::Flat,
        }
        .generate();
        assert_eq!(world.grid.width(), DEFAULT_MAP_SIZE);
        assert_eq!(world.grid.height(), DEFAULT_MAP_SIZE);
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
}
