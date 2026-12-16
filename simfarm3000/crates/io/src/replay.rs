use serde::{Deserialize, Serialize};
use sf3k_sim::{SimCommand, TICKS_PER_DAY, WorldState, step};
use std::fmt;

use crate::{SaveError, load, save};

#[derive(Debug, Serialize, Deserialize)]
pub struct Replay {
    pub end_tick: u64,
    /// Round-trip the resumed world at this tick, before applying commands at that tick.
    pub checkpoint_tick: u64,
    pub orders: Vec<ReplayOrder>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ReplayOrder {
    pub tick: u64,
    pub command: SimCommand,
}

#[derive(Debug)]
pub enum ReplayError {
    InvalidRange,
    InvalidOrder { index: usize, tick: u64 },
    Save(SaveError),
    Diverged { tick: u64, order: Option<usize> },
}

impl fmt::Display for ReplayError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange => write!(out, "expected start tick <= checkpoint tick <= end tick"),
            Self::InvalidOrder { index, tick } => write!(
                out,
                "order {index} at tick {tick} is unsorted or outside the replay span"
            ),
            Self::Save(error) => write!(out, "replay checkpoint: {error}"),
            Self::Diverged {
                tick,
                order: Some(index),
            } => write!(out, "replay diverged at tick {tick}, order {index}"),
            Self::Diverged { tick, order: None } => write!(out, "replay diverged at tick {tick}"),
        }
    }
}

impl std::error::Error for ReplayError {}

pub fn parse_replay(yaml: &str) -> Result<Replay, SaveError> {
    noyalib::from_str(yaml).map_err(|error| SaveError::Decode(error.to_string()))
}

/// Verify continuous execution against a run reloaded from a checkpoint.
pub fn verify_replay(initial: &WorldState, replay: &Replay) -> Result<WorldState, ReplayError> {
    if !(initial.tick..=replay.end_tick).contains(&replay.checkpoint_tick) {
        return Err(ReplayError::InvalidRange);
    }
    let mut previous = initial.tick;
    for (index, order) in replay.orders.iter().enumerate() {
        if !(previous..=replay.end_tick).contains(&order.tick) {
            return Err(ReplayError::InvalidOrder {
                index: index + 1,
                tick: order.tick,
            });
        }
        previous = order.tick;
    }

    let mut continuous = initial.clone();
    let mut resumed = initial.clone();
    let mut orders = replay.orders.iter().enumerate().peekable();
    let mut checkpoint = Some(replay.checkpoint_tick);
    loop {
        let tick = continuous.tick;
        if checkpoint == Some(tick) {
            let bytes = save(&resumed).map_err(ReplayError::Save)?;
            (_, resumed) = load(&bytes).map_err(ReplayError::Save)?;
            checkpoint = None;
        }
        compare(&continuous, &resumed, None)?;

        while let Some((index, order)) = orders.next_if(|(_, order)| order.tick == tick) {
            let commands = std::slice::from_ref(&order.command);
            if step(&mut continuous, commands) != step(&mut resumed, commands) {
                return Err(ReplayError::Diverged {
                    tick,
                    order: Some(index + 1),
                });
            }
            compare(&continuous, &resumed, Some(index + 1))?;
        }
        if tick == replay.end_tick {
            return Ok(resumed);
        }

        // Between these boundaries only the tick changes. Compare all daily transitions.
        let next_day = tick.saturating_add(TICKS_PER_DAY - tick % TICKS_PER_DAY);
        let next = replay
            .end_tick
            .min(next_day)
            .min(checkpoint.unwrap_or(u64::MAX))
            .min(orders.peek().map_or(u64::MAX, |(_, order)| order.tick));
        continuous.advance_ticks(next - tick);
        resumed.advance_ticks(next - tick);
    }
}

fn compare(
    continuous: &WorldState,
    resumed: &WorldState,
    order: Option<usize>,
) -> Result<(), ReplayError> {
    if continuous != resumed {
        return Err(ReplayError::Diverged {
            tick: continuous.tick,
            order,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf3k_sim::{FieldBounds, LAND_PRICE, PlotCoord};

    #[test]
    fn ordered_corn_replay_matches_checkpoint_and_final_sale() {
        let mut world = WorldState::new(1);
        world.cash = LAND_PRICE + 100;
        let plot = PlotCoord::new(0, 0);
        let bounds = FieldBounds::standard_plot(plot);
        let planting = 140 * TICKS_PER_DAY;
        let harvest = 168 * TICKS_PER_DAY;
        let replay = Replay {
            end_tick: 400 * TICKS_PER_DAY,
            checkpoint_tick: 154 * TICKS_PER_DAY + 1,
            orders: [
                (0, SimCommand::BuyLand { plot }),
                (0, SimCommand::CreateField { bounds }),
                (planting, SimCommand::BuyCornSeed),
                (planting, SimCommand::PlantCorn { field: 1 }),
                (harvest, SimCommand::HarvestCorn { field: 1 }),
                (harvest, SimCommand::SellCorn { units: 64 }),
            ]
            .into_iter()
            .map(|(tick, command)| ReplayOrder { tick, command })
            .collect(),
        };
        let yaml = noyalib::to_string(&replay).unwrap();
        let mut replay = parse_replay(&yaml).unwrap();
        let result = verify_replay(&world, &replay).unwrap();
        assert_eq!(result.tick, replay.end_tick);
        assert_eq!(result.cash, 276);
        assert_eq!(result.corn_inventory(), (0, 0));
        assert_eq!(result.corn_stage(1), None);

        // An invalid ordering must be rejected before executing anything.
        replay.orders.swap(0, 2);
        assert!(matches!(
            verify_replay(&world, &replay),
            Err(ReplayError::InvalidOrder { index: 2, tick: 0 })
        ));
    }
}
