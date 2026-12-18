use crate::{
    details, farmyard,
    ground::MEADOW_Y,
    trees::{Canopy, Tree},
};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::PrimitiveTopology;
use sf3k_sim::{CellCoord, CellObject, OwnerId, PLOT_SIZE, TerrainKind, WorldGrid};
use std::collections::BTreeMap;

/// Build a world-scale UV-mapped box (optionally with a slight top bevel/taper and UV offset)
/// so repeating hand-painted textures (`stone.png`, `wood.png`) never stretch across long walls
/// or stamp identical grain/knots on neighboring fence rails.
fn world_uv_box_offset(
    size: Vec3,
    tile: f32,
    horizontal_grain: bool,
    top_inset: f32,
    uv_offset: Vec2,
) -> Mesh {
    let hx = size.x * 0.5;
    let hy = size.y * 0.5;
    let hz = size.z * 0.5;
    let tx = (hx - top_inset).max(0.01);
    let tz = (hz - top_inset).max(0.01);

    let b0 = Vec3::new(-hx, -hy, -hz);
    let b1 = Vec3::new(hx, -hy, -hz);
    let b2 = Vec3::new(hx, -hy, hz);
    let b3 = Vec3::new(-hx, -hy, hz);
    let t0 = Vec3::new(-tx, hy, -tz);
    let t1 = Vec3::new(tx, hy, -tz);
    let t2 = Vec3::new(tx, hy, tz);
    let t3 = Vec3::new(-tx, hy, tz);

    let mut positions = Vec::with_capacity(36);
    let mut normals = Vec::with_capacity(36);
    let mut uvs = Vec::with_capacity(36);

    let mut quad = |p: [Vec3; 4], w: f32, h: f32| {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let u = w / tile;
        let v = h / tile;
        let coords = if horizontal_grain {
            [
                [uv_offset.x, uv_offset.y],
                [uv_offset.x, uv_offset.y + u],
                [uv_offset.x + v, uv_offset.y + u],
                [uv_offset.x + v, uv_offset.y],
            ]
        } else {
            [
                [uv_offset.x, uv_offset.y + v],
                [uv_offset.x + u, uv_offset.y + v],
                [uv_offset.x + u, uv_offset.y],
                [uv_offset.x, uv_offset.y],
            ]
        };
        for &idx in &[0, 1, 2, 0, 2, 3] {
            positions.push(p[idx].to_array());
            normals.push(n.to_array());
            uvs.push(coords[idx]);
        }
    };

    // +Z front, -Z back, +X right, -X left, +Y top, -Y bottom (CCW outward)
    quad([b3, b2, t2, t3], size.x, size.y);
    quad([b1, b0, t0, t1], size.x, size.y);
    quad([b2, b1, t1, t2], size.z, size.y);
    quad([b0, b3, t3, t0], size.z, size.y);
    quad([t3, t2, t1, t0], size.x, size.z);
    quad([b0, b1, b2, b3], size.x, size.z);

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

fn world_uv_box(size: Vec3, tile: f32, horizontal_grain: bool, top_inset: f32) -> Mesh {
    world_uv_box_offset(size, tile, horizontal_grain, top_inset, Vec2::ZERO)
}

/// Sculpt a rustic chamfered octagonal fencepost with a slightly flared ground base and
/// carved beveled cap so ranch fences read as hand-hewn timber instead of identical cubes.
fn sculpt_fence_post(uv_shift: f32) -> Mesh {
    const SIDES: usize = 8;
    // (y, radius, v_coord)
    let rings: [(f32, f32, f32); 5] = [
        (-0.26, 0.092, 0.00),
        (-0.17, 0.082, 0.13),
        (-0.03, 0.076, 0.34),
        (0.208, 0.072, 0.70),
        (0.226, 0.057, 0.73),
    ];
    let apex = Vec3::new(0.0, 0.229, 0.0);
    let mut positions = Vec::with_capacity(SIDES * 24);
    let mut normals = Vec::with_capacity(SIDES * 24);
    let mut uvs = Vec::with_capacity(SIDES * 24);
    let mut colors = Vec::with_capacity(SIDES * 24);

    let ring_pt = |r_idx: usize, side: usize| -> (Vec3, [f32; 2]) {
        let (y, rad, v) = rings[r_idx];
        let s = side % SIDES;
        let ang = s as f32 * std::f32::consts::TAU / SIDES as f32 + std::f32::consts::FRAC_PI_8;
        // Slight square-chamfered hewn timber feel
        let hewn = if s.is_multiple_of(2) { 1.04 } else { 0.95 };
        let pos = Vec3::new(ang.cos() * rad * hewn, y, ang.sin() * rad * hewn);
        (pos, [side as f32 * 0.095 + uv_shift, v + uv_shift * 0.7])
    };

    let mut push_tri = |a: (Vec3, [f32; 2]), b: (Vec3, [f32; 2]), c: (Vec3, [f32; 2])| {
        let n = (b.0 - a.0).cross(c.0 - a.0).normalize_or_zero();
        for (p, uv) in [a, b, c] {
            let shade = match p.y {
                y if y < -0.2 => 0.30,
                y if y < -0.1 => 0.61,
                y if y > 0.22 => 1.45,
                _ => 1.0,
            };
            colors.push([shade, shade, shade, 1.0_f32]);
            positions.push(p.to_array());
            normals.push(n.to_array());
            uvs.push(uv);
        }
    };

    for r in 0..rings.len() - 1 {
        for s in 0..SIDES {
            let a = ring_pt(r, s);
            let b = ring_pt(r, s + 1);
            let c = ring_pt(r + 1, s);
            let d = ring_pt(r + 1, s + 1);
            push_tri(a, c, b);
            push_tri(b, c, d);
        }
    }
    let top_r = rings.len() - 1;
    let apex_uv = [0.5 + uv_shift, 0.5];
    for s in 0..SIDES {
        let cap = |i| {
            let pos = ring_pt(top_r, i).0;
            (pos, [apex_uv[0] + pos.x * 2.0, apex_uv[1] + pos.z * 2.0])
        };
        let a = cap(s);
        let b = cap(s + 1);
        push_tri(a, (apex, apex_uv), b);
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

/// Sculpt an organic irregular beveled polygonal flagstone slab grounded at `y = 0.0` so the
/// farmhouse garden walkway looks hand-laid from natural stones instead of uniform bricks.
fn sculpt_flagstone(seed: u32, rx: f32, rz: f32, height: f32) -> Mesh {
    const SIDES: usize = 8;
    let hash_f = |i: u32| -> f32 {
        let mut h = seed.wrapping_mul(0x9e37_79b9) ^ i.wrapping_mul(0x85eb_ca6b);
        h ^= h >> 15;
        h = h.wrapping_mul(0x2c1b_3c6d);
        ((h >> 8) & 0xfff) as f32 / 4095.0
    };
    let u_off = hash_f(101) * 1.7;
    let v_off = hash_f(202) * 1.7;

    let mut base_ring = [Vec3::ZERO; SIDES];
    let mut top_ring = [Vec3::ZERO; SIDES];
    for i in 0..SIDES {
        let base_ang = i as f32 * std::f32::consts::TAU / SIDES as f32;
        let ang = base_ang + (hash_f(i as u32) - 0.5) * 0.24;
        let rad_scale = 0.84 + hash_f(i as u32 + 19) * 0.28;
        let bevel = 0.83 + hash_f(i as u32 + 41) * 0.06;
        let x = ang.cos() * rx * rad_scale;
        let z = ang.sin() * rz * rad_scale;
        base_ring[i] = Vec3::new(x, 0.0, z);
        top_ring[i] = Vec3::new(x * bevel, height, z * bevel);
    }

    let mut positions = Vec::with_capacity(SIDES * 9);
    let mut normals = Vec::with_capacity(SIDES * 9);
    let mut uvs = Vec::with_capacity(SIDES * 9);

    let uv_of = |p: Vec3| -> [f32; 2] { [p.x / 0.86 + 0.5 + u_off, p.z / 0.86 + 0.5 + v_off] };
    let mut push_tri = |a: Vec3, b: Vec3, c: Vec3| {
        let n = (b - a).cross(c - a).normalize_or_zero();
        for p in [a, b, c] {
            positions.push(p.to_array());
            normals.push(n.to_array());
            uvs.push(uv_of(p));
        }
    };

    let top_center = Vec3::new(0.0, height + 0.004, 0.0);
    for i in 0..SIDES {
        let j = (i + 1) % SIDES;
        // Top cap (CCW looking from +Y -> outward +Y normal)
        push_tri(top_center, top_ring[j], top_ring[i]);
        // Beveled side face (CCW outward)
        push_tri(base_ring[i], top_ring[i], base_ring[j]);
        push_tri(base_ring[j], top_ring[i], top_ring[j]);
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

pub const SIDES: [IVec2; 4] = [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y];

fn farmyard_origin(grid: &WorldGrid, house: CellCoord) -> Option<CellCoord> {
    let plot = house.to_plot();
    let origin = plot.origin_cell();
    // Older maps may have roads or fields around the house. Leave those plots visible as saved.
    (plot.in_bounds(grid.width(), grid.height())
        && (1..PLOT_SIZE - 1).contains(&(house.x - origin.x))
        && (0..PLOT_SIZE - 1).contains(&(house.y - origin.y))
        && (origin.y..origin.y + PLOT_SIZE).all(|y| {
            (origin.x..origin.x + PLOT_SIZE).all(|x| {
                let cell = CellCoord::new(x, y);
                grid.owner(cell) == OwnerId::Player
                    && grid.ground(cell) == TerrainKind::BareSoil
                    && grid.field_id(cell).is_none()
                    && (cell == house || grid.feature(cell).is_none())
            })
        }))
    .then_some(origin)
}

pub fn neighbor(grid: &WorldGrid, cell: CellCoord, side: IVec2) -> Option<CellCoord> {
    let x = cell.x.checked_add_signed(side.x)?;
    let y = cell.y.checked_add_signed(side.y)?;
    let cell = CellCoord::new(x, y);
    grid.in_bounds(cell).then_some(cell)
}

fn edge_pair_hash(a: CellCoord, b: CellCoord) -> u32 {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    let mut h = lo.x.wrapping_mul(0x9e37_79b9)
        ^ lo.y.wrapping_mul(0x85eb_ca6b)
        ^ hi.x.wrapping_mul(0xc2b2_ae35)
        ^ hi.y.wrapping_mul(0x27d4_eb2f);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^ (h >> 16)
}

/// Deterministic rail placement shared by both adjacent cells along an edge so the two half-rails
/// meet at the exact same midpoint height, slope, variant, and wood tone (zero cracks or steps!).
fn fence_rail_span(
    cell: CellCoord,
    next: CellCoord,
    side: IVec2,
    base_h: f32,
    tier: usize,
) -> (usize, usize, f32, Quat) {
    let eh = edge_pair_hash(cell, next);
    let rail_var = ((eh >> (tier * 3)) & 1) as usize;
    let tone = ((eh >> (4 + tier * 3)) % 3) as usize;
    let h_mid = base_h + (((eh >> (10 + tier * 3)) % 5) as f32 - 2.0) * 0.006;
    let slope = (((eh >> (16 + tier * 3)) % 5) as f32 - 2.0) * 0.012;
    let axis_sign = (side.x + side.y) as f32;
    let center_y = h_mid - axis_sign * 0.25 * slope;
    let rot = if side.x != 0 {
        Quat::from_rotation_z(slope)
    } else {
        Quat::from_rotation_x(-slope)
    };
    (rail_var, tone, center_y, rot)
}

fn network(object: &CellObject) -> Option<u8> {
    match object {
        CellObject::PavedRoad | CellObject::DirtRoad => Some(0),
        CellObject::Fence | CellObject::Gate | CellObject::BrokenFence => Some(1),
        CellObject::Ditch | CellObject::Valve | CellObject::ClosedValve | CellObject::Pump => {
            Some(2)
        }
        _ => None,
    }
}

fn links(grid: &WorldGrid, cell: CellCoord, object: &CellObject) -> [bool; 4] {
    SIDES.map(|side| {
        let Some(next) = neighbor(grid, cell, side) else { return false; };
        let Some(other) = grid.feature(next) else { return false; };
        let Some(kind) = network(object) else { return false; };
        if network(&other) != Some(kind) { return false; }
        // Adjacent parallel lanes of different surfaces do not form a row of T junctions.
        if kind == 0 && *object != other {
            let along = IVec2::new(-side.y, side.x);
            if [along, -along].into_iter().any(|dir| {
                neighbor(grid, cell, dir).and_then(|c| grid.feature(c)).as_ref() == Some(object)
                    && neighbor(grid, next, dir).and_then(|c| grid.feature(c)).as_ref() == Some(&other)
            }) { return false; }
        }
        true
    })
}

fn road_paint(grid: &WorldGrid, cell: CellCoord, connected: [bool; 4]) -> Vec<[Vec2; 2]> {
    if connected.into_iter().filter(|&link| link).count() > 2 {
        return Vec::new();
    }
    let paved: Vec<_> = SIDES
        .into_iter()
        .filter(|&side| {
            neighbor(grid, cell, side)
                .is_some_and(|next| grid.feature(next) == Some(CellObject::PavedRoad))
        })
        .map(|side| side.as_vec2())
        .collect();
    // One centered dash per straight cell keeps the gaps even across tile seams.
    match paved.as_slice() {
        [end] => vec![[*end * 0.06, *end * 0.31]],
        [a, b] if *a == -*b => vec![[*a * 0.31, *b * 0.31]],
        [a, b] => {
            let point = |t: f32| 0.36 * (*a * (1.0 - t).powi(2) + *b * t.powi(2));
            let points = (0..=6).map(|i| point(i as f32 / 6.0));
            points
                .clone()
                .zip(points.skip(1))
                .map(|(a, b)| [a, b])
                .collect()
        }
        _ => Vec::new(),
    }
}

#[derive(Resource)]
pub struct Scenery {
    cube: Handle<Mesh>,
    rock: Handle<Mesh>,
    fence_posts: [Handle<Mesh>; 2],
    fence_rails_x: [Handle<Mesh>; 2],
    fence_rails_z: [Handle<Mesh>; 2],
    fence_woods: [Handle<StandardMaterial>; 3],
    // Unique full-side storybook cottage stone walls (stone + tucked moss/flower flora meshes)
    cottage_walls: [(Handle<Mesh>, Handle<Mesh>); 5],
    cottage_flora_mat: Handle<StandardMaterial>,
    wall_pillar: Handle<Mesh>,
    corner_pillar: Handle<Mesh>,
    gate_pillar: Handle<Mesh>,
    lantern_iron: Handle<Mesh>,
    lantern_glass: Handle<Mesh>,
    lantern_iron_mat: Handle<StandardMaterial>,
    lantern_glow_mat: Handle<StandardMaterial>,
    bonsai_pot_trunk: Handle<Mesh>,
    bonsai_foliage: Handle<Mesh>,
    bonsai_material: Handle<StandardMaterial>,
    farmyard_lawn_mesh: Handle<Mesh>,
    gables: Handle<Mesh>,
    farmyard_lawn_overlay: Handle<StandardMaterial>,
    flagstones: [Handle<Mesh>; 4],
    stone_tones: [Handle<StandardMaterial>; 3],
    trees: [TreeMeshes; Tree::ALL.len()],
    trunk_material: Handle<StandardMaterial>,
    deciduous_materials: [Handle<StandardMaterial>; 6],
    shedding_deciduous_materials: [Handle<StandardMaterial>; 6],
    conifer_materials: [Handle<StandardMaterial>; 2],
    face: Handle<Mesh>,
    roads: [[Handle<Mesh>; 2]; 16],
    paved: [Handle<Mesh>; 16],
    road_art: [Handle<StandardMaterial>; 2],
    dirt_road_art: [Handle<StandardMaterial>; 2],
    channel: [Handle<Mesh>; 16],
    water: Handle<StandardMaterial>,
    card: Handle<Mesh>,
    grass_meshes: [Handle<Mesh>; 3],
    grass_material: Handle<StandardMaterial>,
    leaves: Handle<StandardMaterial>,
    smoke: [Handle<StandardMaterial>; 5],
    building_art: [[Handle<StandardMaterial>; 3]; 2],
    snow_roof_material: Handle<StandardMaterial>,
    shadow: Handle<StandardMaterial>,
    materials: Vec<Handle<StandardMaterial>>,
}

struct TreeMeshes {
    trunk: Handle<Mesh>,
    near: Handle<Mesh>,
    far: Handle<Mesh>,
    bare: Option<Handle<Mesh>>,
    pivot: Vec3,
}

pub(crate) struct SeasonalHandles {
    pub deciduous_trees: [Handle<StandardMaterial>; 6],
    pub shedding_deciduous_trees: [Handle<StandardMaterial>; 6],
    pub conifer_trees: [Handle<StandardMaterial>; 2],
    pub trunk_material: Handle<StandardMaterial>,
    pub leaf_sprig_material: Handle<StandardMaterial>,
    pub grass_material: Handle<StandardMaterial>,
    pub farmyard_lawn: Handle<StandardMaterial>,
    pub farmyard_lawn_overlay: Handle<StandardMaterial>,
    pub snow_roof_material: Handle<StandardMaterial>,
}

impl Scenery {
    pub fn new(
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
        art: &BTreeMap<String, Handle<StandardMaterial>>,
    ) -> Self {
        let smoke = materials
            .get(&art["effect.smoke"])
            .expect("smoke material")
            .clone();
        let rock_map = materials
            .get(&art["surface.stone"])
            .and_then(|material| material.base_color_texture.clone());
        let wood_map = materials
            .get(&art["surface.wood"])
            .and_then(|material| material.base_color_texture.clone());
        let meadow_map = materials
            .get(&art["terrain.meadow"])
            .and_then(|material| material.base_color_texture.clone());
        let tree_base = materials
            .get(&art["surface.trees"])
            .expect("tree material")
            .clone();
        let trunk_material = materials.add(tree_base.clone());
        let deciduous_materials = std::array::from_fn(|_| materials.add(tree_base.clone()));
        let shedding_deciduous_materials = std::array::from_fn(|_| {
            let mut mat = tree_base.clone();
            mat.double_sided = true;
            mat.cull_mode = None;
            materials.add(mat)
        });
        let conifer_materials = std::array::from_fn(|_| materials.add(tree_base.clone()));
        let farmyard_lawn_overlay = materials.add(StandardMaterial {
            depth_bias: 25.0,
            base_color: Color::srgba(1.0, 1.0, 1.0, 0.0),
            base_color_texture: meadow_map.clone(),
            perceptual_roughness: 0.95,
            reflectance: 0.1,
            alpha_mode: AlphaMode::Blend,
            ..default()
        });
        let fence_woods = [(174, 133, 91), (157, 119, 81), (142, 101, 67)].map(|(r, g, b)| {
            materials.add(StandardMaterial {
                base_color: Color::srgb_u8(r, g, b),
                base_color_texture: wood_map.clone(),
                perceptual_roughness: 0.94,
                reflectance: 0.1,
                ..default()
            })
        });
        let stone_tones = [(186, 168, 134), (156, 158, 144), (168, 160, 126)].map(|(r, g, b)| {
            materials.add(StandardMaterial {
                base_color: Color::srgb_u8(r, g, b),
                base_color_texture: rock_map.clone(),
                perceptual_roughness: 0.95,
                reflectance: 0.1,
                ..default()
            })
        });
        let (lantern_iron_geo, lantern_glass_geo) = farmyard::sculpt_gate_lantern();
        let lantern_iron_mat = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            metallic: 0.45,
            perceptual_roughness: 0.55,
            ..default()
        });
        let lantern_glow_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.90, 0.55),
            emissive: LinearRgba::new(2.2, 1.35, 0.35, 1.0),
            perceptual_roughness: 0.25,
            ..default()
        });
        let bonsai_material = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.58,
            reflectance: 0.28,
            ..default()
        });
        let cottage_flora_mat = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.85,
            reflectance: 0.08,
            ..default()
        });
        let cottage_walls = [
            (7.56_f32, false, 11_u32), // West full run
            (7.56, false, 29),         // East full run
            (7.56, true, 47),          // North full run
            (3.22, true, 67),          // South-left run
            (3.22, true, 89),          // South-right run
        ]
        .map(|(len, along_x, seed)| {
            let (stone, flora) = farmyard::sculpt_cottage_wall_run(len, along_x, seed);
            (meshes.add(stone), meshes.add(flora))
        });
        Self {
            cube: meshes.add(Cuboid::default()),
            rock: meshes.add(details::stone()),
            fence_posts: [
                meshes.add(sculpt_fence_post(0.0)),
                meshes.add(sculpt_fence_post(0.47)),
            ],
            fence_rails_x: [
                meshes.add(world_uv_box_offset(
                    Vec3::new(0.515, 0.095, 0.057),
                    0.75,
                    true,
                    0.006,
                    Vec2::new(0.0, 0.0),
                )),
                meshes.add(world_uv_box_offset(
                    Vec3::new(0.515, 0.086, 0.055),
                    0.72,
                    true,
                    0.005,
                    Vec2::new(0.37, 0.53),
                )),
            ],
            fence_rails_z: [
                meshes.add(world_uv_box_offset(
                    Vec3::new(0.057, 0.095, 0.515),
                    0.75,
                    true,
                    0.006,
                    Vec2::new(0.19, 0.29),
                )),
                meshes.add(world_uv_box_offset(
                    Vec3::new(0.055, 0.086, 0.515),
                    0.72,
                    true,
                    0.005,
                    Vec2::new(0.61, 0.77),
                )),
            ],
            fence_woods,
            cottage_walls,
            cottage_flora_mat,
            wall_pillar: meshes.add(world_uv_box(Vec3::new(0.27, 0.27, 0.27), 0.72, false, 0.022)),
            corner_pillar: meshes.add(farmyard::sculpt_stone_pillar(13, false)),
            gate_pillar: meshes.add(farmyard::sculpt_stone_pillar(41, true)),
            lantern_iron: meshes.add(lantern_iron_geo),
            lantern_glass: meshes.add(lantern_glass_geo),
            lantern_iron_mat,
            lantern_glow_mat,
            bonsai_pot_trunk: meshes.add(farmyard::sculpt_bonsai_pot_and_trunk()),
            bonsai_foliage: meshes.add(farmyard::sculpt_bonsai_foliage()),
            bonsai_material,
            farmyard_lawn_mesh: meshes.add(farmyard::sculpt_feathered_lawn(8.1, 8.1, 14.0)),
            gables: meshes.add(farmyard::gables()),
            farmyard_lawn_overlay,
            flagstones: [
                // Broad porch stoop landing stone
                meshes.add(sculpt_flagstone(11, 0.56, 0.36, 0.052)),
                // Large organic stepping flagstone A
                meshes.add(sculpt_flagstone(29, 0.43, 0.34, 0.044)),
                // Medium oval stepping flagstone B
                meshes.add(sculpt_flagstone(53, 0.36, 0.30, 0.040)),
                // Small companion edge cobble / pebble
                meshes.add(sculpt_flagstone(83, 0.18, 0.14, 0.034)),
            ],
            stone_tones,
            trees: Tree::ALL.map(|tree| {
                let (trunk, near, far, pivot) = tree.meshes();
                TreeMeshes {
                    trunk: meshes.add(trunk),
                    near: meshes.add(near),
                    far: meshes.add(far),
                    bare: tree.bare_branches().map(|m| meshes.add(m)),
                    pivot,
                }
            }),
            trunk_material,
            deciduous_materials,
            shedding_deciduous_materials,
            conifer_materials,
            face: meshes.add(Plane3d::default().mesh().size(1.0, 1.0)),
            roads: std::array::from_fn(|mask| {
                [(0.353, 0.006), (0.278, 0.010)].map(|(half, height)| {
                    meshes.add(crate::road::paved_surface(mask, half, height, false))
                })
            }),
            paved: std::array::from_fn(|mask| meshes.add(crate::road::paved_surface(mask, 0.278, 0.010, true))),
            road_art: ["surface.shoulder", "surface.asphalt"].map(|id| art[id].clone()),
            dirt_road_art: ["surface.shoulder", "surface.dirt_road"].map(|id| art[id].clone()),
            channel: std::array::from_fn(|mask| meshes.add(crate::water::channel(mask))),
            water: art["terrain.current"].clone(),
            card: meshes.add(Rectangle::new(1.0, 1.0)),
            grass_meshes: details::grass_meshes().map(|mesh| meshes.add(mesh)),
            grass_material: materials.add(StandardMaterial {
                base_color: Color::WHITE,
                perceptual_roughness: 0.90,
                reflectance: 0.05,
                double_sided: true,
                cull_mode: None,
                ..default()
            }),
            leaves: art["detail.leaf_sprig"].clone(),
            smoke: std::array::from_fn(|_| materials.add(smoke.clone())),
            building_art: ["farmhouse", "town_hall"].map(|name| {
                ["front", "side", "roof"]
                    .map(|face| art[&format!("building.{name}_{face}")].clone())
            }),
            snow_roof_material: materials.add(StandardMaterial {
                base_color: Color::srgba(0.95, 0.97, 1.0, 0.0),
                perceptual_roughness: 0.78,
                reflectance: 0.20,
                alpha_mode: AlphaMode::Blend,
                ..default()
            }),
            shadow: art["prop.contact_shadow"].clone(),
            materials: [
                (181, 169, 144),
                (75, 80, 79),
                (154, 119, 79),
                (143, 104, 67),
                (112, 82, 57),
                (76, 134, 147),
                (71, 116, 62),
                (99, 138, 67),
                (151, 155, 142),
                (232, 209, 157),
                (145, 66, 51),
                (65, 92, 102),
                (243, 201, 106),
                (39, 78, 64),
                (173, 79, 56),
                (180, 160, 122),
            ]
            .into_iter()
            .enumerate()
            .map(|(index, (r, g, b))| {
                materials.add(StandardMaterial {
                    base_color: Color::srgb_u8(r, g, b),
                    base_color_texture: match index {
                        3 => wood_map.clone(),
                        6 => meadow_map.clone(),
                        8 | 15 => rock_map.clone(),
                        _ => None,
                    },
                    // Sort the lawn after the map-wide transparent soil, even when its center is farther away.
                    depth_bias: if index == 6 { 24.0 } else { 0.0 },
                    alpha_mode: if index == 6 {
                        AlphaMode::Blend
                    } else {
                        AlphaMode::Opaque
                    },
                    perceptual_roughness: 0.95,
                    reflectance: 0.1,
                    ..default()
                })
            })
            .collect(),
        }
    }

    pub(crate) fn seasonal_handles(&self) -> SeasonalHandles {
        SeasonalHandles {
            deciduous_trees: self.deciduous_materials.clone(),
            shedding_deciduous_trees: self.shedding_deciduous_materials.clone(),
            conifer_trees: self.conifer_materials.clone(),
            trunk_material: self.trunk_material.clone(),
            leaf_sprig_material: self.leaves.clone(),
            grass_material: self.grass_material.clone(),
            farmyard_lawn: self.materials[6].clone(),
            farmyard_lawn_overlay: self.farmyard_lawn_overlay.clone(),
            snow_roof_material: self.snow_roof_material.clone(),
        }
    }

    fn block(&self, parent: &mut ChildSpawnerCommands, material: usize, at: Vec3, size: Vec3) {
        parent.spawn((
            Mesh3d(self.cube.clone()),
            MeshMaterial3d(self.materials[material].clone()),
            Transform::from_translation(at).with_scale(size),
        ));
    }

    fn surface(
        &self,
        parent: &mut ChildSpawnerCommands,
        art: &Handle<StandardMaterial>,
        transform: Transform,
    ) {
        parent.spawn((
            Mesh3d(self.face.clone()),
            MeshMaterial3d(art.clone()),
            NotShadowCaster,
            transform,
        ));
    }

    fn shadow(&self, parent: &mut ChildSpawnerCommands, width: f32, length: f32) {
        self.surface(
            parent,
            &self.shadow,
            Transform::from_xyz(0.20, 0.0015, -0.10)
                .with_rotation(Quat::from_rotation_y(0.65))
                .with_scale(Vec3::new(width, 1.0, length)),
        );
    }

    pub fn spawn(
        &self,
        commands: &mut Commands,
        grid: &WorldGrid,
        cell: CellCoord,
    ) -> Option<Entity> {
        let Some(object) = grid.feature(cell) else {
            let tuft = details::tuft(grid, cell)?;
            let hash = details::cell_hash(cell);
            let variety = if details::near_water(grid, cell) && !hash.is_multiple_of(5) {
                1
            } else {
                let roll = ((hash >> 12) % 8) as usize;
                if roll < 4 {
                    0
                } else if roll < 7 {
                    1
                } else {
                    2
                }
            };
            let world_translation = tuft.translation + Vec3::new(cell.x as f32, 0.0, cell.y as f32);
            return Some(
                commands
                    .spawn((
                        Mesh3d(self.grass_meshes[variety].clone()),
                        MeshMaterial3d(self.grass_material.clone()),
                        tuft.with_translation(world_translation),
                        details::GrassSway {
                            base_rotation: tuft.rotation,
                            world_pos: Vec2::new(world_translation.x, world_translation.z),
                            phase: (hash & 255) as f32 * 0.09,
                        },
                        NotShadowCaster,
                    ))
                    .id(),
            );
        };
        let connected = links(grid, cell, &object);
        let mut entity = commands.spawn((
            Transform::from_xyz(cell.x as f32, 0.0, cell.y as f32),
            Visibility::default(),
        ));
        entity.with_children(|parent| {
            let block = |parent: &mut ChildSpawnerCommands, color, x, y, z, w, h, d| {
                self.block(parent, color, Vec3::new(x, y, z), Vec3::new(w, h, d));
            };
            match object {
                CellObject::Ditch | CellObject::Valve | CellObject::ClosedValve => {
                    let water_width = 0.18;
                    let bank_width = 0.082;
                    let bank_offset = (water_width + bank_width) * 0.5;
                    let rim = water_width * 0.5 + bank_width;
                    let mask = connected
                        .into_iter()
                        .enumerate()
                        .map(|(i, active)| usize::from(active) << i)
                        .sum::<usize>();
                    parent.spawn((
                        Mesh3d(self.channel[mask].clone()),
                        MeshMaterial3d(self.water.clone()),
                        NotShadowCaster,
                    ));
                    for x in [-bank_offset, bank_offset] {
                        for z in [-bank_offset, bank_offset] {
                            block(parent, 4, x, 0.017, z, bank_width, 0.051, bank_width);
                        }
                    }
                    for (side, active) in SIDES.into_iter().zip(connected) {
                        let along = side.as_vec2();
                        let across = Vec2::new(-along.y, along.x);
                        let place = |parent: &mut ChildSpawnerCommands,
                                     material,
                                     distance: f32,
                                     offset: f32,
                                     y,
                                     depth,
                                     width,
                                     height| {
                            let at = along * distance + across * offset;
                            let (w, d) = if side.x != 0 {
                                (depth, width)
                            } else {
                                (width, depth)
                            };
                            block(parent, material, at.x, y, at.y, w, height, d);
                        };
                        if active {
                            let bank = 0.5 - rim;
                            for offset in [-bank_offset, bank_offset] {
                                place(
                                    parent,
                                    4,
                                    0.5 - bank * 0.5,
                                    offset,
                                    0.017,
                                    bank,
                                    bank_width,
                                    0.051,
                                );
                            }
                        } else {
                            place(
                                parent,
                                4,
                                bank_offset,
                                0.0,
                                0.017,
                                bank_width,
                                water_width,
                                0.051,
                            );
                        }
                    }
                    if matches!(object, CellObject::Valve | CellObject::ClosedValve) {
                        block(parent, 1, 0.03, 0.058, -0.035, 0.11, 0.10, 0.09);
                        if object == CellObject::ClosedValve {
                            // Closed shutoff valve: turned red crossbar + dark iron stem
                            block(parent, 10, 0.03, 0.125, -0.035, 0.055, 0.030, 0.16);
                            block(parent, 14, 0.03, 0.145, -0.035, 0.09, 0.025, 0.09);
                        } else {
                            // Open valve: warm brass/green-open aligned handle
                            block(parent, 7, 0.03, 0.120, -0.035, 0.15, 0.026, 0.05);
                        }
                    }
                }
                CellObject::Pump => {
                    // Stylized 3D irrigation pump station: stone plinth, timber frame, iron cylinder, copper spout
                    parent.spawn((
                        Mesh3d(self.wall_pillar.clone()),
                        MeshMaterial3d(self.materials[8].clone()),
                        Transform::from_xyz(0.0, 0.09, 0.0).with_scale(Vec3::new(2.1, 0.72, 2.1)),
                    ));
                    block(parent, 3, -0.17, 0.34, -0.15, 0.08, 0.36, 0.08);
                    block(parent, 3, 0.17, 0.34, -0.15, 0.08, 0.36, 0.08);
                    block(parent, 3, 0.0, 0.50, -0.15, 0.44, 0.07, 0.10);
                    // Cast-iron pump body & copper discharge pipe
                    block(parent, 1, 0.0, 0.28, 0.04, 0.24, 0.26, 0.24);
                    block(parent, 14, 0.0, 0.44, 0.04, 0.14, 0.12, 0.14);
                    block(parent, 10, 0.18, 0.24, 0.06, 0.22, 0.09, 0.09);
                    // Connect visible ditch stub toward any linked channel
                    let mask = connected
                        .into_iter()
                        .enumerate()
                        .map(|(i, active)| usize::from(active) << i)
                        .sum::<usize>();
                    if mask != 0 {
                        parent.spawn((
                            Mesh3d(self.channel[mask].clone()),
                            MeshMaterial3d(self.water.clone()),
                            NotShadowCaster,
                        ));
                    }
                }
                CellObject::DirtRoad => {
                    let mask = connected
                        .into_iter()
                        .enumerate()
                        .map(|(index, active)| usize::from(active) << index)
                        .sum::<usize>();
                    for (mesh, material) in self.roads[mask].iter().zip(&self.dirt_road_art) {
                        parent.spawn((
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(material.clone()),
                            NotShadowCaster,
                        ));
                    }
                }
                CellObject::PavedRoad => {
                    let mask = connected
                        .into_iter()
                        .enumerate()
                        .map(|(index, active)| usize::from(active) << index)
                        .sum::<usize>();
                    for (mesh, material) in [&self.roads[mask][0], &self.paved[mask]].into_iter().zip(&self.road_art) {
                        parent.spawn((
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(material.clone()),
                            NotShadowCaster,
                        ));
                    }
                    for [start, end] in road_paint(grid, cell, connected) {
                        let center = start.midpoint(end);
                        let direction = end - start;
                        self.surface(
                            parent,
                            &self.materials[12],
                            Transform::from_xyz(center.x, 0.011, center.y)
                                .with_rotation(Quat::from_rotation_y(
                                    direction.x.atan2(direction.y),
                                ))
                                .with_scale(Vec3::new(0.028, 1.0, direction.length() + 0.006)),
                        );
                    }
                }
                CellObject::Fence | CellObject::Gate | CellObject::BrokenFence => {
                    let hash = details::cell_hash(cell);
                    let post_mesh = self.fence_posts[(hash & 1) as usize].clone();
                    let post_wood = self.fence_woods[((hash >> 2) % 3) as usize].clone();
                    let height_scale = match object {
                        CellObject::Gate => 1.16,
                        CellObject::BrokenFence => 0.88,
                        _ => 0.93 + ((hash >> 4) % 16) as f32 * 0.010,
                    };
                    let yaw =
                        ((hash >> 8) % 4) as f32 * std::f32::consts::FRAC_PI_2;
                    let (lean_x, lean_z) = if object == CellObject::BrokenFence {
                        (0.08, 0.22)
                    } else {
                        (
                            (((hash >> 10) % 7) as f32 - 3.0) * 0.010,
                            (((hash >> 13) % 7) as f32 - 3.0) * 0.010,
                        )
                    };
                    let post_rot = Quat::from_rotation_x(lean_x)
                        * Quat::from_rotation_z(lean_z)
                        * Quat::from_rotation_y(yaw);
                    parent.spawn((
                        Mesh3d(post_mesh),
                        MeshMaterial3d(post_wood),
                        Transform::from_xyz(0.0, 0.23 * height_scale, 0.0)
                            .with_rotation(post_rot)
                            .with_scale(Vec3::new(1.0, height_scale, 1.0)),
                    ));
                    for (side, active) in SIDES.into_iter().zip(connected) {
                        if active && let Some(next) = neighbor(grid, cell, side) {
                            let heights: &[f32] = if object == CellObject::BrokenFence {
                                &[0.14]
                            } else {
                                &[0.165, 0.345]
                            };
                            let mut gate_rail_mesh: Option<Handle<Mesh>> = None;
                            for (tier, &base_h) in heights.iter().enumerate() {
                                let (rail_var, tone, center_y, rot) =
                                    if object == CellObject::BrokenFence {
                                        let broken_rot = if side.x != 0 {
                                            Quat::from_rotation_z(0.18 * side.x as f32)
                                        } else {
                                            Quat::from_rotation_x(-0.18 * side.y as f32)
                                        };
                                        (
                                            (hash as usize) & 1,
                                            ((hash >> 3) % 3) as usize,
                                            base_h,
                                            broken_rot,
                                        )
                                    } else {
                                        fence_rail_span(cell, next, side, base_h, tier)
                                    };
                                let rail_mesh = if side.x != 0 {
                                    self.fence_rails_x[rail_var].clone()
                                } else {
                                    self.fence_rails_z[rail_var].clone()
                                };
                                if gate_rail_mesh.is_none() {
                                    gate_rail_mesh = Some(rail_mesh.clone());
                                }
                                parent.spawn((
                                    Mesh3d(rail_mesh),
                                    MeshMaterial3d(self.fence_woods[tone].clone()),
                                    Transform::from_xyz(
                                        side.x as f32 * 0.25,
                                        center_y,
                                        side.y as f32 * 0.25,
                                    )
                                    .with_rotation(rot),
                                ));
                            }
                            if object == CellObject::Gate
                                && let Some(rail_mesh) = gate_rail_mesh
                            {
                                // Diagonal timber cross-brace + dark iron gate latch bar
                                let diag_rot = if side.x != 0 {
                                    Quat::from_rotation_z(0.32 * side.x as f32)
                                } else {
                                    Quat::from_rotation_x(-0.32 * side.y as f32)
                                };
                                parent.spawn((
                                    Mesh3d(rail_mesh),
                                    MeshMaterial3d(self.fence_woods[0].clone()),
                                    Transform::from_xyz(
                                        side.x as f32 * 0.25,
                                        0.255,
                                        side.y as f32 * 0.25,
                                    )
                                    .with_rotation(diag_rot)
                                    .with_scale(Vec3::new(0.96, 0.78, 0.85)),
                                ));
                                block(
                                    parent,
                                    1,
                                    side.x as f32 * 0.14,
                                    0.35,
                                    side.y as f32 * 0.14,
                                    0.07,
                                    0.035,
                                    0.07,
                                );
                            }
                        }
                    }
                }
                CellObject::Tree => {
                    let hash = cell.x.wrapping_mul(0x9e37_79b9) ^ cell.y.wrapping_mul(0x85eb_ca6b);
                    let species = Tree::species_for_cell(grid, cell, hash);
                    let size = 0.85 + ((hash >> 16) % 4) as f32 * 0.055;
                    self.shadow(parent, 1.85 * size, 1.32 * size);
                    let meshes = &self.trees[species];
                    let rotation =
                        Quat::from_rotation_y((hash % 16) as f32 * std::f32::consts::TAU / 16.0);
                    parent
                        .spawn((
                            Transform::from_xyz(0.0, MEADOW_Y, 0.0)
                                .with_scale(Vec3::splat(size))
                                .with_rotation(rotation),
                            Visibility::Inherited,
                        ))
                        .with_children(|tree| {
                            let kind = Tree::ALL[species];
                            let is_deciduous = matches!(
                                kind,
                                Tree::Oak
                                    | Tree::Birch
                                    | Tree::Eucalyptus
                                    | Tree::Piteco
                                    | Tree::Ipe
                                    | Tree::Flamboyant
                            );
                            let sheds_in_winter = is_deciduous
                                && (matches!(
                                    kind,
                                    Tree::Oak | Tree::Piteco | Tree::Ipe | Tree::Flamboyant
                                ) || (hash >> 11).is_multiple_of(2));
                            let mut leaf_slot = 0_usize;
                            let canopy_material = if is_deciduous {
                                let variant = match kind {
                                    // Brazilian Ipês always bloom in golden Ipê-Amarelo (4) or magenta Ipê-Roxo (3)!
                                    Tree::Ipe => {
                                        if (hash >> 5).is_multiple_of(2) { 4 } else { 3 }
                                    }
                                    // Flamboyants get their own fiery vermilion-scarlet Spring blossom slot (5)!
                                    Tree::Flamboyant => 5,
                                    _ => Tree::grove_deciduous_variant(cell, hash),
                                };
                                leaf_slot = variant;
                                if sheds_in_winter {
                                    self.shedding_deciduous_materials[variant].clone()
                                } else {
                                    self.deciduous_materials[variant].clone()
                                }
                            } else {
                                // ~45% of conifers (including Araucária!) get heavy snowy-white winter crowns
                                let snowy = usize::from((hash >> 6).is_multiple_of(2));
                                self.conifer_materials[snowy].clone()
                            };

                            tree.spawn((
                                Mesh3d(meshes.trunk.clone()),
                                MeshMaterial3d(self.trunk_material.clone()),
                            ));
                            if sheds_in_winter
                                && let Some(bare_mesh) = &meshes.bare
                            {
                                tree.spawn((
                                    Mesh3d(bare_mesh.clone()),
                                    MeshMaterial3d(self.trunk_material.clone()),
                                    Transform::from_translation(meshes.pivot),
                                ));
                            }
                            let mut canopy = tree.spawn((
                                Mesh3d(meshes.near.clone()),
                                MeshMaterial3d(canopy_material),
                                Transform::from_translation(meshes.pivot),
                                Canopy {
                                    phase: (hash & 255) as f32 * 0.21,
                                    near: meshes.near.clone(),
                                    far: meshes.far.clone(),
                                },
                            ));
                            if sheds_in_winter {
                                canopy.insert(crate::seasons::WinterLeafCanopy(leaf_slot));
                            }
                            if matches!(Tree::ALL[species], Tree::Oak | Tree::Piteco) {
                                canopy.with_children(|twigs| {
                                    for (x, z, angle) in [(0.56, 0.19, 0.60), (-0.58, -0.26, 2.26)]
                                    {
                                        twigs.spawn((
                                            Mesh3d(self.card.clone()),
                                            MeshMaterial3d(self.leaves.clone()),
                                            Transform::from_xyz(x, -0.16, z)
                                                .with_rotation(Quat::from_rotation_y(angle))
                                                .with_scale(Vec3::new(0.39, 0.23, 1.0)),
                                            NotShadowCaster,
                                        ));
                                    }
                                });
                            }
                        });
                }
                CellObject::Rock => {
                    let hash = details::cell_hash(cell);
                    let rotation =
                        Quat::from_rotation_y((hash % 16) as f32 * std::f32::consts::TAU / 16.0);
                    let scale = 0.83 + ((hash >> 16) % 5) as f32 * 0.06;
                    for (offset, size) in [
                        (Vec3::ZERO, scale),
                        (Vec3::new(0.23, 0.0, -0.17), scale * 0.38),
                    ] {
                        parent.spawn((
                            Mesh3d(self.rock.clone()),
                            MeshMaterial3d(self.materials[8].clone()),
                            Transform::from_translation(rotation * offset + Vec3::Y * MEADOW_Y)
                                .with_rotation(rotation)
                                .with_scale(Vec3::splat(size)),
                        ));
                    }
                }
                CellObject::Building(id) => {
                    let town = id == 1;
                    let [front, side, roof_art] = &self.building_art[usize::from(town)];
                    self.shadow(parent, 1.55, 1.24);
                    block(parent, 9, 0., 0.47, 0., 0.88, 0.94, 0.86);
                    block(parent, 15, 0., 0.055, 0., 0.98, 0.11, 0.95);
                    for turn in 0..4 {
                        let heading =
                            Quat::from_rotation_y(turn as f32 * std::f32::consts::FRAC_PI_2);
                        let rotation = heading * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
                        let width = if turn % 2 == 0 { 0.88 } else { 0.86 };
                        let depth = if turn % 2 == 0 { 0.432 } else { 0.442 };
                        self.surface(
                            parent,
                            if turn == 0 { front } else { side },
                            Transform::from_translation(heading * Vec3::new(0.0, 0.52, depth))
                                .with_rotation(rotation)
                                .with_scale(Vec3::new(width, 1.0, 0.84)),
                        );
                    }
                    parent.spawn((Mesh3d(self.gables.clone()), MeshMaterial3d(self.materials[3].clone())));
                    for x in [-0.23_f32, 0.23] {
                        let pitch = Quat::from_rotation_z(-x.signum() * 0.44);
                        let roof_center = Vec3::new(x, 1.02, 0.0);
                        let roof = Transform::from_translation(roof_center)
                            .with_rotation(pitch)
                            .with_scale(Vec3::new(0.56, 0.085, 1.02));
                        parent.spawn((
                            Mesh3d(self.cube.clone()),
                            MeshMaterial3d(self.materials[if town { 11 } else { 10 }].clone()),
                            roof,
                        ));
                        self.surface(
                            parent,
                            roof_art,
                            Transform::from_translation(roof_center + pitch * Vec3::Y * 0.044)
                                .with_rotation(pitch * Quat::from_rotation_y(x.signum() * std::f32::consts::FRAC_PI_2))
                                .with_scale(Vec3::new(1.02, 1.0, 0.56)),
                        );
                        // Winter snow blanket across sloped roof faces (cross-fades in Winter!)
                        self.surface(
                            parent,
                            &self.snow_roof_material,
                            Transform::from_translation(roof_center + pitch * Vec3::Y * 0.052)
                                .with_rotation(pitch)
                                .with_scale(Vec3::new(0.57, 1.0, 1.03)),
                        );
                    }
                    block(
                        parent,
                        if town { 11 } else { 14 },
                        0.,
                        1.17,
                        0.,
                        0.095,
                        0.073,
                        1.05,
                    );
                    if town {
                        block(parent, 9, 0., 1.29, -0.15, 0.3, 0.55, 0.3);
                        block(parent, 11, 0., 1.59, -0.15, 0.36, 0.09, 0.36);
                        parent.spawn((
                            Mesh3d(self.cube.clone()),
                            MeshMaterial3d(self.snow_roof_material.clone()),
                            NotShadowCaster,
                            Transform::from_xyz(0., 1.645, -0.15)
                                .with_scale(Vec3::new(0.37, 0.032, 0.37)),
                        ));
                    } else {
                        // Timber stoop with a pitched clay awning and a stone step down to the path.
                        block(parent, 15, 0., 0.048, 0.56, 0.46, 0.096, 0.28);
                        block(parent, 15, 0., 0.021, 0.75, 0.52, 0.05, 0.11);
                        for x in [-0.176, 0.176] {
                            block(parent, 3, x, 0.27, 0.64, 0.034, 0.39, 0.034);
                            block(parent, 15, x, 0.126, 0.64, 0.06, 0.07, 0.06);
                        }
                        block(parent, 3, 0., 0.458, 0.64, 0.44, 0.04, 0.052);
                        let pitch = Quat::from_rotation_x(0.28);
                        let at = Vec3::new(0., 0.51, 0.563);
                        parent.spawn((
                            Mesh3d(self.cube.clone()),
                            MeshMaterial3d(self.materials[10].clone()),
                            Transform::from_translation(at).with_rotation(pitch)
                                .with_scale(Vec3::new(0.49, 0.036, 0.32)),
                        ));
                        for (art, height) in [(roof_art, 0.019), (&self.snow_roof_material, 0.024)] {
                            self.surface(parent, art, Transform::from_translation(at + pitch * Vec3::Y * height)
                                .with_rotation(pitch).with_scale(Vec3::new(0.49, 1.0, 0.32)));
                        }
                        if let Some(plot) = farmyard_origin(grid, cell) {
                            let x = plot.x as f32 - cell.x as f32;
                            let z = plot.y as f32 - cell.y as f32;
                            let yard_y = MEADOW_Y + 0.008;
                            let stone_y = MEADOW_Y + 0.010;
                            let wall_y = MEADOW_Y + 0.005;
                            // Flush softly feathered farmyard lawn + smooth cross-fade overlay
                            parent.spawn((
                                Mesh3d(self.farmyard_lawn_mesh.clone()),
                                MeshMaterial3d(self.materials[6].clone()),
                                Transform::from_xyz(x + 3.5, yard_y, z + 3.5),
                                NotShadowCaster,
                            ));
                            parent.spawn((
                                Mesh3d(self.farmyard_lawn_mesh.clone()),
                                MeshMaterial3d(self.farmyard_lawn_overlay.clone()),
                                crate::seasons::MeadowCrossfade,
                                Transform::from_xyz(x + 3.5, yard_y + 0.0012, z + 3.5),
                                Visibility::Hidden,
                                NotShadowCaster,
                            ));
                            // Organic hand-laid flagstone garden walkway from door to yard gate
                            // 1. Welcoming broad porch stoop + corner pebbles right outside the door
                            parent.spawn((
                                Mesh3d(self.flagstones[0].clone()),
                                MeshMaterial3d(self.stone_tones[0].clone()),
                                Transform::from_xyz(0.0, stone_y, 0.80)
                                    .with_rotation(Quat::from_rotation_y(0.04)),
                            ));
                            for (cx, cz, yaw, tone) in [
                                (-0.48, 1.06, 0.65, 1_usize),
                                (0.46, 1.02, 2.15, 2_usize),
                            ] {
                                parent.spawn((
                                    Mesh3d(self.flagstones[3].clone()),
                                    MeshMaterial3d(self.stone_tones[tone].clone()),
                                    Transform::from_xyz(cx, stone_y, cz)
                                        .with_rotation(Quat::from_rotation_y(yaw)),
                                ));
                            }
                            // 2. Staggered irregular flagstones gently meandering to the entrance gate
                            let mut pz = 1.44_f32;
                            let mut step = 0_u32;
                            while pz <= z + 6.95 {
                                let sh = step.wrapping_mul(0x9e37_79b9) ^ 0x51a7_3c11;
                                let meander = ((step as f32) * 1.15).sin() * 0.13
                                    + (((sh >> 4) % 7) as f32 - 3.0) * 0.018;
                                let mesh_idx = if step.is_multiple_of(2) { 1 } else { 2 };
                                let tone = ((sh >> 7) % 3) as usize;
                                let yaw = ((sh >> 10) % 24) as f32 * std::f32::consts::TAU / 24.0;
                                let sx = 0.88 + ((sh >> 15) % 6) as f32 * 0.045;
                                let sz = 0.86 + ((sh >> 18) % 6) as f32 * 0.045;
                                parent.spawn((
                                    Mesh3d(self.flagstones[mesh_idx].clone()),
                                    MeshMaterial3d(self.stone_tones[tone].clone()),
                                    Transform::from_xyz(meander, stone_y, pz)
                                        .with_rotation(Quat::from_rotation_y(yaw))
                                        .with_scale(Vec3::new(sx, 1.0, sz)),
                                ));
                                // Companion side cobble tucked beside alternating flagstones
                                let side_sign = if step.is_multiple_of(2) { 1.0 } else { -1.0 };
                                let pebble_x = meander
                                    + side_sign * (0.36 + ((sh >> 21) % 4) as f32 * 0.035);
                                let pebble_z = pz + side_sign * 0.14;
                                parent.spawn((
                                    Mesh3d(self.flagstones[3].clone()),
                                    MeshMaterial3d(self.stone_tones[(tone + 1) % 3].clone()),
                                    Transform::from_xyz(pebble_x, stone_y, pebble_z)
                                        .with_rotation(Quat::from_rotation_y(yaw * 1.7 + 0.9))
                                        .with_scale(Vec3::splat(
                                            0.82 + ((sh >> 24) % 5) as f32 * 0.08,
                                        )),
                                ));
                                pz += 0.68 + ((sh >> 2) % 3) as f32 * 0.05;
                                step += 1;
                            }
                            // 3. Entrance threshold stone nestled between the two front gate pillars
                            parent.spawn((
                                Mesh3d(self.flagstones[0].clone()),
                                MeshMaterial3d(self.stone_tones[1].clone()),
                                Transform::from_xyz(0.0, stone_y, z + 7.22)
                                    .with_rotation(Quat::from_rotation_y(-0.05))
                                    .with_scale(Vec3::new(0.86, 0.94, 0.84)),
                            ));
                            // Subtle miniature seasonal Bonsai tree in a glazed celadon pot right beside the porch!
                            parent
                                .spawn((
                                    Transform::from_xyz(0.58, stone_y, 0.56)
                                        .with_rotation(Quat::from_rotation_y(-0.35))
                                        .with_scale(Vec3::splat(0.42)),
                                    Visibility::Inherited,
                                ))
                                .with_children(|bonsai| {
                                    bonsai.spawn((
                                        Mesh3d(self.bonsai_pot_trunk.clone()),
                                        MeshMaterial3d(self.bonsai_material.clone()),
                                    ));
                                    bonsai.spawn((
                                        Mesh3d(self.bonsai_foliage.clone()),
                                        MeshMaterial3d(self.deciduous_materials[3].clone()),
                                    ));
                                });
                            // Unique, non-repetitive full-side storybook cottage cobble walls + moss/blossoms!
                            let spawn_wall_run =
                                |parent: &mut ChildSpawnerCommands,
                                 idx: usize,
                                 pos: Vec3,
                                 scale: Vec3| {
                                    let (stone_mesh, flora_mesh) = &self.cottage_walls[idx];
                                    parent.spawn((
                                        Mesh3d(stone_mesh.clone()),
                                        MeshMaterial3d(self.stone_tones[0].clone()),
                                        Transform::from_translation(pos).with_scale(scale),
                                    ));
                                    parent.spawn((
                                        Mesh3d(flora_mesh.clone()),
                                        MeshMaterial3d(self.cottage_flora_mat.clone()),
                                        Transform::from_translation(pos).with_scale(scale),
                                        NotShadowCaster,
                                    ));
                                };
                            // West, East, and North full sides (each unique end-to-end)
                            spawn_wall_run(parent, 0, Vec3::new(x - 0.28, wall_y, z + 3.50), Vec3::ONE);
                            spawn_wall_run(parent, 1, Vec3::new(x + 7.28, wall_y, z + 3.50), Vec3::ONE);
                            spawn_wall_run(parent, 2, Vec3::new(x + 3.50, wall_y, z - 0.28), Vec3::ONE);
                            // South left & right wall runs flanking the entrance gate pillars (-0.54, +0.54)
                            let left_start = x - 0.28;
                            let left_end = -0.54_f32;
                            if left_end - left_start > 0.25 {
                                let len = left_end - left_start;
                                spawn_wall_run(
                                    parent,
                                    3,
                                    Vec3::new((left_start + left_end) * 0.5, wall_y, z + 7.28),
                                    Vec3::new(len / 3.22, 1.0, 1.0),
                                );
                            }
                            let right_start = 0.54_f32;
                            let right_end = x + 7.28;
                            if right_end - right_start > 0.25 {
                                let len = right_end - right_start;
                                spawn_wall_run(
                                    parent,
                                    4,
                                    Vec3::new((right_start + right_end) * 0.5, wall_y, z + 7.28),
                                    Vec3::new(len / 3.22, 1.0, 1.0),
                                );
                            }
                            // Multi-course stacked stone corner pillars & lantern-topped front entrance gateposts
                            for (idx, (px, pz)) in [
                                (x - 0.28, z - 0.28),
                                (x + 7.28, z - 0.28),
                                (x - 0.28, z + 7.28),
                                (x + 7.28, z + 7.28),
                                (-0.54, z + 7.28),
                                (0.54, z + 7.28),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let is_gatepost = idx >= 4;
                                let pillar_mesh = if is_gatepost {
                                    self.gate_pillar.clone()
                                } else {
                                    self.corner_pillar.clone()
                                };
                                let tone = self.stone_tones[(idx + 1) % 3].clone();
                                parent.spawn((
                                    Mesh3d(pillar_mesh),
                                    MeshMaterial3d(tone),
                                    Transform::from_xyz(px, wall_y, pz).with_rotation(
                                        Quat::from_rotation_y(
                                            idx as f32 * std::f32::consts::FRAC_PI_2,
                                        ),
                                    ),
                                ));
                                if is_gatepost {
                                    parent.spawn((
                                        Mesh3d(self.lantern_iron.clone()),
                                        MeshMaterial3d(self.lantern_iron_mat.clone()),
                                        Transform::from_xyz(px, wall_y + 0.47, pz),
                                    ));
                                    parent.spawn((
                                        Mesh3d(self.lantern_glass.clone()),
                                        MeshMaterial3d(self.lantern_glow_mat.clone()),
                                        Transform::from_xyz(px, wall_y + 0.47, pz),
                                        NotShadowCaster,
                                    ));
                                }
                            }
                        }
                        block(parent, 10, 0.26, 1.12, -0.20, 0.13, 0.48, 0.16);
                        block(parent, 15, 0.26, 1.37, -0.20, 0.18, 0.06, 0.20);
                        parent.spawn((
                            Mesh3d(self.cube.clone()),
                            MeshMaterial3d(self.snow_roof_material.clone()),
                            NotShadowCaster,
                            Transform::from_xyz(0.26, 1.408, -0.20)
                                .with_scale(Vec3::new(0.19, 0.025, 0.21)),
                        ));
                        let origin = Vec3::new(0.26, 1.42, -0.20);
                        for (i, material) in self.smoke.iter().enumerate() {
                            parent.spawn((
                                Mesh3d(self.card.clone()),
                                MeshMaterial3d(material.clone()),
                                Transform::from_translation(origin).with_scale(Vec3::splat(0.13)),
                                details::SmokePuff {
                                    origin,
                                    phase: i as f32 / self.smoke.len() as f32,
                                },
                                NotShadowCaster,
                            ));
                        }
                    }
                }
                _ => {}
            }
        });
        Some(entity.id())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn farmyard_fits_the_reserved_plot_and_leaves_existing_objects_visible() {
        let world = sf3k_sim::WorldGen {
            seed: 1,
            style: sf3k_sim::TerrainStyle::Rolling,
        }
        .generate();
        let mut grid = world.grid;
        let house = grid
            .cells()
            .find(|&cell| grid.feature(cell) == Some(CellObject::Building(0)))
            .unwrap();
        let origin = house.to_plot().origin_cell();
        assert_eq!(farmyard_origin(&grid, house), Some(origin));
        grid.set_object(origin, Some(CellObject::DirtRoad));
        assert_eq!(farmyard_origin(&grid, house), None);
    }

    #[test]
    fn paved_markings_follow_the_axis_and_stop_at_dirt_and_junctions() {
        let mut grid = WorldGrid::new(3, 3);
        let center = CellCoord::new(1, 1);
        let east = CellCoord::new(2, 1);
        let west = CellCoord::new(0, 1);
        let south = CellCoord::new(1, 2);
        grid.set_object(east, Some(CellObject::PavedRoad));
        grid.set_object(west, Some(CellObject::PavedRoad));
        let paint = |grid: &WorldGrid| {
            road_paint(grid, center, links(grid, center, &CellObject::PavedRoad))
        };
        assert_eq!(paint(&grid), vec![[Vec2::X * 0.31, Vec2::NEG_X * 0.31]]);

        grid.set_object(south, Some(CellObject::DirtRoad));
        assert!(paint(&grid).is_empty());
        grid.set_object(west, None);
        assert_eq!(paint(&grid), vec![[Vec2::X * 0.06, Vec2::X * 0.31]]);

        grid.set_object(south, Some(CellObject::PavedRoad));
        let curve = paint(&grid);
        assert_eq!(curve.first().unwrap()[0], Vec2::X * 0.36);
        assert_eq!(curve.last().unwrap()[1], Vec2::Y * 0.36);
        assert!(curve.windows(2).all(|pair| pair[0][1] == pair[1][0]));
    }

    #[test]
    fn parallel_mixed_roads_stay_separate_but_a_single_approach_connects() {
        let mut grid = WorldGrid::new(3, 3);
        for x in 0..3 {
            grid.set_object(CellCoord::new(x, 0), Some(CellObject::PavedRoad));
            grid.set_object(CellCoord::new(x, 1), Some(CellObject::DirtRoad));
        }
        let paved = CellCoord::new(1, 0);
        let dirt = CellCoord::new(1, 1);
        assert_eq!(links(&grid, paved, &CellObject::PavedRoad), [true, false, true, false]);
        assert_eq!(links(&grid, dirt, &CellObject::DirtRoad), [true, false, true, false]);
        grid.set_object(CellCoord::new(0, 1), None);
        grid.set_object(CellCoord::new(2, 1), None);
        assert!(links(&grid, paved, &CellObject::PavedRoad)[1]);
        assert!(links(&grid, dirt, &CellObject::DirtRoad)[3]);
    }

    #[test]
    fn network_checks_neighbours_and_excludes_other_kinds() {
        let mut grid = WorldGrid::new(3, 3);
        let at = CellCoord::new(1, 0);
        grid.set_object(CellCoord::new(2, 0), Some(CellObject::DirtRoad));
        grid.set_object(CellCoord::new(1, 1), Some(CellObject::PavedRoad));
        grid.set_object(CellCoord::new(0, 0), Some(CellObject::Fence));
        assert_eq!(
            links(&grid, at, &CellObject::PavedRoad),
            [true, true, false, false]
        );
        grid.set_object(CellCoord::new(2, 0), None);
        assert_eq!(
            links(&grid, at, &CellObject::PavedRoad),
            [false, true, false, false]
        );
    }

    #[test]
    fn sculpted_fence_posts_and_flagstones_are_valid_and_varied() {
        use bevy::mesh::VertexAttributeValues;

        let post_a = sculpt_fence_post(0.0);
        let post_b = sculpt_fence_post(0.47);
        assert!(post_a.count_vertices() >= 120);
        assert_ne!(
            post_a.attribute(Mesh::ATTRIBUTE_UV_0),
            post_b.attribute(Mesh::ATTRIBUTE_UV_0)
        );

        let stone_a = sculpt_flagstone(29, 0.43, 0.34, 0.044);
        let stone_b = sculpt_flagstone(53, 0.36, 0.30, 0.040);
        let Some(VertexAttributeValues::Float32x3(positions)) =
            stone_a.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing flagstone positions");
        };
        let Some(VertexAttributeValues::Float32x3(normals)) =
            stone_a.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("missing flagstone normals");
        };
        assert!(positions.iter().all(|p| p[1] >= 0.0));
        assert!(positions.iter().any(|p| p[1] == 0.0));
        assert!(positions.iter().any(|p| p[1] > 0.04));
        assert!(normals.iter().all(|n| Vec3::from_array(*n).length() > 0.99));
        assert_ne!(
            stone_a.attribute(Mesh::ATTRIBUTE_POSITION),
            stone_b.attribute(Mesh::ATTRIBUTE_POSITION)
        );
    }

    #[test]
    fn adjacent_fence_rails_meet_seamlessly_in_height_slope_and_tone() {
        for (a, b, side_ab, side_ba) in [
            (
                CellCoord::new(10, 15),
                CellCoord::new(11, 15),
                IVec2::X,
                IVec2::NEG_X,
            ),
            (
                CellCoord::new(22, 30),
                CellCoord::new(22, 31),
                IVec2::Y,
                IVec2::NEG_Y,
            ),
        ] {
            for (tier, base_h) in [0.165_f32, 0.345].into_iter().enumerate() {
                let (var_a, tone_a, cy_a, rot_a) = fence_rail_span(a, b, side_ab, base_h, tier);
                let (var_b, tone_b, cy_b, rot_b) = fence_rail_span(b, a, side_ba, base_h, tier);
                assert_eq!(var_a, var_b);
                assert_eq!(tone_a, tone_b);
                assert_eq!(rot_a, rot_b);
                let center_a = Vec3::new(
                    a.x as f32 + side_ab.x as f32 * 0.25,
                    cy_a,
                    a.y as f32 + side_ab.y as f32 * 0.25,
                );
                let center_b = Vec3::new(
                    b.x as f32 + side_ba.x as f32 * 0.25,
                    cy_b,
                    b.y as f32 + side_ba.y as f32 * 0.25,
                );
                let tip_a =
                    center_a + rot_a * Vec3::new(side_ab.x as f32 * 0.25, 0.0, side_ab.y as f32 * 0.25);
                let tip_b =
                    center_b + rot_b * Vec3::new(side_ba.x as f32 * 0.25, 0.0, side_ba.y as f32 * 0.25);
                assert!(
                    tip_a.distance(tip_b) < 1e-4,
                    "fence rail halves did not meet: tip_a={tip_a:?} tip_b={tip_b:?}"
                );
            }
        }
    }
}
