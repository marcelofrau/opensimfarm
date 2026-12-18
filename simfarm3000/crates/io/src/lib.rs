mod replay;

pub use replay::{Replay, ReplayError, ReplayOrder, parse_replay, verify_replay};
pub use sf3k_sim::CURRENT_FORMAT_VERSION;

use std::fmt;

use serde::{Deserialize, Serialize};
use sf3k_sim::WorldState;

pub const MAGIC: [u8; 4] = *b"SF3K";
pub const HEADER_LEN: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveMeta {
    pub format_version: u32,
    pub seed: u64,
    pub tick: u64,
    pub width: u32,
    pub height: u32,
    pub cash: i64,
    pub blob_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    BadMagic,
    UnsupportedFutureVersion { found: u32, supported: u32 },
    UnsupportedOldVersion { found: u32, supported: u32 },
    BadLength,
    Encode(String),
    Decode(String),
    HashMismatch,
    MetadataMismatch,
    InvalidGrid,
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic => write!(f, "not an .sfarm file"),
            Self::UnsupportedFutureVersion { found, supported } => {
                write!(
                    f,
                    "save version {found} is newer than supported {supported}"
                )
            }
            Self::UnsupportedOldVersion { found, supported } => {
                write!(
                    f,
                    "save version {found} is older than supported {supported}"
                )
            }
            Self::BadLength => write!(f, "truncated or padded .sfarm file"),
            Self::Encode(reason) => write!(f, "encode failed: {reason}"),
            Self::Decode(reason) => write!(f, "decode failed: {reason}"),
            Self::HashMismatch => write!(f, "state blob hash mismatch"),
            Self::MetadataMismatch => write!(f, "metadata does not match state blob"),
            Self::InvalidGrid => write!(f, "grid dimensions or field references are inconsistent"),
        }
    }
}

impl std::error::Error for SaveError {}

pub fn parse_meta(yaml: &str) -> Result<SaveMeta, SaveError> {
    noyalib::from_str(yaml).map_err(|e| SaveError::Decode(e.to_string()))
}

