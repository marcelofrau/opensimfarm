use crate::{IsoCamera, ground::MEADOW_Y};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::PrimitiveTopology;
use sf3k_sim::{CellCoord, TerrainKind, WorldGrid};
use std::f32::consts::TAU;

#[derive(Component)]
pub(crate) struct Billboard;

#[derive(Component)]
pub(crate) struct GrassSway {
    pub(crate) base_rotation: Quat,
    pub(crate) world_pos: Vec2,
    pub(crate) phase: f32,
}

#[derive(Component)]
pub(crate) struct SmokePuff {
    pub(crate) origin: Vec3,
    pub(crate) phase: f32,
}

pub(crate) fn drift_smoke(
    time: Res<Time>,
    camera: Res<IsoCamera>,
    mut puffs: Query<(
        &SmokePuff,
        &mut Transform,
        &MeshMaterial3d<StandardMaterial>,
    )>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let rotation = camera.transform().rotation;
    for (puff, mut transform, material) in &mut puffs {
        let age = (time.elapsed_secs() / 4.4 + puff.phase).fract();
        let alpha = (age * 12.0).min(1.0) * (1.0 - age).powf(1.2);
        transform.translation = puff.origin + Vec3::new(age * 0.66, age * 1.24, -age * 0.39);
        transform.scale = Vec3::splat(0.20 + age * 0.56);
        transform.rotation = rotation;
        if let Some(mut appearance) = materials.get_mut(&material.0) {
            appearance.base_color.set_alpha(alpha);
        }
    }
}

pub(crate) fn face_camera(
    camera: Res<IsoCamera>,
    mut sprites: Query<&mut Transform, With<Billboard>>,
) {
    let rotation = Quat::from_rotation_y(camera.yaw_radians());
    for mut transform in &mut sprites {
        if transform.rotation != rotation {
            transform.rotation = rotation;
        }
    }
}

/// Animate 3D stylized grass clumps with a coherent rolling meadow breeze.
pub(crate) fn sway_grass(
    time: Res<Time>,
    camera: Res<IsoCamera>,
    mut tufts: Query<(&GrassSway, &mut Transform)>,
) {
    if camera.zoom < 0.26 {
        return;
    }
    let t = time.elapsed_secs();
    for (sway, mut transform) in &mut tufts {
        let wave = (t * 2.1 + sway.world_pos.x * 0.34 + sway.world_pos.y * 0.23 + sway.phase).sin();
        let flutter = (t * 4.6 + sway.phase * 2.3).sin() * 0.24;
        let bend = (wave + flutter) * 0.16;
        let gust = Quat::from_euler(EulerRot::ZXY, bend, 0.0, bend * 0.65);
        transform.rotation = gust * sway.base_rotation;
    }
}

pub(crate) fn cell_hash(cell: CellCoord) -> u32 {
    let hash = cell.x.wrapping_mul(0x9e37_79b9) ^ cell.y.wrapping_mul(0x85eb_ca6b);
    hash ^ (hash >> 16)
}

pub(crate) fn near_water(grid: &WorldGrid, cell: CellCoord) -> bool {
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let nx = cell.x as i32 + dx;
        let nz = cell.y as i32 + dz;
        if nx >= 0
            && nz >= 0
            && (nx as u32) < grid.width()
            && (nz as u32) < grid.height()
            && grid.ground(CellCoord::new(nx as u32, nz as u32)) == TerrainKind::Water
        {
            return true;
        }
    }
    false
}

pub(crate) fn tuft(grid: &WorldGrid, cell: CellCoord) -> Option<Transform> {
    let hash = cell_hash(cell);
    let patch = cell_hash(CellCoord::new(cell.x / 7, cell.y / 7));
    let waterside = near_water(grid, cell);
    let spacing = if waterside {
        3
    } else if patch % 5 < 2 {
        4
    } else {
        13
    };
    if grid.ground(cell) != TerrainKind::Grass
        || grid.feature(cell).is_some()
        || grid.field_id(cell).is_some()
        || !hash.is_multiple_of(spacing)
    {
        return None;
    }
    let scale = 0.88 + ((hash >> 8) % 5) as f32 * 0.11;
    let yaw = ((hash >> 4) % 16) as f32 * TAU / 16.0;
    let offset = |bits| ((hash >> bits) & 7_u32) as f32 * 0.055 - 0.19;
    Some(
        Transform::from_xyz(offset(16), MEADOW_Y, offset(24))
            .with_rotation(Quat::from_rotation_y(yaw))
            .with_scale(Vec3::splat(scale)),
    )
}

