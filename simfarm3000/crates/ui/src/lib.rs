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

#[derive(Resource, Default, PartialEq)]
pub struct Clocks {
    pub minute: u64,
    pub seconds: u64,
}

#[derive(Component)]
enum ClockLabel {
    Farm,
    Session,
}

fn update_clocks(clocks: Res<Clocks>, mut labels: Query<(&ClockLabel, &mut Text)>) {
    if !clocks.is_changed() {
        return;
    }
    for (kind, mut text) in &mut labels {
        let m = clocks.minute;
        let s = clocks.seconds;
        let value = match kind {
            ClockLabel::Farm => format!("{:02}:{:02}", m / 60, m % 60),
            ClockLabel::Session => format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60),
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}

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
            .init_resource::<Clocks>()
            .add_systems(Startup, spawn_hud)
            .add_systems(
                PostStartup,
                |mut commands: Commands, camera: Single<Entity, With<Camera3d>>| {
                    commands.entity(*camera).insert(FrostedDock { scale: 1. });
                },
            )
            .add_systems(
                PostUpdate,
                (scale_hud, update_hud, update_clocks).before(bevy::ui::UiSystems::Layout),
            );
    }
}

const MINT: Color = Color::srgb_u8(164, 247, 207);
const GOLD: Color = Color::srgb_u8(255, 208, 110);
const MUTED: Color = Color::srgb_u8(190, 218, 216);
const PINE: Color = Color::srgba_u8(100, 178, 162, 76);
const HOVER: Color = Color::srgb_u8(43, 121, 113);
const EDGE: Color = Color::srgba_u8(211, 255, 247, 95);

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

fn glass(node: Node) -> impl Bundle {
    (
        Node {
            border_radius: BorderRadius::all(px(26)),
            border: UiRect::all(px(1)),
            ..node
        },
        RelativeCursorPosition::default(),
        BorderColor::all(EDGE),
        BackgroundColor(Color::srgba_u8(8, 33, 43, 185)),
    )
}

#[derive(Component)]
pub struct MapLocator;

#[derive(Component)]
pub struct MiniMap;

