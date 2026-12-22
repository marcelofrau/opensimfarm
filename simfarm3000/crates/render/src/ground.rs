use crate::{
    details,
    water::{LilyPad, ShoreFoamMaterial},
};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::PrimitiveTopology;
use sf3k_sim::{CellCoord, TerrainKind, WorldGrid};
use std::f32::consts::TAU;

pub(crate) const MEADOW_Y: f32 = -0.025;
pub(crate) const RIVER_Y: f32 = -0.005;

/// Precomputed organic spatial noise & base RGB per vertex on the `MeadowCrossfade` mesh
/// so seasonal ground transitions creep organically across the map in soft dappled patches
/// instead of flashing uniformly all at once.
#[derive(Resource)]
pub(crate) struct GroundCrossfadeState {
    pub mesh: Handle<Mesh>,
    pub base_rgb: Vec<[f32; 3]>,
    pub patch_noise: Vec<f32>,
}

pub(crate) struct GroundHandles {
    pub meadow_overlay_material: Handle<StandardMaterial>,
    pub bare_soil_material: Option<Handle<StandardMaterial>>,
}

pub(crate) fn update_crossfade_mesh(
    mesh: &mut Mesh,
    state: &GroundCrossfadeState,
    progress: f32,
    toward_bright: bool,
) {
    let Some(bevy::mesh::VertexAttributeValues::Float32x4(colors)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR)
    else {
        return;
    };
    if colors.len() != state.base_rgb.len() {
        return;
    }
    // Gamma-balanced ramp prevents dark->snow transitions from jumping too fast at the start
    let p = if toward_bright {
        progress.clamp(0.0, 1.0).powf(1.45)
    } else {
        progress.clamp(0.0, 1.0)
    };
    const SPREAD: f32 = 0.62;
    for ((col, &rgb), &noise) in colors
        .iter_mut()
        .zip(&state.base_rgb)
        .zip(&state.patch_noise)
    {
        let local = ((p * (1.0 + SPREAD) - noise * SPREAD) / 1.0).clamp(0.0, 1.0);
        let alpha = local * local * (3.0 - 2.0 * local);
        *col = [rgb[0], rgb[1], rgb[2], alpha];
    }
}

fn srgb(r: u8, g: u8, b: u8) -> Vec3 {
    let linear = Color::srgb_u8(r, g, b).to_linear();
    Vec3::new(linear.red, linear.green, linear.blue)
}

