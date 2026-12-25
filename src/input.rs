//! Keyboard and gamepad mapping.
//!
//! Both resources are rebuilt from the device state every frame, so nothing survives a released
//! key, an unplugged gamepad or a lost window focus. The values are plain targets: the only
//! smoothing is the one in `FlightState::step`. What is still held from before a restart does not
//! count, see `Carried`.

use bevy::prelude::*;

use crate::config::{InputTuning, Tuning};

/// Continuous flight controls, all in -1..1.
#[derive(Resource, Default, Clone, Copy, PartialEq, Debug)]
pub struct Controls {
    /// Positive turns right.
    pub turn: f32,
    /// Positive climbs.
    pub climb: f32,
    /// Positive accelerates.
    pub throttle: f32,
    pub afterburner: bool,
    /// Rolls to the side of the turn. One per press, see `FlightState::step`. A loop has no button, see
    /// `FlightState::pulls_over`.
    pub roll: bool,
    /// Fires for as long as it is held, see `cannon::fire`.
    pub fire: bool,
}

/// Buttons pressed this frame. Holding a button triggers its action once.
#[derive(Resource, Default, Clone, Copy, PartialEq, Debug)]
pub struct Actions {
    pub camera: bool,
    /// Chooses a target, or the next one, see `target::switch`.
    pub next_target: bool,
    /// Launches one missile, see `missile::launch`.
    pub launch: bool,
    /// Selects another kind of missile, see `missile::switch`.
    pub next_weapon: bool,
    /// Releases flares and chaff, see `decoy::release`.
    pub flares: bool,
    /// Leaves the aircraft when it is pressed twice, see `ending::eject`.
    pub eject: bool,
    pub pause: bool,
    pub restart: bool,
    pub confirm: bool,
    pub quit: bool,
    pub toggle_fps: bool,
    pub toggle_help: bool,
}

/// Controls still held from before a restart. Each stays neutral until it is let go or reversed,
/// so the pull before a crash does not steer the next flight.
#[derive(Resource, Default)]
pub struct Carried {
    /// What the devices say, before anything is held back.
    raw: Controls,
    held: Controls,
}

impl Carried {
    pub fn restart(&mut self) {
        self.held = self.raw;
    }

    fn hold_back(&mut self, now: &mut Controls) {
        self.raw = *now;
        let held = &mut self.held;
        for (now, held) in [
            (&mut now.turn, &mut held.turn),
            (&mut now.climb, &mut held.climb),
            (&mut now.throttle, &mut held.throttle),
        ] {
            if *now * *held > 0.0 {
                *now = 0.0;
            } else {
                *held = 0.0;
            }
        }
        held.afterburner &= now.afterburner;
        now.afterburner &= !held.afterburner;
        held.fire &= now.fire;
        now.fire &= !held.fire;
        // `FlightState` already waits for a new press of the roll button.
    }
}

