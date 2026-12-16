use crate::{
    IsoCamera, SimWorld,
    details::{cell_hash, near_water},
    ground::MEADOW_Y,
    seasons::SeasonBlend,
};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::PrimitiveTopology;
use sf3k_sim::{CellCoord, CellObject, Season, TerrainKind, WorldGrid};
use std::collections::BTreeSet;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const DAFFODIL_CAP: usize = 260;
const MUSHROOM_CAP: usize = 110;
const GNOME_CAP: usize = 22;
const FALLING_LEAF_COUNT: usize = 48;
const SNOWFLAKE_COUNT: usize = 96;
const SPRING_PETAL_COUNT: usize = 32;
const SLEIGH_SPARKLE_COUNT: usize = 18;
const PARTICLE_HALF_SPAN: f32 = 19.0;

#[derive(Component)]
pub(crate) struct SpringBloom {
    cell: CellCoord,
    base_scale: f32,
    base_rotation: Quat,
    world_pos: Vec2,
    phase: f32,
}

#[derive(Component)]
pub(crate) struct AutumnProp {
    cell: CellCoord,
    allow_bare_soil: bool,
    base_scale: f32,
    base_rotation: Quat,
    phase: f32,
}

#[derive(Component)]
pub(crate) struct SantaSleigh {
    center: Vec2,
    radii: Vec2,
    speed: f32,
}

#[derive(Component)]
pub(crate) struct ReindeerBody {
    base_offset: Vec3,
    phase: f32,
}

#[derive(Component)]
pub(crate) struct ReindeerLeg {
    side_sign: f32,
    is_hind: bool,
    phase: f32,
}

#[derive(Component)]
pub(crate) struct SleighSparkle {
    side: f32,
    phase: f32,
    drift: Vec3,
    base_scale: f32,
}

#[derive(Clone, Copy)]
struct ParticleMotion {
    anchor: Vec2,
    y: f32,
    fall_speed: f32,
    drift: Vec2,
    base_scale: f32,
    phase: f32,
}

#[derive(Component)]
pub(crate) struct FallingLeaf(ParticleMotion);

#[derive(Component)]
pub(crate) struct Snowflake(ParticleMotion);

#[derive(Component)]
pub(crate) struct SpringPetal(ParticleMotion);

type SpringBloomQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static SpringBloom,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    Without<AutumnProp>,
>;

type AutumnPropQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static AutumnProp,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    Without<SpringBloom>,
>;

type LeafQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut FallingLeaf,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (Without<Snowflake>, Without<SpringPetal>),
>;

type SnowQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Snowflake,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (Without<FallingLeaf>, Without<SpringPetal>),
>;

type PetalQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut SpringPetal,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (Without<FallingLeaf>, Without<Snowflake>),
>;

type SleighQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static SantaSleigh,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (Without<ReindeerBody>, Without<ReindeerLeg>, Without<SleighSparkle>),
>;

type ReindeerBodyQuery<'w, 's> = Query<
    'w,
    's,
    (&'static ReindeerBody, &'static mut Transform),
    (Without<SantaSleigh>, Without<ReindeerLeg>, Without<SleighSparkle>),
>;

type ReindeerLegQuery<'w, 's> = Query<
    'w,
    's,
    (&'static ReindeerLeg, &'static mut Transform),
    (Without<SantaSleigh>, Without<ReindeerBody>, Without<SleighSparkle>),
>;

type SparkleQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static SleighSparkle,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (Without<SantaSleigh>, Without<ReindeerBody>, Without<ReindeerLeg>),
>;

type SculptVert = (Vec3, Vec3, Vec3, [f32; 2]);

fn srgb(r: u8, g: u8, b: u8) -> Vec3 {
    let linear = Color::srgb_u8(r, g, b).to_linear();
    Vec3::new(linear.red, linear.green, linear.blue)
}