#[derive(Default)]
struct FoliageBuilder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    uvs: Vec<[f32; 2]>,
}

fn srgb(r: u8, g: u8, b: u8) -> Vec3 {
    let linear = Color::srgb_u8(r, g, b).to_linear();
    Vec3::new(linear.red, linear.green, linear.blue)
}

impl FoliageBuilder {
    fn tri(&mut self, p: [Vec3; 3], n: [Vec3; 3], c: [Vec3; 3]) {
        for i in 0..3 {
            self.positions.push(p[i].to_array());
            self.normals.push(n[i].normalize().to_array());
            self.colors.push(c[i].extend(1.0).to_array());
            self.uvs.push([0.5, 0.5]);
        }
    }

    /// Add one gracefully arching 3D grass blade grounded at `y = 0.0`.
    /// Normals tilt gently upward so blades catch sunlight warmly from every rotation.
    fn add_blade(
        &mut self,
        base: Vec3,
        yaw: f32,
        height: f32,
        lean: f32,
        width: f32,
        palette: [Vec3; 3],
    ) {
        let dir = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        let side = Vec3::new(-dir.z, 0.0, dir.x);
        let [root_c, mid_c, tip_c] = palette;

        // Slight V-fold crease along center spine gives real 3D thickness from above
        let p0 = base;
        let p1 = base + dir * (lean * 0.26) + Vec3::Y * (height * 0.48);
        let p2 = base + dir * (lean * 0.68) + Vec3::Y * (height * 0.85);
        let p3 = base + dir * lean + Vec3::Y * (height * 0.96);

        let w0 = side * (width * 0.50);
        let w1 = side * (width * 0.39);
        let w2 = side * (width * 0.20);
        let crest = dir * (width * 0.14);

        let n_root = (Vec3::Y * 1.35 + dir * 0.35).normalize();
        let n_mid = (Vec3::Y * 1.25 + dir * 0.55).normalize();
        let n_tip = (Vec3::Y * 1.05 + dir * 0.70).normalize();

        let l0 = p0 - w0;
        let r0 = p0 + w0;
        let l1 = p1 - w1 + crest * 0.5;
        let r1 = p1 + w1 + crest * 0.5;
        let l2 = p2 - w2 + crest * 0.3;
        let r2 = p2 + w2 + crest * 0.3;

        // Segment 0 -> 1
        self.tri([l0, r0, l1], [n_root, n_root, n_mid], [root_c, root_c, mid_c]);
        self.tri([r0, r1, l1], [n_root, n_mid, n_mid], [root_c, mid_c, mid_c]);
        // Segment 1 -> 2
        self.tri([l1, r1, l2], [n_mid, n_mid, n_tip], [mid_c, mid_c, mid_c.lerp(tip_c, 0.65)]);
        self.tri([r1, r2, l2], [n_mid, n_tip, n_tip], [mid_c, mid_c.lerp(tip_c, 0.65), mid_c.lerp(tip_c, 0.65)]);
        // Pointed arching tip 2 -> 3
        let upper_c = mid_c.lerp(tip_c, 0.65);
        self.tri([l2, r2, p3], [n_tip, n_tip, n_tip], [upper_c, upper_c, tip_c]);
    }

