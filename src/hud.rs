//! Flight instruments, warnings and the pause / crash screens.

use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    window::PrimaryWindow,
};

use crate::{
    GameState,
    aircraft::ModelProblem,
    alert::{self, Alerts, Level},
    camera::{CameraMode, Rig},
    config::Tuning,
    damage::{Condition, DamageState, Part},
    decoy::Dispenser,
    effects::EffectAssets,
    encounter::{Encounter, Stage},
    ending::{self, WayOut},
    enemy::{Attack, Pilot, Weapon},
    flight::{FEET, KNOTS, Player, SPEED_OF_SOUND, Shown, wrap_angle},
    handling::Status,
    input::Actions,
    missile::{Missile, Rack, Readiness},
    target::{Aim, Lock, Targeting},
    terrain::Terrain,
};

const INK: Color = Color::srgb(0.86, 0.96, 0.90);
const FAINT: Color = Color::srgba(0.86, 0.96, 0.90, 0.62);
const AMBER: Color = Color::srgb(1.0, 0.72, 0.25);
const RED: Color = Color::srgb(1.0, 0.33, 0.24);
/// Behind the instruments. So dark that they can be read in front of clouds and snow, a test checks the contrast.
const PLATE: Color = Color::srgba(0.015, 0.04, 0.05, 0.84);
/// Behind warnings. Darker, because they have to be read above snow and sky as well. Red letters could not.
const CAUTION_PLATE: Color = Color::srgba(0.015, 0.04, 0.05, 0.9);
const WARNING_PLATE: Color = Color::srgba(0.45, 0.03, 0.02, 0.92);

const TAPE_WIDTH: f32 = 460.0;
const PIXELS_PER_DEGREE: f32 = 4.2;
const LEVER_HEIGHT: f32 = 104.0;
/// The bracket around the target.
const BRACKET: f32 = 52.0;
/// Its size when the lock begins to build up. It closes in on the target from there.
const BRACKET_OPEN: f32 = 2.0;
const METRES_PER_MILE: f32 = 1852.0;
/// Lines for the systems of the aircraft: two engines and six other parts at most.
const SYSTEMS: usize = 8;
/// Warnings at the same time.
const ALERTS: usize = 2;
/// Ways out of the flight: the runway and the seat.
const WAYS: usize = 2;
/// How to begin anew, on the screen after a crash and after a victory.
const AGAIN: &str = "R / X / ENTER / A   fly again";
/// How to find the enemies at the start of an encounter.
const CHOOSE: &str = "K / G / RS PRESS   choose target";
/// The edge of the picture right after a hit. Dark, because light red glares above dark water.
const HURT_EDGE: Color = Color::srgba(0.62, 0.05, 0.03, 0.4);

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Readout {
    Speed,
    Mach,
    Altitude,
    Ground,
    Heading,
    Engine,
    Camera,
    Notice,
    Fps,
}

/// A line that is only there while it has something to say, see `show_lines`.
#[derive(Component, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Line {
    /// An engine or a damaged part of the aircraft.
    System(usize),
    /// Warnings in the middle, the most urgent one first.
    Alert(usize),
    /// Below them: what the pilot is asked, or what is missing at the runway.
    Prompt,
    /// What can still be done with a damaged aircraft.
    Way(usize),
    Radio,
}

