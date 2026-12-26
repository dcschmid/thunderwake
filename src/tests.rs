//! The whole game flow: pause, restart, crash, camera switch and instruments, driven by key presses.

use std::{f32::consts::FRAC_PI_2, time::Duration};

use bevy::{
    diagnostic::DiagnosticsStore,
    input::{
        ButtonState, InputPlugin,
        gamepad::{
            GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent,
            RawGamepadButtonChangedEvent, RawGamepadEvent,
        },
        keyboard::{Key, KeyboardInput, NativeKey},
    },
    state::app::StatesPlugin,
    time::TimeUpdateStrategy,
    window::PrimaryWindow,
};

use super::*;
use crate::{
    aircraft::{Aircraft, ModelProblem, Pose},
    camera::CameraMode,
    combat::{Team, tests::equipped},
    flight::{FEET, KNOTS, Shown},
    hud::Readout,
    input::Controls,
    missile::Rack,
    target::Targeting,
    terrain::Terrain,
};

/// The game from the key press to camera and instruments, without window and GPU: real input
/// events, game states, fixed ticks. The world is a flat sea.
pub struct Session {
    pub app: App,
    window: Entity,
    pub fps: f64,
}

/// What the player sees of the flight.
#[derive(PartialEq, Debug, Clone)]
pub struct Picture {
    aircraft: Transform,
    camera: Transform,
    texts: Vec<String>,
}