    /// Add a 3D tapered cattail / reed seed plume at the tip of a stalk.
    fn add_plume(&mut self, center: Vec3, axis: Vec3, radius: f32, half_len: f32, color: Vec3) {
        let up = axis.normalize();
        let ref_v = if up.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        let a = up.cross(ref_v).normalize();
        let b = up.cross(a).normalize();
        let bot = center - up * half_len;
        let top = center + up * half_len;
        let mid_low = center - up * (half_len * 0.42);
        let mid_hi = center + up * (half_len * 0.42);
        const SIDES: usize = 6;
        let ring = |c: Vec3, r: f32, i: usize| {
            let ang = (i % SIDES) as f32 * TAU / SIDES as f32;
            let rad = a * ang.cos() + b * ang.sin();
            (c + rad * r, rad)
        };
        for i in 0..SIDES {
            let (l0, n0) = ring(mid_low, radius, i);
            let (l1, n1) = ring(mid_low, radius, i + 1);
            let (h0, _) = ring(mid_hi, radius * 0.95, i);
            let (h1, _) = ring(mid_hi, radius * 0.95, i + 1);
            let dark = color * 0.78;
            let light = color * 1.12;
            self.tri([bot, l1, l0], [-up, n1, n0], [dark, dark, dark]);
            self.tri([l0, l1, h0], [n0, n1, n0], [dark, dark, light]);
            self.tri([l1, h1, h0], [n1, n1, n0], [dark, light, light]);
            self.tri([h0, h1, top], [n0, n1, up], [light, light, light * 1.05]);
        }
    }

    /// Add a charming sculpted 3D wildflower blossom (5 cupped petals + sunlit golden center).
    fn add_flower(&mut self, center: Vec3, tilt: Vec3, radius: f32, petal_col: Vec3, core_col: Vec3) {
        let up = tilt.normalize();
        let ref_v = if up.y.abs() > 0.92 { Vec3::X } else { Vec3::Y };
        let a = up.cross(ref_v).normalize();
        let b = up.cross(a).normalize();
        const PETALS: usize = 5;

        // Raised golden center bud
        let core_top = center + up * (radius * 0.42);
        for i in 0..PETALS {
            let ang0 = i as f32 * TAU / PETALS as f32;
            let ang1 = (i + 1) as f32 * TAU / PETALS as f32;
            let p0 = center + (a * ang0.cos() + b * ang0.sin()) * (radius * 0.34);
            let p1 = center + (a * ang1.cos() + b * ang1.sin()) * (radius * 0.34);
            self.tri([p0, p1, core_top], [up, up, up], [core_col * 0.9, core_col * 0.9, core_col * 1.1]);
        }

        // 5 sculpted slightly-cupped 3D petals radiating outward
        for i in 0..PETALS {
            let ang = i as f32 * TAU / PETALS as f32;
            let dir = a * ang.cos() + b * ang.sin();
            let perp = up.cross(dir).normalize();
            let base = center + dir * (radius * 0.24);
            let mid_l = center + dir * (radius * 0.68) - perp * (radius * 0.34) + up * (radius * 0.16);
            let mid_r = center + dir * (radius * 0.68) + perp * (radius * 0.34) + up * (radius * 0.16);
            let tip = center + dir * (radius * 1.05) + up * (radius * 0.08);
            let n = (up * 1.2 + dir * 0.3).normalize();
            self.tri([base, mid_r, mid_l], [n, n, n], [petal_col * 0.92, petal_col, petal_col]);
            self.tri([mid_l, mid_r, tip], [n, n, n], [petal_col, petal_col, petal_col * 1.08]);
        }
    }

    fn finish(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
    }
}

