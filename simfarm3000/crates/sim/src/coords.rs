use glam::UVec2;
use serde::{Deserialize, Serialize};

pub const PLOT_SIZE: u32 = 8;
pub const DEFAULT_MAP_SIZE: u32 = 192;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CellCoord {
    pub x: u32,
    pub y: u32,
}

impl CellCoord {
    pub const fn new(x: u32, y: u32) -> Self {
        Self { x, y }
    }

    pub fn to_plot(self) -> PlotCoord {
        PlotCoord::new(self.x / PLOT_SIZE, self.y / PLOT_SIZE)
    }

    pub fn in_bounds(self, width: u32, height: u32) -> bool {
        self.x < width && self.y < height
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlotCoord {
    pub x: u32,
    pub y: u32,
}

impl PlotCoord {
    pub const fn new(x: u32, y: u32) -> Self {
        Self { x, y }
    }

    pub fn origin_cell(self) -> CellCoord {
        CellCoord::new(self.x * PLOT_SIZE, self.y * PLOT_SIZE)
    }

    pub fn in_bounds(self, width: u32, height: u32) -> bool {
        self.x < width / PLOT_SIZE && self.y < height / PLOT_SIZE
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldBounds {
    pub origin: CellCoord,
    pub size: UVec2,
}

impl FieldBounds {
    pub fn standard_plot(plot: PlotCoord) -> Self {
        Self {
            origin: plot.origin_cell(),
            size: UVec2::new(PLOT_SIZE, PLOT_SIZE),
        }
    }

    pub fn contains(self, cell: CellCoord) -> bool {
        cell.x >= self.origin.x
            && cell.y >= self.origin.y
            && cell.x - self.origin.x < self.size.x
            && cell.y - self.origin.y < self.size.y
    }

    pub fn area(self) -> u32 {
        self.size.x * self.size.y
    }

    pub fn cells(self) -> Vec<CellCoord> {
        let mut cells = Vec::with_capacity(self.area() as usize);
        for y in 0..self.size.y {
            for x in 0..self.size.x {
                cells.push(CellCoord::new(self.origin.x + x, self.origin.y + y));
            }
        }
        cells
    }

    pub fn in_bounds(self, width: u32, height: u32) -> bool {
        self.size.x > 0
            && self.size.y > 0
            && self.origin.in_bounds(width, height)
            && self.size.x <= width - self.origin.x
            && self.size.y <= height - self.origin.y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_plot_is_eight_by_eight() {
        let bounds = FieldBounds::standard_plot(PlotCoord::new(2, 3));
        assert_eq!(bounds.origin, CellCoord::new(16, 24));
        assert_eq!(bounds.size, UVec2::new(8, 8));
        assert_eq!(bounds.area(), 64);
        assert_eq!(bounds.cells().len(), 64);
        assert!(bounds.contains(CellCoord::new(23, 31)));
        assert!(!bounds.contains(CellCoord::new(24, 24)));
    }

    #[test]
    fn cells_round_trip_to_plot() {
        let cell = CellCoord::new(17, 25);
        assert_eq!(cell.to_plot(), PlotCoord::new(2, 3));
        assert_eq!(PlotCoord::new(2, 3).origin_cell(), CellCoord::new(16, 24));
    }
}