impl Session {
    pub fn new() -> Self {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            InputPlugin,
            AssetPlugin::default(),
        ))
        .init_asset::<Font>()
        .init_asset::<WorldAsset>()
        .init_asset::<Mesh>()
        .init_asset::<environment::PuffMaterial>()
        .init_asset::<AudioSource>();
        states(&mut app);
        flight::plugin(&mut app);
        combat::plugin(&mut app);
        app.init_resource::<Tuning>()
            .init_resource::<Controls>()
            .init_resource::<Actions>()
            .init_resource::<CameraMode>()
            .init_resource::<Aircraft>()
            .init_resource::<ModelProblem>()
            .init_resource::<DiagnosticsStore>()
            .init_resource::<effects::EffectAssets>()
            .init_resource::<wear::WearAssets>()
            .insert_resource(Terrain::flat(0.0))
            .add_systems(Startup, (camera::setup, hud::setup, sound::setup))
            .add_systems(
                PreUpdate,
                input::read_input.after(bevy::input::InputSystems),
            )
            .add_systems(
                Update,
                (
                    camera::toggle_mode,
                    flight::show,
                    camera::follow,
                    (stores::hang, wear::show, wear::smoke, wear::shed).chain(),
                    effects::explode,
                    effects::draw_missiles,
                    effects::draw_decoys,
                    effects::update_trails,
                    effects::flash,
                    effects::update_explosions,
                    (alert::update, hud::update, hud::show_lines).chain(),
                    hud::mark_target,
                    hud::count_missiles,
                    hud::count_flares,
                    hud::warn_of_attack,
                    hud::show_health,
                    hud::show_encounter,
                    sound::update,
                    sound::play,
                )
                    .chain()
                    .after(change_state),
            );
        let start = FlightState::start(&Tuning::load(Aircraft::F14).flight);
        app.world_mut().spawn((
            Player,
            Shown::new(&start),
            Pose::default(),
            start,
            equipped(Team::Player, &Tuning::default()),
            Transform::default(),
            Visibility::default(),
        ));
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Flying);
        let window = Window {
            resolution: (1280, 720).into(),
            ..default()
        };
        let window = app.world_mut().spawn((window, PrimaryWindow)).id();
        let mut session = Self {
            app,
            window,
            fps: 60.0,
        };
        session.frames(3);
        session
    }

    pub fn frames(&mut self, count: usize) {
        for _ in 0..count {
            self.app
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                    1.0 / self.fps,
                )));
            self.app.update();
        }
    }

    pub fn fly(&mut self, seconds: f64) {
        self.frames((seconds * self.fps).round() as usize);
    }

    fn key(&mut self, key_code: KeyCode, pressed: bool) {
        let window = self.window;
        self.app.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key: Key::Unidentified(NativeKey::Unidentified),
            state: if pressed {
                ButtonState::Pressed
            } else {
                ButtonState::Released
            },
            text: None,
            repeat: false,
            window,
        });
    }

    pub fn hold(&mut self, keys: &[KeyCode]) {
        keys.iter().for_each(|&key| self.key(key, true));
    }

    pub fn release(&mut self, keys: &[KeyCode]) {
        keys.iter().for_each(|&key| self.key(key, false));
    }

    /// Pressed for exactly one frame.
    pub fn tap(&mut self, key: KeyCode) {
        self.key(key, true);
        self.frames(1);
        self.key(key, false);
    }

    fn connect(&mut self, pad: Entity, connection: GamepadConnection) {
        self.app
            .world_mut()
            .write_message(GamepadConnectionEvent::new(pad, connection));
        self.frames(1);
    }

    fn plug_in(&mut self) -> Entity {
        let pad = self.app.world_mut().spawn_empty().id();
        let connected = GamepadConnection::Connected {
            name: "test pad".into(),
            vendor_id: None,
            product_id: None,
        };
        self.connect(pad, connected);
        pad
    }

    fn button(&mut self, pad: Entity, button: GamepadButton, value: f32) {
        self.app.world_mut().write_message(RawGamepadEvent::Button(
            RawGamepadButtonChangedEvent::new(pad, button, value),
        ));
    }

    fn stick(&mut self, pad: Entity, x: f32, y: f32) {
        for (axis, value) in [(GamepadAxis::LeftStickX, x), (GamepadAxis::LeftStickY, y)] {
            self.app.world_mut().write_message(RawGamepadEvent::Axis(
                RawGamepadAxisChangedEvent::new(pad, axis, value),
            ));
        }
    }

    /// Puts the aircraft somewhere, with nothing left of the flight before.
    pub fn place(&mut self, position: Vec3, heading: f32, speed: f32) {
        let state = FlightState::at(
            position,
            heading,
            speed,
            &Tuning::load(Aircraft::F14).flight,
        );
        let world = self.app.world_mut();
        *world
            .query_filtered::<&mut FlightState, With<Player>>()
            .single_mut(world)
            .unwrap() = state;
    }

    pub fn flight(&mut self) -> FlightState {
        let world = self.app.world_mut();
        world
            .query_filtered::<&FlightState, With<Player>>()
            .single(world)
            .unwrap()
            .clone()
    }

    pub fn state(&self) -> GameState {
        *self.app.world().resource::<State<GameState>>().get()
    }

    fn mode(&self) -> CameraMode {
        *self.app.world().resource::<CameraMode>()
    }

    /// What these lines of the instruments say now, without the empty ones.
    pub fn lines(&mut self, wanted: impl Fn(&hud::Line) -> bool) -> Vec<String> {
        let world = self.app.world_mut();
        let mut lines = world.query::<(&hud::Line, &Text, &Node)>();
        let shown = lines.iter(world).filter(|(line, _, node)| {
            let there = node.display != Display::None;
            there && wanted(line)
        });
        let mut shown: Vec<_> = shown.map(|(line, text, _)| (*line, &text.0)).collect();
        shown.sort_by_key(|(line, _)| *line);
        shown.into_iter().map(|(_, text)| text.clone()).collect()
    }

    /// The warnings in the middle of the picture, the most urgent first.
    pub fn warnings(&mut self) -> Vec<String> {
        self.lines(|line| matches!(line, hud::Line::Alert(_)))
    }

    pub fn text(&mut self, wanted: Readout) -> String {
        let world = self.app.world_mut();
        let mut texts = world.query::<(&Readout, &Text)>();
        let (_, text) = texts
            .iter(world)
            .find(|(kind, _)| **kind == wanted)
            .unwrap();
        text.0.clone()
    }

    /// Title of the pause or crash screen, if one is shown.
    pub fn screen(&mut self) -> Option<String> {
        let world = self.app.world_mut();
        let mut banner = world.query_filtered::<&Visibility, With<hud::Banner>>();
        if *banner.single(world).unwrap() == Visibility::Hidden {
            return None;
        }
        let mut texts = world.query::<(&hud::BannerText, &Text)>();
        texts
            .iter(world)
            .find(|(kind, _)| matches!(kind, hud::BannerText::Title))
            .map(|(_, text)| text.0.clone())
    }

    fn picture(&mut self) -> Picture {
        let world = self.app.world_mut();
        let aircraft = *world
            .query_filtered::<&Transform, With<Player>>()
            .single(world)
            .unwrap();
        let camera = *world
            .query_filtered::<&Transform, With<camera::Rig>>()
            .single(world)
            .unwrap();
        let mut texts = world.query::<(&Readout, &Text)>();
        let texts = texts
            .iter(world)
            .filter(|(kind, _)| **kind != Readout::Fps)
            .map(|(_, text)| text.0.clone())
            .collect::<Vec<_>>();
        let texts = [texts, self.lines(|_| true)].concat();
        Picture {
            aircraft,
            camera,
            texts,
        }
    }

    pub fn entities(&mut self) -> usize {
        let world = self.app.world_mut();
        world.query::<Entity>().iter(world).count()
    }

    /// Dives into the sea with the afterburner lit. The keys stay pressed.
    pub fn crash(&mut self) {
        self.place(Vec3::new(500.0, 120.0, 900.0), 2.0, 285.0);
        self.hold(&[KeyCode::KeyW, KeyCode::KeyA, KeyCode::ShiftLeft]);
        for _ in 0..240 {
            self.frames(1);
            if self.state() == GameState::Crashed {
                return;
            }
        }
        panic!("no crash");
    }

    /// A fresh flight in every respect: state, picture, instruments, screen.
    pub fn assert_fresh(&mut self, fresh: &Picture, how: &str) {
        let start = FlightState::start(&Tuning::load(Aircraft::F14).flight);
        assert_eq!(self.flight(), start, "{how}");
        assert_eq!(self.state(), GameState::Flying, "{how}");
        assert_eq!(self.screen(), None, "{how}");
        let picture = self.picture();
        assert_eq!(picture.texts, fresh.texts, "{how}");
        assert_eq!(picture.aircraft, fresh.aircraft, "{how}");
        let moved = picture
            .camera
            .translation
            .distance(fresh.camera.translation);
        let turned = picture.camera.rotation.angle_between(fresh.camera.rotation);
        assert!(
            moved < 0.05 && turned < 0.001,
            "{how}: camera {moved} m, {turned}"
        );
    }
}

