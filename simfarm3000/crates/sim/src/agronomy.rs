//! Climate, thermal deficit, chill accumulation, irrigation water-band bounds,
//! weekly stress, agricultural frost, and harvest value parity with OpenSimFarm.
//!
//! Reference values verified against `docs/simfarm-3000-crop-parity.md` and
//! `engine/src/game/{Simulation.cpp,Disasters.cpp}`.

use serde::{Deserialize, Serialize};

use crate::BorderDitches;

pub const CHILL_THRESHOLD_F: i16 = 45;
pub const FROST_THRESHOLD_F: i16 = 32;
pub const FROST_STRESS_HIT: u16 = 255;
pub const LOW_NUTRIENT_THRESHOLD: u8 = 128;
pub const INFESTATION_ALERT_THRESHOLD: u8 = 52;
pub const TOXIC_ALERT_THRESHOLD: u8 = 52;
pub const CHEMICAL_TOXICITY_HIT: u8 = 32;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WaterAlert {
    #[default]
    None,
    Dry,
    Excess,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TreatmentKind {
    Fertilizer,
    Pesticide,
    Herbicide,
    Fungicide,
}

impl TreatmentKind {
    pub const fn cost(self) -> i64 {
        match self {
            Self::Fertilizer => 50,
            Self::Pesticide | Self::Herbicide | Self::Fungicide => 60,
        }
    }
}

/// Active problem alerts on a field (`Simulation::FieldProblems`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldAlerts {
    pub water: WaterAlert,
    pub low_nutrients: bool,
    pub toxic: bool,
    pub pests: bool,
    pub weeds: bool,
    pub disease: bool,
}

/// Persistent soil fertility (`N`, `P`, `K`), infestation levels & pressure rates, and
/// chemical toxicity for an agricultural field (`Simulation.cpp` bytes `0x12..0x1E`, `0x3A..0x3C`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoilHealth {
    pub nitrogen: u8,
    pub phosphorus: u8,
    pub potassium: u8,
    pub pests: u8,
    pub weeds: u8,
    pub disease: u8,
    pub pest_pressure: u8,
    pub weed_pressure: u8,
    pub disease_pressure: u8,
    pub toxicity: u8,
}