/// Build the 3 stylized 3D meadow foliage meshes:
/// 0 = lush arching grass tuft, 1 = tall pasture reeds with cattails, 2 = meadow wildflowers.
pub(crate) fn grass_meshes() -> [Mesh; 3] {
    let meadow_root = srgb(68, 108, 44);
    let meadow_mid = srgb(98, 148, 56);
    let meadow_tip = srgb(144, 184, 74);

    // 0: Lush arching 3D grass clump (9 varied blades radiating in 360°)
    let mut clump = FoliageBuilder::default();
    for &(bx, bz, yaw, h, lean, w, tint) in &[
        (0.00, 0.00, 0.25, 0.23, 0.11, 0.048, 1.04),
        (0.03, -0.02, 1.05, 0.19, 0.14, 0.046, 0.98),
        (-0.02, 0.03, 1.92, 0.22, 0.12, 0.050, 1.02),
        (-0.04, -0.01, 2.74, 0.17, 0.15, 0.044, 0.94),
        (0.01, 0.04, 3.55, 0.20, 0.13, 0.047, 1.00),
        (0.05, 0.02, 4.38, 0.16, 0.16, 0.043, 0.95),
        (-0.03, -0.04, 5.20, 0.18, 0.14, 0.045, 0.97),
        (0.02, 0.01, 5.95, 0.15, 0.12, 0.042, 1.06),
        (-0.01, -0.01, 0.70, 0.25, 0.08, 0.044, 1.08),
    ] {
        clump.add_blade(
            Vec3::new(bx, 0.0, bz),
            yaw,
            h,
            lean,
            w,
            [meadow_root * tint, meadow_mid * tint, meadow_tip * tint],
        );
    }

    // 1: Tall pasture reeds with sculpted cattail plumes
    let reed_root = srgb(58, 102, 48);
    let reed_mid = srgb(84, 134, 62);
    let reed_tip = srgb(126, 172, 76);
    let cattail = srgb(138, 88, 48);
    let mut reeds = FoliageBuilder::default();
    for &(bx, bz, yaw, h, lean, w) in &[
        (0.00, 0.00, 0.40, 0.29, 0.12, 0.042),
        (0.03, 0.02, 1.35, 0.25, 0.15, 0.040),
        (-0.03, 0.02, 2.25, 0.27, 0.13, 0.042),
        (-0.04, -0.02, 3.30, 0.22, 0.16, 0.038),
        (0.02, -0.03, 4.45, 0.26, 0.14, 0.040),
        (0.04, -0.01, 5.45, 0.21, 0.15, 0.038),
        (-0.01, 0.00, 2.85, 0.31, 0.09, 0.036),
    ] {
        reeds.add_blade(
            Vec3::new(bx, 0.0, bz),
            yaw,
            h,
            lean,
            w,
            [reed_root, reed_mid, reed_tip],
        );
    }
    for &(bx, bz, yaw, h, lean) in &[
        (0.01_f32, -0.01, 1.0_f32, 0.31, 0.08),
        (-0.02, 0.02, 4.1, 0.27, 0.09),
    ] {
        let dir = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        reeds.add_blade(
            Vec3::new(bx, 0.0, bz),
            yaw,
            h,
            lean,
            0.024,
            [reed_root, reed_mid, reed_mid],
        );
        let tip = Vec3::new(bx, 0.0, bz) + dir * (lean * 0.88) + Vec3::Y * (h * 0.88);
        let axis = (Vec3::Y * h + dir * lean).normalize();
        reeds.add_plume(tip, axis, 0.024, 0.048, cattail);
    }

    // 2: Meadow wildflower clump (3D curved leaves + 3 sculpted blossoms)
    let mut flowers = FoliageBuilder::default();
    for &(bx, bz, yaw, h, lean, w) in &[
        (0.02, 0.00, 0.30, 0.17, 0.13, 0.045),
        (-0.02, 0.02, 1.35, 0.16, 0.14, 0.044),
        (-0.03, -0.02, 2.40, 0.18, 0.13, 0.046),
        (0.00, -0.03, 3.55, 0.15, 0.14, 0.043),
        (0.04, 0.02, 4.60, 0.17, 0.13, 0.044),
        (-0.01, 0.04, 5.55, 0.16, 0.12, 0.043),
    ] {
        flowers.add_blade(
            Vec3::new(bx, 0.0, bz),
            yaw,
            h,
            lean,
            w,
            [meadow_root, meadow_mid, meadow_tip],
        );
    }
    let blossoms = [
        (0.01_f32, 0.01, 0.85_f32, 0.24, 0.08, 0.056, srgb(248, 212, 74), srgb(206, 128, 30)),
        (-0.02, -0.01, 2.95, 0.21, 0.09, 0.050, srgb(250, 246, 232), srgb(238, 186, 48)),
        (0.02, -0.02, 4.95, 0.19, 0.08, 0.048, srgb(242, 124, 108), srgb(248, 216, 86)),
    ];
    for &(bx, bz, yaw, h, lean, r, petal, core) in &blossoms {
        let dir = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        flowers.add_blade(
            Vec3::new(bx, 0.0, bz),
            yaw,
            h,
            lean,
            0.022,
            [meadow_root, meadow_mid, meadow_mid],
        );
        let tip = Vec3::new(bx, 0.0, bz) + dir * lean + Vec3::Y * (h * 0.96);
        let tilt = (Vec3::Y * 1.4 + dir * 0.45).normalize();
        flowers.add_flower(tip, tilt, r, petal, core);
    }

    [clump.finish(), reeds.finish(), flowers.finish()]
}