/// The very first picture of a flight, as every restart has to show it.
pub fn fresh() -> Picture {
    let mut session = Session::new();
    session.tap(KeyCode::KeyR);
    session.picture()
}

const FLYING_KEYS: [KeyCode; 4] = [
    KeyCode::KeyS,
    KeyCode::KeyD,
    KeyCode::KeyE,
    KeyCode::ShiftLeft,
];

#[test]
fn a_restart_is_complete_from_every_situation() {
    let fresh = fresh();
    type Before = fn(&mut Session);
    let situations: [(&str, Before); 6] = [
        ("full turn and climb with afterburner", |s| {
            s.hold(&FLYING_KEYS);
            s.fly(3.0);
            assert!(s.flight().afterburner > 0.9 && s.flight().climb > 0.5);
        }),
        ("loop", |s| {
            s.hold(&[KeyCode::KeyS, KeyCode::ShiftLeft]);
            s.fly(2.5);
            assert!(s.flight().looping());
        }),
        ("pause in a turn", |s| {
            s.hold(&FLYING_KEYS);
            s.fly(1.0);
            s.tap(KeyCode::Escape);
            s.fly(0.5);
            assert_eq!(s.state(), GameState::Paused);
        }),
        ("turning back at the edge of the map", |s| {
            s.place(Vec3::new(0.0, 600.0, 11_400.0), std::f32::consts::PI, 285.0);
            s.fly(1.0);
            assert!(s.flight().leaving_area);
            assert_eq!(s.warnings(), ["LEAVING AREA - TURNING BACK"]);
        }),
        ("paused at the edge of the map", |s| {
            s.place(Vec3::new(0.0, 600.0, 11_400.0), std::f32::consts::PI, 285.0);
            s.fly(1.0);
            s.tap(KeyCode::Escape);
            s.fly(0.5);
        }),
        ("crash with afterburner", |s| {
            s.crash();
            s.fly(1.0);
        }),
    ];
    for (name, before) in situations {
        let mut session = Session::new();
        before(&mut session);
        session.tap(KeyCode::KeyR);
        session.assert_fresh(&fresh, name);
    }
}

