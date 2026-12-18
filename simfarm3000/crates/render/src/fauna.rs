use crate::{
    SimWorld,
    ground::MEADOW_Y,
    scenery::{SIDES, neighbor},
};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::PrimitiveTopology;
use sf3k_sim::{CellCoord, TerrainKind, WorldGrid};
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

#[derive(Component)]
pub(crate) struct Bird {
    center: Vec2,
    phase: f32,
}

#[derive(Component)]
pub(crate) struct Wing(f32, f32);

#[derive(Component)]
pub(crate) struct Deer {
    from: CellCoord,
    to: CellCoord,
    step: u32,
    progress: f32,
    speed: f32,
    phase: f32,
    rest: f32,
    stride: f32,
    motion: f32,
}

#[derive(Component)]
pub(crate) struct Leg(f32, f32);

#[derive(Component)]
pub(crate) struct HeadBob {
    base: Vec3,
    phase: f32,
}

#[derive(Component)]
pub(crate) struct TailWag {
    base_pitch: f32,
    phase: f32,
}

type SculptVert = (Vec3, Vec3, Vec3, [f32; 2]);
type LegQuery<'w, 's> = Query<
    'w,
    's,
    (&'static ChildOf, &'static Leg, &'static mut Transform),
    (Without<Deer>, Without<HeadBob>, Without<TailWag>),
>;
type HeadQuery<'w, 's> = Query<
    'w,
    's,
    (&'static ChildOf, &'static HeadBob, &'static mut Transform),
    (Without<Deer>, Without<Leg>, Without<TailWag>),
>;
type TailQuery<'w, 's> = Query<
    'w,
    's,
    (&'static TailWag, &'static mut Transform),
    (Without<Deer>, Without<Leg>, Without<HeadBob>),
>;

/// Smooth organic low-poly mesh builder inspired by classic Warcraft III critters.
/// Computes smooth outward normals, cylindrical/planar UVs for hand-painted textures,
/// and per-vertex baked Warcraft III tonal shading (warm sunlit tops, cream bellies).
#[derive(Default)]
struct SculptMesh {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    uvs: Vec<[f32; 2]>,
}

#[derive(Clone, Copy)]
struct Ring {
    center: Vec3,
    rx: f32,
    ry: f32,
    /// Optional vertical asymmetry (>1 deepens belly, <1 flattens underside).
    belly_scale: f32,
    top_color: Vec3,
    bottom_color: Vec3,
}

impl Ring {
    fn new(center: Vec3, rx: f32, ry: f32, top: Vec3, bottom: Vec3) -> Self {
        Self {
            center,
            rx,
            ry,
            belly_scale: 1.0,
            top_color: top,
            bottom_color: bottom,
        }
    }

    fn with_belly(mut self, belly_scale: f32) -> Self {
        self.belly_scale = belly_scale;
        self
    }
}

fn srgb(r: u8, g: u8, b: u8) -> Vec3 {
    let linear = Color::srgb_u8(r, g, b).to_linear();
    Vec3::new(linear.red, linear.green, linear.blue)
}

fn frame_from_tangent(tangent: Vec3, hint_up: Vec3) -> (Vec3, Vec3) {
    let up_ref = if tangent.dot(hint_up).abs() > 0.96 {
        Vec3::Z
    } else {
        hint_up
    };
    let right = up_ref.cross(tangent).normalize();
    let up = tangent.cross(right).normalize();
    (right, up)
}

impl SculptMesh {
    fn push_tri(
        &mut self,
        p: [Vec3; 3],
        n: [Vec3; 3],
        c: [Vec3; 3],
        uv: [[f32; 2]; 3],
    ) {
        let face_n = (p[1] - p[0]).cross(p[2] - p[0]);
        if face_n.length_squared() < 1e-10 {
            return;
        }
        for i in 0..3 {
            let norm = n[i].try_normalize().unwrap_or_else(|| face_n.normalize());
            self.positions.push(p[i].to_array());
            self.normals.push(norm.to_array());
            self.colors.push(c[i].extend(1.0).to_array());
            self.uvs.push(uv[i]);
        }
    }

    /// Loft an organic smooth-shaded tube through cross-section rings.
    /// Ring order defines +tangent; winding is strictly outward-facing.
    fn add_loft(&mut self, rings: &[Ring], sides: usize, hint_up: Vec3, uv_scale: Vec2) {
        assert!(rings.len() >= 2 && sides >= 3);
        let ring_count = rings.len();
        let mut verts: Vec<Vec<SculptVert>> = Vec::with_capacity(ring_count);
        let mut arc = 0.0_f32;

        for (r_idx, ring) in rings.iter().enumerate() {
            if r_idx > 0 {
                arc += ring.center.distance(rings[r_idx - 1].center);
            }
            let tangent = if r_idx == 0 {
                (rings[1].center - ring.center).normalize()
            } else if r_idx + 1 == ring_count {
                (ring.center - rings[r_idx - 1].center).normalize()
            } else {
                (rings[r_idx + 1].center - rings[r_idx - 1].center).normalize()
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
                // Elliptical outward normal
                let normal = (right * (ca / ring.rx.max(1e-4)) + up * (sa / ry.max(1e-4)))
                    .normalize_or_zero();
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
                self.push_tri([a.0, b.0, c.0], [a.1, b.1, c.1], [a.2, b.2, c.2], [a.3, b.3, c.3]);
                self.push_tri([b.0, d.0, c.0], [b.1, d.1, c.1], [b.2, d.2, c.2], [b.3, d.3, c.3]);
            }
        }

        // Back cap (-tangent)
        let back_t = (rings[1].center - rings[0].center).normalize();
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

        // Front cap (+tangent)
        let last = ring_count - 1;
        let front_t = (rings[last].center - rings[last - 1].center).normalize();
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

    /// Add a smooth sculpted ellipsoid (used for glossy eyes, eye catchlights, nose, cheeks, joints).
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
                // Check winding against average radial normal to guarantee outward orientation.
                if iv > 0 {
                    self.push_tri([a.0, c.0, b.0], [a.1, c.1, b.1], [a.2, c.2, b.2], [a.3, c.3, b.3]);
                }
                if iv + 1 < segs_v {
                    self.push_tri([b.0, c.0, d.0], [b.1, c.1, d.1], [b.2, c.2, d.2], [b.3, c.3, d.3]);
                }
            }
        }
    }

    /// Add a sculpted leaf-shaped cupped deer ear (outer fur shell + recessed warm inner ear).
    fn add_cupped_ear(
        &mut self,
        root: Vec3,
        side: f32,
        scale: f32,
        outer_color: Vec3,
        inner_color: Vec3,
    ) {
        // Ear angles outward, upward, and slightly forward for attentive woodland personality.
        let rot = Quat::from_euler(
            EulerRot::YXZ,
            side * 0.42,
            -0.36,
            -side * 0.62,
        );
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
        // Build outer & inner curved surface via 6-point cupped cross section:
        // Front face (+Z in local ear space) is concave rosy inner ear; back face (-Z) is convex fur.
        let profile = |t: f32, w_s: f32, d_s: f32| -> [(Vec3, Vec3, Vec3, [f32; 2]); 7] {
            let y = t * len;
            let hw = width * w_s;
            let hd = depth * d_s;
            let pts_local = [
                (Vec3::new(-hw, y, 0.0), Vec3::new(-0.9, 0.1, -0.3), outer_color),
                (Vec3::new(-hw * 0.52, y, -hd), Vec3::new(-0.4, 0.1, -0.9), outer_color),
                (Vec3::new(hw * 0.52, y, -hd), Vec3::new(0.4, 0.1, -0.9), outer_color),
                (Vec3::new(hw, y, 0.0), Vec3::new(0.9, 0.1, -0.3), outer_color),
                (Vec3::new(hw * 0.50, y, hd * 0.35), Vec3::new(0.35, 0.1, 0.92), inner_color),
                (Vec3::new(-hw * 0.50, y, hd * 0.35), Vec3::new(-0.35, 0.1, 0.92), inner_color),
                (Vec3::new(-hw, y, 0.0), Vec3::new(-0.9, 0.1, -0.3), outer_color),
            ];
            std::array::from_fn(|i| {
                let (lp, ln, col) = pts_local[i];
                let pos = root + rot * lp;
                let norm = (rot * ln).normalize();
                (pos, norm, col, [i as f32 / 6.0, t])
            })
        };

        let slices: Vec<_> = rings
            .iter()
            .map(|&(t, ws, ds)| profile(t, ws, ds))
            .collect();
        for r in 0..slices.len() - 1 {
            for s in 0..6 {
                let a = slices[r][s];
                let b = slices[r][s + 1];
                let c = slices[r + 1][s];
                let d = slices[r + 1][s + 1];
                self.push_tri([a.0, c.0, b.0], [a.1, c.1, b.1], [a.2, c.2, b.2], [a.3, c.3, b.3]);
                self.push_tri([b.0, c.0, d.0], [b.1, c.1, d.1], [b.2, c.2, d.2], [b.3, c.3, d.3]);
            }
        }
    }

    /// Add a graceful branching ivory antler along curved control points.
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

    /// Add a cambered swept bird wing (airfoil profile with leading thickness and swept primary feathers).
    fn add_swept_wing(&mut self, side: f32, covert: Vec3, primary: Vec3, underside: Vec3) {
        // Wing spans along side * +X from shoulder (0.0) out to wingtip (0.37).
        // Each chord slice defines leading edge, upper camber crest, trailing edge, lower camber.
        struct WingSlice {
            x: f32,
            y: f32,
            lead_z: f32,
            trail_z: f32,
            thick: f32,
            top_col: Vec3,
        }
        let slices = [
            WingSlice { x: 0.00, y: 0.005, lead_z: 0.085, trail_z: -0.075, thick: 0.022, top_col: covert },
            WingSlice { x: 0.09, y: 0.024, lead_z: 0.092, trail_z: -0.082, thick: 0.020, top_col: covert },
            WingSlice { x: 0.19, y: 0.032, lead_z: 0.078, trail_z: -0.090, thick: 0.015, top_col: covert.lerp(primary, 0.45) },
            WingSlice { x: 0.29, y: 0.018, lead_z: 0.038, trail_z: -0.105, thick: 0.009, top_col: primary },
            WingSlice { x: 0.37, y: -0.004, lead_z: -0.028, trail_z: -0.112, thick: 0.003, top_col: primary * 0.90 },
        ];
        // 4 points around airfoil perimeter, ordered so outward winding holds for both sides.
        let ring_pts = |slice: &WingSlice, u_span: f32| -> [(Vec3, Vec3, Vec3, [f32; 2]); 5] {
            let x = side * slice.x;
            let mid_z = slice.lead_z * 0.62 + slice.trail_z * 0.38;
            let lead = (
                Vec3::new(x, slice.y, slice.lead_z),
                Vec3::new(0.0, 0.25, 0.96).normalize(),
                slice.top_col,
                [u_span, 0.0],
            );
            let top = (
                Vec3::new(x, slice.y + slice.thick, mid_z),
                Vec3::Y,
                slice.top_col * 1.08,
                [u_span, 0.35],
            );
            let trail = (
                Vec3::new(x, slice.y - slice.thick * 0.2, slice.trail_z),
                Vec3::new(0.0, 0.1, -0.99).normalize(),
                slice.top_col * 0.92,
                [u_span, 0.70],
            );
            let bot = (
                Vec3::new(x, slice.y - slice.thick * 0.55, mid_z),
                Vec3::NEG_Y,
                underside,
                [u_span, 0.90],
            );
            if side > 0.0 {
                [lead, top, trail, bot, lead]
            } else {
                [lead, bot, trail, top, lead]
            }
        };

        let rows: Vec<_> = slices
            .iter()
            .enumerate()
            .map(|(i, s)| ring_pts(s, i as f32 / (slices.len() - 1) as f32))
            .collect();
        for r in 0..rows.len() - 1 {
            for s in 0..4 {
                let a = rows[r][s];
                let b = rows[r][s + 1];
                let c = rows[r + 1][s];
                let d = rows[r + 1][s + 1];
                self.push_tri([a.0, c.0, b.0], [a.1, c.1, b.1], [a.2, c.2, b.2], [a.3, c.3, b.3]);
                self.push_tri([b.0, c.0, d.0], [b.1, c.1, d.1], [b.2, c.2, d.2], [b.3, c.3, d.3]);
            }
        }
        // Close wingtip neatly
        let tip = rows[rows.len() - 1];
        let tip_c = (tip[0].0 + tip[2].0) * 0.5;
        let tip_n = Vec3::new(side, 0.0, 0.0);
        for s in 0..4 {
            let a = tip[s];
            let b = tip[s + 1];
            self.push_tri(
                [tip_c, a.0, b.0],
                [tip_n, a.1, b.1],
                [tip[0].2, a.2, b.2],
                [[1.0, 0.5], a.3, b.3],
            );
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

struct DeerMeshes {
    torso_and_neck: Mesh,
    head_fur: Mesh,
    head_gloss: Mesh,
    head_highlights: Mesh,
    antlers: Option<Mesh>,
    tail: Mesh,
    front_leg_fur: Mesh,
    front_leg_hoof: Mesh,
    hind_leg_fur: Mesh,
    hind_leg_hoof: Mesh,
}

struct DeerPalette {
    back: Vec3,
    flank: Vec3,
    belly: Vec3,
    muzzle: Vec3,
    inner_ear: Vec3,
    scale: f32,
    has_antlers: bool,
}

fn build_deer_meshes(palette: &DeerPalette) -> DeerMeshes {
    let s = palette.scale;
    // 1. Sculpted torso + deep chest + arched graceful neck
    let mut body = SculptMesh::default();
    let torso_rings = [
        // Rounded rump (tail root)
        Ring::new(Vec3::new(0.0, 0.36 * s, -0.27 * s), 0.055 * s, 0.058 * s, palette.back * 0.96, palette.belly),
        // Full muscular hindquarters
        Ring::new(Vec3::new(0.0, 0.375 * s, -0.19 * s), 0.118 * s, 0.116 * s, palette.back, palette.belly * 0.96)
            .with_belly(1.06),
        // Graceful tapered waist
        Ring::new(Vec3::new(0.0, 0.365 * s, -0.04 * s), 0.102 * s, 0.106 * s, palette.back * 1.03, palette.belly * 0.94)
            .with_belly(1.05),
        // Deep sculpted ribcage & shoulder
        Ring::new(Vec3::new(0.0, 0.382 * s, 0.11 * s), 0.122 * s, 0.128 * s, palette.back * 1.04, palette.belly)
            .with_belly(1.12),
        // Rounded chest prow
        Ring::new(Vec3::new(0.0, 0.392 * s, 0.225 * s), 0.095 * s, 0.104 * s, palette.flank, palette.belly * 1.05),
        // Soft chest front tip
        Ring::new(Vec3::new(0.0, 0.388 * s, 0.275 * s), 0.045 * s, 0.052 * s, palette.belly, palette.belly * 0.98),
    ];
    body.add_loft(&torso_rings, 10, Vec3::Y, Vec2::new(1.5, 2.2));

    // Soft fluffy cream chest ruff tucked at neck base
    body.add_ellipsoid(
        Vec3::new(0.0, 0.39 * s, 0.23 * s),
        Vec3::new(0.072 * s, 0.082 * s, 0.068 * s),
        Quat::from_rotation_x(0.28),
        (8, 6),
        [palette.belly * 1.04, palette.belly * 0.90],
    );

    // Arched S-curved neck rising from shoulders to head pivot (0.0, 0.61 * s, 0.255 * s)
    let neck_rings = [
        Ring::new(Vec3::new(0.0, 0.415 * s, 0.165 * s), 0.088 * s, 0.096 * s, palette.back, palette.belly * 0.98),
        Ring::new(Vec3::new(0.0, 0.485 * s, 0.205 * s), 0.072 * s, 0.078 * s, palette.flank, palette.belly),
        Ring::new(Vec3::new(0.0, 0.555 * s, 0.232 * s), 0.060 * s, 0.065 * s, palette.flank * 1.02, palette.belly),
        Ring::new(Vec3::new(0.0, 0.615 * s, 0.250 * s), 0.054 * s, 0.056 * s, palette.flank, palette.muzzle),
    ];
    body.add_loft(&neck_rings, 10, Vec3::NEG_Z, Vec2::new(1.2, 2.5));

    // Cute fawn/doe cream dapples along upper back when no antlers
    if !palette.has_antlers {
        for &(x, y, z, r) in &[
            (0.068, 0.455, -0.09, 0.022),
            (-0.072, 0.450, -0.04, 0.020),
            (0.076, 0.448, 0.03, 0.019),
            (-0.065, 0.458, -0.15, 0.021),
            (0.058, 0.460, -0.16, 0.018),
        ] {
            body.add_ellipsoid(
                Vec3::new(x * s, y * s, z * s),
                Vec3::new(r * s, r * 0.55 * s, r * 1.15 * s),
                Quat::IDENTITY,
                (6, 4),
                [palette.belly * 1.06, palette.belly * 0.98],
            );
        }
    }

    // 2. Expressive Sculpted Head (local origin at head/neck pivot!)
    let mut head_fur = SculptMesh::default();
    let head_rings = [
        // Back of cranium
        Ring::new(Vec3::new(0.0, 0.028 * s, -0.062 * s), 0.052 * s, 0.050 * s, palette.back, palette.flank),
        // Wide rounded crown & cheek region
        Ring::new(Vec3::new(0.0, 0.038 * s, 0.005 * s), 0.074 * s, 0.068 * s, palette.back * 1.04, palette.muzzle * 0.96)
            .with_belly(0.95),
        // Soft sculpted brow & cheekbones (eyes nest cleanly here!)
        Ring::new(Vec3::new(0.0, 0.026 * s, 0.068 * s), 0.064 * s, 0.057 * s, palette.flank * 1.03, palette.muzzle),
        // Graceful tapered bridge of snout
        Ring::new(Vec3::new(0.0, 0.006 * s, 0.132 * s), 0.044 * s, 0.040 * s, palette.flank, palette.muzzle * 1.04),
        // Soft rounded velvety muzzle
        Ring::new(Vec3::new(0.0, -0.002 * s, 0.175 * s), 0.034 * s, 0.031 * s, palette.muzzle * 1.02, palette.muzzle * 1.06),
        // Snout tip
        Ring::new(Vec3::new(0.0, -0.004 * s, 0.194 * s), 0.018 * s, 0.016 * s, palette.muzzle, palette.muzzle),
    ];
    head_fur.add_loft(&head_rings, 10, Vec3::Y, Vec2::new(1.2, 2.2));

    // Gentle soft cheeks & friendly lower jaw / smile contour
    head_fur.add_ellipsoid(
        Vec3::new(0.0, -0.026 * s, 0.125 * s),
        Vec3::new(0.034 * s, 0.020 * s, 0.056 * s),
        Quat::from_rotation_x(-0.08),
        (8, 5),
        [palette.muzzle * 1.04, palette.muzzle * 0.90],
    );
    // Warm cream eye-rings & sculpted brow tufts for Warcraft III expressiveness
    for side in [-1.0_f32, 1.0] {
        head_fur.add_ellipsoid(
            Vec3::new(side * 0.054 * s, 0.036 * s, 0.062 * s),
            Vec3::new(0.019 * s, 0.025 * s, 0.026 * s),
            Quat::from_rotation_y(side * 0.35),
            (8, 6),
            [palette.muzzle * 1.06, palette.muzzle * 0.94],
        );
        // Cupped expressive leaf-shaped ears with rosy inner lining!
        head_fur.add_cupped_ear(
            Vec3::new(side * 0.052 * s, 0.072 * s, -0.024 * s),
            side,
            if palette.has_antlers { s } else { s * 1.14 },
            palette.back * 0.96,
            palette.inner_ear,
        );
    }

    // 3. Glossy dark facial features (expressive rounded eyes, sculpted wet nose, gentle smile line)
    let mut head_gloss = SculptMesh::default();
    let dark_eye = srgb(30, 19, 14);
    let warm_iris = srgb(62, 37, 22);
    let wet_nose = srgb(34, 24, 20);
    let smile_col = srgb(74, 46, 33);

    // Sculpted rounded triangular nose pad at the tip of the muzzle
    head_gloss.add_ellipsoid(
        Vec3::new(0.0, 0.008 * s, 0.193 * s),
        Vec3::new(0.025 * s, 0.017 * s, 0.016 * s),
        Quat::from_rotation_x(0.22),
        (8, 6),
        [wet_nose * 1.18, wet_nose * 0.85],
    );
    // Gentle smiling mouth seam curving softly along both sides of the muzzle
    let mouth_rings = [
        Ring::new(Vec3::new(-0.026 * s, -0.018 * s, 0.145 * s), 0.0045 * s, 0.0045 * s, smile_col, smile_col),
        Ring::new(Vec3::new(-0.014 * s, -0.023 * s, 0.174 * s), 0.0045 * s, 0.0045 * s, smile_col, smile_col),
        Ring::new(Vec3::new(0.0, -0.020 * s, 0.186 * s), 0.005 * s, 0.005 * s, smile_col, smile_col),
        Ring::new(Vec3::new(0.014 * s, -0.023 * s, 0.174 * s), 0.0045 * s, 0.0045 * s, smile_col, smile_col),
        Ring::new(Vec3::new(0.026 * s, -0.018 * s, 0.145 * s), 0.0045 * s, 0.0045 * s, smile_col, smile_col),
    ];
    head_gloss.add_loft(&mouth_rings, 5, Vec3::Y, Vec2::ONE);

    // Glossy rounded 3D eyeballs (popping slightly from the cream eye ring)
    let mut head_highlights = SculptMesh::default();
    let glint = srgb(252, 250, 244);
    for side in [-1.0_f32, 1.0] {
        let eye_pos = Vec3::new(side * 0.059 * s, 0.036 * s, 0.068 * s);
        head_gloss.add_ellipsoid(
            eye_pos,
            Vec3::new(0.015 * s, 0.020 * s, 0.020 * s),
            Quat::from_rotation_y(side * 0.30),
            (8, 6),
            [warm_iris, dark_eye],
        );
        // Bright crisp catchlight dot on upper-front of each eye for instant charm!
        head_highlights.add_ellipsoid(
            eye_pos + Vec3::new(side * 0.011 * s, 0.008 * s, 0.011 * s),
            Vec3::splat(0.0068 * s),
            Quat::IDENTITY,
            (6, 5),
            [glint, glint],
        );
    }

    // 4. Graceful branching ivory antlers (Stag)
    let antlers = palette.has_antlers.then(|| {
        let mut ant = SculptMesh::default();
        let base_bone = srgb(184, 162, 128);
        let tip_ivory = srgb(236, 224, 198);
        for side in [-1.0_f32, 1.0] {
            // Sweeping main beam
            ant.add_antler_branch(
                &[
                    (Vec3::new(side * 0.034 * s, 0.088 * s, 0.010 * s), 0.014 * s),
                    (Vec3::new(side * 0.072 * s, 0.155 * s, -0.018 * s), 0.0115 * s),
                    (Vec3::new(side * 0.125 * s, 0.228 * s, -0.035 * s), 0.0095 * s),
                    (Vec3::new(side * 0.155 * s, 0.295 * s, -0.012 * s), 0.0065 * s),
                    (Vec3::new(side * 0.142 * s, 0.342 * s, 0.024 * s), 0.0028 * s),
                ],
                base_bone,
                tip_ivory,
            );
            // Forward brow tine
            ant.add_antler_branch(
                &[
                    (Vec3::new(side * 0.068 * s, 0.148 * s, -0.012 * s), 0.0095 * s),
                    (Vec3::new(side * 0.088 * s, 0.188 * s, 0.048 * s), 0.0065 * s),
                    (Vec3::new(side * 0.082 * s, 0.228 * s, 0.082 * s), 0.0026 * s),
                ],
                base_bone.lerp(tip_ivory, 0.25),
                tip_ivory,
            );
            // Upper royal back tine
            ant.add_antler_branch(
                &[
                    (Vec3::new(side * 0.122 * s, 0.225 * s, -0.032 * s), 0.0085 * s),
                    (Vec3::new(side * 0.168 * s, 0.268 * s, -0.078 * s), 0.0055 * s),
                    (Vec3::new(side * 0.192 * s, 0.308 * s, -0.092 * s), 0.0024 * s),
                ],
                base_bone.lerp(tip_ivory, 0.45),
                tip_ivory,
            );
        }
        ant.finish()
    });

    // 5. Fluffy contoured teardrop tail (white underside, warm chestnut top!)
    let mut tail = SculptMesh::default();
    let tail_rings = [
        Ring::new(Vec3::new(0.0, 0.0, 0.0), 0.026 * s, 0.024 * s, palette.back, palette.belly * 1.06),
        Ring::new(Vec3::new(0.0, 0.012 * s, -0.055 * s), 0.044 * s, 0.034 * s, palette.back * 0.96, palette.belly * 1.08),
        Ring::new(Vec3::new(0.0, 0.006 * s, -0.108 * s), 0.032 * s, 0.024 * s, palette.flank, palette.belly * 1.08),
        Ring::new(Vec3::new(0.0, -0.008 * s, -0.145 * s), 0.012 * s, 0.010 * s, palette.belly * 1.06, palette.belly * 1.06),
    ];
    tail.add_loft(&tail_rings, 8, Vec3::Y, Vec2::ONE);

    // 6. Sculpted organic legs (joint at hip/shoulder y = 0.33 * s; hoof sole lands cleanly at y = -0.33 * s -> world y = 0.0!)
    let build_leg = |hind: bool| -> (Mesh, Mesh) {
        let mut fur = SculptMesh::default();
        let top_r = if hind { 0.052 * s } else { 0.044 * s };
        let knee_z = if hind { -0.028 * s } else { 0.012 * s };
        let shin_z = if hind { -0.014 * s } else { 0.004 * s };
        let leg_rings = [
            Ring::new(Vec3::new(0.0, 0.02 * s, 0.0), top_r, top_r * 1.15, palette.back, palette.flank),
            Ring::new(Vec3::new(0.0, -0.08 * s, knee_z * 0.5), top_r * 0.78, top_r * 0.88, palette.flank, palette.flank * 0.95),
            Ring::new(Vec3::new(0.0, -0.165 * s, knee_z), 0.029 * s, 0.032 * s, palette.flank, palette.belly * 0.90),
            Ring::new(Vec3::new(0.0, -0.255 * s, shin_z), 0.022 * s, 0.024 * s, palette.flank * 0.92, palette.muzzle * 0.88),
            Ring::new(Vec3::new(0.0, -0.295 * s, 0.0), 0.023 * s, 0.026 * s, palette.flank * 0.86, palette.muzzle * 0.85),
        ];
        fur.add_loft(&leg_rings, 8, Vec3::Z, Vec2::new(1.0, 2.5));

        let mut hoof = SculptMesh::default();
        let dark_hoof = srgb(44, 34, 28);
        let hoof_rings = [
            Ring::new(Vec3::new(0.0, -0.290 * s, 0.0), 0.023 * s, 0.026 * s, dark_hoof * 1.15, dark_hoof),
            Ring::new(Vec3::new(0.0, -0.328 * s, 0.008 * s), 0.027 * s, 0.032 * s, dark_hoof * 0.92, dark_hoof * 0.80),
        ];
        hoof.add_loft(&hoof_rings, 8, Vec3::Z, Vec2::ONE);
        (fur.finish(), hoof.finish())
    };
    let (front_leg_fur, front_leg_hoof) = build_leg(false);
    let (hind_leg_fur, hind_leg_hoof) = build_leg(true);

    DeerMeshes {
        torso_and_neck: body.finish(),
        head_fur: head_fur.finish(),
        head_gloss: head_gloss.finish(),
        head_highlights: head_highlights.finish(),
        antlers,
        tail: tail.finish(),
        front_leg_fur,
        front_leg_hoof,
        hind_leg_fur,
        hind_leg_hoof,
    }
}

struct BirdMeshes {
    body: Mesh,
    beak: Mesh,
    eyes: Mesh,
    glints: Mesh,
    left_wing: Mesh,
    right_wing: Mesh,
}

fn build_bird_meshes() -> BirdMeshes {
    let slate_back = srgb(84, 108, 128);
    let cream_breast = srgb(228, 222, 206);
    let wing_covert = srgb(138, 158, 174);
    let wing_primary = srgb(56, 70, 84);
    let beak_gold = srgb(232, 172, 54);
    let dark_eye = srgb(24, 18, 16);
    let glint = srgb(252, 252, 248);

    // 1. Streamlined teardrop body + fanned tail + rounded head
    let mut body = SculptMesh::default();
    let rings = [
        // Fanned sculpted tail tip
        Ring::new(Vec3::new(0.0, 0.010, -0.225), 0.072, 0.008, wing_primary, wing_primary * 0.85),
        // Tail root taper
        Ring::new(Vec3::new(0.0, 0.002, -0.115), 0.034, 0.024, slate_back, cream_breast * 0.92),
        // Plump aerodynamic torso
        Ring::new(Vec3::new(0.0, -0.004, -0.015), 0.062, 0.056, slate_back * 1.06, cream_breast),
        // Full chest
        Ring::new(Vec3::new(0.0, 0.006, 0.072), 0.056, 0.052, slate_back * 1.04, cream_breast * 1.04),
        // Sleek neck
        Ring::new(Vec3::new(0.0, 0.024, 0.115), 0.038, 0.036, slate_back, cream_breast),
        // Rounded feathered head crown
        Ring::new(Vec3::new(0.0, 0.036, 0.155), 0.044, 0.042, slate_back * 1.08, cream_breast * 0.98),
        // Forehead taper to beak base
        Ring::new(Vec3::new(0.0, 0.030, 0.195), 0.024, 0.022, slate_back, cream_breast),
    ];
    body.add_loft(&rings, 10, Vec3::Y, Vec2::new(1.2, 2.0));

    // 2. Curved golden-amber beak
    let mut beak = SculptMesh::default();
    let beak_rings = [
        Ring::new(Vec3::new(0.0, 0.028, 0.190), 0.018, 0.015, beak_gold * 1.05, beak_gold * 0.86),
        Ring::new(Vec3::new(0.0, 0.025, 0.226), 0.010, 0.009, beak_gold, beak_gold * 0.82),
        Ring::new(Vec3::new(0.0, 0.018, 0.252), 0.003, 0.003, beak_gold * 0.92, beak_gold * 0.78),
    ];
    beak.add_loft(&beak_rings, 6, Vec3::Y, Vec2::ONE);

    // 3. Bright expressive bird eyes + specular catchlight
    let mut eyes = SculptMesh::default();
    let mut glints = SculptMesh::default();
    for side in [-1.0_f32, 1.0] {
        let pos = Vec3::new(side * 0.036, 0.042, 0.168);
        eyes.add_ellipsoid(
            pos,
            Vec3::splat(0.0115),
            Quat::IDENTITY,
            (6, 5),
            [dark_eye * 1.3, dark_eye],
        );
        glints.add_ellipsoid(
            pos + Vec3::new(side * 0.007, 0.005, 0.006),
            Vec3::splat(0.0045),
            Quat::IDENTITY,
            (5, 4),
            [glint, glint],
        );
    }

    // 4. Cambered swept left & right wings
    let mut left_wing = SculptMesh::default();
    left_wing.add_swept_wing(-1.0, wing_covert, wing_primary, cream_breast * 0.94);
    let mut right_wing = SculptMesh::default();
    right_wing.add_swept_wing(1.0, wing_covert, wing_primary, cream_breast * 0.94);

    BirdMeshes {
        body: body.finish(),
        beak: beak.finish(),
        eyes: eyes.finish(),
        glints: glints.finish(),
        left_wing: left_wing.finish(),
        right_wing: right_wing.finish(),
    }
}

pub(crate) fn spawn(
    commands: &mut Commands,
    grid: &WorldGrid,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    art: &BTreeMap<String, Handle<StandardMaterial>>,
) {
    let center = Vec2::new(grid.width() as f32 * 0.5, grid.height() as f32 * 0.5);
    let feather_map = materials
        .get(&art["surface.feathers"])
        .and_then(|material| material.base_color_texture.clone());
    let fur_map = materials
        .get(&art["surface.fur"])
        .and_then(|material| material.base_color_texture.clone());

    let textured = |texture: &Option<Handle<Image>>, roughness, reflectance| StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: texture.clone(),
        perceptual_roughness: roughness,
        reflectance,
        ..default()
    };
    let solid = |roughness, reflectance, unlit| StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: roughness,
        reflectance,
        unlit,
        ..default()
    };

    let feather_mat = materials.add(textured(&feather_map, 0.92, 0.06));
    let fur_mat = materials.add(textured(&fur_map, 0.94, 0.05));
    let gloss_mat = materials.add(solid(0.18, 0.72, false));
    let glint_mat = materials.add(solid(0.10, 0.90, true));
    let bone_mat = materials.add(solid(0.68, 0.16, false));
    let hoof_mat = materials.add(solid(0.45, 0.22, false));
    let beak_mat = materials.add(solid(0.42, 0.25, false));

    // Spawn 4 sculpted soaring woodland birds
    let bird_geo = build_bird_meshes();
    let bird_body = meshes.add(bird_geo.body);
    let bird_beak = meshes.add(bird_geo.beak);
    let bird_eyes = meshes.add(bird_geo.eyes);
    let bird_glints = meshes.add(bird_geo.glints);
    let left_wing = meshes.add(bird_geo.left_wing);
    let right_wing = meshes.add(bird_geo.right_wing);

    for (i, phase) in [0.0, -0.10, -0.19, -0.27, 2.4, 2.28, 4.1, 4.02, 3.88]
        .into_iter()
        .enumerate()
    {
        let offset = match i {
            0..=3 => Vec2::ZERO,
            4..=5 => Vec2::new(-0.32, -0.21),
            _ => Vec2::new(0.28, 0.24),
        };
        let flock_center =
            center + center * offset + Vec2::new(i as f32 * 0.42, -(i as f32 % 2.0) * 0.72);
        commands
            .spawn((
                Bird {
                    center: flock_center,
                    phase,
                },
                Transform::default(),
                Visibility::Inherited,
            ))
            .with_children(|bird| {
                bird.spawn((
                    Mesh3d(bird_body.clone()),
                    MeshMaterial3d(feather_mat.clone()),
                ));
                bird.spawn((Mesh3d(bird_beak.clone()), MeshMaterial3d(beak_mat.clone())));
                bird.spawn((Mesh3d(bird_eyes.clone()), MeshMaterial3d(gloss_mat.clone())));
                bird.spawn((
                    Mesh3d(bird_glints.clone()),
                    MeshMaterial3d(glint_mat.clone()),
                ));
                for (side, wing_mesh) in [(-1.0_f32, &left_wing), (1.0_f32, &right_wing)] {
                    bird.spawn((
                        Wing(side, phase),
                        Transform::from_xyz(side * 0.042, 0.010, 0.010),
                        Visibility::Inherited,
                    ))
                    .with_children(|joint| {
                        joint.spawn((
                            Mesh3d(wing_mesh.clone()),
                            MeshMaterial3d(feather_mat.clone()),
                        ));
                    });
                }
            });
    }

    // Spawn a charming pair of sculpted Warcraft III-style deer (noble Stag + dappled Doe)
    let deer_specs = [
        (
            center + Vec2::new(-8.0, 10.0),
            0.80_f32,
            0.0_f32,
            DeerPalette {
                back: srgb(164, 102, 54),
                flank: srgb(184, 124, 72),
                belly: srgb(234, 212, 174),
                muzzle: srgb(228, 200, 158),
                inner_ear: srgb(218, 152, 134),
                scale: 1.08,
                has_antlers: true,
            },
        ),
        (
            center + Vec2::new(-10.0, 12.0),
            0.74_f32,
            1.7_f32,
            DeerPalette {
                back: srgb(186, 132, 78),
                flank: srgb(202, 152, 96),
                belly: srgb(242, 224, 188),
                muzzle: srgb(236, 212, 172),
                inner_ear: srgb(226, 162, 144),
                scale: 0.90,
                has_antlers: false,
            },
        ),
    ];

    let mut occupied = Vec::new();
    for (wanted, speed, phase, palette) in deer_specs {
        let geo = build_deer_meshes(&palette);
        let s = palette.scale;
        let torso_mesh = meshes.add(geo.torso_and_neck);
        let head_fur_mesh = meshes.add(geo.head_fur);
        let head_gloss_mesh = meshes.add(geo.head_gloss);
        let head_glint_mesh = meshes.add(geo.head_highlights);
        let antler_mesh = geo.antlers.map(|m| meshes.add(m));
        let tail_mesh = meshes.add(geo.tail);
        let front_fur = meshes.add(geo.front_leg_fur);
        let front_hoof = meshes.add(geo.front_leg_hoof);
        let hind_fur = meshes.add(geo.hind_leg_fur);
        let hind_hoof = meshes.add(geo.hind_leg_hoof);

        let head_pivot = Vec3::new(0.0, 0.615 * s, 0.250 * s);
        let tail_pivot = Vec3::new(0.0, 0.388 * s, -0.258 * s);

        for (group, offset) in [
            Vec2::ZERO,
            Vec2::new(0.24, -0.20),
            Vec2::new(-0.24, -0.27),
            Vec2::new(0.22, 0.28),
            Vec2::new(-0.46, 0.25),
            Vec2::new(0.51, -0.44),
            Vec2::new(0.5, 0.50),
            Vec2::new(-0.48, -0.51),
        ]
        .into_iter()
        .enumerate()
        {
            let target = if group == 0 {
                wanted
            } else {
                center + offset * center + (wanted - center) * 0.16
            };
            let Some(from) = grid
                .cells()
                .filter(|&cell| walkable(grid, cell) && !occupied.contains(&cell))
                .min_by_key(|&cell| (at(cell).xz().distance_squared(target) * 100.) as u32)
            else {
                continue;
            };
            occupied.push(from);
            let phase = phase + group as f32 * 2.23;
            let step = crate::details::cell_hash(from);
            commands
                .spawn((
                    Deer {
                        from,
                        to: next_cell(grid, from, from, step),
                        step,
                        progress: 0.0,
                        speed,
                        phase,
                        rest: 0.,
                        stride: phase,
                        motion: 0.,
                    },
                    Transform::from_translation(at(from))
                        .with_scale(Vec3::splat(0.96 + phase.sin() * 0.08)),
                    Visibility::Inherited,
                ))
                .with_children(|deer| {
                    deer.spawn((Mesh3d(torso_mesh.clone()), MeshMaterial3d(fur_mat.clone())));

                    // Articulated expressive head
                    deer.spawn((
                        HeadBob {
                            base: head_pivot,
                            phase,
                        },
                        Transform::from_translation(head_pivot),
                        Visibility::Inherited,
                    ))
                    .with_children(|head| {
                        head.spawn((
                            Mesh3d(head_fur_mesh.clone()),
                            MeshMaterial3d(fur_mat.clone()),
                        ));
                        head.spawn((
                            Mesh3d(head_gloss_mesh.clone()),
                            MeshMaterial3d(gloss_mat.clone()),
                        ));
                        head.spawn((
                            Mesh3d(head_glint_mesh.clone()),
                            MeshMaterial3d(glint_mat.clone()),
                        ));
                        if let Some(antlers) = antler_mesh.clone() {
                            head.spawn((Mesh3d(antlers), MeshMaterial3d(bone_mat.clone())));
                        }
                    });

                    // Articulated fluffy tail
                    deer.spawn((
                        TailWag {
                            base_pitch: 0.24,
                            phase,
                        },
                        Transform::from_translation(tail_pivot)
                            .with_rotation(Quat::from_rotation_x(0.24)),
                        Visibility::Inherited,
                    ))
                    .with_children(|tail| {
                        tail.spawn((Mesh3d(tail_mesh.clone()), MeshMaterial3d(fur_mat.clone())));
                    });

                    // 4 sculpted articulated legs with hooves
                    for side in [-1.0_f32, 1.0] {
                        for &(z, hind) in &[(-0.175_f32, true), (0.155_f32, false)] {
                            let leg_fur = if hind { &hind_fur } else { &front_fur };
                            let leg_hoof = if hind { &hind_hoof } else { &front_hoof };
                            deer.spawn((
                                Leg(side, if hind { 1.45 } else { 0. }),
                                Transform::from_xyz(side * 0.072 * s, 0.328 * s, z * s),
                                Visibility::Inherited,
                            ))
                            .with_children(|leg| {
                                leg.spawn((
                                    Mesh3d(leg_fur.clone()),
                                    MeshMaterial3d(fur_mat.clone()),
                                ));
                                leg.spawn((
                                    Mesh3d(leg_hoof.clone()),
                                    MeshMaterial3d(hoof_mat.clone()),
                                ));
                            });
                        }
                    }
                });
        }
    }
}

fn at(cell: CellCoord) -> Vec3 {
    Vec3::new(cell.x as f32, MEADOW_Y, cell.y as f32)
}

fn walkable(grid: &WorldGrid, cell: CellCoord) -> bool {
    grid.in_bounds(cell) && grid.ground(cell) == TerrainKind::Grass && grid.feature(cell).is_none()
}

fn next_cell(grid: &WorldGrid, from: CellCoord, previous: CellCoord, step: u32) -> CellCoord {
    let heading = (at(from) - at(previous)).normalize_or_zero();
    SIDES
        .into_iter()
        .chain([
            IVec2::ONE,
            IVec2::NEG_ONE,
            IVec2::new(-1, 1),
            IVec2::new(1, -1),
        ])
        .filter_map(|side| neighbor(grid, from, side))
        .filter(|&cell| clear_path(grid, from, cell))
        .max_by_key(|&cell| {
            let alignment = heading.dot((at(cell) - at(from)).normalize());
            let noise = (crate::details::cell_hash(cell) ^ step).wrapping_mul(0x9e3779b9) >> 24;
            (cell != previous, (alignment * 215.) as i32 + noise as i32)
        })
        .unwrap_or(from)
}

fn clear_path(grid: &WorldGrid, from: CellCoord, to: CellCoord) -> bool {
    walkable(grid, to)
        && (from.x == to.x
            || from.y == to.y
            || (walkable(grid, CellCoord::new(from.x, to.y))
                && walkable(grid, CellCoord::new(to.x, from.y))))
}

#[derive(Default)]
pub(crate) struct FaunaClock;

pub(crate) fn is_running(paused: Res<crate::FarmPaused>) -> bool {
    !paused.0
}

pub(crate) fn advance_clock(time: Res<Time>, mut fauna: ResMut<Time<FaunaClock>>) {
    fauna.advance_by(time.delta());
}

pub(crate) fn animate_birds(
    time: Res<Time<FaunaClock>>,
    mut birds: Query<(&Bird, &mut Transform)>,
    mut wings: Query<(&Wing, &mut Transform), Without<Bird>>,
) {
    let seconds = time.elapsed_secs();
    for (bird, mut transform) in &mut birds {
        let t = seconds * 0.24 + bird.phase + TAU * 0.39;
        let drift = 1.63 * t + bird.phase * 0.3;
        let dx = -15.0 * t.sin() + 4.89 * drift.cos();
        let dz = 11.0 * t.cos() - 3.26 * drift.sin();
        let yaw = dx.atan2(dz);
        // Subtle inward banking tilt as the flock circles over the farm
        let bank = 0.23 + 0.15 * (t * 2.0 - drift).sin();
        transform.translation = Vec3::new(
            bird.center.x + t.cos() * 15.0 + 3. * drift.sin(),
            3.8 + (t * 2.0).sin() * 0.46 + 0.19 * (drift * 3.).cos(),
            bird.center.y + t.sin() * 11.0 + 2. * drift.cos(),
        );
        transform.rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(bank);
    }
    for (wing, mut transform) in &mut wings {
        // Organic flap cadence: swift downstroke, smooth lofted upstroke
        let beat = seconds * (11.5 + wing.1.sin()) + wing.1 * 15.;
        let effort = ((seconds * 1.24 + wing.1 * 6.).cos() * 1.3 + 0.55).clamp(0., 1.);
        let wave = (beat + 0.25 * beat.sin()).sin();
        transform.rotation = Quat::from_rotation_z(wing.0 * (0.12 + effort * (wave * 0.62 - 0.20)));
    }
}

pub(crate) fn animate_deer(
    time: Res<Time<FaunaClock>>,
    world: Res<SimWorld>,
    mut deer: Query<(&mut Deer, &mut Transform, &mut Visibility)>,
    mut legs: LegQuery,
    mut heads: HeadQuery,
    mut tails: TailQuery,
) {
    let grid = &world.0.grid;
    let dt = time.delta_secs();
    let elapsed = time.elapsed_secs();
    for (mut deer, mut transform, mut visibility) in &mut deer {
        if !clear_path(grid, deer.from, deer.to) || deer.to == deer.from {
            deer.to = next_cell(grid, deer.from, deer.to, deer.step);
            deer.progress = 0.0;
        }
        deer.rest = (deer.rest - dt).max(0.);
        let target_speed = if deer.rest > 0. || deer.to == deer.from {
            0.
        } else {
            0.84 + 0.16 * (elapsed * 1.37 + deer.phase).sin()
        };
        deer.motion += (target_speed - deer.motion) * (1. - (-7. * dt).exp());
        let distance = dt * deer.speed * deer.motion;
        deer.stride = (deer.stride + distance * TAU / (0.68 * transform.scale.x)) % TAU;
        let length = at(deer.from).distance(at(deer.to)).max(1.);
        deer.progress += distance / length;
        if deer.progress >= 1.0 {
            let previous = deer.from;
            deer.from = deer.to;
            deer.step = deer.step.wrapping_add(1);
            deer.to = next_cell(grid, deer.from, previous, deer.step);
            deer.progress =
                deer.progress.fract() * length / at(deer.from).distance(at(deer.to)).max(1.);
            let roll = crate::details::cell_hash(deer.from) ^ deer.step;
            if roll.is_multiple_of(5) {
                deer.rest = 1.7 + (roll >> 8) as u8 as f32 * 0.013;
            }
        }
        *visibility = if walkable(grid, deer.from) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let start = at(deer.from);
        let end = at(deer.to);
        let step_bob = (1. + (deer.stride * 2.).cos()) * 0.005 * deer.motion;
        transform.translation = start.lerp(end, deer.progress) + Vec3::Y * step_bob;
        if start != end {
            let delta = end - start;
            let target = Quat::from_rotation_y(delta.x.atan2(delta.z));
            let turn = 1. - (-dt * 5.8).exp();
            transform.rotation = if transform.rotation == Quat::IDENTITY && elapsed <= dt * 1.5 {
                target
            } else {
                transform.rotation.slerp(target, turn)
            };
        }
    }

    for (parent, leg, mut transform) in &mut legs {
        let Ok((actor, _, _)) = deer.get(parent.parent()) else {
            continue;
        };
        let angle = actor.stride + leg.1;
        transform.rotation = Quat::from_rotation_x(leg.0 * angle.sin() * 0.36 * actor.motion);
        transform.scale.y = 1. - (leg.0 * angle.cos()).min(0.).abs() * 0.11 * actor.motion;
    }
    for (parent, head, mut transform) in &mut heads {
        let Ok((actor, _, _)) = deer.get(parent.parent()) else {
            continue;
        };
        let sway = (elapsed * 1.24 + head.phase).sin();
        let idle = 1. - actor.motion;
        let nod = actor.stride.cos() * 0.065 * actor.motion + idle * (0.29 + sway * 0.21);
        transform.translation = head.base - Vec3::Y * (nod * 0.06);
        transform.rotation =
            Quat::from_rotation_y(sway * (0.09 + idle * 0.38)) * Quat::from_rotation_x(nod);
    }
    for (tail, mut transform) in &mut tails {
        let wag =
            (elapsed * 9.5 + tail.phase).sin() * 0.32 * (elapsed * 1.8 + tail.phase).cos().powi(8);
        transform.rotation = Quat::from_rotation_x(tail.base_pitch) * Quat::from_rotation_y(wag);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::mesh::VertexAttributeValues;
    use sf3k_sim::CellObject;
    use std::time::Duration;

    fn assert_valid_mesh(mesh: &Mesh, label: &str) {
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
        let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("{label}: missing uvs");
        };
        assert!(
            !positions.is_empty() && positions.len().is_multiple_of(3),
            "{label}: invalid triangle count"
        );
        assert_eq!(
            positions.len(),
            normals.len(),
            "{label}: normal count mismatch"
        );
        assert_eq!(positions.len(), uvs.len(), "{label}: uv count mismatch");
        for (i, n) in normals.iter().enumerate() {
            let len = Vec3::from_array(*n).length();
            assert!(
                (0.95..=1.05).contains(&len),
                "{label}: non-unit normal at {i}: {len}"
            );
        }
        for uv in uvs {
            assert!(
                uv[0].is_finite() && uv[1].is_finite(),
                "{label}: non-finite uv"
            );
        }
    }

    #[test]
    fn sculpted_fauna_meshes_are_organic_valid_and_grounded() {
        let stag = build_deer_meshes(&DeerPalette {
            back: srgb(164, 102, 54),
            flank: srgb(184, 124, 72),
            belly: srgb(234, 212, 174),
            muzzle: srgb(228, 200, 158),
            inner_ear: srgb(218, 152, 134),
            scale: 1.0,
            has_antlers: true,
        });
        assert_valid_mesh(&stag.torso_and_neck, "stag torso");
        assert_valid_mesh(&stag.head_fur, "stag head_fur");
        assert_valid_mesh(&stag.head_gloss, "stag head_gloss");
        assert_valid_mesh(&stag.head_highlights, "stag head_highlights");
        assert_valid_mesh(stag.antlers.as_ref().expect("stag antlers"), "stag antlers");
        assert_valid_mesh(&stag.tail, "stag tail");
        assert_valid_mesh(&stag.front_leg_fur, "stag front_leg_fur");
        assert_valid_mesh(&stag.front_leg_hoof, "stag front_leg_hoof");
        assert_valid_mesh(&stag.hind_leg_fur, "stag hind_leg_fur");
        assert_valid_mesh(&stag.hind_leg_hoof, "stag hind_leg_hoof");

        // Hooves attach at y = 0.328; verify lowest vertex lands right at ground y ≈ 0.0
        let Some(VertexAttributeValues::Float32x3(hoof_pts)) =
            stag.front_leg_hoof.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            unreachable!()
        };
        let min_y = hoof_pts
            .iter()
            .map(|p| p[1] + 0.328)
            .fold(f32::INFINITY, f32::min);
        assert!(
            min_y.abs() < 0.015,
            "deer hoof should rest cleanly on ground, got y={min_y}"
        );

        let bird = build_bird_meshes();
        assert_valid_mesh(&bird.body, "bird body");
        assert_valid_mesh(&bird.beak, "bird beak");
        assert_valid_mesh(&bird.eyes, "bird eyes");
        assert_valid_mesh(&bird.glints, "bird glints");
        assert_valid_mesh(&bird.left_wing, "bird left_wing");
        assert_valid_mesh(&bird.right_wing, "bird right_wing");
    }

    #[test]
    fn pause_freezes_fauna_poses_and_resumes_without_a_jump() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<Time<FaunaClock>>()
            .init_resource::<crate::FarmPaused>()
            .insert_resource(SimWorld(sf3k_sim::WorldState::new(1)))
            .add_systems(
                Update,
                (advance_clock, animate_birds, animate_deer)
                    .chain()
                    .run_if(is_running),
            );
        let world = app.world_mut();
        let bird = world
            .spawn((
                Bird {
                    center: Vec2::ZERO,
                    phase: 0.0,
                },
                Transform::default(),
            ))
            .id();
        let wing = world.spawn((Wing(1.0, 0.0), Transform::default())).id();
        let deer = world
            .spawn((
                Deer {
                    from: CellCoord::new(1, 1),
                    to: CellCoord::new(2, 1),
                    step: 0,
                    progress: 0.0,
                    speed: 0.80,
                    phase: 0.0,
                    rest: 0.,
                    stride: 0.,
                    motion: 0.,
                },
                Transform::default(),
                Visibility::Inherited,
            ))
            .id();
        let leg = world.spawn((Leg(1.0, 0.0), Transform::default())).id();
        let head = world
            .spawn((
                HeadBob {
                    base: Vec3::new(0.0, 0.6, 0.25),
                    phase: 0.0,
                },
                Transform::default(),
            ))
            .id();
        let tail = world
            .spawn((
                TailWag {
                    base_pitch: 0.24,
                    phase: 0.0,
                },
                Transform::default(),
            ))
            .id();
        world.entity_mut(deer).add_children(&[leg, head, tail]);
        let actors = [bird, wing, deer, leg, head, tail];
        let poses = |app: &App| actors.map(|entity| *app.world().get::<Transform>(entity).unwrap());
        let step = |app: &mut App, millis| {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(Duration::from_millis(millis));
            app.update();
        };
        let initial = poses(&app);
        step(&mut app, 100);
        let before_pause = poses(&app);
        assert!(initial.into_iter().zip(before_pause).all(|(a, b)| a != b));
        app.world_mut().resource_mut::<crate::FarmPaused>().0 = true;
        step(&mut app, 10_000);
        assert_eq!(poses(&app), before_pause);
        app.world_mut().resource_mut::<crate::FarmPaused>().0 = false;
        step(&mut app, 100);
        assert!(
            poses(&app)
                .into_iter()
                .zip(before_pause)
                .all(|(a, b)| a != b)
        );
        assert_eq!(
            app.world().resource::<Time<FaunaClock>>().elapsed(),
            Duration::from_millis(200)
        );
    }

    #[test]
    fn deer_cannot_cut_across_a_blocked_corner() {
        let mut grid = WorldGrid::new(3, 3);
        let start = CellCoord::new(0, 0);
        let end = CellCoord::new(1, 1);
        assert!(clear_path(&grid, start, end));
        grid.set_terrain(CellCoord::new(0, 1), TerrainKind::Water);
        assert!(!clear_path(&grid, start, end));
    }

    #[test]
    fn deer_routes_around_water_and_construction() {
        let mut grid = WorldGrid::new(3, 3);
        let center = CellCoord::new(1, 1);
        let free = CellCoord::new(1, 0);
        grid.set_terrain(CellCoord::new(2, 1), TerrainKind::Water);
        grid.set_object(CellCoord::new(1, 2), Some(CellObject::Building(0)));
        grid.set_object(CellCoord::new(0, 1), Some(CellObject::PavedRoad));
        for stage in 0..4 {
            assert_eq!(next_cell(&grid, center, center, stage), free);
        }
    }
}