pub(crate) fn stone() -> Mesh {
    let base = [
        Vec3::new(-0.31, 0.0, -0.11),
        Vec3::new(-0.09, 0.0, -0.24),
        Vec3::new(0.23, 0.0, -0.17),
        Vec3::new(0.34, 0.0, 0.02),
        Vec3::new(0.14, 0.0, 0.23),
        Vec3::new(-0.24, 0.0, 0.16),
    ];
    let upper = [
        Vec3::new(-0.24, 0.17, -0.07),
        Vec3::new(-0.08, 0.28, -0.17),
        Vec3::new(0.14, 0.31, -0.10),
        Vec3::new(0.24, 0.14, 0.04),
        Vec3::new(0.08, 0.22, 0.15),
        Vec3::new(-0.16, 0.23, 0.12),
    ];
    let ridge = Vec3::new(-0.06, 0.31, -0.01);
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();
    let mut uv = Vec::new();
    let mut face = |a: Vec3, b: Vec3, c: Vec3, shade: f32| {
        positions.extend([a.to_array(), b.to_array(), c.to_array()]);
        normals.extend([(b - a).cross(c - a).normalize().to_array(); 3]);
        colors.extend([[shade, shade, shade, 1.0]; 3]);
        uv.extend([a, b, c].map(|p| [0.50 + p.x * 1.21 + p.z * 0.19, 0.53 + p.z - p.y * 0.82]));
    };
    for i in 0..base.len() {
        let next = (i + 1) % base.len();
        let shade = [0.78, 0.96, 0.83, 0.91, 0.75, 0.89][i];
        face(base[i], upper[i], base[next], shade * 0.85);
        face(base[next], upper[i], upper[next], shade);
        face(ridge, upper[next], upper[i], shade);
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::mesh::VertexAttributeValues;
    use sf3k_sim::CellObject;

    #[test]
    fn tuft_stays_anchored_and_yields_to_construction() {
        let mut grid = WorldGrid::new(8, 8);
        let cell = grid
            .cells()
            .find(|&cell| tuft(&grid, cell).is_some())
            .unwrap();
        let original = tuft(&grid, cell).unwrap();
        assert!((original.translation.y - MEADOW_Y).abs() < 1e-6);
        grid.set_object(cell, Some(CellObject::PavedRoad));
        assert!(tuft(&grid, cell).is_none());
        grid.set_object(cell, None);
        assert_eq!(tuft(&grid, cell), Some(original));
        grid.set_terrain(cell, TerrainKind::Water);
        assert!(tuft(&grid, cell).is_none());
    }

    #[test]
    fn grass_meshes_are_grounded_3d_volumes() {
        for (idx, mesh) in grass_meshes().into_iter().enumerate() {
            let Some(VertexAttributeValues::Float32x3(positions)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("grass mesh {idx} missing positions");
            };
            assert!(
                !positions.is_empty() && positions.len().is_multiple_of(3),
                "grass mesh {idx} invalid triangles"
            );
            let mut min = Vec3::splat(f32::INFINITY);
            let mut max = Vec3::splat(f32::NEG_INFINITY);
            for &p in positions {
                let v = Vec3::from_array(p);
                min = min.min(v);
                max = max.max(v);
            }
            assert!(min.y >= -1e-4 && min.y <= 0.01, "grass mesh {idx} not grounded: {}", min.y);
            let span = max - min;
            assert!(span.x > 0.15 && span.y > 0.15 && span.z > 0.15, "grass mesh {idx} looks flat: {span:?}");
        }
    }
}
