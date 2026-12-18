//! Sculpted Warcraft III-style farmyard masonry (hand-stacked dry-stone walls,
//! capped gate pillars with cozy wrought-iron lanterns) and a miniature seasonal
//! entrance Bonsai tree in a glazed ceramic pot beside the farmhouse porch.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::PrimitiveTopology;
use std::f32::consts::{FRAC_PI_4, FRAC_PI_8, TAU};

fn srgb(r: u8, g: u8, b: u8) -> Vec3 {
    let c = Color::srgb_u8(r, g, b).to_linear();
    Vec3::new(c.red, c.green, c.blue)
}

fn hash_unit(seed: u32, salt: u32) -> f32 {
    let mut h = seed.wrapping_mul(0x9e37_79b9) ^ salt.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    ((h >> 8) & 0xfff) as f32 / 4095.0
}

#[derive(Default)]
struct FarmMesh {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    uvs: Vec<[f32; 2]>,
}

impl FarmMesh {
    fn push_tri(&mut self, pts: [Vec3; 3], cols: [Vec3; 3], uvs: [[f32; 2]; 3]) {
        let normal = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
        let Some(n) = normal.try_normalize() else {
            return;
        };
        for i in 0..3 {
            self.positions.push(pts[i].to_array());
            self.normals.push(n.to_array());
            self.colors.push(cols[i].extend(1.0).to_array());
            self.uvs.push(uvs[i]);
        }
    }

    fn push_tri_smooth(
        &mut self,
        pts: [Vec3; 3],
        norms: [Vec3; 3],
        cols: [Vec3; 3],
        uvs: [[f32; 2]; 3],
    ) {
        if (pts[1] - pts[0]).cross(pts[2] - pts[0]).length_squared() < 1e-12 {
            return;
        }
        for i in 0..3 {
            self.positions.push(pts[i].to_array());
            self.normals.push(norms[i].normalize_or(Vec3::Y).to_array());
            self.colors.push(cols[i].extend(1.0).to_array());
            self.uvs.push(uvs[i]);
        }
    }

    /// Add a sculpted chunky beveled fieldstone block (8-sided rounded/chamfered prism)
    /// centered horizontally at `center.xz` with bottom at `center.y` and height `height`.
    #[allow(clippy::too_many_arguments)]
    fn add_fieldstone(
        &mut self,
        center: Vec3,
        half_x: f32,
        half_z: f32,
        height: f32,
        rot: Quat,
        base_col: Vec3,
        top_col: Vec3,
        seed: u32,
    ) {
        const SIDES: usize = 8;
        let u_off = hash_unit(seed, 31) * 1.9;
        let v_off = hash_unit(seed, 67) * 1.9;
        let uv_scale = 0.78;

        // Octagonal chamfered stone contour (rounded corners, slightly wider in middle than top/bottom)
        let mut bot = [Vec3::ZERO; SIDES];
        let mut mid = [Vec3::ZERO; SIDES];
        let mut top = [Vec3::ZERO; SIDES];

        for i in 0..SIDES {
            let ang = i as f32 * TAU / SIDES as f32 + FRAC_PI_8;
            let ca = ang.cos();
            let sa = ang.sin();
            // Superellipse-like squash so blocks pack tightly along walls while keeping chamfered corners
            let sx = ca.signum() * ca.abs().powf(0.72);
            let sz = sa.signum() * sa.abs().powf(0.72);
            let jitter = 0.90 + hash_unit(seed, i as u32 + 11) * 0.20;
            let px = sx * half_x * jitter;
            let pz = sz * half_z * jitter;

            let local_bot = Vec3::new(px * 0.93, 0.0, pz * 0.93);
            let local_mid = Vec3::new(
                px * 1.02,
                height * (0.48 + (hash_unit(seed, i as u32 + 23) - 0.5) * 0.10),
                pz * 1.02,
            );
            let local_top = Vec3::new(
                px * 0.80,
                height * (0.96 + (hash_unit(seed, i as u32 + 41) - 0.5) * 0.08),
                pz * 0.80,
            );

            bot[i] = center + rot * local_bot;
            mid[i] = center + rot * local_mid;
            top[i] = center + rot * local_top;
        }

        let top_center = center + rot * Vec3::new(0.0, height * 1.03, 0.0);
        let mid_col = base_col.lerp(top_col, 0.55);

        let uv_side = |p: Vec3| -> [f32; 2] {
            [(p.x + p.z) / uv_scale + u_off, p.y / uv_scale + v_off]
        };
        let uv_top = |p: Vec3| -> [f32; 2] { [p.x / uv_scale + u_off, p.z / uv_scale + v_off] };

        for i in 0..SIDES {
            let j = (i + 1) % SIDES;
            // Lower bevel band (CCW outward: bot[i] -> mid[i] -> bot[j]?)
            // Wait: angle increases from +X toward +Z (CW from +Y), so outward normal is
            // (mid[i] - bot[i]) x (bot[j] - bot[i]): +Y x tangent -> check sign:
            // At ang=0 (+X), next is (+X, +Z), so (bot[j] - bot[i]) points +Z.
            // +Y x +Z = +X (OUTWARD!). So [bot[i], mid[i], bot[j]] has outward normal!
            self.push_tri(
                [bot[i], mid[i], bot[j]],
                [base_col, mid_col, base_col],
                [uv_side(bot[i]), uv_side(mid[i]), uv_side(bot[j])],
            );
            self.push_tri(
                [bot[j], mid[i], mid[j]],
                [base_col, mid_col, mid_col],
                [uv_side(bot[j]), uv_side(mid[i]), uv_side(mid[j])],
            );
            // Upper bevel band
            self.push_tri(
                [mid[i], top[i], mid[j]],
                [mid_col, top_col, mid_col],
                [uv_side(mid[i]), uv_side(top[i]), uv_side(mid[j])],
            );
            self.push_tri(
                [mid[j], top[i], top[j]],
                [mid_col, top_col, top_col],
                [uv_side(mid[j]), uv_side(top[i]), uv_side(top[j])],
            );
            // Top cap (outward +Y: [top_center, top[j], top[i]])
            // Check: top[j] - top_center = (+X, +Z), top[i] - top_center = (+X, 0)
            // (+Z) x (+X) = +Y (OUTWARD UP!).
            self.push_tri(
                [top_center, top[j], top[i]],
                [top_col * 1.04, top_col, top_col],
                [uv_top(top_center), uv_top(top[j]), uv_top(top[i])],
            );
        }
    }

