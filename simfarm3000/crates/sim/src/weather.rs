use std::sync::OnceLock;

use serde::Deserialize;

use crate::{Rng, TICKS_PER_DAY, WorldState};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Climate {
    #[default]
    Temperate,
    Arid,
    Northern,
    Humid,
}

#[derive(Deserialize)]
struct Profile {
    id: Climate,
    temperature_f: [i16; 4],
    rain_chance_pct: [u8; 4],
}

#[derive(Deserialize)]
struct Catalog {
    entries: Vec<Profile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Weather {
    pub temperature_f: i16,
    pub rain_class: u8,
    pub wind_mph: u8,
}

impl Climate {
    /// `day` is zero-based from the start of the farm.
    pub fn weather(self, seed: u64, day: u64) -> Weather {
        static CATALOG: OnceLock<Catalog> = OnceLock::new();
        let catalog = CATALOG.get_or_init(|| {
            noyalib::from_str(include_str!("../../../data/catalog/climates.yaml"))
                .expect("embedded climate catalog is valid")
        });
        let profile = catalog
            .entries
            .iter()
            .find(|entry| entry.id == self)
            .expect("every climate has a profile");
        let month = 1 + (day / crate::calendar::DAYS_PER_MONTH) % 12;
        let season = crate::Season::from_month(month).index();
        // A separate RNG indexed by day makes forecast reads independent of gameplay.
        let mut rng = Rng::new(seed ^ day.wrapping_mul(0xd134_2543_de82_ef95) ^ 0x7f91_291e);
        let rainy = rng.below(100) < u64::from(profile.rain_chance_pct[season]);
        Weather {
            temperature_f: profile.temperature_f[season] + rng.below(17) as i16 - 8,
            rain_class: if rainy { 1 + rng.below(5) as u8 } else { 0 },
            wind_mph: 3 + rng.below(32) as u8 + if rainy { 8 } else { 0 },
        }
    }
}

impl WorldState {
    pub fn forecast(&self, days_ahead: u32) -> Weather {
        self.climate()
            .weather(self.seed, self.tick / TICKS_PER_DAY + u64::from(days_ahead))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forecast_matches_tomorrow_without_advancing_world_or_rng() {
        let mut world = WorldState::new(47);
        let before = world.state_hash();
        let tomorrow = world.forecast(1);
        assert_eq!(tomorrow, WorldState::new(47).forecast(1));
        assert_eq!(world.state_hash(), before);
        world.advance_ticks(TICKS_PER_DAY);
        assert_eq!(world.forecast(0), tomorrow);
        assert!(
            (0..32)
                .any(|day| Climate::Temperate.weather(47, day)
                    != Climate::Temperate.weather(48, day))
        );
        for climate in [
            Climate::Temperate,
            Climate::Arid,
            Climate::Northern,
            Climate::Humid,
        ] {
            let winter = climate.weather(47, 0);
            let summer = climate.weather(47, 6 * crate::calendar::DAYS_PER_MONTH);
            assert!(summer.temperature_f > winter.temperature_f);
        }
    }
}