/// Compass mark at this many degrees.
#[derive(Component)]
pub struct CompassMark(f32);
#[derive(Component)]
pub struct ThrottleBar;
/// The line that says whether there is a target and how far the lock is.
#[derive(Component)]
pub struct TargetStatus;
/// Says that an enemy aims or fires, and from where.
#[derive(Component)]
pub struct AttackWarning;
/// How many missiles are left, and whether one can leave now.
#[derive(Component)]
pub struct MissileStatus;
/// How many bursts of flares and chaff are left.
#[derive(Component)]
pub struct FlareStatus;
/// Health of the player as a number, with a word when it is low.
#[derive(Component)]
pub struct HealthStatus;
/// A bar that shows how much health is left.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum HealthBar {
    Player,
    Target,
}
/// The groove of the bar of the target. It is only there while a target is chosen.
#[derive(Component)]
pub struct TargetHealth;
/// Red edge of the picture after a hit on the player.
#[derive(Component)]
pub struct HurtEdge;
/// Name of the test encounter and how many enemies are left. Not there in a flight without one.
#[derive(Component)]
pub struct EncounterStatus;
/// Says that the encounter is won. Not a screen like that of a crash, because the flight goes on.
#[derive(Component)]
pub struct Victory;
/// Follows the target through the picture.
#[derive(Component)]
pub struct Bracket;
/// Its four corners, and the closed frame that only a complete lock has.
#[derive(Component)]
pub struct BracketLine;
#[derive(Component)]
pub struct BracketFrame;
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
    // A line that can turn red: the plate is a little wider than the letters, and those stay where they were.
    let flush = || Node {
        align_self: AlignSelf::FlexStart,
        margin: UiRect::horizontal(px(-5)),
        padding: UiRect::horizontal(px(5)),
        border_radius: BorderRadius::all(px(3)),
        ..default()
    };
    let line = |line: Line, size: f32, sides: f32| {
        (
            line,
            Node {
                display: Display::None,
                padding: UiRect::axes(px(sides), px(1)),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor(Color::NONE),
            text("", size, true, INK),
        )
    };

    // Under everything else, and clear in the middle.
    commands.spawn((
        HurtEdge,
        corner(Node {
            width: percent(100),
            height: percent(100),
            ..default()
        }),
        BackgroundGradient::default(),
        GlobalZIndex(-2),
        Visibility::Hidden,
    ));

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
                AttackWarning,
                Node {
                    // As high as possible: an enemy that attacks from the front is right below.
                    margin: UiRect::top(px(8)),
                    padding: UiRect::axes(px(12), px(3)),
                    border_radius: BorderRadius::all(px(3)),
                    ..default()
                },
                BackgroundColor(PLATE),
                // Not empty: it keeps its place, and the warnings below never move.
                text(" ", 22.0, true, AMBER),
                Visibility::Hidden,
            ));
            for (index, size) in [22.0, 16.0].into_iter().enumerate().take(ALERTS) {
                top.spawn(line(Line::Alert(index), size, 12.0));
            }
            top.spawn(line(Line::Prompt, 18.0, 12.0));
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
                    column.spawn((Readout::Engine, flush(), text("", 15.0, true, INK)));
                });
        });

    // Health and systems, above the speed. It grows upwards
    let groove = BackgroundColor(Color::srgba(0.86, 0.96, 0.90, 0.16));
    let bar = |kind: HealthBar| {
        (
            kind,
            Node {
                width: percent(100),
                height: percent(100),
                ..default()
            },
            BackgroundColor(INK),
        )
    };
    commands
        .spawn(corner(Node {
            left: px(34),
            bottom: px(166),
            width: px(240),
            flex_direction: FlexDirection::Column,
            row_gap: px(5),
            padding: UiRect::axes(px(16), px(8)),
            border_radius: BorderRadius::all(px(4)),
            ..default()
        }))
        .insert(BackgroundColor(PLATE))
        .with_children(|panel| {
            panel.spawn((HealthStatus, flush(), text("", 15.0, true, INK)));
            panel
                .spawn((
                    Node {
                        width: percent(100),
                        height: px(7),
                        ..default()
                    },
                    groove,
                ))
                .with_child(bar(HealthBar::Player));
            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(2),
                    // The letters begin below those of the health.
                    margin: UiRect::horizontal(px(-5)),
                    ..default()
                })
                .with_children(|rows| {
                    for index in 0..SYSTEMS {
                        rows.spawn(line(Line::System(index), 13.0, 5.0));
                    }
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

    // Ways out, above the altitude
    commands
        .spawn(corner(Node {
            right: px(34),
            bottom: px(166),
            width: px(240),
            flex_direction: FlexDirection::Column,
            row_gap: px(2),
            ..default()
        }))
        .with_children(|column| {
            for index in 0..WAYS {
                column.spawn(line(Line::Way(index), 13.0, 10.0));
            }
        });

    // Target and notice, bottom centre
    commands
        .spawn(corner(Node {
            width: percent(100),
            bottom: px(30),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(8),
            ..default()
        }))
        .with_children(|bottom| {
            bottom.spawn(line(Line::Radio, 15.0, 12.0));
            bottom
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        padding: UiRect::axes(px(12), px(4)),
                        border_radius: BorderRadius::all(px(3)),
                        ..default()
                    },
                    BackgroundColor(PLATE),
                ))
                .with_children(|plate| {
                    plate.spawn((TargetStatus, text("", 15.0, true, FAINT)));
                    plate
                        .spawn((
                            TargetHealth,
                            Node {
                                width: px(150),
                                height: px(5),
                                margin: UiRect::vertical(px(3)),
                                display: Display::None,
                                ..default()
                            },
                            groove,
                        ))
                        .with_child(bar(HealthBar::Target));
                    plate.spawn((
                        MissileStatus,
                        Node {
                            align_self: AlignSelf::Center,
                            ..flush()
                        },
                        text("", 15.0, true, FAINT),
                    ));
                    plate.spawn((FlareStatus, text("", 15.0, true, FAINT)));
                });
            bottom.spawn((
                Node {
                    max_width: px(620),
                    ..default()
                },
                Readout::Notice,
                text("", 14.0, false, AMBER),
                TextLayout::justify(Justify::Center),
            ));
        });

    // Target bracket. The parent is a point without size that `mark_target` moves around.
    let centred = |size: f32| Node {
        width: px(size),
        height: px(size),
        left: px(-size / 2.0),
        top: px(-size / 2.0),
        ..corner(default())
    };
    commands
        .spawn((
            Bracket,
            corner(default()),
            UiTransform::default(),
            GlobalZIndex(-1),
            Visibility::Hidden,
        ))
        .with_children(|bracket| {
            bracket.spawn((
                BracketFrame,
                Node {
                    border: px(1).all(),
                    ..centred(BRACKET - 10.0)
                },
                BorderColor::all(AMBER),
                Visibility::Hidden,
            ));
            // Each corner lies on a slightly larger dark one, or it would be lost against the sky.
            for (shade, size, width) in [(true, BRACKET + 2.0, 5), (false, BRACKET, 3)] {
                bracket.spawn(centred(size)).with_children(|corners| {
                    for (right, bottom) in
                        [(false, false), (true, false), (false, true), (true, true)]
                    {
                        let line = |on: bool| if on { px(width) } else { px(0) };
                        let edge = |on: bool| if on { px(0) } else { auto() };
                        let mut piece = corners.spawn((
                            corner(Node {
                                width: px(12 + width),
                                height: px(12 + width),
                                left: edge(!right),
                                right: edge(right),
                                top: edge(!bottom),
                                bottom: edge(bottom),
                                border: UiRect {
                                    left: line(!right),
                                    right: line(right),
                                    top: line(!bottom),
                                    bottom: line(bottom),
                                },
                                ..default()
                            }),
                            BorderColor::all(PLATE),
                        ));
                        if !shade {
                            piece.insert((BracketLine, BorderColor::all(INK)));
                        }
                    }
                });
            }
        });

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
             S hold  loop when fast   stick full back\n\
             SPACE + A D   roll       LB + stick\n\
             J F    cannon            B\n\
             K G    next target       RS press\n\
             L V    missile           D-PAD right\n\
             N      next missile      BACK\n\
             M B    flares + chaff    D-PAD left\n\
             BACKSPACE x2   eject     LS press x2\n\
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
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexEnd,
            row_gap: px(8),
            ..default()
        }))
        .with_children(|column| {
            column.spawn((
                EncounterStatus,
                Node {
                    display: Display::None,
                    padding: UiRect::axes(px(14), px(8)),
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                },
                BackgroundColor(PLATE),
                text("", 15.0, true, INK),
                TextLayout::justify(Justify::Right),
            ));
            column.spawn((Readout::Fps, text("", 15.0, false, INK), Visibility::Hidden));
        });

    // Victory, above the middle: the aircraft and what lies ahead of it stay visible
    commands
        .spawn((
            Victory,
            corner(Node {
                width: percent(100),
                top: percent(21),
                justify_content: JustifyContent::Center,
                ..default()
            }),
            Visibility::Hidden,
        ))
        .with_children(|row| {
            row.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(4),
                    padding: UiRect::axes(px(28), px(12)),
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                },
                BackgroundColor(PLATE),
            ))
            .with_children(|plate| {
                plate.spawn(text("ENCOUNTER WON", 38.0, true, INK));
                plate.spawn(text(AGAIN, 16.0, false, INK));
            });
        });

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
    actions: Res<Actions>,
    state: Res<State<GameState>>,
    mode: Res<CameraMode>,
    terrain: Res<Terrain>,
    tuning: Res<Tuning>,
    model: Res<ModelProblem>,
    diagnostics: Res<DiagnosticsStore>,
    encounter: Option<Res<Encounter>>,
    aircraft: Single<(&Shown, &DamageState), With<Player>>,
    mut readouts: Query<(
        &Readout,
        &mut Text,
        &mut TextColor,
        &mut BackgroundColor,
        &mut Visibility,
    )>,
    mut marks: Query<(&CompassMark, &mut UiTransform)>,
    mut lever: Single<(&mut Node, &mut BackgroundColor), (With<ThrottleBar>, Without<Readout>)>,
    mut help: Single<&mut Visibility, (With<Help>, Without<Readout>)>,
    mut banner: Single<&mut Visibility, (With<Banner>, Without<Readout>, Without<Help>)>,
    mut banner_texts: Query<(&BannerText, &mut Text), Without<Readout>>,
) {
    let (aircraft, damage) = *aircraft;
    let heading = aircraft.heading.to_degrees().rem_euclid(360.0);
    for (mark, mut transform) in &mut marks {
        let offset = wrap_angle((mark.0 - heading).to_radians()).to_degrees() * PIXELS_PER_DEGREE;
        transform.set_if_neq(UiTransform::from_translation(Val2::px(offset, 0.0)));
    }

    let ground = terrain
        .height(aircraft.position.x, aircraft.position.z)
        .max(0.0);
    let clearance = aircraft.position.y - ground;
    let fuel = damage.fuel_time(&tuning.combat);
    let burner = aircraft.afterburner > 0.5;

    for (kind, mut text, mut color, mut plate, mut visibility) in &mut readouts {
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
            // The lever still moves, but it does nothing.
            Readout::Engine if fuel == Some(0.0) => ("NO FUEL".into(), RED),
            Readout::Engine if damage.power(&tuning.combat) <= 0.0 => ("NO THRUST".into(), RED),
            Readout::Engine if burner => ("AFTERBURNER".into(), AMBER),
            Readout::Engine => (format!("THR {:.0} %", aircraft.throttle * 100.0), INK),
            Readout::Camera => match *mode {
                CameraMode::Perspective => ("CAMERA: PERSPECTIVE".into(), FAINT),
                CameraMode::Orthographic => ("CAMERA: ORTHOGRAPHIC".into(), FAINT),
            },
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
        let (ink, ground) = paint(tint);
        color.set_if_neq(ink);
        plate.set_if_neq(ground);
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
            "ESC / START   resume\nR / X   restart\nF10   quit\n\nTuning: edit assets/config/tuning.ron, then restart"
                .into(),
        )),
        ending => Some(last_words(*ending, encounter.as_deref())),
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
                body.as_str()
            };
            if text.0 != value {
                text.0 = value.into();
            }
        }
    }
}

