//! Flight instruments, warnings and the pause / crash screens.

use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    window::PrimaryWindow,
};

use crate::{
    GameState,
    aircraft::ModelProblem,
    camera::CameraMode,
    config::Tuning,
    flight::{FEET, FlightState, KNOTS, SPEED_OF_SOUND, Shown, wrap_angle},
    input::Actions,
    terrain::Terrain,
};

const INK: Color = Color::srgb(0.86, 0.96, 0.90);
const FAINT: Color = Color::srgba(0.86, 0.96, 0.90, 0.62);
const AMBER: Color = Color::srgb(1.0, 0.72, 0.25);
const RED: Color = Color::srgb(1.0, 0.33, 0.24);
const PLATE: Color = Color::srgba(0.015, 0.04, 0.05, 0.58);

const TAPE_WIDTH: f32 = 460.0;
const PIXELS_PER_DEGREE: f32 = 4.2;
const LEVER_HEIGHT: f32 = 104.0;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Readout {
    Speed,
    Mach,
    Altitude,
    Ground,
    Heading,
    Engine,
    Camera,
    Warning,
    Notice,
    Fps,
}

/// Compass mark at this many degrees.
#[derive(Component)]
pub struct CompassMark(f32);
#[derive(Component)]
pub struct ThrottleBar;
#[derive(Component)]
pub struct Help;
#[derive(Component)]
pub struct Banner;
#[derive(Component, Clone, Copy)]
pub enum BannerText {
    Title,
    Body,
}

pub fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    let regular: Handle<Font> = assets.load("fonts/B612Mono-Regular.ttf");
    let bold: Handle<Font> = assets.load("fonts/B612Mono-Bold.ttf");
    let text = |content: &str, size: f32, heavy: bool, color: Color| {
        (
            Text::new(content),
            TextFont {
                font: if heavy { bold.clone() } else { regular.clone() }.into(),
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(color),
            TextShadow {
                offset: Vec2::splat(1.5),
                color: Color::srgba(0.0, 0.05, 0.07, 0.75),
            },
        )
    };
    let corner = |node: Node| Node {
        position_type: PositionType::Absolute,
        ..node
    };

    // Compass tape
    commands
        .spawn(corner(Node {
            top: px(18),
            width: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(3),
            ..default()
        }))
        .with_children(|top| {
            top.spawn((
                Node {
                    width: px(TAPE_WIDTH),
                    height: px(34),
                    overflow: Overflow::clip(),
                    border_radius: BorderRadius::all(px(3)),
                    ..default()
                },
                BackgroundColor(PLATE),
            ))
            .with_children(|tape| {
                for step in 0..36 {
                    let degrees = step as f32 * 10.0;
                    let major = step % 3 == 0;
                    tape.spawn((
                        CompassMark(degrees),
                        corner(Node {
                            left: px(TAPE_WIDTH * 0.5 - 30.0),
                            width: px(60),
                            height: percent(100),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::FlexEnd,
                            ..default()
                        }),
                        UiTransform::default(),
                    ))
                    .with_children(|mark| {
                        if major {
                            let label = match step {
                                0 => "N".to_string(),
                                9 => "E".to_string(),
                                18 => "S".to_string(),
                                27 => "W".to_string(),
                                _ => format!("{step:02}"),
                            };
                            mark.spawn(text(&label, 14.0, step % 9 == 0, INK));
                        }
                        mark.spawn((
                            Node {
                                width: px(1.5),
                                height: px(if major { 9 } else { 6 }),
                                ..default()
                            },
                            BackgroundColor(FAINT),
                        ));
                    });
                }
            });
            top.spawn((
                Node {
                    padding: UiRect::axes(px(10), px(1)),
                    border_radius: BorderRadius::all(px(3)),
                    ..default()
                },
                BackgroundColor(PLATE),
            ))
            .with_child((Readout::Heading, text("000", 20.0, true, INK)));
            top.spawn((
                Node {
                    margin: UiRect::top(px(26)),
                    ..default()
                },
                Readout::Warning,
                text("", 26.0, true, RED),
            ));
        });

    // Speed and engine, bottom left
    commands
        .spawn(corner(Node {
            left: px(34),
            bottom: px(30),
            column_gap: px(14),
            align_items: AlignItems::FlexEnd,
            padding: UiRect::axes(px(16), px(12)),
            border_radius: BorderRadius::all(px(4)),
            ..default()
        }))
        .insert(BackgroundColor(PLATE))
        .with_children(|panel| {
            // Throttle lever
            panel
                .spawn((
                    Node {
                        width: px(9),
                        height: px(LEVER_HEIGHT),
                        align_items: AlignItems::FlexEnd,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.86, 0.96, 0.90, 0.16)),
                ))
                .with_child((
                    ThrottleBar,
                    Node {
                        width: percent(100),
                        height: percent(50),
                        ..default()
                    },
                    BackgroundColor(INK),
                ));
            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    width: px(185),
                    ..default()
                })
                .with_children(|column| {
                    column.spawn(text("SPEED  KT", 12.0, false, FAINT));
                    column.spawn((Readout::Speed, text("0", 44.0, true, INK)));
                    column.spawn((Readout::Mach, text("", 15.0, false, FAINT)));
                    column.spawn((Readout::Engine, text("", 15.0, true, INK)));
                });
        });

    // Altitude, bottom right
    commands
        .spawn(corner(Node {
            right: px(34),
            bottom: px(30),
            width: px(240),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexEnd,
            padding: UiRect::axes(px(16), px(12)),
            border_radius: BorderRadius::all(px(4)),
            ..default()
        }))
        .insert(BackgroundColor(PLATE))
        .with_children(|panel| {
            panel.spawn(text("ALTITUDE  FT", 12.0, false, FAINT));
            panel.spawn((Readout::Altitude, text("0", 44.0, true, INK)));
            panel.spawn((Readout::Ground, text("", 15.0, false, FAINT)));
            panel.spawn((Readout::Camera, text("", 15.0, false, INK)));
        });

    // Notice, bottom centre
    commands
        .spawn(corner(Node {
            width: percent(100),
            bottom: px(30),
            justify_content: JustifyContent::Center,
            ..default()
        }))
        .with_child((
            Node {
                max_width: px(620),
                ..default()
            },
            Readout::Notice,
            text("", 14.0, false, AMBER),
            TextLayout::justify(Justify::Center),
        ));

    // Controls
    commands
        .spawn((
            Help,
            corner(Node {
                left: px(34),
                top: px(24),
                padding: UiRect::axes(px(14), px(10)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            }),
            BackgroundColor(PLATE),
        ))
        .with_child(text(
            "A D    turn          left stick\n\
             S W    climb / dive  stick back/fwd\n\
             E Q    faster / slower   RT LT\n\
             SHIFT  afterburner       RB\n\
             SPACE  loop              LB\n\
             SPACE + A D   roll       LB + stick\n\
             J F    cannon            B\n\
             C      camera            Y\n\
             R      restart           X\n\
             ESC    pause             START\n\
             F3 fps     H hide this help",
            13.0,
            false,
            INK,
        ));
    commands
        .spawn(corner(Node {
            right: px(34),
            top: px(24),
            ..default()
        }))
        .with_child((Readout::Fps, text("", 15.0, false, INK), Visibility::Hidden));

    // Pause and crash screen
    commands
        .spawn((
            Banner,
            corner(Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(14),
                ..default()
            }),
            BackgroundColor(Color::srgba(0.01, 0.03, 0.04, 0.5)),
            GlobalZIndex(10),
            Visibility::Hidden,
        ))
        .with_children(|screen| {
            screen.spawn((BannerText::Title, text("", 54.0, true, INK)));
            screen.spawn((
                BannerText::Body,
                text("", 18.0, false, INK),
                TextLayout::justify(Justify::Center),
            ));
        });
}