#[allow(clippy::too_many_arguments)]
pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    map: &WorldGrid,
    meadow: Handle<StandardMaterial>,
    water: Handle<StandardMaterial>,
    shoulder: Handle<StandardMaterial>,
    soil: Handle<StandardMaterial>,
    plowed: Handle<StandardMaterial>,
    stone: Handle<StandardMaterial>,
) -> GroundHandles {
    let size = Vec2::new(map.width() as f32, map.height() as f32);
    let center = (size - Vec2::ONE) * 0.5;
    let (base_mesh, _, _) = meadow_plane(size);
    let (overlay_mesh, base_rgb, patch_noise) = meadow_plane(size);
    let base_handle = meshes.add(base_mesh);
    let overlay_handle = meshes.add(overlay_mesh);
    commands.insert_resource(GroundCrossfadeState {
        mesh: overlay_handle.clone(),
        base_rgb,
        patch_noise,
    });
    commands.spawn((
        Mesh3d(base_handle),
        MeshMaterial3d(meadow),
        NotShadowCaster,
        Transform::from_xyz(center.x, MEADOW_Y, center.y)
            .with_scale(Vec3::new(size.x, 1.0, size.y)),
    ));
    let meadow_overlay = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.0,
        reflectance: 0.06,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    commands.spawn((
        Mesh3d(overlay_handle),
        MeshMaterial3d(meadow_overlay.clone()),
        crate::seasons::MeadowCrossfade,
        NotShadowCaster,
        Visibility::Hidden,
        Transform::from_xyz(center.x, MEADOW_Y + 0.0022, center.y)
            .with_scale(Vec3::new(size.x, 1.0, size.y)),
    ));

    // The map outline is a textured geological cutaway below the playable plane, not extra cells.
    let soil_texture = materials
        .get(&soil)
        .and_then(|mat| mat.base_color_texture.clone());
    let plowed_texture = materials
        .get(&plowed)
        .and_then(|mat| mat.base_color_texture.clone());
    let stone_texture = materials
        .get(&stone)
        .and_then(|mat| mat.base_color_texture.clone());
    let bank_texture = materials
        .get(&shoulder)
        .and_then(|mat| mat.base_color_texture.clone());
    for (y, height, color, tex) in [
        (-0.20, 0.34, Color::srgb(0.68, 0.56, 0.42), soil_texture.clone()),
        (-0.63, 0.52, Color::srgb(0.56, 0.45, 0.35), soil_texture.clone()),
        (-1.30, 0.82, Color::srgb(0.46, 0.44, 0.40), stone_texture),
    ] {
        commands.spawn((
            Mesh3d(meshes.add(cutaway_slab(size.x, height, size.y, 4.0))),
            NotShadowCaster,
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: color,
                base_color_texture: tex,
                perceptual_roughness: 0.96,
                reflectance: 0.05,
                ..default()
            })),
            Transform::from_xyz(center.x, y, center.y),
        ));
    }

    // Soft organic feathered soil surfaces flush over the meadow so dirt/plowed plots blend smoothly into grass!
    let mut bare_soil_material = None;
    for (kind, tex, y_off, uv_scale) in [
        (TerrainKind::BareSoil, soil_texture, MEADOW_Y + 0.004, 0.22),
        (TerrainKind::PlowedSoil, plowed_texture, MEADOW_Y + 0.006, 0.34),
        (TerrainKind::DryRiverbed, bank_texture.clone(), MEADOW_Y + 0.005, 0.30),
    ] {
        if let Some(surface) = feathered_terrain_surface(map, kind, y_off, uv_scale) {
            let mat = materials.add(StandardMaterial {
                base_color: Color::WHITE,
                base_color_texture: tex,
                perceptual_roughness: 0.96,
                reflectance: 0.05,
                alpha_mode: AlphaMode::Blend,
                ..default()
            });
            if kind == TerrainKind::BareSoil {
                bare_soil_material = Some(mat.clone());
            }
            commands.spawn((
                Mesh3d(meshes.add(surface)),
                MeshMaterial3d(mat),
                NotShadowCaster,
            ));
        }
    }

    let water_texture = materials
        .get(&water)
        .and_then(|mat| mat.base_color_texture.clone());

    // 1. Warm sandy / pebbly dry riverbank (textured with Nano Banana shoulder.png!)
    let dry_bank_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: bank_texture.clone(),
        perceptual_roughness: 0.94,
        reflectance: 0.06,
        ..default()
    });
    let river = river_depths(map);
    if let Some(surface) = shoreline_shaded(&river, 0.24, -0.020, 0.42, |depth| {
        let t = ((depth - 0.24) / 0.24).clamp(0.0, 1.0);
        let dry = srgb(242, 224, 184);
        let damp = srgb(186, 162, 126);
        dry.lerp(damp, t)
    }) {
        commands.spawn((
            Mesh3d(meshes.add(surface)),
            MeshMaterial3d(dry_bank_mat),
            NotShadowCaster,
        ));
    }

    // 2. Damp wet-earth shoreline rim right at the waterline
    let wet_bank_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: bank_texture,
        perceptual_roughness: 0.48,
        reflectance: 0.28,
        ..default()
    });
    if let Some(surface) = shoreline_shaded(&river, 0.37, -0.015, 0.42, |depth| {
        let t = ((depth - 0.37) / 0.20).clamp(0.0, 1.0);
        let wet_sand = srgb(162, 144, 114);
        let river_bed = srgb(98, 128, 122);
        wet_sand.lerp(river_bed, t)
    }) {
        commands.spawn((
            Mesh3d(meshes.add(surface)),
            MeshMaterial3d(wet_bank_mat),
            NotShadowCaster,
        ));
    }

    // 3. Soft animated shoreline foam & sunlit shallows rim
    let foam_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.84, 0.96, 0.96, 0.56),
        base_color_texture: water_texture,
        perceptual_roughness: 0.30,
        reflectance: 0.45,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    commands.insert_resource(ShoreFoamMaterial(foam_mat.clone()));
    if let Some(surface) = shoreline_shaded(&river, 0.44, -0.010, 0.32, |depth| {
        let t = ((depth - 0.44) / 0.14).clamp(0.0, 1.0);
        let seafoam = srgb(218, 244, 242);
        let shallow = srgb(112, 198, 198);
        seafoam.lerp(shallow, t)
    }) {
        commands.spawn((
            Mesh3d(meshes.add(surface)),
            MeshMaterial3d(foam_mat),
            NotShadowCaster,
        ));
    }

    // 4. Main flowing stylized river surface with smooth shallow-turquoise -> deep-sapphire depth gradient
    if let Some(surface) = shoreline_shaded(&river, 0.49, RIVER_Y, 0.23, |depth| {
        let shallow = srgb(116, 198, 198);
        let mid = srgb(62, 146, 190);
        let deep = srgb(38, 102, 152);
        if depth < 0.74 {
            let t = ((depth - 0.49) / 0.25).clamp(0.0, 1.0);
            shallow.lerp(mid, t)
        } else {
            let t = ((depth - 0.74) / 0.26).clamp(0.0, 1.0);
            mid.lerp(deep, t)
        }
    }) {
        commands.spawn((
            Mesh3d(meshes.add(surface)),
            MeshMaterial3d(water),
            NotShadowCaster,
        ));
    }

    // 5. Charming floating 3D lily pads & occasional water-lily blossoms on calm river eddies
    spawn_lily_pads(commands, meshes, materials, map);
    GroundHandles {
        meadow_overlay_material: meadow_overlay,
        bare_soil_material,
    }
}