/// The screen at the end of a flight: how it has ended, and what that means for the encounter.
fn last_words(ending: GameState, encounter: Option<&Encounter>) -> (&'static str, String) {
    let (title, aircraft) = match ending {
        GameState::Ejected => ("EJECTED", "Pilot safe, aircraft lost"),
        GameState::Recovered => ("RECOVERED", "Aircraft back at the airfield"),
        _ => ("AIRCRAFT LOST", ""),
    };
    let result = encounter.map(|encounter| {
        let destroyed = encounter.enemies() - encounter.left();
        let count = format!("{destroyed} of {} enemies destroyed", encounter.enemies());
        match encounter.stage() {
            // What comes afterwards does not change the result.
            Stage::Won => "The encounter was already won".into(),
            Stage::Aborted => format!("Encounter aborted, {count}"),
            _ => format!("Aircraft lost, {count}"),
        }
    });
    let lost = encounter.is_some_and(|encounter| encounter.stage() == Stage::Lost);
    let title = if lost { "ENCOUNTER LOST" } else { title };
    let mut body = String::new();
    for line in [Some(aircraft.to_string()), result].into_iter().flatten() {
        if !line.is_empty() {
            body += &line;
            body.push('\n');
        }
    }
    if !body.is_empty() {
        body.push('\n');
    }
    (title, body + AGAIN)
}

/// Letters and what is behind them. Light on red is a warning, orange on black a caution, and the words say the same.
fn look(level: Level) -> (TextColor, BackgroundColor) {
    let (ink, plate) = match level {
        Level::Calm => (INK, Color::NONE),
        Level::Caution => (AMBER, CAUTION_PLATE),
        Level::Warning => (INK, WARNING_PLATE),
    };
    (TextColor(ink), BackgroundColor(plate))
}

/// The same for a line with colours of its own that is `RED` when something is wrong.
fn paint(tint: Color) -> (TextColor, BackgroundColor) {
    if tint == RED {
        look(Level::Warning)
    } else {
        (TextColor(tint), BackgroundColor(Color::NONE))
    }
}

