use crate::{SimWorld, scenery::SIDES};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::PrimitiveTopology;
use sf3k_sim::{CellCoord, TerrainKind};

#[derive(Resource)]
pub(crate) struct SurfaceMaterial(pub Handle<StandardMaterial>);

#[derive(Resource)]
pub(crate) struct ShoreFoamMaterial(pub Handle<StandardMaterial>);

#[derive(Component)]
pub(crate) struct LilyPad {
    pub(crate) cell: CellCoord,
    pub(crate) base_y: f32,
    pub(crate) base_yaw: f32,
    pub(crate) phase: f32,
}

pub(crate) fn flow(
    time: Res<Time>,
    world: Res<SimWorld>,
    surface: Res<SurfaceMaterial>,
    foam: Option<Res<ShoreFoamMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut pads: Query<(&LilyPad, &mut Transform, &mut Visibility)>,
) {
    let seconds = time.elapsed_secs();
    if let Some(mut material) = materials.get_mut(&surface.0) {
        // Gentle river drift with subtle cross-current ripple sway
        let drift_u = seconds * 0.055 + (seconds * 0.45).sin() * 0.012;
        let drift_v = seconds * -0.155 + (seconds * 0.35).cos() * 0.008;
        material.uv_transform.translation = Vec2::new(drift_u, drift_v).rem_euclid(Vec2::ONE);
    }
    if let Some(foam) = foam
        && let Some(mut material) = materials.get_mut(&foam.0)
    {
        // Soft breathing shoreline lapping shimmer
        let pulse = 0.50 + 0.16 * (seconds * 1.55).sin();
        material.base_color.set_alpha(pulse);
        material.uv_transform.translation =
            Vec2::new(seconds * -0.025, seconds * -0.065).rem_euclid(Vec2::ONE);
    }
    let grid = &world.0.grid;
    for (pad, mut transform, mut visibility) in &mut pads {
        if grid.ground(pad.cell) != TerrainKind::Water || grid.feature(pad.cell).is_some() {
            *visibility = Visibility::Hidden;
            continue;
        }
        *visibility = Visibility::Inherited;
        let bob = (seconds * 1.7 + pad.phase).sin();
        let sway = (seconds * 0.9 + pad.phase * 1.3).cos();
        transform.translation.y = pad.base_y + bob * 0.004;
        transform.rotation = Quat::from_rotation_y(pad.base_yaw + sway * 0.08)
            * Quat::from_rotation_z(bob * 0.035);
    }
}

pub(crate) fn channel(mask: usize) -> Mesh {
    let rim = 0.09;
    let mut positions = Vec::new();
    let mut rectangle = |min: Vec2, max: Vec2| {
        let a = [min.x, 0.007, min.y];
        let b = [max.x, 0.007, min.y];
        let c = [max.x, 0.007, max.y];
        let d = [min.x, 0.007, max.y];
        positions.extend([a, c, b, a, d, c]);
    };
    rectangle(Vec2::splat(-rim), Vec2::splat(rim));
    for (index, side) in SIDES.into_iter().enumerate() {
        if mask & (1 << index) != 0 {
            let direction = side.as_vec2();
            let center = direction * (0.5 + rim) * 0.5;
            let half = Vec2::splat(rim) + direction.abs() * ((0.5 - rim) * 0.5 - rim);
            rectangle(center - half, center + half);
        }
    }
    let uv: Vec<_> = positions.iter().map(|&[x, _, z]| [x * 0.65, z * 0.65]).collect();
    // Vibrant clear irrigation-canal turquoise-blue multiplying the luminous current.png caustics
    let canal = Color::srgb_u8(66, 152, 188).to_linear();
    let colors = vec![[canal.red, canal.green, canal.blue, 1.0]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        vec![[0.0, 1.0, 0.0]; positions.len()],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn channel_has_a_matching_water_edge_at_every_connected_tile() {
        for mask in 0..16 {
            let mesh = channel(mask);
            let Some(VertexAttributeValues::Float32x3(vertices)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("no channel positions");
            };
            for (i, side) in SIDES.into_iter().enumerate() {
                let edge = vertices
                    .iter()
                    .filter(|p| (p[0] * side.x as f32 + p[2] * side.y as f32 - 0.5).abs() < 1e-6)
                    .count();
                assert_eq!(edge > 0, mask & (1 << i) != 0);
            }
        }
    }
}