fn spawn_lily_pads(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    map: &WorldGrid,
) {
    let pad_plain = meshes.add(lily_pad_mesh(false));
    let pad_bloom = meshes.add(lily_pad_mesh(true));
    let pad_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.72,
        reflectance: 0.14,
        double_sided: true,
        cull_mode: None,
        ..default()
    });

    for cell in map.cells() {
        if map.ground(cell) != TerrainKind::Water || map.feature(cell).is_some() {
            continue;
        }
        // Only place lily pads in calm near-bank water (has at least one land neighbor within 1 cell)
        let mut land_neighbors = 0_u8;
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let nx = cell.x as i32 + dx;
            let nz = cell.y as i32 + dz;
            if nx >= 0
                && nz >= 0
                && (nx as u32) < map.width()
                && (nz as u32) < map.height()
                && map.ground(CellCoord::new(nx as u32, nz as u32)) != TerrainKind::Water
            {
                land_neighbors += 1;
            }
        }
        if land_neighbors == 0 {
            continue;
        }
        let hash = details::cell_hash(cell);
        if !hash.is_multiple_of(11) {
            continue;
        }
        let has_flower = (hash >> 7).is_multiple_of(3);
        let scale = 0.85 + ((hash >> 10) % 4) as f32 * 0.12;
        let yaw = ((hash >> 3) % 16) as f32 * TAU / 16.0;
        let ox = (((hash >> 14) & 7) as f32 - 3.5) * 0.055;
        let oz = (((hash >> 18) & 7) as f32 - 3.5) * 0.055;
        let base_y = -0.001;
        commands.spawn((
            Mesh3d(if has_flower {
                pad_bloom.clone()
            } else {
                pad_plain.clone()
            }),
            MeshMaterial3d(pad_mat.clone()),
            Transform::from_xyz(cell.x as f32 + ox, base_y, cell.y as f32 + oz)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(scale)),
            LilyPad {
                cell,
                base_y,
                base_yaw: yaw,
                phase: (hash & 255) as f32 * 0.17,
            },
            Visibility::Inherited,
            NotShadowCaster,
        ));
    }
}

