use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use crate::{Climate, FieldId, Rejection, SimCommand, SimEvent, calendar::DAYS_PER_WEEK};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CornStage {
    Seedling,
    Sprout,
    Growing,
    Mature,
    Ripe,
}

impl CornStage {
    fn advance(self) -> Self {
        match self {
            Self::Seedling => Self::Sprout,
            Self::Sprout => Self::Growing,
            Self::Growing => Self::Mature,
            Self::Mature | Self::Ripe => Self::Ripe,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Corn {
    pub(crate) stage: CornStage,
    pub(crate) planted_day: u64,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CornStock {
    pub(crate) crops: BTreeMap<FieldId, Corn>,
    pub(crate) seeds: u32,
    pub(crate) harvested: u32,
}

#[derive(Deserialize)]
pub struct CropBalance {
    pub seed_price: i64,
    pub base_temperature_f: i16,
    pub weekly_heat_min: i16,
    pub moisture_min: u8,
    pub harvest_units: u32,
    pub unit_price: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CropLifecycle {
    Annual,
    Perennial,
}

#[derive(Deserialize)]
pub struct CropDefinition {
    pub id: String,
    pub name: String,
    pub lifecycle: CropLifecycle,
    pub balance: CropBalance,
}

pub fn crop_catalog() -> &'static [CropDefinition] {
    #[derive(Deserialize)]
    struct Catalog {
        entries: Vec<CropDefinition>,
    }
    static CATALOG: OnceLock<Vec<CropDefinition>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let yaml = include_str!("../../../data/catalog/crops.yaml");
        let catalog: Catalog = noyalib::from_str(yaml).expect("embedded crop catalog");
        catalog.entries
    })
}

fn balance() -> &'static CropBalance {
    &crop_catalog()
        .iter()
        .find(|crop| crop.id == "corn")
        .expect("corn definition in crop catalog")
        .balance
}

impl CornStock {
    pub(crate) fn apply(
        &mut self,
        command: &SimCommand,
        cash: &mut i64,
        day: u64,
    ) -> Result<SimEvent, Rejection> {
        let rules = balance();
        match *command {
            SimCommand::BuyCornSeed => {
                if *cash < rules.seed_price {
                    return Err(Rejection::InsufficientFunds);
                }
                self.seeds = self.seeds.checked_add(1).ok_or(Rejection::StockOverflow)?;
                *cash -= rules.seed_price;
                Ok(SimEvent::CashChanged {
                    delta: -rules.seed_price,
                })
            }
            SimCommand::PlantCorn { field } => {
                if self.crops.contains_key(&field) {
                    return Err(Rejection::AlreadyPlanted);
                }
                self.seeds = self.seeds.checked_sub(1).ok_or(Rejection::NoCornSeed)?;
                self.crops.insert(
                    field,
                    Corn {
                        stage: CornStage::Seedling,
                        planted_day: day,
                    },
                );
                Ok(SimEvent::CornPlanted { field })
            }
            SimCommand::HarvestCorn { field } => {
                if !self
                    .crops
                    .get(&field)
                    .is_some_and(|corn| corn.stage == CornStage::Ripe)
                {
                    return Err(Rejection::CornNotRipe);
                }
                self.harvested = self
                    .harvested
                    .checked_add(rules.harvest_units)
                    .ok_or(Rejection::StockOverflow)?;
                self.crops.remove(&field);
                Ok(SimEvent::CornStored {
                    field,
                    units: rules.harvest_units,
                })
            }
            SimCommand::SellCorn { units } => {
                if units == 0 || units > self.harvested {
                    return Err(Rejection::InvalidCornSale);
                }
                let delta = i64::from(units)
                    .checked_mul(rules.unit_price)
                    .ok_or(Rejection::StockOverflow)?;
                *cash = cash.checked_add(delta).ok_or(Rejection::StockOverflow)?;
                self.harvested -= units;
                Ok(SimEvent::CashChanged { delta })
            }
            _ => unreachable!("not a corn command"),
        }
    }

    pub(crate) fn grow_week(
        &mut self,
        field: FieldId,
        climate: Climate,
        seed: u64,
        day: u64,
        moisture: u8,
    ) {
        let Some(corn) = self.crops.get_mut(&field) else {
            return;
        };
        if corn.stage == CornStage::Ripe || day.saturating_sub(corn.planted_day) < DAYS_PER_WEEK {
            return;
        }
        let rules = balance();
        let heat: i16 = (day - DAYS_PER_WEEK + 1..=day)
            .map(|d| (climate.weather(seed, d).temperature_f - rules.base_temperature_f).max(0))
            .sum();
        if heat >= rules.weekly_heat_min && moisture >= rules.moisture_min {
            corn.stage = corn.stage.advance();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_valid_balance_and_the_planned_lifecycles() {
        let crops = crop_catalog();
        assert_eq!(crops.len(), 24);
        let perennial: Vec<_> = crops
            .iter()
            .filter(|crop| crop.lifecycle == CropLifecycle::Perennial)
            .map(|crop| crop.id.as_str())
            .collect();
        assert_eq!(
            perennial,
            ["strawberries", "grapes", "oranges", "almonds", "apples"]
        );
        for crop in crops {
            let rules = &crop.balance;
            assert!(!crop.name.is_empty());
            assert!(rules.seed_price > 0 && rules.harvest_units > 0 && rules.unit_price > 0);
            assert!(rules.weekly_heat_min > 0 && rules.moisture_min > 0);
            assert!((32..=80).contains(&rules.base_temperature_f));
        }
    }
}
