use std::collections::BTreeMap;
use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use sf3k_sim::{
    CellCoord, CornStage, FieldBounds, FieldId, PLOT_SIZE, START_FARM_SIZE, SimCommand, SimEvent,
    TICKS_PER_DAY, TreatmentKind, preview_command, step,
};

use crate::ground::MEADOW_Y;
use crate::{DebugMode, FarmPaused, IsoCamera, SimWorld, SimWorldChanged};

const FURROW_Y: f32 = MEADOW_Y + 0.008;
const PLANT_Y: f32 = FURROW_Y + 0.036;

#[derive(Resource)]
pub(crate) struct CropVisuals {
    furrow_mesh: Handle<Mesh>,
    stage_meshes: [Handle<Mesh>; 5],
    stubble_mesh: Handle<Mesh>,
    furrow_material: Handle<StandardMaterial>,
    crop_material: Handle<StandardMaterial>,
    fields: BTreeMap<FieldId, FieldVisual>,
}

struct FieldVisual {
    bounds: FieldBounds,
    stage: Option<CornStage>,
    ever_planted: bool,
    bed_entities: Vec<Entity>,
    plant_entities: Vec<Entity>,
}

#[derive(Component)]
pub(crate) struct CropStalk {
    phase: f32,
    amplitude: f32,
    base_yaw: f32,
}

#[derive(Component)]
pub(crate) struct FurrowBed;

fn stage_index(stage: CornStage) -> usize {
    match stage {
        CornStage::Seedling => 0,
        CornStage::Sprout => 1,
        CornStage::Growing => 2,
        CornStage::Mature => 3,
        CornStage::Ripe => 4,
    }
}

fn sway_amplitude(stage: CornStage) -> f32 {
    match stage {
        CornStage::Seedling => 0.020,
        CornStage::Sprout => 0.035,
        CornStage::Growing => 0.052,
        CornStage::Mature => 0.068,
        CornStage::Ripe => 0.075,
    }
}

fn cell_hash(cell: CellCoord) -> u32 {
    let mut h = cell
        .x
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add(cell.y.wrapping_mul(0x85EB_CA77));
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h
}

pub(crate) fn setup(
    mut commands: Commands,
    palette: Option<Res<crate::seasons::SeasonalPalette>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let furrow_mesh = meshes.add(furrow_bed_mesh());
    let stage_meshes = [
        meshes.add(corn_stage_mesh(CornStage::Seedling)),
        meshes.add(corn_stage_mesh(CornStage::Sprout)),
        meshes.add(corn_stage_mesh(CornStage::Growing)),
        meshes.add(corn_stage_mesh(CornStage::Mature)),
        meshes.add(corn_stage_mesh(CornStage::Ripe)),
    ];
    let stubble_mesh = meshes.add(corn_stubble_mesh());

    let soil = palette.as_ref().and_then(|p| p.bare_soil_material.as_ref())
        .and_then(|handle| materials.get(handle))
        .and_then(|m| m.base_color_texture.clone());
    let furrow_material = materials.add(StandardMaterial {
        base_color_texture: soil,
        base_color: Color::WHITE,
        perceptual_roughness: 0.94,
        reflectance: 0.04,
        ..default()
    });
    let crop_material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.82,
        reflectance: 0.08,
        double_sided: true,
        cull_mode: None,
        ..default()
    });

    commands.insert_resource(CropVisuals {
        furrow_mesh,
        stage_meshes,
        stubble_mesh,
        furrow_material,
        crop_material,
        fields: BTreeMap::new(),
    });
}

/// Interactive debug controls for the 3D Corn Pilot:
/// - `P`: create (if needed) a player plot field, buy corn seed, and plant corn
/// - `G`: advance simulation by 1 week (+7 days) to watch corn grow through stages
/// - `F`: apply fertilizer (`$50`) to active fields (refills N/P/K to 255)
/// - `H`: harvest all ripe corn fields and sell harvested bushels
pub(crate) fn crop_pilot_input(
    keys: Res<ButtonInput<KeyCode>>,
    debug: Res<DebugMode>,
    mut world: ResMut<SimWorld>,
    mut changes: MessageWriter<SimWorldChanged>,
) {
    if !debug.enabled {
        return;
    }

    if keys.just_pressed(KeyCode::KeyP) {
        plant_next_corn_field(&mut world.0, &mut changes);
    }

    if keys.just_pressed(KeyCode::KeyG) {
        world.0.advance_ticks(7 * TICKS_PER_DAY);
    }

    if keys.just_pressed(KeyCode::KeyF) {
        let field_ids: Vec<FieldId> = world.0.fields().iter().map(|f| f.id).collect();
        let commands: Vec<SimCommand> = field_ids
            .into_iter()
            .map(|field| SimCommand::ApplyTreatment {
                field,
                treatment: TreatmentKind::Fertilizer,
            })
            .collect();
        emit_events(&mut world.0, &commands, &mut changes);
    }

    if keys.just_pressed(KeyCode::KeyH) {
        let ripe_fields: Vec<FieldId> = world
            .0
            .fields()
            .iter()
            .filter(|f| world.0.corn_stage(f.id) == Some(CornStage::Ripe))
            .map(|f| f.id)
            .collect();
        if !ripe_fields.is_empty() {
            let harvest_cmds: Vec<SimCommand> = ripe_fields
                .into_iter()
                .map(|field| SimCommand::HarvestCorn { field })
                .collect();
            emit_events(&mut world.0, &harvest_cmds, &mut changes);
        }
        let (_, harvested) = world.0.corn_inventory();
        if harvested > 0 {
            emit_events(
                &mut world.0,
                &[SimCommand::SellCorn { units: harvested }],
                &mut changes,
            );
        }
    }
}

