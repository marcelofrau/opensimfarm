use std::collections::{BTreeMap, BTreeSet};

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::light::CascadeShadowConfigBuilder;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use sf3k_sim::{CellCoord, SimEvent};

use crate::scenery::{SIDES, Scenery, neighbor};
use crate::{SimWorld, SimWorldChanged};

#[derive(Resource)]
pub struct PreviewMaterials {
    pub mesh: Handle<Mesh>,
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
        let image = if matches!(
            id.as_str(),
            "terrain.current"
                | "terrain.meadow"
                | "terrain.meadow_autumn"
                | "terrain.meadow_winter"
                | "surface.asphalt"
                | "surface.dirt_road"
                | "surface.shoulder"
                | "surface.soil"
                | "surface.plowed"
                | "surface.stone"
                | "surface.wood"
                | "surface.fur"
                | "surface.feathers"
        ) {
            asset_server
                .load_builder()
                .with_settings(|settings: &mut ImageLoaderSettings| {
                    settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                        address_mode_u: ImageAddressMode::Repeat,
                        address_mode_v: ImageAddressMode::Repeat,
                        ..ImageSamplerDescriptor::linear()
                    });
                })
                .load(sprite.path.clone())
        } else if id.starts_with("terrain.meadow")
            || id.starts_with("surface.")
            || id.starts_with("building.")
            || id.starts_with("detail.")
        {
            asset_server
                .load_builder()
                .with_settings(|settings: &mut ImageLoaderSettings| {
                    settings.sampler = ImageSampler::linear();
                })
                .load(sprite.path.clone())
        } else {
            asset_server.load(sprite.path.clone())
        };
        let material = materials.add(StandardMaterial {
            base_color_texture: Some(image),
            unlit: !(id.starts_with("terrain.")
                || id.starts_with("building.")
                || id.starts_with("surface.")),
            perceptual_roughness: if id == "terrain.current" { 0.24 } else { 1.0 },
            reflectance: if id == "terrain.current" { 0.58 } else { 0.06 },
            double_sided: true,
            alpha_mode: if id.starts_with("detail.") {
                AlphaMode::Mask(0.5)
            } else if id.starts_with("overlay.")
                || id.starts_with("cursor.")
                || id == "prop.contact_shadow"
                || id == "effect.smoke"
            {
                AlphaMode::Blend
            } else {
                AlphaMode::Opaque
            },
            ..default()
        });
        handles.insert(id.clone(), material);
    }

    // Smooth vector 3D selection & build-preview overlays (zero pixel stair-stepping at any zoom!)
    let preview_mat = |materials: &mut Assets<StandardMaterial>, color: Color| {
        materials.add(StandardMaterial {
            // Sort every preview cell after the blended soil and lawn, including the far leg of a drag.
            depth_bias: 64.0,
            base_color: color,
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            double_sided: true,
            cull_mode: None,
            ..default()
        })
    };
    let preview_mesh = meshes.add(preview_tile_mesh());
    let valid = preview_mat(&mut materials, Color::srgba(0.24, 0.92, 0.44, 0.90));
    let invalid = preview_mat(&mut materials, Color::srgba(0.96, 0.28, 0.24, 0.92));
    let hover = preview_mat(&mut materials, Color::srgba(0.98, 0.98, 0.92, 0.80));
    commands.insert_resource(PreviewMaterials {
        mesh: preview_mesh,
        valid,
        invalid,
        hover,
    });

    let soil_mesh = meshes.add(world_soil_quad(0, 0));
    commands.insert_resource(TileMesh(Some(soil_mesh)));
    let grid = &world.0.grid;
    let ground = crate::ground::spawn(
        &mut commands,
        &mut meshes,
        &mut materials,
        grid,
        handles["terrain.meadow"].clone(),
        handles["terrain.current"].clone(),
        handles["surface.shoulder"].clone(),
        handles["surface.soil"].clone(),
        handles["surface.plowed"].clone(),
        handles["surface.stone"].clone(),
    );
    commands.insert_resource(crate::water::SurfaceMaterial(
        handles["terrain.current"].clone(),
    ));
    crate::terrain_grid::spawn(
        &mut commands,
        &mut meshes,
        &mut materials,
        grid.width(),
        grid.height(),
    );
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.86, 0.92, 1.0),
        brightness: 1900.0,
        ..default()
    });
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.96, 0.89),
            illuminance: 10_500.0,
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 2,
            first_cascade_far_bound: 92.0,
            maximum_distance: 160.0,
            ..default()
        }
        .build(),
        Transform::from_xyz(-5., 8., 4.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let scenery = Scenery::new(&mut meshes, &mut materials, &handles);
    let seasonal = scenery.seasonal_handles();
    let meadow_tex = |key: &str| {
        materials
            .get(&handles[key])
            .and_then(|mat| mat.base_color_texture.clone())
    };
    commands.insert_resource(crate::seasons::SeasonalPalette {
        meadow_material: handles["terrain.meadow"].clone(),
        meadow_overlay_material: ground.meadow_overlay_material,
        meadow_green: meadow_tex("terrain.meadow"),
        meadow_autumn: meadow_tex("terrain.meadow_autumn"),
        meadow_winter: meadow_tex("terrain.meadow_winter"),
        deciduous_trees: seasonal.deciduous_trees,
        shedding_deciduous_trees: seasonal.shedding_deciduous_trees,
        conifer_trees: seasonal.conifer_trees,
        trunk_material: seasonal.trunk_material,
        leaf_sprig_material: seasonal.leaf_sprig_material,
        grass_material: seasonal.grass_material,
        farmyard_lawn: seasonal.farmyard_lawn,
        farmyard_lawn_overlay: seasonal.farmyard_lawn_overlay,
        bare_soil_material: ground.bare_soil_material,
        water_material: handles["terrain.current"].clone(),
        snow_roof_material: seasonal.snow_roof_material,
        initialized: false,
    });
    crate::fauna::spawn(&mut commands, grid, &mut meshes, &mut materials, &handles);
    crate::season_fx::spawn(&mut commands, grid, &mut meshes, &mut materials);

    let mut entities = BTreeMap::new();
    for cell in grid.cells() {
        if let Some(entity) = scenery.spawn(&mut commands, grid, cell) {
            entities.insert(cell, entity);
        }
    }
    commands.insert_resource(scenery);
    commands.insert_resource(TileEntities(entities));
}