fn smoothstep(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn wrap_around(pos: f32, center: f32, half_span: f32) -> f32 {
    let span = half_span * 2.0;
    let origin = center - half_span;
    origin + (pos - origin).rem_euclid(span)
}

fn unit_hash(index: usize, salt: u32) -> f32 {
    let mut x = (index as u32).wrapping_mul(0x9e37_79b9) ^ salt.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    (x & 0x00ff_ffff) as f32 / 16_777_215.0
}

#[derive(Clone, Copy)]
struct Ring {
    center: Vec3,
    rx: f32,
    ry: f32,
    belly_scale: f32,
    top_color: Vec3,
    bottom_color: Vec3,
}

impl Ring {
    fn new(center: Vec3, rx: f32, ry: f32, top_color: Vec3, bottom_color: Vec3) -> Self {
        Self {
            center,
            rx,
            ry,
            belly_scale: 1.0,
            top_color,
            bottom_color,
        }
    }

    fn with_belly(mut self, belly_scale: f32) -> Self {
        self.belly_scale = belly_scale;
        self
    }
}

fn frame_from_tangent(tangent: Vec3, hint_up: Vec3) -> (Vec3, Vec3) {
    let up_ref = if tangent.dot(hint_up).abs() > 0.96 {
        if tangent.z.abs() > 0.9 {
            Vec3::Y
        } else {
            Vec3::Z
        }
    } else {
        hint_up
    };
    let right = up_ref.cross(tangent).normalize();
    let up = tangent.cross(right).normalize();
    (right, up)
}

#[derive(Default)]
struct SculptMesh {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    uvs: Vec<[f32; 2]>,
}

impl SculptMesh {
    fn push_tri(&mut self, p: [Vec3; 3], n: [Vec3; 3], c: [Vec3; 3], uv: [[f32; 2]; 3]) {
        let face_n = (p[1] - p[0]).cross(p[2] - p[0]);
        if face_n.length_squared() < 1e-12 {
            return;
        }
        let fallback_n = face_n.normalize();
        for i in 0..3 {
            let norm = n[i].try_normalize().unwrap_or(fallback_n);
            self.positions.push(p[i].to_array());
            self.normals.push(norm.to_array());
            self.colors.push(c[i].extend(1.0).to_array());
            self.uvs.push(uv[i]);
        }
    }

    fn add_loft(&mut self, rings: &[Ring], sides: usize, hint_up: Vec3, uv_scale: Vec2) {
        self.add_loft_opts(rings, sides, hint_up, uv_scale, (true, true));
    }

    fn add_loft_opts(
        &mut self,
        rings: &[Ring],
        sides: usize,
        hint_up: Vec3,
        uv_scale: Vec2,
        caps: (bool, bool),
    ) {
        assert!(rings.len() >= 2 && sides >= 3);
        let ring_count = rings.len();
        let mut verts: Vec<Vec<SculptVert>> = Vec::with_capacity(ring_count);
        let mut arc = 0.0_f32;

        for (r_idx, ring) in rings.iter().enumerate() {
            if r_idx > 0 {
                arc += ring.center.distance(rings[r_idx - 1].center);
            }
            let tangent = if r_idx == 0 {
                (rings[1].center - ring.center)
                    .try_normalize()
                    .unwrap_or(Vec3::Y)
            } else if r_idx + 1 == ring_count {
                (ring.center - rings[r_idx - 1].center)
                    .try_normalize()
                    .unwrap_or(Vec3::Y)
            } else {
                (rings[r_idx + 1].center - rings[r_idx - 1].center)
                    .try_normalize()
                    .unwrap_or(Vec3::Y)
            };
            let (right, up) = frame_from_tangent(tangent, hint_up);
            let mut row = Vec::with_capacity(sides + 1);
            for s in 0..=sides {
                let angle = (s % sides) as f32 * TAU / sides as f32;
                let ca = angle.cos();
                let sa = angle.sin();
                let ry = if sa < 0.0 {
                    ring.ry * ring.belly_scale
                } else {
                    ring.ry
                };
                let offset = right * (ca * ring.rx) + up * (sa * ry);
                let pos = ring.center + offset;
                let normal = (right * (ca / ring.rx.max(1e-4)) + up * (sa / ry.max(1e-4)))
                    .try_normalize()
                    .unwrap_or(up);
                let t = (sa * 0.5 + 0.5).clamp(0.0, 1.0);
                let color = ring.bottom_color.lerp(ring.top_color, t);
                let uv = [s as f32 / sides as f32 * uv_scale.x, arc * uv_scale.y];
                row.push((pos, normal, color, uv));
            }
            verts.push(row);
        }

        for r in 0..ring_count - 1 {
            for s in 0..sides {
                let a = verts[r][s];
                let b = verts[r][s + 1];
                let c = verts[r + 1][s];
                let d = verts[r + 1][s + 1];
                self.push_tri(
                    [a.0, b.0, c.0],
                    [a.1, b.1, c.1],
                    [a.2, b.2, c.2],
                    [a.3, b.3, c.3],
                );
                self.push_tri(
                    [b.0, d.0, c.0],
                    [b.1, d.1, c.1],
                    [b.2, d.2, c.2],
                    [b.3, d.3, c.3],
                );
            }
        }

        if caps.0 {
            let back_t = (rings[1].center - rings[0].center)
                .try_normalize()
                .unwrap_or(Vec3::Y);
            let back_c = rings[0].bottom_color.lerp(rings[0].top_color, 0.5);
            for s in 0..sides {
                let a = verts[0][s];
                let b = verts[0][s + 1];
                self.push_tri(
                    [rings[0].center, b.0, a.0],
                    [-back_t, b.1, a.1],
                    [back_c, b.2, a.2],
                    [[0.5, 0.0], b.3, a.3],
                );
            }
        }

        if caps.1 {
            let last = ring_count - 1;
            let front_t = (rings[last].center - rings[last - 1].center)
                .try_normalize()
                .unwrap_or(Vec3::Y);
            let front_c = rings[last].bottom_color.lerp(rings[last].top_color, 0.5);
            for s in 0..sides {
                let a = verts[last][s];
                let b = verts[last][s + 1];
                self.push_tri(
                    [rings[last].center, a.0, b.0],
                    [front_t, a.1, b.1],
                    [front_c, a.2, b.2],
                    [[0.5, 1.0], a.3, b.3],
                );
            }
        }
    }

    fn add_ellipsoid(
        &mut self,
        center: Vec3,
        radii: Vec3,
        rotation: Quat,
        segs: (usize, usize),
        colors: [Vec3; 2],
    ) {
        let (segs_u, segs_v) = segs;
        let [top_color, bottom_color] = colors;
        let point = |iu: usize, iv: usize| {
            let u = iu as f32 / segs_u as f32;
            let v = iv as f32 / segs_v as f32;
            let theta = u * TAU;
            let phi = (v - 0.5) * PI;
            let local_dir = Vec3::new(phi.cos() * theta.cos(), phi.sin(), phi.cos() * theta.sin());
            let local_pos = local_dir * radii;
            let local_norm = Vec3::new(
                local_dir.x / radii.x.max(1e-4),
                local_dir.y / radii.y.max(1e-4),
                local_dir.z / radii.z.max(1e-4),
            )
            .normalize();
            let pos = center + rotation * local_pos;
            let norm = (rotation * local_norm).normalize();
            let col = bottom_color.lerp(top_color, v);
            (pos, norm, col, [u, v])
        };

        for iv in 0..segs_v {
            for iu in 0..segs_u {
                let a = point(iu, iv);
                let b = point(iu + 1, iv);
                let c = point(iu, iv + 1);
                let d = point(iu + 1, iv + 1);
                if iv > 0 {
                    self.push_tri(
                        [a.0, c.0, b.0],
                        [a.1, c.1, b.1],
                        [a.2, c.2, b.2],
                        [a.3, c.3, b.3],
                    );
                }
                if iv + 1 < segs_v {
                    self.push_tri(
                        [b.0, c.0, d.0],
                        [b.1, c.1, d.1],
                        [b.2, c.2, d.2],
                        [b.3, c.3, d.3],
                    );
                }
            }
        }
    }

    fn add_cupped_ear(
        &mut self,
        root: Vec3,
        side: f32,
        scale: f32,
        outer_color: Vec3,
        inner_color: Vec3,
    ) {
        let rot = Quat::from_euler(EulerRot::YXZ, side * 0.42, -0.36, -side * 0.62);
        let len = 0.145 * scale;
        let width = 0.056 * scale;
        let depth = 0.022 * scale;
        let rings = [
            (0.00, 0.42, 0.72),
            (0.28, 0.96, 1.00),
            (0.62, 1.00, 0.88),
            (0.86, 0.60, 0.62),
            (1.00, 0.14, 0.25),
        ];
        let profile = |t: f32, w_s: f32, d_s: f32| -> [SculptVert; 7] {
            let y = t * len;
            let hw = width * w_s;
            let hd = depth * d_s;
            let pts_local = [
                (Vec3::new(-hw, y, 0.0), Vec3::new(-0.9, 0.1, -0.3), outer_color),
                (
                    Vec3::new(-hw * 0.52, y, -hd),
                    Vec3::new(-0.4, 0.1, -0.9),
                    outer_color,
                ),
                (
                    Vec3::new(hw * 0.52, y, -hd),
                    Vec3::new(0.4, 0.1, -0.9),
                    outer_color,
                ),
                (Vec3::new(hw, y, 0.0), Vec3::new(0.9, 0.1, -0.3), outer_color),
                (
                    Vec3::new(hw * 0.50, y, hd * 0.35),
                    Vec3::new(0.35, 0.1, 0.92),
                    inner_color,
                ),
                (
                    Vec3::new(-hw * 0.50, y, hd * 0.35),
                    Vec3::new(-0.35, 0.1, 0.92),
                    inner_color,
                ),
                (Vec3::new(-hw, y, 0.0), Vec3::new(-0.9, 0.1, -0.3), outer_color),
            ];
            std::array::from_fn(|i| {
                let (lp, ln, col) = pts_local[i];
                let pos = root + rot * lp;
                let norm = (rot * ln).normalize();
                (pos, norm, col, [i as f32 / 6.0, t])
            })
        };

        let slices: Vec<_> = rings.iter().map(|&(t, ws, ds)| profile(t, ws, ds)).collect();
        for r in 0..slices.len() - 1 {
            for s in 0..6 {
                let a = slices[r][s];
                let b = slices[r][s + 1];
                let c = slices[r + 1][s];
                let d = slices[r + 1][s + 1];
                self.push_tri(
                    [a.0, c.0, b.0],
                    [a.1, c.1, b.1],
                    [a.2, c.2, b.2],
                    [a.3, c.3, b.3],
                );
                self.push_tri(
                    [b.0, c.0, d.0],
                    [b.1, c.1, d.1],
                    [b.2, c.2, d.2],
                    [b.3, c.3, d.3],
                );
            }
        }
    }

    fn add_antler_branch(&mut self, points: &[(Vec3, f32)], base_col: Vec3, tip_col: Vec3) {
        let n = points.len();
        let rings: Vec<Ring> = points
            .iter()
            .enumerate()
            .map(|(i, &(center, radius))| {
                let t = i as f32 / (n - 1).max(1) as f32;
                let col = base_col.lerp(tip_col, t);
                Ring::new(center, radius, radius, col * 1.06, col * 0.90)
            })
            .collect();
        self.add_loft(&rings, 6, Vec3::Z, Vec2::new(1.0, 2.0));
    }

    /// Add a sculpted double-faced curved leaf/petal blade along a 4-station spine.
    fn add_curved_ribbon(
        &mut self,
        spine: &[(Vec3, f32, f32)],
        side: Vec3,
        up_hint: Vec3,
        colors: [Vec3; 3],
    ) {
        assert!(spine.len() >= 3);
        let [root_col, mid_col, tip_col] = colors;
        let last = spine.len() - 1;
        let init_fwd = (spine[1].0 - spine[0].0).try_normalize().unwrap_or(Vec3::Y);
        let side = if side.cross(init_fwd).dot(up_hint) < 0.0 {
            -side
        } else {
            side
        };
        let rows: Vec<_> = spine
            .iter()
            .enumerate()
            .map(|(i, &(center, half_w, crease))| {
                let t = i as f32 / last as f32;
                let col = if t < 0.5 {
                    root_col.lerp(mid_col, t * 2.0)
                } else {
                    mid_col.lerp(tip_col, (t - 0.5) * 2.0)
                };
                let fwd = if i == 0 {
                    init_fwd
                } else if i == last {
                    (center - spine[i - 1].0)
                        .try_normalize()
                        .unwrap_or(Vec3::Y)
                } else {
                    (spine[i + 1].0 - spine[i - 1].0)
                        .try_normalize()
                        .unwrap_or(Vec3::Y)
                };
                let n = side.cross(fwd).try_normalize().unwrap_or(up_hint);
                let n = if n.dot(up_hint) < 0.0 { -n } else { n };
                let left = center - side * half_w + n * crease;
                let mid = center;
                let right = center + side * half_w + n * crease;
                let nl = (n - side * 0.25).normalize();
                let nr = (n + side * 0.25).normalize();
                (
                    (left, nl, col, [0.0, t]),
                    (mid, n, col * 1.03, [0.5, t]),
                    (right, nr, col, [1.0, t]),
                )
            })
            .collect();

        for i in 0..last {
            let (l0, m0, r0) = rows[i];
            let (l1, m1, r1) = rows[i + 1];
            // Upper sunlit face
            self.push_tri(
                [l0.0, m0.0, l1.0],
                [l0.1, m0.1, l1.1],
                [l0.2, m0.2, l1.2],
                [l0.3, m0.3, l1.3],
            );
            self.push_tri(
                [m0.0, m1.0, l1.0],
                [m0.1, m1.1, l1.1],
                [m0.2, m1.2, l1.2],
                [m0.3, m1.3, l1.3],
            );
            self.push_tri(
                [m0.0, r0.0, m1.0],
                [m0.1, r0.1, m1.1],
                [m0.2, r0.2, m1.2],
                [m0.3, r0.3, m1.3],
            );
            self.push_tri(
                [r0.0, r1.0, m1.0],
                [r0.1, r1.1, m1.1],
                [r0.2, r1.2, m1.2],
                [r0.3, r1.3, m1.3],
            );
            // Underside shaded face (ensures solid volume from below)
            let dark = 0.84;
            self.push_tri(
                [l0.0, l1.0, m0.0],
                [-l0.1, -l1.1, -m0.1],
                [l0.2 * dark, l1.2 * dark, m0.2 * dark],
                [l0.3, l1.3, m0.3],
            );
            self.push_tri(
                [m0.0, l1.0, m1.0],
                [-m0.1, -l1.1, -m1.1],
                [m0.2 * dark, l1.2 * dark, m1.2 * dark],
                [m0.3, l1.3, m1.3],
            );
            self.push_tri(
                [m0.0, m1.0, r0.0],
                [-m0.1, -m1.1, -r0.1],
                [m0.2 * dark, m1.2 * dark, r0.2 * dark],
                [m0.3, m1.3, r0.3],
            );
            self.push_tri(
                [r0.0, m1.0, r1.0],
                [-r0.1, -m1.1, -r1.1],
                [r0.2 * dark, m1.2 * dark, r1.2 * dark],
                [r0.3, m1.3, r1.3],
            );
        }
    }

    /// Add a sculpted chamfered gift parcel with crossing satin ribbons and top bow.
    fn add_beveled_parcel(
        &mut self,
        center: Vec3,
        half_extents: Vec3,
        rotation: Quat,
        wrap_col: Vec3,
        ribbon_col: Vec3,
    ) {
        let base_r = half_extents;
        let local_rings = [
            Ring::new(
                Vec3::new(0.0, -base_r.y * 0.85, 0.0),
                base_r.x * 0.86,
                base_r.z * 0.86,
                wrap_col * 0.86,
                wrap_col * 0.76,
            ),
            Ring::new(
                Vec3::new(0.0, -base_r.y * 0.55, 0.0),
                base_r.x,
                base_r.z,
                wrap_col * 0.96,
                wrap_col * 0.82,
            ),
            Ring::new(
                Vec3::new(0.0, base_r.y * 0.55, 0.0),
                base_r.x,
                base_r.z,
                wrap_col * 1.04,
                wrap_col * 0.92,
            ),
            Ring::new(
                Vec3::new(0.0, base_r.y * 0.85, 0.0),
                base_r.x * 0.86,
                base_r.z * 0.86,
                wrap_col * 1.10,
                wrap_col * 0.96,
            ),
        ];
        let mut local = SculptMesh::default();
        local.add_loft(&local_rings, 8, Vec3::Z, Vec2::ONE);
        for (i, pos) in local.positions.iter().enumerate() {
            let rotated = center + rotation * Vec3::from_array(*pos);
            let n = (rotation * Vec3::from_array(local.normals[i])).normalize();
            self.positions.push(rotated.to_array());
            self.normals.push(n.to_array());
            self.colors.push(local.colors[i]);
            self.uvs.push(local.uvs[i]);
        }

        // Crossed satin ribbon bands & bow loops on top
        for axis_rot in [Quat::IDENTITY, Quat::from_rotation_y(FRAC_PI_2)] {
            let r_rot = rotation * axis_rot;
            let band_rings = [
                Ring::new(
                    center + r_rot * Vec3::new(0.0, -base_r.y * 0.92, 0.0),
                    base_r.x * 0.24,
                    base_r.z * 1.03,
                    ribbon_col * 0.90,
                    ribbon_col * 0.85,
                ),
                Ring::new(
                    center + r_rot * Vec3::new(0.0, base_r.y * 0.92, 0.0),
                    base_r.x * 0.24,
                    base_r.z * 1.03,
                    ribbon_col * 1.12,
                    ribbon_col * 0.98,
                ),
            ];
            self.add_loft(&band_rings, 6, r_rot * Vec3::Z, Vec2::ONE);
        }
        for i in 0..4 {
            let ang = i as f32 * FRAC_PI_2 + 0.35;
            let loop_pos = center
                + rotation * Vec3::new(ang.cos() * 0.022, base_r.y * 1.02, ang.sin() * 0.022);
            self.add_ellipsoid(
                loop_pos,
                Vec3::new(0.022, 0.013, 0.014),
                rotation * Quat::from_rotation_y(-ang),
                (6, 4),
                [ribbon_col * 1.14, ribbon_col * 0.92],
            );
        }
    }

    fn shift_min_y_to_zero(&mut self) {
        let min_y = self
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::INFINITY, f32::min);
        if min_y.is_finite() && min_y < 0.0 {
            let lift = -min_y;
            for p in &mut self.positions {
                p[1] += lift;
            }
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

/// Add a sculpted 3D ruffled daffodil corona (trumpet cup) protruding along `fwd`.
fn add_daffodil_corona(mesh: &mut SculptMesh, origin: Vec3, fwd: Vec3, scale: f32) {
    let f_right = Vec3::Y.cross(fwd).try_normalize().unwrap_or(Vec3::X);
    let f_up = fwd.cross(f_right).normalize();

    let rim_col = srgb(246, 170, 28);
    let throat_col = srgb(232, 134, 18);
    let deep_col = srgb(198, 92, 10);
    let stamen_col = srgb(254, 232, 114);

    // Stations along cup profile: (axial_dist, radius, ruffle_amp, color, normal_axial_bias)
    let stations = [
        (0.000 * scale, 0.017 * scale, 0.02, throat_col, -0.35),
        (0.020 * scale, 0.021 * scale, 0.05, throat_col, -0.15),
        (0.044 * scale, 0.027 * scale, 0.10, rim_col * 0.96, 0.15),
        (0.058 * scale, 0.036 * scale, 0.15, rim_col * 1.06, 0.45),
        (0.062 * scale, 0.033 * scale, 0.14, rim_col * 1.02, 0.95),
        (0.048 * scale, 0.025 * scale, 0.08, throat_col * 1.04, -0.35),
        (0.014 * scale, 0.012 * scale, 0.02, deep_col, 0.85),
    ];
    const SEGMENTS: usize = 12;
    let rows: Vec<Vec<SculptVert>> = stations
        .iter()
        .enumerate()
        .map(|(r_idx, &(dist, rad, ruffle, col, n_bias))| {
            let v = r_idx as f32 / (stations.len() - 1) as f32;
            (0..=SEGMENTS)
                .map(|s| {
                    let ang = (s % SEGMENTS) as f32 * TAU / SEGMENTS as f32;
                    let radial = f_right * ang.cos() + f_up * ang.sin();
                    let wave = 1.0 + ruffle * (ang * 6.0).cos();
                    let pos = origin + fwd * dist + radial * (rad * wave);
                    let radial_sign = if r_idx >= 5 { -1.0 } else { 1.0 };
                    let norm = (radial * radial_sign + fwd * n_bias).normalize();
                    (pos, norm, col, [s as f32 / SEGMENTS as f32, v])
                })
                .collect()
        })
        .collect();

    for r in 0..rows.len() - 1 {
        for s in 0..SEGMENTS {
            let a = rows[r][s];
            let b = rows[r][s + 1];
            let c = rows[r + 1][s];
            let d = rows[r + 1][s + 1];
            mesh.push_tri(
                [a.0, b.0, c.0],
                [a.1, b.1, c.1],
                [a.2, b.2, c.2],
                [a.3, b.3, c.3],
            );
            mesh.push_tri(
                [b.0, d.0, c.0],
                [b.1, d.1, c.1],
                [b.2, d.2, c.2],
                [b.3, d.3, c.3],
            );
        }
    }

    // Little sunny pollen stamen cluster tucked inside the trumpet throat
    mesh.add_ellipsoid(
        origin + fwd * (0.022 * scale),
        Vec3::splat(0.0085 * scale),
        Quat::IDENTITY,
        (6, 4),
        [stamen_col, throat_col],
    );
}

/// Add one complete Yellow Daffodil flower head (6 outer pointed petals + 3D trumpet corona).
fn add_daffodil_flower(mesh: &mut SculptMesh, head_origin: Vec3, fwd: Vec3, twist: f32, scale: f32) {
    let f_right = Vec3::Y.cross(fwd).try_normalize().unwrap_or(Vec3::X);
    let f_up = fwd.cross(f_right).normalize();

    let petal_base = srgb(246, 206, 42);
    let petal_mid = srgb(252, 224, 58);
    let petal_tip = srgb(255, 240, 108);
    let calyx_col = srgb(106, 144, 58);

    // Subtle green/papery calyx bulge joining curved stem to flower back
    mesh.add_ellipsoid(
        head_origin - fwd * (0.012 * scale),
        Vec3::new(0.015, 0.015, 0.020) * scale,
        Quat::from_rotation_arc(Vec3::Z, fwd),
        (6, 4),
        [calyx_col * 1.06, calyx_col * 0.84],
    );

    // 6 pointed bright sunny-yellow perianth petals in 2 alternating whorls of 3
    for p in 0_usize..6 {
        let ang = twist + p as f32 * TAU / 6.0;
        let radial = f_right * ang.cos() + f_up * ang.sin();
        let side = fwd.cross(radial).normalize();
        let whorl_z = if p.is_multiple_of(2) { 0.003 } else { -0.002 } * scale;
        let len = (0.078 + (p % 2) as f32 * 0.005) * scale;
        let p0 = head_origin + radial * (0.009 * scale) + fwd * whorl_z;
        let p1 = head_origin + radial * (len * 0.38) + fwd * (whorl_z + 0.004 * scale);
        let p2 = head_origin + radial * (len * 0.72) + fwd * (whorl_z + 0.002 * scale);
        let p3 = head_origin + radial * len + fwd * (whorl_z - 0.005 * scale);
        mesh.add_curved_ribbon(
            &[
                (p0, 0.010 * scale, -0.002 * scale),
                (p1, 0.025 * scale, -0.004 * scale),
                (p2, 0.020 * scale, -0.003 * scale),
                (p3, 0.003 * scale, 0.0),
            ],
            side,
            fwd,
            [petal_base, petal_mid, petal_tip],
        );
    }

    add_daffodil_corona(
        mesh,
        head_origin + fwd * (0.004 * scale),
        fwd,
        scale,
    );
}

/// Build a sculpted 3D Yellow Daffodil cluster grounded cleanly at `y = 0.0`.
pub(crate) fn daffodil_cluster_mesh() -> Mesh {
    let mut mesh = SculptMesh::default();
    let leaf_root = srgb(44, 96, 38);
    let leaf_mid = srgb(68, 134, 50);
    let leaf_tip = srgb(98, 162, 66);
    let stem_dark = srgb(56, 114, 46);
    let stem_light = srgb(84, 150, 58);

    // 4 arching strap-shaped dark green leaves emerging cleanly from y = 0.0
    for &(bx, bz, yaw, height, lean, width) in &[
        (0.02, 0.01, 0.25_f32, 0.195_f32, 0.11_f32, 0.022_f32),
        (-0.02, 0.02, 1.85, 0.175, 0.10, 0.020),
        (-0.02, -0.02, 3.45, 0.205, 0.12, 0.022),
        (0.01, -0.02, 5.05, 0.165, 0.10, 0.019),
    ] {
        let dir = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        let side = Vec3::new(-dir.z, 0.0, dir.x);
        let p0 = Vec3::new(bx, 0.0, bz);
        let p1 = p0 + dir * (lean * 0.20) + Vec3::Y * (height * 0.45);
        let p2 = p0 + dir * (lean * 0.62) + Vec3::Y * (height * 0.86);
        let p3 = p0 + dir * lean + Vec3::Y * (height * 0.94);
        mesh.add_curved_ribbon(
            &[
                (p0, width, 0.0),
                (p1, width * 0.92, -0.004),
                (p2, width * 0.60, -0.003),
                (p3, width * 0.10, 0.0),
            ],
            side,
            Vec3::Y,
            [leaf_root, leaf_mid, leaf_tip],
        );
    }

    // 3 slender curved stems of varied heights (0.22..0.34), each crowned with a yellow daffodil
    for &(bx, bz, yaw, height, lean, flower_scale) in &[
        (0.00, 0.00, 0.62_f32, 0.330_f32, 0.068_f32, 1.05_f32),
        (-0.03, 0.02, 2.68, 0.272, 0.075, 0.94),
        (0.03, -0.02, 4.72, 0.228, 0.062, 0.86),
    ] {
        let dir = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        let base = Vec3::new(bx, 0.0, bz);
        let r0 = Ring::new(base, 0.011, 0.011, stem_dark, stem_dark * 0.92);
        let r1 = Ring::new(
            base + Vec3::Y * (height * 0.22),
            0.0095,
            0.0095,
            stem_dark,
            stem_dark,
        );
        let r2 = Ring::new(
            base + dir * (lean * 0.40) + Vec3::Y * (height * 0.62),
            0.0082,
            0.0082,
            stem_light,
            stem_dark,
        );
        let top = base + dir * lean + Vec3::Y * height;
        let r3 = Ring::new(top, 0.0072, 0.0072, stem_light * 1.04, stem_light);
        mesh.add_loft(&[r0, r1, r2, r3], 6, Vec3::Z, Vec2::ONE);

        let bloom_fwd = (dir * 0.66 + Vec3::Y * 0.75).normalize();
        add_daffodil_flower(&mut mesh, top, bloom_fwd, yaw * 0.7, flower_scale);
    }

    mesh.shift_min_y_to_zero();
    mesh.finish()
}

struct MushroomSpec {
    base: Vec3,
    lean_yaw: f32,
    lean_dist: f32,
    height: f32,
    stalk_radius: f32,
    cap_radius: f32,
    cap_height: f32,
    top_col: Vec3,
    edge_col: Vec3,
    spotted: bool,
}

fn add_mushroom(mesh: &mut SculptMesh, spec: &MushroomSpec) {
    let stalk_base = srgb(218, 198, 166);
    let stalk_top = srgb(242, 232, 208);
    let gill_col = srgb(232, 214, 182);
    let spot_col = srgb(248, 240, 222);

    let dir = Vec3::new(spec.lean_yaw.cos(), 0.0, spec.lean_yaw.sin());
    let neck = spec.base + dir * spec.lean_dist + Vec3::Y * spec.height;
    let r0 = Ring::new(
        spec.base,
        spec.stalk_radius * 1.28,
        spec.stalk_radius * 1.28,
        stalk_base,
        stalk_base * 0.92,
    );
    let r1 = Ring::new(
        spec.base + Vec3::Y * (spec.height * 0.20),
        spec.stalk_radius * 1.04,
        spec.stalk_radius * 1.04,
        stalk_base * 1.04,
        stalk_base,
    );
    let r2 = Ring::new(
        spec.base + dir * (spec.lean_dist * 0.55) + Vec3::Y * (spec.height * 0.62),
        spec.stalk_radius * 0.90,
        spec.stalk_radius * 0.90,
        stalk_top,
        stalk_base,
    );
    let r3 = Ring::new(
        neck,
        spec.stalk_radius * 0.85,
        spec.stalk_radius * 0.85,
        stalk_top * 1.04,
        stalk_top * 0.94,
    );
    mesh.add_loft(&[r0, r1, r2, r3], 8, Vec3::Z, Vec2::ONE);

    // Subtle delicate collar ring beneath cap on tall toadstools
    if spec.spotted {
        mesh.add_ellipsoid(
            spec.base + dir * (spec.lean_dist * 0.68) + Vec3::Y * (spec.height * 0.70),
            Vec3::new(spec.stalk_radius * 1.48, spec.stalk_radius * 0.42, spec.stalk_radius * 1.48),
            Quat::IDENTITY,
            (8, 4),
            [stalk_top, stalk_base],
        );
    }

    // Sculpted dome cap with underside gills + rolled rim + plump dome crown
    let cap_axis = (Vec3::Y + dir * (spec.lean_dist * 1.2)).normalize();
    let tilt_rot = Quat::from_rotation_arc(Vec3::Y, cap_axis);
    let cap_rings = [
        // Inner gill recess joining stalk neck
        Ring::new(
            neck + tilt_rot * Vec3::new(0.0, -0.004, 0.0),
            spec.stalk_radius * 0.90,
            spec.stalk_radius * 0.90,
            gill_col * 0.86,
            gill_col * 0.80,
        ),
        // Rolled lower cap rim
        Ring::new(
            neck,
            spec.cap_radius * 0.97,
            spec.cap_radius * 0.97,
            gill_col,
            gill_col * 0.92,
        ),
        // Wide outer margin
        Ring::new(
            neck + tilt_rot * Vec3::new(0.0, spec.cap_height * 0.14, 0.0),
            spec.cap_radius,
            spec.cap_radius,
            spec.edge_col,
            spec.edge_col * 0.92,
        ),
        // Upper shoulder
        Ring::new(
            neck + tilt_rot * Vec3::new(0.0, spec.cap_height * 0.56, 0.0),
            spec.cap_radius * 0.78,
            spec.cap_radius * 0.78,
            spec.top_col,
            spec.edge_col.lerp(spec.top_col, 0.5),
        ),
        // Crown summit
        Ring::new(
            neck + tilt_rot * Vec3::new(0.0, spec.cap_height * 0.92, 0.0),
            spec.cap_radius * 0.34,
            spec.cap_radius * 0.34,
            spec.top_col * 1.08,
            spec.top_col,
        ),
        // Apex closure
        Ring::new(
            neck + tilt_rot * Vec3::new(0.0, spec.cap_height, 0.0),
            0.004,
            0.004,
            spec.top_col * 1.12,
            spec.top_col * 1.04,
        ),
    ];
    mesh.add_loft(&cap_rings, 10, tilt_rot * Vec3::Z, Vec2::ONE);

    // Raised 3D cream toadstool spots nestled around dome surface
    if spec.spotted {
        for &(phi, theta, r_spot) in &[
            (0.95_f32, 0.3_f32, 0.18_f32),
            (0.75, 1.5, 0.16),
            (0.82, 2.7, 0.19),
            (0.72, 3.9, 0.15),
            (0.88, 5.1, 0.17),
            (1.30, 2.1, 0.14),
            (1.22, 4.5, 0.15),
        ] {
            let local_surf = Vec3::new(
                phi.cos() * theta.cos() * spec.cap_radius * 0.88,
                (phi.sin() * 0.82 + 0.18) * spec.cap_height * 0.94,
                phi.cos() * theta.sin() * spec.cap_radius * 0.88,
            );
            let pos = neck + tilt_rot * local_surf;
            let spot_rot = tilt_rot * Quat::from_rotation_arc(Vec3::Y, local_surf.normalize());
            mesh.add_ellipsoid(
                pos,
                Vec3::new(
                    spec.cap_radius * r_spot,
                    spec.cap_radius * r_spot * 0.52,
                    spec.cap_radius * r_spot,
                ),
                spot_rot,
                (6, 4),
                [spot_col * 1.04, spot_col * 0.92],
            );
        }
    }
}

/// Build a sculpted fairytale woodland mushroom cluster grounded cleanly at `y = 0.0`.
pub(crate) fn mushroom_cluster_mesh() -> Mesh {
    let mut mesh = SculptMesh::default();
    let toad_top = srgb(224, 62, 48);
    let toad_edge = srgb(186, 40, 32);
    let chant_top = srgb(226, 162, 66);
    let chant_edge = srgb(184, 114, 36);
    let chestnut_top = srgb(196, 122, 48);
    let chestnut_edge = srgb(154, 88, 30);

    let specs = [
        MushroomSpec {
            base: Vec3::new(-0.02, 0.0, -0.01),
            lean_yaw: 0.45,
            lean_dist: 0.025,
            height: 0.225,
            stalk_radius: 0.024,
            cap_radius: 0.095,
            cap_height: 0.082,
            top_col: toad_top,
            edge_col: toad_edge,
            spotted: true,
        },
        MushroomSpec {
            base: Vec3::new(0.06, 0.0, 0.05),
            lean_yaw: 2.35,
            lean_dist: 0.022,
            height: 0.155,
            stalk_radius: 0.019,
            cap_radius: 0.068,
            cap_height: 0.062,
            top_col: toad_top * 0.98,
            edge_col: toad_edge,
            spotted: true,
        },
        MushroomSpec {
            base: Vec3::new(-0.07, 0.0, 0.06),
            lean_yaw: 3.90,
            lean_dist: 0.024,
            height: 0.185,
            stalk_radius: 0.020,
            cap_radius: 0.076,
            cap_height: 0.056,
            top_col: chant_top,
            edge_col: chant_edge,
            spotted: false,
        },
        MushroomSpec {
            base: Vec3::new(0.03, 0.0, -0.07),
            lean_yaw: 5.20,
            lean_dist: 0.016,
            height: 0.122,
            stalk_radius: 0.015,
            cap_radius: 0.048,
            cap_height: 0.042,
            top_col: chestnut_top,
            edge_col: chestnut_edge,
            spotted: false,
        },
    ];

    for spec in &specs {
        add_mushroom(&mut mesh, spec);
    }
    mesh.shift_min_y_to_zero();
    mesh.finish()
}

/// Build a tiny sculpted low-poly Warcraft III woodland gnome (`~0.38` tall, grounded at `y = 0.0`).
pub(crate) fn gnome_mesh() -> Mesh {
    gnome_variant_mesh(false)
}

pub(crate) fn gnome_variant_mesh(slate_blue_tunic: bool) -> Mesh {
    let mut mesh = SculptMesh::default();
    let boot_top = srgb(112, 72, 42);
    let boot_sole = srgb(68, 44, 28);
    let (tunic_hi, tunic_lo) = if slate_blue_tunic {
        (srgb(72, 108, 154), srgb(48, 76, 114))
    } else {
        (srgb(54, 118, 68), srgb(36, 84, 48))
    };
    let belt_col = srgb(82, 50, 28);
    let buckle_col = srgb(242, 198, 58);
    let skin_hi = srgb(244, 198, 168);
    let skin_lo = srgb(222, 168, 138);
    let cheek_col = srgb(238, 140, 132);
    let nose_col = srgb(236, 126, 114);
    let beard_hi = srgb(248, 248, 244);
    let beard_lo = srgb(214, 220, 228);
    let eye_col = srgb(24, 18, 16);
    let glint_col = srgb(255, 255, 252);
    let hat_hi = srgb(228, 62, 54);
    let hat_lo = srgb(168, 32, 32);

    // 1. Little rounded brown boots (sole lands cleanly at y = 0.0)
    for side in [-1.0_f32, 1.0] {
        mesh.add_ellipsoid(
            Vec3::new(side * 0.036, 0.022, 0.016),
            Vec3::new(0.024, 0.022, 0.038),
            Quat::from_rotation_y(side * 0.16),
            (8, 6),
            [boot_top, boot_sole],
        );
    }

    // 2. Plump cozy tunic & leather belt
    let tunic_rings = [
        Ring::new(Vec3::new(0.0, 0.038, 0.0), 0.070, 0.066, tunic_lo, tunic_lo * 0.90),
        Ring::new(Vec3::new(0.0, 0.072, 0.004), 0.088, 0.082, tunic_hi, tunic_lo),
        Ring::new(Vec3::new(0.0, 0.114, 0.008), 0.092, 0.086, tunic_hi * 1.04, tunic_lo),
        Ring::new(Vec3::new(0.0, 0.155, 0.006), 0.080, 0.074, tunic_hi * 1.06, tunic_lo),
        Ring::new(Vec3::new(0.0, 0.188, 0.008), 0.056, 0.052, tunic_hi, tunic_lo),
    ];
    mesh.add_loft(&tunic_rings, 10, Vec3::Z, Vec2::ONE);

    let belt_rings = [
        Ring::new(Vec3::new(0.0, 0.104, 0.008), 0.094, 0.088, belt_col, belt_col * 0.85),
        Ring::new(Vec3::new(0.0, 0.124, 0.008), 0.094, 0.088, belt_col * 1.12, belt_col),
    ];
    mesh.add_loft(&belt_rings, 10, Vec3::Z, Vec2::ONE);
    mesh.add_ellipsoid(
        Vec3::new(0.0, 0.114, 0.094),
        Vec3::new(0.020, 0.014, 0.008),
        Quat::IDENTITY,
        (6, 4),
        [buckle_col * 1.08, buckle_col * 0.86],
    );

    // 3. Cozy sleeves & tiny rounded hands
    for side in [-1.0_f32, 1.0] {
        let sleeve_rings = [
            Ring::new(Vec3::new(side * 0.068, 0.168, 0.008), 0.026, 0.026, tunic_hi, tunic_lo),
            Ring::new(Vec3::new(side * 0.086, 0.136, 0.024), 0.024, 0.024, tunic_hi, tunic_lo),
            Ring::new(Vec3::new(side * 0.092, 0.110, 0.036), 0.018, 0.018, tunic_lo, tunic_lo),
        ];
        mesh.add_loft(&sleeve_rings, 8, Vec3::Z, Vec2::ONE);
        mesh.add_ellipsoid(
            Vec3::new(side * 0.093, 0.100, 0.044),
            Vec3::splat(0.019),
            Quat::IDENTITY,
            (8, 6),
            [skin_hi, skin_lo],
        );
    }

    // 4. Head, rosy cheeks, glossy eyes + catchlights, button nose & fluffy curved beard
    mesh.add_ellipsoid(
        Vec3::new(0.0, 0.222, 0.014),
        Vec3::new(0.056, 0.052, 0.054),
        Quat::IDENTITY,
        (10, 8),
        [skin_hi, skin_lo],
    );

    for side in [-1.0_f32, 1.0] {
        mesh.add_ellipsoid(
            Vec3::new(side * 0.034, 0.214, 0.055),
            Vec3::new(0.014, 0.010, 0.012),
            Quat::IDENTITY,
            (6, 5),
            [cheek_col, cheek_col * 0.90],
        );
        let eye_pos = Vec3::new(side * 0.021, 0.232, 0.062);
        mesh.add_ellipsoid(
            eye_pos,
            Vec3::new(0.009, 0.011, 0.0095),
            Quat::IDENTITY,
            (6, 5),
            [eye_col * 1.2, eye_col],
        );
        mesh.add_ellipsoid(
            eye_pos + Vec3::new(side * 0.003, 0.004, 0.008),
            Vec3::splat(0.0038),
            Quat::IDENTITY,
            (5, 4),
            [glint_col, glint_col],
        );
    }

    // Warm rosy button nose peeking cheerfully above the beard
    mesh.add_ellipsoid(
        Vec3::new(0.0, 0.218, 0.072),
        Vec3::new(0.018, 0.016, 0.018),
        Quat::IDENTITY,
        (8, 6),
        [nose_col * 1.08, nose_col * 0.90],
    );

    // Full fluffy sculpted white beard & curled mustache wings
    let beard_rings = [
        Ring::new(Vec3::new(0.0, 0.205, 0.046), 0.056, 0.034, beard_hi, beard_lo),
        Ring::new(Vec3::new(0.0, 0.168, 0.076), 0.062, 0.034, beard_hi, beard_lo),
        Ring::new(Vec3::new(0.0, 0.125, 0.092), 0.044, 0.025, beard_hi * 0.98, beard_lo),
        Ring::new(Vec3::new(0.0, 0.090, 0.098), 0.012, 0.010, beard_hi * 0.95, beard_lo),
    ];
    mesh.add_loft(&beard_rings, 8, Vec3::Z, Vec2::ONE);

    for side in [-1.0_f32, 1.0] {
        let stache = [
            Ring::new(Vec3::new(0.0, 0.204, 0.068), 0.013, 0.011, beard_hi, beard_lo),
            Ring::new(Vec3::new(side * 0.024, 0.200, 0.069), 0.014, 0.012, beard_hi, beard_lo),
            Ring::new(Vec3::new(side * 0.044, 0.193, 0.062), 0.007, 0.007, beard_hi, beard_lo),
        ];
        mesh.add_loft(&stache, 6, Vec3::Y, Vec2::ONE);
    }

    // 5. Tall curved pointy crimson-red hat leaning charmingly to one side
    let hat_rings = [
        Ring::new(Vec3::new(0.0, 0.250, 0.010), 0.063, 0.061, hat_hi, hat_lo),
        Ring::new(Vec3::new(0.008, 0.278, 0.006), 0.054, 0.052, hat_hi * 1.04, hat_lo),
        Ring::new(Vec3::new(0.022, 0.314, -0.004), 0.040, 0.039, hat_hi * 1.05, hat_lo),
        Ring::new(Vec3::new(0.040, 0.348, -0.015), 0.024, 0.024, hat_hi * 1.06, hat_lo),
        Ring::new(Vec3::new(0.054, 0.370, -0.024), 0.012, 0.012, hat_hi * 1.08, hat_lo),
        Ring::new(Vec3::new(0.046, 0.382, -0.032), 0.004, 0.004, hat_hi * 1.10, hat_hi),
    ];
    mesh.add_loft(&hat_rings, 10, Vec3::Z, Vec2::ONE);

    mesh.shift_min_y_to_zero();
    mesh.finish()
}

/// Build Santa's classic crimson-and-gold sleigh with curled brass runners, burlap toy sack & presents.
pub(crate) fn sleigh_mesh() -> Mesh {
    let mut mesh = SculptMesh::default();
    let gold_hi = srgb(248, 206, 74);
    let gold_lo = srgb(186, 134, 30);
    let red_hi = srgb(218, 42, 42);
    let red_lo = srgb(148, 22, 26);
    let velvet_hi = srgb(142, 28, 38);
    let velvet_lo = srgb(98, 16, 24);
    let burlap_hi = srgb(196, 154, 102);
    let burlap_lo = srgb(138, 102, 62);

    // 1. Swept curved golden-brass runners with curled front scroll tips & struts
    for side in [-1.0_f32, 1.0] {
        let x = side * 0.31;
        let runner_rings = [
            Ring::new(Vec3::new(x, 0.14, -0.76), 0.018, 0.018, gold_hi, gold_lo),
            Ring::new(Vec3::new(x, 0.045, -0.66), 0.020, 0.020, gold_hi, gold_lo),
            Ring::new(Vec3::new(x, 0.030, -0.45), 0.020, 0.020, gold_hi, gold_lo),
            Ring::new(Vec3::new(x, 0.030, 0.00), 0.020, 0.020, gold_hi, gold_lo),
            Ring::new(Vec3::new(x, 0.030, 0.42), 0.020, 0.020, gold_hi, gold_lo),
            Ring::new(Vec3::new(x, 0.095, 0.62), 0.019, 0.019, gold_hi, gold_lo),
            Ring::new(Vec3::new(x, 0.240, 0.74), 0.017, 0.017, gold_hi, gold_lo),
            Ring::new(Vec3::new(x, 0.380, 0.71), 0.015, 0.015, gold_hi, gold_lo),
            Ring::new(Vec3::new(x, 0.435, 0.61), 0.013, 0.013, gold_hi, gold_lo),
            Ring::new(Vec3::new(x, 0.385, 0.56), 0.010, 0.010, gold_hi, gold_lo),
        ];
        mesh.add_loft(&runner_rings, 8, Vec3::X, Vec2::ONE);

        for &(sz, top_y) in &[(-0.44_f32, 0.22_f32), (0.0, 0.22), (0.36, 0.23)] {
            mesh.add_loft(
                &[
                    Ring::new(Vec3::new(x, 0.035, sz), 0.015, 0.015, gold_hi, gold_lo),
                    Ring::new(Vec3::new(x * 0.90, top_y, sz), 0.015, 0.015, gold_hi, gold_lo),
                ],
                6,
                Vec3::Z,
                Vec2::ONE,
            );
        }
    }
    for cz in [-0.36_f32, 0.30] {
        mesh.add_loft(
            &[
                Ring::new(Vec3::new(-0.31, 0.05, cz), 0.014, 0.014, gold_hi, gold_lo),
                Ring::new(Vec3::new(0.31, 0.05, cz), 0.014, 0.014, gold_hi, gold_lo),
            ],
            6,
            Vec3::Y,
            Vec2::ONE,
        );
    }

    // 2. Sculpted crimson sleigh tub floor & flared side panels with golden rim trim
    let hull_stations = [
        (-0.56_f32, 0.23_f32, 0.25_f32, 0.68_f32, 0.32_f32),
        (-0.36, 0.22, 0.27, 0.58, 0.33),
        (-0.10, 0.22, 0.28, 0.46, 0.34),
        (0.14, 0.22, 0.27, 0.44, 0.33),
        (0.36, 0.22, 0.25, 0.52, 0.31),
        (0.50, 0.25, 0.22, 0.58, 0.28),
    ];
    let floor_rings: Vec<Ring> = hull_stations
        .iter()
        .map(|&(z, y, floor_hw, _, _)| {
            Ring::new(Vec3::new(0.0, y, z), floor_hw, 0.036, red_hi, red_lo)
        })
        .collect();
    mesh.add_loft(&floor_rings, 10, Vec3::Y, Vec2::ONE);

    for side in [-1.0_f32, 1.0] {
        let mut wall_rim_rings = Vec::with_capacity(hull_stations.len());
        let mut wall_mid_rings = Vec::with_capacity(hull_stations.len());
        for &(z, y, floor_hw, top_y, top_hw) in &hull_stations {
            let mid_y = (y + top_y) * 0.5;
            let mid_x = side * ((floor_hw + top_hw) * 0.5 + 0.015);
            wall_mid_rings.push(Ring::new(
                Vec3::new(mid_x, mid_y, z),
                0.035,
                (top_y - y) * 0.48,
                red_hi,
                red_lo,
            ));
            wall_rim_rings.push(Ring::new(
                Vec3::new(side * top_hw, top_y, z),
                0.022,
                0.022,
                gold_hi,
                gold_lo,
            ));
        }
        mesh.add_loft(&wall_mid_rings, 8, Vec3::Y, Vec2::ONE);
        mesh.add_loft(&wall_rim_rings, 8, Vec3::Y, Vec2::ONE);
    }

    // Curved scrolled backrest & curved front prow dashboard with golden trim
    let backrest_rings = [
        Ring::new(Vec3::new(0.0, 0.24, -0.56), 0.25, 0.042, red_hi, red_lo),
        Ring::new(Vec3::new(0.0, 0.48, -0.60), 0.29, 0.042, red_hi * 1.04, red_lo),
        Ring::new(Vec3::new(0.0, 0.70, -0.62), 0.32, 0.038, red_hi * 1.08, red_lo),
        Ring::new(Vec3::new(0.0, 0.74, -0.60), 0.325, 0.024, gold_hi, gold_lo),
    ];
    mesh.add_loft(&backrest_rings, 10, Vec3::Z, Vec2::ONE);

    let prow_rings = [
        Ring::new(Vec3::new(0.0, 0.25, 0.48), 0.23, 0.038, red_hi, red_lo),
        Ring::new(Vec3::new(0.0, 0.43, 0.54), 0.26, 0.036, red_hi * 1.05, red_lo),
        Ring::new(Vec3::new(0.0, 0.57, 0.52), 0.28, 0.026, gold_hi, gold_lo),
    ];
    mesh.add_loft(&prow_rings, 10, Vec3::Z, Vec2::ONE);

    // Plush upholstered velvet bench seat
    mesh.add_ellipsoid(
        Vec3::new(0.0, 0.32, 0.04),
        Vec3::new(0.25, 0.075, 0.16),
        Quat::IDENTITY,
        (10, 6),
        [velvet_hi, velvet_lo],
    );

    // 3. Big bulging warm burlap toy sack in the rear compartment + wrapped presents!
    let sack_rings = [
        Ring::new(Vec3::new(0.0, 0.27, -0.34), 0.21, 0.18, burlap_hi, burlap_lo),
        Ring::new(Vec3::new(0.0, 0.44, -0.35), 0.25, 0.21, burlap_hi * 1.06, burlap_lo),
        Ring::new(Vec3::new(0.0, 0.58, -0.34), 0.16, 0.14, burlap_hi, burlap_lo),
        Ring::new(Vec3::new(0.0, 0.64, -0.34), 0.11, 0.10, red_hi, red_lo),
        Ring::new(Vec3::new(0.0, 0.72, -0.34), 0.17, 0.15, burlap_hi * 1.08, burlap_lo),
    ];
    mesh.add_loft(&sack_rings, 10, Vec3::Z, Vec2::ONE);

    for &(ox, oy, oz, r) in &[
        (-0.15_f32, 0.44_f32, -0.26_f32, 0.10_f32),
        (0.16, 0.42, -0.39, 0.095),
        (0.02, 0.48, -0.46, 0.090),
    ] {
        mesh.add_ellipsoid(
            Vec3::new(ox, oy, oz),
            Vec3::splat(r),
            Quat::IDENTITY,
            (8, 6),
            [burlap_hi * 1.04, burlap_lo],
        );
    }

    // Colorful wrapped presents peeking joyfully out of Santa's toy sack!
    let emerald = srgb(42, 168, 86);
    let royal_blue = srgb(48, 108, 212);
    let amber = srgb(242, 186, 48);
    let berry = srgb(224, 72, 112);
    let silver = srgb(242, 246, 252);

    mesh.add_beveled_parcel(
        Vec3::new(-0.08, 0.75, -0.30),
        Vec3::new(0.085, 0.075, 0.080),
        Quat::from_euler(EulerRot::YXZ, 0.45, 0.18, -0.22),
        emerald,
        gold_hi,
    );
    mesh.add_beveled_parcel(
        Vec3::new(0.09, 0.74, -0.37),
        Vec3::new(0.080, 0.085, 0.075),
        Quat::from_euler(EulerRot::YXZ, -0.35, -0.15, 0.24),
        royal_blue,
        silver,
    );
    mesh.add_beveled_parcel(
        Vec3::new(0.01, 0.83, -0.33),
        Vec3::new(0.068, 0.058, 0.068),
        Quat::from_euler(EulerRot::YXZ, 0.85, 0.10, 0.14),
        amber,
        red_hi,
    );
    mesh.add_beveled_parcel(
        Vec3::new(-0.01, 0.71, -0.43),
        Vec3::new(0.064, 0.060, 0.064),
        Quat::from_euler(EulerRot::YXZ, 0.15, -0.28, -0.12),
        berry,
        gold_hi,
    );

    mesh.finish()
}

/// Build Santa Claus seated at the helm of the sleigh with fur-trimmed coat, beard & curved hat.
pub(crate) fn santa_mesh() -> Mesh {
    let mut mesh = SculptMesh::default();
    let red_hi = srgb(218, 38, 38);
    let red_lo = srgb(156, 22, 26);
    let fur_hi = srgb(250, 250, 248);
    let fur_lo = srgb(216, 222, 232);
    let belt_col = srgb(32, 28, 30);
    let gold_col = srgb(246, 202, 58);
    let skin_hi = srgb(246, 198, 170);
    let skin_lo = srgb(220, 166, 136);
    let cheek_col = srgb(242, 124, 120);
    let nose_col = srgb(232, 96, 92);
    let eye_col = srgb(26, 20, 22);
    let glint_col = srgb(255, 255, 255);
    let boot_col = srgb(38, 32, 32);

    // 1. Seated legs & black winter boots resting inside sleigh footboard
    for side in [-1.0_f32, 1.0] {
        let leg = [
            Ring::new(Vec3::new(side * 0.10, 0.35, 0.08), 0.072, 0.068, red_hi, red_lo),
            Ring::new(Vec3::new(side * 0.11, 0.33, 0.25), 0.066, 0.064, red_hi, red_lo),
            Ring::new(Vec3::new(side * 0.11, 0.26, 0.33), 0.052, 0.052, boot_col * 1.2, boot_col),
        ];
        mesh.add_loft(&leg, 8, Vec3::Y, Vec2::ONE);
        mesh.add_ellipsoid(
            Vec3::new(side * 0.11, 0.25, 0.37),
            Vec3::new(0.045, 0.042, 0.064),
            Quat::IDENTITY,
            (8, 5),
            [boot_col * 1.25, boot_col],
        );
    }

    // 2. Plump jolly red coat torso + white fur hem + black belt & gleaming gold buckle
    let coat_rings = [
        Ring::new(Vec3::new(0.0, 0.34, 0.04), 0.19, 0.17, fur_hi, fur_lo),
        Ring::new(Vec3::new(0.0, 0.39, 0.05), 0.20, 0.18, red_hi, red_lo),
        Ring::new(Vec3::new(0.0, 0.49, 0.07), 0.21, 0.19, red_hi * 1.05, red_lo),
        Ring::new(Vec3::new(0.0, 0.61, 0.06), 0.17, 0.15, red_hi * 1.06, red_lo),
        Ring::new(Vec3::new(0.0, 0.70, 0.06), 0.11, 0.10, fur_hi, fur_lo),
    ];
    mesh.add_loft(&coat_rings, 12, Vec3::Z, Vec2::ONE);

    let belt_rings = [
        Ring::new(Vec3::new(0.0, 0.46, 0.07), 0.216, 0.196, belt_col * 1.15, belt_col),
        Ring::new(Vec3::new(0.0, 0.51, 0.07), 0.216, 0.196, belt_col * 1.2, belt_col),
    ];
    mesh.add_loft(&belt_rings, 12, Vec3::Z, Vec2::ONE);
    mesh.add_ellipsoid(
        Vec3::new(0.0, 0.485, 0.266),
        Vec3::new(0.044, 0.032, 0.014),
        Quat::IDENTITY,
        (6, 4),
        [gold_col * 1.1, gold_col * 0.85],
    );

    // 3. Arms reaching forward to hold golden reins
    for side in [-1.0_f32, 1.0] {
        let arm = [
            Ring::new(Vec3::new(side * 0.16, 0.64, 0.07), 0.058, 0.058, red_hi, red_lo),
            Ring::new(Vec3::new(side * 0.18, 0.59, 0.18), 0.050, 0.050, red_hi, red_lo),
            Ring::new(Vec3::new(side * 0.15, 0.60, 0.28), 0.046, 0.046, fur_hi, fur_lo),
        ];
        mesh.add_loft(&arm, 8, Vec3::Y, Vec2::ONE);
        mesh.add_ellipsoid(
            Vec3::new(side * 0.14, 0.61, 0.33),
            Vec3::new(0.038, 0.036, 0.046),
            Quat::IDENTITY,
            (8, 5),
            [red_hi, red_lo],
        );
    }

    // 4. Jolly Santa head, rosy cheeks, twinkling eyes with catchlights, beard & mustache
    mesh.add_ellipsoid(
        Vec3::new(0.0, 0.78, 0.07),
        Vec3::new(0.098, 0.094, 0.096),
        Quat::IDENTITY,
        (10, 8),
        [skin_hi, skin_lo],
    );

    for side in [-1.0_f32, 1.0] {
        mesh.add_ellipsoid(
            Vec3::new(side * 0.056, 0.768, 0.142),
            Vec3::new(0.024, 0.018, 0.020),
            Quat::IDENTITY,
            (6, 5),
            [cheek_col, cheek_col * 0.90],
        );
        let eye_pos = Vec3::new(side * 0.036, 0.796, 0.156);
        mesh.add_ellipsoid(
            eye_pos,
            Vec3::new(0.013, 0.016, 0.013),
            Quat::IDENTITY,
            (6, 5),
            [eye_col * 1.2, eye_col],
        );
        mesh.add_ellipsoid(
            eye_pos + Vec3::new(side * 0.004, 0.006, 0.011),
            Vec3::splat(0.0055),
            Quat::IDENTITY,
            (5, 4),
            [glint_col, glint_col],
        );
    }

    // Cherry-rosy button nose
    mesh.add_ellipsoid(
        Vec3::new(0.0, 0.776, 0.168),
        Vec3::new(0.024, 0.020, 0.023),
        Quat::IDENTITY,
        (8, 6),
        [nose_col * 1.08, nose_col * 0.90],
    );

    // Full fluffy white beard & handlebar mustache
    let beard_rings = [
        Ring::new(Vec3::new(0.0, 0.745, 0.130), 0.105, 0.060, fur_hi, fur_lo),
        Ring::new(Vec3::new(0.0, 0.680, 0.175), 0.118, 0.062, fur_hi, fur_lo),
        Ring::new(Vec3::new(0.0, 0.605, 0.195), 0.088, 0.048, fur_hi * 0.98, fur_lo),
        Ring::new(Vec3::new(0.0, 0.545, 0.205), 0.036, 0.024, fur_hi * 0.96, fur_lo),
    ];
    mesh.add_loft(&beard_rings, 10, Vec3::Z, Vec2::ONE);

    for side in [-1.0_f32, 1.0] {
        let stache = [
            Ring::new(Vec3::new(0.0, 0.752, 0.164), 0.020, 0.017, fur_hi, fur_lo),
            Ring::new(Vec3::new(side * 0.042, 0.746, 0.160), 0.022, 0.018, fur_hi, fur_lo),
            Ring::new(Vec3::new(side * 0.080, 0.736, 0.146), 0.010, 0.009, fur_hi, fur_lo),
        ];
        mesh.add_loft(&stache, 6, Vec3::Y, Vec2::ONE);
    }

    // 5. Curved red Santa hat with fluffy white trim & pom-pom
    let hat_trim = [
        Ring::new(Vec3::new(0.0, 0.822, 0.065), 0.110, 0.108, fur_hi, fur_lo),
        Ring::new(Vec3::new(0.0, 0.860, 0.056), 0.106, 0.104, fur_hi * 1.02, fur_lo),
    ];
    mesh.add_loft(&hat_trim, 12, Vec3::Z, Vec2::ONE);

    let hat_cone = [
        Ring::new(Vec3::new(0.0, 0.858, 0.056), 0.095, 0.094, red_hi, red_lo),
        Ring::new(Vec3::new(0.012, 0.935, 0.032), 0.072, 0.070, red_hi * 1.04, red_lo),
        Ring::new(Vec3::new(0.035, 0.995, -0.015), 0.044, 0.044, red_hi * 1.06, red_lo),
        Ring::new(Vec3::new(0.055, 1.020, -0.075), 0.022, 0.022, red_hi * 1.08, red_lo),
        Ring::new(Vec3::new(0.064, 0.990, -0.125), 0.010, 0.010, red_hi, red_lo),
    ];
    mesh.add_loft(&hat_cone, 10, Vec3::X, Vec2::ONE);

    mesh.add_ellipsoid(
        Vec3::new(0.068, 0.978, -0.138),
        Vec3::splat(0.028),
        Quat::IDENTITY,
        (8, 6),
        [fur_hi, fur_lo],
    );

    mesh.finish()
}

pub(crate) fn sleigh_and_santa_meshes() -> (Mesh, Mesh) {
    (sleigh_mesh(), santa_mesh())
}

const REINDEER_SCALE: f32 = 0.96;

fn rudolph_nose_local_pos() -> Vec3 {
    Vec3::new(0.0, 0.588 * REINDEER_SCALE, 0.435 * REINDEER_SCALE)
}

/// Build a Warcraft III-style sculpted flying reindeer (torso, neck, expressive head, antlers & jingle-bell harness).
pub(crate) fn reindeer_mesh() -> Mesh {
    let mut mesh = SculptMesh::default();
    let s = REINDEER_SCALE;
    let back = srgb(154, 92, 46);
    let flank = srgb(176, 114, 62);
    let belly = srgb(236, 214, 176);
    let muzzle = srgb(226, 196, 154);
    let inner_ear = srgb(218, 152, 134);
    let dark_eye = srgb(28, 19, 14);
    let warm_iris = srgb(62, 37, 22);
    let wet_nose = srgb(34, 24, 20);
    let glint = srgb(252, 250, 244);
    let harness_red = srgb(206, 36, 38);
    let harness_dark = srgb(144, 20, 24);
    let bell_gold = srgb(248, 208, 64);
    let bell_shadow = srgb(188, 138, 32);

    // 1. Torso & deep chest
    let torso_rings = [
        Ring::new(Vec3::new(0.0, 0.355 * s, -0.26 * s), 0.056 * s, 0.058 * s, back * 0.96, belly),
        Ring::new(Vec3::new(0.0, 0.372 * s, -0.18 * s), 0.118 * s, 0.114 * s, back, belly * 0.96)
            .with_belly(1.06),
        Ring::new(Vec3::new(0.0, 0.364 * s, -0.04 * s), 0.104 * s, 0.106 * s, back * 1.03, belly * 0.94)
            .with_belly(1.05),
        Ring::new(Vec3::new(0.0, 0.382 * s, 0.11 * s), 0.122 * s, 0.128 * s, back * 1.04, belly)
            .with_belly(1.12),
        Ring::new(Vec3::new(0.0, 0.392 * s, 0.22 * s), 0.095 * s, 0.104 * s, flank, belly * 1.05),
        Ring::new(Vec3::new(0.0, 0.388 * s, 0.27 * s), 0.045 * s, 0.052 * s, belly, belly * 0.98),
    ];
    mesh.add_loft(&torso_rings, 10, Vec3::Y, Vec2::new(1.5, 2.2));

    // Fluffy cream chest ruff
    mesh.add_ellipsoid(
        Vec3::new(0.0, 0.39 * s, 0.23 * s),
        Vec3::new(0.072 * s, 0.082 * s, 0.068 * s),
        Quat::from_rotation_x(0.28),
        (8, 6),
        [belly * 1.04, belly * 0.90],
    );

    // 2. Crimson jingle-bell harness collar around shoulders & chest
    let collar_rings = [
        Ring::new(Vec3::new(0.0, 0.41 * s, 0.145 * s), 0.110 * s, 0.122 * s, harness_red, harness_dark),
        Ring::new(Vec3::new(0.0, 0.43 * s, 0.215 * s), 0.098 * s, 0.110 * s, harness_red * 1.06, harness_dark),
    ];
    mesh.add_loft(&collar_rings, 10, Vec3::Y, Vec2::ONE);

    for &(bx, by, bz) in &[
        (0.0_f32, 0.345_f32, 0.268_f32),
        (-0.072, 0.390, 0.238),
        (0.072, 0.390, 0.238),
    ] {
        mesh.add_ellipsoid(
            Vec3::new(bx * s, by * s, bz * s),
            Vec3::splat(0.024 * s),
            Quat::IDENTITY,
            (6, 5),
            [bell_gold, bell_shadow],
        );
    }

    // 3. Arched S-curved neck
    let neck_rings = [
        Ring::new(Vec3::new(0.0, 0.415 * s, 0.165 * s), 0.088 * s, 0.096 * s, back, belly * 0.98),
        Ring::new(Vec3::new(0.0, 0.485 * s, 0.205 * s), 0.072 * s, 0.078 * s, flank, belly),
        Ring::new(Vec3::new(0.0, 0.555 * s, 0.230 * s), 0.060 * s, 0.065 * s, flank * 1.02, belly),
        Ring::new(Vec3::new(0.0, 0.610 * s, 0.246 * s), 0.054 * s, 0.056 * s, flank, muzzle),
    ];
    mesh.add_loft(&neck_rings, 10, Vec3::NEG_Z, Vec2::new(1.2, 2.5));

    // 4. Sculpted expressive reindeer head (offset from neck crown at z = 0.245 * s, y = 0.595 * s)
    let head_pivot = Vec3::new(0.0, 0.595 * s, 0.245 * s);
    let head_rings = [
        Ring::new(head_pivot + Vec3::new(0.0, 0.025 * s, -0.060 * s), 0.052 * s, 0.050 * s, back, flank),
        Ring::new(head_pivot + Vec3::new(0.0, 0.036 * s, 0.005 * s), 0.074 * s, 0.068 * s, back * 1.04, muzzle * 0.96)
            .with_belly(0.95),
        Ring::new(head_pivot + Vec3::new(0.0, 0.024 * s, 0.066 * s), 0.064 * s, 0.057 * s, flank * 1.03, muzzle),
        Ring::new(head_pivot + Vec3::new(0.0, 0.004 * s, 0.130 * s), 0.044 * s, 0.040 * s, flank, muzzle * 1.04),
        Ring::new(head_pivot + Vec3::new(0.0, -0.004 * s, 0.172 * s), 0.034 * s, 0.031 * s, muzzle * 1.02, muzzle * 1.06),
        Ring::new(head_pivot + Vec3::new(0.0, -0.006 * s, 0.190 * s), 0.018 * s, 0.016 * s, muzzle, muzzle),
    ];
    mesh.add_loft(&head_rings, 10, Vec3::Y, Vec2::new(1.2, 2.2));

    // Rounded dark nose pad (Rudolph overlays this with a glowing emissive nose sphere)
    mesh.add_ellipsoid(
        rudolph_nose_local_pos(),
        Vec3::new(0.022 * s, 0.016 * s, 0.016 * s),
        Quat::from_rotation_x(0.20),
        (8, 5),
        [wet_nose * 1.15, wet_nose * 0.85],
    );

    // Cream eye rings, cupped leaf ears, glossy eyes & bright catchlights
    for side in [-1.0_f32, 1.0] {
        mesh.add_ellipsoid(
            head_pivot + Vec3::new(side * 0.054 * s, 0.034 * s, 0.060 * s),
            Vec3::new(0.019 * s, 0.025 * s, 0.026 * s),
            Quat::from_rotation_y(side * 0.35),
            (8, 5),
            [muzzle * 1.06, muzzle * 0.94],
        );
        mesh.add_cupped_ear(
            head_pivot + Vec3::new(side * 0.052 * s, 0.070 * s, -0.024 * s),
            side,
            s,
            back * 0.96,
            inner_ear,
        );
        let eye_pos = head_pivot + Vec3::new(side * 0.059 * s, 0.034 * s, 0.066 * s);
        mesh.add_ellipsoid(
            eye_pos,
            Vec3::new(0.015 * s, 0.020 * s, 0.020 * s),
            Quat::from_rotation_y(side * 0.30),
            (8, 6),
            [warm_iris, dark_eye],
        );
        mesh.add_ellipsoid(
            eye_pos + Vec3::new(side * 0.011 * s, 0.008 * s, 0.011 * s),
            Vec3::splat(0.0068 * s),
            Quat::IDENTITY,
            (6, 4),
            [glint, glint],
        );
    }

    // 5. Branching ivory antlers
    let base_bone = srgb(184, 162, 128);
    let tip_ivory = srgb(236, 224, 198);
    for side in [-1.0_f32, 1.0] {
        mesh.add_antler_branch(
            &[
                (head_pivot + Vec3::new(side * 0.034 * s, 0.086 * s, 0.010 * s), 0.014 * s),
                (head_pivot + Vec3::new(side * 0.072 * s, 0.152 * s, -0.018 * s), 0.0115 * s),
                (head_pivot + Vec3::new(side * 0.125 * s, 0.224 * s, -0.035 * s), 0.0095 * s),
                (head_pivot + Vec3::new(side * 0.155 * s, 0.290 * s, -0.012 * s), 0.0065 * s),
                (head_pivot + Vec3::new(side * 0.142 * s, 0.336 * s, 0.024 * s), 0.0028 * s),
            ],
            base_bone,
            tip_ivory,
        );
        mesh.add_antler_branch(
            &[
                (head_pivot + Vec3::new(side * 0.068 * s, 0.146 * s, -0.012 * s), 0.0095 * s),
                (head_pivot + Vec3::new(side * 0.088 * s, 0.186 * s, 0.048 * s), 0.0065 * s),
                (head_pivot + Vec3::new(side * 0.082 * s, 0.224 * s, 0.082 * s), 0.0026 * s),
            ],
            base_bone.lerp(tip_ivory, 0.25),
            tip_ivory,
        );
        mesh.add_antler_branch(
            &[
                (head_pivot + Vec3::new(side * 0.122 * s, 0.222 * s, -0.032 * s), 0.0085 * s),
                (head_pivot + Vec3::new(side * 0.168 * s, 0.264 * s, -0.078 * s), 0.0055 * s),
                (head_pivot + Vec3::new(side * 0.192 * s, 0.304 * s, -0.092 * s), 0.0024 * s),
            ],
            base_bone.lerp(tip_ivory, 0.45),
            tip_ivory,
        );
    }

    // 6. Fluffy contoured tail
    let tail_root = Vec3::new(0.0, 0.382 * s, -0.255 * s);
    let tail_rings = [
        Ring::new(tail_root, 0.026 * s, 0.024 * s, back, belly * 1.06),
        Ring::new(tail_root + Vec3::new(0.0, 0.020 * s, -0.055 * s), 0.044 * s, 0.034 * s, back * 0.96, belly * 1.08),
        Ring::new(tail_root + Vec3::new(0.0, 0.016 * s, -0.105 * s), 0.030 * s, 0.022 * s, flank, belly * 1.08),
        Ring::new(tail_root + Vec3::new(0.0, 0.002 * s, -0.140 * s), 0.012 * s, 0.010 * s, belly * 1.06, belly * 1.06),
    ];
    mesh.add_loft(&tail_rings, 8, Vec3::Y, Vec2::ONE);

    mesh.finish()
}

/// Build an articulated sculpted reindeer leg pivoting from hip/shoulder `(0, 0, 0)` down to cloven hoof.
pub(crate) fn reindeer_leg_mesh() -> Mesh {
    let mut mesh = SculptMesh::default();
    let s = REINDEER_SCALE;
    let back = srgb(154, 92, 46);
    let flank = srgb(176, 114, 62);
    let belly = srgb(236, 214, 176);
    let muzzle = srgb(226, 196, 154);
    let dark_hoof = srgb(44, 34, 28);

    let leg_rings = [
        Ring::new(Vec3::new(0.0, 0.02 * s, 0.0), 0.046 * s, 0.052 * s, back, flank),
        Ring::new(Vec3::new(0.0, -0.08 * s, 0.006 * s), 0.036 * s, 0.042 * s, flank, flank * 0.95),
        Ring::new(Vec3::new(0.0, -0.165 * s, 0.010 * s), 0.028 * s, 0.031 * s, flank, belly * 0.90),
        Ring::new(Vec3::new(0.0, -0.255 * s, 0.004 * s), 0.022 * s, 0.024 * s, flank * 0.92, muzzle * 0.88),
        Ring::new(Vec3::new(0.0, -0.292 * s, 0.0), 0.023 * s, 0.026 * s, flank * 0.86, muzzle * 0.85),
    ];
    mesh.add_loft(&leg_rings, 8, Vec3::Z, Vec2::ONE);

    let hoof_rings = [
        Ring::new(Vec3::new(0.0, -0.288 * s, 0.0), 0.023 * s, 0.026 * s, dark_hoof * 1.15, dark_hoof),
        Ring::new(Vec3::new(0.0, -0.324 * s, 0.008 * s), 0.027 * s, 0.032 * s, dark_hoof * 0.92, dark_hoof * 0.80),
    ];
    mesh.add_loft(&hoof_rings, 8, Vec3::Z, Vec2::ONE);

    mesh.finish()
}

fn rudolph_nose_mesh() -> Mesh {
    let mut mesh = SculptMesh::default();
    let bright_red = srgb(255, 62, 54);
    let deep_red = srgb(220, 32, 28);
    mesh.add_ellipsoid(
        Vec3::ZERO,
        Vec3::new(0.028, 0.023, 0.025),
        Quat::IDENTITY,
        (8, 6),
        [bright_red, deep_red],
    );
    mesh.finish()
}

fn reindeer_reins_mesh() -> Mesh {
    let mut mesh = SculptMesh::default();
    let gold_hi = srgb(250, 214, 86);
    let gold_lo = srgb(198, 152, 40);

    for side in [-1.0_f32, 1.0] {
        // From Santa's hands over the sleigh prow to the rear reindeer collar, then up to lead collar
        let rein_points = [
            Vec3::new(side * 0.14, 0.61, 0.33),
            Vec3::new(side * 0.21, 0.59, 0.53),
            Vec3::new(side * 0.28, 0.44, 0.95),
            Vec3::new(side * 0.34, 0.46, 1.54),
            Vec3::new(side * 0.36, 0.44, 2.02),
            Vec3::new(side * 0.34, 0.55, 2.64),
        ];
        let rings: Vec<Ring> = rein_points
            .into_iter()
            .map(|p| Ring::new(p, 0.008, 0.008, gold_hi, gold_lo))
            .collect();
        mesh.add_loft(&rings, 5, Vec3::Y, Vec2::ONE);
    }

    // Golden harness cross-yokes linking each pair
    for &(y, z) in &[(0.46_f32, 1.54_f32), (0.55, 2.64)] {
        mesh.add_loft(
            &[
                Ring::new(Vec3::new(-0.34, y, z), 0.008, 0.008, gold_hi, gold_lo),
                Ring::new(Vec3::new(0.0, y - 0.03, z), 0.008, 0.008, gold_hi, gold_lo),
                Ring::new(Vec3::new(0.34, y, z), 0.008, 0.008, gold_hi, gold_lo),
            ],
            5,
            Vec3::Z,
            Vec2::ONE,
        );
    }

    mesh.finish()
}

fn leaf_particle_mesh(colors: [Vec3; 3]) -> Mesh {
    let mut mesh = SculptMesh::default();
    mesh.add_curved_ribbon(
        &[
            (Vec3::new(0.0, 0.0, -0.075), 0.012, 0.0),
            (Vec3::new(0.0, 0.012, -0.025), 0.052, -0.010),
            (Vec3::new(0.0, 0.014, 0.028), 0.044, -0.008),
            (Vec3::new(0.0, -0.004, 0.078), 0.006, 0.0),
        ],
        Vec3::X,
        Vec3::Y,
        colors,
    );
    mesh.finish()
}

fn petal_particle_mesh(inner: Vec3, outer: Vec3) -> Mesh {
    let mut mesh = SculptMesh::default();
    mesh.add_curved_ribbon(
        &[
            (Vec3::new(0.0, 0.0, -0.042), 0.010, 0.0),
            (Vec3::new(0.0, 0.008, -0.010), 0.034, -0.007),
            (Vec3::new(0.0, 0.009, 0.022), 0.030, -0.005),
            (Vec3::new(0.0, -0.002, 0.048), 0.008, 0.0),
        ],
        Vec3::X,
        Vec3::Y,
        [inner, inner.lerp(outer, 0.5), outer],
    );
    mesh.finish()
}

fn snowflake_mesh() -> Mesh {
    let mut mesh = SculptMesh::default();
    let ice_white = srgb(248, 252, 255);
    let ice_blue = srgb(212, 232, 254);

    // Central luminous puff + 3 crossed crystalline arms
    mesh.add_ellipsoid(
        Vec3::ZERO,
        Vec3::splat(0.026),
        Quat::IDENTITY,
        (6, 4),
        [ice_white, ice_blue],
    );
    for i in 0..3 {
        let ang = i as f32 * PI / 3.0;
        let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
        mesh.add_loft(
            &[
                Ring::new(-dir * 0.056, 0.004, 0.004, ice_white, ice_blue),
                Ring::new(-dir * 0.026, 0.011, 0.011, ice_white, ice_blue),
                Ring::new(dir * 0.026, 0.011, 0.011, ice_white, ice_blue),
                Ring::new(dir * 0.056, 0.004, 0.004, ice_white, ice_blue),
            ],
            5,
            Vec3::Y,
            Vec2::ONE,
        );
    }
    mesh.finish()
}

fn sparkle_mesh() -> Mesh {
    let mut mesh = SculptMesh::default();
    let core_gold = srgb(255, 246, 178);
    let tip_gold = srgb(248, 198, 56);
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        let hint = if axis.y.abs() > 0.9 { Vec3::Z } else { Vec3::Y };
        mesh.add_loft(
            &[
                Ring::new(-axis * 0.09, 0.004, 0.004, tip_gold, tip_gold),
                Ring::new(Vec3::ZERO, 0.024, 0.024, core_gold, core_gold),
                Ring::new(axis * 0.09, 0.004, 0.004, tip_gold, tip_gold),
            ],
            4,
            hint,
            Vec2::ONE,
        );
    }
    mesh.finish()
}

fn has_nearby_tree(grid: &WorldGrid, cell: CellCoord, radius: i32) -> bool {
    for dz in -radius..=radius {
        for dx in -radius..=radius {
            if dx == 0 && dz == 0 {
                continue;
            }
            let nx = cell.x as i32 + dx;
            let nz = cell.y as i32 + dz;
            if nx >= 0
                && nz >= 0
                && (nx as u32) < grid.width()
                && (nz as u32) < grid.height()
                && grid.feature(CellCoord::new(nx as u32, nz as u32)) == Some(CellObject::Tree)
            {
                return true;
            }
        }
    }
    false
}

fn collect_daffodil_cells(grid: &WorldGrid, house_pos: Vec2) -> Vec<(CellCoord, u32)> {
    let mut near_house = Vec::new();
    let mut waterside = Vec::new();
    let mut meadow = Vec::new();

    for cell in grid.cells() {
        if grid.ground(cell) != TerrainKind::Grass || grid.feature(cell).is_some() {
            continue;
        }
        let hash = cell_hash(cell);
        let dist = Vec2::new(cell.x as f32, cell.y as f32).distance(house_pos);
        if dist <= 16.0 {
            if hash.is_multiple_of(3) {
                near_house.push((hash, cell));
            }
        } else if near_water(grid, cell) {
            if hash.is_multiple_of(5) {
                waterside.push((hash, cell));
            }
        } else {
            let patch = cell_hash(CellCoord::new(cell.x / 6, cell.y / 6));
            if patch.is_multiple_of(4) && hash.is_multiple_of(29) {
                meadow.push((hash, cell));
            }
        }
    }

    near_house.sort_unstable_by_key(|&(h, _)| h);
    waterside.sort_unstable_by_key(|&(h, _)| h);
    meadow.sort_unstable_by_key(|&(h, _)| h);

    let mut chosen = Vec::with_capacity(DAFFODIL_CAP);
    let mut used = BTreeSet::new();
    for (bucket, limit) in [(near_house, 60_usize), (waterside, 65), (meadow, DAFFODIL_CAP)] {
        for (hash, cell) in bucket.into_iter().take(limit) {
            if chosen.len() >= DAFFODIL_CAP {
                break;
            }
            if used.insert(cell) {
                chosen.push((cell, hash));
            }
        }
    }
    chosen
}

fn collect_mushroom_cells(grid: &WorldGrid) -> Vec<(CellCoord, u32)> {
    let mut woodland = Vec::new();
    let mut clearing = Vec::new();

    for cell in grid.cells() {
        if grid.ground(cell) != TerrainKind::Grass || grid.feature(cell).is_some() {
            continue;
        }
        let hash = cell_hash(cell);
        if has_nearby_tree(grid, cell, 2) {
            if hash.is_multiple_of(13) {
                woodland.push((hash, cell));
            }
        } else if hash.is_multiple_of(193) {
            clearing.push((hash, cell));
        }
    }

    woodland.sort_unstable_by_key(|&(h, _)| h);
    clearing.sort_unstable_by_key(|&(h, _)| h);

    let mut chosen = Vec::with_capacity(MUSHROOM_CAP);
    let mut used = BTreeSet::new();
    for (bucket, limit) in [(woodland, 78_usize), (clearing, MUSHROOM_CAP)] {
        for (hash, cell) in bucket.into_iter().take(limit) {
            if chosen.len() >= MUSHROOM_CAP {
                break;
            }
            if used.insert(cell) {
                chosen.push((cell, hash));
            }
        }
    }
    chosen
}

fn collect_gnome_spots(
    grid: &WorldGrid,
    house_pos: Vec2,
    occupied: &BTreeSet<CellCoord>,
) -> Vec<(CellCoord, u32, bool)> {
    let mut yard_candidates = Vec::new();
    let mut grove_candidates = Vec::new();

    for cell in grid.cells() {
        if grid.ground(cell) != TerrainKind::Grass
            || grid.feature(cell).is_some()
            || occupied.contains(&cell)
        {
            continue;
        }
        let hash = cell_hash(cell);
        let pos = Vec2::new(cell.x as f32, cell.y as f32);
        let dist_house = pos.distance(house_pos);
        if (5.0..=18.0).contains(&dist_house) {
            yard_candidates.push((hash, cell));
        } else if has_nearby_tree(grid, cell, 1) && hash.is_multiple_of(17) {
            grove_candidates.push((hash, cell));
        }
    }

    yard_candidates.sort_unstable_by_key(|&(h, _)| h);
    grove_candidates.sort_unstable_by_key(|&(h, _)| h);

    let mut placed_positions: Vec<Vec2> = Vec::with_capacity(GNOME_CAP);
    let mut result = Vec::with_capacity(GNOME_CAP);

    let push_spaced = |candidates: Vec<(u32, CellCoord)>,
                       min_dist: f32,
                       target_total: usize,
                       is_yard: bool,
                       placed: &mut Vec<Vec2>,
                       out: &mut Vec<(CellCoord, u32, bool)>| {
        for (hash, cell) in candidates {
            if out.len() >= target_total {
                break;
            }
            let pos = Vec2::new(cell.x as f32, cell.y as f32);
            if placed.iter().all(|&other| pos.distance(other) >= min_dist) {
                placed.push(pos);
                out.push((cell, hash, is_yard));
            }
        }
    };

    push_spaced(
        yard_candidates,
        3.5,
        7,
        true,
        &mut placed_positions,
        &mut result,
    );
    push_spaced(
        grove_candidates,
        8.5,
        GNOME_CAP,
        false,
        &mut placed_positions,
        &mut result,
    );
    result
}

fn spawn_spring_daffodils(
    commands: &mut Commands,
    grid: &WorldGrid,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    house_pos: Vec2,
) {
    let mesh = meshes.add(daffodil_cluster_mesh());
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.78,
        reflectance: 0.14,
        double_sided: true,
        cull_mode: None,
        ..default()
    });

    for (cell, hash) in collect_daffodil_cells(grid, house_pos) {
        let base_scale = 0.85 + ((hash >> 8) % 5) as f32 * 0.10;
        let yaw = ((hash >> 4) % 16) as f32 * TAU / 16.0;
        let base_rotation = Quat::from_rotation_y(yaw);
        let ox = (((hash >> 16) & 7) as f32 - 3.5) * 0.055;
        let oz = (((hash >> 24) & 7) as f32 - 3.5) * 0.055;
        let wx = cell.x as f32 + ox;
        let wz = cell.y as f32 + oz;
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_xyz(wx, MEADOW_Y, wz)
                .with_rotation(base_rotation)
                .with_scale(Vec3::ZERO),
            Visibility::Hidden,
            SpringBloom {
                cell,
                base_scale,
                base_rotation,
                world_pos: Vec2::new(wx, wz),
                phase: (hash & 255) as f32 * 0.11,
            },
            NotShadowCaster,
        ));
    }
}