fn emit_events(
    world: &mut sf3k_sim::WorldState,
    commands: &[SimCommand],
    changes: &mut MessageWriter<SimWorldChanged>,
) {
    if commands.is_empty() {
        return;
    }
    for event in step(world, commands) {
        changes.write(SimWorldChanged(event));
    }
}

fn find_free_field_bounds(world: &sf3k_sim::WorldState) -> Option<FieldBounds> {
    let farm_x = world.width.saturating_sub(START_FARM_SIZE) / 2;
    let farm_y = world.height.saturating_sub(START_FARM_SIZE) / 2;
    // Prioritize the 3 open cultivable 8x8 plots inside the starting fenced farm.
    let preferred = [
        CellCoord::new(farm_x + PLOT_SIZE, farm_y),
        CellCoord::new(farm_x, farm_y + PLOT_SIZE),
        CellCoord::new(farm_x + PLOT_SIZE, farm_y + PLOT_SIZE),
    ];
    for origin in preferred {
        let bounds = FieldBounds {
            origin,
            size: UVec2::splat(PLOT_SIZE),
        };
        let cmd = SimCommand::CreateField { bounds };
        if preview_command(world, &cmd).rejection.is_none() {
            return Some(bounds);
        }
    }
    // Fallback: scan owned 8x8 plots anywhere on the map.
    for y in (0..world.height).step_by(PLOT_SIZE as usize) {
        for x in (0..world.width).step_by(PLOT_SIZE as usize) {
            let bounds = FieldBounds {
                origin: CellCoord::new(x, y),
                size: UVec2::splat(PLOT_SIZE),
            };
            let cmd = SimCommand::CreateField { bounds };
            if preview_command(world, &cmd).rejection.is_none() {
                return Some(bounds);
            }
        }
    }
    None
}

fn plant_next_corn_field(
    world: &mut sf3k_sim::WorldState,
    changes: &mut MessageWriter<SimWorldChanged>,
) {
    let target_field = world
        .fields()
        .iter()
        .find(|field| world.corn_stage(field.id).is_none())
        .map(|field| field.id)
        .or_else(|| {
            let bounds = find_free_field_bounds(world)?;
            let events = step(world, &[SimCommand::CreateField { bounds }]);
            let mut created = None;
            for event in events {
                if let SimEvent::FieldCreated { id, .. } = event {
                    created = Some(id);
                }
                changes.write(SimWorldChanged(event));
            }
            created
        });

    let Some(field) = target_field else {
        return;
    };

    let mut commands = Vec::with_capacity(2);
    if world.corn_inventory().0 == 0 {
        commands.push(SimCommand::BuyCornSeed);
    }
    commands.push(SimCommand::PlantCorn { field });
    emit_events(world, &commands, changes);
}

pub(crate) fn sync_crops(
    world: Res<SimWorld>,
    visuals: Option<ResMut<CropVisuals>>,
    mut commands: Commands,
) {
    let Some(mut visuals) = visuals else {
        return;
    };
    let visuals = visuals.as_mut();

    // 1. Remove visuals for fields that no longer exist (e.g. bulldozed).
    let removed_ids: Vec<FieldId> = visuals
        .fields
        .keys()
        .copied()
        .filter(|&id| world.0.field(id).is_none())
        .collect();
    for id in removed_ids {
        if let Some(record) = visuals.fields.remove(&id) {
            for entity in record
                .bed_entities
                .into_iter()
                .chain(record.plant_entities)
            {
                commands.entity(entity).despawn();
            }
        }
    }

    // 2. Spawn furrow beds for new fields and keep plant meshes synced to live CornStage.
    for field in world.0.fields() {
        let stage = world.0.corn_stage(field.id);
        let entry = visuals.fields.entry(field.id).or_insert_with(|| {
            let mut bed_entities = Vec::with_capacity((field.bounds.size.x * field.bounds.size.y) as usize);
            for cell in field.bounds.cells() {
                let bed = commands
                    .spawn((
                        FurrowBed,
                        Mesh3d(visuals.furrow_mesh.clone()),
                        MeshMaterial3d(visuals.furrow_material.clone()),
                        Transform::from_xyz(cell.x as f32, FURROW_Y, cell.y as f32),
                    ))
                    .id();
                bed_entities.push(bed);
            }
            FieldVisual {
                bounds: field.bounds,
                stage: None,
                ever_planted: false,
                bed_entities,
                plant_entities: Vec::new(),
            }
        });

        let needs_plant_refresh = entry.stage != stage || (stage.is_some() && entry.plant_entities.is_empty());
        if !needs_plant_refresh {
            continue;
        }

        if stage.is_some() {
            entry.ever_planted = true;
        }
        entry.stage = stage;

        for entity in entry.plant_entities.drain(..) {
            commands.entity(entity).despawn();
        }

        let (mesh_handle, sway_amp) = match stage {
            Some(active_stage) => (
                visuals.stage_meshes[stage_index(active_stage)].clone(),
                sway_amplitude(active_stage),
            ),
            None if entry.ever_planted => (visuals.stubble_mesh.clone(), 0.0),
            None => continue,
        };

        for cell in entry.bounds.cells() {
            let h = cell_hash(cell);
            let scale_xz = 0.94 + ((h & 0xFF) as f32 / 255.0) * 0.12;
            let scale_y = 0.92 + (((h >> 8) & 0xFF) as f32 / 255.0) * 0.16;
            let jitter_z = ((((h >> 16) & 0xFF) as f32 / 255.0) - 0.5) * 0.05;
            // Subtle 180-degree flip alternates row silhouettes while keeping plants strictly on ridges.
            let base_yaw = if (h >> 24) & 1 == 0 { 0.0 } else { std::f32::consts::PI };
            let phase = (cell.x as f32 * 0.43 + cell.y as f32 * 0.31)
                + (((h >> 25) & 0x3F) as f32 / 63.0) * 0.8;

            let mut entity = commands.spawn((
                Mesh3d(mesh_handle.clone()),
                MeshMaterial3d(visuals.crop_material.clone()),
                Transform::from_xyz(cell.x as f32, PLANT_Y, cell.y as f32 + jitter_z)
                    .with_rotation(Quat::from_rotation_y(base_yaw))
                    .with_scale(Vec3::new(scale_xz, scale_y, scale_xz)),
            ));
            if sway_amp > 0.0 {
                entity.insert(CropStalk {
                    phase,
                    amplitude: sway_amp,
                    base_yaw,
                });
            }
            entry.plant_entities.push(entity.id());
        }
    }
}

