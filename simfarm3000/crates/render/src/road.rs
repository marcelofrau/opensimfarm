use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::PrimitiveTopology;

#[derive(Clone, Copy)]
pub(crate) enum Surface {
    Shoulder,
    Dirt,
    Asphalt,
}

pub(crate) fn road_surface(mask: usize, surface: Surface) -> Mesh {
    let (half, height, inside) = match surface {
        Surface::Shoulder => (0.38, 0.006, 1.),
        Surface::Dirt => (0.34, 0.010, 0.65),
        Surface::Asphalt => (0.34, 0.012, 0.78),
    };
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    for (x, x_link) in [(1.0, 1), (-1.0, 4)] {
        for (z, z_link) in [(1.0, 2), (-1.0, 8)] {
            let x_open = mask & x_link != 0;
            let z_open = mask & z_link != 0;
            let mut outline = vec![Vec2::new(if x_open { 0.5 } else { half }, 0.0)];
            if x_open {
                outline.push(Vec2::new(0.5, half));
            }
            if x_open && z_open {
                // Fill the inside corner; keep both arms square at the tile boundary.
                let radius = (0.5 - half) * 0.88;
                for i in 0..=6 {
                    let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_2 / 6.).sin_cos();
                    outline.push(Vec2::splat(half + radius) - Vec2::new(s, c) * radius);
                }
            } else if !x_open && !z_open {
                let radius = half * if mask.count_ones() == 2 { 0.94 } else { 0.44 };
                for i in 0..=6 {
                    let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_2 / 6.).sin_cos();
                    outline.push(Vec2::splat(half - radius) + Vec2::new(c, s) * radius);
                }
            }
            if z_open {
                outline.push(Vec2::new(half, 0.5));
                outline.push(Vec2::new(0.0, 0.5));
            } else {
                outline.push(Vec2::new(0.0, half));
            }
            if matches!(surface, Surface::Dirt | Surface::Shoulder) {
                // Break up straight verges, keeping shared endpoints fixed.
                if x_open && !z_open {
                    outline.splice(
                        2..2,
                        [
                            Vec2::new(0.36, half + 0.012 * z),
                            Vec2::new(0.14, half - 0.018 * x),
                        ],
                    );
                } else if z_open && !x_open {
                    outline.splice(
                        1..1,
                        [
                            Vec2::new(half + 0.012 * x, 0.17),
                            Vec2::new(half - 0.017 * z, 0.35),
                        ],
                    );
                }
            }
            for edge in outline.windows(2) {
                let (a, b) = if x == z {
                    (edge[1], edge[0])
                } else {
                    (edge[0], edge[1])
                };
                let point = |p: Vec2| [p.x * x, height, p.y * z];
                // Hold open edges at the tile boundary so the paint continues across seams.
                let inset = |p: Vec2, factor: f32| {
                    let shift = |v| if v == 0.5 { v } else { v * factor };
                    point(Vec2::new(shift(p.x), shift(p.y)))
                };
                positions.extend([[0.0, height, 0.0], inset(a, inside), inset(b, inside)]);
                let crown = if matches!(surface, Surface::Shoulder) {
                    [0.32, 0.26, 0.24, 1.]
                } else {
                    [1.; 4]
                };
                colors.extend([crown; 3]);
                if inside < 1. && !(a.x == 0.5 && b.x == 0.5 || a.y == 0.5 && b.y == 0.5) {
                    let (mut ai, mut bi) = (inset(a, inside), inset(b, inside));
                    if matches!(surface, Surface::Asphalt) {
                        let (ap, bp) = (inset(a, 0.87), inset(b, 0.87));
                        positions.extend([ai, ap, bp, ai, bp, bi]);
                        colors.extend([[9.5, 8.6, 6.3, 1.]; 6]);
                        (ai, bi) = (ap, bp);
                    }
                    let (mut ao, mut bo) = (point(a), point(b));
                    ao[1] = 0.007;
                    bo[1] = 0.007;
                    positions.extend([ai, ao, bo, ai, bo, bi]);
                    let edge = if matches!(surface, Surface::Dirt) {
                        [0.52, 0.38, 0.28, 1.]
                    } else {
                        [0.44, 0.45, 0.50, 1.]
                    };
                    colors.extend([crown, edge, edge, crown, edge, crown]);
                }
            }
        }
    }
    let uv: Vec<_> = positions
        .iter()
        .map(|&[x, _, z]| {
            if matches!(surface, Surface::Shoulder) {
                return [x + 0.5, z + 0.5];
            }
            // Keep bilinear samples within the selected connection tile's gutter.
            let axis = |v: f32, tile: usize| (tile as f32 + 0.5 + v * 124. / 128.) / 4.;
            [axis(x, mask % 4), axis(z, mask / 4)]
        })
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        vec![[0.0, 1.0, 0.0]; positions.len()],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn road_surfaces_fill_only_connected_edges_with_upward_triangles() {
        for (half, surface) in [
            (0.34, Surface::Asphalt),
            (0.34, Surface::Dirt),
            (0.38, Surface::Shoulder),
        ] {
            for mask in 0..16 {
                let mesh = road_surface(mask, surface);
                if !matches!(surface, Surface::Shoulder) {
                    let Some(VertexAttributeValues::Float32x2(uv)) =
                        mesh.attribute(Mesh::ATTRIBUTE_UV_0)
                    else {
                        panic!("missing road UVs");
                    };
                    assert!(uv.iter().all(|[u, v]| {
                        (*u * 4.) as usize == mask % 4 && (*v * 4.) as usize == mask / 4
                    }));
                }
                let Some(VertexAttributeValues::Float32x3(positions)) =
                    mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                else {
                    panic!("missing paved surface positions");
                };
                for &[a, b, c] in positions.as_chunks::<3>().0 {
                    let [a, b, c] = [a, b, c].map(Vec3::from_array);
                    assert!((b - a).cross(c - a).y > 0.0);
                }
                for (i, (axis, sign)) in [(0, 1.0), (2, 1.0), (0, -1.0), (2, -1.0)]
                    .into_iter()
                    .enumerate()
                {
                    let edge: Vec<_> = positions.iter().filter(|p| p[axis] * sign == 0.5).collect();
                    if mask & (1 << i) == 0 {
                        assert!(edge.is_empty());
                    } else {
                        let across = 2 - axis;
                        assert!(edge.iter().all(|p| p[across].abs() <= half));
                        assert!(edge.iter().any(|p| p[across] == half));
                        assert!(edge.iter().any(|p| p[across] == -half));
                    }
                }
            }
        }
    }
}
