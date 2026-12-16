use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::PrimitiveTopology;

pub(crate) fn paved_surface(mask: usize, half: f32, height: f32) -> Mesh {
    let mut positions = Vec::new();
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
                let flare = (0.5 - half) * 0.72;
                outline.extend([
                    Vec2::new(half + flare, half),
                    Vec2::splat(half + flare * 0.27),
                    Vec2::new(half, half + flare),
                ]);
            } else if !x_open && !z_open {
                outline.extend([Vec2::new(half, half - 0.07), Vec2::new(half - 0.07, half)]);
            }
            if z_open {
                outline.push(Vec2::new(half, 0.5));
                outline.push(Vec2::new(0.0, 0.5));
            } else {
                outline.push(Vec2::new(0.0, half));
            }
            for edge in outline.windows(2) {
                let a = [edge[0].x * x, height, edge[0].y * z];
                let b = [edge[1].x * x, height, edge[1].y * z];
                let (a, b) = if x == z { (b, a) } else { (a, b) };
                positions.extend([[0.0, height, 0.0], a, b]);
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
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn paved_surfaces_fill_only_connected_edges_with_upward_triangles() {
        for half in [0.27, 0.36] {
            for mask in 0..16 {
                let mesh = paved_surface(mask, half, 0.01);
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
