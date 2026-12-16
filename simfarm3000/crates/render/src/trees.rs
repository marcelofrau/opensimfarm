use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::PrimitiveTopology;
use sf3k_sim::{CellCoord, TerrainKind, WorldGrid};
use std::f32::consts::TAU;

#[derive(Clone, Copy)]
enum Surface {
    Bark,
    PaleBark,
    PalmBark,
    Leaves,
    Needles,
    Frond,
}

impl Surface {
    fn uv(self, [u, v]: [f32; 2]) -> [f32; 2] {
        let tile = self as usize;
        // Stay inside each 64px swatch so linear filtering never samples its neighbor.
        [
            ((tile % 3) as f32 * 64.0 + 1.5 + u * 61.0) / 192.0,
            ((tile / 3) as f32 * 64.0 + 1.5 + v * 61.0) / 128.0,
        ]
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Tree {
    UmbrellaPine,
    Palm,
    Oak,
    Spruce,
    Birch,
    Eucalyptus,
    Piteco,
    Pine,
    ThreeTierPine,
    Araucaria,
    Ipe,
    Flamboyant,
}

impl Tree {
    pub(crate) const ALL: [Self; 12] = [
        Self::UmbrellaPine,
        Self::Palm,
        Self::Oak,
        Self::Spruce,
        Self::Birch,
        Self::Eucalyptus,
        Self::Piteco,
        Self::Pine,
        Self::ThreeTierPine,
        Self::Araucaria,
        Self::Ipe,
        Self::Flamboyant,
    ];

    pub(crate) fn index(self) -> usize {
        match self {
            Self::UmbrellaPine => 0,
            Self::Palm => 1,
            Self::Oak => 2,
            Self::Spruce => 3,
            Self::Birch => 4,
            Self::Eucalyptus => 5,
            Self::Piteco => 6,
            Self::Pine => 7,
            Self::ThreeTierPine => 8,
            Self::Araucaria => 9,
            Self::Ipe => 10,
            Self::Flamboyant => 11,
        }
    }

    /// Ecological grove placement: groups compatible tree species into regional woodland
    /// stands (conifer & Araucaria forests, broadleaf oak & Brazilian flowering groves,
    /// pale birch/eucalyptus groves, and lush waterside riparian banks).
    pub(crate) fn species_for_cell(grid: &WorldGrid, cell: CellCoord, hash: u32) -> usize {
        let roll = (hash >> 8) % 100;
        // 1. Waterside riparian trees (within 4 cells of river/pond): palms, ipes, birch, eucalyptus & flamboyants
        if near_water_radius(grid, cell, 4) {
            let species = match roll {
                0..=27 => Self::Palm,
                28..=49 => Self::Ipe,
                50..=71 => Self::Birch,
                72..=87 => Self::Eucalyptus,
                _ => Self::Flamboyant,
            };
            return species.index();
        }
        // 2. Smooth organic warped regional grove (~20x20 macro woodland stands)
        let (wx, wy) = warped_grove_coords(cell);
        let grove = region_hash(wx / 20, wy / 20) % 10;
        let species = match grove {
            // 20% Mata de Araucárias (Southern Brazilian Araucaria + Pine stands!)
            0..=1 => match roll {
                0..=54 => Self::Araucaria,
                55..=76 => Self::Pine,
                77..=89 => Self::ThreeTierPine,
                _ => Self::Spruce,
            },
            // 20% Conifer Pine & Spruce Forests (cohesive dark-green / snowy winter stands)
            2..=3 => match roll {
                0..=35 => Self::Pine,
                36..=61 => Self::ThreeTierPine,
                62..=81 => Self::Spruce,
                82..=91 => Self::Araucaria,
                _ => Self::UmbrellaPine,
            },
            // 30% Broadleaf Oak, Ipê & Flamboyant Woods (rich Spring flowers, Autumn colors & bare Winter)
            4..=6 => match roll {
                0..=34 => Self::Oak,
                35..=59 => Self::Ipe,
                60..=76 => Self::Flamboyant,
                77..=90 => Self::Piteco,
                _ => Self::Birch,
            },
            // 20% Pale-Bark Birch, Eucalyptus & Ipê Groves
            7..=8 => match roll {
                0..=41 => Self::Birch,
                42..=73 => Self::Eucalyptus,
                74..=89 => Self::Ipe,
                _ => Self::Oak,
            },
            // 10% Mixed Highland Transition Edge (Araucária + Ipê + Flamboyant + Pine)
            _ => match roll {
                0..=27 => Self::Araucaria,
                28..=54 => Self::Ipe,
                55..=74 => Self::Flamboyant,
                75..=89 => Self::Pine,
                _ => Self::Oak,
            },
        };
        species.index()
    }

    /// Regional foliage palette index (`0..5`) so Spring blossom trees and Autumn
    /// golden/crimson/orange stands naturally cluster into cohesive visual pockets.
    pub(crate) fn grove_deciduous_variant(cell: CellCoord, hash: u32) -> usize {
        let (wx, wy) = warped_grove_coords(cell);
        let regional = (region_hash(wx / 14, wy / 14) % 5) as usize;
        if ((hash >> 3) % 10) < 7 {
            regional
        } else {
            ((hash >> 7) % 5) as usize
        }
    }

    pub(crate) fn meshes(self) -> (Mesh, Mesh, Mesh, Vec3) {
        let (height, lean, thickness, bark, foliage) = match self {
            Self::UmbrellaPine => (2.02, -0.07, 0.13, [119, 88, 59], [87, 124, 66]),
            Self::Palm => (2.41, 0.31, 0.11, [153, 114, 75], [79, 133, 57]),
            Self::Oak => (1.55, -0.10, 0.18, [105, 75, 50], [95, 137, 61]),
            Self::Spruce => (1.44, 0.02, 0.10, [104, 78, 57], [68, 109, 72]),
            Self::Birch => (1.89, 0.10, 0.09, [219, 205, 176], [118, 157, 63]),
            Self::Eucalyptus => (2.28, 0.18, 0.11, [179, 157, 125], [91, 128, 103]),
            Self::Piteco => (1.36, 0.08, 0.14, [132, 100, 60], [103, 148, 67]),
            Self::Pine => (1.05, 0.035, 0.13, [124, 89, 58], [61, 110, 67]),
            Self::ThreeTierPine => (0.88, -0.025, 0.145, [113, 81, 55], [64, 114, 62]),
            Self::Araucaria => (2.42, 0.03, 0.135, [118, 76, 54], [60, 112, 58]),
            Self::Ipe => (1.46, 0.13, 0.15, [96, 74, 56], [96, 140, 62]),
            Self::Flamboyant => (1.22, -0.05, 0.16, [144, 124, 100], [84, 136, 56]),
        };
        let pivot = Vec3::new(lean, height, 0.0);
        let bark = paint(bark);
        let bark_surface = match self {
            Self::Birch | Self::Eucalyptus => Surface::PaleBark,
            Self::Palm => Surface::PalmBark,
            _ => Surface::Bark,
        };
        let foliage_surface = if matches!(
            self,
            Self::Spruce | Self::UmbrellaPine | Self::Pine | Self::Araucaria
        ) {
            Surface::Needles
        } else {
            Surface::Leaves
        };
        let leaves = paint(foliage);
        let mut trunk = Geometry::default();
        let root_flare = Vec3::new(-lean * 0.08, height * 0.14, 0.008);
        let elbow = Vec3::new(-lean * 0.35, height * 0.52, 0.035);
        trunk.trunk_chain(
            &[
                (Vec3::ZERO, thickness * 1.16, 0.0),
                (root_flare, thickness * 0.90, 0.15),
                (elbow, thickness * 0.64, 0.52),
                (pivot, thickness * 0.44, 1.0),
            ],
            bark,
            bark_surface,
        );
        let mut crown = Geometry::default();
        match self {
            Self::Palm => {
                for i in 0..8 {
                    let angle = i as f32 * TAU / 8.0;
                    let direction = Vec3::new(angle.cos(), 0.0, angle.sin());
                    let across = Vec3::Y.cross(direction);
                    let tip = direction * (0.95 + 0.12 * (angle * 3.0).sin()) - Vec3::Y * 0.32;
                    let crest = direction * 0.52 + Vec3::Y * 0.26;
                    for side in [-1.0, 1.0] {
                        let blade = crest + across * (side * 0.19) - Vec3::Y * 0.065;
                        let color = leaves * if side < 0.0 { 0.94 } else { 1.06 };
                        let plait = if side < 0.0 { 0.0 } else { 1.0 };
                        let root = (Vec3::ZERO, [0.5, 0.0]);
                        let blade = (blade, [plait, 0.49]);
                        let crest = (crest, [0.5, 0.50]);
                        let tip = (tip, [0.5, 1.0]);
                        for [a, b, c] in [[root, blade, crest], [crest, blade, tip]] {
                            crown.face([a, b, c], color, Surface::Frond, None);
                            crown.face([a, c, b], color * 0.83, Surface::Frond, None);
                        }
                    }
                }
                crown.palm_crown(bark);
            }
            Self::Spruce => {
                // Crooked alpine spire spine with rugged staggered bark stubs.
                crown.trunk_chain(
                    &[
                        (Vec3::NEG_Y * 0.34, thickness * 0.46, 0.18),
                        (Vec3::new(-0.02, 0.18, 0.02), thickness * 0.35, 0.46),
                        (Vec3::new(0.04, 0.62, -0.02), thickness * 0.23, 0.76),
                        (Vec3::new(0.05, 1.02, -0.04), thickness * 0.12, 1.00),
                    ],
                    bark,
                    bark_surface,
                );
                // Asymmetrical weeping scalloped spruce boughs spiraling unevenly up the spire.
                for (i, (angle, y, reach, width, droop, rise, tint)) in [
                    (2.85_f32, -0.32, 0.68, 0.36, 0.16, 0.24, 0.88),
                    (5.72, -0.22, 0.64, 0.34, 0.15, 0.24, 0.92),
                    (1.25, -0.06, 0.60, 0.32, 0.14, 0.23, 0.95),
                    (4.15, 0.12, 0.54, 0.30, 0.13, 0.22, 0.98),
                    (0.45, 0.30, 0.48, 0.27, 0.12, 0.21, 1.02),
                    (3.45, 0.50, 0.41, 0.24, 0.10, 0.19, 1.06),
                    (5.35, 0.68, 0.34, 0.21, 0.09, 0.18, 1.11),
                ]
                .into_iter()
                .enumerate()
                {
                    let dir = Vec3::new(angle.cos(), 0.0, angle.sin());
                    let stem = Vec3::new(y * 0.03, y, -y * 0.02);
                    if i < 4 {
                        crown.branch(
                            stem - Vec3::Y * 0.10,
                            stem + dir * (reach * 0.48) - Vec3::Y * 0.06,
                            [0.028, 0.013],
                            bark,
                            bark_surface,
                            [0.42, 0.88],
                        );
                    }
                    crown.spruce_bough(
                        stem,
                        dir,
                        reach,
                        width,
                        droop,
                        rise,
                        i as f32 * 1.37,
                        leaves * tint,
                    );
                }
                crown.pine_tier(
                    Vec3::new(0.05, 0.86, -0.04),
                    0.26,
                    0.52,
                    0.85,
                    leaves * 1.16,
                );
            }
            Self::Pine => {
                crown.branch(
                    Vec3::NEG_Y * 0.15,
                    Vec3::new(0.06, 2.26, -0.035),
                    [0.076, 0.012],
                    bark,
                    bark_surface,
                    [0.20, 1.0],
                );
                for (tier, (y, reach, half_width)) in [
                    (0.18, 0.88, 0.27),
                    (0.60, 0.79, 0.24),
                    (1.01, 0.64, 0.20),
                    (1.40, 0.50, 0.16),
                    (1.73, 0.34, 0.125),
                    (2.02, 0.21, 0.09),
                ]
                .into_iter()
                .enumerate()
                {
                    for bough in 0..5 {
                        let angle = bough as f32 * TAU / 5.0 + tier as f32 * 0.64;
                        let direction = Vec3::new(angle.cos(), 0.0, angle.sin());
                        let start =
                            Vec3::new(y * 0.026, y + (angle * 2.0).sin() * 0.07, -y * 0.013);
                        let length = reach * (0.90 + (angle * 3.0).cos() * 0.10);
                        let tip =
                            start + direction * length + Vec3::Y * (0.10 + tier as f32 * 0.016);
                        let shade =
                            leaves * (0.85 + tier as f32 * 0.053 + (bough % 3) as f32 * 0.044);
                        crown.needle_spray(start, tip, direction, half_width, shade);
                    }
                }
                crown.pine_tier(
                    Vec3::new(0.06, 2.18, -0.035),
                    0.19,
                    0.38,
                    0.42,
                    leaves * 1.18,
                );
            }
            Self::ThreeTierPine => {
                // Continuous inner trunk spine so low-angle glimpses beneath boughs show bark.
                crown.trunk_chain(
                    &[
                        (Vec3::NEG_Y * 0.14, thickness * 0.48, 0.18),
                        (Vec3::new(0.02, 0.85, -0.02), thickness * 0.30, 0.58),
                        (Vec3::new(0.06, 1.98, -0.04), thickness * 0.11, 1.0),
                    ],
                    bark,
                    bark_surface,
                );
                // Three signature sculpted scalloped evergreen skirts + crisp alpine leader spire.
                for (y, radius, rise, yaw, tint) in [
                    (0.06, 0.92, 1.04, 0.00, 0.88),
                    (0.68, 0.70, 0.96, 0.52, 1.00),
                    (1.26, 0.48, 0.86, 1.05, 1.10),
                    (1.86, 0.23, 0.48, 1.57, 1.18),
                ] {
                    crown.pine_tier(
                        Vec3::new(y * 0.032, y, -y * 0.022),
                        radius,
                        rise,
                        yaw,
                        leaves * tint,
                    );
                }
            }
            Self::Araucaria => {
                // Iconic Southern Brazilian Pinheiro-do-Paraná: short upper leader + radiating
                // candelabra upturned boughs crowned by concave cupped pine-needle saucer tufts!
                crown.trunk_chain(
                    &[
                        (Vec3::NEG_Y * 0.12, thickness * 0.44, 0.20),
                        (Vec3::Y * 0.22, thickness * 0.34, 0.65),
                        (Vec3::Y * 0.44, thickness * 0.22, 1.0),
                    ],
                    bark,
                    bark_surface,
                );
                // Outer candelabra whorl: 6 long upturned U-curved boughs
                for i in 0..6 {
                    let ang = i as f32 * TAU / 6.0 + 0.18;
                    let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
                    let reach = 0.96 + (i % 2) as f32 * 0.16;
                    let base = Vec3::Y * 0.04;
                    let dip = dir * (reach * 0.56) + Vec3::Y * (-0.04);
                    let bend = dir * (reach * 0.90) + Vec3::Y * 0.14;
                    let tip = dir * reach + Vec3::Y * (0.34 + (i % 3) as f32 * 0.04);
                    crown.trunk_chain(
                        &[
                            (base, 0.046, 0.15),
                            (dip, 0.036, 0.48),
                            (bend, 0.028, 0.76),
                            (tip, 0.020, 1.0),
                        ],
                        bark,
                        bark_surface,
                    );
                    crown.araucaria_tuft(
                        tip + Vec3::Y * 0.05,
                        0.41,
                        0.095,
                        ang,
                        i as f32 * 1.13,
                        leaves * (0.94 + (i % 3) as f32 * 0.05),
                    );
                }
                // Upper inner candelabra tier: 4 shorter upturned boughs + concave crown center
                for i in 0..4 {
                    let ang = i as f32 * TAU / 4.0 + 0.65;
                    let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
                    let base = Vec3::Y * 0.26;
                    let mid = dir * 0.34 + Vec3::Y * 0.34;
                    let tip = dir * 0.52 + Vec3::Y * 0.52;
                    crown.trunk_chain(
                        &[(base, 0.034, 0.20), (mid, 0.025, 0.62), (tip, 0.017, 1.0)],
                        bark,
                        bark_surface,
                    );
                    crown.araucaria_tuft(
                        tip + Vec3::Y * 0.05,
                        0.36,
                        0.088,
                        ang + 0.4,
                        (i + 6) as f32 * 1.29,
                        leaves * 1.06,
                    );
                }
                crown.araucaria_tuft(
                    Vec3::Y * 0.59,
                    0.39,
                    0.092,
                    0.32,
                    11.4,
                    leaves * 1.12,
                );
            }
            Self::UmbrellaPine => {
                // Mediterranean Stone Pine: high V-radiating limbs supporting a sculpted
                // flat-domed needle-plate crown with dark shadowed underside and billowy ridges.
                for i in 0..5 {
                    let ang = i as f32 * TAU / 5.0 + 0.31;
                    let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
                    let reach = 0.48 + (i % 2) as f32 * 0.08;
                    let mid = dir * (reach * 0.52) + Vec3::Y * 0.02;
                    let tip = dir * reach + Vec3::Y * (0.20 + (i % 3) as f32 * 0.03);
                    crown.trunk_chain(
                        &[
                            (Vec3::NEG_Y * 0.22, thickness * 0.42, 0.16),
                            (mid, thickness * 0.25, 0.56),
                            (tip, thickness * 0.12, 0.96),
                        ],
                        bark,
                        bark_surface,
                    );
                    crown.foliage_cluster(ClusterSpec {
                        center: tip + Vec3::Y * 0.04,
                        radius_xz: Vec2::new(0.49, 0.46),
                        rise: 0.26,
                        depth: 0.15,
                        sides: 8,
                        yaw: ang,
                        seed: i as f32 * 1.47,
                        lobe_depth: 0.24,
                        droop: 0.055,
                        ruffle: 0.22,
                        tuck_y: 0.86,
                        underside_ao: 0.54,
                        top_light: 1.15,
                        thin: false,
                        max_u: 0.65,
                        surface: Surface::Needles,
                        color: leaves * (0.93 + (i % 3) as f32 * 0.04),
                    });
                }
                crown.foliage_cluster(ClusterSpec {
                    center: Vec3::Y * 0.34,
                    radius_xz: Vec2::new(0.60, 0.56),
                    rise: 0.28,
                    depth: 0.15,
                    sides: 12,
                    yaw: 0.45,
                    seed: 6.7,
                    lobe_depth: 0.22,
                    droop: 0.05,
                    ruffle: 0.24,
                    tuck_y: 0.86,
                    underside_ao: 0.56,
                    top_light: 1.17,
                    thin: false,
                    max_u: 0.90,
                    surface: Surface::Needles,
                    color: leaves * 1.07,
                });
            }
            Self::Oak => {
                // Majestic gnarled Carvalho: sturdy spreading limbs + multi-lobed ruffled cloud cushions.
                let limbs = [
                    ((-0.56, -0.08, 0.16), Vec2::new(0.58, 0.54), 0.48, 0.33, 0.94),
                    ((0.54, 0.04, -0.22), Vec2::new(0.56, 0.52), 0.48, 0.31, 0.99),
                    ((0.08, -0.04, 0.52), Vec2::new(0.54, 0.50), 0.45, 0.32, 0.96),
                    ((-0.20, 0.20, -0.44), Vec2::new(0.53, 0.49), 0.46, 0.30, 1.03),
                ];
                for (i, ((x, y, z), radius_xz, rise, depth, tint)) in
                    limbs.into_iter().enumerate()
                {
                    let tip = Vec3::new(x, y, z);
                    let mid = tip * 0.52 + Vec3::NEG_Y * 0.05;
                    crown.trunk_chain(
                        &[
                            (Vec3::NEG_Y * 0.20, thickness * 0.42, 0.18),
                            (mid, thickness * 0.26, 0.56),
                            (tip, thickness * 0.12, 0.95),
                        ],
                        bark,
                        bark_surface,
                    );
                    crown.foliage_cluster(ClusterSpec {
                        center: tip + Vec3::Y * 0.02,
                        radius_xz,
                        rise,
                        depth,
                        sides: 12,
                        yaw: i as f32 * 0.78,
                        seed: i as f32 * 1.73,
                        lobe_depth: 0.27,
                        droop: 0.11,
                        ruffle: 0.28,
                        tuck_y: 0.72,
                        underside_ao: 0.58,
                        top_light: 1.15,
                        thin: false,
                        max_u: 1.0,
                        surface: Surface::Leaves,
                        color: leaves * tint,
                    });
                }
                crown.trunk_chain(
                    &[
                        (Vec3::NEG_Y * 0.18, thickness * 0.38, 0.20),
                        (Vec3::new(0.04, 0.34, -0.02), thickness * 0.15, 0.92),
                    ],
                    bark,
                    bark_surface,
                );
                crown.foliage_cluster(ClusterSpec {
                    center: Vec3::new(0.04, 0.38, -0.02),
                    radius_xz: Vec2::new(0.66, 0.62),
                    rise: 0.52,
                    depth: 0.29,
                    sides: 12,
                    yaw: 0.41,
                    seed: 5.9,
                    lobe_depth: 0.26,
                    droop: 0.10,
                    ruffle: 0.30,
                    tuck_y: 0.72,
                    underside_ao: 0.60,
                    top_light: 1.18,
                    thin: false,
                    max_u: 1.0,
                    surface: Surface::Leaves,
                    color: leaves * 1.08,
                });
            }
            Self::Birch => {
                // Slender delicate pale-bark birch: ascending arched pale limbs + drooping scalloped plumes.
                let limbs = [
                    (-0.34, 0.04, 0.12),
                    (0.32, 0.16, -0.16),
                    (0.08, 0.08, 0.33),
                    (-0.14, 0.34, -0.28),
                ];
                for (i, (x, y, z)) in limbs.into_iter().enumerate() {
                    let tip = Vec3::new(x, y, z);
                    let mid = Vec3::new(x * 0.42, y * 0.40 - 0.04, z * 0.42);
                    crown.trunk_chain(
                        &[
                            (Vec3::NEG_Y * 0.18, thickness * 0.43, 0.16),
                            (mid, thickness * 0.28, 0.54),
                            (tip, thickness * 0.14, 0.94),
                        ],
                        bark,
                        bark_surface,
                    );
                    crown.weeping_plume(
                        tip + Vec3::NEG_Y * 0.04,
                        Vec2::new(0.28, 0.26),
                        0.36,
                        0.40,
                        0.30,
                        i as f32 * 0.92,
                        i as f32 * 1.61,
                        leaves * (0.94 + i as f32 * 0.03),
                    );
                }
                crown.trunk_chain(
                    &[
                        (Vec3::NEG_Y * 0.18, thickness * 0.40, 0.18),
                        (Vec3::new(0.04, 0.64, 0.02), thickness * 0.14, 0.96),
                    ],
                    bark,
                    bark_surface,
                );
                for (center, radius, rise, hang, seed, tint) in [
                    (Vec3::new(0.18, 0.42, 0.18), Vec2::new(0.25, 0.24), 0.34, 0.36, 6.2, 1.04),
                    (Vec3::new(0.04, 0.68, 0.02), Vec2::new(0.29, 0.27), 0.44, 0.40, 8.7, 1.11),
                ] {
                    crown.weeping_plume(center, radius, rise, hang, 0.30, seed * 0.4, seed, leaves * tint);
                }
            }
            Self::Eucalyptus => {
                // Tall airy Eucalipto: wide sweeping lower pale limbs + forked high limbs
                // holding separated upper and lower tiers of pendulous wavy leaf cascades.
                for (i, (x, y, z)) in [
                    (-0.56, 0.04, 0.18),
                    (0.54, 0.08, -0.22),
                    (0.08, -0.02, 0.50),
                ]
                .into_iter()
                .enumerate()
                {
                    let tip = Vec3::new(x, y, z);
                    let mid = tip * 0.54 + Vec3::NEG_Y * 0.10;
                    crown.trunk_chain(
                        &[
                            (Vec3::NEG_Y * 0.20, thickness * 0.42, 0.16),
                            (mid, thickness * 0.26, 0.55),
                            (tip, thickness * 0.13, 0.95),
                        ],
                        bark,
                        bark_surface,
                    );
                    crown.weeping_plume(
                        tip + Vec3::NEG_Y * 0.02,
                        Vec2::new(0.35, 0.32),
                        0.23,
                        0.38,
                        0.34,
                        i as f32 * 1.15,
                        i as f32 * 1.83,
                        leaves * (0.93 + i as f32 * 0.03),
                    );
                }
                let fork = Vec3::new(0.02, 0.22, -0.02);
                crown.trunk_chain(
                    &[
                        (Vec3::NEG_Y * 0.18, thickness * 0.42, 0.18),
                        (fork, thickness * 0.27, 0.58),
                    ],
                    bark,
                    bark_surface,
                );
                for (i, (x, y, z, tint)) in [
                    (-0.34, 0.40, -0.28, 1.03),
                    (0.32, 0.44, 0.16, 1.07),
                ]
                .into_iter()
                .enumerate()
                {
                    let tip = Vec3::new(x, y, z);
                    crown.trunk_chain(
                        &[(fork, thickness * 0.22, 0.55), (tip, thickness * 0.11, 0.96)],
                        bark,
                        bark_surface,
                    );
                    crown.weeping_plume(
                        tip,
                        Vec2::new(0.34, 0.31),
                        0.25,
                        0.33,
                        0.33,
                        i as f32 * 1.7 + 0.5,
                        (i + 4) as f32 * 2.1,
                        leaves * tint,
                    );
                }
                crown.weeping_plume(
                    Vec3::new(0.02, 0.50, -0.04),
                    Vec2::new(0.37, 0.34),
                    0.26,
                    0.30,
                    0.31,
                    0.85,
                    9.4,
                    leaves * 1.12,
                );
            }
            Self::Piteco => {
                // Wide rustic Piteco: spreading limbs + broad terraced horizontal foliage shelves.
                let limbs = [
                    (-0.62, -0.08, 0.14),
                    (0.58, -0.04, -0.18),
                    (0.06, -0.06, 0.48),
                    (-0.22, 0.14, -0.34),
                ];
                for (x, y, z) in limbs {
                    let tip = Vec3::new(x, y, z);
                    let mid = tip * 0.52 + Vec3::NEG_Y * 0.06;
                    crown.trunk_chain(
                        &[
                            (Vec3::NEG_Y * 0.18, thickness * 0.42, 0.16),
                            (mid, thickness * 0.26, 0.54),
                            (tip, thickness * 0.12, 0.95),
                        ],
                        bark,
                        bark_surface,
                    );
                }
                crown.trunk_chain(
                    &[
                        (Vec3::NEG_Y * 0.18, thickness * 0.36, 0.18),
                        (Vec3::new(0.06, 0.22, 0.02), thickness * 0.14, 0.92),
                    ],
                    bark,
                    bark_surface,
                );
                for (i, (center, radius_xz, rise, depth, tint)) in [
                    (Vec3::new(-0.62, -0.10, 0.14), Vec2::new(0.58, 0.46), 0.22, 0.17, 0.92),
                    (Vec3::new(0.58, -0.04, -0.18), Vec2::new(0.56, 0.44), 0.22, 0.16, 0.95),
                    (Vec3::new(0.06, -0.08, 0.48), Vec2::new(0.53, 0.42), 0.20, 0.16, 0.94),
                    (Vec3::new(-0.24, 0.14, -0.34), Vec2::new(0.55, 0.44), 0.21, 0.15, 1.01),
                    (Vec3::new(0.26, 0.16, 0.22), Vec2::new(0.52, 0.42), 0.21, 0.15, 1.04),
                    (Vec3::new(-0.02, 0.28, -0.04), Vec2::new(0.62, 0.50), 0.20, 0.14, 1.10),
                ]
                .into_iter()
                .enumerate()
                {
                    crown.foliage_cluster(ClusterSpec {
                        center,
                        radius_xz,
                        rise,
                        depth,
                        sides: 10,
                        yaw: i as f32 * 0.63,
                        seed: i as f32 * 1.91,
                        lobe_depth: 0.28,
                        droop: 0.08,
                        ruffle: 0.20,
                        tuck_y: 0.78,
                        underside_ao: 0.54,
                        top_light: 1.14,
                        thin: false,
                        max_u: 1.0,
                        surface: Surface::Leaves,
                        color: leaves * tint,
                    });
                }
            }
            Self::Ipe => {
                // Brazilian Ipê-Amarelo / Ipê-Roxo: twisted gnarled forked limbs + lively
                // asymmetrical ruffled floral-cloud pillows at varied heights and angles.
                for (mid, tip) in [
                    (Vec3::new(-0.28, -0.02, 0.18), Vec3::new(-0.56, -0.08, 0.20)),
                    (Vec3::new(0.32, -0.04, -0.06), Vec3::new(0.58, 0.06, -0.22)),
                    (Vec3::new(0.00, 0.02, 0.30), Vec3::new(0.12, -0.02, 0.54)),
                    (Vec3::new(-0.16, 0.14, -0.20), Vec3::new(-0.22, 0.30, -0.44)),
                ] {
                    crown.trunk_chain(
                        &[
                            (Vec3::NEG_Y * 0.18, thickness * 0.42, 0.16),
                            (mid, thickness * 0.25, 0.55),
                            (tip, thickness * 0.11, 0.94),
                        ],
                        bark,
                        bark_surface,
                    );
                }
                crown.trunk_chain(
                    &[
                        (Vec3::NEG_Y * 0.16, thickness * 0.38, 0.20),
                        (Vec3::new(0.16, 0.44, 0.08), thickness * 0.14, 0.92),
                    ],
                    bark,
                    bark_surface,
                );
                for (i, (center, radius_xz, rise, depth, tint)) in [
                    (Vec3::new(-0.56, -0.10, 0.20), Vec2::new(0.46, 0.42), 0.42, 0.28, 0.94),
                    (Vec3::new(0.58, 0.06, -0.22), Vec2::new(0.48, 0.44), 0.46, 0.28, 0.98),
                    (Vec3::new(0.12, -0.02, 0.54), Vec2::new(0.44, 0.42), 0.40, 0.26, 0.96),
                    (Vec3::new(-0.22, 0.30, -0.44), Vec2::new(0.45, 0.43), 0.44, 0.26, 1.03),
                    (Vec3::new(0.24, 0.46, 0.14), Vec2::new(0.44, 0.40), 0.42, 0.24, 1.07),
                    (Vec3::new(-0.14, 0.56, -0.08), Vec2::new(0.40, 0.38), 0.38, 0.22, 1.12),
                ]
                .into_iter()
                .enumerate()
                {
                    crown.foliage_cluster(ClusterSpec {
                        center,
                        radius_xz,
                        rise,
                        depth,
                        sides: 10,
                        yaw: i as f32 * 0.87,
                        seed: i as f32 * 2.13,
                        lobe_depth: 0.31,
                        droop: 0.12,
                        ruffle: 0.32,
                        tuck_y: 0.70,
                        underside_ao: 0.58,
                        top_light: 1.16,
                        thin: false,
                        max_u: 1.0,
                        surface: Surface::Leaves,
                        color: leaves * tint,
                    });
                }
            }
            Self::Flamboyant => {
                // Iconic Brazilian royal parasol tree: wide sweeping horizontal limbs + lacy scalloped umbrella canopy.
                for i in 0..6 {
                    let ang = i as f32 * TAU / 6.0 + 0.25;
                    let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
                    let reach = 0.88 + (i % 2) as f32 * 0.20;
                    let mid = dir * (reach * 0.52) + Vec3::Y * 0.10;
                    let tip = dir * reach + Vec3::Y * (0.24 + (i % 3) as f32 * 0.04);
                    crown.trunk_chain(
                        &[
                            (Vec3::NEG_Y * 0.16, thickness * 0.42, 0.15),
                            (mid, thickness * 0.24, 0.55),
                            (tip, thickness * 0.11, 0.96),
                        ],
                        bark,
                        bark_surface,
                    );
                    crown.foliage_cluster(ClusterSpec {
                        center: tip + Vec3::Y * 0.04,
                        radius_xz: Vec2::new(0.60, 0.55),
                        rise: 0.18,
                        depth: 0.13,
                        sides: 10,
                        yaw: ang,
                        seed: i as f32 * 1.57,
                        lobe_depth: 0.34,
                        droop: 0.06,
                        ruffle: 0.24,
                        tuck_y: 0.82,
                        underside_ao: 0.54,
                        top_light: 1.14,
                        thin: true,
                        max_u: 1.0,
                        surface: Surface::Leaves,
                        color: leaves * (0.94 + (i % 3) as f32 * 0.05),
                    });
                }
                crown.foliage_cluster(ClusterSpec {
                    center: Vec3::Y * 0.34,
                    radius_xz: Vec2::new(0.76, 0.70),
                    rise: 0.22,
                    depth: 0.14,
                    sides: 12,
                    yaw: 0.38,
                    seed: 7.4,
                    lobe_depth: 0.30,
                    droop: 0.06,
                    ruffle: 0.24,
                    tuck_y: 0.82,
                    underside_ao: 0.56,
                    top_light: 1.16,
                    thin: true,
                    max_u: 1.0,
                    surface: Surface::Leaves,
                    color: leaves * 1.08,
                });
            }
        }
        let (radius, bottom, top) = match self {
            Self::UmbrellaPine => (0.90, -0.37, 0.62),
            Self::Palm => (0.89, -0.36, 0.24),
            Self::Oak => (1.14, -0.47, 0.91),
            Self::Spruce => (0.77, -0.52, 1.37),
            Self::Birch => (0.69, -0.64, 1.12),
            Self::Eucalyptus => (0.88, -0.41, 0.72),
            Self::Piteco => (1.17, -0.26, 0.41),
            Self::Pine => (0.89, 0.04, 2.53),
            Self::ThreeTierPine => (0.90, -0.04, 2.34),
            Self::Araucaria => (1.24, -0.06, 0.72),
            Self::Ipe => (1.02, -0.42, 0.96),
            Self::Flamboyant => (1.36, -0.14, 0.56),
        };
        let conical = matches!(self, Self::Spruce | Self::Pine | Self::ThreeTierPine);
        let height = top - bottom;
        let mut distant = Geometry::default();
        distant.volume(
            Vec3::ZERO,
            Vec2::new(radius, radius * 0.86),
            &[
                (bottom, 0.0),
                (bottom + height * 0.20, 1.0),
                (bottom + height * 0.55, if conical { 0.64 } else { 0.92 }),
                (top, 0.0),
            ],
            leaves,
            if conical {
                Surface::Needles
            } else {
                foliage_surface
            },
        );
        (trunk.finish(), crown.finish(), distant.finish(), pivot)
    }

    /// Sculpted bare winter branch crown for deciduous trees whose leaves fall in Winter.
    pub(crate) fn bare_branches(self) -> Option<Mesh> {
        let (spread, rise, depth, thickness, bark, bark_surface) = match self {
            Self::Oak => (0.93, 0.67, 0.86, 0.18, paint([105, 75, 50]), Surface::Bark),
            Self::Birch => (0.57, 0.88, 0.54, 0.09, paint([219, 205, 176]), Surface::PaleBark),
            Self::Eucalyptus => (0.75, 0.56, 0.60, 0.11, paint([179, 157, 125]), Surface::PaleBark),
            Self::Piteco => (0.99, 0.30, 0.75, 0.14, paint([132, 100, 60]), Surface::Bark),
            Self::Ipe => (0.88, 0.76, 0.84, 0.15, paint([96, 74, 56]), Surface::Bark),
            Self::Flamboyant => (1.26, 0.34, 1.18, 0.16, paint([144, 124, 100]), Surface::Bark),
            _ => return None,
        };
        let mut bare = Geometry::default();
        let root = Vec3::NEG_Y * 0.18;
        for (i, &(ox, oy, oz)) in [
            (-0.62, 0.08, 0.16),
            (0.58, 0.18, -0.26),
            (0.10, 0.12, 0.58),
            (-0.22, 0.44, -0.46),
            (0.08, 0.74, 0.05),
        ]
        .iter()
        .enumerate()
        {
            let mid = Vec3::new(ox * spread * 0.55, oy * rise * 0.50 + 0.05, oz * depth * 0.55);
            let tip = Vec3::new(ox * spread * 1.05, oy * rise * 1.08 + 0.14, oz * depth * 1.05);
            bare.trunk_chain(
                &[
                    (root, thickness * 0.40, 0.15),
                    (mid, thickness * 0.25, 0.55),
                    (tip, thickness * 0.09, 0.96),
                ],
                bark,
                bark_surface,
            );
            // Forked winter twigs sprouting organically from each main bough
            let side = Vec3::new(-oz, 0.32, ox).normalize_or_zero();
            let fork_a = mid.lerp(tip, 0.45) + side * (0.24 * spread) + Vec3::Y * (0.20 * rise);
            let fork_b = mid.lerp(tip, 0.68) - side * (0.20 * spread) + Vec3::Y * (0.16 * rise);
            let twig_col = bark * if i.is_multiple_of(2) { 0.96 } else { 1.04 };
            bare.branch(
                mid.lerp(tip, 0.38),
                fork_a,
                [thickness * 0.16, thickness * 0.055],
                twig_col,
                bark_surface,
                [0.45, 0.95],
            );
            bare.branch(
                mid.lerp(tip, 0.60),
                fork_b,
                [thickness * 0.13, thickness * 0.045],
                twig_col,
                bark_surface,
                [0.55, 0.98],
            );
        }
        Some(bare.finish())
    }
}

fn region_hash(rx: i32, ry: i32) -> u32 {
    let mut h = (rx as u32).wrapping_mul(0x9e37_79b9) ^ (ry as u32).wrapping_mul(0x85eb_ca6b);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^ (h >> 15)
}

fn warped_grove_coords(cell: CellCoord) -> (i32, i32) {
    let x = cell.x as f32;
    let y = cell.y as f32;
    let dx = ((y * 0.14).sin() * 4.0 + (x * 0.08).cos() * 2.5).round() as i32;
    let dy = ((x * 0.13).cos() * 4.0 + (y * 0.09).sin() * 2.5).round() as i32;
    (cell.x as i32 + dx, cell.y as i32 + dy)
}

fn near_water_radius(grid: &WorldGrid, cell: CellCoord, radius: i32) -> bool {
    let w = grid.width() as i32;
    let h = grid.height() as i32;
    let cx = cell.x as i32;
    let cy = cell.y as i32;
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            if dx * dx + dy * dy > radius * radius {
                continue;
            }
            let nx = cx + dx;
            let ny = cy + dy;
            if nx >= 0
                && ny >= 0
                && nx < w
                && ny < h
                && grid.ground(CellCoord::new(nx as u32, ny as u32)) == TerrainKind::Water
            {
                return true;
            }
        }
    }
    false
}