    /// Add a beveled rectangular stone/wood/iron box grounded at `center.y`.
    #[allow(clippy::too_many_arguments)]
    fn add_beveled_block(
        &mut self,
        center: Vec3,
        half_x: f32,
        half_z: f32,
        height: f32,
        top_scale: f32,
        bot_col: Vec3,
        top_col: Vec3,
    ) {
        let bx = half_x;
        let bz = half_z;
        let tx = half_x * top_scale;
        let tz = half_z * top_scale;
        let y0 = center.y;
        let y1 = center.y + height;

        let b = [
            Vec3::new(center.x - bx, y0, center.z - bz),
            Vec3::new(center.x + bx, y0, center.z - bz),
            Vec3::new(center.x + bx, y0, center.z + bz),
            Vec3::new(center.x - bx, y0, center.z + bz),
        ];
        let t = [
            Vec3::new(center.x - tx, y1, center.z - tz),
            Vec3::new(center.x + tx, y1, center.z - tz),
            Vec3::new(center.x + tx, y1, center.z + tz),
            Vec3::new(center.x - tx, y1, center.z + tz),
        ];
        let uv_box = |p: Vec3| -> [f32; 2] { [p.x * 1.2 + p.z * 0.5, p.y * 1.2 + p.z * 0.8] };
        let mut quad = |p: [Vec3; 4], c: [Vec3; 4]| {
            let u = p.map(uv_box);
            self.push_tri([p[0], p[1], p[2]], [c[0], c[1], c[2]], [u[0], u[1], u[2]]);
            self.push_tri([p[0], p[2], p[3]], [c[0], c[2], c[3]], [u[0], u[2], u[3]]);
        };
        // +Z, -Z, +X, -X, +Y (CCW outward)
        quad([b[3], b[2], t[2], t[3]], [bot_col, bot_col, top_col, top_col]);
        quad([b[1], b[0], t[0], t[1]], [bot_col, bot_col, top_col, top_col]);
        quad([b[2], b[1], t[1], t[2]], [bot_col, bot_col, top_col, top_col]);
        quad([b[0], b[3], t[3], t[0]], [bot_col, bot_col, top_col, top_col]);
        quad([t[3], t[2], t[1], t[0]], [top_col; 4]);
    }

    /// Continuous watertight tube loft for the Bonsai's gnarled S-curve trunk & limbs.
    fn add_loft(&mut self, nodes: &[(Vec3, f32, Vec3)], sides: usize) {
        assert!(nodes.len() >= 2 && sides >= 4);
        let mut rings: Vec<Vec<(Vec3, Vec3, Vec3)>> = Vec::with_capacity(nodes.len());
        let mut prev_a = Vec3::ZERO;

        for (k, &(center, radius, col)) in nodes.iter().enumerate() {
            let tangent = if k == 0 {
                (nodes[1].0 - center).normalize_or(Vec3::Y)
            } else if k + 1 == nodes.len() {
                (center - nodes[k - 1].0).normalize_or(Vec3::Y)
            } else {
                let d0 = (center - nodes[k - 1].0).normalize_or(Vec3::Y);
                let d1 = (nodes[k + 1].0 - center).normalize_or(Vec3::Y);
                (d0 + d1).try_normalize().unwrap_or(d1)
            };
            let a = if k == 0 {
                tangent
                    .cross(Vec3::X)
                    .try_normalize()
                    .unwrap_or_else(|| tangent.cross(Vec3::Z).normalize())
            } else {
                (prev_a - tangent * prev_a.dot(tangent))
                    .try_normalize()
                    .unwrap_or_else(|| {
                        tangent
                            .cross(Vec3::X)
                            .try_normalize()
                            .unwrap_or_else(|| tangent.cross(Vec3::Z).normalize())
                    })
            };
            let b = a.cross(tangent).normalize();
            prev_a = a;

            let mut ring = Vec::with_capacity(sides + 1);
            for i in 0..=sides {
                let ang = (i % sides) as f32 * TAU / sides as f32;
                let radial = a * ang.cos() + b * ang.sin();
                // Slight natural bark fluting around the trunk
                let flute = 1.0 + 0.06 * (ang * 3.0 + k as f32 * 0.9).sin();
                let pos = center + radial * (radius * flute);
                // Subtle sunlit side shading
                let shade = 0.88 + 0.16 * (radial.y * 0.5 + radial.x * 0.3 + 0.5).clamp(0.0, 1.0);
                ring.push((pos, radial, col * shade));
            }
            rings.push(ring);
        }

        let uv0 = [[0.0, 0.0]; 3];
        for seg in 0..rings.len() - 1 {
            for i in 0..sides {
                let (pa, na, ca) = rings[seg][i];
                let (pb, nb, cb) = rings[seg][i + 1];
                let (pc, nc, cc) = rings[seg + 1][i];
                let (pd, nd, cd) = rings[seg + 1][i + 1];
                self.push_tri_smooth([pa, pc, pb], [na, nc, nb], [ca, cc, cb], uv0);
                self.push_tri_smooth([pb, pc, pd], [nb, nc, nd], [cb, cc, cd], uv0);
            }
        }
    }

