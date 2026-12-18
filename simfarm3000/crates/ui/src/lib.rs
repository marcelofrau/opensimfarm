use bevy::{
    core_pipeline::fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin},
    render::{RenderApp, extract_component::ExtractComponent, render_resource::ShaderType},
    shader::ShaderRef,
};
use bevy::{prelude::*, ui::RelativeCursorPosition};

#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default)]
#[extract_app(RenderApp)]
struct FrostedDock {
    scale: f32,
}

impl FullscreenMaterial for FrostedDock {
    fn fragment_shader() -> ShaderRef {
        "ui/frost.wesl".into()
    }
}

#[derive(Component, Copy, Clone, PartialEq, Eq, Debug)]
pub enum HudAction {
    Road,
    DirtRoad,
    Gate,
    Valve,
    Fence,
    Ditch,
    Bulldoze,
    Season,
    Pause,
    Speed,
    Map,
    ZoomIn,
    ZoomOut,
}

impl HudAction {
    fn hint(self) -> &'static str {
        match self {
            Self::Road => "Paved road   [1]",
            Self::DirtRoad => "Dirt road   [5]",
            Self::Gate => "Gate   [6]",
            Self::Valve => "Valve   [7]",
            Self::Fence => "Wood fence   [2]",
            Self::Ditch => "Irrigation ditch   [3]",
            Self::Bulldoze => "Bulldoze area   [4]",
            Self::Season => "Preview next season   ·   Backslash restores the current season",
            Self::Pause => "Pause or resume   [Space]",
            Self::Speed => "Cycle simulation speed   [− / +]",
            Self::Map => "Click the map to move the camera",
            Self::ZoomIn => "Zoom in",
            Self::ZoomOut => "Zoom out",
        }
    }
}

#[derive(Component)]
struct Planned(&'static str);

#[derive(Component)]
enum Readout {
    Funds,
    Date,
    Weather,
    Fields,
    Pause,
    Speed,
    Selection,
    Field,
    Tool,
    Debug,
}

#[derive(Default, Resource)]
pub struct DebugHud {
    pub fps: f64,
    pub frame_ms: f64,
    pub tps: f64,
    pub target_tps: u32,
    pub zoom: f32,
    pub map: (u32, u32),
    pub setup_ms: u128,
    pub paused: bool,
    pub season_label: String,
    pub debug_enabled: bool,
    pub speed_multiplier: u32,
    pub auto_orbit: bool,
    pub sun_yaw_deg: f32,
    pub crop_status: String,
    pub funds: String,
    pub date: String,
    pub weather: String,
    pub fields: usize,
    pub tool: Option<HudAction>,
    pub selection: String,
}

pub struct UiPlugin;
impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FullscreenMaterialPlugin::<FrostedDock>::default())
            .init_resource::<DebugHud>()
            .add_systems(Startup, spawn_hud)
            .add_systems(
                PostStartup,
                |mut commands: Commands, camera: Single<Entity, With<Camera3d>>| {
                    commands.entity(*camera).insert(FrostedDock { scale: 1. });
                },
            )
            .add_systems(
                PostUpdate,
                (scale_hud, update_hud).before(bevy::ui::UiSystems::Layout),
            );
    }
}

const INK: Color = Color::srgb_u8(46, 42, 26);
const GREEN: Color = Color::srgb_u8(26, 73, 40);
const PINE: Color = Color::srgb_u8(48, 72, 43);
const CLAY: Color = Color::srgb_u8(132, 56, 26);

fn rect(x: f32, y: f32, w: f32, h: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(x),
        top: px(y),
        width: px(w),
        height: px(h),
        ..default()
    }
}

#[derive(Component)]
pub struct MapLocator;

#[derive(Component)]
pub struct MiniMap;