fn paint([r, g, b]: [u8; 3]) -> Vec3 {
    let c = Color::srgb_u8(r, g, b).to_linear();
    Vec3::new(c.red, c.green, c.blue)
}

fn folded_u(side: usize, sides: usize, max_u: f32) -> f32 {
    if sides.is_multiple_of(4) {
        let phase = (side % 4) as f32 * 0.5;
        let t = if phase <= 1.0 { phase } else { 2.0 - phase };
        t * max_u
    } else if side.is_multiple_of(2) {
        0.0
    } else {
        max_u
    }
}

struct ClusterSpec {
    center: Vec3,
    radius_xz: Vec2,
    rise: f32,
    depth: f32,
    sides: usize,
    yaw: f32,
    seed: f32,
    lobe_depth: f32,
    droop: f32,
    ruffle: f32,
    tuck_y: f32,
    underside_ao: f32,
    top_light: f32,
    thin: bool,
    max_u: f32,
    surface: Surface,
    color: Vec3,
}

#[derive(Default)]
struct Geometry {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
}

impl Geometry {
    fn needle_spray(&mut self, start: Vec3, tip: Vec3, direction: Vec3, width: f32, color: Vec3) {
        let across = Vec3::Y.cross(direction);
        let ring = |row: usize, side: usize| {
            let (progress, radius, sag) = [
                (0.0, 0.10, 0.0),
                (0.37, 0.93, -0.07),
                (0.69, 1.0, -0.035),
                (1.0, 0.0, 0.0),
            ][row];
            let angle = (side % 6) as f32 * TAU / 6.0;
            let normal = Vec3::Y * angle.cos() + across * angle.sin();
            let position = start.lerp(tip, progress)
                + normal * radius * width * Vec3::new(1.0, 0.43, 1.0)
                + Vec3::Y * sag;
            ((position, [side as f32 / 6.0, progress]), normal)
        };
        for row in 0..3 {
            for side in 0..6 {
                let [(a, na), (b, nb), (c, nc), (d, nd)] = [
                    ring(row, side),
                    ring(row, side + 1),
                    ring(row + 1, side),
                    ring(row + 1, side + 1),
                ];
                self.face([a, c, b], color, Surface::Needles, Some([na, nc, nb]));
                self.face([b, c, d], color, Surface::Needles, Some([nb, nc, nd]));
            }
        }
    }