fn spawn_autumn_props(
    commands: &mut Commands,
    grid: &WorldGrid,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    house_pos: Vec2,
) {
    let mushroom_mesh = meshes.add(mushroom_cluster_mesh());
    let gnome_green = meshes.add(gnome_mesh());
    let gnome_blue = meshes.add(gnome_variant_mesh(true));
    let prop_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.72,
        reflectance: 0.18,
        ..default()
    });

    let mushrooms = collect_mushroom_cells(grid);
    let occupied: BTreeSet<CellCoord> = mushrooms.iter().map(|&(cell, _)| cell).collect();

    for (cell, hash) in mushrooms {
        let base_scale = 0.86 + ((hash >> 8) % 5) as f32 * 0.11;
        let yaw = ((hash >> 4) % 16) as f32 * TAU / 16.0;
        let base_rotation = Quat::from_rotation_y(yaw);
        let ox = (((hash >> 16) & 7) as f32 - 3.5) * 0.055;
        let oz = (((hash >> 24) & 7) as f32 - 3.5) * 0.055;
        commands.spawn((
            Mesh3d(mushroom_mesh.clone()),
            MeshMaterial3d(prop_mat.clone()),
            Transform::from_xyz(cell.x as f32 + ox, MEADOW_Y, cell.y as f32 + oz)
                .with_rotation(base_rotation)
                .with_scale(Vec3::ZERO),
            Visibility::Hidden,
            AutumnProp {
                cell,
                allow_bare_soil: false,
                base_scale,
                base_rotation,
                phase: (hash & 255) as f32 * 0.13,
            },
            NotShadowCaster,
        ));
    }

    for (idx, (cell, hash, is_yard)) in collect_gnome_spots(grid, house_pos, &occupied)
        .into_iter()
        .enumerate()
    {
        let mesh = if idx.is_multiple_of(2) {
            gnome_green.clone()
        } else {
            gnome_blue.clone()
        };
        let yaw = if is_yard {
            let to_house = house_pos - Vec2::new(cell.x as f32, cell.y as f32);
            to_house.x.atan2(to_house.y) + (((hash >> 4) & 7) as f32 - 3.5) * 0.12
        } else {
            ((hash >> 4) % 16) as f32 * TAU / 16.0
        };
        let base_rotation = Quat::from_rotation_y(yaw);
        let base_scale = 0.96 + ((hash >> 9) % 3) as f32 * 0.08;
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(prop_mat.clone()),
            Transform::from_xyz(cell.x as f32, MEADOW_Y, cell.y as f32)
                .with_rotation(base_rotation)
                .with_scale(Vec3::ZERO),
            Visibility::Hidden,
            AutumnProp {
                cell,
                allow_bare_soil: is_yard,
                base_scale,
                base_rotation,
                phase: (hash & 255) as f32 * 0.19,
            },
            NotShadowCaster,
        ));
    }
}

