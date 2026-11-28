use bevy::prelude::*;
use sf3k_sim::{
    preview_command, BuildTool, CellCoord, SimCommand, ToolPreview, MAX_BULLDOZE_EXTENT,
};

use crate::{HoveredCell, IsoCamera, PreviewMaterials, SimCommandIssued, SimWorld, TileMesh};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Resource)]
pub enum ActiveTool {
    #[default]
    PavedRoad,
    Fence,
    Ditch,
    Bulldoze,
}

#[derive(Debug, Default, Resource)]
pub struct DragState {
    pub active: bool,
    pub start: CellCoord,
    pub current: CellCoord,
}

#[derive(Debug, Default, Resource)]
pub struct CurrentPreview(pub ToolPreview);

#[derive(Component)]
pub struct PreviewOverlay;

/// Horizontal leg first, then vertical leg. The corner is included once.
pub fn l_path(start: CellCoord, end: CellCoord) -> Vec<CellCoord> {
    let mut cells = Vec::new();
    let (mut x, mut y) = (start.x, start.y);
    cells.push(CellCoord::new(x, y));
    while x != end.x {
        x = if x < end.x { x + 1 } else { x - 1 };
        cells.push(CellCoord::new(x, y));
    }
    while y != end.y {
        y = if y < end.y { y + 1 } else { y - 1 };
        cells.push(CellCoord::new(x, y));
    }
    cells
}

pub fn rect_bounds(a: CellCoord, b: CellCoord) -> (CellCoord, UVec2) {
    let origin = CellCoord::new(a.x.min(b.x), a.y.min(b.y));
    let width = (a.x.max(b.x) - origin.x + 1).min(MAX_BULLDOZE_EXTENT);
    let height = (a.y.max(b.y) - origin.y + 1).min(MAX_BULLDOZE_EXTENT);
    (origin, UVec2::new(width, height))
}

pub fn rect_cells(a: CellCoord, b: CellCoord) -> Vec<CellCoord> {
    let (origin, size) = rect_bounds(a, b);
    let mut cells = Vec::with_capacity(size.x as usize * size.y as usize);
    for y in 0..size.y {
        for x in 0..size.x {
            cells.push(CellCoord::new(origin.x + x, origin.y + y));
        }
    }
    cells
}

fn command_for(tool: ActiveTool, start: CellCoord, current: CellCoord) -> SimCommand {
    match tool {
        ActiveTool::PavedRoad => SimCommand::BuildPath {
            tool: BuildTool::PavedRoad,
            cells: l_path(start, current),
        },
        ActiveTool::Fence => SimCommand::BuildPath {
            tool: BuildTool::Fence,
            cells: l_path(start, current),
        },
        ActiveTool::Ditch => SimCommand::BuildPath {
            tool: BuildTool::Ditch,
            cells: l_path(start, current),
        },
        ActiveTool::Bulldoze => {
            let (origin, size) = rect_bounds(start, current);
            SimCommand::Bulldoze { origin, size }
        }
    }
}

pub fn select_tool(keys: Res<ButtonInput<KeyCode>>, mut tool: ResMut<ActiveTool>) {
    if keys.just_pressed(KeyCode::Digit1) {
        *tool = ActiveTool::PavedRoad;
    }
    if keys.just_pressed(KeyCode::Digit2) {
        *tool = ActiveTool::Fence;
    }
    if keys.just_pressed(KeyCode::Digit3) {
        *tool = ActiveTool::Ditch;
    }
    if keys.just_pressed(KeyCode::Digit4) {
        *tool = ActiveTool::Bulldoze;
    }
}

pub fn update_hovered(
    camera: Res<IsoCamera>,
    windows: Query<&Window>,
    world: Res<SimWorld>,
    mut hovered: ResMut<HoveredCell>,
) {
    let Some(window) = windows.iter().next() else {
        return;
    };
    let viewport = Vec2::new(window.width(), window.height());
    hovered.0 = window.cursor_position().and_then(|pixel| {
        camera.screen_to_cell(pixel, viewport, world.0.grid.width(), world.0.grid.height())
    });
}

pub fn drag_input(
    mouse: Res<ButtonInput<MouseButton>>,
    hovered: Res<HoveredCell>,
    tool: Res<ActiveTool>,
    world: Res<SimWorld>,
    mut drag: ResMut<DragState>,
    mut preview: ResMut<CurrentPreview>,
    mut commands: MessageWriter<SimCommandIssued>,
) {
    if mouse.just_pressed(MouseButton::Left)
        && let Some(cell) = hovered.0
    {
        drag.active = true;
        drag.start = cell;
        drag.current = cell;
    }

    if drag.active
        && let Some(cell) = hovered.0
    {
        drag.current = cell;
        let command = command_for(*tool, drag.start, cell);
        preview.0 = preview_command(&world.0, &command);
    }

    if mouse.just_released(MouseButton::Left) && drag.active {
        let command = command_for(*tool, drag.start, drag.current);
        if !preview.0.is_empty() {
            commands.write(SimCommandIssued(command));
        }
        drag.active = false;
        preview.0 = ToolPreview::default();
    }
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_preview(
    mut commands: Commands,
    preview: Res<CurrentPreview>,
    hovered: Res<HoveredCell>,
    materials: Res<PreviewMaterials>,
    mesh: Res<TileMesh>,
    existing: Query<Entity, With<PreviewOverlay>>,
) {
    for entity in &existing {
        commands.entity(entity).despawn();
    }
    let Some(mesh) = mesh.0.clone() else {
        return;
    };

    for cell in &preview.0.valid_cells {
        overlay_entity(&mut commands, &mesh, materials.valid.clone(), *cell);
    }
    for cell in &preview.0.invalid_cells {
        overlay_entity(&mut commands, &mesh, materials.invalid.clone(), *cell);
    }
    if let Some(cell) = hovered.0 {
        overlay_entity(&mut commands, &mesh, materials.hover.clone(), cell);
    }
}

fn overlay_entity(
    commands: &mut Commands,
    mesh: &Handle<Mesh>,
    material: Handle<StandardMaterial>,
    cell: CellCoord,
) {
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material),
        Transform::from_xyz(cell.x as f32, 0.02, cell.y as f32),
        PreviewOverlay,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_path_goes_horizontal_then_vertical() {
        let path = l_path(CellCoord::new(2, 3), CellCoord::new(5, 1));
        assert_eq!(
            path,
            vec![
                CellCoord::new(2, 3),
                CellCoord::new(3, 3),
                CellCoord::new(4, 3),
                CellCoord::new(5, 3),
                CellCoord::new(5, 2),
                CellCoord::new(5, 1),
            ]
        );
    }

    #[test]
    fn l_path_handles_single_cell() {
        assert_eq!(l_path(CellCoord::new(4, 4), CellCoord::new(4, 4)).len(), 1);
    }

    #[test]
    fn rect_bounds_normalizes_and_caps_drag() {
        let (origin, size) = rect_bounds(CellCoord::new(90, 80), CellCoord::new(10, 20));
        assert_eq!(origin, CellCoord::new(10, 20));
        assert_eq!(size, UVec2::new(64, 61));
        assert_eq!(rect_cells(CellCoord::new(3, 3), CellCoord::new(4, 4)).len(), 4);
    }
}