    fn face(
        &mut self,
        corners: [(Vec3, [f32; 2]); 3],
        paint: Vec3,
        surface: Surface,
        smooth: Option<[Vec3; 3]>,
    ) {
        self.face_colored(corners, [paint; 3], surface, smooth);
    }

    fn face_colored(
        &mut self,
        corners: [(Vec3, [f32; 2]); 3],
        paints: [Vec3; 3],
        surface: Surface,
        smooth: Option<[Vec3; 3]>,
    ) {
        let [a, b, c] = corners.map(|(position, _)| position);
        let normal = (b - a).cross(c - a);
        if let Some(normal) = normal.try_normalize() {
            self.positions
                .extend([a.to_array(), b.to_array(), c.to_array()]);
            self.normals
                .extend(smooth.unwrap_or([normal; 3]).map(|n| n.to_array()));
            self.colors
                .extend(paints.map(|paint| paint.extend(1.0).to_array()));
            self.uv.extend(corners.map(|(_, uv)| surface.uv(uv)));
        }
    }

    /// Sculpt a stylized Warcraft III scalloped evergreen pine tier: 6 projecting drooping
    /// boughs interleaved with 6 tucked notches, concave alpine slope, tucked shaded
    /// underside, smooth shared normals, and downward-flowing pine-needle UVs.
    fn pine_tier(&mut self, center: Vec3, radius: f32, rise: f32, yaw: f32, base_color: Vec3) {
        const SIDES: usize = 12;
        // (y_offset, bough_radius_scale, notch_radius_scale, droop_y, shade_mult, v_coord)
        let layers: [(f32, f32, f32, f32, f32, f32); 6] = [
            (-0.13, 0.00, 0.00, 0.00, 0.56, 1.00),
            (-0.11, 0.72, 0.56, -0.02, 0.68, 0.96),
            (0.02, 1.04, 0.78, -0.065, 0.94, 0.88),
            (rise * 0.28, 0.74, 0.61, -0.025, 1.02, 0.58),
            (rise * 0.62, 0.41, 0.35, -0.008, 1.10, 0.28),
            (rise, 0.00, 0.00, 0.00, 1.18, 0.00),
        ];

        let ring_vertex = |layer: usize, side: usize| -> (Vec3, Vec3, Vec3, [f32; 2]) {
            let (y_off, r_bough, r_notch, droop, shade, v) = layers[layer];
            let s = side % SIDES;
            let is_bough = s.is_multiple_of(2);
            let angle = s as f32 * TAU / SIDES as f32 + yaw;
            let wobble = 0.95 + 0.08 * (angle * 3.0 + yaw * 2.0).sin();
            let scale = if is_bough { r_bough } else { r_notch } * wobble;
            let y_droop = if is_bough { droop } else { -droop * 0.25 };
            let rx = radius * scale;
            let rz = radius * 0.94 * scale;
            let pos = center + Vec3::new(rx * angle.cos(), y_off + y_droop, rz * angle.sin());

            // Smooth stylized alpine normal: underside points downward, slope points outward & up.
            let radial = Vec3::new(angle.cos(), 0.0, angle.sin());
            let ny = match layer {
                0 => -1.0,
                1 => -0.58,
                2 => 0.14,
                3 => 0.42,
                4 => 0.62,
                _ => 1.0,
            };
            let normal = if layer == 0 || layer == layers.len() - 1 {
                Vec3::new(0.0, ny, 0.0)
            } else {
                (radial * (1.0 - ny.abs() * 0.45) + Vec3::Y * ny).normalize()
            };

            // Folded horizontal UV across 3 bough-pairs so pine shingles tile seamlessly with zero stretch.
            let u_phase = (side % 4) as f32 / 2.0;
            let u = if u_phase <= 1.0 {
                u_phase
            } else {
                2.0 - u_phase
            };
            let bough_tint = if is_bough { 1.04 } else { 0.91 };
            (pos, normal, base_color * (shade * bough_tint), [u, v])
        };

        for layer in 0..layers.len() - 1 {
            for side in 0..SIDES {
                let (pa, na, ca, uva) = ring_vertex(layer, side);
                let (pb, nb, cb, uvb) = ring_vertex(layer, side + 1);
                let (pc, nc, cc, uvc) = ring_vertex(layer + 1, side);
                let (pd, nd, cd, uvd) = ring_vertex(layer + 1, side + 1);
                self.face_colored(
                    [(pa, uva), (pc, uvc), (pb, uvb)],
                    [ca, cc, cb],
                    Surface::Needles,
                    Some([na, nc, nb]),
                );
                self.face_colored(
                    [(pb, uvb), (pc, uvc), (pd, uvd)],
                    [cb, cc, cd],
                    Surface::Needles,
                    Some([nb, nc, nd]),
                );
            }
        }
    }