/// The layout fits windows from 1280x720 to 1920x1080 as it is. Smaller ones shrink it, so nothing
/// overlaps, and larger ones enlarge it, so it stays readable.
pub fn fit_window(window: Single<&Window, With<PrimaryWindow>>, mut scale: ResMut<UiScale>) {
    let wanted = ui_scale(window.width(), window.height());
    if scale.0 != wanted {
        scale.0 = wanted;
    }
}

fn ui_scale(width: f32, height: f32) -> f32 {
    let share = |w: f32, h: f32| (width / w).min(height / h);
    // A minimised window has no size at all.
    share(1280.0, 720.0).clamp(0.25, 1.0) * share(1920.0, 1080.0).max(1.0)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update(
    time: Res<Time>,
    actions: Res<Actions>,
    state: Res<State<GameState>>,
    mode: Res<CameraMode>,
    terrain: Res<Terrain>,
    tuning: Res<Tuning>,
    model: Res<ModelProblem>,
    diagnostics: Res<DiagnosticsStore>,
    aircraft: Single<&Shown>,
    mut readouts: Query<(&Readout, &mut Text, &mut TextColor, &mut Visibility)>,
    mut marks: Query<(&CompassMark, &mut UiTransform)>,
    mut lever: Single<(&mut Node, &mut BackgroundColor), With<ThrottleBar>>,
    mut help: Single<&mut Visibility, (With<Help>, Without<Readout>)>,
    mut banner: Single<&mut Visibility, (With<Banner>, Without<Readout>, Without<Help>)>,
    mut banner_texts: Query<(&BannerText, &mut Text), Without<Readout>>,
) {
    let heading = aircraft.heading.to_degrees().rem_euclid(360.0);
    for (mark, mut transform) in &mut marks {
        let offset = wrap_angle((mark.0 - heading).to_radians()).to_degrees() * PIXELS_PER_DEGREE;
        transform.set_if_neq(UiTransform::from_translation(Val2::px(offset, 0.0)));
    }

    let ground = terrain
        .height(aircraft.position.x, aircraft.position.z)
        .max(0.0);
    let clearance = aircraft.position.y - ground;
    let warning = warning(&aircraft, &terrain, clearance);
    let blink = time.elapsed_secs().fract() < 0.6;
    let burner = aircraft.afterburner > 0.5;

    for (kind, mut text, mut color, mut visibility) in &mut readouts {
        let (value, tint) = match kind {
            Readout::Speed => (format!("{:.0}", aircraft.speed * KNOTS), INK),
            Readout::Mach => (
                format!("MACH {:.2}", aircraft.speed / SPEED_OF_SOUND),
                FAINT,
            ),
            Readout::Altitude => (
                format!("{:.0}", (aircraft.position.y * FEET / 10.0).round() * 10.0),
                INK,
            ),
            Readout::Ground => {
                let climb = aircraft.velocity().y;
                let arrow = if climb > 3.0 {
                    "CLB"
                } else if climb < -3.0 {
                    "DES"
                } else {
                    "LVL"
                };
                (
                    format!("{arrow}  GND {:.0}", clearance * FEET),
                    if clearance < 60.0 { AMBER } else { FAINT },
                )
            }
            Readout::Heading => (format!("{:03.0}", heading.round() % 360.0), INK),
            Readout::Engine if burner => ("AFTERBURNER".into(), AMBER),
            Readout::Engine => (format!("THR {:.0} %", aircraft.throttle * 100.0), INK),
            Readout::Camera => match *mode {
                CameraMode::Perspective => ("CAMERA: PERSPECTIVE".into(), FAINT),
                CameraMode::Orthographic => ("CAMERA: ORTHOGRAPHIC".into(), FAINT),
            },
            Readout::Warning => {
                let flying = *state.get() == GameState::Flying;
                (if flying && blink { warning } else { "" }.into(), RED)
            }
            Readout::Notice => {
                let tuning = tuning.problem.as_ref();
                let tuning = tuning.map(|p| format!("tuning.ron not applied: {p}"));
                let problems: Vec<_> = model.0.clone().into_iter().chain(tuning).collect();
                (problems.join("\n"), AMBER)
            }
            Readout::Fps => {
                if actions.toggle_fps {
                    visibility.toggle_visible_hidden();
                }
                let average = |path| {
                    diagnostics
                        .get(&path)
                        .and_then(|d| d.smoothed())
                        .unwrap_or(0.0)
                };
                let fps = average(FrameTimeDiagnosticsPlugin::FPS);
                (
                    format!(
                        "{fps:.0} FPS  {:.1} ms",
                        average(FrameTimeDiagnosticsPlugin::FRAME_TIME)
                    ),
                    INK,
                )
            }
        };
        if text.0 != value {
            text.0 = value;
        }
        color.set_if_neq(TextColor(tint));
    }

    let (node, color) = &mut *lever;
    let power = if burner {
        1.0
    } else {
        0.06 + 0.84 * aircraft.throttle
    };
    let height = px((LEVER_HEIGHT * power).round());
    if node.height != height {
        node.height = height;
    }
    color.set_if_neq(BackgroundColor(if burner { AMBER } else { INK }));

    if actions.toggle_help {
        help.toggle_inherited_hidden();
    }
    let screen = match state.get() {
        GameState::Flying | GameState::Loading => None,
        GameState::Paused => Some((
            "PAUSED",
            "ESC / START   resume\nR / X   restart\nF10   quit\n\nTuning: edit assets/config/tuning.ron, then restart",
        )),
        GameState::Crashed => Some(("AIRCRAFT LOST", "R / X / ENTER / A   fly again")),
    };
    banner.set_if_neq(if screen.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if let Some((title, body)) = screen {
        for (kind, mut text) in &mut banner_texts {
            let value = if matches!(kind, BannerText::Title) {
                title
            } else {
                body
            };
            if text.0 != value {
                text.0 = value.into();
            }
        }
    }
}

/// Looks along the flight path for terrain within the next seconds.
fn warning(aircraft: &FlightState, terrain: &Terrain, clearance: f32) -> &'static str {
    // A loop comes back up by itself.
    let ahead = !aircraft.looping()
        && (1..=6).any(|i| {
            let p = aircraft.position + aircraft.velocity() * (i as f32 * 0.4);
            p.y < terrain.height(p.x, p.z).max(0.0) + 6.0
        });
    if ahead || clearance < 12.0 {
        "PULL UP"
    } else if aircraft.leaving_area {
        "LEAVING AREA - TURNING BACK"
    } else {
        ""
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_keeps_its_size_in_common_windows_and_follows_others() {
        for (width, height) in [
            (1280.0, 720.0),
            (1600.0, 900.0),
            (1707.0, 1067.0),
            (1920.0, 1080.0),
        ] {
            assert_eq!(ui_scale(width, height), 1.0);
        }
        assert_eq!(ui_scale(2560.0, 1440.0), 2560.0 / 1920.0);
        assert_eq!(ui_scale(3440.0, 1440.0), 1440.0 / 1080.0, "ultra-wide");
        assert_eq!(ui_scale(1024.0, 768.0), 0.8);
        assert_eq!(ui_scale(0.0, 0.0), 0.25);
    }
}