/// A pressed key always wins over the gamepad for its action, and opposite keys cancel out. Between
/// several gamepads the larger deflection counts. Nothing is ever added up.
pub fn read_input(
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    tuning: Res<Tuning>,
    mut carried: ResMut<Carried>,
    mut controls: ResMut<Controls>,
    mut actions: ResMut<Actions>,
) {
    let axis = |negative: [KeyCode; 2], positive: [KeyCode; 2]| {
        keys.any_pressed(positive) as i8 as f32 - keys.any_pressed(negative) as i8 as f32
    };
    // In a slow frame a short tap may be over before it is seen.
    let tapped = |key| keys.pressed(key) || keys.just_pressed(key);
    let mut c = Controls {
        turn: axis(
            [KeyCode::KeyA, KeyCode::ArrowLeft],
            [KeyCode::KeyD, KeyCode::ArrowRight],
        ),
        // As with a real control stick: pulling back climbs, pushing forward dives.
        climb: axis(
            [KeyCode::KeyW, KeyCode::ArrowUp],
            [KeyCode::KeyS, KeyCode::ArrowDown],
        ),
        throttle: axis(
            [KeyCode::KeyQ, KeyCode::PageDown],
            [KeyCode::KeyE, KeyCode::PageUp],
        ),
        afterburner: keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]),
        roll: tapped(KeyCode::Space),
        // One for each hand: J beside W A S D, F beside the arrow keys.
        fire: tapped(KeyCode::KeyJ) || tapped(KeyCode::KeyF),
    };
    let mut a = Actions {
        camera: keys.just_pressed(KeyCode::KeyC),
        // Each beside a trigger: K next to J, G next to F.
        next_target: keys.any_just_pressed([KeyCode::KeyK, KeyCode::KeyG]),
        // And the next key again: L next to K, V below F and G.
        launch: keys.any_just_pressed([KeyCode::KeyL, KeyCode::KeyV]),
        // Below them: M under J and K, B beside V.
        flares: keys.any_just_pressed([KeyCode::KeyM, KeyCode::KeyB]),
        // Between those two, so one key is enough for both hands.
        next_weapon: keys.just_pressed(KeyCode::KeyN),
        // Far away from everything else, and it asks before it does anything.
        eject: keys.just_pressed(KeyCode::Backspace),
        pause: keys.just_pressed(KeyCode::Escape),
        restart: keys.just_pressed(KeyCode::KeyR),
        confirm: keys.just_pressed(KeyCode::Enter),
        quit: keys.just_pressed(KeyCode::F10),
        toggle_fps: keys.just_pressed(KeyCode::F3),
        toggle_help: keys.any_just_pressed([KeyCode::F1, KeyCode::KeyH]),
    };

    for pad in &gamepads {
        let stick = pad.left_stick();
        // Bevy reports triggers unfiltered; without the deadzone a worn one would creep the throttle.
        let trigger = |button| shape(pad.get(button).unwrap_or(0.0), &tuning.input);
        c.turn = stronger(c.turn, shape(stick.x, &tuning.input));
        c.climb = stronger(c.climb, shape(-stick.y, &tuning.input));
        c.throttle = stronger(
            c.throttle,
            trigger(GamepadButton::RightTrigger2) - trigger(GamepadButton::LeftTrigger2),
        );
        // Bevy's names: RightTrigger is RB, LeftTrigger is LB, North is Y, West is X, South is A,
        // East is B, the thumbs are presses of the sticks, Select is the small button left of the middle.
        let tapped = |button| pad.pressed(button) || pad.just_pressed(button);
        c.afterburner |= pad.pressed(GamepadButton::RightTrigger);
        c.roll |= tapped(GamepadButton::LeftTrigger);
        c.fire |= tapped(GamepadButton::East);
        a.camera |= pad.just_pressed(GamepadButton::North);
        a.next_target |= pad.just_pressed(GamepadButton::RightThumb);
        a.launch |= pad.just_pressed(GamepadButton::DPadRight);
        a.next_weapon |= pad.just_pressed(GamepadButton::Select);
        a.flares |= pad.just_pressed(GamepadButton::DPadLeft);
        a.eject |= pad.just_pressed(GamepadButton::LeftThumb);
        a.pause |= pad.just_pressed(GamepadButton::Start);
        a.restart |= pad.just_pressed(GamepadButton::West);
        a.confirm |= pad.just_pressed(GamepadButton::South);
        a.toggle_help |= pad.just_pressed(GamepadButton::DPadDown);
        a.toggle_fps |= pad.just_pressed(GamepadButton::DPadUp);
    }

    carried.hold_back(&mut c);
    *controls = c;
    *actions = a;
}

/// `current` wins ties, so a pressed key (full deflection) is never overruled.
fn stronger(current: f32, other: f32) -> f32 {
    if other.abs() > current.abs() {
        other
    } else {
        current
    }
}

/// Raw stick or trigger value to -1..1: neutral inside the deadzone, then a straight line up to
/// full deflection. Each axis has its own deadzone, so a slightly slanted stick still turns level.
fn shape(raw: f32, t: &InputTuning) -> f32 {
    let travel = (raw.abs() - t.deadzone) / (t.full_deflection - t.deadzone).max(0.01);
    travel.clamp(0.0, 1.0) * raw.signum()
}