fn spawn_hud(mut commands: Commands, assets: Res<AssetServer>) {
    use HudAction::*;
    let font: Handle<Font> = assets.load("fonts/IBMPlexSansCondensed-Bold.ttf");
    let text = |value: &str, size: f32, color| {
        (
            Text::new(value),
            TextFont {
                font: font.clone().into(),
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(color),
        )
    };
    commands.spawn((
        Readout::Debug,
        RelativeCursorPosition::default(),
        text("", 14., Color::WHITE),
        BackgroundColor(Color::srgba_u8(30, 42, 28, 207)),
        Node {
            position_type: PositionType::Absolute,
            top: px(10),
            left: px(10),
            padding: UiRect::all(px(10)),
            display: Display::None,
            ..default()
        },
    ));
    commands
        .spawn((
            ImageNode::new(assets.load("ui/console.png")),
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                bottom: px(0),
                left: px(3),
                width: px(692),
                height: px(146),
                ..default()
            },
        ))
        .with_children(|dock| {
            dock.spawn((
                Node {
                    border_radius: BorderRadius::all(px(10)),
                    ..rect(5., -318., 110., 328.)
                },
                RelativeCursorPosition::default(),
                BackgroundColor(Color::srgba_u8(214, 219, 165, 119)),
            ));
            // Keep the original palette's seven pairs together, including future tools.
            for (i, (action, name, path)) in [
                (None, "Move", "ui/move.png"),
                (None, "Examine", "ui/examine.png"),
                (Some(Road), "Paved Road", "ui/road.png"),
                (Some(DirtRoad), "Dirt Road", "ui/dirt.png"),
                (Some(Fence), "Fence", "ui/fence.png"),
                (Some(Gate), "Gate", "ui/gate.png"),
                (Some(Ditch), "Ditch", "ui/ditch.png"),
                (Some(Valve), "Valve", "ui/valve.png"),
                (None, "Feed", "ui/feed.png"),
                (None, "Trough", "ui/trough.png"),
                (None, "Trees", "ui/trees.png"),
                (Some(Bulldoze), "Bulldoze", "ui/bulldoze.png"),
                (None, "Plant", "ui/plant.png"),
                (None, "Spray", "ui/spray.png"),
            ]
            .into_iter()
            .enumerate()
            {
                let mut image = ImageNode::new(assets.load(path));
                if action.is_none() {
                    image.color = Color::srgba(0.82, 0.82, 0.74, 0.55);
                }
                let mut button = dock.spawn((
                    RelativeCursorPosition::default(),
                    image,
                    BackgroundColor(Color::NONE),
                    Node {
                        border_radius: BorderRadius::all(px(24)),
                        ..rect(
                            7. + (i % 2) as f32 * 53.,
                            -315. + (i / 2) as f32 * 45.,
                            53.,
                            43.,
                        )
                    },
                ));
                if let Some(action) = action {
                    button.insert(action);
                } else {
                    button.insert(Planned(name));
                }
            }
            dock.spawn((
                Season,
                RelativeCursorPosition::default(),
                ImageNode::new(assets.load("ui/sun.png")),
                BackgroundColor(Color::NONE),
                Node {
                    border_radius: BorderRadius::all(px(20)),
                    ..rect(120., -32., 48., 39.)
                },
            ));
            dock.spawn((
                RelativeCursorPosition::default(),
                BackgroundColor(Color::srgba_u8(233, 228, 184, 177)),
                Node {
                    border_radius: BorderRadius::all(px(8)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceEvenly,
                    ..rect(171., -26., 515., 33.)
                },
            ))
            .with_children(|office| {
                for name in [
                    "Buy",
                    "Sell",
                    "Evaluation",
                    "Map",
                    "Weather",
                    "Balance Sheet",
                    "Bank",
                    "Market",
                    "Expert",
                ] {
                    office
                        .spawn((
                            Planned(name),
                            RelativeCursorPosition::default(),
                            BackgroundColor(Color::srgba_u8(70, 77, 45, 142)),
                            Node {
                                padding: UiRect::axes(px(6), px(4)),
                                border_radius: BorderRadius::all(px(5)),
                                ..default()
                            },
                        ))
                        .with_child(text(name, 13., Color::srgb_u8(255, 249, 218)));
                }
            });
            dock.spawn((
                Planned("Funds log"),
                RelativeCursorPosition::default(),
                rect(128., 44., 180., 27.),
            ));
            dock.spawn((
                Map,
                MiniMap,
                RelativeCursorPosition::default(),
                ImageNode::default(),
                Node {
                    overflow: Overflow::clip(),
                    border_radius: BorderRadius::all(px(8)),
                    ..rect(15., 14., 92., 92.)
                },
            ))
            .with_children(|map| {
                map.spawn((
                    MapLocator,
                    BorderColor::all(Color::WHITE),
                    BackgroundColor(Color::srgba(1., 0.84, 0., 0.21)),
                    Node {
                        border: UiRect::all(px(1)),
                        ..rect(40., 40., 12., 12.)
                    },
                ));
            });
            for (x, w, action, title, kind) in [
                (12., 22., ZoomOut, "−", None),
                (36., 49., Speed, "1x", Some(Readout::Speed)),
                (87., 22., ZoomIn, "+", None),
                (245., 59., Pause, "Pause", Some(Readout::Pause)),
            ] {
                let y = if action == Pause { 21. } else { 117. };
                dock.spawn((
                    action,
                    RelativeCursorPosition::default(),
                    BackgroundColor(PINE),
                    Node {
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border_radius: BorderRadius::all(px(5)),
                        ..rect(x, y, w, 21.)
                    },
                ))
                .with_children(|button| {
                    let mut label = button.spawn(text(title, 15., Color::WHITE));
                    if let Some(kind) = kind {
                        label.insert(kind);
                    }
                });
            }
            for (caption, x, y) in [
                ("FARM OFFICE", 134., 22.),
                ("Balance", 136., 48.),
                ("Fields", 136., 80.),
                ("Farm report", 333., 14.),
            ] {
                dock.spawn((text(caption, 15., INK), rect(x, y, 108., 21.)));
            }
            for (kind, x, y, w, size, color) in [
                (Readout::Funds, 205., 46., 101., 18., GREEN),
                (Readout::Fields, 205., 78., 96., 18., INK),
                (Readout::Date, 440., 14., 232., 15., INK),
                (Readout::Weather, 336., 41., 335., 15., PINE),
                (Readout::Field, 336., 62., 335., 14., INK),
                (Readout::Tool, 131., 117., 139., 14., CLAY),
                (Readout::Selection, 275., 117., 407., 14., GREEN),
            ] {
                dock.spawn((kind, text("", size, color), rect(x, y, w, 40.)));
            }
        });
}

fn scale_hud(
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    mut scale: ResMut<UiScale>,
    mut glass: Single<&mut FrostedDock>,
) {
    let factor = (window.width() / 704.)
        .min(window.height() / 478.)
        .clamp(0.3, 1.);
    if scale.0 != factor {
        scale.0 = factor;
    }
    let physical_scale = window.scale_factor() * factor;
    if glass.scale != physical_scale {
        glass.scale = physical_scale;
    }
}

fn update_hud(
    hud: Res<DebugHud>,
    mut labels: Query<(&Readout, &mut Text, &mut Node)>,
    mut buttons: Query<(
        &HudAction,
        &RelativeCursorPosition,
        Option<&mut BackgroundColor>,
    )>,
    planned: Query<(&Planned, &RelativeCursorPosition)>,
    mut last: Local<Option<&'static str>>,
) {
    let mut hover = None;
    for (action, cursor, bg) in &mut buttons {
        if cursor.cursor_over {
            hover = Some(action.hint());
        }
        let Some(mut bg) = bg else {
            continue;
        };
        let color = if hud.tool == Some(*action) {
            Color::srgb_u8(255, 193, 58)
        } else if cursor.cursor_over {
            Color::srgb_u8(132, 85, 41)
        } else if *action == HudAction::Pause && hud.paused {
            CLAY
        } else if matches!(
            action,
            HudAction::Speed | HudAction::Pause | HudAction::ZoomIn | HudAction::ZoomOut
        ) {
            PINE
        } else {
            Color::NONE
        };
        bg.set_if_neq(BackgroundColor(color));
    }
    let future = planned
        .iter()
        .find(|(_, cursor)| cursor.cursor_over)
        .map(|(item, _)| item.0);
    let hover = future.or(hover);
    if !hud.is_changed() && hover == *last {
        return;
    }
    *last = hover;
    for (kind, mut label, mut node) in &mut labels {
        let value = match kind {
            Readout::Date => hud.date.clone(),
            Readout::Funds => hud.funds.clone(),
            Readout::Weather => hud.weather.clone(),
            Readout::Fields => hud.fields.to_string(),
            Readout::Speed => format!("{}x", hud.speed_multiplier.max(1)),
            Readout::Pause => if hud.paused { "Resume" } else { "Pause" }.into(),
            Readout::Tool => hud.tool.unwrap_or(HudAction::Road).hint().into(),
            Readout::Selection => match future {
                Some(name) => format!("{name}   ·   Not available yet"),
                None => hover.unwrap_or(&hud.selection).into(),
            },
            Readout::Field if hud.crop_status.is_empty() => {
                "No fields planted.\nF12   Corn pilot and diagnostics".into()
            }
            Readout::Field => hud.crop_status.clone(),
            Readout::Debug => {
                if !hud.debug_enabled {
                    if node.display != Display::None {
                        node.display = Display::None;
                    }
                    continue;
                }
                node.display = Display::Flex;
                format!(
                    "{:.1} FPS    {:.1} ms    {:.1}/{} TPS    Zoom {:.2}x    Map {} x {}    Setup {:.2}s\nF12   Diagnostics     Sun {:.0}° (R)    Orbit {} (T)    Season [ ]    Auto \\\nN   Day      M   Month      P   Plant      G   Week      F   Fertilize      H   Harvest",
                    hud.fps,
                    hud.frame_ms,
                    hud.tps,
                    hud.target_tps,
                    hud.zoom,
                    hud.map.0,
                    hud.map.1,
                    hud.setup_ms as f64 / 1000.,
                    hud.sun_yaw_deg,
                    if hud.auto_orbit { "ON" } else { "OFF" }
                )
            }
        };
        if label.0 != value {
            label.0 = value;
        }
    }
}