#[test]
fn controls_held_through_a_restart_wait_until_they_are_released() {
    let start = FlightState::start(&Tuning::load(Aircraft::F14).flight);
    for crashed in [false, true] {
        let mut s = Session::new();
        let held = [
            KeyCode::KeyW,
            KeyCode::KeyA,
            KeyCode::KeyE,
            KeyCode::ShiftLeft,
            KeyCode::Space,
        ];
        if crashed {
            s.crash();
        }
        s.hold(&held);
        s.fly(0.2);
        // Twice, because the second restart must not take the ignored keys for released ones.
        for _ in 0..2 {
            s.tap(KeyCode::KeyR);
            s.fly(1.0);
            let f = s.flight();
            assert_eq!(
                (f.heading, f.position.y, f.speed, f.throttle, f.afterburner),
                (0.0, start.position.y, start.speed, start.throttle, 0.0),
                "crashed: {crashed}"
            );
            assert!(!f.looping() && f.rolling().is_none());
        }
        // Letting one go frees only that one.
        s.release(&[KeyCode::KeyA]);
        s.frames(1);
        s.hold(&[KeyCode::KeyA]);
        s.fly(0.5);
        let f = s.flight();
        assert!(f.heading < -0.1 && f.position.y == start.position.y && f.afterburner == 0.0);
        s.release(&held);
        s.frames(1);
        s.hold(&[KeyCode::KeyS, KeyCode::ShiftLeft]);
        s.fly(0.5);
        assert!(s.flight().climb > 0.1 && s.flight().afterburner > 0.9);
    }
}

#[test]
fn a_stick_held_through_a_restart_waits_until_it_is_centred_or_reversed() {
    let mut s = Session::new();
    let pad = s.plug_in();
    s.stick(pad, 1.0, 0.0);
    s.button(pad, GamepadButton::RightTrigger2, 1.0);
    s.fly(1.0);
    s.button(pad, GamepadButton::West, 1.0);
    s.fly(0.5);
    assert_eq!(s.flight().heading, 0.0);
    // Thrown to the other side within one frame, without a stop in the middle.
    s.stick(pad, -1.0, 0.0);
    s.fly(0.5);
    assert!(s.flight().heading < -0.1);
    // Unplugged with the trigger pulled, then plugged in again: nothing is left of it.
    s.connect(pad, GamepadConnection::Disconnected);
    s.fly(3.0);
    let (heading, throttle) = (s.flight().heading, s.flight().throttle);
    s.fly(1.0);
    assert!((s.flight().heading - heading).abs() < 1e-3 && s.flight().throttle == throttle);
    let pad = s.plug_in();
    s.button(pad, GamepadButton::RightTrigger2, 1.0);
    s.fly(0.5);
    assert!(s.flight().throttle > throttle + 0.2);
}