pub fn assemble(meta: &SaveMeta, blob: &[u8]) -> Result<Vec<u8>, SaveError> {
    if blake3::hash(blob).to_hex().to_string() != meta.blob_hash {
        return Err(SaveError::HashMismatch);
    }
    let yaml = noyalib::to_string(meta).map_err(|e| SaveError::Encode(e.to_string()))?;
    if yaml.len() > u32::MAX as usize || blob.len() > u32::MAX as usize {
        return Err(SaveError::BadLength);
    }
    let mut bytes = Vec::with_capacity(HEADER_LEN + yaml.len() + blob.len());
    bytes.extend_from_slice(&MAGIC);
    bytes.extend_from_slice(&meta.format_version.to_le_bytes());
    bytes.extend_from_slice(&(yaml.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(blob.len() as u32).to_le_bytes());
    bytes.extend_from_slice(yaml.as_bytes());
    bytes.extend_from_slice(blob);
    Ok(bytes)
}

pub fn save(world: &WorldState) -> Result<Vec<u8>, SaveError> {
    let blob = world
        .encode_state()
        .map_err(|e| SaveError::Encode(e.to_string()))?;
    let meta = SaveMeta {
        format_version: world.format_version,
        seed: world.seed,
        tick: world.tick,
        width: world.width,
        height: world.height,
        cash: world.cash,
        blob_hash: blake3::hash(&blob).to_hex().to_string(),
    };
    assemble(&meta, &blob)
}

pub fn load(bytes: &[u8]) -> Result<(SaveMeta, WorldState), SaveError> {
    if bytes.len() < HEADER_LEN {
        return Err(SaveError::BadLength);
    }
    if bytes[..4] != MAGIC {
        return Err(SaveError::BadMagic);
    }
    let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    if version > CURRENT_FORMAT_VERSION {
        return Err(SaveError::UnsupportedFutureVersion {
            found: version,
            supported: CURRENT_FORMAT_VERSION,
        });
    }
    if version == 0 {
        return Err(SaveError::UnsupportedOldVersion {
            found: version,
            supported: CURRENT_FORMAT_VERSION,
        });
    }
    let yaml_len = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let bin_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let expected = HEADER_LEN
        .checked_add(yaml_len)
        .and_then(|n| n.checked_add(bin_len))
        .ok_or(SaveError::BadLength)?;
    if bytes.len() != expected {
        return Err(SaveError::BadLength);
    }

    let yaml = std::str::from_utf8(&bytes[HEADER_LEN..HEADER_LEN + yaml_len])
        .map_err(|_| SaveError::Decode("metadata is not UTF-8".to_owned()))?;
    let meta: SaveMeta = noyalib::from_str(yaml).map_err(|e| SaveError::Decode(e.to_string()))?;
    let blob = &bytes[HEADER_LEN + yaml_len..];
    if blake3::hash(blob).to_hex().to_string() != meta.blob_hash {
        return Err(SaveError::HashMismatch);
    }
    let world: WorldState =
        WorldState::decode_state(version, blob).map_err(|e| SaveError::Decode(e.to_string()))?;
    if meta.format_version != version
        || world.format_version != version
        || meta.seed != world.seed
        || meta.tick != world.tick
        || meta.width != world.width
        || meta.height != world.height
        || meta.cash != world.cash
    {
        return Err(SaveError::MetadataMismatch);
    }
    if !world.has_consistent_grid() {
        return Err(SaveError::InvalidGrid);
    }
    Ok((meta, world))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf3k_sim::{TerrainStyle, WorldGen};

    fn sample_world() -> WorldState {
        WorldGen {
            seed: 42,
            style: TerrainStyle::Rolling,
        }
        .generate()
    }

    #[test]
    fn header_contract() {
        assert_eq!(MAGIC, [0x53, 0x46, 0x33, 0x4B]);
        assert_eq!(HEADER_LEN, 4 + 4 + 4 + 4);
        assert_eq!(CURRENT_FORMAT_VERSION, 8);
    }

    #[test]
    fn roundtrip_preserves_state_hash() {
        let world = sample_world();
        let bytes = save(&world).expect("save");
        let (meta, loaded) = load(&bytes).expect("load");
        assert_eq!(meta.format_version, CURRENT_FORMAT_VERSION);
        assert_eq!(world.state_hash(), loaded.state_hash());
        assert_eq!(bytes, save(&loaded).expect("re-save"));
    }

    #[test]
    fn resumes_on_the_same_tick_after_a_save_before_the_day_boundary() {
        let mut original = sample_world();
        original.advance_ticks(sf3k_sim::TICKS_PER_DAY - 1);
        let (_, mut loaded) = load(&save(&original).unwrap()).unwrap();
        assert_eq!(loaded.date(), original.date());
        loaded.advance_ticks(1);
        original.advance_ticks(1);
        assert_eq!(loaded.date().day_of_week, 2);
        assert_eq!(loaded.state_hash(), original.state_hash());
    }

    #[test]
    fn rejects_future_version_before_decoding() {
        let mut bytes = save(&sample_world()).expect("save");
        let future = CURRENT_FORMAT_VERSION + 1;
        bytes[4..8].copy_from_slice(&future.to_le_bytes());
        assert!(matches!(
            load(&bytes),
            Err(SaveError::UnsupportedFutureVersion { found, supported })
                if found == future && supported == CURRENT_FORMAT_VERSION
        ));
    }

    #[test]
    fn detects_corrupted_blob() {
        let mut bytes = save(&sample_world()).expect("save");
        let last = bytes.len() - 1;
        bytes[last] ^= 0xFF;
        assert_eq!(load(&bytes), Err(SaveError::HashMismatch));
    }

    #[test]
    fn rejects_bad_magic() {
        let mut bytes = save(&sample_world()).expect("save");
        bytes[0] = 0;
        assert_eq!(load(&bytes), Err(SaveError::BadMagic));
    }

    #[test]
    fn legacy_road_loads_and_clears_to_grass() {
        use sf3k_sim::{BuildTool, CellCoord, SimCommand, TerrainKind, WorldState, step};
        let cell = CellCoord::new(1, 1);
        let mut world = WorldState::new(1);
        world.format_version = 1;
        world.grid.set_terrain(cell, TerrainKind::PavedRoad);
        let bytes = save(&world).unwrap();
        let (_, mut loaded) = load(&bytes).unwrap();
        assert_eq!(save(&loaded).unwrap(), bytes);
        assert_eq!(loaded.grid.ground(cell), TerrainKind::Grass);
        step(
            &mut loaded,
            &[SimCommand::Bulldoze {
                origin: cell,
                size: [1, 1].into(),
            }],
        );
        assert_eq!(loaded.grid.feature(cell), None);
        assert_eq!(loaded.grid.terrain(cell), TerrainKind::Grass);
        step(
            &mut loaded,
            &[SimCommand::BuildPath {
                tool: BuildTool::PavedRoad,
                cells: vec![cell],
            }],
        );
        assert_eq!(load(&save(&loaded).unwrap()).unwrap().0.format_version, 2);
    }

    #[test]
    fn legacy_field_creation_upgrades_and_preserves_ids_after_reload() {
        use sf3k_sim::{FieldBounds, LAND_PRICE, PlotCoord, SimCommand, SimEvent, step};
        for version in [1, 2] {
            let mut world = WorldState::new(1);
            world.format_version = version;
            world.cash = 2 * LAND_PRICE;
            // Encode the historical layout independently, before the v3 fields were appended.
            let legacy = postcard::to_allocvec(&(
                version,
                world.seed,
                world.tick,
                world.width,
                world.height,
                world.cash,
                world.rng,
                &world.grid,
            ))
            .unwrap();
            let old = save(&world).unwrap();
            assert!(old.ends_with(&legacy));
            let (_, mut loaded) = load(&old).unwrap();
            assert_eq!(save(&loaded).unwrap(), old);

            let plot = PlotCoord::new(0, 0);
            let bounds = FieldBounds::standard_plot(plot);
            let events = step(
                &mut loaded,
                &[
                    SimCommand::BuyLand { plot },
                    SimCommand::CreateField { bounds },
                ],
            );
            assert!(events.contains(&SimEvent::FieldCreated { id: 1, bounds }));
            let (meta, mut restored) = load(&save(&loaded).unwrap()).unwrap();
            assert_eq!(meta.format_version, 3);
            assert_eq!(restored, loaded);
            let plot = PlotCoord::new(1, 0);
            let bounds = FieldBounds::standard_plot(plot);
            let events = step(
                &mut restored,
                &[
                    SimCommand::BuyLand { plot },
                    SimCommand::CreateField { bounds },
                ],
            );
            assert!(events.contains(&SimEvent::FieldCreated { id: 2, bounds }));
            restored.grid.set_field_id(bounds.origin, Some(99));
            assert_eq!(load(&save(&restored).unwrap()), Err(SaveError::InvalidGrid));
        }
    }

    #[test]
    fn closed_valve_survives_reload_and_only_drains_its_branch() {
        use sf3k_sim::{
            BuildTool, CellCoord, FieldBounds, LAND_PRICE, PlotCoord, SimCommand, SimEvent,
            TICKS_PER_DAY, TerrainKind, step,
        };
        let cell = CellCoord::new;
        let mut world = WorldState::new(47);
        world.format_version = 3;
        world.cash = 2 * LAND_PRICE;
        let left = PlotCoord::new(0, 1);
        let right = PlotCoord::new(2, 1);
        for plot in [left, right] {
            step(
                &mut world,
                &[
                    SimCommand::BuyLand { plot },
                    SimCommand::CreateField {
                        bounds: FieldBounds::standard_plot(plot),
                    },
                ],
            );
        }
        let v3 = save(&world).unwrap();
        assert_eq!(save(&load(&v3).unwrap().1).unwrap(), v3);

        let pump = cell(8, 7);
        let valve = cell(10, 8);
        let left_channel = cell(8, 9);
        let right_channel = cell(15, 8);
        let mut cells: Vec<_> = (8..=15).map(|x| cell(x, 8)).collect();
        cells.push(left_channel);
        world.grid.set_terrain(cell(8, 6), TerrainKind::Water);
        step(
            &mut world,
            &[SimCommand::BuildPath {
                tool: BuildTool::Ditch,
                cells,
            }],
        );
        assert!(world.grid.irrigated_channels().is_empty());
        assert_eq!(
            step(&mut world, &[SimCommand::InstallPump { cell: pump }]),
            [SimEvent::TileChanged { cell: pump }]
        );
        let all_wet = world.grid.irrigated_channels();
        assert!(all_wet.contains(&left_channel) && all_wet.contains(&right_channel));

        let close = SimCommand::SetValve {
            cell: valve,
            open: false,
        };
        assert_eq!(
            step(&mut world, std::slice::from_ref(&close)),
            [SimEvent::TileChanged { cell: valve }]
        );
        assert!(step(&mut world, &[close]).is_empty());
        let wet = world.grid.irrigated_channels();
        assert!(
            wet.contains(&left_channel) && !wet.contains(&right_channel) && !wet.contains(&valve)
        );
        world.advance_ticks(TICKS_PER_DAY - 1);
        let (meta, mut restored) = load(&save(&world).unwrap()).unwrap();
        assert_eq!(meta.format_version, 4);
        assert_eq!(restored.grid.irrigated_channels(), wet);
        assert_eq!(restored.grid.moisture(left.origin_cell()), 0);

        restored.advance_ticks(1);
        world.advance_ticks(1);
        assert_eq!(restored.state_hash(), world.state_hash());
        assert!(
            restored.grid.moisture(left.origin_cell())
                > restored.grid.moisture(right.origin_cell())
        );
        step(
            &mut restored,
            &[SimCommand::SetValve {
                cell: valve,
                open: true,
            }],
        );
        assert_eq!(restored.grid.irrigated_channels(), all_wet);
        restored
            .grid
            .set_terrain(cell(8, 6), TerrainKind::DryRiverbed);
        assert!(restored.grid.irrigated_channels().is_empty());
    }

    #[test]
    fn climate_controls_crop_heat_and_moisture_after_reload() {
        use sf3k_sim::{
            Climate, CornStage, FieldBounds, PlotCoord, SimCommand, TICKS_PER_DAY, step,
        };
        let run = |climate| {
            let generator = WorldGen {
                seed: 1,
                style: TerrainStyle::Rolling,
            };
            let mut world = generator.generate_in_climate(climate);
            world.cash = 100;
            let bounds = FieldBounds::standard_plot(PlotCoord::new(12, 12));
            step(
                &mut world,
                &[SimCommand::CreateField { bounds }, SimCommand::BuyCornSeed],
            );
            let field = world.fields()[0].id;
            step(&mut world, &[SimCommand::PlantCorn { field }]);
            world.advance_ticks(8 * TICKS_PER_DAY);
            let mut restored = load(&save(&world).unwrap()).unwrap().1;
            assert_eq!(restored.climate(), climate);
            assert_eq!(restored.forecast(0), climate.weather(1, 8));
            restored.advance_ticks(62 * TICKS_PER_DAY);
            world.advance_ticks(62 * TICKS_PER_DAY);
            assert_eq!(restored.state_hash(), world.state_hash());
            (
                restored.corn_stage(field),
                restored.grid.moisture(bounds.origin),
            )
        };
        let (arid_stage, arid_water) = run(Climate::Arid);
        let (northern_stage, northern_water) = run(Climate::Northern);
        assert_eq!(arid_stage, Some(CornStage::Growing));
        assert_eq!(northern_stage, Some(CornStage::Seedling));
        assert_ne!(arid_water, northern_water);
    }

    #[test]
    fn corn_cycle_reloads_midseason_and_cannot_harvest_or_sell_twice() {
        use sf3k_sim::{
            CornStage, FieldBounds, LAND_PRICE, PlotCoord, Rejection, SimCommand, SimEvent,
            TICKS_PER_DAY, step,
        };
        let mut world = WorldState::new(1);
        world.format_version = 4;
        world.cash = LAND_PRICE + 100;
        let plot = PlotCoord::new(0, 0);
        let bounds = FieldBounds::standard_plot(plot);
        step(
            &mut world,
            &[
                SimCommand::BuyLand { plot },
                SimCommand::CreateField { bounds },
            ],
        );
        let older = save(&world).unwrap();
        assert_eq!(save(&load(&older).unwrap().1).unwrap(), older);
        let field = world.fields()[0].id;
        let plant = SimCommand::PlantCorn { field };
        let harvest = SimCommand::HarvestCorn { field };
        let sell = SimCommand::SellCorn { units: 64 };
        let reject = |world: &mut WorldState, command, reason| {
            let before = world.state_hash();
            assert_eq!(
                step(world, &[command]),
                [SimEvent::CommandRejected { reason }]
            );
            assert_eq!(world.state_hash(), before);
        };
        reject(&mut world, plant.clone(), Rejection::NoCornSeed);
        world.advance_ticks(140 * TICKS_PER_DAY);
        step(&mut world, &[SimCommand::BuyCornSeed, plant.clone()]);
        assert_eq!(world.format_version, CURRENT_FORMAT_VERSION);
        assert_eq!(world.cash, 20);
        assert_eq!(world.corn_inventory(), (0, 0));
        assert_eq!(world.corn_stage(field), Some(CornStage::Seedling));
        reject(&mut world, plant, Rejection::AlreadyPlanted);
        reject(&mut world, harvest.clone(), Rejection::CornNotRipe);
        world.advance_ticks(14 * TICKS_PER_DAY);
        assert_eq!(world.corn_stage(field), Some(CornStage::Growing));
        let mut legacy = world.clone();
        legacy.format_version = 5;
        let legacy_bytes = save(&legacy).unwrap();
        let mut restored = load(&legacy_bytes).unwrap().1;
        assert_eq!(restored.climate(), sf3k_sim::Climate::Temperate);
        assert_eq!(save(&restored).unwrap(), legacy_bytes);
        let mut current = load(&save(&world).unwrap()).unwrap().1;
        world.advance_ticks(14 * TICKS_PER_DAY);
        for expected in [CornStage::Mature, CornStage::Ripe] {
            restored.advance_ticks(7 * TICKS_PER_DAY);
            assert_eq!(restored.corn_stage(field), Some(expected));
        }
        current.advance_ticks(14 * TICKS_PER_DAY);
        assert_eq!(current.state_hash(), world.state_hash());
        assert_eq!(
            step(&mut restored, std::slice::from_ref(&harvest)),
            [SimEvent::CornStored { field, units: 64 }]
        );
        assert_eq!(restored.corn_stage(field), None);
        assert_eq!(restored.corn_inventory(), (0, 64));
        assert_eq!(restored.cash, 20);
        reject(&mut restored, harvest, Rejection::CornNotRipe);
        assert_eq!(
            step(&mut restored, std::slice::from_ref(&sell)),
            [SimEvent::CashChanged { delta: 256 }]
        );
        assert_eq!(restored.corn_inventory(), (0, 0));
        assert_eq!(restored.cash, 276);
        reject(&mut restored, sell, Rejection::InvalidCornSale);
    }

    #[test]
    fn agronomy_frost_seasons_and_ditches_survive_v7_reload() {
        use sf3k_sim::{
            BuildTool, CellCoord, Climate, FieldBounds, PlotCoord, Season, SimCommand,
            TICKS_PER_DAY, WaterAlert, step,
        };
        let mut world = WorldGen {
            seed: 1,
            style: TerrainStyle::Rolling,
        }
        .generate_in_climate(Climate::Northern);
        world.cash = 500;
        let bounds = FieldBounds::standard_plot(PlotCoord::new(12, 12));
        step(
            &mut world,
            &[SimCommand::CreateField { bounds }, SimCommand::BuyCornSeed],
        );
        let field = world.fields()[0].id;
        // Place one dry border ditch beside the field to verify border ditch counting
        let border = CellCoord::new(bounds.origin.x - 1, bounds.origin.y);
        step(
            &mut world,
            &[
                SimCommand::BuildPath {
                    tool: BuildTool::Ditch,
                    cells: vec![border],
                },
                SimCommand::PlantCorn { field },
            ],
        );
        assert_eq!(world.season(), Season::Winter);

        // Save/reload v6 legacy compatibility check
        let mut v6 = world.clone();
        v6.format_version = 6;
        let v6_bytes = save(&v6).unwrap();
        assert_eq!(save(&load(&v6_bytes).unwrap().1).unwrap(), v6_bytes);

        // Advance 2 weeks in Northern winter (frost + heat deficit accumulate)
        world.advance_ticks(14 * TICKS_PER_DAY);
        let agro_mid = *world.field_agronomy(field).expect("agronomy tracked");
        assert!(agro_mid.frost_hits > 0, "northern winter should trigger frost");
        assert!(agro_mid.heat_deficit > 0);
        assert_eq!(agro_mid.ditches.empty, 1);
        assert_eq!(agro_mid.ditches.full, 0);

        // Save after week 2, reload v7, and run weeks 3-5 vs continuous
        let bytes = save(&world).unwrap();
        let (meta, mut reloaded) = load(&bytes).unwrap();
        assert_eq!(meta.format_version, CURRENT_FORMAT_VERSION);
        assert_eq!(reloaded.field_agronomy(field), Some(&agro_mid));
        for _ in 0..3 {
            world.advance_ticks(7 * TICKS_PER_DAY);
            reloaded.advance_ticks(7 * TICKS_PER_DAY);
            assert_eq!(reloaded.field_agronomy(field), world.field_agronomy(field));
            assert_eq!(reloaded.state_hash(), world.state_hash());
        }

        // Verify full 4-season year cycle & arid dry alert
        let mut arid = WorldGen {
            seed: 2,
            style: TerrainStyle::Rolling,
        }
        .generate_in_climate(Climate::Arid);
        arid.cash = 500;
        step(
            &mut arid,
            &[
                SimCommand::CreateField { bounds },
                SimCommand::BuyCornSeed,
                SimCommand::PlantCorn { field: 1 },
            ],
        );
        // Zero moisture in Arid without ditches triggers Dry alert after day 1
        for cell in bounds.cells() {
            arid.grid.set_moisture(cell, 0);
        }
        arid.advance_ticks(TICKS_PER_DAY);
        assert_eq!(
            arid.field_agronomy(1).unwrap().water_alert,
            WaterAlert::Dry
        );
        let seen_seasons: Vec<Season> = [0_u64, 56, 140, 224]
            .into_iter()
            .map(|days| {
                let mut probe = WorldState::new(1);
                probe.advance_ticks(days * TICKS_PER_DAY);
                probe.season()
            })
            .collect();
        assert_eq!(
            seen_seasons,
            vec![Season::Winter, Season::Spring, Season::Summer, Season::Autumn]
        );
    }

    #[test]
    fn fertility_treatments_toxicity_and_v7_compat_survive_v8_reload() {
        use sf3k_sim::{
            FieldBounds, Rejection, SimCommand, SimEvent, TICKS_PER_DAY, TerrainStyle,
            TreatmentKind, WorldGen, step,
        };

        let mut world = WorldGen {
            seed: 5,
            style: TerrainStyle::Rolling,
        }
        .generate();
        let origin = world
            .grid
            .cells()
            .find(|&cell| {
                let bounds = FieldBounds {
                    origin: cell,
                    size: [8, 8].into(),
                };
                sf3k_sim::preview_command(&world, &SimCommand::CreateField { bounds })
                    .rejection
                    .is_none()
            })
            .expect("starting plot available");
        let bounds = FieldBounds {
            origin,
            size: [8, 8].into(),
        };
        world.cash = 1_000;

        step(
            &mut world,
            &[
                SimCommand::CreateField { bounds },
                SimCommand::BuyCornSeed,
                SimCommand::PlantCorn { field: 1 },
            ],
        );

        // Verify v7 legacy save compatibility round-trips byte-for-byte
        let mut v7 = world.clone();
        v7.format_version = 7;
        let v7_bytes = save(&v7).unwrap();
        assert_eq!(save(&load(&v7_bytes).unwrap().1).unwrap(), v7_bytes);

        // Advance 3 weeks -> NPK drains below starting levels (180/160/160)
        world.advance_ticks(21 * TICKS_PER_DAY);
        let depleted = *world.field_soil(1).expect("field soil tracked");
        assert!(depleted.nitrogen < 180);

        // Reject treatment on unknown field without touching cash
        let cash_before = world.cash;
        let rejected = step(
            &mut world,
            &[SimCommand::ApplyTreatment {
                field: 99,
                treatment: TreatmentKind::Fertilizer,
            }],
        );
        assert_eq!(
            rejected,
            vec![SimEvent::CommandRejected {
                reason: Rejection::UnknownField
            }]
        );
        assert_eq!(world.cash, cash_before);

        // Apply Fertilizer + Pesticide + Herbicide -> refills NPK=255, adds 64 toxicity (>52 alert)
        let events = step(
            &mut world,
            &[
                SimCommand::ApplyTreatment {
                    field: 1,
                    treatment: TreatmentKind::Fertilizer,
                },
                SimCommand::ApplyTreatment {
                    field: 1,
                    treatment: TreatmentKind::Pesticide,
                },
                SimCommand::ApplyTreatment {
                    field: 1,
                    treatment: TreatmentKind::Herbicide,
                },
            ],
        );
        assert!(events.contains(&SimEvent::TreatmentApplied {
            field: 1,
            treatment: TreatmentKind::Fertilizer,
            cost: 50,
        }));
        assert_eq!(world.cash, cash_before - 170);
        let treated = *world.field_soil(1).unwrap();
        assert_eq!((treated.nitrogen, treated.phosphorus, treated.potassium), (255, 255, 255));
        assert_eq!(treated.toxicity, 64);
        assert!(world.field_alerts(1).unwrap().toxic);

        // Save v8, reload, and verify continuous == reloaded across 14 more days (toxicity decays!)
        let bytes = save(&world).unwrap();
        let (meta, mut reloaded) = load(&bytes).unwrap();
        assert_eq!(meta.format_version, CURRENT_FORMAT_VERSION);
        assert_eq!(reloaded.field_soil(1), Some(&treated));
        world.advance_ticks(14 * TICKS_PER_DAY);
        reloaded.advance_ticks(14 * TICKS_PER_DAY);
        assert_eq!(reloaded.field_soil(1), world.field_soil(1));
        assert_eq!(reloaded.state_hash(), world.state_hash());
        assert!(reloaded.field_soil(1).unwrap().toxicity < treated.toxicity);
    }
}
