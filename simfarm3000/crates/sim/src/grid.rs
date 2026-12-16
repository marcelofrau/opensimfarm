use serde::{Deserialize, Serialize};

use crate::CellCoord;

pub type FieldId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TerrainKind {
    Grass,
    BareSoil,
    PlowedSoil,
    Water,
    DryRiverbed,
    PavedRoad,
    DirtRoad,
    Bridge,
    Rock,
    Tree,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OwnerId {
    Unowned,
    Player,
    Town,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellObject {
    Fence,
    Gate,
    BrokenFence,
    Ditch,
    Valve,
    WaterTrough,
    HayPile,
    Building(u32),
    CropTile(FieldId),
    // Keep old variant indices stable for the v1 save codec.
    PavedRoad,
    DirtRoad,
    Tree,
    Rock,
    Pump,
    ClosedValve,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldGrid {
    width: u32,
    height: u32,
    terrain: Vec<TerrainKind>,
    elevation: Vec<i8>,
    moisture: Vec<u8>,
    owner: Vec<OwnerId>,
    object: Vec<Option<CellObject>>,
    field_id: Vec<Option<FieldId>>,
}

impl WorldGrid {
    pub fn new(width: u32, height: u32) -> Self {
        let len = (width as usize).saturating_mul(height as usize);
        Self {
            width,
            height,
            terrain: vec![TerrainKind::Grass; len],
            elevation: vec![0; len],
            moisture: vec![0; len],
            owner: vec![OwnerId::Unowned; len],
            object: vec![None; len],
            field_id: vec![None; len],
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub(crate) fn has_dimensions(&self, width: u32, height: u32) -> bool {
        self.width == width
            && self.height == height
            && (width as usize)
                .checked_mul(height as usize)
                .is_some_and(|len| {
                    [
                        self.terrain.len(),
                        self.elevation.len(),
                        self.moisture.len(),
                        self.owner.len(),
                        self.object.len(),
                        self.field_id.len(),
                    ]
                    .into_iter()
                    .all(|layer| layer == len)
                })
    }

    pub fn in_bounds(&self, cell: CellCoord) -> bool {
        cell.in_bounds(self.width, self.height)
    }

    pub fn cells(&self) -> impl Iterator<Item = CellCoord> + '_ {
        (0..self.height).flat_map(move |y| (0..self.width).map(move |x| CellCoord::new(x, y)))
    }

    fn index(&self, cell: CellCoord) -> usize {
        debug_assert!(self.in_bounds(cell));
        (cell.y as usize) * (self.width as usize) + (cell.x as usize)
    }

    pub fn terrain(&self, cell: CellCoord) -> TerrainKind {
        self.terrain[self.index(cell)]
    }

    pub fn set_terrain(&mut self, cell: CellCoord, kind: TerrainKind) {
        let i = self.index(cell);
        self.terrain[i] = kind;
    }

    /// The surface beneath infrastructure and props, including old v1 maps.
    pub fn ground(&self, cell: CellCoord) -> TerrainKind {
        match self.terrain(cell) {
            TerrainKind::PavedRoad
            | TerrainKind::DirtRoad
            | TerrainKind::Tree
            | TerrainKind::Rock => TerrainKind::Grass,
            TerrainKind::Bridge => TerrainKind::Water,
            ground => ground,
        }
    }

    pub fn feature(&self, cell: CellCoord) -> Option<CellObject> {
        self.object(cell)
            .clone()
            .or_else(|| match self.terrain(cell) {
                TerrainKind::PavedRoad | TerrainKind::Bridge => Some(CellObject::PavedRoad),
                TerrainKind::DirtRoad => Some(CellObject::DirtRoad),
                TerrainKind::Tree => Some(CellObject::Tree),
                TerrainKind::Rock => Some(CellObject::Rock),
                _ => None,
            })
    }

    pub fn elevation(&self, cell: CellCoord) -> i8 {
        self.elevation[self.index(cell)]
    }

    pub fn set_elevation(&mut self, cell: CellCoord, value: i8) {
        let i = self.index(cell);
        self.elevation[i] = value;
    }

    pub fn moisture(&self, cell: CellCoord) -> u8 {
        self.moisture[self.index(cell)]
    }

    pub fn set_moisture(&mut self, cell: CellCoord, value: u8) {
        let i = self.index(cell);
        self.moisture[i] = value;
    }

    pub fn owner(&self, cell: CellCoord) -> OwnerId {
        self.owner[self.index(cell)]
    }

    pub fn set_owner(&mut self, cell: CellCoord, owner: OwnerId) {
        let i = self.index(cell);
        self.owner[i] = owner;
    }

    pub fn object(&self, cell: CellCoord) -> &Option<CellObject> {
        &self.object[self.index(cell)]
    }

    pub fn set_object(&mut self, cell: CellCoord, object: Option<CellObject>) {
        let i = self.index(cell);
        self.object[i] = object;
    }

    pub fn field_id(&self, cell: CellCoord) -> Option<FieldId> {
        self.field_id[self.index(cell)]
    }

    pub fn set_field_id(&mut self, cell: CellCoord, id: Option<FieldId>) {
        let i = self.index(cell);
        self.field_id[i] = id;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_are_flat_and_indexed_by_row() {
        let mut grid = WorldGrid::new(4, 3);
        assert_eq!(grid.terrain.len(), 12);
        let cell = CellCoord::new(2, 1);
        grid.set_terrain(cell, TerrainKind::PlowedSoil);
        grid.set_owner(cell, OwnerId::Player);
        assert_eq!(grid.terrain(cell), TerrainKind::PlowedSoil);
        assert_eq!(grid.owner(cell), OwnerId::Player);
        assert_eq!(grid.terrain(CellCoord::new(2, 0)), TerrainKind::Grass);
    }

    #[test]
    fn cell_iterator_covers_whole_grid() {
        let grid = WorldGrid::new(3, 2);
        assert_eq!(grid.cells().count(), 6);
        assert_eq!(grid.cells().last(), Some(CellCoord::new(2, 1)));
    }
}
