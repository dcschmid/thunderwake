//! Keyboard and gamepad mapping.

use bevy::prelude::*;

/// Continuous flight controls, all in -1..1.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct Controls {
    /// Positive turns right.
    pub turn: f32,
    /// Positive climbs.
    pub climb: f32,
    /// Positive accelerates.
    pub throttle: f32,
    pub afterburner: bool,
}

/// Buttons pressed this frame.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct Actions {
    pub camera: bool,
    pub pause: bool,
    pub restart: bool,
    pub confirm: bool,
    pub quit: bool,
    pub toggle_fps: bool,
    pub toggle_help: bool,
}

const DEADZONE: f32 = 0.12;

pub fn read_input(
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    mut controls: ResMut<Controls>,
    mut actions: ResMut<Actions>,
) {
    let axis = |negative: [KeyCode; 2], positive: [KeyCode; 2]| {
        keys.any_pressed(positive) as i8 as f32 - keys.any_pressed(negative) as i8 as f32
    };
    let mut c = Controls {
        turn: axis(
            [KeyCode::KeyA, KeyCode::ArrowLeft],
            [KeyCode::KeyD, KeyCode::ArrowRight],
        ),
        climb: axis(
            [KeyCode::KeyS, KeyCode::ArrowDown],
            [KeyCode::KeyW, KeyCode::ArrowUp],
        ),
        throttle: axis(
            [KeyCode::KeyQ, KeyCode::PageDown],
            [KeyCode::KeyE, KeyCode::PageUp],
        ),
        afterburner: keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]),
    };
    let mut a = Actions {
        camera: keys.just_pressed(KeyCode::KeyC),
        pause: keys.just_pressed(KeyCode::Escape),
        restart: keys.just_pressed(KeyCode::KeyR),
        confirm: keys.any_just_pressed([KeyCode::Enter, KeyCode::Space]),
        quit: keys.just_pressed(KeyCode::F10),
        toggle_fps: keys.just_pressed(KeyCode::F3),
        toggle_help: keys.any_just_pressed([KeyCode::F1, KeyCode::KeyH]),
    };

    for pad in &gamepads {
        let stick = shape_stick(pad.left_stick());
        let trigger = |button| pad.get(button).unwrap_or(0.0);
        c.turn += stick.x;
        c.climb += stick.y;
        c.throttle += trigger(GamepadButton::RightTrigger2) - trigger(GamepadButton::LeftTrigger2);
        c.afterburner |= pad.any_pressed([GamepadButton::RightTrigger, GamepadButton::LeftTrigger]);
        a.camera |= pad.just_pressed(GamepadButton::North);
        a.pause |= pad.just_pressed(GamepadButton::Start);
        a.restart |= pad.just_pressed(GamepadButton::Select);
        a.confirm |= pad.just_pressed(GamepadButton::South);
        a.toggle_help |= pad.just_pressed(GamepadButton::DPadDown);
        a.toggle_fps |= pad.just_pressed(GamepadButton::DPadUp);
    }

    c.turn = c.turn.clamp(-1.0, 1.0);
    c.climb = c.climb.clamp(-1.0, 1.0);
    c.throttle = c.throttle.clamp(-1.0, 1.0);
    *controls = c;
    *actions = a;
}

/// Radial deadzone plus a soft curve: fine corrections near the centre, full deflection at the rim.
fn shape_stick(raw: Vec2) -> Vec2 {
    let length = raw.length();
    if length < DEADZONE {
        return Vec2::ZERO;
    }
    let t = ((length - DEADZONE) / (0.95 - DEADZONE)).min(1.0);
    raw / length * t * (0.55 + 0.45 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stick_has_deadzone_and_reaches_full_deflection() {
        assert_eq!(shape_stick(Vec2::new(0.08, -0.05)), Vec2::ZERO);
        assert!((shape_stick(Vec2::X) - Vec2::X).length() < 1e-5);
        let half = shape_stick(Vec2::new(0.5, 0.0)).x;
        assert!(half > 0.2 && half < 0.5, "soft centre, got {half}");
    }
}