pub(crate) fn sway_crops(
    time: Res<Time>,
    paused: Res<FarmPaused>,
    camera: Res<IsoCamera>,
    mut stalks: Query<(&CropStalk, &mut Transform)>,
) {
    if paused.0 || camera.zoom < 0.25 {
        return;
    }
    let t = time.elapsed_secs();
    for (stalk, mut transform) in &mut stalks {
        let wave = (t * 1.85 + stalk.phase).sin();
        let gust = (t * 0.72 + stalk.phase * 0.6).cos() * 0.35;
        let tilt_x = (wave + gust) * stalk.amplitude;
        let tilt_z = (t * 1.40 + stalk.phase * 1.3).cos() * stalk.amplitude * 0.55;
        transform.rotation = Quat::from_rotation_y(stalk.base_yaw)
            * Quat::from_rotation_x(tilt_x)
            * Quat::from_rotation_z(tilt_z);
    }
}

// ---------------------------------------------------------------------------
// Stylized Warcraft III / Ghibli Low-Poly 3D Mesh Builders
// ---------------------------------------------------------------------------

struct MeshBuilder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl MeshBuilder {
    fn new() -> Self {
        Self {
            positions: Vec::new(),
            normals: Vec::new(),
            colors: Vec::new(),
            indices: Vec::new(),
        }
    }

    fn srgb(r: u8, g: u8, b: u8) -> [f32; 4] {
        let lin = Color::srgb_u8(r, g, b).to_linear();
        [lin.red, lin.green, lin.blue, 1.0]
    }

    fn push_tri(&mut self, a: Vec3, b: Vec3, c: Vec3, ca: [f32; 4], cb: [f32; 4], cc: [f32; 4]) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        let normal = if n.length_squared() < 1e-6 {
            Vec3::Y
        } else {
            n
        };
        let base = self.positions.len() as u32;
        self.positions.extend([a.to_array(), b.to_array(), c.to_array()]);
        self.normals.extend([normal.to_array(); 3]);
        self.colors.extend([ca, cb, cc]);
        self.indices.extend([base, base + 1, base + 2]);
    }

    #[allow(clippy::too_many_arguments)]
    fn push_quad(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        d: Vec3,
        ca: [f32; 4],
        cb: [f32; 4],
        cc: [f32; 4],
        cd: [f32; 4],
    ) {
        self.push_tri(a, b, c, ca, cb, cc);
        self.push_tri(a, c, d, ca, cc, cd);
    }

    #[allow(clippy::too_many_arguments)]
    fn push_tapered_prism(
        &mut self,
        base_pos: Vec3,
        top_pos: Vec3,
        base_r: f32,
        top_r: f32,
        sides: usize,
        base_col: [f32; 4],
        top_col: [f32; 4],
        yaw_offset: f32,
    ) {
        let axis = (top_pos - base_pos).normalize_or_zero();
        let ref_up = if axis.y.abs() > 0.92 { Vec3::X } else { Vec3::Y };
        let tangent = axis.cross(ref_up).normalize_or_zero();
        let bitangent = axis.cross(tangent).normalize_or_zero();

        let ring = |center: Vec3, radius: f32| -> Vec<Vec3> {
            (0..sides)
                .map(|i| {
                    let ang = yaw_offset + (i as f32 / sides as f32) * TAU;
                    let (s, c) = ang.sin_cos();
                    center + (tangent * c + bitangent * s) * radius
                })
                .collect()
        };
        let bot = ring(base_pos, base_r);
        let top = ring(top_pos, top_r);

        for i in 0..sides {
            let next = (i + 1) % sides;
            self.push_quad(
                bot[i], bot[next], top[next], top[i], base_col, base_col, top_col, top_col,
            );
        }
        if top_r > 0.001 {
            for i in 1..sides.saturating_sub(1) {
                self.push_tri(top[0], top[i], top[i + 1], top_col, top_col, top_col);
            }
        }
    }

    /// Graceful two-segment arched ribbon leaf (curved midrib + tapered pointed tip).
    #[allow(clippy::too_many_arguments)]
    fn push_corn_leaf(
        &mut self,
        origin: Vec3,
        yaw: f32,
        length: f32,
        width: f32,
        lift: f32,
        droop: f32,
        col_base: [f32; 4],
        col_mid: [f32; 4],
        col_tip: [f32; 4],
    ) {
        let (sy, cy) = yaw.sin_cos();
        let dir = Vec3::new(cy, 0.0, sy);
        let side = Vec3::new(-sy, 0.0, cy);

        let p0 = origin;
        let p1 = origin + dir * (length * 0.52) + Vec3::Y * lift;
        let p2 = origin + dir * length + Vec3::Y * (lift - droop);

        let w0 = width * 0.42;
        let w1 = width * 0.50;

        let b_l = p0 - side * w0;
        let b_r = p0 + side * w0;
        let m_l = p1 - side * w1 + Vec3::Y * 0.006;
        let m_r = p1 + side * w1 + Vec3::Y * 0.006;

        // First half (base -> arched mid)
        self.push_quad(b_l, b_r, m_r, m_l, col_base, col_base, col_mid, col_mid);
        // Second half (arched mid -> pointed drooping tip)
        self.push_tri(m_l, m_r, p2, col_mid, col_mid, col_tip);
    }

    /// Sculpted stylized corn ear (husk cup + golden-yellow cob peeking out).
    fn push_corn_ear(
        &mut self,
        base: Vec3,
        yaw: f32,
        cob_len: f32,
        cob_r: f32,
        ripe: bool,
    ) {
        let (sy, cy) = yaw.sin_cos();
        let dir = Vec3::new(cy * 0.56, 0.83, sy * 0.56).normalize();
        let mid = base + dir * (cob_len * 0.50);
        let tip = base + dir * cob_len;

        let husk_dark = if ripe {
            Self::srgb(176, 152, 74)
        } else {
            Self::srgb(76, 134, 46)
        };
        let husk_light = if ripe {
            Self::srgb(214, 188, 102)
        } else {
            Self::srgb(112, 174, 62)
        };

        // Lower husk wrap
        self.push_tapered_prism(
            base,
            mid,
            cob_r * 0.72,
            cob_r * 1.08,
            5,
            husk_dark,
            husk_light,
            yaw,
        );

        if ripe {
            // Exposed bright butter-yellow corn cob!
            let cob_base = Self::srgb(236, 182, 42);
            let cob_tip = Self::srgb(255, 224, 86);
            self.push_tapered_prism(
                mid - dir * (cob_len * 0.08),
                tip,
                cob_r * 0.92,
                cob_r * 0.42,
                5,
                cob_base,
                cob_tip,
                yaw + 0.3,
            );
            // Two peeled-back golden husk flaps framing the cob
            for flap in [-0.65_f32, 0.65_f32] {
                self.push_corn_leaf(
                    base + dir * (cob_len * 0.28),
                    yaw + flap,
                    cob_len * 0.68,
                    cob_r * 1.15,
                    0.04,
                    0.07,
                    husk_dark,
                    husk_light,
                    husk_light,
                );
            }
        } else {
            // Closed lush green ear tip + tiny cream silk tuft
            self.push_tapered_prism(
                mid,
                tip,
                cob_r * 1.02,
                cob_r * 0.24,
                5,
                husk_light,
                Self::srgb(144, 198, 78),
                yaw + 0.2,
            );
        }
    }

    fn finish(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.insert_indices(Indices::U32(self.indices));
        mesh
    }
}

