use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::PrimitiveTopology;

pub(crate) fn paved_surface(mask: usize, half: f32, height: f32, painted: bool) -> Mesh {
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
                let inside = if painted { 0.83 } else { 1.0 };
                positions.extend([[0.0, height, 0.0], inset(a, inside), inset(b, inside)]);
                colors.extend([[1.0_f32; 4]; 3]);
                if painted && !(a.x == 0.5 && b.x == 0.5 || a.y == 0.5 && b.y == 0.5) {
                    for (inner, outer, tone) in [
                        (inside, 0.89, [3.8, 3.6, 3.2, 1.]),
                        (0.89, 1., [0.63, 0.66, 0.70, 1.]),
                    ] {
                        let (ai, bi) = (inset(a, inner), inset(b, inner));
                        let (ao, bo) = (inset(a, outer), inset(b, outer));
                        positions.extend([ai, ao, bo, ai, bo, bi]);
                        colors.extend([tone; 6]);
                    }
                }
            }
        }
    }
    let uv: Vec<_> = positions
        .iter()
        .map(|&[x, _, z]| [x + 0.5, z + 0.5])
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
    fn paved_surfaces_fill_only_connected_edges_with_upward_triangles() {
        for (half, painted) in [(0.278, true), (0.353, false)] {
            for mask in 0..16 {
                let mesh = paved_surface(mask, half, 0.01, painted);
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