#[test]
fn pause_holds_the_picture_that_is_on_screen() {
    for fps in [30.0, 60.0, 75.0, 144.0, 240.0] {
        let mut s = Session::new();
        s.fps = fps;
        s.hold(&FLYING_KEYS);
        s.fly(1.03);
        s.tap(KeyCode::Escape);
        assert_eq!(
            (s.state(), s.screen()),
            (GameState::Paused, Some("PAUSED".into()))
        );
        let (flight, picture) = (s.flight(), s.picture());
        for _ in 0..50 {
            s.frames(1);
            assert_eq!(
                (s.flight(), s.picture()),
                (flight.clone(), picture.clone()),
                "{fps} FPS"
            );
        }

        // Everything let go during the pause: the flight goes on from here without a jump.
        s.release(&FLYING_KEYS);
        s.tap(KeyCode::Escape);
        assert_eq!((s.state(), s.screen()), (GameState::Flying, None));
        assert_eq!(s.picture().aircraft, picture.aircraft, "{fps} FPS");
        s.frames(1);
        let step = s
            .picture()
            .aircraft
            .translation
            .distance(picture.aircraft.translation);
        let expected = flight.speed / fps as f32;
        assert!(
            (step / expected - 1.0).abs() < 0.05,
            "{fps} FPS: {step} m of {expected}"
        );
        s.fly(3.0);
        let f = s.flight();
        assert!(f.turn.abs() < 1e-3 && f.climb.abs() < 1e-3 && f.afterburner < 0.01);
    }
}

#[test]
fn quick_pauses_neither_lose_nor_repeat_a_press() {
    let mut s = Session::new();
    s.hold(&[KeyCode::KeyD]);
    let mut flown = s.flight().position;
    for round in 0..40 {
        s.tap(KeyCode::Escape);
        let paused = round % 2 == 0;
        let expected = if paused {
            GameState::Paused
        } else {
            GameState::Flying
        };
        assert_eq!(s.state(), expected, "round {round}");
        // The key is up again, so nothing else may happen.
        s.frames(1 + round % 3);
        assert_eq!(s.state(), expected, "round {round}");
        let step = s.flight().position.distance(flown);
        assert!(step < 40.0, "round {round}: {step} m at once");
        flown = s.flight().position;
    }
    // Held for a second: one pause. Keyboard and gamepad in the same frame: one press.
    s.key(KeyCode::Escape, true);
    s.fly(1.0);
    assert_eq!(s.state(), GameState::Paused);
    s.key(KeyCode::Escape, false);
    let pad = s.plug_in();
    s.button(pad, GamepadButton::Start, 1.0);
    s.tap(KeyCode::Escape);
    assert_eq!(s.state(), GameState::Flying);
}

#[test]
fn a_roll_button_pressed_during_the_pause_starts_nothing() {
    let mut s = Session::new();
    s.hold(&[KeyCode::KeyD]);
    s.fly(0.2);
    s.tap(KeyCode::Escape);
    s.hold(&[KeyCode::Space]);
    s.fly(0.2);
    s.tap(KeyCode::Escape);
    s.fly(0.5);
    assert_eq!(s.flight().rolling(), None);
    s.release(&[KeyCode::Space]);
    s.frames(1);
    s.hold(&[KeyCode::Space]);
    s.fly(0.2);
    assert_eq!(
        s.flight().rolling(),
        Some(1.0),
        "the next press counts again"
    );
}

#[test]
fn losing_the_window_pauses_a_flight_once() {
    let mut s = Session::new();
    let focus = |s: &mut Session, focused| {
        let window = s.window;
        s.app
            .world_mut()
            .write_message(WindowFocused { window, focused });
        s.frames(2);
    };
    focus(&mut s, false);
    assert_eq!(s.state(), GameState::Paused);
    focus(&mut s, true);
    assert_eq!(s.state(), GameState::Paused, "coming back does not resume");
    s.tap(KeyCode::Escape);
    s.fly(0.5);
    assert_eq!(s.state(), GameState::Flying);
    s.crash();
    focus(&mut s, false);
    assert_eq!(s.state(), GameState::Crashed);
}