/// 3 raised tilled soil furrow ridges spanning a 1×1 cell so adjacent cells form
/// continuous dark moist farmland rows.
pub(crate) fn furrow_bed_mesh() -> Mesh {
    let mut b = MeshBuilder::new();
    let trough = MeshBuilder::srgb(109, 87, 69);
    let slope = MeshBuilder::srgb(170, 145, 122);
    let crest = MeshBuilder::srgb(223, 194, 159);

    // Subtle dark soil base sheet keeping troughs richly grounded at y = 0.0.
    b.push_quad(
        Vec3::new(-0.5, 0.0, -0.5),
        Vec3::new(-0.5, 0.0, 0.5),
        Vec3::new(0.5, 0.0, 0.5),
        Vec3::new(0.5, 0.0, -0.5),
        trough,
        trough,
        trough,
        trough,
    );

    const RIDGE_XS: [f32; 3] = [-0.31, 0.0, 0.31];
    const Z_STEPS: [f32; 5] = [-0.5, -0.25, 0.0, 0.25, 0.5];

    for (ri, &rx) in RIDGE_XS.iter().enumerate() {
        let profile = |z: f32, zi: usize| -> [Vec3; 4] {
            // Subtle organic loam ripple along the ridge crest so rows feel hand-plowed.
            let ripple = (ri as f32 * 1.9 + (zi % 4) as f32 * 1.4).sin() * 0.005;
            let h = 0.048 + ripple;
            [
                Vec3::new(rx - 0.145, 0.0, z),
                Vec3::new(rx - 0.052, h, z),
                Vec3::new(rx + 0.052, h, z),
                Vec3::new(rx + 0.145, 0.0, z),
            ]
        };
        for seg in 0..(Z_STEPS.len() - 1) {
            let p0 = profile(Z_STEPS[seg], seg);
            let p1 = profile(Z_STEPS[seg + 1], seg + 1);
            // Left slope (outward -X/+Y)
            b.push_quad(p0[0], p1[0], p1[1], p0[1], trough, trough, slope, slope);
            // Crest (outward +Y)
            b.push_quad(p0[1], p1[1], p1[2], p0[2], crest, crest, crest, crest);
            // Right slope (outward +X/+Y)
            b.push_quad(p0[2], p1[2], p1[3], p0[3], slope, slope, trough, trough);
        }
    }

    let uv: Vec<_> = b.positions.iter().map(|[x, _, z]| [x + 0.5, z + 0.5]).collect();
    b.finish().with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
}

