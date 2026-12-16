use serde::{Deserialize, Serialize};

use crate::WorldState;

pub const TICKS_PER_DAY: u64 = 257;
pub const TICKS_PER_SECOND: u32 = 50;
pub(crate) const DAYS_PER_WEEK: u64 = 7;
const WEEKS_PER_MONTH: u64 = 4;
pub(crate) const DAYS_PER_MONTH: u64 = DAYS_PER_WEEK * WEEKS_PER_MONTH;
const MONTHS_PER_YEAR: u64 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Season {
    Winter,
    Spring,
    Summer,
    Autumn,
}

impl Season {
    pub const ALL: [Self; 4] = [Self::Winter, Self::Spring, Self::Summer, Self::Autumn];

    /// Maps a 1-based calendar month (1..=12) to its meteorological season.
    pub fn from_month(month: u64) -> Self {
        match ((month % 12) / 3) as usize {
            0 => Self::Winter,
            1 => Self::Spring,
            2 => Self::Summer,
            _ => Self::Autumn,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Winter => 0,
            Self::Spring => 1,
            Self::Summer => 2,
            Self::Autumn => 3,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Winter => Self::Spring,
            Self::Spring => Self::Summer,
            Self::Summer => Self::Autumn,
            Self::Autumn => Self::Winter,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Winter => "Winter",
            Self::Spring => "Spring",
            Self::Summer => "Summer",
            Self::Autumn => "Autumn",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FarmDate {
    pub year: u64,
    pub month: u64,
    pub week_of_month: u64,
    pub day_of_week: u64,
}

impl FarmDate {
    pub fn season(self) -> Season {
        Season::from_month(self.month)
    }
}

impl WorldState {
    /// Advances logical time without applying input. A paused caller supplies no ticks.
    pub fn advance_ticks(&mut self, ticks: u64) {
        let previous_day = self.tick / TICKS_PER_DAY;
        self.tick = self.tick.saturating_add(ticks);
        let day = self.tick / TICKS_PER_DAY;
        if day > previous_day && !self.fields().is_empty() {
            self.update_field_moisture(previous_day + 1..=day);
        }
    }

    pub fn date(&self) -> FarmDate {
        let day = self.tick / TICKS_PER_DAY;
        let week = day / DAYS_PER_WEEK;
        let month = week / WEEKS_PER_MONTH;
        FarmDate {
            year: 1 + month / MONTHS_PER_YEAR,
            month: 1 + month % MONTHS_PER_YEAR,
            week_of_month: 1 + week % WEEKS_PER_MONTH,
            day_of_week: 1 + day % DAYS_PER_WEEK,
        }
    }

    pub fn season(&self) -> Season {
        self.date().season()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_clock_rolls_over_at_tick_257_then_week_month_and_year() {
        let mut world = WorldState::new(1);
        let start = world.date();
        world.advance_ticks(TICKS_PER_DAY - 1);
        assert_eq!(world.date(), start);
        world.advance_ticks(1);
        assert_eq!(world.date().day_of_week, 2);

        for (elapsed_days, expected) in [
            (6, (1, 1, 1, 7)),
            (7, (1, 1, 2, 1)),
            (27, (1, 1, 4, 7)),
            (28, (1, 2, 1, 1)),
            (335, (1, 12, 4, 7)),
            (336, (2, 1, 1, 1)),
        ] {
            let mut world = WorldState::new(1);
            world.advance_ticks(elapsed_days * TICKS_PER_DAY);
            let date = world.date();
            assert_eq!(
                (date.year, date.month, date.week_of_month, date.day_of_week),
                expected
            );
        }
    }

    #[test]
    fn submitting_commands_does_not_move_the_clock() {
        let mut world = WorldState::new(1);
        world.advance_ticks(TICKS_PER_DAY - 1);
        let before = world.date();
        let command = crate::SimCommand::BuildPath {
            tool: crate::BuildTool::PavedRoad,
            cells: vec![crate::CellCoord::new(0, 0)],
        };
        assert!(!crate::step(&mut world, &[command]).is_empty());
        assert_eq!(world.tick, TICKS_PER_DAY - 1);
        assert_eq!(world.date(), before);
    }
}
