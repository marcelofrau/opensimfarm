use std::collections::BTreeMap;

use glam::UVec2;
use serde::{Deserialize, Serialize};

use crate::{
    AgronomyProfile, BorderDitches, CellCoord, CellObject, Climate, DEFAULT_MAP_SIZE, FieldAlerts,
    FieldAgronomy, FieldBounds, FieldId, OwnerId, PLOT_SIZE, PlotCoord, Rng, SoilHealth,
    TerrainKind, TreatmentKind, WeekInputs, WorldGrid, advance_week, apply_crop_rotation,
    apply_frost, apply_treatment, daily_soil_recovery, evaluate_field_alerts, evaluate_water_alert,
    roll_infestation_pressures, weekly_soil_step,
};

use crate::crops::{CornStage, CornStock};

pub const CURRENT_FORMAT_VERSION: u32 = 8;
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
    InstallPump {
        cell: CellCoord,
    },
    SetValve {
        cell: CellCoord,
        open: bool,
    },
    BuyCornSeed,
    PlantCorn {
        field: FieldId,
    },
    HarvestCorn {
        field: FieldId,
    },
    SellCorn {
        units: u32,
    },
    ApplyTreatment {
        field: FieldId,
        treatment: TreatmentKind,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SimEvent {
    TileChanged { cell: CellCoord },
    CashChanged { delta: i64 },
    FieldCreated { id: FieldId, bounds: FieldBounds },
    LandBought { plot: PlotCoord },
    FieldRemoved { id: FieldId },
    CommandRejected { reason: Rejection },
    CornPlanted { field: FieldId },
    CornStored { field: FieldId, units: u32 },
    TreatmentApplied {
        field: FieldId,
        treatment: TreatmentKind,
        cost: i64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rejection {
    OutsideMap,
    AlreadyOwned,
    InsufficientFunds,
    InvalidFieldSize,
    NotPlayerLand,
    FieldOverlap,
    ObstructedField,
    FieldIdsExhausted,
    PumpNeedsWater,
    PumpSiteOccupied,
    ValveNeedsDitch,
    UnknownField,
    AlreadyPlanted,
    NoCornSeed,
    CornNotRipe,
    InvalidCornSale,
    StockOverflow,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolPreview {
    pub valid_cells: Vec<CellCoord>,
    pub invalid_cells: Vec<CellCoord>,
    pub total_cost: i64,
    pub path: Vec<CellCoord>,
    pub rejection: Option<Rejection>,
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
    fields: Vec<Field>,
    next_field_id: FieldId,
    corn: CornStock,
    pub(crate) climate: Climate,
    agronomy: BTreeMap<FieldId, FieldAgronomy>,
    soil: BTreeMap<FieldId, SoilHealth>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Field {
    pub id: FieldId,
    pub bounds: FieldBounds,
}

// Frozen Postcard layout shared by v1 and v2.
#[derive(Serialize, Deserialize)]
struct LegacyWorld<Grid> {
    format_version: u32,
    seed: u64,
    tick: u64,
    width: u32,
    height: u32,
    cash: i64,
    rng: Rng,
    grid: Grid,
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
            fields: Vec::new(),
            next_field_id: 1,
            corn: CornStock::default(),
            climate: Climate::default(),
            agronomy: BTreeMap::new(),
            soil: BTreeMap::new(),
        }
    }

    pub fn state_hash(&self) -> [u8; 32] {
        let bytes = self
            .encode_state()
            .expect("WorldState serialization cannot fail");
        blake3::hash(&bytes).into()
    }

    pub fn encode_state(&self) -> postcard::Result<Vec<u8>> {
        if self.format_version >= 8 {
            return postcard::to_allocvec(self);
        }
        let legacy = LegacyWorld {
            format_version: self.format_version,
            seed: self.seed,
            tick: self.tick,
            width: self.width,
            height: self.height,
            cash: self.cash,
            rng: self.rng,
            grid: &self.grid,
        };
        if self.format_version == 7 {
            postcard::to_allocvec(&(
                legacy,
                &self.fields,
                self.next_field_id,
                &self.corn,
                self.climate,
                &self.agronomy,
            ))
        } else if self.format_version == 6 {
            postcard::to_allocvec(&(
                legacy,
                &self.fields,
                self.next_field_id,
                &self.corn,
                self.climate,
            ))
        } else if self.format_version == 5 {
            postcard::to_allocvec(&(legacy, &self.fields, self.next_field_id, &self.corn))
        } else if self.format_version >= 3 {
            postcard::to_allocvec(&(legacy, &self.fields, self.next_field_id))
        } else {
            postcard::to_allocvec(&legacy)
        }
    }

    pub fn decode_state(version: u32, bytes: &[u8]) -> postcard::Result<Self> {
        if version >= 8 {
            return postcard::from_bytes(bytes);
        }
        let (legacy, fields, next_field_id, corn, climate, agronomy): (
            LegacyWorld<WorldGrid>,
            Vec<Field>,
            FieldId,
            CornStock,
            Climate,
            BTreeMap<FieldId, FieldAgronomy>,
        ) = match version {
            7 => postcard::from_bytes(bytes)?,
            6 => {
                let (legacy, fields, next_field_id, corn, climate) = postcard::from_bytes(bytes)?;
                (legacy, fields, next_field_id, corn, climate, BTreeMap::new())
            }
            5 => {
                let (legacy, fields, next_field_id, corn) = postcard::from_bytes(bytes)?;
                (
                    legacy,
                    fields,
                    next_field_id,
                    corn,
                    Climate::default(),
                    BTreeMap::new(),
                )
            }
            3..=4 => {
                let (legacy, fields, next_field_id) = postcard::from_bytes(bytes)?;
                (
                    legacy,
                    fields,
                    next_field_id,
                    CornStock::default(),
                    Climate::default(),
                    BTreeMap::new(),
                )
            }
            _ => (
                postcard::from_bytes(bytes)?,
                Vec::new(),
                1,
                CornStock::default(),
                Climate::default(),
                BTreeMap::new(),
            ),
        };
        Ok(Self {
            format_version: legacy.format_version,
            seed: legacy.seed,
            tick: legacy.tick,
            width: legacy.width,
            height: legacy.height,
            cash: legacy.cash,
            rng: legacy.rng,
            grid: legacy.grid,
            fields,
            next_field_id,
            corn,
            climate,
            agronomy,
            soil: BTreeMap::new(),
        })
    }

    pub fn fields(&self) -> &[Field] {
        &self.fields
    }

    pub fn climate(&self) -> Climate {
        self.climate
    }

    pub fn field(&self, id: FieldId) -> Option<&Field> {
        self.fields
            .binary_search_by_key(&id, |field| field.id)
            .ok()
            .map(|index| &self.fields[index])
    }

    pub fn has_consistent_grid(&self) -> bool {
        self.grid.has_dimensions(self.width, self.height)
            && (self.format_version < 3 || self.has_consistent_fields())
            && self.corn.crops.iter().all(|(&id, corn)| {
                self.field(id).is_some() && corn.planted_day <= self.tick / crate::TICKS_PER_DAY
            })
    }

    pub fn corn_stage(&self, field: FieldId) -> Option<CornStage> {
        self.corn.crops.get(&field).map(|corn| corn.stage)
    }

    pub fn corn_inventory(&self) -> (u32, u32) {
        (self.corn.seeds, self.corn.harvested)
    }

    pub fn field_agronomy(&self, field: FieldId) -> Option<&FieldAgronomy> {
        self.agronomy.get(&field)
    }

    pub fn field_soil(&self, field: FieldId) -> Option<&SoilHealth> {
        self.soil.get(&field)
    }

    pub fn field_alerts(&self, field: FieldId) -> Option<FieldAlerts> {
        let record = self.field(field)?;
        let soil = self.soil.get(&field).copied().unwrap_or_default();
        let ditches = self.field_border_ditches(field).unwrap_or_default();
        let cells = record.bounds.cells();
        let total: u32 = cells
            .iter()
            .map(|&cell| u32::from(self.grid.moisture(cell)))
            .sum();
        let scaled_moisture = (total / cells.len().max(1) as u32) as u8 / 4;
        Some(evaluate_field_alerts(
            &AgronomyProfile::reference_corn(),
            &soil,
            scaled_moisture,
            ditches,
        ))
    }

    pub fn field_border_ditches(&self, field: FieldId) -> Option<BorderDitches> {
        let record = self.field(field)?;
        let channels = self.grid.irrigated_channels();
        Some(self.grid.border_ditches(record.bounds, &channels))
    }

    fn has_consistent_fields(&self) -> bool {
        self.next_field_id > 0
            && self.fields.windows(2).all(|pair| pair[0].id < pair[1].id)
            && self.fields.iter().all(|field| {
                field.id > 0
                    && field.id < self.next_field_id
                    && field.bounds.size == UVec2::splat(PLOT_SIZE)
                    && field.bounds.in_bounds(self.width, self.height)
                    && field.bounds.cells().into_iter().all(|cell| {
                        self.grid.field_id(cell) == Some(field.id)
                            && self.grid.owner(cell) == OwnerId::Player
                    })
            })
            && self.grid.cells().all(|cell| {
                self.grid.field_id(cell).is_none_or(|id| {
                    self.field(id)
                        .is_some_and(|field| field.bounds.contains(cell))
                })
            })
    }

    pub(crate) fn update_field_moisture(&mut self, days: std::ops::RangeInclusive<u64>) {
        let channels = self.grid.irrigated_channels();
        let corn_profile = AgronomyProfile::reference_corn();
        for field in &self.fields {
            let cells = field.bounds.cells();
            let ditches = self.grid.border_ditches(field.bounds, &channels);
            let irrigated = ditches.full > 0;
            for day in days.clone() {
                let weather = self.climate.weather(self.seed, day);
                let gain = 8 * weather.rain_class + if irrigated { 20 } else { 0 };
                let evaporation = if weather.temperature_f >= 80 { 6 } else { 3 };
                let change = i16::from(gain) - evaporation;
                for &cell in &cells {
                    let moisture = i16::from(self.grid.moisture(cell)) + change;
                    self.grid.set_moisture(cell, moisture.clamp(0, 255) as u8);
                }
                if day.is_multiple_of(2) {
                    daily_soil_recovery(self.soil.entry(field.id).or_default());
                }
                if self.corn.crops.contains_key(&field.id) {
                    let total: u32 = cells
                        .iter()
                        .map(|&cell| u32::from(self.grid.moisture(cell)))
                        .sum();
                    let avg_moisture = (total / cells.len() as u32) as u8;
                    let scaled_moisture = avg_moisture / 4;
                    let agro = self.agronomy.entry(field.id).or_default();
                    agro.ditches = ditches;
                    agro.moisture = scaled_moisture;
                    agro.water_alert =
                        evaluate_water_alert(&corn_profile, scaled_moisture, ditches);
                    apply_frost(agro, &corn_profile, weather.temperature_f);
                    if day.is_multiple_of(crate::calendar::DAYS_PER_WEEK) {
                        self.corn.grow_week(
                            field.id,
                            self.climate,
                            self.seed,
                            day,
                            avg_moisture,
                        );
                        let soil = self.soil.entry(field.id).or_default();
                        let fertility = weekly_soil_step(soil, &corn_profile);
                        advance_week(
                            agro,
                            &corn_profile,
                            WeekInputs {
                                temperature_f: weather.temperature_f,
                                moisture: scaled_moisture,
                                ditches,
                                fertility,
                                pests: soil.pests,
                                weeds: soil.weeds,
                                disease: soil.disease,
                                toxicity: soil.toxicity,
                                rng_sample_5bit: 0,
                            },
                        );
                    }
                }
            }
        }
    }
}

/// Pure query used while dragging. Never mutates world state.
pub fn preview_command(world: &WorldState, command: &SimCommand) -> ToolPreview {
    // shortcut: tool cost tables arrive with catalogs in M2; only land price is fixed today.
    match command {
        SimCommand::BuildPath { tool, cells } => {
            let (valid_cells, invalid_cells) = cells
                .iter()
                .copied()
                .partition(|&cell| can_build_path(world, *tool, cell));
            ToolPreview {
                path: cells.clone(),
                valid_cells,
                invalid_cells,
                ..Default::default()
            }
        }
        SimCommand::Bulldoze { origin, size } => {
            let mut cells = Vec::new();
            if size.x <= MAX_BULLDOZE_EXTENT
                && size.y <= MAX_BULLDOZE_EXTENT
                && origin.x.checked_add(size.x).is_some()
                && origin.y.checked_add(size.y).is_some()
            {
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
                ..Default::default()
            }
        }
        SimCommand::BuyLand { plot } => {
            if !plot.in_bounds(world.grid.width(), world.grid.height()) {
                return area_preview(Vec::new(), 0, Some(Rejection::OutsideMap));
            }
            let cells = FieldBounds::standard_plot(*plot).cells();
            let rejection = if cells
                .iter()
                .any(|&cell| world.grid.owner(cell) != OwnerId::Unowned)
            {
                Some(Rejection::AlreadyOwned)
            } else if world.cash < LAND_PRICE {
                Some(Rejection::InsufficientFunds)
            } else {
                None
            };
            area_preview(cells, LAND_PRICE, rejection)
        }
        SimCommand::CreateField { bounds } => {
            if !bounds.in_bounds(world.grid.width(), world.grid.height()) {
                return area_preview(Vec::new(), 0, Some(Rejection::OutsideMap));
            }
            if bounds.size != UVec2::splat(PLOT_SIZE) {
                return area_preview(Vec::new(), 0, Some(Rejection::InvalidFieldSize));
            }
            let cells = bounds.cells();
            let rejection = if cells
                .iter()
                .any(|&cell| world.grid.owner(cell) != OwnerId::Player)
            {
                Some(Rejection::NotPlayerLand)
            } else if cells
                .iter()
                .any(|&cell| world.grid.field_id(cell).is_some())
            {
                Some(Rejection::FieldOverlap)
            } else if cells.iter().any(|&cell| {
                world.grid.feature(cell).is_some()
                    || in_homestead_plot(&world.grid, cell)
                    || !matches!(
                        world.grid.ground(cell),
                        TerrainKind::Grass | TerrainKind::BareSoil | TerrainKind::PlowedSoil
                    )
            }) {
                Some(Rejection::ObstructedField)
            } else if world.next_field_id == FieldId::MAX {
                Some(Rejection::FieldIdsExhausted)
            } else {
                None
            };
            area_preview(cells, 0, rejection)
        }
        SimCommand::InstallPump { cell } | SimCommand::SetValve { cell, .. } => {
            if !world.grid.in_bounds(*cell) {
                return area_preview(Vec::new(), 0, Some(Rejection::OutsideMap));
            }
            let feature = world.grid.feature(*cell);
            let rejection = match command {
                SimCommand::InstallPump { .. }
                    if !matches!(feature, None | Some(CellObject::Pump))
                        || world.grid.field_id(*cell).is_some()
                        || in_homestead_plot(&world.grid, *cell)
                        || world.grid.ground(*cell) == TerrainKind::Water
                        || world.grid.owner(*cell) == OwnerId::Town =>
                {
                    Some(Rejection::PumpSiteOccupied)
                }
                SimCommand::InstallPump { .. } if !world.grid.has_water_intake(*cell) => {
                    Some(Rejection::PumpNeedsWater)
                }
                SimCommand::SetValve { .. }
                    if !matches!(
                        feature,
                        Some(CellObject::Ditch | CellObject::Valve | CellObject::ClosedValve)
                    ) =>
                {
                    Some(Rejection::ValveNeedsDitch)
                }
                _ => None,
            };
            area_preview(vec![*cell], 0, rejection)
        }
        SimCommand::BuyCornSeed
        | SimCommand::PlantCorn { .. }
        | SimCommand::HarvestCorn { .. }
        | SimCommand::SellCorn { .. } => ToolPreview::default(),
        SimCommand::ApplyTreatment { field, treatment } => {
            let cost = treatment.cost();
            let Some(record) = world.field(*field) else {
                return area_preview(Vec::new(), cost, Some(Rejection::UnknownField));
            };
            let rejection = (world.cash < cost).then_some(Rejection::InsufficientFunds);
            area_preview(record.bounds.cells(), cost, rejection)
        }
    }
}

fn area_preview(
    cells: Vec<CellCoord>,
    total_cost: i64,
    rejection: Option<Rejection>,
) -> ToolPreview {
    if rejection.is_some() {
        ToolPreview {
            invalid_cells: cells,
            total_cost,
            rejection,
            ..Default::default()
        }
    } else {
        ToolPreview {
            valid_cells: cells,
            total_cost,
            ..Default::default()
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
                    if !can_build_path(world, *tool, *cell) {
                        continue;
                    }
                    let object = match tool {
                        BuildTool::PavedRoad => CellObject::PavedRoad,
                        BuildTool::DirtRoad => CellObject::DirtRoad,
                        BuildTool::Fence => CellObject::Fence,
                        BuildTool::Gate => CellObject::Gate,
                        BuildTool::Ditch => CellObject::Ditch,
                    };
                    world.grid.set_terrain(*cell, world.grid.ground(*cell));
                    world.grid.set_object(*cell, Some(object));
                    world.format_version = world.format_version.max(2);
                    events.push(SimEvent::TileChanged { cell: *cell });
                }
            }
            SimCommand::Bulldoze { .. } => {
                let preview = preview_command(world, command);
                for cell in preview.valid_cells {
                    world.grid.set_terrain(cell, world.grid.ground(cell));
                    world.grid.set_object(cell, None);
                    if let Some(id) = world.grid.field_id(cell) {
                        world.grid.set_field_id(cell, None);
                        if let Some(index) = world.fields.iter().position(|field| field.id == id) {
                            let field = world.fields.remove(index);
                            world.corn.crops.remove(&id);
                            world.agronomy.remove(&id);
                            world.soil.remove(&id);
                            for member in field.bounds.cells() {
                                world.grid.set_field_id(member, None);
                            }
                            events.push(SimEvent::FieldRemoved { id });
                        }
                    }
                    world.format_version = world.format_version.max(2);
                    events.push(SimEvent::TileChanged { cell });
                }
            }
            SimCommand::BuyLand { plot } => {
                let preview = preview_command(world, command);
                if let Some(reason) = preview.rejection {
                    events.push(SimEvent::CommandRejected { reason });
                } else {
                    for cell in preview.valid_cells {
                        world.grid.set_owner(cell, OwnerId::Player);
                    }
                    world.cash -= preview.total_cost;
                    events.push(SimEvent::CashChanged {
                        delta: -preview.total_cost,
                    });
                    events.push(SimEvent::LandBought { plot: *plot });
                }
            }
            SimCommand::CreateField { bounds } => {
                let preview = preview_command(world, command);
                if let Some(reason) = preview.rejection {
                    events.push(SimEvent::CommandRejected { reason });
                } else {
                    let id = world.next_field_id;
                    world.next_field_id += 1;
                    world.fields.push(Field {
                        id,
                        bounds: *bounds,
                    });
                    for cell in preview.valid_cells {
                        world.grid.set_field_id(cell, Some(id));
                    }
                    world.format_version = world.format_version.max(3);
                    if world.format_version >= 8 {
                        world.soil.entry(id).or_default();
                    }
                    events.push(SimEvent::FieldCreated {
                        id,
                        bounds: *bounds,
                    });
                }
            }
            SimCommand::InstallPump { cell } | SimCommand::SetValve { cell, .. } => {
                let preview = preview_command(world, command);
                if let Some(reason) = preview.rejection {
                    events.push(SimEvent::CommandRejected { reason });
                    continue;
                }
                let object = match command {
                    SimCommand::SetValve { open: true, .. } => CellObject::Valve,
                    SimCommand::SetValve { open: false, .. } => CellObject::ClosedValve,
                    _ => CellObject::Pump,
                };
                if world.grid.object(*cell).as_ref() != Some(&object) {
                    if matches!(object, CellObject::Pump | CellObject::ClosedValve) {
                        world.format_version = world.format_version.max(4);
                    }
                    world.grid.set_object(*cell, Some(object));
                    events.push(SimEvent::TileChanged { cell: *cell });
                }
            }
            SimCommand::BuyCornSeed
            | SimCommand::PlantCorn { .. }
            | SimCommand::HarvestCorn { .. }
            | SimCommand::SellCorn { .. } => {
                let result = match *command {
                    SimCommand::PlantCorn { field } | SimCommand::HarvestCorn { field }
                        if world.field(field).is_none() =>
                    {
                        Err(Rejection::UnknownField)
                    }
                    _ => world.corn.apply(
                        command,
                        &mut world.cash,
                        world.tick / crate::TICKS_PER_DAY,
                    ),
                };
                match result {
                    Ok(event) => {
                        match event {
                            SimEvent::CornPlanted { field } => {
                                world.agronomy.insert(field, FieldAgronomy::default());
                                let soil = world.soil.entry(field).or_default();
                                apply_crop_rotation(soil, true);
                                let day = world.tick / crate::TICKS_PER_DAY;
                                let mut roll_rng = Rng::new(
                                    world.seed
                                        ^ u64::from(field).wrapping_mul(0x9e37_79b9)
                                        ^ day.wrapping_mul(0xbf58_476d),
                                );
                                let bytes = [
                                    (roll_rng.next_u64() & 0xFF) as u8,
                                    (roll_rng.next_u64() & 0xFF) as u8,
                                    (roll_rng.next_u64() & 0xFF) as u8,
                                ];
                                roll_infestation_pressures(
                                    soil,
                                    &AgronomyProfile::reference_corn(),
                                    bytes,
                                );
                            }
                            SimEvent::CornStored { field, .. } => {
                                world.agronomy.remove(&field);
                            }
                            _ => {}
                        }
                        world.format_version = CURRENT_FORMAT_VERSION;
                        events.push(event);
                    }
                    Err(reason) => events.push(SimEvent::CommandRejected { reason }),
                }
            }
            SimCommand::ApplyTreatment { field, treatment } => {
                let preview = preview_command(world, command);
                if let Some(reason) = preview.rejection {
                    events.push(SimEvent::CommandRejected { reason });
                    continue;
                }
                let cost = treatment.cost();
                world.cash -= cost;
                let soil = world.soil.entry(*field).or_default();
                apply_treatment(soil, *treatment);
                world.format_version = CURRENT_FORMAT_VERSION;
                events.push(SimEvent::CashChanged { delta: -cost });
                events.push(SimEvent::TreatmentApplied {
                    field: *field,
                    treatment: *treatment,
                    cost,
                });
            }
        }
    }
    events
}

fn partition_cells(world: &WorldState, cells: &[CellCoord]) -> (Vec<CellCoord>, Vec<CellCoord>) {
    let mut valid = Vec::new();
    let mut invalid = Vec::new();
    for cell in cells {
        if world.grid.in_bounds(*cell)
            && world.grid.owner(*cell) != OwnerId::Town
            && !matches!(
                world.grid.object(*cell),
                Some(CellObject::Building(0) | CellObject::Building(1))
            )
        {
            valid.push(*cell);
        } else {
            invalid.push(*cell);
        }
    }
    (valid, invalid)
}

fn can_build_path(world: &WorldState, tool: BuildTool, cell: CellCoord) -> bool {
    let allows_water = matches!(tool, BuildTool::PavedRoad | BuildTool::DirtRoad);
    world.grid.in_bounds(cell)
        && world.grid.owner(cell) != OwnerId::Town
        && (allows_water || world.grid.ground(cell) != TerrainKind::Water)
        && world.grid.field_id(cell).is_none()
        && !matches!(world.grid.object(cell), Some(CellObject::Building(_)))
        && !in_homestead_plot(&world.grid, cell)
}

fn in_homestead_plot(grid: &WorldGrid, cell: CellCoord) -> bool {
    let plot = cell.to_plot();
    if grid.owner(cell) != OwnerId::Player || !plot.in_bounds(grid.width(), grid.height()) {
        return false;
    }
    let origin = plot.origin_cell();
    (origin.y..origin.y + PLOT_SIZE).any(|y| {
        (origin.x..origin.x + PLOT_SIZE)
            .any(|x| grid.object(CellCoord::new(x, y)) == &Some(CellObject::Building(0)))
    })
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
            cells: vec![CellCoord::new(1, 1), CellCoord::new(world.width, 1)],
        };
        let preview = preview_command(&world, &command);
        assert_eq!(world, before);
        assert_eq!(preview.valid_cells.len(), 1);
        assert_eq!(preview.invalid_cells.len(), 1);
        assert_eq!(preview.path.len(), 2);
    }

    #[test]
    fn land_price_matches_config() {
        let mut world = WorldState::new(1);
        world.cash = 10_000;
        let command = SimCommand::BuyLand {
            plot: PlotCoord::new(0, 0),
        };
        let before = world.state_hash();
        let preview = preview_command(&world, &command);
        assert_eq!(preview.total_cost, LAND_PRICE);
        assert_eq!(preview.valid_cells.len(), 64);
        assert_eq!(world.state_hash(), before);
        step(&mut world, std::slice::from_ref(&command));
        assert_eq!(world.cash, 1_000);
        assert_eq!(
            world
                .grid
                .cells()
                .filter(|&cell| world.grid.owner(cell) == OwnerId::Player)
                .collect::<Vec<_>>(),
            preview.valid_cells
        );
        rejects_without_mutation(&mut world, command, Rejection::AlreadyOwned);
    }

    fn rejects_without_mutation(world: &mut WorldState, command: SimCommand, reason: Rejection) {
        let before = world.state_hash();
        let preview = preview_command(world, &command);
        assert_eq!(preview.rejection, Some(reason));
        assert!(preview.valid_cells.is_empty());
        assert_eq!(
            step(world, &[command]),
            [SimEvent::CommandRejected { reason }]
        );
        assert_eq!(world.state_hash(), before);
    }

    #[test]
    fn invalid_purchase_or_field_has_no_partial_effects() {
        let mut world = WorldState::new(1);
        let plot = PlotCoord::new(1, 1);
        let bounds = FieldBounds::standard_plot(plot);
        let purchase = SimCommand::BuyLand { plot };
        let field = SimCommand::CreateField { bounds };
        rejects_without_mutation(&mut world, purchase.clone(), Rejection::InsufficientFunds);
        rejects_without_mutation(&mut world, field.clone(), Rejection::NotPlayerLand);
        world.cash = 10_000;
        world.grid.set_owner(bounds.origin, OwnerId::Town);
        rejects_without_mutation(&mut world, purchase, Rejection::AlreadyOwned);
        rejects_without_mutation(
            &mut world,
            SimCommand::CreateField {
                bounds: FieldBounds {
                    size: UVec2::splat(u32::MAX),
                    ..bounds
                },
            },
            Rejection::OutsideMap,
        );
        rejects_without_mutation(
            &mut world,
            SimCommand::CreateField {
                bounds: FieldBounds {
                    size: UVec2::splat(4),
                    ..bounds
                },
            },
            Rejection::InvalidFieldSize,
        );
        for cell in bounds.cells() {
            world.grid.set_owner(cell, OwnerId::Player);
        }
        world.grid.set_terrain(bounds.origin, TerrainKind::Water);
        rejects_without_mutation(&mut world, field, Rejection::ObstructedField);
    }

    #[test]
    fn fields_have_stable_ids_and_demolition_clears_the_entire_record() {
        let mut world = WorldState::new(1);
        world.cash = LAND_PRICE;
        let plot = PlotCoord::new(1, 1);
        let bounds = FieldBounds::standard_plot(plot);
        step(&mut world, &[SimCommand::BuyLand { plot }]);
        let create = SimCommand::CreateField { bounds };
        assert_eq!(
            step(&mut world, std::slice::from_ref(&create)),
            [SimEvent::FieldCreated { id: 1, bounds }]
        );
        assert_eq!(world.field(1), Some(&Field { id: 1, bounds }));
        assert!(
            bounds
                .cells()
                .into_iter()
                .all(|cell| world.grid.field_id(cell) == Some(1))
        );
        rejects_without_mutation(&mut world, create.clone(), Rejection::FieldOverlap);
        assert!(
            step(
                &mut world,
                &[SimCommand::BuildPath {
                    tool: BuildTool::PavedRoad,
                    cells: vec![bounds.origin],
                }]
            )
            .is_empty()
        );
        let events = step(
            &mut world,
            &[SimCommand::Bulldoze {
                origin: bounds.origin,
                size: UVec2::ONE,
            }],
        );
        assert!(events.contains(&SimEvent::FieldRemoved { id: 1 }));
        assert!(world.fields().is_empty());
        assert!(
            bounds
                .cells()
                .into_iter()
                .all(|cell| world.grid.field_id(cell).is_none())
        );
        assert_eq!(
            step(&mut world, &[create]),
            [SimEvent::FieldCreated { id: 2, bounds }]
        );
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
        assert_eq!(world.grid.object(cell), &Some(CellObject::PavedRoad));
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
    fn building_cells_are_excluded_from_paths() {
        let mut world = WorldState::new(1);
        let cell = CellCoord::new(4, 4);
        let building = Some(CellObject::Building(0));
        world.grid.set_object(cell, building.clone());
        let command = SimCommand::BuildPath {
            tool: BuildTool::PavedRoad,
            cells: vec![cell],
        };
        assert_eq!(preview_command(&world, &command).invalid_cells, [cell]);
        assert!(step(&mut world, &[command]).is_empty());
        assert_eq!(world.grid.object(cell), &building);
    }

    #[test]
    fn bulldoze_removes_objects_without_repainting_the_ground() {
        use crate::TerrainKind;
        let mut world = WorldState::new(1);
        let cells = [
            CellCoord::new(1, 1),
            CellCoord::new(2, 1),
            CellCoord::new(3, 1),
        ];
        let ground = [
            TerrainKind::Grass,
            TerrainKind::BareSoil,
            TerrainKind::Water,
        ];
        for (&cell, terrain) in cells.iter().zip(ground) {
            world.grid.set_terrain(cell, terrain);
        }
        step(
            &mut world,
            &[SimCommand::BuildPath {
                tool: BuildTool::PavedRoad,
                cells: cells.to_vec(),
            }],
        );
        step(
            &mut world,
            &[SimCommand::Bulldoze {
                origin: cells[0],
                size: UVec2::new(3, 1),
            }],
        );
        for (cell, terrain) in cells.into_iter().zip(ground) {
            assert_eq!(world.grid.terrain(cell), terrain);
            assert_eq!(world.grid.feature(cell), None);
        }
    }

    #[test]
    fn town_land_town_hall_and_water_fences_are_protected() {
        let mut world = WorldState::new(7);
        let town_cell = CellCoord::new(2, 2);
        let hall_cell = CellCoord::new(3, 2);
        let water_cell = CellCoord::new(4, 2);
        world.grid.set_owner(town_cell, OwnerId::Town);
        world.grid.set_owner(hall_cell, OwnerId::Town);
        world.grid.set_object(hall_cell, Some(CellObject::Building(1)));
        world.grid.set_terrain(water_cell, TerrainKind::Water);

        let bulldoze = preview_command(
            &world,
            &SimCommand::Bulldoze {
                origin: town_cell,
                size: UVec2::new(2, 1),
            },
        );
        assert!(bulldoze.valid_cells.is_empty());
        assert_eq!(bulldoze.invalid_cells, vec![town_cell, hall_cell]);

        let fence = preview_command(
            &world,
            &SimCommand::BuildPath {
                tool: BuildTool::Fence,
                cells: vec![town_cell, water_cell],
            },
        );
        assert!(fence.valid_cells.is_empty());
        assert_eq!(fence.invalid_cells, vec![town_cell, water_cell]);
    }

    #[test]
    fn identical_worlds_hash_identically() {
        assert_eq!(
            WorldState::new(99).state_hash(),
            WorldState::new(99).state_hash()
        );
        assert_ne!(
            WorldState::new(99).state_hash(),
            WorldState::new(100).state_hash()
        );
    }
}