    /// Build a single continuous, watertight trunk loft across all spine nodes so bends share
    /// exact ring vertices, radii, and parallel-transported frames with zero cracks or gaps.
    fn trunk_chain(&mut self, nodes: &[(Vec3, f32, f32)], color: Vec3, surface: Surface) {
        const SIDES: usize = 8;
        assert!(nodes.len() >= 2);
        let mut rings: Vec<[(Vec3, Vec3, [f32; 2]); SIDES + 1]> = Vec::with_capacity(nodes.len());
        let mut prev_a = Vec3::ZERO;

        for (k, &(center, radius, v)) in nodes.iter().enumerate() {
            let tangent = if k == 0 {
                (nodes[1].0 - center).normalize()
            } else if k + 1 == nodes.len() {
                (center - nodes[k - 1].0).normalize()
            } else {
                let d0 = (center - nodes[k - 1].0).normalize();
                let d1 = (nodes[k + 1].0 - center).normalize();
                (d0 + d1).try_normalize().unwrap_or(d1)
            };
            let a = if k == 0 {
                tangent
                    .cross(Vec3::X)
                    .try_normalize()
                    .unwrap_or_else(|| tangent.cross(Vec3::Y).normalize())
            } else {
                (prev_a - tangent * prev_a.dot(tangent))
                    .try_normalize()
                    .unwrap_or_else(|| {
                        tangent
                            .cross(Vec3::X)
                            .try_normalize()
                            .unwrap_or_else(|| tangent.cross(Vec3::Y).normalize())
                    })
            };
            let b = a.cross(tangent).normalize();
            prev_a = a;

            let ring = std::array::from_fn(|i| {
                let angle = (i % SIDES) as f32 * TAU / SIDES as f32;
                let radial = a * angle.cos() + b * angle.sin();
                let mut point = center + radial * radius;
                if k == 0 && center == Vec3::ZERO {
                    point.y = 0.0;
                }
                (point, radial, [i as f32 / SIDES as f32, v])
            });
            rings.push(ring);
        }

        for seg in 0..rings.len() - 1 {
            for i in 0..SIDES {
                let (pa, na, uva) = rings[seg][i];
                let (pb, nb, uvb) = rings[seg][i + 1];
                let (pc, nc, uvc) = rings[seg + 1][i];
                let (pd, nd, uvd) = rings[seg + 1][i + 1];
                self.face(
                    [(pa, uva), (pc, uvc), (pb, uvb)],
                    color,
                    surface,
                    Some([na, nc, nb]),
                );
                self.face(
                    [(pb, uvb), (pc, uvc), (pd, uvd)],
                    color,
                    surface,
                    Some([nb, nc, nd]),
                );
            }
        }
    }