#[cfg(test)]
mod tests {
    use bevy::input::{
        ButtonState, InputPlugin,
        gamepad::{
            GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent,
            RawGamepadButtonChangedEvent, RawGamepadEvent,
        },
        keyboard::{Key, KeyboardFocusLost, KeyboardInput},
    };

    use super::*;

    /// Runs `read_input` behind Bevy's real input systems, fed with raw device events.
    struct Rig {
        app: App,
        window: Entity,
    }

    impl Rig {
        fn new() -> Self {
            let mut app = App::new();
            app.add_plugins(InputPlugin)
                .init_resource::<Tuning>()
                .init_resource::<Carried>()
                .init_resource::<Controls>()
                .init_resource::<Actions>()
                .add_systems(PreUpdate, read_input.after(bevy::input::InputSystems));
            let window = app.world_mut().spawn_empty().id();
            Self { app, window }
        }

        fn key(&mut self, key_code: KeyCode, pressed: bool) {
            let window = self.window;
            self.app.world_mut().write_message(KeyboardInput {
                key_code,
                logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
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

        fn connect(&mut self) -> Entity {
            let pad = self.app.world_mut().spawn_empty().id();
            self.connection(
                pad,
                GamepadConnection::Connected {
                    name: "test pad".into(),
                    vendor_id: None,
                    product_id: None,
                },
            );
            self.frame();
            pad
        }

        fn connection(&mut self, pad: Entity, connection: GamepadConnection) {
            self.app
                .world_mut()
                .write_message(GamepadConnectionEvent::new(pad, connection));
        }

        fn axis(&mut self, pad: Entity, axis: GamepadAxis, value: f32) {
            self.app.world_mut().write_message(RawGamepadEvent::Axis(
                RawGamepadAxisChangedEvent::new(pad, axis, value),
            ));
        }

        fn button(&mut self, pad: Entity, button: GamepadButton, value: f32) {
            self.app.world_mut().write_message(RawGamepadEvent::Button(
                RawGamepadButtonChangedEvent::new(pad, button, value),
            ));
        }

        fn frame(&mut self) -> (Controls, Actions) {
            self.app.update();
            let world = self.app.world();
            (*world.resource::<Controls>(), *world.resource::<Actions>())
        }
    }

    fn tuning() -> InputTuning {
        Tuning::default().input
    }

    #[test]
    fn response_is_neutral_in_the_deadzone_linear_outside_and_full_at_the_rim() {
        let t = tuning();
        for raw in [0.0, 0.05, t.deadzone] {
            assert_eq!(shape(raw, &t), 0.0);
            assert_eq!(shape(-raw, &t), 0.0);
        }
        for raw in [t.full_deflection, 1.0, 1.2] {
            assert_eq!(shape(raw, &t), 1.0);
            assert_eq!(shape(-raw, &t), -1.0);
        }
        // No jump at the edge of the deadzone, half way is half.
        assert!(shape(t.deadzone + 0.01, &t) < 0.02);
        let middle = (t.deadzone + t.full_deflection) / 2.0;
        assert!((shape(middle, &t) - 0.5).abs() < 1e-5);
        let steps: Vec<f32> = (-100..=100).map(|i| shape(i as f32 / 100.0, &t)).collect();
        assert!(steps.windows(2).all(|w| w[0] <= w[1]), "never reverses");
    }

    #[test]
    fn response_stays_finite_with_broken_tuning() {
        let t = InputTuning {
            deadzone: 0.9,
            full_deflection: 0.2,
        };
        for i in -20..=20 {
            assert!((-1.0..=1.0).contains(&shape(i as f32 / 10.0, &t)));
        }
    }

    #[test]
    fn keyboard_follows_the_documented_layout() {
        let turn = |turn| Controls { turn, ..default() };
        let climb = |climb| Controls { climb, ..default() };
        let throttle = |throttle| Controls {
            throttle,
            ..default()
        };
        let burner = Controls {
            afterburner: true,
            ..default()
        };
        for (key, expected) in [
            (KeyCode::KeyA, turn(-1.0)),
            (KeyCode::KeyD, turn(1.0)),
            (KeyCode::KeyW, climb(-1.0)),
            (KeyCode::KeyS, climb(1.0)),
            (KeyCode::ArrowUp, climb(-1.0)),
            (KeyCode::ArrowDown, climb(1.0)),
            (KeyCode::KeyQ, throttle(-1.0)),
            (KeyCode::KeyE, throttle(1.0)),
            (KeyCode::ShiftLeft, burner),
        ] {
            let mut rig = Rig::new();
            rig.key(key, true);
            assert_eq!(rig.frame(), (expected, Actions::default()), "{key:?}");
            rig.key(key, false);
            assert_eq!(rig.frame().0, Controls::default(), "{key:?} released");
        }
    }

    #[test]
    fn gamepad_follows_the_documented_layout() {
        let mut rig = Rig::new();
        let pad = rig.connect();
        rig.axis(pad, GamepadAxis::LeftStickX, -1.0);
        rig.axis(pad, GamepadAxis::LeftStickY, -1.0);
        rig.button(pad, GamepadButton::RightTrigger2, 1.0);
        rig.button(pad, GamepadButton::RightTrigger, 1.0);
        let expected = Controls {
            turn: -1.0,
            climb: 1.0,
            throttle: 1.0,
            afterburner: true,
            roll: false,
            fire: false,
        };
        assert_eq!(rig.frame(), (expected, Actions::default()));
        rig.button(pad, GamepadButton::LeftTrigger2, 1.0);
        assert_eq!(rig.frame().0.throttle, 0.0, "both triggers cancel out");
        rig.button(pad, GamepadButton::RightTrigger2, 0.0);
        assert_eq!(rig.frame().0.throttle, -1.0);
    }

    /// How many things happen while this is pressed.
    fn effects((c, a): (Controls, Actions)) -> usize {
        let Controls {
            turn,
            climb,
            throttle,
            afterburner,
            roll,
            fire,
        } = c;
        let axes = [turn, climb, throttle].map(|axis| axis != 0.0);
        let Actions {
            camera,
            next_target,
            launch,
            flares,
            next_weapon,
            eject,
            pause,
            restart,
            confirm,
            quit,
            toggle_fps,
            toggle_help,
        } = a;
        let buttons = [
            afterburner,
            roll,
            fire,
            camera,
            next_target,
            launch,
            flares,
            next_weapon,
            eject,
            pause,
            restart,
            confirm,
            quit,
            toggle_fps,
            toggle_help,
        ];
        axes.iter().chain(&buttons).filter(|on| **on).count()
    }

    #[test]
    fn no_key_and_no_button_does_two_things() {
        use KeyCode::*;
        let used = [
            KeyA, KeyD, KeyW, KeyS, ArrowLeft, ArrowRight, ArrowUp, ArrowDown, KeyQ, KeyE, PageUp,
            PageDown, ShiftLeft, ShiftRight, Space, KeyJ, KeyF, KeyC, KeyK, KeyG, KeyL, KeyV, KeyM,
            KeyB, KeyN, Backspace, Escape, KeyR, Enter, F10, F3, F1, KeyH,
        ];
        let free = [
            KeyI,
            KeyO,
            KeyP,
            KeyT,
            KeyU,
            KeyX,
            KeyY,
            KeyZ,
            Tab,
            Delete,
            F2,
            F4,
            F5,
            ControlLeft,
            AltLeft,
            Digit1,
        ];
        for (keys, wanted) in [(used.as_slice(), 1), (&free, 0)] {
            for &key in keys {
                let mut rig = Rig::new();
                rig.key(key, true);
                assert_eq!(effects(rig.frame()), wanted, "{key:?}");
            }
        }
        for button in GamepadButton::all() {
            let mut rig = Rig::new();
            let pad = rig.connect();
            rig.button(pad, button, 1.0);
            let wanted = !matches!(
                button,
                GamepadButton::C | GamepadButton::Z | GamepadButton::Mode
            );
            assert_eq!(effects(rig.frame()), wanted as usize, "{button:?}");
        }
    }

    #[test]
    fn space_and_lb_roll_and_do_nothing_else() {
        let roll = Controls {
            roll: true,
            ..default()
        };
        let mut rig = Rig::new();
        let pad = rig.connect();
        rig.key(KeyCode::Space, true);
        assert_eq!(rig.frame(), (roll, Actions::default()));
        rig.key(KeyCode::Space, false);
        assert_eq!(rig.frame().0, Controls::default());
        rig.button(pad, GamepadButton::LeftTrigger, 1.0);
        assert_eq!(rig.frame(), (roll, Actions::default()));
        rig.button(pad, GamepadButton::LeftTrigger, 0.0);
        assert_eq!(rig.frame().0, Controls::default());
        // Pressed and released within one slow frame.
        rig.key(KeyCode::Space, true);
        rig.key(KeyCode::Space, false);
        assert_eq!(rig.frame().0, roll);
        assert_eq!(rig.frame().0, Controls::default());
    }

    #[test]
    fn j_f_and_b_fire_while_held_and_do_nothing_else() {
        let fire = Controls {
            fire: true,
            ..default()
        };
        let mut rig = Rig::new();
        let pad = rig.connect();
        for key in [KeyCode::KeyJ, KeyCode::KeyF] {
            rig.key(key, true);
            for _ in 0..5 {
                assert_eq!(rig.frame(), (fire, Actions::default()), "{key:?}");
            }
            rig.key(key, false);
            assert_eq!(rig.frame().0, Controls::default(), "{key:?} released");
            // Pressed and released within one slow frame.
            rig.key(key, true);
            rig.key(key, false);
            assert_eq!(rig.frame().0, fire, "{key:?} tapped");
            assert_eq!(rig.frame().0, Controls::default(), "{key:?} tapped");
        }
        rig.button(pad, GamepadButton::East, 1.0);
        for _ in 0..5 {
            assert_eq!(rig.frame(), (fire, Actions::default()));
        }
        // One hand lets go, the other still holds.
        rig.key(KeyCode::KeyJ, true);
        rig.button(pad, GamepadButton::East, 0.0);
        assert_eq!(rig.frame().0, fire);
        rig.app.world_mut().write_message(KeyboardFocusLost);
        assert_eq!(rig.frame().0, Controls::default(), "window lost");
    }

    #[test]
    fn every_action_fires_once_per_press() {
        type Press = Box<dyn Fn(&mut Rig, Entity, bool)>;
        let key = |k: KeyCode| -> Press { Box::new(move |rig, _, pressed| rig.key(k, pressed)) };
        let button = |b: GamepadButton| -> Press {
            Box::new(move |rig, pad, pressed| rig.button(pad, b, pressed as i8 as f32))
        };
        let camera = Actions {
            camera: true,
            ..default()
        };
        let next_target = Actions {
            next_target: true,
            ..default()
        };
        let launch = Actions {
            launch: true,
            ..default()
        };
        let next_weapon = Actions {
            next_weapon: true,
            ..default()
        };
        let flares = Actions {
            flares: true,
            ..default()
        };
        let pause = Actions {
            pause: true,
            ..default()
        };
        let restart = Actions {
            restart: true,
            ..default()
        };
        let eject = Actions {
            eject: true,
            ..default()
        };
        for (name, press, expected) in [
            ("C", key(KeyCode::KeyC), camera),
            ("Escape", key(KeyCode::Escape), pause),
            ("R", key(KeyCode::KeyR), restart),
            ("K", key(KeyCode::KeyK), next_target),
            ("G", key(KeyCode::KeyG), next_target),
            ("L", key(KeyCode::KeyL), launch),
            ("V", key(KeyCode::KeyV), launch),
            ("D-pad right", button(GamepadButton::DPadRight), launch),
            ("M", key(KeyCode::KeyM), flares),
            ("B", key(KeyCode::KeyB), flares),
            ("D-pad left", button(GamepadButton::DPadLeft), flares),
            ("Y", button(GamepadButton::North), camera),
            (
                "right stick",
                button(GamepadButton::RightThumb),
                next_target,
            ),
            ("Start", button(GamepadButton::Start), pause),
            ("X", button(GamepadButton::West), restart),
            ("N", key(KeyCode::KeyN), next_weapon),
            ("Select", button(GamepadButton::Select), next_weapon),
            ("Backspace", key(KeyCode::Backspace), eject),
            ("left stick", button(GamepadButton::LeftThumb), eject),
        ] {
            let mut rig = Rig::new();
            let pad = rig.connect();
            for _ in 0..2 {
                press(&mut rig, pad, true);
                assert_eq!(rig.frame(), (Controls::default(), expected), "{name}");
                for _ in 0..3 {
                    assert_eq!(rig.frame().1, Actions::default(), "{name} held");
                }
                press(&mut rig, pad, false);
                assert_eq!(rig.frame().1, Actions::default(), "{name} released");
            }
        }
    }

    #[test]
    fn devices_never_add_up_and_keys_win() {
        let mut rig = Rig::new();
        let (pad, idle) = (rig.connect(), rig.connect());
        rig.axis(pad, GamepadAxis::LeftStickX, 0.5);
        let half = rig.frame().0.turn;
        assert!(half > 0.4 && half < 0.5, "an idle second pad is ignored");
        rig.axis(idle, GamepadAxis::LeftStickX, 0.5);
        assert_eq!(rig.frame().0.turn, half, "same input twice is not more");
        rig.axis(idle, GamepadAxis::LeftStickX, -0.8);
        assert!(rig.frame().0.turn < -0.7, "larger deflection counts");

        rig.axis(idle, GamepadAxis::LeftStickX, -1.0);
        rig.key(KeyCode::KeyD, true);
        assert_eq!(rig.frame().0.turn, 1.0, "key beats a full opposite stick");
        rig.key(KeyCode::KeyA, true);
        assert_eq!(rig.frame().0.turn, -1.0, "cancelled keys free the stick");
        rig.axis(idle, GamepadAxis::LeftStickX, 0.0);
        rig.axis(pad, GamepadAxis::LeftStickX, 0.0);
        assert_eq!(rig.frame().0, Controls::default());
    }

    #[test]
    fn worn_devices_stay_neutral() {
        let mut rig = Rig::new();
        let pad = rig.connect();
        rig.axis(pad, GamepadAxis::LeftStickX, 0.12);
        rig.axis(pad, GamepadAxis::LeftStickY, -0.1);
        rig.button(pad, GamepadButton::RightTrigger2, 0.04);
        assert_eq!(rig.frame().0, Controls::default());
        // Full turn with a slightly slanted stick must not change altitude.
        rig.axis(pad, GamepadAxis::LeftStickX, 0.98);
        let c = rig.frame().0;
        assert_eq!((c.turn, c.climb), (1.0, 0.0));
    }

    #[test]
    fn unplugging_returns_control_to_the_keyboard() {
        let mut rig = Rig::new();
        let pad = rig.connect();
        rig.axis(pad, GamepadAxis::LeftStickX, -1.0);
        rig.button(pad, GamepadButton::RightTrigger2, 1.0);
        rig.button(pad, GamepadButton::RightTrigger, 1.0);
        assert!(rig.frame().0.afterburner);
        rig.connection(pad, GamepadConnection::Disconnected);
        assert_eq!(rig.frame(), (Controls::default(), Actions::default()));
        rig.key(KeyCode::KeyD, true);
        assert_eq!(rig.frame().0.turn, 1.0);
        rig.key(KeyCode::KeyD, false);

        // Plugged in again: no memory of the old stick position.
        rig.connection(
            pad,
            GamepadConnection::Connected {
                name: "test pad".into(),
                vendor_id: None,
                product_id: None,
            },
        );
        rig.frame();
        assert_eq!(rig.frame(), (Controls::default(), Actions::default()));
        rig.axis(pad, GamepadAxis::LeftStickX, 1.0);
        assert_eq!(rig.frame().0.turn, 1.0);
    }

    #[test]
    fn losing_the_window_focus_releases_all_keys() {
        let mut rig = Rig::new();
        for key in [
            KeyCode::KeyA,
            KeyCode::KeyE,
            KeyCode::ShiftLeft,
            KeyCode::KeyR,
        ] {
            rig.key(key, true);
        }
        assert!(rig.frame().1.restart);
        rig.app.world_mut().write_message(KeyboardFocusLost);
        assert_eq!(rig.frame(), (Controls::default(), Actions::default()));
        assert_eq!(rig.frame(), (Controls::default(), Actions::default()));
    }
}
