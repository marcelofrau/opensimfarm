use bevy::prelude::*;
use bevy::window::{CursorLeft, PrimaryWindow, WindowFocused};
use sf3k_sim::{
    BuildTool, CellCoord, CellObject, MAX_BULLDOZE_EXTENT, SimCommand, ToolPreview, preview_command,
};

use crate::{HoveredCell, IsoCamera, PreviewMaterials, SimCommandIssued, SimWorld};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Resource)]
pub enum ActiveTool {
    #[default]
    PavedRoad,
    DirtRoad,
    Fence,
    Gate,
    Ditch,
    Valve,
    Bulldoze,
}

#[derive(Debug, Default, Resource)]
pub struct DragState(Option<Drag>);

#[derive(Debug, Clone, Copy)]
struct Drag {
    tool: ActiveTool,
    start: CellCoord,
    current: CellCoord,
}

#[derive(Debug, Default, PartialEq, Eq, Resource)]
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

fn command_for(
    tool: ActiveTool,
    start: CellCoord,
    current: CellCoord,
    world: &SimWorld,
) -> SimCommand {
    match tool {
        ActiveTool::PavedRoad => SimCommand::BuildPath {
            tool: BuildTool::PavedRoad,
            cells: l_path(start, current),
        },
        ActiveTool::DirtRoad => SimCommand::BuildPath {
            tool: BuildTool::DirtRoad,
            cells: l_path(start, current),
        },
        ActiveTool::Gate => SimCommand::BuildPath {
            tool: BuildTool::Gate,
            cells: vec![current],
        },
        ActiveTool::Valve => SimCommand::SetValve {
            cell: current,
            open: world.0.grid.feature(current) != Some(CellObject::Valve),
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
    if keys.just_pressed(KeyCode::Digit5) {
        *tool = ActiveTool::DirtRoad;
    }
    if keys.just_pressed(KeyCode::Digit6) {
        *tool = ActiveTool::Gate;
    }
    if keys.just_pressed(KeyCode::Digit7) {
        *tool = ActiveTool::Valve;
    }
}

pub fn update_hovered(
    camera: Res<IsoCamera>,
    panels: Query<&bevy::ui::RelativeCursorPosition>,
    windows: Query<&Window, With<PrimaryWindow>>,
    world: Res<SimWorld>,
    mut hovered: ResMut<HoveredCell>,
) {
    let cell = windows.single().ok().and_then(|window| {
        if panels.iter().any(|panel| panel.cursor_over) {
            return None;
        }
        camera.screen_to_cell(
            window.cursor_position()?,
            Vec2::new(window.width(), window.height()),
            world.0.grid.width(),
            world.0.grid.height(),
        )
    });
    hovered.set_if_neq(HoveredCell(cell));
}

#[allow(clippy::too_many_arguments)]
pub fn drag_input(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Query<(Entity, &Window), With<PrimaryWindow>>,
    mut focus_events: MessageReader<WindowFocused>,
    mut cursor_left: MessageReader<CursorLeft>,
    hovered: Res<HoveredCell>,
    tool: Res<ActiveTool>,
    world: Res<SimWorld>,
    mut drag: ResMut<DragState>,
    mut preview: ResMut<CurrentPreview>,
    mut commands: MessageWriter<SimCommandIssued>,
) {
    let primary = window.single().ok();
    let lost_focus = focus_events
        .read()
        .filter(|event| !event.focused && primary.is_some_and(|(entity, _)| entity == event.window))
        .count()
        != 0;
    let left_window = cursor_left
        .read()
        .filter(|event| primary.is_some_and(|(entity, _)| entity == event.window))
        .count()
        != 0;

    let cell = hovered.0.filter(|_| {
        primary.is_some_and(|(_, window)| window.focused)
            && !lost_focus
            && !left_window
            && !keys.just_pressed(KeyCode::Escape)
            && drag.0.is_none_or(|active| active.tool == *tool)
    });
    if let Some(cell) = cell {
        if mouse.just_released(MouseButton::Left) {
            // Only commit the endpoint previewed before the release frame.
            if let Some(active) = drag.0
                && active.current == cell
                && !preview.0.valid_cells.is_empty()
            {
                commands.write(SimCommandIssued(command_for(
                    active.tool,
                    active.start,
                    cell,
                    &world,
                )));
            }
        } else if mouse.pressed(MouseButton::Left) {
            if mouse.just_pressed(MouseButton::Left) {
                drag.0 = Some(Drag {
                    tool: *tool,
                    start: cell,
                    current: cell,
                });
            }
            if let Some(active) = &mut drag.0 {
                active.current = cell;
                let command = command_for(active.tool, active.start, cell, &world);
                preview.set_if_neq(CurrentPreview(preview_command(&world.0, &command)));
                return;
            }
        }
    }
    drag.0 = None;
    preview.set_if_neq(CurrentPreview::default());
}

pub fn spawn_preview(
    mut commands: Commands,
    preview: Res<CurrentPreview>,
    hovered: Res<HoveredCell>,
    materials: Res<PreviewMaterials>,
    existing: Query<Entity, With<PreviewOverlay>>,
) {
    if !preview.is_changed() && !hovered.is_changed() {
        return;
    }
    for entity in &existing {
        commands.entity(entity).despawn();
    }
    let mesh = &materials.mesh;

    for cell in &preview.0.valid_cells {
        overlay_entity(&mut commands, mesh, materials.valid.clone(), *cell);
    }
    for cell in &preview.0.invalid_cells {
        overlay_entity(&mut commands, mesh, materials.invalid.clone(), *cell);
    }
    if let Some(cell) = hovered.0
        && preview.0.is_empty()
    {
        overlay_entity(&mut commands, mesh, materials.hover.clone(), cell);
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
        Transform::from_xyz(cell.x as f32, 0.014, cell.y as f32),
        PreviewOverlay,
        bevy::light::NotShadowCaster,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf3k_sim::{SimEvent, step};

    fn drag_app(tool: ActiveTool) -> (App, Entity) {
        let mut app = App::new();
        app.insert_resource(tool)
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<HoveredCell>()
            .init_resource::<SimWorld>()
            .init_resource::<DragState>()
            .init_resource::<CurrentPreview>()
            .add_message::<CursorLeft>()
            .add_message::<WindowFocused>()
            .add_message::<SimCommandIssued>()
            .add_systems(Update, drag_input);
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        (app, window)
    }

    fn press_and_drag(app: &mut App, start: CellCoord, end: CellCoord) {
        app.world_mut().resource_mut::<HoveredCell>().0 = Some(start);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        app.world_mut().resource_mut::<HoveredCell>().0 = Some(end);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear_just_pressed(MouseButton::Left);
        app.update();
    }

    fn release(app: &mut App) -> Vec<SimCommand> {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
        app.update();
        assert!(app.world().resource::<CurrentPreview>().0.is_empty());
        app.world_mut()
            .resource_mut::<Messages<SimCommandIssued>>()
            .drain()
            .map(|message| message.0)
            .collect()
    }

    #[test]
    fn release_commits_exactly_the_cells_previewed_while_held() {
        for tool in [
            ActiveTool::PavedRoad,
            ActiveTool::DirtRoad,
            ActiveTool::Fence,
            ActiveTool::Ditch,
            ActiveTool::Bulldoze,
        ] {
            let a = CellCoord::new(5, 5);
            let b = CellCoord::new(80, 80);
            for (start, end) in [(a, b), (b, a)] {
                let (mut app, _) = drag_app(tool);
                let initial = app.world().resource::<SimWorld>().0.state_hash();
                press_and_drag(&mut app, start, end);
                assert_eq!(app.world().resource::<SimWorld>().0.state_hash(), initial);
                assert!(
                    app.world()
                        .resource::<Messages<SimCommandIssued>>()
                        .is_empty()
                );
                let preview = app.world().resource::<CurrentPreview>().0.clone();
                let count = if tool == ActiveTool::Bulldoze {
                    64 * 64
                } else {
                    151
                };
                assert_eq!(
                    preview.valid_cells.len() + preview.invalid_cells.len(),
                    count
                );
                assert!(!preview.valid_cells.is_empty());
                let commands = release(&mut app);
                assert_eq!(commands.len(), 1);
                let mut world = app.world_mut().resource_mut::<SimWorld>();
                let cells: Vec<_> = step(&mut world.0, &commands)
                    .into_iter()
                    .map(|event| match event {
                        SimEvent::TileChanged { cell } => cell,
                        other => panic!("unexpected event: {other:?}"),
                    })
                    .collect();
                assert_eq!(cells, preview.valid_cells);
                if tool == ActiveTool::DirtRoad {
                    assert!(
                        cells
                            .iter()
                            .all(|&cell| world.0.grid.feature(cell) == Some(CellObject::DirtRoad))
                    );
                }
            }
        }
    }

    #[test]
    fn gate_and_valve_only_commit_the_preview_endpoint() {
        let cell = CellCoord::new(5, 5);
        for (tool, base, expected) in [
            (ActiveTool::Gate, CellObject::Fence, CellObject::Gate),
            (ActiveTool::Valve, CellObject::Ditch, CellObject::Valve),
            (
                ActiveTool::Valve,
                CellObject::Valve,
                CellObject::ClosedValve,
            ),
            (
                ActiveTool::Valve,
                CellObject::ClosedValve,
                CellObject::Valve,
            ),
        ] {
            let (mut app, _) = drag_app(tool);
            app.world_mut()
                .resource_mut::<SimWorld>()
                .0
                .grid
                .set_object(cell, Some(base));
            press_and_drag(&mut app, CellCoord::new(3, 4), cell);
            assert_eq!(
                app.world().resource::<CurrentPreview>().0.valid_cells,
                [cell]
            );
            let commands = release(&mut app);
            let mut world = app.world_mut().resource_mut::<SimWorld>();
            step(&mut world.0, &commands);
            assert_eq!(world.0.grid.feature(cell), Some(expected));
        }
    }

    #[test]
    fn interrupted_drag_cannot_commit_on_release() {
        for reason in [
            "escape",
            "focus",
            "leave",
            "off map",
            "new tool",
            "unseen endpoint",
        ] {
            let (mut app, window) = drag_app(ActiveTool::PavedRoad);
            press_and_drag(&mut app, CellCoord::new(1, 1), CellCoord::new(3, 4));
            let world = app.world_mut();
            match reason {
                "escape" => world
                    .resource_mut::<ButtonInput<KeyCode>>()
                    .press(KeyCode::Escape),
                "focus" => {
                    world.write_message(WindowFocused {
                        window,
                        focused: false,
                    });
                    world.write_message(WindowFocused {
                        window,
                        focused: true,
                    });
                }
                "leave" => {
                    world.write_message(CursorLeft { window });
                }
                "off map" => world.resource_mut::<HoveredCell>().0 = None,
                "new tool" => *world.resource_mut::<ActiveTool>() = ActiveTool::Fence,
                "unseen endpoint" => {
                    world.resource_mut::<HoveredCell>().0 = Some(CellCoord::new(5, 6));
                }
                _ => unreachable!(),
            }
            assert!(release(&mut app).is_empty(), "{reason}");
        }
    }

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
        assert_eq!(
            rect_cells(CellCoord::new(3, 3), CellCoord::new(4, 4)).len(),
            4
        );
    }
}