/// Sculpted low-poly 3D corn cluster for each of the 5 `CornStage`s.
pub(crate) fn corn_stage_mesh(stage: CornStage) -> Mesh {
    let mut b = MeshBuilder::new();
    const RIDGE_XS: [f32; 3] = [-0.31, 0.0, 0.31];

    match stage {
        CornStage::Seedling => {
            let stem_col = MeshBuilder::srgb(88, 152, 46);
            let leaf_base = MeshBuilder::srgb(104, 174, 52);
            let leaf_mid = MeshBuilder::srgb(138, 204, 68);
            let leaf_tip = MeshBuilder::srgb(168, 224, 86);
            let z_slots = [-0.30_f32, 0.0, 0.30];

            for (ri, &rx) in RIDGE_XS.iter().enumerate() {
                for (zi, &rz) in z_slots.iter().enumerate() {
                    let idx = (ri * 3 + zi) as f32;
                    let jitter_x = ((idx * 2.3).sin()) * 0.022;
                    let jitter_z = ((idx * 1.7).cos()) * 0.035;
                    let root = Vec3::new(rx + jitter_x, 0.0, rz + jitter_z);
                    let h = 0.09 + ((idx * 1.3).sin().abs()) * 0.03;
                    b.push_tapered_prism(
                        root,
                        root + Vec3::Y * h,
                        0.011,
                        0.006,
                        4,
                        stem_col,
                        leaf_base,
                        idx,
                    );
                    let yaw0 = idx * 1.25;
                    for leaf in 0..3 {
                        b.push_corn_leaf(
                            root + Vec3::Y * (h * 0.72),
                            yaw0 + leaf as f32 * (TAU / 3.0),
                            0.095,
                            0.034,
                            0.055,
                            0.025,
                            leaf_base,
                            leaf_mid,
                            leaf_tip,
                        );
                    }
                }
            }
        }
        CornStage::Sprout => {
            let stem_base = MeshBuilder::srgb(74, 136, 40);
            let stem_top = MeshBuilder::srgb(112, 182, 54);
            let leaf_base = MeshBuilder::srgb(88, 158, 46);
            let leaf_mid = MeshBuilder::srgb(126, 196, 62);
            let leaf_tip = MeshBuilder::srgb(154, 216, 78);
            let z_slots = [-0.24_f32, 0.24];

            for (ri, &rx) in RIDGE_XS.iter().enumerate() {
                for (zi, &rz) in z_slots.iter().enumerate() {
                    let idx = (ri * 2 + zi) as f32;
                    let root = Vec3::new(
                        rx + ((idx * 2.1).sin()) * 0.024,
                        0.0,
                        rz + if ri == 1 { 0.05 } else { -0.04 } * (if zi == 0 { 1.0 } else { -1.0 }),
                    );
                    let h = 0.26 + ((idx * 1.9).sin().abs()) * 0.05;
                    b.push_tapered_prism(
                        root,
                        root + Vec3::Y * h,
                        0.016,
                        0.010,
                        4,
                        stem_base,
                        stem_top,
                        idx * 0.8,
                    );
                    let yaw0 = idx * 1.1;
                    for leaf in 0..4 {
                        let frac = 0.42 + leaf as f32 * 0.14;
                        b.push_corn_leaf(
                            root + Vec3::Y * (h * frac),
                            yaw0 + leaf as f32 * (TAU * 0.25) + 0.2,
                            0.19,
                            0.054,
                            0.10,
                            0.075,
                            leaf_base,
                            leaf_mid,
                            leaf_tip,
                        );
                    }
                }
            }
        }
        CornStage::Growing => {
            let stem_base = MeshBuilder::srgb(58, 118, 34);
            let stem_top = MeshBuilder::srgb(104, 174, 48);
            let leaf_base = MeshBuilder::srgb(70, 140, 38);
            let leaf_mid = MeshBuilder::srgb(108, 182, 54);
            let leaf_tip = MeshBuilder::srgb(138, 202, 68);
            let z_slots = [-0.25_f32, 0.25];

            for (ri, &rx) in RIDGE_XS.iter().enumerate() {
                for (zi, &rz) in z_slots.iter().enumerate() {
                    let idx = (ri * 2 + zi) as f32;
                    let stagger = if ri == 1 { 0.06 } else { -0.03 };
                    let root = Vec3::new(
                        rx + ((idx * 1.9).sin()) * 0.025,
                        0.0,
                        rz + stagger * (if zi == 0 { 1.0 } else { -1.0 }),
                    );
                    let h = 0.54 + ((idx * 1.7).sin().abs()) * 0.07;
                    let mid = root + Vec3::new(((idx * 2.7).sin()) * 0.018, h * 0.55, 0.0);
                    let top = root + Vec3::new(((idx * 2.7).sin()) * 0.028, h, 0.0);

                    b.push_tapered_prism(root, mid, 0.024, 0.019, 5, stem_base, leaf_base, idx);
                    b.push_tapered_prism(mid, top, 0.019, 0.011, 5, leaf_base, stem_top, idx + 0.4);

                    let yaw0 = idx * 1.05;
                    for leaf in 0..6 {
                        let frac = 0.28 + leaf as f32 * 0.12;
                        let anchor = root.lerp(top, frac);
                        b.push_corn_leaf(
                            anchor,
                            yaw0 + leaf as f32 * 2.25,
                            0.27 - leaf as f32 * 0.015,
                            0.068,
                            0.12,
                            0.14,
                            leaf_base,
                            leaf_mid,
                            leaf_tip,
                        );
                    }
                }
            }
        }
        CornStage::Mature => {
            let stem_base = MeshBuilder::srgb(56, 110, 32);
            let stem_top = MeshBuilder::srgb(118, 176, 52);
            let leaf_base = MeshBuilder::srgb(66, 134, 38);
            let leaf_mid = MeshBuilder::srgb(104, 174, 52);
            let leaf_tip = MeshBuilder::srgb(138, 198, 66);
            let tassel_base = MeshBuilder::srgb(206, 188, 108);
            let tassel_tip = MeshBuilder::srgb(242, 224, 146);
            let z_slots = [-0.25_f32, 0.25];

            for (ri, &rx) in RIDGE_XS.iter().enumerate() {
                for (zi, &rz) in z_slots.iter().enumerate() {
                    let idx = (ri * 2 + zi) as f32;
                    let stagger = if ri == 1 { 0.06 } else { -0.03 };
                    let root = Vec3::new(
                        rx + ((idx * 2.1).sin()) * 0.024,
                        0.0,
                        rz + stagger * (if zi == 0 { 1.0 } else { -1.0 }),
                    );
                    let h = 0.78 + ((idx * 1.5).sin().abs()) * 0.08;
                    let mid = root + Vec3::new(((idx * 2.5).sin()) * 0.02, h * 0.54, 0.0);
                    let top = root + Vec3::new(((idx * 2.5).sin()) * 0.03, h, 0.0);

                    b.push_tapered_prism(root, mid, 0.027, 0.021, 5, stem_base, leaf_base, idx);
                    b.push_tapered_prism(mid, top, 0.021, 0.011, 5, leaf_base, stem_top, idx + 0.3);

                    let yaw0 = idx * 1.15;
                    for leaf in 0..6 {
                        let frac = 0.24 + leaf as f32 * 0.125;
                        let anchor = root.lerp(top, frac);
                        b.push_corn_leaf(
                            anchor,
                            yaw0 + leaf as f32 * 2.35,
                            0.30 - leaf as f32 * 0.018,
                            0.074,
                            0.12,
                            0.17,
                            leaf_base,
                            leaf_mid,
                            leaf_tip,
                        );
                    }
                    // Plump green ear tucked at mid-stalk
                    b.push_corn_ear(root.lerp(top, 0.52), yaw0 + 0.8, 0.17, 0.034, false);

                    // 3-prong cream-gold pollen tassel crowning the top
                    for prong in 0..3 {
                        let ang = yaw0 + prong as f32 * (TAU / 3.0);
                        let (s, c) = ang.sin_cos();
                        let tip = top + Vec3::new(c * 0.055, 0.12, s * 0.055);
                        b.push_tapered_prism(
                            top,
                            tip,
                            0.010,
                            0.003,
                            4,
                            tassel_base,
                            tassel_tip,
                            ang,
                        );
                    }
                }
            }
        }
        CornStage::Ripe => {
            let stem_base = MeshBuilder::srgb(122, 114, 46);
            let stem_top = MeshBuilder::srgb(172, 162, 62);
            let lower_leaf_base = MeshBuilder::srgb(142, 126, 48);
            let lower_leaf_tip = MeshBuilder::srgb(196, 174, 72);
            let upper_leaf_base = MeshBuilder::srgb(112, 152, 46);
            let upper_leaf_mid = MeshBuilder::srgb(154, 176, 56);
            let upper_leaf_tip = MeshBuilder::srgb(206, 192, 74);
            let tassel_base = MeshBuilder::srgb(212, 174, 78);
            let tassel_tip = MeshBuilder::srgb(246, 218, 122);
            let z_slots = [-0.25_f32, 0.25];

            for (ri, &rx) in RIDGE_XS.iter().enumerate() {
                for (zi, &rz) in z_slots.iter().enumerate() {
                    let idx = (ri * 2 + zi) as f32;
                    let stagger = if ri == 1 { 0.06 } else { -0.03 };
                    let root = Vec3::new(
                        rx + ((idx * 2.1).sin()) * 0.024,
                        0.0,
                        rz + stagger * (if zi == 0 { 1.0 } else { -1.0 }),
                    );
                    let h = 0.88 + ((idx * 1.5).sin().abs()) * 0.09;
                    let mid = root + Vec3::new(((idx * 2.5).sin()) * 0.024, h * 0.54, 0.0);
                    let top = root + Vec3::new(((idx * 2.5).sin()) * 0.038, h, 0.0);

                    b.push_tapered_prism(
                        root,
                        mid,
                        0.029,
                        0.022,
                        5,
                        stem_base,
                        lower_leaf_base,
                        idx,
                    );
                    b.push_tapered_prism(
                        mid,
                        top,
                        0.022,
                        0.012,
                        5,
                        lower_leaf_base,
                        stem_top,
                        idx + 0.3,
                    );

                    let yaw0 = idx * 1.2;
                    for leaf in 0..6 {
                        let frac = 0.22 + leaf as f32 * 0.125;
                        let anchor = root.lerp(top, frac);
                        let (lb, lm, lt) = if leaf < 2 {
                            (lower_leaf_base, lower_leaf_tip, lower_leaf_tip)
                        } else {
                            (upper_leaf_base, upper_leaf_mid, upper_leaf_tip)
                        };
                        b.push_corn_leaf(
                            anchor,
                            yaw0 + leaf as f32 * 2.35,
                            0.31 - leaf as f32 * 0.018,
                            0.076,
                            0.11,
                            0.20,
                            lb,
                            lm,
                            lt,
                        );
                    }
                    // Two sculpted golden ears per ripe stalk (readable from every camera yaw!)
                    b.push_corn_ear(root.lerp(top, 0.46), yaw0 + 0.6, 0.21, 0.044, true);
                    b.push_corn_ear(root.lerp(top, 0.62), yaw0 + 3.5, 0.19, 0.040, true);

                    // Golden harvest tassel
                    for prong in 0..3 {
                        let ang = yaw0 + prong as f32 * (TAU / 3.0);
                        let (s, c) = ang.sin_cos();
                        let tip = top + Vec3::new(c * 0.062, 0.13, s * 0.062);
                        b.push_tapered_prism(
                            top,
                            tip,
                            0.011,
                            0.003,
                            4,
                            tassel_base,
                            tassel_tip,
                            ang,
                        );
                    }
                }
            }
        }
    }

    b.finish()
}