/// Loading takes a few seconds. Whoever looks at something else meanwhile is not attacked without knowing it.
#[test]
fn who_leaves_the_window_behind_the_title_finds_the_game_paused() {
    for (changes, expected) in [
        (vec![], GameState::Flying),
        (vec![true], GameState::Flying),
        (vec![false], GameState::Paused),
        (vec![false, true], GameState::Flying),
        (vec![true, false], GameState::Paused),
    ] {
        let mut s = Session::new();
        let enter = |s: &mut Session, state| {
            s.app
                .world_mut()
                .resource_mut::<NextState<GameState>>()
                .set(state);
            s.frames(5);
        };
        enter(&mut s, GameState::Loading);
        let window = s.window;
        for &focused in &changes {
            s.app
                .world_mut()
                .write_message(WindowFocused { window, focused });
            s.frames(3);
        }
        assert_eq!(s.state(), GameState::Loading);
        enter(&mut s, GameState::Flying);
        assert_eq!(s.state(), expected, "{changes:?}");
        // Only once.
        if expected == GameState::Paused {
            s.tap(KeyCode::Escape);
            s.fly(0.5);
            assert_eq!(s.state(), GameState::Flying);
        }
    }
}

#[test]
fn camera_button_switches_once_and_the_choice_survives_pause_crash_and_restart() {
    let mut s = Session::new();
    let pad = s.plug_in();
    s.key(KeyCode::KeyC, true);
    s.fly(0.5);
    assert_eq!(s.mode(), CameraMode::Orthographic);
    assert_eq!(s.text(Readout::Camera), "CAMERA: ORTHOGRAPHIC");
    s.key(KeyCode::KeyC, false);
    s.tap(KeyCode::Escape);
    s.tap(KeyCode::KeyR);
    assert_eq!(
        (s.state(), s.mode()),
        (GameState::Flying, CameraMode::Orthographic)
    );
    s.crash();
    s.tap(KeyCode::KeyR);
    assert_eq!(s.mode(), CameraMode::Orthographic);
    s.button(pad, GamepadButton::North, 1.0);
    s.fly(0.5);
    assert_eq!(s.mode(), CameraMode::Perspective);
    assert_eq!(s.text(Readout::Camera), "CAMERA: PERSPECTIVE");
    s.connect(pad, GamepadConnection::Disconnected);
    s.fly(0.2);
    assert_eq!(
        s.mode(),
        CameraMode::Perspective,
        "unplugging presses nothing"
    );
}

/// In flight as well as in a pause. Swinging over would first show the aircraft behind the instruments.
#[test]
fn switching_the_camera_shows_the_finished_view_at_once() {
    // The settled overview of a straight flight, reached while flying.
    let mut flown = Session::new();
    flown.tap(KeyCode::KeyC);
    flown.fly(8.0);
    let settled = flown.picture();
    let offset = |p: &Picture| p.camera.translation - p.aircraft.translation;

    for paused in [true, false] {
        let mut s = Session::new();
        s.frames(1);
        s.fly(8.0);
        let before = s.picture();
        if paused {
            s.tap(KeyCode::Escape);
        }
        s.tap(KeyCode::KeyC);
        let over = s.picture();
        let turned = over.camera.rotation.angle_between(settled.camera.rotation);
        assert!(turned < 0.01, "{turned} rad off the overview, {paused}");
        assert!(offset(&over).distance(offset(&settled)) < 3.0, "{paused}");
        s.frames(30);
        s.tap(KeyCode::KeyC);
        let back = s.picture();
        assert!(offset(&back).distance(offset(&before)) < 1.0, "{paused}");
    }
}