/// Build a stylized 3D notched lily pad cluster (2 overlapping leaves + optional lotus blossom).
fn lily_pad_mesh(with_flower: bool) -> Mesh {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();
    let mut uvs = Vec::new();

    let mut tri = |p: [Vec3; 3], n: Vec3, c: [Vec3; 3]| {
        for i in 0..3 {
            positions.push(p[i].to_array());
            normals.push(n.to_array());
            colors.push(c[i].extend(1.0).to_array());
            uvs.push([0.5, 0.5]);
        }
    };

    let leaf_center = srgb(62, 128, 52);
    let leaf_edge = srgb(92, 162, 66);
    let mut add_pad = |center: Vec3, radius: f32, notch_angle: f32| {
        const SEGS: usize = 10;
        let span = TAU * 0.88;
        for i in 0..SEGS {
            let a0 = notch_angle + i as f32 * span / SEGS as f32;
            let a1 = notch_angle + (i + 1) as f32 * span / SEGS as f32;
            let p0 = center + Vec3::new(a0.cos() * radius, 0.004, a0.sin() * radius);
            let p1 = center + Vec3::new(a1.cos() * radius, 0.004, a1.sin() * radius);
            tri([center, p1, p0], Vec3::Y, [leaf_center, leaf_edge, leaf_edge]);
        }
    };

    add_pad(Vec3::ZERO, 0.145, 0.4);
    add_pad(Vec3::new(0.15, 0.002, -0.09), 0.105, 2.7);

    if with_flower {
        let petal_outer = srgb(248, 214, 224);
        let petal_inner = srgb(254, 246, 236);
        let core_gold = srgb(246, 198, 58);
        let origin = Vec3::new(0.0, 0.012, 0.0);
        const PETALS: usize = 6;
        for i in 0..PETALS {
            let ang = i as f32 * TAU / PETALS as f32;
            let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
            let side = Vec3::new(-dir.z, 0.0, dir.x);
            let p_l = origin + dir * 0.025 - side * 0.020 + Vec3::Y * 0.026;
            let p_r = origin + dir * 0.025 + side * 0.020 + Vec3::Y * 0.026;
            let tip = origin + dir * 0.068 + Vec3::Y * 0.036;
            let n = (Vec3::Y + dir * 0.35).normalize();
            tri([origin, p_r, p_l], n, [core_gold, petal_inner, petal_inner]);
            tri([p_l, p_r, tip], n, [petal_inner, petal_inner, petal_outer]);
        }
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

/// Subdivided ground plane with serene world-scale repeating UVs (24 cells per 1024px repeat)
/// plus smooth low-frequency macro vertex-color terrain variation AND per-vertex organic
/// seasonal transition noise (`0.0..=1.0`) so seasons creep across the map in dappled patches.
fn meadow_plane(size: Vec2) -> (Mesh, Vec<[f32; 3]>, Vec<f32>) {
    const SUBDIV: usize = 40;
    const TILE_CELLS: f32 = 24.0;

    let mut positions = Vec::with_capacity(SUBDIV * SUBDIV * 6);
    let mut normals = Vec::with_capacity(SUBDIV * SUBDIV * 6);
    let mut colors = Vec::with_capacity(SUBDIV * SUBDIV * 6);
    let mut uvs = Vec::with_capacity(SUBDIV * SUBDIV * 6);
    let mut base_rgb = Vec::with_capacity(SUBDIV * SUBDIV * 6);
    let mut patch_noise = Vec::with_capacity(SUBDIV * SUBDIV * 6);

    let vertex = |ix: usize, iz: usize| -> ([f32; 3], [f32; 3], [f32; 2], f32) {
        let fx = ix as f32 / SUBDIV as f32;
        let fz = iz as f32 / SUBDIV as f32;
        let wx = fx * size.x;
        let wz = fz * size.y;
        // Gentle multi-octave macro sunlit/valley variation breaks up tiling at far zoom
        let macro_a = (wx * 0.085 + (wz * 0.062).sin() * 1.4).sin();
        let macro_b = (wz * 0.095 - (wx * 0.071).cos() * 1.2).cos();
        let macro_c = ((wx + wz) * 0.048).sin() * ((wx - wz) * 0.055).cos();
        let patch = 0.45 * macro_a + 0.35 * macro_b + 0.20 * macro_c;
        let r = (1.00 + patch * 0.075).clamp(0.86, 1.12);
        let g = (1.00 + patch * 0.055 + macro_b * 0.025).clamp(0.88, 1.12);
        let b = (1.00 - patch * 0.045).clamp(0.86, 1.10);
        // Multi-scale organic seasonal wave field in [0, 1] (~16-40 cell rolling patches)
        let n1 = (wx * 0.14 + (wz * 0.11).sin() * 1.8).sin();
        let n2 = (wz * 0.16 - (wx * 0.12).cos() * 1.6).cos();
        let n3 = ((wx * 0.27 - wz * 0.23) + (wx * 0.07).sin() * 2.0).sin();
        let noise = ((0.44 * n1 + 0.34 * n2 + 0.22 * n3) * 0.5 + 0.5).clamp(0.0, 1.0);
        (
            [fx - 0.5, 0.0, fz - 0.5],
            [r, g, b],
            [wx / TILE_CELLS, wz / TILE_CELLS],
            noise,
        )
    };

    for iz in 0..SUBDIV {
        for ix in 0..SUBDIV {
            let a = vertex(ix, iz);
            let b = vertex(ix + 1, iz);
            let c = vertex(ix + 1, iz + 1);
            let d = vertex(ix, iz + 1);
            for (p, rgb, uv, noise) in [a, c, b, a, d, c] {
                positions.push(p);
                normals.push([0.0, 1.0, 0.0]);
                colors.push([rgb[0], rgb[1], rgb[2], 1.0]);
                uvs.push(uv);
                base_rgb.push(rgb);
                patch_noise.push(noise);
            }
        }
    }

    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    (mesh, base_rgb, patch_noise)
}

/// World-UV-mapped geological cutaway box along the edges of the map island.
fn cutaway_slab(w: f32, h: f32, d: f32, tile: f32) -> Mesh {
    let hx = w * 0.5;
    let hy = h * 0.5;
    let hz = d * 0.5;
    let b0 = Vec3::new(-hx, -hy, -hz);
    let b1 = Vec3::new(hx, -hy, -hz);
    let b2 = Vec3::new(hx, -hy, hz);
    let b3 = Vec3::new(-hx, -hy, hz);
    let t0 = Vec3::new(-hx, hy, -hz);
    let t1 = Vec3::new(hx, hy, -hz);
    let t2 = Vec3::new(hx, hy, hz);
    let t3 = Vec3::new(-hx, hy, hz);

    let mut positions = Vec::with_capacity(24);
    let mut normals = Vec::with_capacity(24);
    let mut uvs = Vec::with_capacity(24);

    let mut quad = |p: [Vec3; 4], span: f32, height: f32| {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let u = span / tile;
        let v = height / tile;
        let coords = [[0.0, v], [u, v], [u, 0.0], [0.0, 0.0]];
        for &idx in &[0, 1, 2, 0, 2, 3] {
            positions.push(p[idx].to_array());
            normals.push(n.to_array());
            uvs.push(coords[idx]);
        }
    };

    // Only the 4 visible exterior cutaway cliff sides need geometry
    quad([b3, b2, t2, t3], w, h);
    quad([b1, b0, t0, t1], w, h);
    quad([b2, b1, t1, t2], d, h);
    quad([b0, b3, t3, t0], d, h);

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

/// Build an organically feathered alpha-blended surface for a ground terrain type (`BareSoil`,
/// `PlowedSoil`, `DryRiverbed`) so farm plots blend softly into the surrounding meadow grass
/// instead of cutting with harsh razor-straight edges.
fn feathered_terrain_surface(
    map: &WorldGrid,
    kind: TerrainKind,
    y: f32,
    uv_scale: f32,
) -> Option<Mesh> {
    let w = map.width() as i32;
    let h = map.height() as i32;
    let matches = |x: i32, z: i32| -> bool {
        x >= 0
            && z >= 0
            && x < w
            && z < h
            && map.ground(CellCoord::new(x as u32, z as u32)) == kind
    };

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();

    // Subtle organic macro tint + gentle wavy edge feather width
    let tint_at = |wx: f32, wz: f32, alpha: f32| -> [f32; 4] {
        let wave = (wx * 0.27 + (wz * 0.19).sin()).sin() * 0.045;
        [1.0 + wave, 1.0 + wave * 0.85, 1.0 + wave * 0.55, alpha]
    };
    let mut push_tri = |a: (Vec2, f32), b: (Vec2, f32), c: (Vec2, f32)| {
        for (p, alpha) in [a, b, c] {
            positions.push([p.x, y, p.y]);
            colors.push(tint_at(p.x, p.y, alpha));
            uvs.push([p.x * uv_scale, p.y * uv_scale]);
        }
    };

    let feather_at = |wx: f32, wz: f32| -> f32 {
        0.26 + 0.07 * (wx * 1.45 + wz * 1.15).sin() + 0.04 * (wx * 2.3 - wz * 1.9).cos()
    };

    for z in 0..h {
        for x in 0..w {
            if !matches(x, z) {
                continue;
            }
            let cx = x as f32;
            let cz = z as f32;
            let n_n = matches(x, z - 1);
            let n_s = matches(x, z + 1);
            let n_w = matches(x - 1, z);
            let n_e = matches(x + 1, z);

            // Corner alpha: 1.0 inside solid soil, 0.88 on outer edges, 0.72 on exposed outer corners
            let corner_alpha = |adj_a: bool, adj_b: bool, diag: bool| -> f32 {
                if adj_a && adj_b && diag {
                    1.0
                } else if adj_a && adj_b {
                    0.94
                } else if adj_a || adj_b {
                    0.88
                } else {
                    0.70
                }
            };
            let a_nw = corner_alpha(n_n, n_w, matches(x - 1, z - 1));
            let a_ne = corner_alpha(n_n, n_e, matches(x + 1, z - 1));
            let a_se = corner_alpha(n_s, n_e, matches(x + 1, z + 1));
            let a_sw = corner_alpha(n_s, n_w, matches(x - 1, z + 1));

            let p_nw = Vec2::new(cx - 0.5, cz - 0.5);
            let p_ne = Vec2::new(cx + 0.5, cz - 0.5);
            let p_se = Vec2::new(cx + 0.5, cz + 0.5);
            let p_sw = Vec2::new(cx - 0.5, cz + 0.5);

            // Core cell quad (CW from +Y: NW -> NE -> SE -> SW)
            push_tri((p_nw, a_nw), (p_se, a_se), (p_ne, a_ne));
            push_tri((p_nw, a_nw), (p_sw, a_sw), (p_se, a_se));

            // Soft feathered outward transition skirts along any edge bordering grass
            if !n_n {
                let fnw = p_nw + Vec2::new(0.0, -feather_at(p_nw.x, p_nw.y));
                let fne = p_ne + Vec2::new(0.0, -feather_at(p_ne.x, p_ne.y));
                push_tri((fnw, 0.0), (p_ne, a_ne), (fne, 0.0));
                push_tri((fnw, 0.0), (p_nw, a_nw), (p_ne, a_ne));
            }
            if !n_s {
                let fse = p_se + Vec2::new(0.0, feather_at(p_se.x, p_se.y));
                let fsw = p_sw + Vec2::new(0.0, feather_at(p_sw.x, p_sw.y));
                push_tri((p_sw, a_sw), (fse, 0.0), (p_se, a_se));
                push_tri((p_sw, a_sw), (fsw, 0.0), (fse, 0.0));
            }
            if !n_w {
                let fnw = p_nw + Vec2::new(-feather_at(p_nw.x, p_nw.y), 0.0);
                let fsw = p_sw + Vec2::new(-feather_at(p_sw.x, p_sw.y), 0.0);
                push_tri((fnw, 0.0), (p_sw, a_sw), (p_nw, a_nw));
                push_tri((fnw, 0.0), (fsw, 0.0), (p_sw, a_sw));
            }
            if !n_e {
                let fne = p_ne + Vec2::new(feather_at(p_ne.x, p_ne.y), 0.0);
                let fse = p_se + Vec2::new(feather_at(p_se.x, p_se.y), 0.0);
                push_tri((p_ne, a_ne), (fse, 0.0), (fne, 0.0));
                push_tri((p_ne, a_ne), (p_se, a_se), (fse, 0.0));
            }

            // Rounded feathered outer corners where two exposed edges meet (all CCW +Y upward)
            if !n_n && !n_w {
                let r = feather_at(p_nw.x, p_nw.y);
                let c_n = p_nw + Vec2::new(0.0, -r);
                let c_w = p_nw + Vec2::new(-r, 0.0);
                let c_d = p_nw + Vec2::new(-r * 0.72, -r * 0.72);
                push_tri((p_nw, a_nw), (c_n, 0.0), (c_d, 0.0));
                push_tri((p_nw, a_nw), (c_d, 0.0), (c_w, 0.0));
            }
            if !n_n && !n_e {
                let r = feather_at(p_ne.x, p_ne.y);
                let c_n = p_ne + Vec2::new(0.0, -r);
                let c_e = p_ne + Vec2::new(r, 0.0);
                let c_d = p_ne + Vec2::new(r * 0.72, -r * 0.72);
                push_tri((p_ne, a_ne), (c_e, 0.0), (c_d, 0.0));
                push_tri((p_ne, a_ne), (c_d, 0.0), (c_n, 0.0));
            }
            if !n_s && !n_e {
                let r = feather_at(p_se.x, p_se.y);
                let c_s = p_se + Vec2::new(0.0, r);
                let c_e = p_se + Vec2::new(r, 0.0);
                let c_d = p_se + Vec2::new(r * 0.72, r * 0.72);
                push_tri((p_se, a_se), (c_s, 0.0), (c_d, 0.0));
                push_tri((p_se, a_se), (c_d, 0.0), (c_e, 0.0));
            }
            if !n_s && !n_w {
                let r = feather_at(p_sw.x, p_sw.y);
                let c_s = p_sw + Vec2::new(0.0, r);
                let c_w = p_sw + Vec2::new(-r, 0.0);
                let c_d = p_sw + Vec2::new(-r * 0.72, r * 0.72);
                push_tri((p_sw, a_sw), (c_w, 0.0), (c_d, 0.0));
                push_tri((p_sw, a_sw), (c_d, 0.0), (c_s, 0.0));
            }
        }
    }

    if positions.is_empty() {
        return None;
    }

    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; positions.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions),
    )
}

// Smooth water-density field sampled over a wider neighborhood so river shorelines curve
// organically and vertex colors transition cleanly from shallow turquoise to deep cerulean.
// Visual only; tools still pick and validate against the square simulation grid.
fn river_depths(map: &WorldGrid) -> Vec<[(Vec2, f32); 4]> {
    let w = map.width() as i32;
    let h = map.height() as i32;
    let water = |x: i32, z: i32| {
        let cell = CellCoord::new(x.clamp(0, w - 1) as u32, z.clamp(0, h - 1) as u32);
        f32::from(map.ground(cell) == TerrainKind::Water)
    };
    // Sample a cubic B-spline at quarter-cell intervals, sharing the same contour across layers.
    let weights = |t: f32| {
        [
            (1. - t).powi(3) / 6.,
            (4. - 6. * t * t + 3. * t.powi(3)) / 6.,
            (1. + 3. * t + 3. * t * t - 3. * t.powi(3)) / 6.,
            t.powi(3) / 6.,
        ]
    };
    let stride = (w + 4) as usize;
    let mut density = Vec::with_capacity(stride * (h + 4) as usize);
    for z in -2..h + 2 {
        for x in -2..w + 2 {
            let sides = water(x - 1, z) + water(x + 1, z) + water(x, z - 1) + water(x, z + 1);
            density.push(water(x, z) * 0.52 + sides * 0.12);
        }
    }
    let sample = |x: i32, z: i32| {
        let p = Vec2::new(x as f32, z as f32) * 0.25;
        let base = p.floor();
        let start = (base.y as i32 + 1) as usize * stride + (base.x as i32 + 1) as usize;
        let wx = weights(p.x - base.x);
        let mut depth = 0.;
        for (row, wz) in weights(p.y - base.y).into_iter().enumerate() {
            for (col, weight) in wx.into_iter().enumerate() {
                depth += density[start + row * stride + col] * weight * wz;
            }
        }
        (p, depth)
    };
    let mut river = Vec::new();
    let mut row = vec![(Vec2::ZERO, 0.); 4 * w as usize + 1];
    for z in -2..=4 * h - 2 {
        let mut left = (Vec2::ZERO, 0.);
        let mut above_left = left;
        for x in -2..=4 * w - 2 {
            let current = sample(x, z);
            let above = std::mem::replace(&mut row[(x + 2) as usize], current);
            let corners = [above_left, left, current, above];
            left = current;
            above_left = above;
            if x > -2 && z > -2 && corners.iter().any(|corner| corner.1 >= 0.24) {
                river.push(corners);
            }
        }
    }
    river
}

fn shoreline_shaded(
    river: &[[(Vec2, f32); 4]],
    threshold: f32,
    height: f32,
    uv_scale: f32,
    color_fn: impl Fn(f32) -> Vec3,
) -> Option<Mesh> {
    let mut vertices = Vec::new();
    let mut colors = Vec::new();
    for corners in river {
        if corners.iter().all(|corner| corner.1 < threshold) {
            continue;
        }
        if corners.iter().all(|corner| corner.1 >= threshold) {
            for i in [0, 1, 2, 0, 2, 3] {
                let (p, depth) = corners[i];
                vertices.push([p.x, height, p.y]);
                colors.push(color_fn(depth).extend(1.0).to_array());
            }
            continue;
        }
        let middle = (
            (corners[0].0 + corners[2].0) * 0.5,
            corners.iter().map(|corner| corner.1).sum::<f32>() * 0.25,
        );
        for i in 0..4 {
            let triangle = [corners[i], corners[(i + 1) % 4], middle];
            let mut polygon: Vec<(Vec2, f32)> = Vec::with_capacity(4);
            for j in 0..3 {
                let (p, value) = triangle[j];
                let (next, next_value) = triangle[(j + 1) % 3];
                if value >= threshold {
                    polygon.push((p, value));
                }
                if (value >= threshold) != (next_value >= threshold) {
                    let t = (threshold - value) / (next_value - value);
                    polygon.push((p.lerp(next, t), threshold));
                }
            }
            for j in 1..polygon.len().saturating_sub(1) {
                for (p, depth) in [polygon[0], polygon[j], polygon[j + 1]] {
                    vertices.push([p.x, height, p.y]);
                    colors.push(color_fn(depth).extend(1.0).to_array());
                }
            }
        }
    }
    if vertices.is_empty() {
        return None;
    }
    let uv: Vec<_> = vertices
        .iter()
        .map(|&[x, _, z]| {
            let warp = (z * 0.53 + (x * 0.81).sin()).sin() * 0.28;
            [
                (x + warp) * uv_scale,
                (z + 0.18 * (x * 1.2 + z * 0.74).cos()) * uv_scale,
            ]
        })
        .collect();
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_NORMAL,
            vec![[0.0, 1.0, 0.0]; vertices.len()],
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vertices),
    )
}

#[test]
fn river_rounds_steps_and_reaches_map_edges() {
    let mut grid = WorldGrid::new(9, 8);
    assert!(river_depths(&grid).is_empty());
    for z in 0..8 {
        let start = if z < 4 { 2 } else { 3 };
        for x in start..start + 3 {
            grid.set_terrain(CellCoord::new(x, z), TerrainKind::Water);
        }
    }
    let river = river_depths(&grid);
    let points = || river.iter().flatten();
    for z in [-0.5, 3.5, 7.5] {
        assert!(points().any(|(p, d)| p.y == z && *d > 0.8));
    }
    let depth = |z| points().find(|(p, _)| *p == Vec2::new(2., z)).unwrap().1;
    assert!(depth(3.) > depth(3.25) && depth(3.25) > depth(3.5));
    assert!((depth(3.5) - 0.5).abs() < 0.01);
}