    fn branch(
        &mut self,
        start: Vec3,
        end: Vec3,
        [base, tip]: [f32; 2],
        color: Vec3,
        surface: Surface,
        [v0, v1]: [f32; 2],
    ) {
        let direction = (end - start).normalize();
        let a = direction
            .cross(Vec3::X)
            .try_normalize()
            .unwrap_or_else(|| direction.cross(Vec3::Y).normalize());
        let b = a.cross(direction);
        let ring = |i: usize| {
            let angle = i as f32 * TAU / 7.0;
            a * angle.cos() + b * angle.sin()
        };
        for i in 0..7 {
            let [u, v] = [ring(i), ring(i + 1)];
            let bottom = |radial: Vec3| {
                let point = start + base * radial;
                if start == Vec3::ZERO {
                    Vec3::new(point.x, 0.0, point.z)
                } else {
                    point
                }
            };
            let [u0, u1] = [i as f32 / 7.0, (i + 1) as f32 / 7.0];
            let a = (bottom(u), [u0, v0]);
            let b = (bottom(v), [u1, v0]);
            let c = (end + tip * u, [u0, v1]);
            let d = (end + tip * v, [u1, v1]);
            self.face([a, c, b], color, surface, Some([u, u, v]));
            self.face([b, c, d], color, surface, Some([v, u, v]));
        }
    }

    fn volume(
        &mut self,
        center: Vec3,
        radius: Vec2,
        profile: &[(f32, f32)],
        color: Vec3,
        surface: Surface,
    ) {
        let min_y = profile[0].0;
        let max_y = profile[profile.len() - 1].0;
        let ramp_center = center + Vec3::Y * ((min_y + max_y) * 0.5);
        let height = (max_y - min_y) * 0.5;
        let inverse = Vec3::new(
            1.0 / radius.x.powi(2),
            1.0 / height.powi(2),
            1.0 / radius.y.powi(2),
        );
        let ring = |layer: usize, side: usize| {
            let (y, scale) = profile[layer];
            let angle = (side % 9) as f32 * TAU / 9.0 + (layer % 2) as f32 * 0.27;
            let irregularity = 0.91 + 0.11 * (angle * 3.0 + layer as f32).cos();
            let position = center
                + Vec3::new(
                    radius.x * angle.cos() * scale * irregularity,
                    y,
                    radius.y * angle.sin() * scale * irregularity,
                );
            let v = (y - min_y) / (max_y - min_y);
            (position, [side as f32 / 9.0, 1.0 - v])
        };
        for layer in 0..profile.len() - 1 {
            for side in 0..9 {
                let a = ring(layer, side);
                let b = ring(layer, side + 1);
                let c = ring(layer + 1, side);
                let d = ring(layer + 1, side + 1);
                for corners in [[a, c, b], [b, c, d]] {
                    let normals = corners
                        .map(|(position, _)| ((position - ramp_center) * inverse).normalize());
                    self.face(corners, color, surface, Some(normals));
                }
            }
        }
    }