/// Post-harvest cut golden-straw stubble sitting along the plowed furrow ridges.
pub(crate) fn corn_stubble_mesh() -> Mesh {
    let mut b = MeshBuilder::new();
    let straw_dark = MeshBuilder::srgb(154, 126, 68);
    let straw_mid = MeshBuilder::srgb(192, 162, 92);
    let straw_tip = MeshBuilder::srgb(222, 196, 124);

    const RIDGE_XS: [f32; 3] = [-0.31, 0.0, 0.31];
    let z_slots = [-0.25_f32, 0.25];

    for (ri, &rx) in RIDGE_XS.iter().enumerate() {
        for (zi, &rz) in z_slots.iter().enumerate() {
            let idx = (ri * 2 + zi) as f32;
            let root = Vec3::new(rx + ((idx * 2.1).sin()) * 0.02, 0.0, rz);
            let h = 0.10 + ((idx * 1.7).sin().abs()) * 0.05;
            let tilt = Vec3::new(((idx * 3.1).sin()) * 0.028, h, ((idx * 2.3).cos()) * 0.028);
            b.push_tapered_prism(
                root,
                root + tilt,
                0.024,
                0.018,
                5,
                straw_dark,
                straw_tip,
                idx,
            );
            // Dry bent stub leaf
            b.push_corn_leaf(
                root + tilt * 0.55,
                idx * 1.7,
                0.13,
                0.044,
                0.02,
                0.075,
                straw_dark,
                straw_mid,
                straw_tip,
            );
        }
    }

    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;
    use sf3k_sim::{Climate, WorldGen, WorldState};

    fn mesh_bounds_and_verify(mesh: &Mesh) -> (f32, f32) {
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("mesh missing positions");
        };
        let Some(VertexAttributeValues::Float32x3(normals)) =
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("mesh missing normals");
        };
        assert!(!positions.is_empty());
        assert_eq!(positions.len(), normals.len());

        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for (p, n) in positions.iter().zip(normals.iter()) {
            assert!(p.iter().all(|v| v.is_finite()), "non-finite vertex");
            let len = Vec3::from_array(*n).length();
            assert!((len - 1.0).abs() < 0.02, "non-unit normal: {len}");
            min_y = min_y.min(p[1]);
            max_y = max_y.max(p[1]);
        }
        (min_y, max_y)
    }

    #[test]
    fn sculpted_corn_meshes_are_grounded_and_grow_monotonically() {
        let bed = furrow_bed_mesh();
        assert_eq!(bed.attribute(Mesh::ATTRIBUTE_UV_0).unwrap().len(), bed.count_vertices());
        let (furrow_min, furrow_max) = mesh_bounds_and_verify(&bed);
        assert!(furrow_min >= -0.001 && furrow_max > 0.03);

        let stages = [
            CornStage::Seedling,
            CornStage::Sprout,
            CornStage::Growing,
            CornStage::Mature,
            CornStage::Ripe,
        ];
        let mut prev_height = 0.0_f32;
        for stage in stages {
            let (min_y, max_y) = mesh_bounds_and_verify(&corn_stage_mesh(stage));
            assert!(
                min_y >= -0.05,
                "stage {stage:?} dipped below ground: {min_y}"
            );
            assert!(
                max_y > prev_height,
                "stage {stage:?} ({max_y}) should be taller than previous ({prev_height})"
            );
            prev_height = max_y;
        }

        let (stubble_min, stubble_max) = mesh_bounds_and_verify(&corn_stubble_mesh());
        assert!(stubble_min >= -0.04 && stubble_max > 0.08 && stubble_max < 0.25);
    }

    #[test]
    fn sync_crops_tracks_create_grow_harvest_and_bulldoze() {
        let mut world = WorldGen {
            seed: 1,
            style: sf3k_sim::TerrainStyle::Rolling,
        }
        .generate_in_climate(Climate::Temperate);
        world.cash = 1_000;
        // Advance into warm Summer (month 7) so corn advances stages every week.
        world.advance_ticks(6 * 28 * TICKS_PER_DAY);

        let mut app = App::new();
        app.insert_resource(SimWorld(world))
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_systems(Startup, setup)
            .add_systems(Update, sync_crops);
        app.update();

        // Initially zero fields -> zero furrows or corn plants.
        assert_eq!(app.world_mut().query::<&FurrowBed>().iter(app.world()).count(), 0);
        assert_eq!(app.world_mut().query::<&CropStalk>().iter(app.world()).count(), 0);

        // Create a player 8x8 field -> 64 furrow beds, 0 plants.
        let bounds = find_free_field_bounds(&app.world().resource::<SimWorld>().0)
            .expect("starting farm should have open plot");
        let events = step(
            &mut app.world_mut().resource_mut::<SimWorld>().0,
            &[SimCommand::CreateField { bounds }],
        );
        let field_id = events
            .iter()
            .find_map(|e| match *e {
                SimEvent::FieldCreated { id, .. } => Some(id),
                _ => None,
            })
            .expect("field created");
        app.update();
        assert_eq!(app.world_mut().query::<&FurrowBed>().iter(app.world()).count(), 64);
        assert_eq!(app.world_mut().query::<&CropStalk>().iter(app.world()).count(), 0);

        // Buy seed & plant corn -> 64 swaying Seedling stalks.
        step(
            &mut app.world_mut().resource_mut::<SimWorld>().0,
            &[SimCommand::BuyCornSeed, SimCommand::PlantCorn { field: field_id }],
        );
        app.update();
        assert_eq!(app.world_mut().query::<&CropStalk>().iter(app.world()).count(), 64);

        // Ensure adequate moisture and grow to Ripe.
        for _ in 0..8 {
            {
                let sim = &mut app.world_mut().resource_mut::<SimWorld>().0;
                for cell in bounds.cells() {
                    sim.grid.set_moisture(cell, 140);
                }
                sim.advance_ticks(7 * TICKS_PER_DAY);
            }
            app.update();
            if app.world().resource::<SimWorld>().0.corn_stage(field_id) == Some(CornStage::Ripe) {
                break;
            }
        }
        assert_eq!(
            app.world().resource::<SimWorld>().0.corn_stage(field_id),
            Some(CornStage::Ripe)
        );

        // Harvest -> swaying stalks replaced by static post-harvest stubble (still 64 plant entities, 0 CropStalk).
        step(
            &mut app.world_mut().resource_mut::<SimWorld>().0,
            &[SimCommand::HarvestCorn { field: field_id }],
        );
        app.update();
        assert_eq!(app.world_mut().query::<&CropStalk>().iter(app.world()).count(), 0);
        let vis = &app.world().resource::<CropVisuals>().fields[&field_id];
        assert!(vis.ever_planted);
        assert_eq!(vis.plant_entities.len(), 64);

        // Bulldoze one cell of the field -> removes field and cleans up all 64 beds + 64 stubble.
        step(
            &mut app.world_mut().resource_mut::<SimWorld>().0,
            &[SimCommand::Bulldoze {
                origin: bounds.origin,
                size: UVec2::ONE,
            }],
        );
        app.update();
        assert_eq!(app.world_mut().query::<&FurrowBed>().iter(app.world()).count(), 0);
        assert!(app.world().resource::<CropVisuals>().fields.is_empty());
    }

    #[test]
    fn find_free_field_bounds_skips_homestead_on_default_world() {
        let world = WorldGen {
            seed: 1,
            style: sf3k_sim::TerrainStyle::Rolling,
        }
        .generate();
        let bounds = find_free_field_bounds(&world).expect("open plot exists");
        assert_eq!(bounds.size, UVec2::splat(PLOT_SIZE));
        let empty = WorldState::new(1);
        assert!(find_free_field_bounds(&empty).is_none());
    }

    #[test]
    fn crop_pilot_keys_plant_fertilize_grow_and_harvest_on_default_world() {
        let mut app = App::new();
        app.init_resource::<SimWorld>()
            .init_resource::<DebugMode>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_message::<SimWorldChanged>()
            .add_systems(Startup, setup)
            .add_systems(Update, (crop_pilot_input, sync_crops).chain());

        // Start in warm Summer so G (+7d) advances corn stages every press.
        app.world_mut().resource_mut::<DebugMode>().enabled = true;
        app.world_mut()
            .resource_mut::<SimWorld>()
            .0
            .advance_ticks(6 * 28 * TICKS_PER_DAY);
        app.update();

        // Press P -> creates field #1, buys seed ($80), plants corn, spawns 64 beds + 64 stalks.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyP);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset(KeyCode::KeyP);

        let world = &app.world().resource::<SimWorld>().0;
        assert_eq!(world.fields().len(), 1);
        let field_id = world.fields()[0].id;
        assert_eq!(world.corn_stage(field_id), Some(CornStage::Seedling));
        assert_eq!(world.cash, 20_000 - 80);
        assert_eq!(app.world_mut().query::<&CropStalk>().iter(app.world()).count(), 64);

        // Press F -> fertilizes field ($50) and refills N/P/K to 255.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyF);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset(KeyCode::KeyF);
        let soil = app
            .world()
            .resource::<SimWorld>()
            .0
            .field_soil(field_id)
            .copied()
            .expect("soil initialized");
        assert_eq!((soil.nitrogen, soil.phosphorus, soil.potassium), (255, 255, 255));
        assert_eq!(app.world().resource::<SimWorld>().0.cash, 20_000 - 80 - 50);

        // Press G until Ripe, keeping field moist.
        let bounds = app.world().resource::<SimWorld>().0.fields()[0].bounds;
        for _ in 0..8 {
            {
                let sim = &mut app.world_mut().resource_mut::<SimWorld>().0;
                for cell in bounds.cells() {
                    sim.grid.set_moisture(cell, 150);
                }
            }
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyG);
            app.update();
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset(KeyCode::KeyG);
            if app.world().resource::<SimWorld>().0.corn_stage(field_id) == Some(CornStage::Ripe) {
                break;
            }
        }
        assert_eq!(
            app.world().resource::<SimWorld>().0.corn_stage(field_id),
            Some(CornStage::Ripe)
        );

        // Press H -> harvests ripe corn and sells all stored bushels (+$256).
        let cash_before_harvest = app.world().resource::<SimWorld>().0.cash;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyH);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset(KeyCode::KeyH);
        let world = &app.world().resource::<SimWorld>().0;
        assert_eq!(world.corn_stage(field_id), None);
        assert_eq!(world.corn_inventory().1, 0);
        assert!(world.cash > cash_before_harvest);
        assert_eq!(app.world_mut().query::<&CropStalk>().iter(app.world()).count(), 0);
    }
}