/// Systems, warnings and the radio, as `alert` has worked them out, and the ways out from `ending`.
pub fn show_lines(
    time: Res<Time>,
    state: Res<State<GameState>>,
    tuning: Res<Tuning>,
    alerts: Res<Alerts>,
    way: Res<WayOut>,
    player: Single<(&DamageState, &Status, &Shown), With<Player>>,
    mut lines: Query<(
        &Line,
        &mut Text,
        &mut TextColor,
        &mut BackgroundColor,
        &mut Node,
        &mut Visibility,
    )>,
) {
    let t = &tuning.combat;
    let blink = time.elapsed_secs().fract() < 0.6;
    let flying = *state.get() == GameState::Flying;
    let (damage, &status, aircraft) = *player;
    let systems = alert::systems(damage, t);
    let (prompt, ways) = if flying {
        (way.prompt(t), ending::ways(status, aircraft))
    } else {
        default()
    };
    for (line, mut text, mut color, mut plate, mut node, mut visibility) in &mut lines {
        let mut lit = true;
        let content = match *line {
            Line::System(index) => systems.get(index).cloned(),
            Line::Alert(index) => alerts.now().get(index).map(|alert| {
                lit = blink || !alert.blinks();
                (alert.text(damage, t), alert.level())
            }),
            Line::Prompt => prompt.clone().map(|text| (text, Level::Caution)),
            Line::Way(index) => ways.get(index).map(|way| (way.clone(), Level::Caution)),
            Line::Radio => {
                let cue = alerts.radio().filter(|_| flying);
                cue.map(|cue| (format!("RADIO  {}", cue.text()), Level::Calm))
            }
        };
        let display = if content.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        // Without its place, or the next line would jump each time it blinks.
        visibility.set_if_neq(if lit {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let (content, level) = content.unwrap_or((String::new(), Level::Calm));
        if text.0 != content {
            text.0 = content;
        }
        let (ink, mut ground) = look(level);
        if *line == Line::Radio {
            ground = BackgroundColor(PLATE);
        }
        color.set_if_neq(ink);
        plate.set_if_neq(ground);
    }
}

/// Bracket and status line of the chosen target. Runs after the camera, whose view of this very frame
/// it needs. Wherever the target cannot be seen there is no bracket, and the line says where it is.
pub fn mark_target(
    targeting: Res<Targeting>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Transform, &Projection), With<Rig>>,
    aircraft: Single<&Shown, With<Player>>,
    places: Query<&Transform>,
    bracket: Single<(&mut UiTransform, &mut Visibility), (With<Bracket>, Without<BracketFrame>)>,
    mut frame: Single<&mut Visibility, With<BracketFrame>>,
    mut lines: Query<&mut BorderColor, With<BracketLine>>,
    status: Single<(&mut Text, &mut TextColor), With<TargetStatus>>,
) {
    let (mut transform, mut visibility) = bracket.into_inner();
    let (mut text, mut color) = status.into_inner();
    let target = targeting
        .state()
        .and_then(|(target, lock)| Some((places.get(target).ok()?.translation, lock)));
    let Some((position, lock)) = target else {
        visibility.set_if_neq(Visibility::Hidden);
        color.set_if_neq(TextColor(FAINT));
        if text.0 != "NO TARGET" {
            text.0 = "NO TARGET".into();
        }
        return;
    };

    let (word, tint) = match lock {
        Lock::Selected => ("TARGET", INK),
        Lock::Acquiring(_) => ("LOCKING", INK),
        Lock::Locked => ("LOCKED", AMBER),
        Lock::Lost => ("LOCK LOST", INK),
    };
    let way = position - aircraft.position;
    let (view, lens) = *camera;
    let seen = on_screen(view, lens, window.size(), position);
    let line = if seen.is_none() {
        format!("{word}  {}", distance_and_side(way, aircraft.heading))
    } else {
        format!("{word}  {:.1} NM", way.length() / METRES_PER_MILE)
    };
    if text.0 != line {
        text.0 = line;
    }
    color.set_if_neq(TextColor(tint));

    visibility.set_if_neq(if seen.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if let Some(place) = seen {
        let open = match lock {
            Lock::Acquiring(share) => BRACKET_OPEN.lerp(1.0, share),
            Lock::Locked => 1.0,
            Lock::Selected | Lock::Lost => BRACKET_OPEN,
        };
        transform.set_if_neq(UiTransform {
            translation: Val2::new(vw(place.x * 100.0), vh(place.y * 100.0)),
            scale: Vec2::splat(open),
            ..default()
        });
    }
    // Shape and word tell the lock as well as the colour does.
    frame.set_if_neq(if lock == Lock::Locked {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    for mut line in &mut lines {
        line.set_if_neq(BorderColor::all(tint));
    }
}

/// The warning of an attack comes before the first shot and names the side, because most attacks come from
/// outside the picture. A missile in the air counts most, then who fires, then who aims, then the nearest.
pub fn warn_of_attack(
    state: Res<State<GameState>>,
    aircraft: Single<(Entity, &Shown), With<Player>>,
    enemies: Query<(&Pilot, &Transform)>,
    missiles: Query<(&Missile, &Transform)>,
    line: Single<
        (
            &mut Text,
            &mut TextColor,
            &mut BackgroundColor,
            &mut Visibility,
        ),
        With<AttackWarning>,
    >,
) {
    let (mut text, mut color, mut plate, mut visibility) = line.into_inner();
    let (player, aircraft) = *aircraft;
    let attacks = enemies.iter().filter_map(|(pilot, place)| {
        let rank = match (pilot.attack(), pilot.weapon()) {
            (Attack::Fire(_), Weapon::Cannon) => 1,
            (Attack::Aim(_), Weapon::Missile) => 2,
            (Attack::Aim(_), Weapon::Cannon) => 3,
            _ => return None,
        };
        Some((rank, place.translation - aircraft.position))
    });
    let threat = missiles
        .iter()
        .filter(|(missile, _)| missile.chases(player))
        .map(|(missile, _)| (0, missile.position - aircraft.position))
        .chain(attacks)
        .min_by(|a, b| a.0.cmp(&b.0).then(a.1.length().total_cmp(&b.1.length())));
    // Whose flight is over is attacked by nobody, although the enemies may stand still in the middle of it.
    let threat = threat.filter(|_| !state.get().over());
    let Some((rank, way)) = threat else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    let (word, level) = [
        ("MISSILE", Level::Warning),
        ("UNDER FIRE", Level::Warning),
        ("MISSILE LOCK", Level::Caution),
        ("ENEMY AIMING", Level::Caution),
    ][rank];
    let line = format!("{word}  {}", side(way, aircraft.heading));
    if text.0 != line {
        text.0 = line;
    }
    let (ink, ground) = look(level);
    color.set_if_neq(ink);
    plate.set_if_neq(ground);
    visibility.set_if_neq(Visibility::Inherited);
}

/// Health of the player and of the chosen target, and the red edge after a hit. A target that is gone has
/// no health any more, and its bar disappears with it.
pub fn show_health(
    state: Res<State<GameState>>,
    tuning: Res<Tuning>,
    targeting: Res<Targeting>,
    effects: Res<EffectAssets>,
    player: Single<&DamageState, With<Player>>,
    others: Query<&DamageState, Without<Player>>,
    status: Single<
        (&mut Text, &mut TextColor, &mut BackgroundColor),
        (With<HealthStatus>, Without<HealthBar>),
    >,
    mut groove: Single<&mut Node, (With<TargetHealth>, Without<HealthBar>)>,
    mut bars: Query<(&HealthBar, &mut Node, &mut BackgroundColor)>,
    edge: Single<(&mut BackgroundGradient, &mut Visibility), With<HurtEdge>>,
) {
    // In percent.
    let own = player.health() * 100.0 / tuning.combat.player_health;
    let target = targeting
        .state()
        .and_then(|(target, _)| others.get(target).ok())
        .map(|state| state.health() * 100.0 / tuning.combat.enemy_health);

    let (mut text, mut color, mut plate) = status.into_inner();
    // Never 0 as long as the aircraft flies.
    let left = own.ceil();
    // The same limit as for the warning.
    let low = player.condition(Part::Hull, &tuning.combat) >= Some(Condition::Critical);
    let word = if low { "  LOW" } else { "" };
    let line = format!("HEALTH {left:.0} %{word}");
    if text.0 != line {
        text.0 = line;
    }
    let tint = if low { RED } else { INK };
    let (ink, ground) = paint(tint);
    color.set_if_neq(ink);
    plate.set_if_neq(ground);

    let display = if target.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if groove.display != display {
        groove.display = display;
    }
    for (kind, mut node, mut color) in &mut bars {
        let (left, tint) = match kind {
            HealthBar::Player => (own, tint),
            // Little left of an enemy is no reason for an alarm.
            HealthBar::Target => (target.unwrap_or(0.0), INK),
        };
        let width = percent(left.clamp(0.0, 100.0));
        if node.width != width {
            node.width = width;
        }
        color.set_if_neq(BackgroundColor(tint));
    }

    let (mut gradient, mut visibility) = edge.into_inner();
    // Drawn once behind the title, without any colour. Otherwise the graphics card only gets ready for it at
    // the first hit, and is too late for that one.
    if effects.hurt <= 0.0 && *state.get() != GameState::Loading {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    visibility.set_if_neq(Visibility::Inherited);
    let red = |share: f32| HURT_EDGE.with_alpha(share * HURT_EDGE.alpha() * effects.hurt);
    *gradient = RadialGradient::new(
        UiPosition::CENTER,
        RadialGradientShape::FarthestCorner,
        vec![
            ColorStop::new(red(0.0), percent(78)),
            // 100 are the sides of the picture, so this is almost in the corners.
            ColorStop::new(red(1.0), percent(135)),
        ],
    )
    .into();
}

/// Stage and count of the test encounter. Its loss is shown on the crash screen, see `update`.
pub fn show_encounter(
    encounter: Option<Res<Encounter>>,
    state: Res<State<GameState>>,
    status: Single<(&mut Text, &mut Node), With<EncounterStatus>>,
    mut victory: Single<&mut Visibility, With<Victory>>,
) {
    let Some(encounter) = encounter else { return };
    let (mut text, mut node) = status.into_inner();
    if node.display != Display::Flex {
        node.display = Display::Flex;
    }
    let (left, all) = (encounter.left(), encounter.enemies());
    let goal = match encounter.stage() {
        // They are still too far away to be seen without the bracket.
        Stage::Ready if all == 1 => format!("DESTROY THE ENEMY\n{CHOOSE}"),
        Stage::Ready => format!("DESTROY {all} ENEMIES\n{CHOOSE}"),
        Stage::Active => format!("ENEMIES LEFT  {left} OF {all}"),
        Stage::Won => "WON".into(),
        Stage::Lost => "LOST".into(),
        Stage::Aborted => "ABORTED".into(),
    };
    let line = format!("{}\n{goal}", encounter.profile.title());
    if text.0 != line {
        text.0 = line;
    }
    // Not behind the screen of a pause or a crash, which has keys of its own.
    let won = encounter.stage() == Stage::Won && *state.get() == GameState::Flying;
    victory.set_if_neq(if won {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
}

/// The line under the target: the selected missile, how many of it are left, and what is missing for a launch.
/// `READY` means that the button launches one now.
pub fn count_missiles(
    tuning: Res<Tuning>,
    targeting: Res<Targeting>,
    player: Single<(&Rack, &DamageState), With<Player>>,
    status: Single<(&mut Text, &mut TextColor, &mut BackgroundColor), With<MissileStatus>>,
) {
    let (rack, damage) = *player;
    let (mut text, mut color, mut plate) = status.into_inner();
    let locked = targeting.locked().is_some();
    let blind = damage.output(Part::Avionics, &tuning.combat) <= 0.0;
    let (word, tint) = match rack.readiness(locked, damage, &tuning.combat) {
        Readiness::Empty => ("EMPTY", FAINT),
        Readiness::Blocked => ("UNAVAILABLE", RED),
        Readiness::Reloading => ("RELOADING", FAINT),
        Readiness::NoLock if blind => ("AVIONICS OFFLINE", RED),
        // Also the reason, because it is another one for each kind.
        Readiness::NoLock if targeting.state().is_none() => ("NO LOCK", FAINT),
        Readiness::NoLock => match targeting.aim() {
            Aim::Clear => ("LOCKING", INK),
            Aim::Aside => ("NOT AHEAD", FAINT),
            Aim::Far => ("TOO FAR", FAINT),
            Aim::Hidden => ("NO SIGHT", FAINT),
            // Caught above.
            Aim::Blind => ("AVIONICS OFFLINE", RED),
        },
        Readiness::Ready => ("READY", AMBER),
    };
    let (name, left) = rack.selected().map_or_else(
        || ("MISSILES".into(), 0),
        |(kind, left)| (tuning.profiles.missile(kind).label(), left),
    );
    let line = format!("{name} {left}  {word}");
    if text.0 != line {
        text.0 = line;
    }
    let (ink, ground) = paint(tint);
    color.set_if_neq(ink);
    plate.set_if_neq(ground);
}

/// The line under the missiles. It names the button as long as a missile is on its way to the player.
pub fn count_flares(
    player: Single<(Entity, &Dispenser), With<Player>>,
    missiles: Query<&Missile>,
    status: Single<(&mut Text, &mut TextColor), With<FlareStatus>>,
) {
    let (player, dispenser) = *player;
    let (mut text, mut color) = status.into_inner();
    let chased = missiles.iter().any(|missile| missile.chases(player));
    let (word, tint) = match (dispenser.left(), dispenser.ready()) {
        (0, _) => ("EMPTY", FAINT),
        (_, false) => ("RELOADING", FAINT),
        (_, true) if chased => ("M / B / D-PAD LEFT", AMBER),
        (_, true) => ("READY", FAINT),
    };
    let line = format!("FLARES {}  {word}", dispenser.left());
    if text.0 != line {
        text.0 = line;
    }
    color.set_if_neq(TextColor(tint));
}

/// Where this point is in the picture, as shares of its width and height from the top left corner.
/// `None` beside the picture and behind the camera.
fn on_screen(view: &Transform, lens: &Projection, size: Vec2, point: Vec3) -> Option<Vec2> {
    // A minimised window has no size. After a change of the view the shape of the picture is only known
    // to Bevy one frame later, so it is worked out here.
    if size.min_element() <= 0.0 {
        return None;
    }
    let mut lens = lens.clone();
    lens.update(size.x, size.y);
    let clip = lens.get_clip_from_view() * view.to_matrix().inverse() * point.extend(1.0);
    let place = clip.xyz() / clip.w;
    let inside = place.xy().abs().max_element() <= 1.0;
    // Depth runs from 1 at the front to 0 far away. Behind the camera it is outside of that.
    (inside && (0.0..=1.0).contains(&place.z))
        .then(|| Vec2::new(0.5 + place.x / 2.0, 0.5 - place.y / 2.0))
}

/// How far away something is, and which way to turn towards it.
pub fn distance_and_side(way: Vec3, heading: f32) -> String {
    let miles = way.length() / METRES_PER_MILE;
    format!("{miles:.1} NM  {}", side(way, heading))
}

/// Which way to turn towards something out of sight.
fn side(way: Vec3, heading: f32) -> &'static str {
    let off = wrap_angle(way.x.atan2(-way.z) - heading).to_degrees();
    match off {
        -45.0..=45.0 => "AHEAD",
        45.0..=135.0 => "RIGHT",
        -135.0..=-45.0 => "LEFT",
        _ => "BEHIND",
    }
}

#[cfg(test)]
mod tests {
    use bevy::camera::ScalingMode;

    use super::*;
    use crate::combat::{
        Team,
        tests::{Fight, PLACE},
    };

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

    /// Contrast as in WCAG 2, in front of the brightest things of the world. 3 is enough for large or bold letters and
    /// for what is only looked at now and then, 4.5 for the values themselves.
    #[test]
    fn instruments_can_be_read_in_front_of_clouds_and_snow() {
        let over = |top: Color, ground: Vec3| {
            let top = top.to_linear();
            ground.lerp(top.to_vec3(), top.alpha)
        };
        let light = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722)) + 0.05;
        // Measured in pictures: a cloud in the sun, snow, surf.
        for (what, r, g, b) in [
            ("cloud", 234, 233, 232),
            ("snow", 240, 240, 240),
            ("foam", 220, 224, 227),
        ] {
            let ground = Color::srgb_u8(r, g, b).to_linear().to_vec3();
            let plate = over(PLATE, ground);
            for (ink, least) in [(INK, 4.5), (AMBER, 3.0), (FAINT, 3.0)] {
                let contrast = light(over(ink, plate)) / light(plate);
                assert!(contrast > least, "{contrast:.1} for {ink:?} over {what}");
            }
        }
    }

    /// A camera at the origin that looks north, and what of the point it sees.
    fn seen(lens: &Projection, point: Vec3) -> Option<Vec2> {
        on_screen(&Transform::IDENTITY, lens, Vec2::new(1600.0, 900.0), point)
    }

    #[test]
    fn a_point_is_found_in_the_picture_and_nowhere_else() {
        // The shape of the picture is not known to these cameras yet, as after a change of the view.
        let perspective = Projection::Perspective(PerspectiveProjection {
            fov: 60_f32.to_radians(),
            near: 1.0,
            ..default()
        });
        let overview = Projection::Orthographic(OrthographicProjection {
            near: 120.0,
            far: 9000.0,
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: 220.0,
            },
            ..OrthographicProjection::default_3d()
        });
        // Half the height of the picture in metres, 1000 m away.
        for (lens, half) in [
            (perspective, 1000.0 * 30_f32.to_radians().tan()),
            (overview, 110.0),
        ] {
            let at = |x: f32, y: f32| Vec3::new(x * half * 16.0 / 9.0, y * half, -1000.0);
            for (x, y) in [
                (0.0, 0.0),
                (0.5, 0.0),
                (0.0, 0.5),
                (-0.99, -0.99),
                (0.99, 0.99),
            ] {
                let place = seen(&lens, at(x, y)).unwrap();
                let expected = Vec2::new(0.5 + x / 2.0, 0.5 - y / 2.0);
                assert!(place.distance(expected) < 1e-3, "{place} for {x}, {y}");
            }
            for (x, y) in [
                (1.01, 0.0),
                (-1.01, 0.0),
                (0.0, 1.01),
                (0.0, -1.01),
                (40.0, 40.0),
            ] {
                assert_eq!(seen(&lens, at(x, y)), None, "{x}, {y}");
            }
            // Behind the camera, straight and to the side, and exactly in it.
            for point in [Vec3::Z * 1000.0, Vec3::new(3.0, 5.0, 1000.0), Vec3::ZERO] {
                assert_eq!(seen(&lens, point), None, "{point}");
            }
            let nothing = on_screen(&Transform::IDENTITY, &lens, Vec2::ZERO, at(0.0, 0.0));
            assert_eq!(nothing, None, "minimised window");
        }
    }

    #[test]
    fn the_status_names_the_way_to_a_target_out_of_sight() {
        for heading in [0.0, 1.0, 3.0, -2.5] {
            let way = |off: f32| Quat::from_rotation_y(-heading - off.to_radians()) * Vec3::NEG_Z;
            for (off, name) in [
                (0.0, "AHEAD"),
                (-40.0, "AHEAD"),
                (90.0, "RIGHT"),
                (-90.0, "LEFT"),
                (170.0, "BEHIND"),
                (-170.0, "BEHIND"),
            ] {
                assert_eq!(side(way(off) * 800.0, heading), name, "{off} at {heading}");
            }
        }
    }

    impl Fight {
        fn status(&mut self) -> String {
            let world = self.game.app.world_mut();
            let mut texts = world.query_filtered::<&Text, With<TargetStatus>>();
            texts.single(world).unwrap().0.clone()
        }

        pub fn missile_status(&mut self) -> String {
            let world = self.game.app.world_mut();
            let mut texts = world.query_filtered::<&Text, With<MissileStatus>>();
            texts.single(world).unwrap().0.clone()
        }

        /// Place of the bracket as shares of the picture, and its size. `None` if it is hidden.
        fn bracket(&mut self) -> Option<(Vec2, f32)> {
            let world = self.game.app.world_mut();
            let mut brackets = world.query_filtered::<(&UiTransform, &Visibility), With<Bracket>>();
            let (transform, visibility) = brackets.single(world).unwrap();
            let Val2 {
                x: Val::Vw(x),
                y: Val::Vh(y),
            } = transform.translation
            else {
                panic!("{:?}", transform.translation);
            };
            (*visibility != Visibility::Hidden)
                .then_some((Vec2::new(x, y) / 100.0, transform.scale.x))
        }

        fn frame_is_closed(&mut self) -> bool {
            let world = self.game.app.world_mut();
            let mut frames = world.query_filtered::<&Visibility, With<BracketFrame>>();
            *frames.single(world).unwrap() != Visibility::Hidden
        }
    }

    impl Fight {
        /// The line of the player, and the length of both bars in percent. `None` for a hidden one.
        fn health_shown(&mut self) -> (String, f32, Option<f32>) {
            let world = self.game.app.world_mut();
            let mut line = world.query_filtered::<&Text, With<HealthStatus>>();
            let line = line.single(world).unwrap().0.clone();
            let mut bars = world.query::<(&HealthBar, &Node)>();
            let mut length = |wanted: HealthBar| {
                let mut found = bars.iter(world).filter(|(kind, _)| **kind == wanted);
                match found.next().unwrap().1.width {
                    Val::Percent(share) => share,
                    other => panic!("{other:?}"),
                }
            };
            let (own, target) = (length(HealthBar::Player), length(HealthBar::Target));
            let mut groove = world.query_filtered::<&Node, With<TargetHealth>>();
            let there = groove.single(world).unwrap().display != Display::None;
            (line, own, there.then_some(target))
        }

        fn edge(&mut self) -> bool {
            let world = self.game.app.world_mut();
            let mut edge = world.query_filtered::<&Visibility, With<HurtEdge>>();
            *edge.single(world).unwrap() != Visibility::Hidden
        }
    }

    #[test]
    fn health_of_the_player_and_of_the_target_are_shown() {
        let mut fight = Fight::new();
        let (player, enemy) = (fight.player, fight.enemy());
        let shown = |line: &str, own, target| (line.to_string(), own, target);
        assert_eq!(fight.health_shown(), shown("HEALTH 100 %", 100.0, None));
        assert!(!fight.edge());
        fight.request(enemy, Team::Enemy, player, 8.0);
        fight.game.frames(1);
        assert_eq!(fight.health_shown(), shown("HEALTH 92 %", 92.0, None));
        assert!(fight.edge());
        fight.game.fly(1.0);
        assert!(!fight.edge());
        fight.request(enemy, Team::Enemy, player, 62.0);
        fight.game.frames(1);
        assert_eq!(fight.health_shown(), shown("HEALTH 30 %  LOW", 30.0, None));
        // Alive is never zero.
        fight.request(enemy, Team::Enemy, player, 29.9);
        fight.game.frames(1);
        assert_eq!(fight.health_shown().0, "HEALTH 1 %  LOW");

        fight.game.place(PLACE + Vec3::Z * 1500.0, 0.0, 190.0);
        fight.game.tap(KeyCode::KeyK);
        fight.game.frames(1);
        assert_eq!(fight.health_shown().2, Some(100.0));
        fight.request(player, Team::Player, enemy, 40.0);
        fight.game.frames(1);
        let (_, own, target) = fight.health_shown();
        assert!(own < 1.0 && target == Some(60.0), "{own}, {target:?}");
        // Gone, by a shot and by somebody else.
        fight.request(player, Team::Player, enemy, 60.0);
        fight.game.frames(1);
        assert_eq!(fight.health_shown().2, None);
        fight.game.tap(KeyCode::KeyR);
        assert_eq!(fight.health_shown(), shown("HEALTH 100 %", 100.0, None));
        fight.game.place(PLACE + Vec3::Z * 1500.0, 0.0, 190.0);
        fight.game.tap(KeyCode::KeyK);
        assert_eq!(fight.health_shown().2, Some(100.0));
        let enemy = fight.enemy();
        fight.game.app.world_mut().despawn(enemy);
        fight.game.frames(1);
        assert_eq!(fight.health_shown().2, None);

        fight.request(Entity::PLACEHOLDER, Team::Enemy, player, 500.0);
        fight.game.frames(1);
        assert_eq!(fight.health_shown(), shown("HEALTH 0 %  LOW", 0.0, None));
        fight.game.tap(KeyCode::KeyR);
        assert!(!fight.edge());

        // Behind the title it is drawn without any colour, so that the first hit finds it ready.
        let mut next = fight.game.app.world_mut().resource_mut::<NextState<_>>();
        next.set(GameState::Loading);
        fight.game.frames(1);
        assert!(fight.edge());
        let world = fight.game.app.world_mut();
        let mut edge = world.query_filtered::<&BackgroundGradient, With<HurtEdge>>();
        let Gradient::Radial(edge) = &edge.single(world).unwrap().0[0] else {
            panic!("a radial gradient");
        };
        assert!(edge.stops.iter().all(|stop| stop.color.alpha() == 0.0));
    }

    #[test]
    fn missiles_are_counted_and_ready_means_ready() {
        let mut fight = Fight::new();
        assert_eq!(fight.missile_status(), "SIDEWINDER 2  NO LOCK");
        fight.every_missile(|missile| missile.damage = 1.0);
        fight.game.place(PLACE + Vec3::Z * 2800.0, 0.0, 190.0);
        fight.game.tap(KeyCode::KeyK);
        fight.game.fly(0.5);
        assert_eq!(fight.missile_status(), "SIDEWINDER 2  LOCKING");
        // The button names what would leave now, and each kind locks on for itself.
        for name in ["SPARROW 3", "PHOENIX 2", "SIDEWINDER 2"] {
            fight.game.tap(KeyCode::KeyN);
            assert_eq!(fight.missile_status(), format!("{name}  LOCKING"));
        }
        fight.game.frames(1);
        // Pressed in every second frame, one leaves exactly when it was announced.
        let mut launched = Vec::new();
        for _ in 0..60 * 13 / 2 {
            let before = fight.missile_status();
            fight.game.tap(KeyCode::KeyL);
            let after = fight.missile_status();
            let [was, is] = [&before, &after].map(|line| line.split("  ").next().unwrap());
            let empty = was == "PHOENIX 1";
            if was != is {
                assert!(after.ends_with(if empty { "EMPTY" } else { "RELOADING" }));
                // The time may also be up in the very frame of the press.
                launched.push(was.to_string());
            } else {
                assert!(!before.ends_with("READY"), "{before} -> {after}");
            }
            fight.game.frames(1);
        }
        // After the last one of a kind the next kind follows by itself.
        let kinds = [("SIDEWINDER", 2), ("SPARROW", 3), ("PHOENIX", 2)];
        let expected = kinds
            .into_iter()
            .flat_map(|(name, count)| (1..=count).rev().map(move |left| format!("{name} {left}")));
        assert_eq!(launched, expected.collect::<Vec<_>>());
        assert_eq!(fight.missile_status(), "MISSILES 0  EMPTY");
        fight.game.tap(KeyCode::KeyR);
        fight.game.frames(1);
        assert_eq!(fight.missile_status(), "SIDEWINDER 2  NO LOCK");
    }

    #[test]
    fn the_line_says_why_there_is_no_lock() {
        let mut fight = Fight::new();
        let target = fight.enemy();
        fight.game.tap(KeyCode::KeyK);
        let mut look = |way: Vec3, ground: f32| {
            fight.game.app.insert_resource(Terrain::flat(ground));
            fight.game.place(PLACE + Vec3::Y * 200.0, 0.0, 190.0);
            fight.put(target, PLACE + Vec3::Y * 200.0 + way);
            fight.game.fly(0.4);
            let line = fight.missile_status();
            line.strip_prefix("SIDEWINDER 2  ").unwrap().to_string()
        };
        assert_eq!(look(Vec3::Z * 1000.0, 0.0), "NOT AHEAD");
        assert_eq!(look(Vec3::NEG_Z * 4000.0, 0.0), "TOO FAR");
        assert_eq!(look(Vec3::NEG_Z * 1500.0, 0.0), "LOCKING");
        assert_eq!(look(Vec3::Z * 1000.0, 0.0), "NOT AHEAD");
        // It is in a valley.
        let valley = Vec3::new(0.0, -300.0, -1500.0);
        assert_eq!(look(valley, PLACE.y), "NO SIGHT");
        // What is too far for one kind may be near enough for the next.
        assert_eq!(look(Vec3::NEG_Z * 3500.0, 0.0), "TOO FAR");
        fight.game.tap(KeyCode::KeyN);
        fight.game.frames(1);
        assert_eq!(fight.missile_status(), "SPARROW 3  LOCKING");
    }

    #[test]
    fn flares_are_counted_and_the_button_is_named_when_it_matters() {
        let mut fight = Fight::new();
        let status = |fight: &mut Fight| {
            let world = fight.game.app.world_mut();
            let mut line = world.query_filtered::<(&Text, &TextColor), With<FlareStatus>>();
            let (text, color) = line.single(world).unwrap();
            (text.0.clone(), color.0 == AMBER)
        };
        let calm = |line: &str| (line.to_string(), false);
        assert_eq!(status(&mut fight), calm("FLARES 8  READY"));
        for left in (0..8).rev() {
            fight.game.tap(KeyCode::KeyM);
            let word = if left == 0 { "EMPTY" } else { "RELOADING" };
            assert_eq!(status(&mut fight), calm(&format!("FLARES {left}  {word}")));
            fight.game.fly(2.1);
            let word = if left == 0 { "EMPTY" } else { "READY" };
            assert_eq!(status(&mut fight), calm(&format!("FLARES {left}  {word}")));
        }
        fight.chased_from(1500.0);
        fight.game.frames(1);
        assert_eq!(
            status(&mut fight),
            calm("FLARES 0  EMPTY"),
            "no use to press"
        );
        fight.game.tap(KeyCode::KeyR);
        fight.game.frames(1);
        assert_eq!(status(&mut fight), calm("FLARES 8  READY"));

        fight.chased_from(700.0);
        fight.game.frames(1);
        let named = ("FLARES 8  M / B / D-PAD LEFT".to_string(), true);
        assert_eq!(status(&mut fight), named);
        fight.game.tap(KeyCode::KeyM);
        assert_eq!(status(&mut fight), calm("FLARES 7  RELOADING"));
        fight.game.fly(2.1);
        assert_eq!(status(&mut fight), calm("FLARES 7  READY"), "it was fooled");
    }

    #[test]
    fn bracket_and_status_follow_the_target_in_both_views() {
        let mut fight = Fight::new();
        assert_eq!(fight.status(), "NO TARGET");
        assert!(!fight.frame_is_closed());
        let target = fight.enemy();
        let start = PLACE + Vec3::Z * 1500.0;
        fight.game.place(start, 0.0, 190.0);
        fight.game.fly(0.5);
        fight.game.tap(KeyCode::KeyK);
        fight.game.frames(2);
        assert_eq!(fight.status(), "LOCKING  0.8 NM");
        let (place, size) = fight.bracket().unwrap();
        assert!((place.x - 0.5).abs() < 0.01 && (0.2..0.5).contains(&place.y));
        assert!(size > 1.8 && !fight.frame_is_closed());
        fight.game.fly(0.4);
        let closer = fight.bracket().unwrap().1;
        assert!(closer < size && closer > 1.0);
        fight.game.fly(0.5);
        assert_eq!(fight.status(), "LOCKED  0.7 NM");
        assert_eq!(fight.bracket().unwrap().1, 1.0);
        assert!(fight.frame_is_closed());

        // Far ahead it is outside the overview. The change shows in the same frame, in a pause as well.
        fight.game.tap(KeyCode::Escape);
        fight.game.tap(KeyCode::KeyC);
        assert_eq!(fight.bracket(), None);
        assert_eq!(fight.status(), "LOCKED  0.7 NM  AHEAD");
        fight.game.tap(KeyCode::KeyC);
        assert!(fight.bracket().is_some());
        assert_eq!(fight.status(), "LOCKED  0.7 NM");
        fight.game.tap(KeyCode::KeyC);
        fight.game.tap(KeyCode::Escape);
        // Close ahead it is inside.
        let position = fight.game.flight().position;
        fight.put(target, position + Vec3::NEG_Z * 60.0);
        fight.game.frames(1);
        let (place, _) = fight.bracket().unwrap();
        assert!((place.x - 0.5).abs() < 0.02, "{place}");
        fight.game.tap(KeyCode::KeyC);

        // Beside and behind: no bracket in the middle of the picture, and no closed frame.
        for (way, side) in [
            (Vec3::X, "RIGHT"),
            (Vec3::NEG_X, "LEFT"),
            (Vec3::Z, "BEHIND"),
        ] {
            let position = fight.game.flight().position;
            fight.put(target, position + way * 1000.0);
            fight.game.fly(0.5);
            assert_eq!(fight.bracket(), None);
            assert!(fight.status().ends_with(side), "{}", fight.status());
            assert!(fight.status().starts_with("LOCK LOST"));
            assert!(!fight.frame_is_closed());
        }
        fight.game.app.world_mut().despawn(target);
        fight.game.frames(2);
        assert_eq!(
            (fight.status(), fight.bracket()),
            ("NO TARGET".into(), None)
        );
    }

    #[test]
    fn the_bracket_stays_on_the_target_through_turns_climbs_and_loops() {
        let mut fight = Fight::new();
        fight.game.tap(KeyCode::KeyK);
        let mut shown = 0;
        for keys in [
            vec![KeyCode::KeyD],
            vec![KeyCode::KeyA, KeyCode::KeyS],
            vec![KeyCode::KeyS, KeyCode::ShiftLeft],
            vec![KeyCode::KeyD, KeyCode::KeyW],
        ] {
            fight.game.hold(&keys);
            for _ in 0..100 {
                fight.game.frames(1);
                let world = fight.game.app.world_mut();
                let mut cameras = world.query_filtered::<(&Transform, &Projection), With<Rig>>();
                let (view, lens) = cameras.single(world).unwrap();
                // The other way round: the direction in which the camera sees the target.
                let way = view.rotation.inverse() * (PLACE - view.translation);
                let Projection::Perspective(lens) = lens else {
                    panic!("perspective view expected");
                };
                let half = (lens.fov / 2.0).tan();
                let share = Vec2::new(way.x / (half * 16.0 / 9.0), way.y / half) / -way.z;
                let visible = way.z < 0.0 && share.abs().max_element() <= 1.0;
                let bracket = fight.bracket();
                assert_eq!(bracket.is_some(), visible, "{share}");
                if let Some((place, _)) = bracket {
                    let expected = Vec2::new(0.5 + share.x / 2.0, 0.5 - share.y / 2.0);
                    assert!(place.distance(expected) < 1e-3, "{place}, {expected}");
                    shown += 1;
                }
            }
            fight.game.release(&keys);
        }
        assert!(
            (40..360).contains(&shown),
            "both cases, shown {shown} times"
        );
    }
}