fn spawn_hud(
    mut commands: Commands,
    assets: Res<AssetServer>,
    window: Single<Entity, With<bevy::window::PrimaryWindow>>,
) {
    use HudAction::*;
    use bevy::window::{CursorIcon, CustomCursor, CustomCursorImage};
    commands
        .entity(*window)
        .insert(CursorIcon::Custom(CustomCursor::Image(CustomCursorImage {
            handle: assets.load("ui/pointer.png"),
            hotspot: (1, 1),
            ..default()
        })));
    let font: Handle<Font> = assets.load("fonts/IBMPlexSansCondensed-Bold.ttf");
    let mono: Handle<Font> = assets.load("fonts/JetBrainsMono-Bold.ttf");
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
        .spawn(glass(Node {
            position_type: PositionType::Absolute,
            bottom: px(12),
            left: px(12),
            width: px(720),
            height: px(154),
            ..default()
        }))
        .with_children(|dock| {
            dock.spawn(glass(rect(-1., -323., 112., 316.)));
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
                    image.color = Color::srgba(0.94, 0.97, 1.0, 0.72);
                }
                let mut button = dock.spawn((
                    RelativeCursorPosition::default(),
                    image,
                    BackgroundColor(Color::NONE),
                    Node {
                        border_radius: BorderRadius::all(px(12)),
                        ..rect(
                            4. + (i % 2) as f32 * 52.,
                            -318. + (i / 2) as f32 * 44.,
                            50.,
                            41.,
                        )
                    },
                ));
                if let Some(action) = action {
                    button.insert(action);
                } else {
                    button.insert(Planned(name));
                }
            }
            let icons = assets.load("ui/office.png");
            let mut icon = 0;
            for (x, width, items) in [
                (117., 68., &["Office"][..]),
                (191., 174., &["Buy", "Sell", "Evaluation"]),
                (371., 116., &["Map", "Weather"]),
                (493., 226., &["Balance Sheet", "Bank", "Market", "Expert"]),
            ] {
                let height = if items.len() == 1 { 68. } else { 60. };
                dock.spawn(glass(Node {
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..rect(x, -7. - height, width, height)
                }))
                .with_children(|group| {
                    for &name in items {
                        group
                            .spawn((
                                Planned(name),
                                RelativeCursorPosition::default(),
                                BackgroundColor(Color::NONE),
                                Node {
                                    width: px((width - 4.) / items.len() as f32),
                                    height: px(height - 5.),
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::Center,
                                    border_radius: BorderRadius::all(px(24)),
                                    ..default()
                                },
                            ))
                            .with_child((
                                ImageNode {
                                    rect: Some(Rect::new(
                                        icon as f32 * 48.,
                                        0.,
                                        (icon + 1) as f32 * 48.,
                                        48.,
                                    )),
                                    ..ImageNode::new(icons.clone())
                                },
                                Node {
                                    width: px(48),
                                    height: px(48),
                                    ..default()
                                },
                            ));
                        icon += 1;
                    }
                });
            }
            dock.spawn((
                Season,
                RelativeCursorPosition::default(),
                ImageNode::new(assets.load("ui/sun.png")),
                BackgroundColor(Color::NONE),
                Node {
                    border_radius: BorderRadius::all(px(20)),
                    ..rect(286., 8., 40., 33.)
                },
            ));
            dock.spawn((
                BorderColor::all(GOLD),
                Node {
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(21)),
                    ..rect(7., 7., 106., 106.)
                },
            ));
            dock.spawn((
                Map,
                MiniMap,
                RelativeCursorPosition::default(),
                ImageNode::default(),
                Node {
                    overflow: Overflow::clip(),
                    border_radius: BorderRadius::all(px(18)),
                    ..rect(10., 10., 100., 100.)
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
                (10., 47., ZoomOut, "−", None),
                (63., 47., ZoomIn, "+", None),
                (127., 80., Pause, "Pause", Some(Readout::Pause)),
                (213., 55., Speed, "1x", Some(Readout::Speed)),
            ] {
                let y = if matches!(action, Pause | Speed) {
                    79.
                } else {
                    116.
                };
                dock.spawn((
                    action,
                    RelativeCursorPosition::default(),
                    BackgroundColor(PINE),
                    Node {
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border_radius: BorderRadius::all(px(14)),
                        ..rect(x, y, w, 27.)
                    },
                ))
                .with_children(|button| {
                    let mut label = button.spawn(text(title, 15., Color::WHITE));
                    if let Some(kind) = kind {
                        label.insert(kind);
                    }
                });
            }
            dock.spawn((BackgroundColor(EDGE), rect(277., 17., 1., 83.)));
            for (x, y, w) in [(121., 115., 591.), (284., 8., 426.)] {
                dock.spawn((
                    BackgroundColor(Color::srgba_u8(2, 20, 31, 104)),
                    Node {
                        border_radius: BorderRadius::all(px(18)),
                        ..rect(x, y, w, 32.)
                    },
                ));
            }
            dock.spawn((text("FARM TIME", 12., MUTED), rect(128., 8., 120., 17.)));
            dock.spawn((text("Session", 13., MUTED), rect(128., 57., 55., 19.)));
            for (kind, x, y, size, color) in [
                (ClockLabel::Farm, 126., 19., 30., GOLD),
                (ClockLabel::Session, 188., 55., 15., Color::WHITE),
            ] {
                dock.spawn((
                    kind,
                    Text::default(),
                    TextFont {
                        font: mono.clone().into(),
                        font_size: FontSize::Px(size),
                        ..default()
                    },
                    TextColor(color),
                    rect(x, y, 125., 40.),
                ));
            }
            dock.spawn((text("BALANCE", 12., MUTED), rect(291., 50., 120., 18.)));
            dock.spawn((text("Fields", 14., MUTED), rect(291., 90., 55., 19.)));
            dock.spawn((text("FARM REPORT", 12., MUTED), rect(415., 50., 150., 18.)));
            for (kind, x, y, w, size, color) in [
                (Readout::Funds, 290., 62., 123., 22., MINT),
                (Readout::Fields, 339., 90., 64., 14., Color::WHITE),
                (Readout::Date, 332., 15., 218., 15., Color::WHITE),
                (Readout::Weather, 550., 15., 160., 15., MINT),
                (Readout::Field, 415., 67., 296., 13., Color::WHITE),
                (Readout::Tool, 135., 120., 143., 15., GOLD),
                (Readout::Selection, 290., 121., 420., 14., Color::WHITE),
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
    let factor = (window.width() / 744.)
        .min(window.height() / 500.)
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
    mut planned: Query<
        (&Planned, &RelativeCursorPosition, &mut BackgroundColor),
        Without<HudAction>,
    >,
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
            Color::srgba_u8(255, 199, 85, 122)
        } else if cursor.cursor_over {
            HOVER
        } else if *action == HudAction::Pause && hud.paused {
            Color::srgb_u8(151, 74, 39)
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
    let mut future = None;
    for (item, cursor, mut bg) in &mut planned {
        if cursor.cursor_over {
            future = Some(item.0);
        }
        bg.set_if_neq(BackgroundColor(if cursor.cursor_over {
            PINE
        } else {
            Color::NONE
        }));
    }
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
                "No fields planted.\nF12   Diagnostics".into()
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
