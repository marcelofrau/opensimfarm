use crate::IsoCamera;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::PrimitiveTopology;
use bevy::window::PrimaryWindow;

const HALF_WIDTH: f32 = 0.018;
const MAX_OPACITY: f32 = 0.10;

#[derive(Component)]
pub(crate) struct TerrainGrid;

pub(crate) fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    width: u32,
    height: u32,
) {
    commands.spawn((
        TerrainGrid,
        bevy::light::NotShadowCaster,
        Mesh3d(meshes.add(mesh(width, height))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgba(0.13, 0.16, 0.10, 0.0),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        })),
        // Above ground tiles, below road surfaces and construction previews.
        Transform::from_xyz(0.0, crate::ground::RIVER_Y - 0.002, 0.0),
        Visibility::Hidden,
    ));
}

pub(crate) fn update(
    camera: Res<IsoCamera>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut grids: Query<(&MeshMaterial3d<StandardMaterial>, &mut Visibility), With<TerrainGrid>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let opacity = opacity_for_scale(window.physical_height() as f32 / camera.viewport_height());
    for (material, mut visibility) in &mut grids {
        visibility.set_if_neq(if opacity > 0.0 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
        if opacity > 0.0
            && materials
                .get(&material.0)
                .is_some_and(|value| value.base_color.alpha() != opacity)
            && let Some(mut value) = materials.get_mut(&material.0)
        {
            value.base_color.set_alpha(opacity);
        }
    }
}

fn opacity_for_scale(pixels_per_cell: f32) -> f32 {
    // At overview zoom, subpixel lines would shimmer instead of reading as a grid.
    ((pixels_per_cell - 12.0) / 16.0).clamp(0.0, 1.0) * MAX_OPACITY
}

fn mesh(width: u32, height: u32) -> Mesh {
    let mut positions = Vec::new();
    let mut strip = |left, right, back, front| {
        let a = [left, 0.0, back];
        let b = [right, 0.0, back];
        let c = [right, 0.0, front];
        let d = [left, 0.0, front];
        positions.extend([a, c, b, a, d, c]);
    };
    for x in 1..width {
        let edge = x as f32 - 0.5;
        strip(
            edge - HALF_WIDTH,
            edge + HALF_WIDTH,
            -0.5,
            height as f32 - 0.5,
        );
    }
    for z in 1..height {
        let edge = z as f32 - 0.5;
        strip(
            -0.5,
            width as f32 - 0.5,
            edge - HALF_WIDTH,
            edge + HALF_WIDTH,
        );
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        vec![[0.0, 1.0, 0.0]; positions.len()],
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn grid_draws_only_interior_cell_boundaries() {
        let mesh = mesh(3, 2);
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("grid has no positions");
        };
        assert_eq!(positions.len(), 18);
        let (strips, _) = positions.as_chunks::<6>();
        for (strip, (axis, edge)) in strips.iter().zip([(0, 0.5), (0, 1.5), (2, 0.5)]) {
            assert!(
                strip
                    .iter()
                    .all(|p| (p[axis] - edge).abs() <= HALF_WIDTH + 1e-6)
            );
            assert!(
                strip
                    .iter()
                    .all(|p| (-0.5..=2.5).contains(&p[0]) && (-0.5..=1.5).contains(&p[2]))
            );
        }
    }

    #[test]
    fn grid_fades_before_cells_become_small() {
        assert_eq!(opacity_for_scale(7.5), 0.0);
        assert_eq!(opacity_for_scale(20.0), MAX_OPACITY * 0.5);
        assert_eq!(opacity_for_scale(30.0), MAX_OPACITY);
    }
}