    /// Build a closed, radially sculpted shell of `layers` rings (with poles at `0` and
    /// `layers - 1`) and `sides` circumferential segments, computing smooth area-weighted shared
    /// normals across every seam and pole.
    fn sculpt_shell(
        &mut self,
        layers: usize,
        sides: usize,
        surface: Surface,
        vertex: impl Fn(usize, usize) -> (Vec3, Vec3, [f32; 2]),
    ) {
        assert!(layers >= 3 && sides >= 3);
        let mut positions = Vec::with_capacity(layers * (sides + 1));
        let mut colors = Vec::with_capacity(layers * (sides + 1));
        let mut uvs = Vec::with_capacity(layers * (sides + 1));

        for layer in 0..layers {
            for side in 0..=sides {
                let (pos, col, [u, v]) = vertex(layer, side);
                positions.push(pos);
                colors.push(col);
                uvs.push([u.clamp(0.0, 1.0), v.clamp(0.0, 1.0)]);
            }
        }

        let stride = sides + 1;
        let pole_or_grid = |layer: usize, side: usize| -> usize {
            if layer == 0 {
                0
            } else if layer + 1 == layers {
                (layers - 1) * sides
            } else {
                layer * sides + (side % sides)
            }
        };

        let mut normals = vec![Vec3::ZERO; layers * sides];
        for layer in 0..layers - 1 {
            for side in 0..sides {
                let a = layer * stride + side;
                let b = a + 1;
                let c = (layer + 1) * stride + side;
                let d = c + 1;

                let [ia, ib, ic, id] = [
                    pole_or_grid(layer, side),
                    pole_or_grid(layer, side + 1),
                    pole_or_grid(layer + 1, side),
                    pole_or_grid(layer + 1, side + 1),
                ];

                let n1 = (positions[c] - positions[a]).cross(positions[b] - positions[a]);
                if n1.length_squared() > 1e-12 {
                    normals[ia] += n1;
                    normals[ic] += n1;
                    normals[ib] += n1;
                }
                let n2 = (positions[c] - positions[b]).cross(positions[d] - positions[b]);
                if n2.length_squared() > 1e-12 {
                    normals[ib] += n2;
                    normals[ic] += n2;
                    normals[id] += n2;
                }
            }
        }

        for (i, n) in normals.iter_mut().enumerate() {
            let fallback = if i == 0 { Vec3::NEG_Y } else { Vec3::Y };
            *n = n.try_normalize().unwrap_or(fallback);
        }

        for layer in 0..layers - 1 {
            for side in 0..sides {
                let a = layer * stride + side;
                let b = a + 1;
                let c = (layer + 1) * stride + side;
                let d = c + 1;

                let [na, nb, nc, nd] = [
                    normals[pole_or_grid(layer, side)],
                    normals[pole_or_grid(layer, side + 1)],
                    normals[pole_or_grid(layer + 1, side)],
                    normals[pole_or_grid(layer + 1, side + 1)],
                ];

                self.face_colored(
                    [(positions[a], uvs[a]), (positions[c], uvs[c]), (positions[b], uvs[b])],
                    [colors[a], colors[c], colors[b]],
                    surface,
                    Some([na, nc, nb]),
                );
                self.face_colored(
                    [(positions[b], uvs[b]), (positions[c], uvs[c]), (positions[d], uvs[d])],
                    [colors[b], colors[c], colors[d]],
                    surface,
                    Some([nb, nc, nd]),
                );
            }
        }
    }

    /// Sculpt a multi-lobed ruffled foliage cushion, terraced shelf, needle plate, or lacy
    /// parasol canopy with overhanging scalloped skirts and baked underside ambient occlusion.
    fn foliage_cluster(&mut self, spec: ClusterSpec) {
        let ClusterSpec {
            center,
            radius_xz,
            rise,
            depth,
            sides,
            yaw,
            seed,
            lobe_depth,
            droop,
            ruffle,
            tuck_y,
            underside_ao,
            top_light,
            thin,
            max_u,
            surface,
            color,
        } = spec;

        // (y_offset, r_lobe, r_notch, droop_y, wave_weight, ao_shade, v_coord)
        let thick_layers: [(f32, f32, f32, f32, f32, f32, f32); 6] = [
            (-depth, 0.00, 0.00, 0.00, 0.00, underside_ao, 1.00),
            (-depth * tuck_y, 0.68, 0.52, 0.00, 0.00, underside_ao + 0.09, 0.96),
            (
                -depth * 0.24,
                1.05,
                1.05 - lobe_depth,
                -droop,
                0.35,
                0.93,
                0.86,
            ),
            (
                rise * 0.30,
                0.88,
                0.88 - lobe_depth * 0.62,
                -droop * 0.20,
                0.80,
                1.04,
                0.52,
            ),
            (rise * 0.72, 0.49, 0.43, 0.00, 0.65, top_light - 0.05, 0.22),
            (rise, 0.00, 0.00, 0.00, 0.00, top_light, 0.00),
        ];
        let thin_layers: [(f32, f32, f32, f32, f32, f32, f32); 5] = [
            (-depth, 0.00, 0.00, 0.00, 0.00, underside_ao, 1.00),
            (-depth * tuck_y, 0.70, 0.55, 0.00, 0.00, underside_ao + 0.09, 0.95),
            (
                -depth * 0.16,
                1.05,
                1.05 - lobe_depth,
                -droop,
                0.45,
                0.95,
                0.84,
            ),
            (rise * 0.56, 0.66, 0.60, 0.00, 0.70, top_light - 0.06, 0.34),
            (rise, 0.00, 0.00, 0.00, 0.00, top_light, 0.00),
        ];
        let layers: &[(f32, f32, f32, f32, f32, f32, f32)] =
            if thin { &thin_layers } else { &thick_layers };

        self.sculpt_shell(layers.len(), sides, surface, |layer, side| {
            let (y_off, r_lobe, r_notch, layer_droop, wave_w, shade, v) = layers[layer];
            let s = side % sides;
            let is_lobe = s.is_multiple_of(2);
            let angle = s as f32 * TAU / sides as f32 + yaw;
            let u = folded_u(side, sides, max_u);

            if r_lobe == 0.0 {
                return (center + Vec3::Y * y_off, color * shade, [u, v]);
            }

            let asym = 0.90
                + 0.12 * (angle * 2.0 + seed).sin()
                + 0.07 * (angle * 3.0 - seed * 1.7).cos();
            let r_scale = (if is_lobe { r_lobe } else { r_notch }) * asym;
            let droop_off = if is_lobe {
                layer_droop
            } else {
                -layer_droop * 0.25
            };
            let y_bump = wave_w
                * rise
                * ruffle
                * (0.18 * (angle * 2.0 + seed * 1.3).cos() + 0.10 * (angle * 3.0 - seed).sin());
            let pos = center
                + Vec3::new(
                    radius_xz.x * r_scale * angle.cos(),
                    y_off + droop_off + y_bump,
                    radius_xz.y * r_scale * angle.sin(),
                );
            let lobe_tint = (if is_lobe { 1.04 } else { 0.91 }) + 0.03 * (angle + seed).cos();
            (pos, color * (shade * lobe_tint), [u, v])
        });
    }

    /// Sculpt a slender pendulous weeping leaf plume or eucalyptus cascade with a hollow
    /// dark-shaded interior bell and ragged downward-sweeping scalloped curtain fringes.
    #[allow(clippy::too_many_arguments)]
    fn weeping_plume(
        &mut self,
        center: Vec3,
        radius_xz: Vec2,
        rise: f32,
        hang: f32,
        lobe_depth: f32,
        yaw: f32,
        seed: f32,
        color: Vec3,
    ) {
        const SIDES: usize = 10;
        // (y_offset, r_lobe, r_notch, droop_y, shade, v_coord)
        let layers: [(f32, f32, f32, f32, f32, f32); 6] = [
            (-hang * 0.56, 0.00, 0.00, 0.00, 0.54, 1.00),
            (-hang * 0.92, 0.86, 0.86 - lobe_depth, -hang * 0.16, 0.78, 1.00),
            (
                -hang * 0.22,
                1.02,
                1.02 - lobe_depth * 0.85,
                -hang * 0.06,
                0.95,
                0.72,
            ),
            (rise * 0.28, 0.76, 0.76 - lobe_depth * 0.50, 0.00, 1.05, 0.42),
            (rise * 0.70, 0.39, 0.33, 0.00, 1.13, 0.16),
            (rise, 0.00, 0.00, 0.00, 1.18, 0.00),
        ];

        self.sculpt_shell(layers.len(), SIDES, Surface::Leaves, |layer, side| {
            let (y_off, r_lobe, r_notch, layer_droop, shade, v) = layers[layer];
            let s = side % SIDES;
            let is_lobe = s.is_multiple_of(2);
            let angle = s as f32 * TAU / SIDES as f32 + yaw;
            let u = folded_u(side, SIDES, 1.0);

            if r_lobe == 0.0 {
                return (center + Vec3::Y * y_off, color * shade, [u, v]);
            }

            let asym = 0.90
                + 0.13 * (angle * 2.0 + seed).sin()
                + 0.06 * (angle * 3.0 - seed * 1.4).cos();
            let r_scale = (if is_lobe { r_lobe } else { r_notch }) * asym;
            let droop_off = if is_lobe {
                layer_droop
            } else {
                -layer_droop * 1.10
            };
            let pos = center
                + Vec3::new(
                    radius_xz.x * r_scale * angle.cos(),
                    y_off + droop_off,
                    radius_xz.y * r_scale * angle.sin(),
                );
            let lobe_tint = if is_lobe { 1.04 } else { 0.89 };
            (pos, color * (shade * lobe_tint), [u, v])
        });
    }

    /// Sculpt an eccentric, outward-sweeping alpine spruce bough fan with scalloped drooping
    /// outer needle tips, tucked shaded underside, and arched upper ridge.
    #[allow(clippy::too_many_arguments)]
    fn spruce_bough(
        &mut self,
        stem_base: Vec3,
        direction: Vec3,
        reach: f32,
        width: f32,
        droop: f32,
        rise: f32,
        seed: f32,
        color: Vec3,
    ) {
        const SIDES: usize = 10;
        let yaw = direction.z.atan2(direction.x);
        let forward = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        let side_axis = Vec3::new(-yaw.sin(), 0.0, yaw.cos());
        let pole_anchor = stem_base + forward * (reach * 0.24);

        // (y_offset, r_lobe, r_notch, droop_y, shade, v_coord)
        let layers: [(f32, f32, f32, f32, f32, f32); 5] = [
            (-droop * 0.55, 0.00, 0.00, 0.00, 0.54, 1.00),
            (-droop * 0.36, 0.70, 0.54, -droop * 0.18, 0.66, 0.96),
            (0.00, 1.05, 0.75, -droop, 0.94, 0.88),
            (rise * 0.45, 0.66, 0.54, -droop * 0.25, 1.06, 0.44),
            (rise, 0.00, 0.00, 0.00, 1.15, 0.00),
        ];

        self.sculpt_shell(layers.len(), SIDES, Surface::Needles, |layer, side| {
            let (y_off, r_lobe, r_notch, layer_droop, shade, v) = layers[layer];
            let s = side % SIDES;
            let is_lobe = s.is_multiple_of(2);
            let delta = s as f32 * TAU / SIDES as f32;
            let u = folded_u(side, SIDES, 0.55);

            if r_lobe == 0.0 {
                return (pole_anchor + Vec3::Y * y_off, color * shade, [u, v]);
            }

            let cos_d = delta.cos();
            let sin_d = delta.sin();
            let wobble = 0.92 + 0.09 * (delta * 2.0 + seed).sin();
            let r_scale = (if is_lobe { r_lobe } else { r_notch }) * wobble;
            let fwd_reach = if cos_d >= 0.0 {
                reach * 0.88
            } else {
                reach * 0.28
            };
            let forward_weight = 0.35 + 0.65 * (0.5 + 0.5 * cos_d);
            let droop_off = (if is_lobe {
                layer_droop
            } else {
                -layer_droop * 0.25
            }) * forward_weight;

            let pos = pole_anchor
                + forward * (cos_d * fwd_reach * r_scale)
                + side_axis * (sin_d * width * r_scale)
                + Vec3::Y * (y_off + droop_off);
            let lobe_tint = if is_lobe { 1.04 } else { 0.89 };
            (pos, color * (shade * lobe_tint), [u, v])
        });
    }

