use std::collections::{BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::{CellCoord, CellObject, FieldBounds, TerrainKind, WorldGrid};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BorderDitches {
    pub full: u8,
    pub empty: u8,
}

impl WorldGrid {
    pub(crate) fn cardinal_neighbors(&self, cell: CellCoord) -> impl Iterator<Item = CellCoord> {
        let (width, height) = (self.width(), self.height());
        [(1, 0), (0, 1), (-1, 0), (0, -1)]
            .into_iter()
            .filter_map(move |(dx, dy)| {
                let next = CellCoord::new(
                    cell.x.checked_add_signed(dx)?,
                    cell.y.checked_add_signed(dy)?,
                );
                next.in_bounds(width, height).then_some(next)
            })
    }

    pub(crate) fn has_water_intake(&self, cell: CellCoord) -> bool {
        self.cardinal_neighbors(cell)
            .any(|adjacent| self.ground(adjacent) == TerrainKind::Water)
    }

    /// Full channels only. Pumps supply water, and closed valves block passage.
    pub fn irrigated_channels(&self) -> BTreeSet<CellCoord> {
        let mut pending: VecDeque<_> = self
            .cells()
            .filter(|&cell| {
                self.object(cell) == &Some(CellObject::Pump) && self.has_water_intake(cell)
            })
            .collect();
        let mut wet = BTreeSet::new();
        while let Some(cell) = pending.pop_front() {
            for adjacent in self.cardinal_neighbors(cell) {
                if matches!(
                    self.object(adjacent),
                    Some(CellObject::Ditch | CellObject::Valve)
                ) && wet.insert(adjacent)
                {
                    pending.push_back(adjacent);
                }
            }
        }
        wet
    }

    /// Counts full (irrigated) and empty ditch/valve cells bordering `bounds` (works for any field size).
    pub fn border_ditches(
        &self,
        bounds: FieldBounds,
        irrigated: &BTreeSet<CellCoord>,
    ) -> BorderDitches {
        let mut seen = BTreeSet::new();
        let mut full = 0_u8;
        let mut empty = 0_u8;
        let (w, h) = (self.width(), self.height());
        let x0 = bounds.origin.x as i64;
        let y0 = bounds.origin.y as i64;
        let x1 = x0 + i64::from(bounds.size.x);
        let y1 = y0 + i64::from(bounds.size.y);

        let mut visit = |x: i64, y: i64| {
            if x < 0 || y < 0 || x >= i64::from(w) || y >= i64::from(h) {
                return;
            }
            let cell = CellCoord::new(x as u32, y as u32);
            if bounds.contains(cell) || !seen.insert(cell) {
                return;
            }
            if matches!(
                self.object(cell),
                Some(CellObject::Ditch | CellObject::Valve | CellObject::ClosedValve)
            ) {
                if irrigated.contains(&cell) {
                    full = full.saturating_add(1);
                } else {
                    empty = empty.saturating_add(1);
                }
            }
        };

        for x in x0..=x1 {
            visit(x, y0 - 1);
            visit(x, y1);
        }
        for y in y0..y1 {
            visit(x0 - 1, y);
            visit(x1, y);
        }

        BorderDitches { full, empty }
    }
}