    /// Add a sculpted octagonal flared ceramic tray or stone stand from `(y, rx, rz, col)` rings.
    fn add_radial_profile(&mut self, rings: &[(f32, f32, f32, Vec3)], sides: usize, yaw: f32) {
        assert!(rings.len() >= 2 && sides >= 4);
        let pts: Vec<Vec<Vec3>> = rings
            .iter()
            .map(|&(y, rx, rz, _)| {
                (0..=sides)
                    .map(|i| {
                        let ang = (i % sides) as f32 * TAU / sides as f32 + yaw;
                        let ca = ang.cos();
                        let sa = ang.sin();
                        // Soft rounded-rectangle ceramic bonsai tray silhouette
                        let sx = ca.signum() * ca.abs().powf(0.68);
                        let sz = sa.signum() * sa.abs().powf(0.68);
                        Vec3::new(sx * rx, y, sz * rz)
                    })
                    .collect()
            })
            .collect();

        let uv0 = [[0.0, 0.0]; 3];
        for r in 0..rings.len() - 1 {
            let ca = rings[r].3;
            let cb = rings[r + 1].3;
            for i in 0..sides {
                let pa = pts[r][i];
                let pb = pts[r][i + 1];
                let pc = pts[r + 1][i];
                let pd = pts[r + 1][i + 1];
                self.push_tri([pa, pc, pb], [ca, cb, ca], uv0);
                self.push_tri([pb, pc, pd], [ca, cb, cb], uv0);
            }
        }
    }

    /// Add a plump, cozy rounded storybook cobblestone (soft pillowy dome silhouette,
    /// NOT a harsh sharp brick) grounded at `center.y`.
    #[allow(clippy::too_many_arguments)]
    fn add_cobble(
        &mut self,
        center: Vec3,
        rx: f32,
        rz: f32,
        height: f32,
        rot: Quat,
        bot_col: Vec3,
        top_col: Vec3,
        seed: u32,
    ) {
        const SIDES: usize = 12;
        let u_off = hash_unit(seed, 31) * 1.9;
        let v_off = hash_unit(seed, 67) * 1.9;
        // Sample mineral grain within a painted stone instead of tiling whole cobbles on each face.
        let uv_scale = 2.35;
        let shoulder_scale = 0.62 + hash_unit(seed, 88) * 0.12;
        let moss = Vec3::new(0.33, 0.43, 0.092);
        let damp = hash_unit(seed, 94);
        let mut crown = [top_col; SIDES];

        let mut bot = [Vec3::ZERO; SIDES];
        let mut mid = [Vec3::ZERO; SIDES];
        let mut shoulder = [Vec3::ZERO; SIDES];
        for i in 0..SIDES {
            let ang = i as f32 * TAU / SIDES as f32 + FRAC_PI_8;
            let ca = ang.cos();
            let sa = ang.sin();
            let sx = ca.signum() * ca.abs().powf(0.84);
            let sz = sa.signum() * sa.abs().powf(0.84);
            let jitter = 0.97 + 0.05 * (ang * 3.0 + u_off * 5.0).sin() + hash_unit(seed, i as u32 + 11) * 0.06;
            let px = sx * rx * jitter;
            let pz = sz * rz * jitter;
            bot[i] = center + rot * Vec3::new(px * 0.79, 0.0, pz * 0.79);
            bot[i].y = bot[i].y.max(0.0);
            let edge = hash_unit(seed, i as u32 + 17);
            mid[i] = center + rot * Vec3::new(px, height * (0.40 + edge * 0.09), pz);
            shoulder[i] = center + rot * Vec3::new(px * shoulder_scale, height * (0.84 + edge * 0.05), pz * shoulder_scale);
            crown[i] = top_col.lerp(moss, ((damp + edge * 0.42 - 0.86) * 3.8).clamp(0., 1.));
        }
        let apex = center + rot * Vec3::new(rx * (hash_unit(seed, 2) - 0.5) * 0.24, height, rz * (hash_unit(seed, 4) - 0.5) * 0.24);
        let mid_col = bot_col.lerp(top_col, 0.56);
        let hi_col = top_col.lerp(moss * 1.26, ((damp - 0.68) * 5.).clamp(0., 1.));

        let uv_side = |p: Vec3| -> [f32; 2] {
            [(p.x + p.z) / uv_scale + u_off, p.y / uv_scale + v_off]
        };
        let uv_top = |p: Vec3| -> [f32; 2] { [p.x / uv_scale + u_off, p.z / uv_scale + v_off] };

        // Use the same ellipsoid normal on either side of each UV seam.
        let radii = Vec3::new(rx, height * 0.55, rz);
        let normal = |p: Vec3| {
            let local = rot.inverse() * (p - center) - Vec3::Y * height * 0.45;
            rot * (local / (radii * radii)).normalize_or(Vec3::Y)
        };
        let mut face = |points: [Vec3; 3], colors, uv| {
            self.push_tri_smooth(points, points.map(normal), colors, uv);
        };
        for i in 0..SIDES {
            let j = (i + 1) % SIDES;
            face(
                [bot[i], mid[i], bot[j]],
                [bot_col, mid_col, bot_col],
                [uv_side(bot[i]), uv_side(mid[i]), uv_side(bot[j])],
            );
            face(
                [bot[j], mid[i], mid[j]],
                [bot_col, mid_col, mid_col],
                [uv_side(bot[j]), uv_side(mid[i]), uv_side(mid[j])],
            );
            face(
                [mid[i], shoulder[i], mid[j]],
                [mid_col, crown[i], mid_col],
                [uv_side(mid[i]), uv_side(shoulder[i]), uv_side(mid[j])],
            );
            face(
                [mid[j], shoulder[i], shoulder[j]],
                [mid_col, crown[i], crown[j]],
                [uv_side(mid[j]), uv_side(shoulder[i]), uv_side(shoulder[j])],
            );
            face(
                [apex, shoulder[j], shoulder[i]],
                [hi_col, crown[j], crown[i]],
                [uv_top(apex), uv_top(shoulder[j]), uv_top(shoulder[i])],
            );
        }
    }