    /// Sculpt a concave cupped Araucaria pine-needle saucer tuft with ragged radiating
    /// scalloped needle spikes and a dark shaded bowl underside.
    fn araucaria_tuft(
        &mut self,
        center: Vec3,
        radius: f32,
        depth: f32,
        yaw: f32,
        seed: f32,
        color: Vec3,
    ) {
        const SIDES: usize = 10;
        // (y_offset, r_lobe, r_notch, tip_lift_y, shade, v_coord)
        let layers: [(f32, f32, f32, f32, f32, f32); 5] = [
            (-depth * 1.10, 0.00, 0.00, 0.00, 0.54, 1.00),
            (-depth * 0.68, 0.72, 0.56, 0.00, 0.64, 0.96),
            (depth * 0.62, 1.08, 0.76, depth * 0.34, 1.02, 0.86),
            (depth * 0.14, 0.52, 0.44, 0.00, 1.08, 0.38),
            (depth * 0.32, 0.00, 0.00, 0.00, 1.16, 0.00),
        ];

        self.sculpt_shell(layers.len(), SIDES, Surface::Needles, |layer, side| {
            let (y_off, r_lobe, r_notch, tip_lift, shade, v) = layers[layer];
            let s = side % SIDES;
            let is_lobe = s.is_multiple_of(2);
            let angle = s as f32 * TAU / SIDES as f32 + yaw;
            let u = folded_u(side, SIDES, 0.55);

            if r_lobe == 0.0 {
                return (center + Vec3::Y * y_off, color * shade, [u, v]);
            }

            let asym = 0.91 + 0.11 * (angle * 2.0 + seed).sin();
            let r_scale = (if is_lobe { r_lobe } else { r_notch }) * asym;
            let y_lift = if is_lobe {
                tip_lift
            } else {
                -tip_lift * 0.30
            };
            let pos = center
                + Vec3::new(
                    radius * r_scale * angle.cos(),
                    y_off + y_lift,
                    radius * 0.94 * r_scale * angle.sin(),
                );
            let lobe_tint = if is_lobe { 1.05 } else { 0.88 };
            (pos, color * (shade * lobe_tint), [u, v])
        });
    }

    /// Add a sculpted palm crown heart sheath and a tight cluster of 4 tucked coconuts beneath
    /// the frond hub.
    fn palm_crown(&mut self, bark: Vec3) {
        let sheath_color = bark * 0.86;
        let sheath: [(f32, f32, f32, f32); 4] = [
            (-0.19, 0.00, 0.56, 1.00),
            (-0.11, 0.096, 0.74, 0.68),
            (0.00, 0.086, 0.94, 0.30),
            (0.08, 0.00, 1.06, 0.00),
        ];
        self.sculpt_shell(sheath.len(), 8, Surface::PalmBark, |layer, side| {
            let (y, r, shade, v) = sheath[layer];
            let angle = (side % 8) as f32 * TAU / 8.0;
            let u = folded_u(side, 8, 1.0);
            let pos = Vec3::new(r * angle.cos(), y, r * angle.sin());
            (pos, sheath_color * shade, [u, v])
        });

        let nut_color = paint([92, 62, 38]);
        let nut_layers: [(f32, f32, f32, f32); 4] = [
            (-0.056, 0.00, 0.56, 1.00),
            (-0.018, 0.94, 0.74, 0.66),
            (0.022, 0.88, 0.96, 0.32),
            (0.056, 0.00, 1.10, 0.00),
        ];
        for (i, ang) in [0.45_f32, 2.02, 3.60, 5.15].into_iter().enumerate() {
            let offset = Vec3::new(ang.cos() * 0.072, -0.048 - (i % 2) as f32 * 0.012, ang.sin() * 0.072);
            self.sculpt_shell(nut_layers.len(), 6, Surface::Bark, |layer, side| {
                let (y, r, shade, v) = nut_layers[layer];
                let a = (side % 6) as f32 * TAU / 6.0 + ang;
                let u = folded_u(side, 6, 1.0);
                let pos = offset + Vec3::new(r * 0.046 * a.cos(), y, r * 0.044 * a.sin());
                (pos, nut_color * shade, [u, v])
            });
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
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
    }
}

#[derive(Component)]
pub(crate) struct Canopy {
    pub phase: f32,
    pub near: Handle<Mesh>,
    pub far: Handle<Mesh>,
}

pub(crate) fn sway(
    time: Res<Time>,
    camera: Res<crate::IsoCamera>,
    mut canopies: Query<(&Canopy, &mut Transform, &mut Mesh3d)>,
) {
    let distant = camera.zoom < 0.35;
    for (canopy, mut transform, mut mesh) in &mut canopies {
        let target = if distant { &canopy.far } else { &canopy.near };
        if &mesh.0 != target {
            mesh.0 = target.clone();
            transform.rotation = Quat::IDENTITY;
        }
        if distant {
            continue;
        }
        let phase = time.elapsed_secs() * 1.25 + canopy.phase;
        transform.rotation = Quat::from_rotation_x(phase.sin() * 0.037)
            * Quat::from_rotation_z((phase * 0.73).cos() * 0.043);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn new_pines_keep_all_conifer_shapes_in_the_scene() {
        use sf3k_sim::{CellObject, TerrainStyle, WorldGen};

        let (_, crown, _, pivot) = Tree::Pine.meshes();
        let Some(VertexAttributeValues::Float32x3(positions)) =
            crown.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing pine positions");
        };
        let widest = |bottom, top| {
            positions
                .iter()
                .filter(|p| p[1] >= bottom && p[1] < top)
                .map(|&[x, _, z]| x.hypot(z))
                .fold(0.0, f32::max)
        };
        assert!(widest(0.0, 0.8) > 0.72);
        assert!(widest(1.7, 2.6) < 0.45);
        assert!(positions.iter().any(|position| position[1] + pivot.y > 3.5));

        let world = WorldGen {
            seed: 1,
            style: TerrainStyle::Rolling,
        }
        .generate();
        let mut conifers = [0; 4];
        for cell in world
            .grid
            .cells()
            .filter(|&cell| world.grid.feature(cell) == Some(CellObject::Tree))
        {
            let hash = cell.x.wrapping_mul(0x9e37_79b9) ^ cell.y.wrapping_mul(0x85eb_ca6b);
            match Tree::ALL[Tree::species_for_cell(&world.grid, cell, hash)] {
                Tree::UmbrellaPine => conifers[0] += 1,
                Tree::Spruce => conifers[1] += 1,
                Tree::Pine => conifers[2] += 1,
                Tree::ThreeTierPine => conifers[3] += 1,
                _ => {}
            }
        }
        assert!(conifers.into_iter().all(|count| count > 0), "{conifers:?}");
    }

    #[test]
    fn adjacent_canopy_triangles_share_lighting_normals() {
        let mut canopy = Geometry::default();
        canopy.volume(
            Vec3::ZERO,
            Vec2::new(0.65, 0.41),
            &[(-0.4, 0.0), (-0.2, 0.8), (0.05, 1.0), (0.4, 0.0)],
            Vec3::ONE,
            Surface::Needles,
        );
        let mut shared = 0;
        for (i, &position) in canopy.positions.iter().enumerate() {
            let normal = Vec3::from_array(canopy.normals[i]);
            assert!((normal.length() - 1.0).abs() < 1e-5);
            for j in i + 1..canopy.positions.len() {
                if position == canopy.positions[j] {
                    shared += 1;
                    assert_eq!(canopy.normals[i], canopy.normals[j]);
                }
            }
        }
        assert!(shared > 0);
    }

    #[test]
    fn each_species_has_a_grounded_trunk_and_separate_canopy() {
        for species in Tree::ALL {
            let (trunk, crown, distant, pivot) = species.meshes();
            let Some(VertexAttributeValues::Float32x3(positions)) =
                trunk.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("missing trunk positions");
            };
            assert!(positions.iter().all(|p| p[1] >= 0.0));
            assert!(positions.iter().any(|p| p[1] < 0.02));
            assert!(pivot.y > 0.0 && crown.count_vertices() >= 96);
            assert!(distant.count_vertices() <= 108);
            assert!(distant.count_vertices() < crown.count_vertices());
            let trunk_top = positions
                .iter()
                .map(|&p| Vec3::from_array(p))
                .any(|position| position.distance(pivot) < 0.10);
            assert!(trunk_top, "trunk must reach the canopy pivot");
        }
    }