fn spawn_santa_sleigh(
    commands: &mut Commands,
    grid: &WorldGrid,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    house_pos: Vec2,
) {
    let (sleigh_geo, santa_geo) = sleigh_and_santa_meshes();
    let sleigh_mesh = meshes.add(sleigh_geo);
    let santa_mesh = meshes.add(santa_geo);
    let deer_mesh = meshes.add(reindeer_mesh());
    let leg_mesh = meshes.add(reindeer_leg_mesh());
    let reins_mesh = meshes.add(reindeer_reins_mesh());
    let nose_mesh = meshes.add(rudolph_nose_mesh());
    let sparkle_geo = meshes.add(sparkle_mesh());

    let sleigh_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.48,
        reflectance: 0.36,
        ..default()
    });
    let santa_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.72,
        reflectance: 0.16,
        ..default()
    });
    let deer_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.80,
        reflectance: 0.12,
        ..default()
    });
    let rudolph_nose_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.16, 0.14),
        emissive: LinearRgba::new(4.5, 0.3, 0.2, 1.0),
        perceptual_roughness: 0.20,
        ..default()
    });
    let sparkle_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.92, 0.45),
        emissive: LinearRgba::new(2.8, 2.0, 0.4, 1.0),
        perceptual_roughness: 0.18,
        ..default()
    });

    let center = house_pos + Vec2::new(6.0, 0.0);
    let radii = Vec2::new(
        (grid.width() as f32 * 0.22).clamp(10.0, 34.0),
        (grid.height() as f32 * 0.16).clamp(8.0, 24.0),
    );
    let sleigh = SantaSleigh {
        center,
        radii,
        speed: 0.105,
    };

    commands
        .spawn((
            sleigh,
            Transform::from_xyz(center.x, 6.0, center.y).with_scale(Vec3::ZERO),
            Visibility::Hidden,
            NotShadowCaster,
        ))
        .with_children(|root| {
            root.spawn((
                Mesh3d(sleigh_mesh),
                MeshMaterial3d(sleigh_mat.clone()),
                NotShadowCaster,
            ));
            root.spawn((
                Mesh3d(santa_mesh),
                MeshMaterial3d(santa_mat),
                NotShadowCaster,
            ));
            root.spawn((
                Mesh3d(reins_mesh),
                MeshMaterial3d(sleigh_mat),
                NotShadowCaster,
            ));

            let team = [
                (Vec3::new(0.34, 0.05, 1.35), 0.00_f32, false),
                (Vec3::new(-0.34, 0.05, 1.35), 0.70_f32, false),
                (Vec3::new(0.34, 0.14, 2.45), 1.35_f32, false),
                (Vec3::new(-0.34, 0.14, 2.45), 2.05_f32, true),
            ];
            let s = REINDEER_SCALE;
            for (offset, phase, is_rudolph) in team {
                root.spawn((
                    ReindeerBody {
                        base_offset: offset,
                        phase,
                    },
                    Transform::from_translation(offset),
                    Visibility::Inherited,
                ))
                .with_children(|deer| {
                    deer.spawn((
                        Mesh3d(deer_mesh.clone()),
                        MeshMaterial3d(deer_mat.clone()),
                        NotShadowCaster,
                    ));
                    if is_rudolph {
                        deer.spawn((
                            Mesh3d(nose_mesh.clone()),
                            MeshMaterial3d(rudolph_nose_mat.clone()),
                            Transform::from_translation(rudolph_nose_local_pos()),
                            NotShadowCaster,
                        ));
                    }
                    for side_sign in [-1.0_f32, 1.0] {
                        for &(z, is_hind) in &[(-0.17 * s, true), (0.155 * s, false)] {
                            deer.spawn((
                                ReindeerLeg {
                                    side_sign,
                                    is_hind,
                                    phase,
                                },
                                Mesh3d(leg_mesh.clone()),
                                MeshMaterial3d(deer_mat.clone()),
                                Transform::from_xyz(side_sign * 0.072 * s, 0.324 * s, z),
                                NotShadowCaster,
                            ));
                        }
                    }
                });
            }
        });

    for i in 0..SLEIGH_SPARKLE_COUNT {
        let side = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
        let phase = i as f32 / SLEIGH_SPARKLE_COUNT as f32;
        let drift = Vec3::new(
            (unit_hash(i, 11) - 0.5) * 0.70,
            (unit_hash(i, 23) - 0.3) * 0.45,
            (unit_hash(i, 37) - 0.5) * 0.70,
        );
        let base_scale = 0.75 + unit_hash(i, 41) * 0.65;
        commands.spawn((
            SleighSparkle {
                side,
                phase,
                drift,
                base_scale,
            },
            Mesh3d(sparkle_geo.clone()),
            MeshMaterial3d(sparkle_mat.clone()),
            Transform::from_scale(Vec3::ZERO),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

fn spawn_particles(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    focus: Vec2,
) {
    let double_sided_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.75,
        reflectance: 0.14,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let snow_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        emissive: LinearRgba::new(0.28, 0.34, 0.45, 1.0),
        perceptual_roughness: 0.40,
        reflectance: 0.35,
        ..default()
    });

    let leaf_meshes = [
        [srgb(218, 162, 32), srgb(246, 198, 48), srgb(252, 218, 76)],
        [srgb(206, 112, 24), srgb(236, 142, 36), srgb(248, 174, 58)],
        [srgb(176, 64, 22), srgb(212, 88, 30), srgb(232, 118, 46)],
        [srgb(148, 28, 26), srgb(188, 42, 38), srgb(216, 68, 56)],
    ]
    .map(|cols| meshes.add(leaf_particle_mesh(cols)));

    for i in 0..FALLING_LEAF_COUNT {
        let motion = ParticleMotion {
            anchor: focus
                + Vec2::new(
                    (unit_hash(i, 101) - 0.5) * PARTICLE_HALF_SPAN * 2.0,
                    (unit_hash(i, 103) - 0.5) * PARTICLE_HALF_SPAN * 2.0,
                ),
            y: MEADOW_Y + 0.15 + unit_hash(i, 107) * (5.5 - MEADOW_Y - 0.15),
            fall_speed: 0.58 + unit_hash(i, 109) * 0.42,
            drift: Vec2::new(
                0.42 + unit_hash(i, 113) * 0.45,
                -0.25 + (unit_hash(i, 127) - 0.5) * 0.38,
            ),
            base_scale: 0.90 + unit_hash(i, 131) * 0.48,
            phase: unit_hash(i, 137) * TAU,
        };
        commands.spawn((
            FallingLeaf(motion),
            Mesh3d(leaf_meshes[i % leaf_meshes.len()].clone()),
            MeshMaterial3d(double_sided_mat.clone()),
            Transform::from_scale(Vec3::ZERO),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }

    let snow_mesh = meshes.add(snowflake_mesh());
    for i in 0..SNOWFLAKE_COUNT {
        let motion = ParticleMotion {
            anchor: focus
                + Vec2::new(
                    (unit_hash(i, 211) - 0.5) * PARTICLE_HALF_SPAN * 2.0,
                    (unit_hash(i, 223) - 0.5) * PARTICLE_HALF_SPAN * 2.0,
                ),
            y: MEADOW_Y + 0.15 + unit_hash(i, 227) * (6.5 - MEADOW_Y - 0.15),
            fall_speed: 0.65 + unit_hash(i, 229) * 0.48,
            drift: Vec2::new(
                0.28 + (unit_hash(i, 233) - 0.5) * 0.32,
                -0.18 + (unit_hash(i, 239) - 0.5) * 0.28,
            ),
            base_scale: 0.72 + unit_hash(i, 241) * 0.55,
            phase: unit_hash(i, 251) * TAU,
        };
        commands.spawn((
            Snowflake(motion),
            Mesh3d(snow_mesh.clone()),
            MeshMaterial3d(snow_mat.clone()),
            Transform::from_scale(Vec3::ZERO),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }

    let petal_meshes = [
        meshes.add(petal_particle_mesh(srgb(252, 204, 222), srgb(255, 238, 244))),
        meshes.add(petal_particle_mesh(srgb(252, 212, 68), srgb(255, 238, 128))),
    ];
    for i in 0..SPRING_PETAL_COUNT {
        let motion = ParticleMotion {
            anchor: focus
                + Vec2::new(
                    (unit_hash(i, 307) - 0.5) * PARTICLE_HALF_SPAN * 2.0,
                    (unit_hash(i, 311) - 0.5) * PARTICLE_HALF_SPAN * 2.0,
                ),
            y: MEADOW_Y + 0.15 + unit_hash(i, 313) * (4.8 - MEADOW_Y - 0.15),
            fall_speed: 0.42 + unit_hash(i, 317) * 0.32,
            drift: Vec2::new(
                0.62 + unit_hash(i, 331) * 0.45,
                -0.22 + (unit_hash(i, 337) - 0.5) * 0.35,
            ),
            base_scale: 0.85 + unit_hash(i, 347) * 0.45,
            phase: unit_hash(i, 349) * TAU,
        };
        commands.spawn((
            SpringPetal(motion),
            Mesh3d(petal_meshes[i % petal_meshes.len()].clone()),
            MeshMaterial3d(double_sided_mat.clone()),
            Transform::from_scale(Vec3::ZERO),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

pub(crate) fn spawn(
    commands: &mut Commands,
    grid: &WorldGrid,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let map_center = Vec2::new(grid.width() as f32 * 0.5, grid.height() as f32 * 0.5);
    let house_pos = grid
        .cells()
        .find(|&cell| grid.feature(cell) == Some(CellObject::Building(0)))
        .map(|c| Vec2::new(c.x as f32, c.y as f32))
        .unwrap_or(map_center);

    spawn_spring_daffodils(commands, grid, meshes, materials, house_pos);
    spawn_autumn_props(commands, grid, meshes, materials, house_pos);
    spawn_santa_sleigh(commands, grid, meshes, materials, house_pos);
    spawn_particles(commands, meshes, materials, house_pos);
}

pub(crate) fn update_props(
    time: Res<Time>,
    world: Res<SimWorld>,
    camera: Res<IsoCamera>,
    blend: Res<SeasonBlend>,
    mut spring_blooms: SpringBloomQuery,
    mut autumn_props: AutumnPropQuery,
) {
    let t = time.elapsed_secs();
    let grid = &world.0.grid;
    let spring_raw = blend.weight(Season::Spring);
    let spring_w = smoothstep(spring_raw);
    let sway_active = camera.zoom >= 0.22;

    for (bloom, mut transform, mut visibility) in &mut spring_blooms {
        let cleared = grid.feature(bloom.cell).is_some()
            || grid.field_id(bloom.cell).is_some()
            || grid.ground(bloom.cell) != TerrainKind::Grass;
        if spring_raw <= 0.01 || cleared {
            *visibility = Visibility::Hidden;
            continue;
        }
        *visibility = Visibility::Inherited;
        transform.scale = Vec3::splat(bloom.base_scale * spring_w);
        transform.rotation = if sway_active {
            let wave = (t * 1.9 + bloom.world_pos.x * 0.31 + bloom.world_pos.y * 0.24 + bloom.phase)
                .sin();
            let flutter = (t * 3.8 + bloom.phase * 2.1).sin() * 0.22;
            let tilt = (wave + flutter) * 0.095;
            Quat::from_euler(EulerRot::ZXY, tilt, 0.0, tilt * 0.65) * bloom.base_rotation
        } else {
            bloom.base_rotation
        };
    }

    let autumn_raw = blend.weight(Season::Autumn);
    let autumn_w = smoothstep(autumn_raw);
    for (prop, mut transform, mut visibility) in &mut autumn_props {
        let ground_ok = grid.ground(prop.cell) == TerrainKind::Grass
            || (prop.allow_bare_soil && grid.ground(prop.cell) == TerrainKind::BareSoil);
        let cleared = grid.feature(prop.cell).is_some()
            || grid.field_id(prop.cell).is_some()
            || !ground_ok;
        if autumn_raw <= 0.01 || cleared {
            *visibility = Visibility::Hidden;
            continue;
        }
        *visibility = Visibility::Inherited;
        transform.scale = Vec3::splat(prop.base_scale * autumn_w);
        transform.rotation = if sway_active {
            let sway = (t * 1.45 + prop.phase).sin() * 0.024;
            Quat::from_rotation_z(sway) * prop.base_rotation
        } else {
            prop.base_rotation
        };
    }
}

struct ParticleParams {
    dt: f32,
    elapsed: f32,
    focus: Vec2,
    half_span: f32,
    ceiling: f32,
    weight: f32,
    swirl_amp: f32,
    tumble_speed: f32,
}

fn step_particle(
    p: &mut ParticleMotion,
    transform: &mut Transform,
    visibility: &mut Visibility,
    params: &ParticleParams,
) {
    if params.weight <= 0.02 {
        *visibility = Visibility::Hidden;
        return;
    }
    *visibility = Visibility::Inherited;
    let dt = params.dt.min(0.1);
    p.anchor += p.drift * dt;
    p.anchor.x = wrap_around(p.anchor.x, params.focus.x, params.half_span);
    p.anchor.y = wrap_around(p.anchor.y, params.focus.y, params.half_span);

    let span_y = (params.ceiling - MEADOW_Y).max(0.5);
    p.y -= p.fall_speed * dt;
    if p.y < MEADOW_Y {
        p.y = params.ceiling - (MEADOW_Y - p.y).rem_euclid(span_y);
    }

    let height_frac = ((p.y - MEADOW_Y) / span_y).clamp(0.0, 1.0);
    let envelope = (height_frac * 6.0).min(1.0) * ((1.0 - height_frac) * 6.0).min(1.0);
    let swirl_x = (params.elapsed * 1.45 + p.phase).cos() * params.swirl_amp;
    let swirl_z = (params.elapsed * 1.15 + p.phase * 1.37).sin() * params.swirl_amp;

    transform.translation = Vec3::new(p.anchor.x + swirl_x, p.y, p.anchor.y + swirl_z);
    transform.scale = Vec3::splat(p.base_scale * envelope * smoothstep(params.weight));
    transform.rotation = Quat::from_euler(
        EulerRot::YXZ,
        params.elapsed * params.tumble_speed + p.phase,
        (params.elapsed * 2.3 + p.phase).sin() * 0.75,
        (params.elapsed * 1.8 + p.phase * 1.5).cos() * 0.65,
    );
}

pub(crate) fn update_particles(
    time: Res<Time>,
    camera: Res<IsoCamera>,
    blend: Res<SeasonBlend>,
    mut leaves: LeafQuery,
    mut snow: SnowQuery,
    mut petals: PetalQuery,
) {
    let dt = time.delta_secs();
    let elapsed = time.elapsed_secs();

    let leaf_params = ParticleParams {
        dt,
        elapsed,
        focus: camera.target,
        half_span: PARTICLE_HALF_SPAN,
        ceiling: 5.5,
        weight: blend.weight(Season::Autumn),
        swirl_amp: 0.42,
        tumble_speed: 1.85,
    };
    for (mut leaf, mut transform, mut visibility) in &mut leaves {
        step_particle(&mut leaf.0, &mut transform, &mut visibility, &leaf_params);
    }

    let snow_params = ParticleParams {
        dt,
        elapsed,
        focus: camera.target,
        half_span: PARTICLE_HALF_SPAN,
        ceiling: 6.5,
        weight: blend.weight(Season::Winter),
        swirl_amp: 0.28,
        tumble_speed: 0.85,
    };
    for (mut flake, mut transform, mut visibility) in &mut snow {
        step_particle(&mut flake.0, &mut transform, &mut visibility, &snow_params);
    }

    let petal_params = ParticleParams {
        dt,
        elapsed,
        focus: camera.target,
        half_span: PARTICLE_HALF_SPAN,
        ceiling: 4.8,
        weight: blend.weight(Season::Spring),
        swirl_amp: 0.48,
        tumble_speed: 1.55,
    };
    for (mut petal, mut transform, mut visibility) in &mut petals {
        step_particle(&mut petal.0, &mut transform, &mut visibility, &petal_params);
    }
}

fn sleigh_pose(sleigh: &SantaSleigh, elapsed: f32) -> (Vec3, Quat) {
    let theta = elapsed * sleigh.speed;
    let x = sleigh.center.x + theta.cos() * sleigh.radii.x;
    let z = sleigh.center.y + theta.sin() * sleigh.radii.y;
    let y = 6.0 + (theta * 2.0).sin() * 0.36;
    let dx = -sleigh.radii.x * theta.sin() * sleigh.speed;
    let dz = sleigh.radii.y * theta.cos() * sleigh.speed;
    let dy = 0.36 * 2.0 * (theta * 2.0).cos() * sleigh.speed;
    let horiz = (dx * dx + dz * dz).sqrt().max(1e-4);
    let yaw = dx.atan2(dz);
    let pitch = -(dy / horiz).atan() * 0.55;
    let bank = -0.20;
    let rot =
        Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(bank);
    (Vec3::new(x, y, z), rot)
}

pub(crate) fn update_sleigh(
    time: Res<Time>,
    blend: Res<SeasonBlend>,
    mut sleighs: SleighQuery,
    mut bodies: ReindeerBodyQuery,
    mut legs: ReindeerLegQuery,
    mut sparkles: SparkleQuery,
) {
    // Lively flying-reindeer gallop cadence matched to the sleigh's majestic cruise speed (~2.5-3.6 tiles/s).
    const REINDEER_GALLOP_OMEGA: f32 = 14.8;

    let winter_raw = blend.weight(Season::Winter);
    if winter_raw <= 0.02 {
        for (_, _, mut visibility) in &mut sleighs {
            *visibility = Visibility::Hidden;
        }
        for (_, _, mut visibility) in &mut sparkles {
            *visibility = Visibility::Hidden;
        }
        return;
    }

    let elapsed = time.elapsed_secs();
    let w = smoothstep(winter_raw);

    let mut primary_sleigh: Option<SantaSleigh> = None;
    for (sleigh, mut transform, mut visibility) in &mut sleighs {
        let (pos, rot) = sleigh_pose(sleigh, elapsed);
        transform.translation = pos;
        transform.rotation = rot;
        transform.scale = Vec3::splat(w);
        *visibility = Visibility::Inherited;
        if primary_sleigh.is_none() {
            primary_sleigh = Some(SantaSleigh {
                center: sleigh.center,
                radii: sleigh.radii,
                speed: sleigh.speed,
            });
        }
    }

    for (body, mut transform) in &mut bodies {
        let cycle = elapsed * REINDEER_GALLOP_OMEGA + body.phase;
        let bound_y = cycle.sin() * 0.036;
        let bound_pitch = cycle.cos() * 0.085;
        transform.translation = body.base_offset + Vec3::Y * bound_y;
        transform.rotation = Quat::from_rotation_x(bound_pitch);
    }

    for (leg, mut transform) in &mut legs {
        let phase_shift = if leg.is_hind { PI * 0.90 } else { 0.0 };
        let stride =
            (elapsed * REINDEER_GALLOP_OMEGA + leg.phase + phase_shift + leg.side_sign * 0.22)
                .sin();
        let rest_bias = if leg.is_hind { -0.14 } else { 0.16 };
        transform.rotation = Quat::from_rotation_x(stride * 0.66 + rest_bias);
    }

    if let Some(sleigh) = primary_sleigh {
        for (sparkle, mut transform, mut visibility) in &mut sparkles {
            let age = (elapsed * 0.78 + sparkle.phase).fract();
            let (trail_pos, trail_rot) = sleigh_pose(&sleigh, elapsed - age * 1.15);
            let tail_offset = Vec3::new(sparkle.side * 0.31, 0.08, -0.76) * w;
            let bob = (elapsed * 6.0 + sparkle.phase * 12.0).sin() * 0.06;
            transform.translation =
                trail_pos + trail_rot * tail_offset + sparkle.drift * age + Vec3::Y * bob;
            let twinkle = 0.55 + 0.45 * (elapsed * 9.0 + sparkle.phase * 19.0).sin().abs();
            let fade = (age * 7.0).min(1.0) * (1.0 - age).powf(1.25);
            transform.scale = Vec3::splat(sparkle.base_scale * twinkle * fade * w);
            transform.rotation = Quat::from_rotation_y(elapsed * 2.8 + sparkle.phase * TAU)
                * Quat::from_rotation_x(elapsed * 1.9);
            *visibility = Visibility::Inherited;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::mesh::VertexAttributeValues;

    fn assert_valid_mesh(mesh: &Mesh, label: &str) -> (Vec3, Vec3) {
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("{label}: missing positions");
        };
        let Some(VertexAttributeValues::Float32x3(normals)) =
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("{label}: missing normals");
        };
        let Some(VertexAttributeValues::Float32x4(colors)) =
            mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("{label}: missing colors");
        };
        let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("{label}: missing uvs");
        };
        assert!(
            !positions.is_empty() && positions.len().is_multiple_of(3),
            "{label}: invalid triangle count ({})",
            positions.len()
        );
        assert_eq!(positions.len(), normals.len(), "{label}: normal count mismatch");
        assert_eq!(positions.len(), colors.len(), "{label}: color count mismatch");
        assert_eq!(positions.len(), uvs.len(), "{label}: uv count mismatch");

        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for (i, p) in positions.iter().enumerate() {
            let pos = Vec3::from_array(*p);
            assert!(pos.is_finite(), "{label}: non-finite position at {i}");
            min = min.min(pos);
            max = max.max(pos);
        }
        for (i, n) in normals.iter().enumerate() {
            let len = Vec3::from_array(*n).length();
            assert!(
                (0.95..=1.05).contains(&len),
                "{label}: non-unit normal at {i}: {len}"
            );
        }
        for (i, uv) in uvs.iter().enumerate() {
            assert!(
                uv[0].is_finite() && uv[1].is_finite(),
                "{label}: non-finite uv at {i}"
            );
        }
        (min, max)
    }

    #[test]
    fn seasonal_ground_props_are_valid_organic_and_grounded() {
        let daffodil = daffodil_cluster_mesh();
        let (d_min, d_max) = assert_valid_mesh(&daffodil, "daffodil_cluster");
        assert!(
            (-1e-4..=0.01).contains(&d_min.y),
            "daffodil not grounded: min_y={}",
            d_min.y
        );
        let d_span = d_max - d_min;
        assert!(
            d_span.x > 0.14 && d_span.y > 0.25 && d_span.z > 0.14,
            "daffodil too small/flat: {d_span:?}"
        );

        let mushroom = mushroom_cluster_mesh();
        let (m_min, m_max) = assert_valid_mesh(&mushroom, "mushroom_cluster");
        assert!(
            (-1e-4..=0.01).contains(&m_min.y),
            "mushroom not grounded: min_y={}",
            m_min.y
        );
        let m_span = m_max - m_min;
        assert!(
            m_span.x > 0.16 && m_span.y > 0.20 && m_span.z > 0.16,
            "mushroom too small/flat: {m_span:?}"
        );

        for (label, mesh) in [
            ("gnome_green", gnome_mesh()),
            ("gnome_blue", gnome_variant_mesh(true)),
        ] {
            let (g_min, g_max) = assert_valid_mesh(&mesh, label);
            assert!(
                (-1e-4..=0.01).contains(&g_min.y),
                "{label} not grounded: min_y={}",
                g_min.y
            );
            assert!(
                (0.34..=0.42).contains(&g_max.y),
                "{label} expected height ~0.38, got {}",
                g_max.y
            );
        }
    }

    #[test]
    fn sleigh_santa_reindeer_and_particles_are_valid_3d_meshes() {
        let (sleigh, santa) = sleigh_and_santa_meshes();
        let (sl_min, sl_max) = assert_valid_mesh(&sleigh, "sleigh");
        assert!((sl_max - sl_min).z > 1.2, "sleigh too short");
        let (sa_min, sa_max) = assert_valid_mesh(&santa, "santa");
        assert!(sa_max.y > sa_min.y + 0.6, "santa height too small");

        let reindeer = reindeer_mesh();
        let (r_min, r_max) = assert_valid_mesh(&reindeer, "reindeer");
        assert!(r_max.y > r_min.y + 0.5, "reindeer height too small");
        assert_valid_mesh(&reindeer_leg_mesh(), "reindeer_leg");
        assert_valid_mesh(&reindeer_reins_mesh(), "reindeer_reins");
        assert_valid_mesh(&rudolph_nose_mesh(), "rudolph_nose");

        assert_valid_mesh(
            &leaf_particle_mesh([srgb(218, 162, 32), srgb(246, 198, 48), srgb(252, 218, 76)]),
            "leaf_particle",
        );
        assert_valid_mesh(
            &petal_particle_mesh(srgb(252, 204, 222), srgb(255, 238, 244)),
            "petal_particle",
        );
        assert_valid_mesh(&snowflake_mesh(), "snowflake");
        assert_valid_mesh(&sparkle_mesh(), "sparkle");
    }

    #[test]
    fn wrap_around_keeps_particles_inside_camera_window() {
        for focus in [-12.5_f32, 0.0, 96.0, 185.3] {
            for raw in [-45.0_f32, focus - 19.5, focus, focus + 19.5, 240.0] {
                let wrapped = wrap_around(raw, focus, PARTICLE_HALF_SPAN);
                assert!(
                    wrapped >= focus - PARTICLE_HALF_SPAN - 1e-5
                        && wrapped <= focus + PARTICLE_HALF_SPAN + 1e-5,
                    "wrapped {wrapped} outside [{focus} - {PARTICLE_HALF_SPAN}, {focus} + {PARTICLE_HALF_SPAN}]"
                );
            }
        }
        assert_eq!(smoothstep(-0.5), 0.0);
        assert_eq!(smoothstep(1.5), 1.0);
        assert!((smoothstep(0.5) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn spawn_populates_expected_seasonal_props_particles_and_sleigh() {
        let world_state = sf3k_sim::WorldGen {
            seed: 1,
            style: sf3k_sim::TerrainStyle::Rolling,
        }
        .generate();

        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>();
        let grid = world_state.grid.clone();
        app.add_systems(
            Startup,
            move |mut commands: Commands,
                  mut meshes: ResMut<Assets<Mesh>>,
                  mut materials: ResMut<Assets<StandardMaterial>>| {
                spawn(&mut commands, &grid, &mut meshes, &mut materials);
            },
        );
        app.update();

        let world = app.world_mut();
        let spring_count = world.query::<&SpringBloom>().iter(world).count();
        let autumn_count = world.query::<&AutumnProp>().iter(world).count();
        let leaf_count = world.query::<&FallingLeaf>().iter(world).count();
        let snow_count = world.query::<&Snowflake>().iter(world).count();
        let petal_count = world.query::<&SpringPetal>().iter(world).count();
        let sleigh_count = world.query::<&SantaSleigh>().iter(world).count();
        let leg_count = world.query::<&ReindeerLeg>().iter(world).count();
        let sparkle_count = world.query::<&SleighSparkle>().iter(world).count();

        assert!(
            (220..=280).contains(&spring_count),
            "expected 220..=280 spring blooms, got {spring_count}"
        );
        assert!(
            (125..=135).contains(&autumn_count),
            "expected ~132 autumn props, got {autumn_count}"
        );
        assert_eq!(leaf_count, FALLING_LEAF_COUNT);
        assert_eq!(snow_count, SNOWFLAKE_COUNT);
        assert_eq!(petal_count, SPRING_PETAL_COUNT);
        assert_eq!(sleigh_count, 1);
        assert_eq!(leg_count, 16);
        assert_eq!(sparkle_count, SLEIGH_SPARKLE_COUNT);
    }

    #[test]
    fn seasonal_props_hide_immediately_when_built_over() {
        let mut world_state = sf3k_sim::WorldGen {
            seed: 1,
            style: sf3k_sim::TerrainStyle::Rolling,
        }
        .generate();
        let grid = world_state.grid.clone();

        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<IsoCamera>()
            .insert_resource(SeasonBlend {
                from: Season::Autumn,
                to: Season::Autumn,
                progress: 1.0,
            })
            .insert_resource(SimWorld(world_state.clone()))
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_systems(
                Startup,
                move |mut commands: Commands,
                      mut meshes: ResMut<Assets<Mesh>>,
                      mut materials: ResMut<Assets<StandardMaterial>>| {
                    spawn(&mut commands, &grid, &mut meshes, &mut materials);
                },
            )
            .add_systems(Update, update_props);
        app.update();

        // Pick one visible autumn prop (mushroom or gnome) and build a road right on its cell
        let (target_entity, target_cell) = {
            let w = app.world_mut();
            let mut q = w.query::<(Entity, &AutumnProp, &Visibility)>();
            let (e, p, vis) = q
                .iter(w)
                .find(|(_, _, v)| **v == Visibility::Inherited)
                .expect("expected visible autumn prop");
            assert_eq!(*vis, Visibility::Inherited);
            (e, p.cell)
        };

        world_state
            .grid
            .set_object(target_cell, Some(CellObject::PavedRoad));
        app.world_mut().resource_mut::<SimWorld>().0 = world_state;
        app.update();

        let vis = app.world().get::<Visibility>(target_entity).unwrap();
        assert_eq!(
            *vis,
            Visibility::Hidden,
            "gnome/mushroom must hide when construction is placed on its cell"
        );
    }
}