    /// Add a soft 6-sided rounded foliage/moss/blossom cushion grounded at `center.y`.
    fn add_tuft_puff(&mut self, center: Vec3, radius: f32, height: f32, bot_col: Vec3, top_col: Vec3) {
        const SIDES: usize = 6;
        let mut ring = [Vec3::ZERO; SIDES];
        for (i, pt) in ring.iter_mut().enumerate() {
            let ang = i as f32 * TAU / SIDES as f32;
            let wobble = if i.is_multiple_of(2) { 1.12 } else { 0.86 };
            *pt = center + Vec3::new(ang.cos() * radius * wobble, height * 0.35, ang.sin() * radius * wobble);
        }
        let apex = center + Vec3::new(0.0, height, 0.0);
        let base = center;
        let uv0 = [[0.0, 0.0]; 3];
        for i in 0..SIDES {
            let j = (i + 1) % SIDES;
            self.push_tri([apex, ring[j], ring[i]], [top_col, bot_col, bot_col], uv0);
            self.push_tri([base, ring[i], ring[j]], [bot_col * 0.8, bot_col, bot_col], uv0);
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

/// Sculpt a unique, non-repetitive full-length storybook cottage garden wall run grounded at `y = 0.0`.
/// Alternates big plump rounded river boulders with paired smaller stacked cobbles (no repeating grid
/// rhythm!), backed by warm soft mortar and decorated with tiny tucked moss cushions & cottage flowers.
/// Returns `(stone_masonry_mesh, moss_and_flowers_mesh)`.
pub(crate) fn sculpt_cottage_wall_run(length: f32, along_x: bool, seed: u32) -> (Mesh, Mesh) {
    let mut stone = FarmMesh::default();
    let mut flora = FarmMesh::default();

    let to_world = |along: f32, y: f32, across: f32| -> Vec3 {
        if along_x {
            Vec3::new(along, y, across)
        } else {
            Vec3::new(across, y, along)
        }
    };

    // Soft warm lime-mortar inner spine tucked beneath the cobbles (zero see-through gaps)
    let core_hx = if along_x { (length * 0.50).max(0.05) } else { 0.068 };
    let core_hz = if along_x { 0.068 } else { (length * 0.50).max(0.05) };
    stone.add_beveled_block(
        Vec3::ZERO,
        core_hx,
        core_hz,
        0.205,
        0.82,
        Vec3::new(0.12, 0.10, 0.08),
        Vec3::new(0.29, 0.25, 0.19),
    );

    // Storybook cottage cobble palette: warm limestone, honey sandstone, soft dove grey, pale cream
    let palette = [
        (Vec3::new(0.38, 0.32, 0.26), Vec3::new(1.08, 1.02, 0.94)), // warm cream limestone
        (Vec3::new(0.16, 0.17, 0.21), Vec3::new(0.62, 0.71, 0.84)), // soft dove grey cobble
        (Vec3::new(0.35, 0.19, 0.11), Vec3::new(0.98, 0.70, 0.49)), // honey sandstone
        (Vec3::new(0.21, 0.22, 0.15), Vec3::new(0.70, 0.75, 0.58)), // faint sage-moss stone
    ];

    let moss_lo = srgb(64, 73, 28);
    let moss_hi = srgb(142, 155, 57);
    let flower_cols = [
        srgb(250, 214, 72),  // warm buttercup yellow
        srgb(244, 152, 178), // soft cottage rose pink
        srgb(186, 162, 238), // sweet lavender
        srgb(252, 246, 224), // daisy cream-white
    ];

    // Walk continuously from -length/2 to +length/2 placing organic, non-repeating cobbles!
    let mut cursor = -length * 0.5 + 0.04;
    let end = length * 0.5 - 0.04;
    let mut idx = 0_u32;

    while cursor < end {
        let s = seed.wrapping_mul(41).wrapping_add(idx * 29 + 13);
        let remain = end - cursor;
        // Organic mix: ~40% big plump feature boulder spanning full height, ~60% stacked pair of cozy cobbles!
        let big_boulder = hash_unit(s, 1) < 0.32 && remain > 0.27;
        let span = if big_boulder {
            (0.27 + hash_unit(s, 3) * 0.14).min(remain)
        } else {
            (0.14 + hash_unit(s, 3) * 0.19).min(remain)
        };
        let span = if remain - span < 0.095 { remain } else { span };
        let center_along = cursor + span * 0.5;
        let across_jitter = (hash_unit(s, 5) - 0.5) * 0.032;
        let (bot_c, top_c) = palette[(hash_unit(s, 23) * 3.999) as usize];
        let height = 0.265 + hash_unit(s, 9) * 0.085 + (center_along * 3.2).sin() * 0.018;

        if big_boulder {
            let rx = span * 0.56;
            let rz = 0.125 + hash_unit(s, 7) * 0.025;
            let (hx, hz) = if along_x { (rx, rz) } else { (rz, rx) };
            let h = height;
            let tilt = Quat::from_euler(
                EulerRot::YXZ,
                (hash_unit(s, 11) - 0.5) * 0.14,
                (hash_unit(s, 13) - 0.5) * 0.26,
                (hash_unit(s, 15) - 0.5) * 0.26,
            );
            stone.add_cobble(
                to_world(center_along, 0.0, across_jitter),
                hx,
                hz,
                h,
                tilt,
                bot_c * 0.90,
                top_c * 1.04,
                s,
            );
        } else {
            // Lower plump base cobble
            let rx = span * 0.56;
            let rz = 0.120 + hash_unit(s, 7) * 0.022;
            let (hx, hz) = if along_x { (rx, rz) } else { (rz, rx) };
            let h_low = height * (0.42 + 0.29 * hash_unit(s, 27));
            stone.add_cobble(
                to_world(center_along, 0.0, across_jitter),
                hx,
                hz,
                h_low,
                Quat::from_rotation_y((hash_unit(s, 11) - 0.5) * 0.18),
                bot_c * 0.88,
                top_c * 0.96,
                s,
            );

            // Upper pillowy coping cobble slightly shifted for organic dry-stone silhouette
            let s2 = s.wrapping_add(197);
            let (ubot, utop) = palette[((s2 >> 1) as usize) % palette.len()];
            let top_along = (center_along + (hash_unit(s2, 3) - 0.5) * 0.06)
                .clamp(-length * 0.48, length * 0.48);
            let urx = span * (0.52 + hash_unit(s2, 5) * 0.15);
            let urz = 0.098 + hash_unit(s2, 7) * 0.020;
            let (uhx, uhz) = if along_x { (urx, urz) } else { (urz, urx) };
            let h_top = height - h_low * 0.82;
            stone.add_cobble(
                to_world(top_along, h_low * 0.82, -across_jitter * 0.5),
                uhx,
                uhz,
                h_top,
                Quat::from_euler(
                    EulerRot::YXZ,
                    (hash_unit(s2, 11) - 0.5) * 0.22,
                    (hash_unit(s2, 13) - 0.5) * 0.08,
                    (hash_unit(s2, 15) - 0.5) * 0.08,
                ),
                ubot * 0.96,
                utop * 1.06,
                s2,
            );
        }

        // Occasional charming little base pebble, moss cushion, or cottage wall blossom!
        let deco_roll = hash_unit(s, 47);
        if deco_roll < 0.28 {
            let side = if idx.is_multiple_of(2) { 1.0 } else { -1.0 };
            let moss_pos = to_world(
                center_along + (hash_unit(s, 51) - 0.5) * 0.10,
                0.015,
                side * (0.125 + hash_unit(s, 53) * 0.024),
            );
            flora.add_tuft_puff(moss_pos, 0.055 + hash_unit(s, 55) * 0.024, 0.048, moss_lo, moss_hi);
            // Tiny cottage flower blossom peeking out of the moss tuft!
            if deco_roll < 0.16 {
                let fcol = flower_cols[(idx as usize) % flower_cols.len()];
                flora.add_tuft_puff(
                    moss_pos + Vec3::new(0.012 * side, 0.042, 0.0),
                    0.024,
                    0.024,
                    fcol * 0.85,
                    fcol * 1.10,
                );
            }
        }
        if hash_unit(s, 94) > 0.72 || hash_unit(s.wrapping_add(197), 94) > 0.82 {
            // Soft moss pillow draped over a stone joint on top of the wall
            for k in 0..4 {
                let offset = (hash_unit(s, 59 + k) - 0.5) * span * 0.54;
                let top_moss = to_world(center_along + offset, height - 0.045, (hash_unit(s, 64 + k) - 0.5) * 0.11);
                flora.add_tuft_puff(top_moss, 0.048 + hash_unit(s, 70 + k) * 0.044, 0.06, moss_lo, moss_hi);
            }
        }

        if span == remain { break; }
        cursor += span * 0.94;
        idx += 1;
    }

    (stone.finish(), flora.finish())
}

/// Softly feathered meadow-textured garden lawn mesh for the farmhouse yard so it sits flush
/// over the surrounding soil with zero floating block edges.
pub(crate) fn sculpt_feathered_lawn(w: f32, d: f32, tile: f32) -> Mesh {
    let hx = w * 0.5;
    let hz = d * 0.5;
    let border = 0.42;
    let ix = (hx - border).max(0.2);
    let iz = (hz - border).max(0.2);

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();

    let mut push_quad = |pts: [(f32, f32, f32); 4]| {
        let mut emit = |(x, z, a): (f32, f32, f32)| {
            positions.push([x, 0.0, z]);
            colors.push([1.0, 1.0, 1.0, a]);
            uvs.push([x / tile + 0.5, z / tile + 0.5]);
        };
        for &i in &[0, 2, 1, 0, 3, 2] {
            emit(pts[i]);
        }
    };

    // Inner solid lawn core (alpha = 1.0)
    push_quad([(-ix, -iz, 1.0), (ix, -iz, 1.0), (ix, iz, 1.0), (-ix, iz, 1.0)]);
    // 4 soft feathered perimeter strips fading cleanly to alpha = 0.0 under the cottage stone wall
    push_quad([(-hx, -hz, 0.0), (hx, -hz, 0.0), (ix, -iz, 1.0), (-ix, -iz, 1.0)]);
    push_quad([(-ix, iz, 1.0), (ix, iz, 1.0), (hx, hz, 0.0), (-hx, hz, 0.0)]);
    push_quad([(-hx, -hz, 0.0), (-ix, -iz, 1.0), (-ix, iz, 1.0), (-hx, hz, 0.0)]);
    push_quad([(ix, -iz, 1.0), (hx, -hz, 0.0), (hx, hz, 0.0), (ix, iz, 1.0)]);

    let count = positions.len();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; count])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

pub(crate) fn gables() -> Mesh {
    let mut mesh = FarmMesh::default();
    for z in [-0.43, 0.43] {
        let x = z * 0.85;
        mesh.push_tri(
            [Vec3::new(-x, 0.94, z), Vec3::new(x, 0.94, z), Vec3::new(0.0, 1.11, z)],
            [Vec3::ONE, Vec3::ONE, Vec3::splat(0.58)],
            [[0.0, 0.36], [1.0, 0.36], [0.5, 0.0]],
        );
    }
    mesh.finish()
}

/// Sculpt a multi-course stacked rustic stone corner or entrance gatepost pillar grounded at `y = 0.0`,
/// topped with a proud overhanging beveled capstone slab.
pub(crate) fn sculpt_stone_pillar(seed: u32, is_gatepost: bool) -> Mesh {
    let mut mesh = FarmMesh::default();
    let courses: &[(f32, f32, f32, f32)] = if is_gatepost {
        &[
            (0.00, 0.185, 0.118, 0.04),
            (0.11, 0.168, 0.118, -0.05),
            (0.22, 0.158, 0.112, 0.03),
            (0.32, 0.150, 0.092, -0.02),
        ]
    } else {
        &[
            (0.00, 0.175, 0.108, 0.03),
            (0.10, 0.158, 0.108, -0.04),
            (0.20, 0.148, 0.098, 0.02),
        ]
    };
    let mut top_y = 0.0_f32;
    for (idx, &(y, rad, h, yaw)) in courses.iter().enumerate() {
        let s = seed.wrapping_mul(37) + idx as u32 * 19 + 7;
        let shade = 0.86 + idx as f32 * 0.05;
        mesh.add_fieldstone(
            Vec3::new(0.0, y, 0.0),
            rad,
            rad,
            h,
            Quat::from_rotation_y(yaw),
            Vec3::splat(shade * 0.88),
            Vec3::splat(shade * 1.04),
            s,
        );
        top_y = y + h * 0.94;
    }
    // Proud overhanging beveled capstone slab
    let cap_rad = if is_gatepost { 0.205 } else { 0.190 };
    mesh.add_fieldstone(
        Vec3::new(0.0, top_y, 0.0),
        cap_rad,
        cap_rad,
        0.068,
        Quat::IDENTITY,
        Vec3::new(0.92, 0.90, 0.84),
        Vec3::new(1.12, 1.09, 1.00),
        seed.wrapping_mul(97) + 503,
    );
    mesh.finish()
}

/// Sculpt a cozy wrought-iron farmyard entrance lantern `(iron_frame, warm_glass)` grounded at `y = 0.0`,
/// meant to perch cleanly atop the two front gatepost capstones.
pub(crate) fn sculpt_gate_lantern() -> (Mesh, Mesh) {
    let mut iron = FarmMesh::default();
    let dark_iron = srgb(44, 48, 52);
    let highlight_iron = srgb(76, 82, 88);

    // Base collar & pedestal
    iron.add_beveled_block(Vec3::ZERO, 0.068, 0.068, 0.028, 0.82, dark_iron, highlight_iron);
    iron.add_beveled_block(
        Vec3::new(0.0, 0.026, 0.0),
        0.048,
        0.048,
        0.024,
        0.92,
        dark_iron,
        highlight_iron,
    );
    // 4 slim iron corner struts framing the lantern glass
    for &(sx, sz) in &[(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        iron.add_beveled_block(
            Vec3::new(sx * 0.042, 0.048, sz * 0.042),
            0.0085,
            0.0085,
            0.108,
            1.0,
            dark_iron,
            highlight_iron,
        );
    }
    // Flared little wrought-iron lantern roof hood + finial tip
    iron.add_beveled_block(
        Vec3::new(0.0, 0.154, 0.0),
        0.078,
        0.078,
        0.042,
        0.34,
        dark_iron,
        highlight_iron,
    );
    iron.add_beveled_block(
        Vec3::new(0.0, 0.194, 0.0),
        0.018,
        0.018,
        0.026,
        0.25,
        highlight_iron,
        highlight_iron * 1.15,
    );

    let mut glass = FarmMesh::default();
    let amber_bot = srgb(255, 198, 92);
    let amber_top = srgb(255, 236, 158);
    glass.add_beveled_block(
        Vec3::new(0.0, 0.050, 0.0),
        0.036,
        0.036,
        0.104,
        1.08,
        amber_bot,
        amber_top,
    );

    (iron.finish(), glass.finish())
}

/// Sculpt the miniature farmhouse entrance Bonsai: carved sandstone garden stand,
/// glazed celadon-blue ceramic bonsai pot with corner feet, mossy soil mound with pebbles,
/// exposed flared surface roots (`nebari`), and an artistic gnarled S-curve trunk + 3 limbs.
pub(crate) fn sculpt_bonsai_pot_and_trunk() -> Mesh {
    let mut mesh = FarmMesh::default();

    // 1. Carved low warm sandstone garden pedestal grounded cleanly at y = 0.0
    let stand_bot = srgb(142, 134, 118);
    let stand_top = srgb(184, 174, 152);
    mesh.add_beveled_block(Vec3::ZERO, 0.215, 0.175, 0.042, 0.94, stand_bot, stand_top);
    mesh.add_beveled_block(
        Vec3::new(0.0, 0.040, 0.0),
        0.230,
        0.190,
        0.028,
        0.92,
        stand_bot * 1.06,
        stand_top * 1.05,
    );

    // 2. Four tiny ceramic corner feet lifting the bonsai tray off the stone stand
    let pot_dark = srgb(34, 78, 96);
    let pot_mid = srgb(52, 112, 132);
    let pot_rim = srgb(84, 154, 168);
    for &(fx, fz) in &[
        (-0.125_f32, -0.095_f32),
        (0.125, -0.095),
        (0.125, 0.095),
        (-0.125, 0.095),
    ] {
        mesh.add_beveled_block(
            Vec3::new(fx, 0.066, fz),
            0.024,
            0.022,
            0.026,
            0.90,
            pot_dark * 0.85,
            pot_dark,
        );
    }

    // 3. Flared glazed ceramic bonsai tray pot with classic rolled rim lip
    mesh.add_radial_profile(
        &[
            (0.088, 0.145, 0.115, pot_dark * 0.86),
            (0.118, 0.168, 0.132, pot_dark),
            (0.165, 0.188, 0.148, pot_mid),
            (0.180, 0.200, 0.158, pot_rim),
            (0.192, 0.196, 0.155, pot_rim * 1.08),
            (0.184, 0.174, 0.136, pot_dark * 0.90),
        ],
        12,
        FRAC_PI_8,
    );

    // 4. Rich dark soil bed & soft emerald-moss mound inside the tray
    let soil_col = srgb(76, 54, 38);
    let moss_lo = srgb(64, 114, 48);
    let moss_hi = srgb(98, 148, 62);
    mesh.add_radial_profile(
        &[
            (0.172, 0.172, 0.134, soil_col),
            (0.192, 0.138, 0.106, moss_lo),
            (0.208, 0.072, 0.058, moss_hi),
            (0.214, 0.005, 0.005, moss_hi * 1.05),
        ],
        10,
        0.0,
    );

    // Two tiny decorative Zen garden stones nestled in the bonsai moss
    let pebble_lo = srgb(138, 134, 126);
    let pebble_hi = srgb(186, 182, 172);
    mesh.add_fieldstone(
        Vec3::new(0.095, 0.184, 0.048),
        0.032,
        0.024,
        0.032,
        Quat::from_rotation_y(0.5),
        pebble_lo,
        pebble_hi,
        701,
    );
    mesh.add_fieldstone(
        Vec3::new(-0.098, 0.182, -0.042),
        0.025,
        0.020,
        0.024,
        Quat::from_rotation_y(1.8),
        pebble_lo * 0.94,
        pebble_hi * 0.96,
        709,
    );

    // 5. Exposed flared surface roots (nebari) gripping the mossy soil
    let bark_lo = srgb(96, 68, 46);
    let bark_mid = srgb(122, 88, 58);
    let bark_hi = srgb(138, 102, 70);
    for (i, &(rx, rz)) in [
        (-0.088_f32, 0.048_f32),
        (0.085, 0.036),
        (-0.035, -0.078),
        (0.052, -0.068),
        (0.012, 0.076),
    ]
    .iter()
    .enumerate()
    {
        let root_col = if i.is_multiple_of(2) { bark_lo } else { bark_mid };
        mesh.add_loft(
            &[
                (Vec3::new(0.0, 0.228, 0.0), 0.028, root_col),
                (Vec3::new(rx * 0.55, 0.212, rz * 0.55), 0.019, root_col),
                (Vec3::new(rx, 0.184, rz), 0.008, bark_lo * 0.85),
            ],
            6,
        );
    }

    // 6. Artistic gnarled S-curve miniature bonsai trunk rising from nebari to crown apex
    mesh.add_loft(
        &[
            (Vec3::new(0.000, 0.195, 0.000), 0.048, bark_lo),
            (Vec3::new(-0.032, 0.255, 0.016), 0.038, bark_mid),
            (Vec3::new(-0.064, 0.320, 0.022), 0.032, bark_mid),
            (Vec3::new(-0.014, 0.388, -0.006), 0.027, bark_hi),
            (Vec3::new(0.048, 0.448, -0.018), 0.022, bark_hi),
            (Vec3::new(0.028, 0.515, 0.008), 0.016, bark_hi),
            (Vec3::new(0.010, 0.575, 0.022), 0.010, bark_hi),
        ],
        8,
    );

    // 7. Three graceful horizontal miniature bonsai branches reaching into each sculpted cloud pad
    // Branch 1: sweeping lower-left pad
    mesh.add_loft(
        &[
            (Vec3::new(-0.056, 0.315, 0.020), 0.021, bark_mid),
            (Vec3::new(-0.118, 0.326, 0.032), 0.015, bark_hi),
            (Vec3::new(-0.172, 0.345, 0.042), 0.009, bark_hi),
        ],
        6,
    );
    // Branch 2: sweeping mid-right pad
    mesh.add_loft(
        &[
            (Vec3::new(0.038, 0.432, -0.014), 0.019, bark_mid),
            (Vec3::new(0.104, 0.428, -0.024), 0.013, bark_hi),
            (Vec3::new(0.162, 0.442, -0.030), 0.008, bark_hi),
        ],
        6,
    );
    // Branch 3: upper back-left accent pad
    mesh.add_loft(
        &[
            (Vec3::new(0.018, 0.488, -0.010), 0.015, bark_mid),
            (Vec3::new(-0.034, 0.506, -0.062), 0.011, bark_hi),
            (Vec3::new(-0.074, 0.522, -0.100), 0.007, bark_hi),
        ],
        6,
    );

    mesh.finish()
}

/// Sculpt the 4 manicured Warcraft III bonsai cloud-foliage pads mapped cleanly inside the
/// `Surface::Leaves` tile of `trees.png` (`tile 3`: bottom-left 1/3 x 1/2) so the bonsai
/// shifts naturally with the 4 seasons (Sakura pink in Spring, lush emerald in Summer,
/// Japanese maple ruby in Autumn, snow-frosted in Winter).
pub(crate) fn sculpt_bonsai_foliage() -> Mesh {
    let mut mesh = FarmMesh::default();
    let leaf_base = srgb(98, 142, 62);

    // Map local [0..1, 0..1] safely inside `trees.png` tile (col=0, row=1) = Leaves swatch
    let leaves_uv = |u: f32, v: f32| -> [f32; 2] {
        [
            (1.5 + u.clamp(0.0, 1.0) * 61.0) / 192.0,
            (64.0 + 1.5 + v.clamp(0.0, 1.0) * 61.0) / 128.0,
        ]
    };

    // Sculpt a manicured flat-bottomed, ruffled 10-sided bonsai cloud cushion with baked AO
    let mut add_cloud_pad =
        |center: Vec3, rx: f32, rz: f32, rise: f32, depth: f32, yaw: f32, tint: f32| {
            const SIDES: usize = 10;
            const LAYERS: usize = 5;
            // (y_offset, radial_scale, shade, v)
            let profile: [(f32, f32, f32, f32); LAYERS] = [
                (-depth, 0.00, 0.58, 1.00),
                (-depth * 0.65, 0.78, 0.72, 0.90),
                (0.00, 1.04, 0.98, 0.64),
                (rise * 0.66, 0.74, 1.12, 0.30),
                (rise, 0.00, 1.18, 0.00),
            ];

            let mut grid_pos = Vec::with_capacity(LAYERS * (SIDES + 1));
            let mut grid_col = Vec::with_capacity(LAYERS * (SIDES + 1));
            let mut grid_uv = Vec::with_capacity(LAYERS * (SIDES + 1));

            for (l, &(y_off, r_scale, shade, v)) in profile.iter().enumerate() {
                for s in 0..=SIDES {
                    let sm = s % SIDES;
                    let ang = sm as f32 * TAU / SIDES as f32 + yaw;
                    let is_lobe = sm.is_multiple_of(2);
                    let scallop = if l == 0 || l + 1 == LAYERS {
                        1.0
                    } else if is_lobe {
                        1.10
                    } else {
                        0.84
                    };
                    let ruffle = 1.0 + 0.07 * (ang * 3.0 + yaw).sin();
                    let px = ang.cos() * rx * r_scale * scallop * ruffle;
                    let pz = ang.sin() * rz * r_scale * scallop * ruffle;
                    let py = y_off
                        + if l == 2 {
                            if is_lobe { -0.008 } else { 0.006 }
                        } else {
                            0.0
                        };
                    grid_pos.push(center + Vec3::new(px, py, pz));
                    let lobe_shade = if is_lobe { 1.04 } else { 0.92 };
                    grid_col.push(leaf_base * (tint * shade * lobe_shade));
                    let u = if s.is_multiple_of(2) { 0.15 } else { 0.85 };
                    grid_uv.push(leaves_uv(u, v));
                }
            }

            let stride = SIDES + 1;
            let key = |l: usize, s: usize| -> usize {
                if l == 0 {
                    0
                } else if l + 1 == LAYERS {
                    (LAYERS - 1) * SIDES
                } else {
                    l * SIDES + (s % SIDES)
                }
            };
            let mut norms = vec![Vec3::ZERO; LAYERS * SIDES];
            for l in 0..LAYERS - 1 {
                for s in 0..SIDES {
                    let a = l * stride + s;
                    let b = a + 1;
                    let c = (l + 1) * stride + s;
                    let d = c + 1;
                    let [ia, ib, ic, id] = [
                        key(l, s),
                        key(l, s + 1),
                        key(l + 1, s),
                        key(l + 1, s + 1),
                    ];
                    let n1 = (grid_pos[c] - grid_pos[a]).cross(grid_pos[b] - grid_pos[a]);
                    if n1.length_squared() > 1e-12 {
                        norms[ia] += n1;
                        norms[ic] += n1;
                        norms[ib] += n1;
                    }
                    let n2 = (grid_pos[c] - grid_pos[b]).cross(grid_pos[d] - grid_pos[b]);
                    if n2.length_squared() > 1e-12 {
                        norms[ib] += n2;
                        norms[ic] += n2;
                        norms[id] += n2;
                    }
                }
            }
            for (idx, n) in norms.iter_mut().enumerate() {
                let fallback = if idx == 0 { Vec3::NEG_Y } else { Vec3::Y };
                *n = n.try_normalize().unwrap_or(fallback);
            }
            for l in 0..LAYERS - 1 {
                for s in 0..SIDES {
                    let a = l * stride + s;
                    let b = a + 1;
                    let c = (l + 1) * stride + s;
                    let d = c + 1;
                    let [ia, ib, ic, id] = [
                        key(l, s),
                        key(l, s + 1),
                        key(l + 1, s),
                        key(l + 1, s + 1),
                    ];
                    mesh.push_tri_smooth(
                        [grid_pos[a], grid_pos[c], grid_pos[b]],
                        [norms[ia], norms[ic], norms[ib]],
                        [grid_col[a], grid_col[c], grid_col[b]],
                        [grid_uv[a], grid_uv[c], grid_uv[b]],
                    );
                    mesh.push_tri_smooth(
                        [grid_pos[b], grid_pos[c], grid_pos[d]],
                        [norms[ib], norms[ic], norms[id]],
                        [grid_col[b], grid_col[c], grid_col[d]],
                        [grid_uv[b], grid_uv[c], grid_uv[d]],
                    );
                }
            }
        };

    // 4 classic tiered asymmetric Japanese bonsai foliage cloud pads
    add_cloud_pad(Vec3::new(-0.185, 0.365, 0.046), 0.155, 0.125, 0.072, 0.036, 0.15, 0.94);
    add_cloud_pad(Vec3::new(0.175, 0.460, -0.032), 0.148, 0.120, 0.068, 0.034, FRAC_PI_4, 1.00);
    add_cloud_pad(Vec3::new(-0.082, 0.538, -0.106), 0.125, 0.105, 0.060, 0.030, 1.22, 1.04);
    add_cloud_pad(Vec3::new(0.012, 0.605, 0.024), 0.175, 0.142, 0.086, 0.038, 0.58, 1.12);

    mesh.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    fn assert_valid_grounded_mesh(mesh: &Mesh, label: &str) {
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("{label}: missing positions");
        };
        let Some(VertexAttributeValues::Float32x3(norms)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("{label}: missing normals");
        };
        assert!(!pos.is_empty() && pos.len().is_multiple_of(3));
        assert_eq!(pos.len(), norms.len());
        let min_y = pos.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
        let max_y = pos.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max);
        assert!((-0.015..=0.02).contains(&min_y), "{label}: min_y={min_y}");
        assert!(max_y > 0.15, "{label}: max_y={max_y}");
        assert!(
            norms
                .iter()
                .all(|n| (Vec3::from_array(*n).length() - 1.0).abs() < 1e-3),
            "{label}: non-unit normal"
        );
    }

    #[test]
    fn cottage_walls_pillars_and_feathered_lawn_are_grounded_and_varied() {
        let (wall_n, flora_n) = sculpt_cottage_wall_run(7.56, true, 11);
        let (wall_w, _) = sculpt_cottage_wall_run(7.56, false, 23);
        let (wall_s, _) = sculpt_cottage_wall_run(3.2, true, 37);
        assert_valid_grounded_mesh(&wall_n, "wall_n");
        assert_valid_grounded_mesh(&wall_w, "wall_w");
        assert_valid_grounded_mesh(&wall_s, "wall_s");
        assert!(wall_n.count_vertices() > 2000);
        assert!(flora_n.count_vertices() > 60);

        let lawn = sculpt_feathered_lawn(8.2, 8.2, 11.0);
        assert_eq!(lawn.count_vertices(), 30);

        let corner = sculpt_stone_pillar(1, false);
        let gate = sculpt_stone_pillar(5, true);
        assert_valid_grounded_mesh(&corner, "corner_pillar");
        assert_valid_grounded_mesh(&gate, "gate_pillar");

        let (iron, glass) = sculpt_gate_lantern();
        assert_valid_grounded_mesh(&iron, "lantern_iron");
        assert!(glass.count_vertices() >= 30);
    }

    #[test]
    fn entrance_bonsai_pot_trunk_and_seasonal_foliage_are_valid() {
        let pot_trunk = sculpt_bonsai_pot_and_trunk();
        assert_valid_grounded_mesh(&pot_trunk, "bonsai_pot_trunk");

        let foliage = sculpt_bonsai_foliage();
        let Some(VertexAttributeValues::Float32x3(pos)) =
            foliage.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing bonsai foliage positions");
        };
        let Some(VertexAttributeValues::Float32x2(uvs)) = foliage.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("missing bonsai foliage uvs");
        };
        assert!(pos.len() >= 400);
        assert!(pos.iter().all(|p| p[1] > 0.25 && p[1] < 0.80));
        // Every foliage triangle must stay strictly inside the Leaves swatch (col=0, row=1) of trees.png
        assert!(uvs.iter().all(|&[u, v]| {
            (u * 3.0).floor() as u32 == 0 && (v * 2.0).floor() as u32 == 1
        }));
    }
}