    #[test]
    fn trunk_bend_is_watertight_across_all_species() {
        for species in Tree::ALL {
            let (trunk, _, _, pivot) = species.meshes();
            let Some(VertexAttributeValues::Float32x3(positions)) =
                trunk.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("missing trunk positions");
            };
            // Every interior ring vertex (strictly between ground y=0 and top cap) must be
            // shared by both the segment below and the segment above (at least 6 triangle corners).
            let mut interior_count = 0;
            for &p in positions {
                if p[1] > 0.05 && p[1] < pivot.y - 0.15 {
                    interior_count += 1;
                    let shared = positions.iter().filter(|&&q| q == p).count();
                    assert!(
                        shared >= 6,
                        "trunk interior vertex {p:?} is disconnected (only {shared} incident corners)"
                    );
                }
            }
            assert!(interior_count > 0);
        }
    }

    #[test]
    fn groves_cluster_compatible_species_and_keep_palms_near_water() {
        use sf3k_sim::{CellObject, TerrainStyle, WorldGen};
        let world = WorldGen {
            seed: 1,
            style: TerrainStyle::Rolling,
        }
        .generate();
        let grid = &world.grid;
        let is_conifer = |kind: Tree| {
            matches!(
                kind,
                Tree::Pine
                    | Tree::ThreeTierPine
                    | Tree::Spruce
                    | Tree::UmbrellaPine
                    | Tree::Araucaria
            )
        };
        let mut conifers = [0_u32; 5];
        let mut brazilian = [0_u32; 3];
        let mut same_family_pairs = 0_u32;
        let mut total_pairs = 0_u32;
        let mut inland_palms = 0_u32;

        for cell in grid
            .cells()
            .filter(|&cell| grid.feature(cell) == Some(CellObject::Tree))
        {
            let hash = cell.x.wrapping_mul(0x9e37_79b9) ^ cell.y.wrapping_mul(0x85eb_ca6b);
            let kind = Tree::ALL[Tree::species_for_cell(grid, cell, hash)];
            match kind {
                Tree::UmbrellaPine => conifers[0] += 1,
                Tree::Spruce => conifers[1] += 1,
                Tree::Pine => conifers[2] += 1,
                Tree::ThreeTierPine => conifers[3] += 1,
                Tree::Araucaria => {
                    conifers[4] += 1;
                    brazilian[0] += 1;
                }
                Tree::Ipe => brazilian[1] += 1,
                Tree::Flamboyant => brazilian[2] += 1,
                Tree::Palm if !near_water_radius(grid, cell, 4) => inland_palms += 1,
                _ => {}
            }
            // Check immediate tree neighbors for ecological family coherence
            for (dx, dy) in [(1, 0), (0, 1)] {
                let next = CellCoord::new(cell.x + dx, cell.y + dy);
                if grid.in_bounds(next) && grid.feature(next) == Some(CellObject::Tree) {
                    let nh = next.x.wrapping_mul(0x9e37_79b9) ^ next.y.wrapping_mul(0x85eb_ca6b);
                    let nkind = Tree::ALL[Tree::species_for_cell(grid, next, nh)];
                    total_pairs += 1;
                    if is_conifer(kind) == is_conifer(nkind) {
                        same_family_pairs += 1;
                    }
                }
            }
        }
        assert!(conifers.into_iter().all(|c| c > 0), "{conifers:?}");
        assert!(brazilian.into_iter().all(|c| c > 0), "{brazilian:?}");
        assert_eq!(inland_palms, 0, "palms should stay in waterside groves");
        assert!(
            total_pairs > 50 && same_family_pairs * 100 / total_pairs >= 72,
            "neighboring trees should cluster coherently ({same_family_pairs}/{total_pairs})"
        );
    }

    #[test]
    fn bare_winter_branches_exist_for_deciduous_species() {
        for species in [
            Tree::Oak,
            Tree::Birch,
            Tree::Eucalyptus,
            Tree::Piteco,
            Tree::Ipe,
            Tree::Flamboyant,
        ] {
            let mesh = species.bare_branches().expect("deciduous bare branches");
            assert!(mesh.count_vertices() >= 180);
            let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
            else {
                panic!("missing bare branch UVs");
            };
            let (triangles, remainder) = uvs.as_chunks::<3>();
            assert!(remainder.is_empty());
            assert!(triangles.iter().all(|tri| {
                let tiles = tri.map(|[u, v]| [(u * 3.0).floor() as u32, (v * 2.0).floor() as u32]);
                tiles[0][0] < 3 && tiles[0][1] == 0 && tiles.iter().all(|&t| t == tiles[0])
            }));
        }
        assert!(Tree::Pine.bare_branches().is_none());
    }

    #[test]
    fn tree_triangles_stay_inside_their_texture_swatches() {
        for species in Tree::ALL {
            let (trunk, crown, distant, _) = species.meshes();
            for mesh in [trunk, crown, distant] {
                let Some(VertexAttributeValues::Float32x2(uvs)) =
                    mesh.attribute(Mesh::ATTRIBUTE_UV_0)
                else {
                    panic!("missing tree UVs");
                };
                assert_eq!(uvs.len(), mesh.count_vertices());
                let (triangles, remainder) = uvs.as_chunks::<3>();
                assert!(remainder.is_empty());
                assert!(triangles.iter().all(|triangle| {
                    let tiles =
                        triangle.map(|[u, v]| [(u * 3.0).floor() as u32, (v * 2.0).floor() as u32]);
                    tiles[0][0] < 3 && tiles[0][1] < 2 && tiles.iter().all(|&tile| tile == tiles[0])
                }));
            }
        }
    }

    #[test]
    fn all_species_near_canopies_have_valid_unit_normals_positions_and_ao_shading() {
        for species in Tree::ALL {
            let (_, crown, distant, _) = species.meshes();
            let count = crown.count_vertices();
            let max_verts = if matches!(species, Tree::Pine | Tree::Araucaria) {
                3500
            } else {
                1900
            };
            assert!(
                (450..=max_verts).contains(&count),
                "{} canopy vertex count {count} out of budget (450..={max_verts})",
                species.index()
            );
            assert!(count > distant.count_vertices());

            let Some(VertexAttributeValues::Float32x3(positions)) =
                crown.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("missing crown positions");
            };
            let Some(VertexAttributeValues::Float32x3(normals)) =
                crown.attribute(Mesh::ATTRIBUTE_NORMAL)
            else {
                panic!("missing crown normals");
            };
            let Some(VertexAttributeValues::Float32x4(colors)) =
                crown.attribute(Mesh::ATTRIBUTE_COLOR)
            else {
                panic!("missing crown colors");
            };
            let Some(VertexAttributeValues::Float32x2(uvs)) =
                crown.attribute(Mesh::ATTRIBUTE_UV_0)
            else {
                panic!("missing crown UVs");
            };

            assert_eq!(positions.len(), count);
            assert_eq!(normals.len(), count);
            assert_eq!(colors.len(), count);
            assert_eq!(uvs.len(), count);

            for (i, &n) in normals.iter().enumerate() {
                let p = Vec3::from_array(positions[i]);
                let nv = Vec3::from_array(n);
                assert!(p.is_finite(), "non-finite position in species {}", species.index());
                assert!(nv.is_finite(), "non-finite normal in species {}", species.index());
                assert!(
                    (nv.length() - 1.0).abs() < 1e-4,
                    "non-unit normal {nv:?} in species {}",
                    species.index()
                );
                let [u, v] = uvs[i];
                assert!(
                    u.is_finite()
                        && v.is_finite()
                        && (0.0..=1.0).contains(&u)
                        && (0.0..=1.0).contains(&v),
                    "UV out of bounds {:?} in species {}",
                    [u, v],
                    species.index()
                );
            }

            let (tris, rem) = positions.as_chunks::<3>();
            assert!(rem.is_empty());
            for &[a, b, c] in tris {
                let area = (Vec3::from_array(b) - Vec3::from_array(a))
                    .cross(Vec3::from_array(c) - Vec3::from_array(a))
                    .length();
                assert!(area > 1e-7, "degenerate triangle in species {}", species.index());
            }

            let mut min_luma = f32::MAX;
            let mut max_luma = 0.0_f32;
            for &[r, g, b, a] in colors {
                assert!(r.is_finite() && g.is_finite() && b.is_finite() && a == 1.0);
                assert!(r >= 0.0 && g >= 0.0 && b >= 0.0);
                let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                min_luma = min_luma.min(luma);
                max_luma = max_luma.max(luma);
            }
            assert!(
                max_luma > min_luma * 1.25,
                "species {} lacks sculpted AO/light shading contrast ({min_luma}..{max_luma})",
                species.index()
            );
        }
    }

    #[test]
    fn sculpted_canopy_helpers_share_normals_and_sculpt_non_spherical_profiles() {
        let mut cluster = Geometry::default();
        cluster.foliage_cluster(ClusterSpec {
            center: Vec3::ZERO,
            radius_xz: Vec2::new(0.60, 0.55),
            rise: 0.44,
            depth: 0.28,
            sides: 12,
            yaw: 0.25,
            seed: 1.5,
            lobe_depth: 0.28,
            droop: 0.11,
            ruffle: 0.26,
            tuck_y: 0.72,
            underside_ao: 0.56,
            top_light: 1.16,
            thin: false,
            max_u: 1.0,
            surface: Surface::Leaves,
            color: Vec3::ONE,
        });
        let mut shared = 0;
        for (i, &pos) in cluster.positions.iter().enumerate() {
            let n = Vec3::from_array(cluster.normals[i]);
            assert!((n.length() - 1.0).abs() < 1e-4);
            for j in i + 1..cluster.positions.len() {
                if pos == cluster.positions[j] {
                    shared += 1;
                    assert_eq!(cluster.normals[i], cluster.normals[j]);
                }
            }
        }
        assert!(shared > 0);

        let mut tuft = Geometry::default();
        tuft.araucaria_tuft(Vec3::ZERO, 0.40, 0.10, 0.0, 0.0, Vec3::ONE);
        let rim_max_y = tuft
            .positions
            .iter()
            .filter(|&[x, _, z]| x.hypot(*z) > 0.30)
            .map(|p| p[1])
            .fold(f32::NEG_INFINITY, f32::max);
        let center_top_y = tuft
            .positions
            .iter()
            .filter(|&[x, _, z]| x.hypot(*z) < 0.05)
            .map(|p| p[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            rim_max_y > center_top_y,
            "araucaria tuft should form a concave saucer (rim {rim_max_y} > center {center_top_y})"
        );

        let mut bough = Geometry::default();
        bough.spruce_bough(Vec3::ZERO, Vec3::X, 0.65, 0.34, 0.15, 0.24, 0.0, Vec3::ONE);
        let top_uv_y = bough
            .positions
            .iter()
            .zip(bough.uv.iter())
            .max_by(|(a, _), (b, _)| a[1].total_cmp(&b[1]))
            .map(|(_, uv)| uv[1])
            .unwrap();
        let lowest_tip_uv_y = bough
            .positions
            .iter()
            .zip(bough.uv.iter())
            .min_by(|(a, _), (b, _)| a[1].total_cmp(&b[1]))
            .map(|(_, uv)| uv[1])
            .unwrap();
        assert!(
            lowest_tip_uv_y > top_uv_y + 0.30,
            "Needles UVs should flow downward from upper crown ({top_uv_y}) to drooping tip ({lowest_tip_uv_y})"
        );
    }
}