pub fn sync_tiles(
    world: Res<SimWorld>,
    scenery: Res<Scenery>,
    mut tiles: ResMut<TileEntities>,
    mut changes: MessageReader<SimWorldChanged>,
    mut commands: Commands,
) {
    let grid = &world.0.grid;
    let mut dirty = BTreeSet::new();
    for change in changes.read() {
        if let SimEvent::TileChanged { cell } = change.0 {
            dirty.insert(cell);
            dirty.extend(
                SIDES
                    .into_iter()
                    .filter_map(|side| neighbor(grid, cell, side)),
            );
            // Mixed road connections also depend on the diagonal surface.
            dirty.extend([IVec2::ONE, IVec2::NEG_ONE, IVec2::new(1, -1), IVec2::new(-1, 1)]
                .into_iter().filter_map(|dir| neighbor(grid, cell, dir))
                .filter(|&c| matches!(grid.feature(c), Some(sf3k_sim::CellObject::PavedRoad | sf3k_sim::CellObject::DirtRoad))));
        }
    }
    for cell in dirty {
        if let Some(entity) = tiles.0.remove(&cell) {
            commands.entity(entity).despawn();
        }
        if let Some(entity) = scenery.spawn(&mut commands, grid, cell) {
            tiles.0.insert(cell, entity);
        }
    }
}

/// Build a crisp, GPU-antialiased 3D selection/build-preview tile mesh:
/// soft translucent inner fill + razor-sharp mitered outer border frame (no pixelated PNG edges).
fn preview_tile_mesh() -> Mesh {
    let inner = 0.435_f32;
    let outer = 0.492_f32;
    let fill_col = [1.0_f32, 1.0, 1.0, 0.28];
    let rim_col = [1.0_f32, 1.0, 1.0, 1.0];

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut push_quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3], col: [f32; 4]| {
        positions.extend([a, b, c, a, c, d]);
        colors.extend([col; 6]);
    };

    // Soft translucent center fill
    push_quad(
        [-inner, 0.0, -inner],
        [-inner, 0.0, inner],
        [inner, 0.0, inner],
        [inner, 0.0, -inner],
        fill_col,
    );

    // 4 mitered crisp border edges
    let o0 = [-outer, 0.001, -outer];
    let o1 = [-outer, 0.001, outer];
    let o2 = [outer, 0.001, outer];
    let o3 = [outer, 0.001, -outer];
    let i0 = [-inner, 0.001, -inner];
    let i1 = [-inner, 0.001, inner];
    let i2 = [inner, 0.001, inner];
    let i3 = [inner, 0.001, -inner];
    push_quad(o0, o1, i1, i0, rim_col);
    push_quad(o1, o2, i2, i1, rim_col);
    push_quad(o2, o3, i3, i2, rim_col);
    push_quad(o3, o0, i0, i3, rim_col);

    let count = positions.len();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; count])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.5, 0.5]; count])
}

/// World-UV-tiled 1x1 ground quad covering one sub-cell of a 4x4 seamless texture repeat
/// so adjacent farm soil / plowed plots flow continuously with zero flat diamond edges.
fn world_soil_quad(ix: usize, iz: usize) -> Mesh {
    let u0 = ix as f32 * 0.25;
    let u1 = (ix + 1) as f32 * 0.25;
    let v0 = iz as f32 * 0.25;
    let v1 = (iz + 1) as f32 * 0.25;
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![
            [-0.5, 0.0, -0.5],
            [0.5, 0.0, -0.5],
            [0.5, 0.0, 0.5],
            [-0.5, 0.0, 0.5],
        ],
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 4]);
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[u0, v0], [u1, v0], [u1, v1], [u0, v1]],
    );
    mesh.insert_indices(Indices::U32(vec![0, 2, 1, 0, 3, 2]));
    mesh
}