impl Default for SoilHealth {
    fn default() -> Self {
        Self {
            nitrogen: 180,
            phosphorus: 160,
            potassium: 160,
            pests: 0,
            weeds: 0,
            disease: 0,
            pest_pressure: 0,
            weed_pressure: 0,
            disease_pressure: 0,
            toxicity: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgronomyProfile {
    pub base_temperature_f: i16,
    pub weekly_heat_need: u16,
    pub chill_need: u16,
    pub water_min: u8,
    pub water_max: u8,
    pub dry_penalty: u8,
    pub wet_penalty: u8,
    pub drain_n: u8,
    pub drain_p: u8,
    pub drain_k: u8,
    pub resist_pests: u8,
    pub resist_weeds: u8,
    pub resist_disease: u8,
    pub weeks: u8,
    pub stages: u8,
    pub harvest_window: bool,
    pub perennial: bool,
    pub regrow_age: u8,
    pub frost_sensitive: bool,
    pub harvest_volume: u16,
    pub base_price: u16,
}

impl AgronomyProfile {
    /// Reference `CORN.CRP` profile from `docs/simfarm-3000-crop-parity.md`.
    pub const fn reference_corn() -> Self {
        Self {
            base_temperature_f: 50,
            weekly_heat_need: 166,
            chill_need: 0,
            water_min: 14,
            water_max: 18,
            dry_penalty: 8,
            wet_penalty: 8,
            drain_n: 8,
            drain_p: 6,
            drain_k: 6,
            resist_pests: 120,
            resist_weeds: 110,
            resist_disease: 130,
            weeks: 12,
            stages: 6,
            harvest_window: true,
            perennial: false,
            regrow_age: 0,
            frost_sensitive: true,
            harvest_volume: 289,
            base_price: 150,
        }
    }

    /// Reference `APPLES.CRP` profile from `docs/simfarm-3000-crop-parity.md`.
    pub const fn reference_apple() -> Self {
        Self {
            base_temperature_f: 42,
            weekly_heat_need: 0,
            chill_need: 70,
            water_min: 10,
            water_max: 17,
            dry_penalty: 8,
            wet_penalty: 8,
            drain_n: 4,
            drain_p: 4,
            drain_k: 4,
            resist_pests: 100,
            resist_weeds: 140,
            resist_disease: 110,
            weeks: 47,
            stages: 6,
            harvest_window: true,
            perennial: true,
            regrow_age: 1,
            frost_sensitive: false,
            harvest_volume: 2103,
            base_price: 50,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldAgronomy {
    pub age: u8,
    pub phase: u8,
    pub heat_deficit: u16,
    pub chill: u16,
    pub stress: u16,
    pub moisture: u8,
    pub ditches: BorderDitches,
    pub water_alert: WaterAlert,
    pub stage: u8,
    pub frost_hits: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeekInputs {
    pub temperature_f: i16,
    pub moisture: u8,
    pub ditches: BorderDitches,
    pub fertility: u8,
    pub pests: u8,
    pub weeds: u8,
    pub disease: u8,
    pub toxicity: u8,
    pub rng_sample_5bit: u8,
}

impl Default for WeekInputs {
    fn default() -> Self {
        Self {
            temperature_f: 70,
            moisture: 15,
            ditches: BorderDitches::default(),
            fertility: 200,
            pests: 0,
            weeds: 0,
            disease: 0,
            toxicity: 0,
            rng_sample_5bit: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeekOutcome {
    pub alive: bool,
    pub alert: WaterAlert,
    pub water_penalty: u8,
    pub stress_added: u16,
}

/// Adjusted `[low, high]` moisture window: full border ditches lower minimum by 2 each;
/// empty border ditches raise maximum by 2 each (`Simulation::FieldProblems` / `GrowthRoutine`).
pub fn adjusted_water_bounds(profile: &AgronomyProfile, ditches: BorderDitches) -> (u8, u8) {
    let low = (i16::from(profile.water_min) - 2 * i16::from(ditches.full)).max(0) as u8;
    let high = (i16::from(profile.water_max) + 2 * i16::from(ditches.empty)).min(255) as u8;
    (low, high)
}

/// Alert check (`Simulation::FieldProblems`): dry when `moisture < low`, excess when `moisture > high`.
pub fn evaluate_water_alert(
    profile: &AgronomyProfile,
    moisture: u8,
    ditches: BorderDitches,
) -> WaterAlert {
    let (low, high) = adjusted_water_bounds(profile, ditches);
    if moisture < low {
        WaterAlert::Dry
    } else if moisture > high {
        WaterAlert::Excess
    } else {
        WaterAlert::None
    }
}

/// Evaluate all field problem flags matching `Simulation::FieldProblems`.
pub fn evaluate_field_alerts(
    profile: &AgronomyProfile,
    soil: &SoilHealth,
    moisture: u8,
    ditches: BorderDitches,
) -> FieldAlerts {
    FieldAlerts {
        water: evaluate_water_alert(profile, moisture, ditches),
        low_nutrients: soil.nitrogen < LOW_NUTRIENT_THRESHOLD,
        toxic: soil.toxicity > TOXIC_ALERT_THRESHOLD,
        pests: soil.pests > INFESTATION_ALERT_THRESHOLD,
        weeds: soil.weeds > INFESTATION_ALERT_THRESHOLD,
        disease: soil.disease > INFESTATION_ALERT_THRESHOLD,
    }
}

/// Roll weekly infestation pressure rates when a crop cycle starts (`Simulation::RollPressures`):
/// rolls weeds, pests, and disease in that exact order against crop resistance, capped at `0x40`.
pub fn roll_infestation_pressures(
    soil: &mut SoilHealth,
    profile: &AgronomyProfile,
    rng_bytes: [u8; 3],
) {
    let roll = |raw: u8, resist: u8| -> u8 {
        let r = raw.max(1);
        if r > resist {
            (r - resist).min(0x40)
        } else {
            0
        }
    };
    soil.weed_pressure = roll(rng_bytes[0], profile.resist_weeds);
    soil.pest_pressure = roll(rng_bytes[1], profile.resist_pests);
    soil.disease_pressure = roll(rng_bytes[2], profile.resist_disease);
}

/// Apply crop-rotation carryover when replanting a field (`Simulation.cpp:1376`):
/// planting the same crop leaves 3/4 of existing infestations; rotating clears them to 0.
pub fn apply_crop_rotation(soil: &mut SoilHealth, same_crop: bool) {
    if same_crop {
        soil.pests = (u16::from(soil.pests) * 3 / 4) as u8;
        soil.weeds = (u16::from(soil.weeds) * 3 / 4) as u8;
        soil.disease = (u16::from(soil.disease) * 3 / 4) as u8;
    } else {
        soil.pests = 0;
        soil.weeds = 0;
        soil.disease = 0;
    }
}

/// Alternate-day natural soil recovery (`Simulation::DailyFields`):
/// `N`, `P`, `K` recover by `+1` each; `toxicity` decays by `-2`.
pub fn daily_soil_recovery(soil: &mut SoilHealth) {
    soil.nitrogen = soil.nitrogen.saturating_add(1);
    soil.phosphorus = soil.phosphorus.saturating_add(1);
    soil.potassium = soil.potassium.saturating_add(1);
    soil.toxicity = soil.toxicity.saturating_sub(2);
}

/// Weekly soil nutrient consumption and infestation progression (`Simulation::GrowthRoutine`).
/// Returns the pre-drain `fertility` snapshot (`nitrogen` before drain) used by stress math.
pub fn weekly_soil_step(soil: &mut SoilHealth, profile: &AgronomyProfile) -> u8 {
    let fertility_snapshot = soil.nitrogen;
    soil.nitrogen = soil.nitrogen.saturating_sub(profile.drain_n);
    if soil.phosphorus >= profile.drain_p {
        soil.phosphorus -= profile.drain_p;
    }
    if soil.potassium >= profile.drain_k {
        soil.potassium -= profile.drain_k;
    }
    let pest_delta = if profile.resist_pests > 0 {
        soil.pest_pressure >> 2
    } else {
        soil.pest_pressure
    };
    let disease_delta = if profile.resist_disease > 0 {
        soil.disease_pressure >> 2
    } else {
        soil.disease_pressure
    };
    let weed_delta = if profile.resist_weeds > 0 {
        soil.weed_pressure >> 2
    } else {
        soil.weed_pressure
    };
    soil.pests = soil.pests.saturating_add(pest_delta);
    soil.disease = soil.disease.saturating_add(disease_delta);
    soil.weeds = soil.weeds.saturating_add(weed_delta);
    fertility_snapshot
}

/// Apply a chemical or fertilizer treatment directly to field soil (`Simulation::CompleteJob`):
/// - `Fertilizer`: restores `N`, `P`, `K` to `255` with zero toxicity.
/// - `Pesticide` / `Herbicide` / `Fungicide`: clears the targeted infestation, quarters its
///   ongoing pressure rate, and adds `32` (`0x20`) soil toxicity.
pub fn apply_treatment(soil: &mut SoilHealth, treatment: TreatmentKind) {
    match treatment {
        TreatmentKind::Fertilizer => {
            soil.nitrogen = 255;
            soil.phosphorus = 255;
            soil.potassium = 255;
        }
        TreatmentKind::Pesticide => {
            soil.pests = 0;
            soil.pest_pressure >>= 2;
            soil.toxicity = soil.toxicity.saturating_add(CHEMICAL_TOXICITY_HIT);
        }
        TreatmentKind::Herbicide => {
            soil.weeds = 0;
            soil.weed_pressure >>= 2;
            soil.toxicity = soil.toxicity.saturating_add(CHEMICAL_TOXICITY_HIT);
        }
        TreatmentKind::Fungicide => {
            soil.disease = 0;
            soil.disease_pressure >>= 2;
            soil.toxicity = soil.toxicity.saturating_add(CHEMICAL_TOXICITY_HIT);
        }
    }
}

/// Weekly water stress penalty (`Simulation::GrowthRoutine`):
/// note the intentional oracle asymmetry: dry triggers at `< low`, excess triggers at `>= high`.
pub fn weekly_water_penalty(
    profile: &AgronomyProfile,
    moisture: u8,
    ditches: BorderDitches,
    rng_sample_5bit: u8,
) -> u8 {
    let (low, high) = adjusted_water_bounds(profile, ditches);
    let sample = u16::from(rng_sample_5bit & 0x1F);
    if moisture < low {
        ((sample * u16::from(profile.dry_penalty) + 0x80) & 0xFF) as u8
    } else if moisture >= high {
        ((sample * u16::from(profile.wet_penalty) + 0x80) & 0xFF) as u8
    } else {
        0
    }
}

/// Apply one agricultural frost check (`Disasters.cpp::kFrost`):
/// freezing weather (`<= 32 °F`) adds `255` stress to frost-sensitive crops.
pub fn apply_frost(state: &mut FieldAgronomy, profile: &AgronomyProfile, temperature_f: i16) -> bool {
    if temperature_f <= FROST_THRESHOLD_F && profile.frost_sensitive {
        state.stress = state.stress.saturating_add(FROST_STRESS_HIT);
        state.frost_hits = state.frost_hits.saturating_add(1);
        true
    } else {
        false
    }
}

/// Execute one weekly growth & stress step matching `Simulation::WeeklyGrowth` + `GrowthRoutine`.
pub fn advance_week(
    state: &mut FieldAgronomy,
    profile: &AgronomyProfile,
    input: WeekInputs,
) -> WeekOutcome {
    state.moisture = input.moisture;
    state.ditches = input.ditches;
    let alert = evaluate_water_alert(profile, input.moisture, input.ditches);
    state.water_alert = alert;

    // 1. Heat deficit accumulation / paydown (`WeeklyGrowth`)
    if profile.weekly_heat_need > 0 {
        let mut heat = 7 * i32::from((input.temperature_f - profile.base_temperature_f).max(0));
        let mut deficit = i32::from(state.heat_deficit);
        if deficit != 0 {
            if deficit >= heat {
                deficit -= heat;
                heat = 0;
            } else {
                heat -= deficit;
                deficit = 0;
            }
        }
        let need = i32::from(profile.weekly_heat_need);
        if need > heat {
            deficit += need - heat;
        }
        state.heat_deficit = deficit.clamp(0, i32::from(u16::MAX)) as u16;
    }

    // 2. Chill unit accumulation for winter-chill perennials (`WeeklyGrowth`)
    if profile.chill_need > 0 && input.temperature_f < CHILL_THRESHOLD_F {
        state.chill = state.chill.saturating_add(1);
    }

    // 3. Weekly phase rollover (0..=3)
    state.phase = (state.phase + 1) & 3;

    // 4. GrowthRoutine: age, water penalty, stress, stage
    let age_before = state.age as i8 as i32;
    state.age = state.age.wrapping_add(1);

    let penalty = weekly_water_penalty(profile, input.moisture, input.ditches, input.rng_sample_5bit);
    let weeks = i32::from(profile.weeks.max(1));
    let s = (i32::from(input.disease) - i32::from(input.fertility)
        + i32::from(input.pests)
        + i32::from(input.weeds)
        + i32::from(input.toxicity)
        + 0xFF
        + i32::from(penalty))
        & 0xFFFF;
    let stress_added = (((s / 6) * (2 * (65535 / weeks))) >> 8) & 0xFFFF;
    state.stress = state.stress.saturating_add(stress_added as u16);

    let alive = if weeks > age_before {
        let stages = i32::from(profile.stages.max(1));
        let n = (weeks + stages - 1) / stages;
        let delay = if profile.weekly_heat_need > 0 {
            let raw = (i32::from(state.heat_deficit) / (i32::from(profile.weekly_heat_need) + 2))
                & 0xFF;
            i32::from(raw as i8)
        } else {
            0
        };
        let v = i32::from(state.age as i8) - delay + (n >> 1);
        let stage = if v >= 0 { v / n } else { -((-v) / n) };
        state.stage = stage.clamp(0, 7) as u8;
        true
    } else {
        profile.harvest_window
    };

    WeekOutcome {
        alive,
        alert,
        water_penalty: penalty,
        stress_added: stress_added as u16,
    }
}

/// Exact integer harvest value calculation (`Simulation::HarvestValue`).
pub fn harvest_value(
    state: &FieldAgronomy,
    profile: &AgronomyProfile,
    market_price: u16,
) -> (u32, u16) {
    let unit = i64::from(market_price / 10);
    let delay = if profile.weekly_heat_need > 0 {
        let raw =
            (i32::from(state.heat_deficit) / (i32::from(profile.weekly_heat_need) + 2)) & 0xFF;
        i32::from(raw as i8)
    } else {
        0
    };
    let x = ((i32::from(state.age as i8) - delay) & 0xFFFF) as i64;
    let weeks = i64::from(profile.weeks.max(1));
    let mut maturity = (x * 65536 / weeks).min(0xFFFF);
    if maturity < 0x2000 {
        maturity = 0;
    }
    let quality = ((65535 - maturity) + i64::from(state.stress)).min(65535);
    if quality > 51_000 {
        return (0, quality as u16);
    }
    let gross = (i64::from(profile.harvest_volume) * unit) & 0xFFFF;
    let value = ((gross * (65535 - quality)) >> 16) as u32;
    (value, quality as u16)
}

/// Post-harvest field transition (`Simulation::HarvestEnd`):
/// returns `true` if the perennial remains planted (resetting deficit/chill/stress/phase and setting `age = regrow_age`),
/// or `false` if the annual field should be cleared.
pub fn harvest_end(state: &mut FieldAgronomy, profile: &AgronomyProfile) -> bool {
    state.heat_deficit = 0;
    state.chill = 0;
    state.stress = 0;
    state.phase = 0;
    state.frost_hits = 0;
    if profile.perennial {
        state.age = profile.regrow_age;
        true
    } else {
        state.age = 0;
        state.stage = 0;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verifies all 5 rows of "Crescimento semanal" in `docs/simfarm-3000-crop-parity.md`.
    #[test]
    fn corn_and_apple_weekly_growth_match_reference_table() {
        let corn_profile = AgronomyProfile::reference_corn();
        let apple_profile = AgronomyProfile::reference_apple();
        let mut corn = FieldAgronomy::default();
        let mut apple = FieldAgronomy::default();

        let expected = [
            // (temp_f, age, phase, corn_deficit, corn_stage, apple_chill)
            (51, 1, 1, 159, 1, 0),
            (80, 2, 2, 115, 1, 0),
            (80, 3, 3, 71, 2, 0),
            (44, 4, 0, 237, 2, 1),
            (45, 5, 1, 403, 2, 1),
        ];

        for (temp, age, phase, corn_deficit, corn_stage, apple_chill) in expected {
            let input = WeekInputs {
                temperature_f: temp,
                moisture: 15,
                ..Default::default()
            };
            assert!(advance_week(&mut corn, &corn_profile, input).alive);
            assert!(advance_week(&mut apple, &apple_profile, input).alive);
            assert_eq!(corn.age, age);
            assert_eq!(apple.age, age);
            assert_eq!(corn.phase, phase);
            assert_eq!(apple.phase, phase);
            assert_eq!(corn.heat_deficit, corn_deficit);
            assert_eq!(corn.stage, corn_stage);
            assert_eq!(apple.chill, apple_chill);
        }
    }

    /// Verifies all 5 rows of "Irrigação e estresse" in `docs/simfarm-3000-crop-parity.md`.
    #[test]
    fn irrigation_bounds_alerts_and_stress_match_reference_table() {
        let corn_profile = AgronomyProfile::reference_corn();
        let cases = [
            // (moisture, full, empty, range, alert, penalty, stress_added)
            (12, 0, 0, (14, 18), WaterAlert::Dry, 128, 1279),
            (12, 1, 0, (12, 18), WaterAlert::None, 0, 383),
            (18, 0, 0, (14, 18), WaterAlert::None, 128, 1279),
            (19, 0, 0, (14, 18), WaterAlert::Excess, 128, 1279),
            (19, 0, 1, (14, 20), WaterAlert::None, 0, 383),
        ];

        for (moisture, full, empty, expected_range, expected_alert, expected_penalty, expected_stress) in cases {
            let ditches = BorderDitches { full, empty };
            assert_eq!(adjusted_water_bounds(&corn_profile, ditches), expected_range);
            let mut state = FieldAgronomy::default();
            let outcome = advance_week(
                &mut state,
                &corn_profile,
                WeekInputs {
                    temperature_f: 75,
                    moisture,
                    ditches,
                    fertility: 200,
                    rng_sample_5bit: 0,
                    ..Default::default()
                },
            );
            assert_eq!(outcome.alert, expected_alert);
            assert_eq!(outcome.water_penalty, expected_penalty);
            assert_eq!(outcome.stress_added, expected_stress);
            assert_eq!(state.stress, expected_stress);
        }
    }

    /// Verifies all 3 values & perennial regrowth in "Colheita e rebrota" of `crop-parity.md`.
    #[test]
    fn harvest_value_and_perennial_regrowth_match_reference() {
        let corn_profile = AgronomyProfile::reference_corn();
        let apple_profile = AgronomyProfile::reference_apple();

        let mut corn_healthy = FieldAgronomy {
            age: 12,
            ..Default::default()
        };
        assert_eq!(harvest_value(&corn_healthy, &corn_profile, 150).0, 4334);

        let corn_stressed = FieldAgronomy {
            age: 12,
            stress: 10_000,
            ..Default::default()
        };
        assert_eq!(harvest_value(&corn_stressed, &corn_profile, 150).0, 3673);

        let mut apple = FieldAgronomy {
            age: 47,
            heat_deficit: 12,
            chill: 70,
            stress: 500,
            phase: 3,
            ..Default::default()
        };
        let apple_healthy = FieldAgronomy {
            age: 47,
            ..Default::default()
        };
        assert_eq!(harvest_value(&apple_healthy, &apple_profile, 50).0, 10_514);

        // Annual clears; perennial stays planted with age 1 and reset counters
        assert!(!harvest_end(&mut corn_healthy, &corn_profile));
        assert_eq!(corn_healthy.age, 0);

        assert!(harvest_end(&mut apple, &apple_profile));
        assert_eq!(apple.age, 1);
        assert_eq!(apple.heat_deficit, 0);
        assert_eq!(apple.chill, 0);
        assert_eq!(apple.stress, 0);
        assert_eq!(apple.phase, 0);
    }

    /// Verifies agricultural frost stress hits frost-sensitive crops and spares hardy perennials.
    #[test]
    fn frost_damages_sensitive_crops_and_spares_hardy_perennials() {
        let corn_profile = AgronomyProfile::reference_corn();
        let apple_profile = AgronomyProfile::reference_apple();
        let mut corn = FieldAgronomy::default();
        let mut apple = FieldAgronomy::default();

        assert!(!apply_frost(&mut corn, &corn_profile, 33));
        assert!(apply_frost(&mut corn, &corn_profile, 30));
        assert_eq!(corn.stress, FROST_STRESS_HIT);
        assert_eq!(corn.frost_hits, 1);

        assert!(!apply_frost(&mut apple, &apple_profile, 24));
        assert_eq!(apple.stress, 0);
        assert_eq!(apple.frost_hits, 0);
    }

    #[test]
    fn npk_consumption_recovery_and_fertilizer_match_oracle() {
        let corn = AgronomyProfile::reference_corn();
        let mut soil = SoilHealth {
            nitrogen: 132,
            phosphorus: 5, // strictly below drain_p=6 so P is spared (oracle Adjust case 17)
            potassium: 10,
            ..Default::default()
        };

        let fertility = weekly_soil_step(&mut soil, &corn);
        assert_eq!(fertility, 132);
        assert_eq!(soil.nitrogen, 124);
        assert_eq!(soil.phosphorus, 5);
        assert_eq!(soil.potassium, 4);

        let alerts = evaluate_field_alerts(&corn, &soil, 15, BorderDitches::default());
        assert!(alerts.low_nutrients);
        assert!(!alerts.toxic);

        // Alternate-day natural recovery restores +1 to N/P/K and decays toxicity -2
        soil.toxicity = 40;
        daily_soil_recovery(&mut soil);
        assert_eq!((soil.nitrogen, soil.phosphorus, soil.potassium), (125, 6, 5));
        assert_eq!(soil.toxicity, 38);

        // Fertilizer refills all three nutrients to 255 without adding toxicity
        apply_treatment(&mut soil, TreatmentKind::Fertilizer);
        assert_eq!((soil.nitrogen, soil.phosphorus, soil.potassium), (255, 255, 255));
        assert_eq!(soil.toxicity, 38);
        assert!(!evaluate_field_alerts(&corn, &soil, 15, BorderDitches::default()).low_nutrients);
    }

    #[test]
    fn infestations_resistances_rotation_and_chemical_treatments_match_oracle() {
        let mut resistant = AgronomyProfile::reference_corn();
        resistant.resist_weeds = 100;
        resistant.resist_pests = 100;
        resistant.resist_disease = 0; // vulnerable to disease!

        let mut soil = SoilHealth::default();
        // rng_bytes = [weeds, pests, disease]
        roll_infestation_pressures(&mut soil, &resistant, [140, 220, 48]);
        assert_eq!(soil.weed_pressure, 40);
        assert_eq!(soil.pest_pressure, 64); // capped at 0x40
        assert_eq!(soil.disease_pressure, 48);

        // Weekly step: resistant crops take pressure >> 2; vulnerable disease takes full pressure
        weekly_soil_step(&mut soil, &resistant);
        assert_eq!(soil.weeds, 10);
        assert_eq!(soil.pests, 16);
        assert_eq!(soil.disease, 48);

        weekly_soil_step(&mut soil, &resistant);
        assert_eq!(soil.disease, 96);
        let alerts = evaluate_field_alerts(&resistant, &soil, 15, BorderDitches::default());
        assert!(alerts.disease);
        assert!(!alerts.pests);
        assert!(!alerts.weeds);

        // Fungicide clears disease, quarters its pressure (48 -> 12), and adds 32 toxicity
        apply_treatment(&mut soil, TreatmentKind::Fungicide);
        assert_eq!(soil.disease, 0);
        assert_eq!(soil.disease_pressure, 12);
        assert_eq!(soil.toxicity, 32);

        // Second chemical spray pushes toxicity to 64 (> 52 threshold -> toxic alert!)
        apply_treatment(&mut soil, TreatmentKind::Pesticide);
        assert_eq!(soil.pests, 0);
        assert_eq!(soil.pest_pressure, 16);
        assert_eq!(soil.toxicity, 64);
        assert!(evaluate_field_alerts(&resistant, &soil, 15, BorderDitches::default()).toxic);

        // Herbicide clears weeds and quarters weed pressure
        apply_treatment(&mut soil, TreatmentKind::Herbicide);
        assert_eq!(soil.weeds, 0);
        assert_eq!(soil.weed_pressure, 10);
        assert_eq!(soil.toxicity, 96);

        // Crop rotation: same crop retains 3/4, different crop clears infestations
        soil.pests = 40;
        soil.weeds = 20;
        soil.disease = 12;
        apply_crop_rotation(&mut soil, true);
        assert_eq!((soil.pests, soil.weeds, soil.disease), (30, 15, 9));
        apply_crop_rotation(&mut soil, false);
        assert_eq!((soil.pests, soil.weeds, soil.disease), (0, 0, 0));
    }
}
