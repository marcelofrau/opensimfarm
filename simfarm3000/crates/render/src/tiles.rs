use std::collections::BTreeMap;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use sf3k_sim::{CellCoord, CellObject, SimEvent, TerrainKind, WorldGrid};

use crate::{SimWorld, SimWorldChanged};

#[derive(Resource)]
pub struct TileMaterials(pub BTreeMap<String, Handle<StandardMaterial>>);

#[derive(Resource)]
pub struct PreviewMaterials {
    pub valid: Handle<StandardMaterial>,
    pub invalid: Handle<StandardMaterial>,
    pub hover: Handle<StandardMaterial>,
}

#[derive(Resource)]
pub struct TileMesh(pub Option<Handle<Mesh>>);

#[derive(Resource)]
pub struct TileEntities(pub BTreeMap<CellCoord, Entity>);

#[derive(Component)]
pub struct TerrainTile(pub CellCoord);

pub fn setup_tiles(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    world: Res<SimWorld>,
) {
    let manifest = sf3k_assets_meta::parse_manifest(include_str!("../../../assets/manifest.yaml"))
        .expect("bundled manifest must parse");
    let mut handles = BTreeMap::new();
    for (id, sprite) in &manifest.sprites {
        let image = asset_server.load(sprite.path.clone());
        let material = materials.add(StandardMaterial {
            base_color_texture: Some(image),
            unlit: true,
            double_sided: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        });
        handles.insert(id.clone(), material);
    }

    let valid = handles
        .get("overlay.tile_valid")
        .expect("valid overlay in manifest")
        .clone();
    let invalid = handles
        .get("overlay.tile_invalid")
        .expect("invalid overlay in manifest")
        .clone();
    let hover = handles
        .get("overlay.tile_hover")
        .expect("hover overlay in manifest")
        .clone();
    commands.insert_resource(PreviewMaterials {
        valid,
        invalid,
        hover,
    });

    let mesh = meshes.add(quad_mesh());
    commands.insert_resource(TileMesh(Some(mesh.clone())));

    let mut entities = BTreeMap::new();
    for cell in world.0.grid.cells() {
        let key = material_key(&world.0.grid, cell);
        let material = handles
            .get(&key)
            .or_else(|| handles.get("terrain.grass_0"))
            .expect("terrain material")
            .clone();
        let entity = commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material),
                Transform::from_xyz(cell.x as f32, 0.0, cell.y as f32),
                TerrainTile(cell),
            ))
            .id();
        entities.insert(cell, entity);
    }
    commands.insert_resource(TileEntities(entities));
    commands.insert_resource(TileMaterials(handles));
}

pub fn sync_tiles(
    world: Res<SimWorld>,
    tiles: Res<TileEntities>,
    materials: Res<TileMaterials>,
    mut changes: MessageReader<SimWorldChanged>,
    mut query: Query<&mut MeshMaterial3d<StandardMaterial>>,
) {
    for change in changes.read() {
        let SimEvent::TileChanged { cell } = &change.0 else {
            continue;
        };
        let Some(entity) = tiles.0.get(cell) else {
            continue;
        };
        let Ok(mut material) = query.get_mut(*entity) else {
            continue;
        };
        let key = material_key(&world.0.grid, *cell);
        if let Some(handle) = materials.0.get(&key) {
            material.0 = handle.clone();
        }
    }
}

pub fn material_key(grid: &WorldGrid, cell: CellCoord) -> String {
    match grid.object(cell) {
        Some(CellObject::Fence | CellObject::Gate | CellObject::BrokenFence) => {
            return "fence.wood".to_owned();
        }
        Some(CellObject::Ditch) => return "terrain.dirt_0".to_owned(),
        _ => {}
    }
    match grid.terrain(cell) {
        TerrainKind::Grass => format!("terrain.grass_{}", (cell.x + cell.y) % 4),
        TerrainKind::BareSoil => "terrain.dirt_0".to_owned(),
        TerrainKind::PlowedSoil => "terrain.plowed".to_owned(),
        TerrainKind::Water => "terrain.water".to_owned(),
        TerrainKind::PavedRoad => "road.paved".to_owned(),
        TerrainKind::DirtRoad => "road.dirt".to_owned(),
        TerrainKind::Bridge => "road.paved".to_owned(),
        TerrainKind::DryRiverbed => "terrain.dirt_2".to_owned(),
        TerrainKind::Rock | TerrainKind::Tree => "terrain.dirt_1".to_owned(),
    }
}

fn quad_mesh() -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![
            [-0.5, 0.0, -0.5],
            [0.5, 0.0, -0.5],
            [0.5, 0.0, 0.5],
            [-0.5, 0.0, 0.5],
        ],
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        vec![[0.0, 1.0, 0.0]; 4],
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
    );
    mesh.insert_indices(Indices::U32(vec![0, 2, 1, 0, 3, 2]));
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_and_objects_map_to_manifest_ids() {
        let mut grid = WorldGrid::new(4, 4);
        let cell = CellCoord::new(1, 1);
        grid.set_terrain(cell, TerrainKind::Water);
        assert_eq!(material_key(&grid, cell), "terrain.water");
        grid.set_terrain(cell, TerrainKind::Grass);
        assert_eq!(material_key(&grid, cell), "terrain.grass_2");
        grid.set_object(cell, Some(CellObject::Fence));
        assert_eq!(material_key(&grid, cell), "fence.wood");
    }
}