#[test]
fn instruments_show_the_flight_in_every_state() {
    let mut s = Session::new();
    s.place(Vec3::new(0.0, 1000.0, 0.0), -0.5_f32.to_radians(), 200.0);
    s.frames(1);
    // Just left of north is 000 (rounded up), never 360.
    assert_eq!(s.text(Readout::Heading), "000");
    s.place(Vec3::new(0.0, 1000.0, 0.0), -FRAC_PI_2, 200.0);
    s.frames(1);
    assert_eq!(s.text(Readout::Heading), "270");
    assert_eq!(s.text(Readout::Speed), format!("{:.0}", 200.0 * KNOTS));
    let feet = (1000.0 * FEET / 10.0).round() * 10.0;
    assert_eq!(s.text(Readout::Altitude), format!("{feet:.0}"));
    assert_eq!(s.text(Readout::Mach), "MACH 0.59");

    // Lean, stunts and either camera have no influence on them.
    s.hold(&[KeyCode::KeyD, KeyCode::ShiftLeft]);
    s.fly(0.5);
    s.hold(&[KeyCode::Space]);
    for frame in 0..90 {
        if frame % 20 == 0 {
            s.tap(KeyCode::KeyC);
        } else {
            s.frames(1);
        }
        let f = s.flight();
        let shown: f32 = s.text(Readout::Heading).parse().unwrap();
        let off = flight::wrap_angle(shown.to_radians() - f.heading).to_degrees();
        assert!(off.abs() < 1.2, "{off} degrees off");
        let speed: f32 = s.text(Readout::Speed).parse().unwrap();
        assert!((speed - f.speed * KNOTS).abs() < 0.6);
        let lit = s.text(Readout::Engine) == "AFTERBURNER";
        assert_eq!(lit, f.afterburner > 0.5);
    }
    assert_eq!(s.text(Readout::Engine), "AFTERBURNER");
    // Braking puts it out although the key is still held.
    s.hold(&[KeyCode::KeyQ]);
    s.fly(0.5);
    assert!(s.text(Readout::Engine).starts_with("THR"));
    s.release(&[
        KeyCode::KeyQ,
        KeyCode::KeyD,
        KeyCode::ShiftLeft,
        KeyCode::Space,
    ]);

    // A wreck does not fly at 500 knots with a burning engine.
    s.crash();
    assert_eq!(s.screen(), Some("AIRCRAFT LOST".into()));
    for _ in 0..3 {
        assert_eq!(s.text(Readout::Speed), "0");
        assert_eq!(s.text(Readout::Engine), "THR 0 %");
        assert!(s.text(Readout::Ground).starts_with("LVL"));
        assert!(
            s.lines(|_| true).is_empty(),
            "nothing of the systems either"
        );
        s.fly(0.5);
    }
}

#[test]
fn firing_changes_neither_the_flight_nor_the_picture() {
    let keys: [&[KeyCode]; 4] = [
        &[],
        &[KeyCode::KeyD, KeyCode::ShiftLeft],
        &[KeyCode::KeyS, KeyCode::KeyA],
        &[KeyCode::KeyS, KeyCode::ShiftLeft],
    ];
    let mut quiet = Session::new();
    let mut firing = Session::new();
    firing.hold(&[KeyCode::KeyJ]);
    let mut looped = false;
    for held in keys {
        for camera in [false, true] {
            for s in [&mut quiet, &mut firing] {
                s.hold(held);
                if camera {
                    s.tap(KeyCode::KeyC);
                }
            }
            for _ in 0..100 {
                quiet.frames(1);
                firing.frames(1);
                looped |= firing.flight().looping();
                assert_eq!(quiet.flight(), firing.flight());
                assert_eq!(quiet.picture(), firing.picture());
            }
            quiet.release(held);
            firing.release(held);
        }
    }
    assert!(looped);
    assert!(firing.entities() > quiet.entities(), "shots in the air");
}

#[test]
fn locking_and_launching_change_neither_the_flight_nor_the_picture() {
    let mut quiet = Session::new();
    let mut locking = Session::new();
    for s in [&mut quiet, &mut locking] {
        let ahead = Vec3::new(-1385.0, 135.0, 4200.0);
        for place in [ahead, ahead + Vec3::X * 300.0] {
            s.app.world_mut().spawn((
                equipped(Team::Enemy, &Tuning::default()),
                Transform::from_translation(place),
            ));
        }
    }
    let mut locked = 0;
    for frame in 0..400 {
        for s in [&mut quiet, &mut locking] {
            match frame {
                100 => s.hold(&[KeyCode::KeyD, KeyCode::KeyS]),
                200 => s.hold(&[KeyCode::Space]),
                300 => s.key(KeyCode::KeyC, true),
                _ => {}
            }
        }
        if frame % 80 == 0 {
            locking.key(KeyCode::KeyK, true);
        } else {
            locking.key(KeyCode::KeyK, false);
        }
        locking.key(KeyCode::KeyL, frame % 80 == 70);
        quiet.frames(1);
        locking.frames(1);
        assert_eq!(quiet.flight(), locking.flight());
        assert_eq!(quiet.picture(), locking.picture());
        let targeting = locking.app.world().resource::<Targeting>();
        locked += targeting.locked().is_some() as usize;
    }
    assert!(locked > 20, "there was a lock");
    let world = locking.app.world_mut();
    let rack = world.query_filtered::<&Rack, With<Player>>();
    let left = { rack }.single(world).unwrap().left();
    let full = Tuning::default().profile(Aircraft::F14).missiles();
    assert!(left < full, "there was a launch");
}

#[test]
fn enemies_change_neither_the_flight_nor_the_picture() {
    let mut alone = Session::new();
    let mut hunted = Session::new();
    let ahead = Vec3::new(-1385.0, 235.0, 4000.0);
    let places = [ahead, ahead + Vec3::X * 300.0, ahead - Vec3::X * 300.0];
    let squadron = enemy::Squadron(places.map(|place| (place, 3.1)).to_vec());
    hunted.app.insert_resource(squadron);
    for s in [&mut alone, &mut hunted] {
        s.tap(KeyCode::KeyR);
    }
    for frame in 0..900 {
        for s in [&mut alone, &mut hunted] {
            match frame {
                100 => s.hold(&[KeyCode::KeyD, KeyCode::KeyS]),
                200 => s.hold(&[KeyCode::Space]),
                400 => s.release(&[KeyCode::KeyD, KeyCode::KeyS, KeyCode::Space]),
                600 => s.key(KeyCode::KeyC, true),
                _ => {}
            }
            s.frames(1);
        }
        assert_eq!(alone.flight(), hunted.flight());
        assert_eq!(alone.picture(), hunted.picture());
    }
    let world = hunted.app.world_mut();
    let mut flying = world.query::<(&enemy::Pilot, &FlightState)>();
    assert_eq!(flying.iter(world).count(), 3);
}

#[test]
fn many_restarts_leave_nothing_behind() {
    let fresh = fresh();
    let mut s = Session::new();
    s.tap(KeyCode::KeyR);
    let entities = s.entities();
    for round in 0..40 {
        match round % 4 {
            0 => {
                s.hold(&FLYING_KEYS);
                s.fly(0.7);
            }
            1 => s.crash(),
            2 => {
                s.fly(0.3);
                s.tap(KeyCode::Escape);
                s.frames(5);
            }
            _ => {
                s.place(Vec3::new(11_500.0, 400.0, 0.0), 1.5, 470.0);
                s.fly(0.4);
            }
        }
        s.tap(KeyCode::KeyR);
        s.assert_fresh(&fresh, &format!("round {round}"));
        assert_eq!(s.entities(), entities, "round {round}");
        s.release(&FLYING_KEYS);
        s.release(&[KeyCode::KeyW, KeyCode::KeyA]);
        s.frames(1);
    }
}
