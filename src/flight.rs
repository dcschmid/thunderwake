//! Arcade flight model. `FlightState::step` is plain math without ECS types, so it can be tested.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::{
    GameState,
    config::{FlightTuning, Tuning},
    input::Controls,
    landmarks::Obstacle,
    terrain::Terrain,
};

pub const KNOTS: f32 = 1.943_84;
pub const FEET: f32 = 3.280_84;
pub const SPEED_OF_SOUND: f32 = 340.0;
const GRAVITY: f32 = 9.81;

/// The player starts over the sea, passes the carrier and heads for the fjord.
const START_POSITION: Vec3 = Vec3::new(-1385.0, 135.0, 5700.0);
const START_HEADING: f32 = 0.0;

#[derive(Component, Clone, Debug)]
pub struct FlightState {
    pub position: Vec3,
    /// Radians, 0 = north (-Z), clockwise positive like a compass.
    pub heading: f32,
    /// Flight path angle in radians, positive climbs.
    pub climb: f32,
    /// Radians, positive banks right.
    pub bank: f32,
    pub bank_velocity: f32,
    pub climb_velocity: f32,
    pub speed: f32,
    /// 0..1
    pub throttle: f32,
    /// 0..1, spools up and down.
    pub afterburner: f32,
    /// Sideways load relative to a full-bank turn, 0..1.
    pub load: f32,
    /// Set while the aircraft is being steered back into the play area.
    pub leaving_area: bool,
}

impl FlightState {
    pub fn start(t: &FlightTuning) -> Self {
        Self::at(START_POSITION, START_HEADING, t.start_speed, t)
    }

    pub fn at(position: Vec3, heading: f32, speed: f32, t: &FlightTuning) -> Self {
        Self {
            position,
            heading,
            climb: 0.0,
            bank: 0.0,
            bank_velocity: 0.0,
            climb_velocity: 0.0,
            speed,
            throttle: ((speed - t.min_speed) / (t.max_speed - t.min_speed)).clamp(0.0, 1.0),
            afterburner: 0.0,
            load: 0.0,
            leaving_area: false,
        }
    }

    pub fn forward(&self) -> Vec3 {
        let (sh, ch) = self.heading.sin_cos();
        let (sc, cc) = self.climb.sin_cos();
        Vec3::new(sh * cc, sc, -ch * cc)
    }

    pub fn velocity(&self) -> Vec3 {
        self.forward() * self.speed
    }

    /// 0 at minimum speed, 1 at full afterburner speed.
    pub fn speed_fraction(&self, t: &FlightTuning) -> f32 {
        ((self.speed - t.min_speed) / (t.afterburner_speed - t.min_speed)).clamp(0.0, 1.0)
    }

    pub fn rotation(&self) -> Quat {
        // The nose points slightly into the turn, as if pulling g.
        let alpha = 0.035 + 0.12 * self.load;
        Quat::from_rotation_y(-self.heading)
            * Quat::from_rotation_x(self.climb)
            * Quat::from_rotation_z(-self.bank)
            * Quat::from_rotation_x(alpha)
    }

    /// Turn rate in radians per second for the current speed and bank.
    pub fn turn_rate(&self, t: &FlightTuning) -> f32 {
        let full = t
            .turn_rate_slow
            .lerp(t.turn_rate_fast, self.speed_fraction(t).sqrt());
        full.to_radians() * self.bank.sin() / t.max_bank.to_radians().sin()
    }

    pub fn step(&mut self, input: Controls, t: &FlightTuning, dt: f32) {
        // Engine: throttle is a lever that stays where it was left.
        self.throttle = (self.throttle + input.throttle * t.throttle_rate * dt).clamp(0.0, 1.0);
        let burner_target = input.afterburner as i8 as f32;
        self.afterburner += (burner_target - self.afterburner) * (1.0 - (-7.0 * dt).exp());

        let (target_speed, thrust) = if input.afterburner {
            (t.afterburner_speed, t.afterburner_acceleration)
        } else {
            (t.min_speed.lerp(t.max_speed, self.throttle), t.acceleration)
        };
        let gap = target_speed - self.speed;
        let mut acceleration = if gap > 0.0 {
            thrust * (gap / 45.0).min(1.0)
        } else {
            t.deceleration * (gap / 45.0).max(-1.0)
        };
        if input.throttle < 0.0 && self.throttle == 0.0 && self.speed > t.min_speed {
            acceleration += t.airbrake * input.throttle;
        }
        acceleration -= GRAVITY * t.gravity_effect * self.climb.sin();
        acceleration -= t.turn_drag * self.load * self.load;
        self.speed = (self.speed + acceleration * dt).max(t.min_speed * 0.8);

        // Roll, then turn: the turn only builds as fast as the wings bank.
        let bank_target = input.turn * t.max_bank.to_radians();
        spring(
            &mut self.bank,
            &mut self.bank_velocity,
            bank_target,
            t.roll_response,
            dt,
        );
        self.load = (self.bank.sin() / t.max_bank.to_radians().sin())
            .abs()
            .min(1.0);
        self.heading = wrap_angle(self.heading + self.turn_rate(t) * dt);

        // Releasing the stick levels the aircraft. The climb fades out below the ceiling.
        let limit = if input.climb >= 0.0 {
            t.max_climb_angle
        } else {
            t.max_dive_angle
        };
        let mut climb_target = input.climb * limit.to_radians();
        let headroom = ((t.ceiling - self.position.y) / 500.0).clamp(-0.3, 1.0);
        climb_target = climb_target.min(headroom * t.max_climb_angle.to_radians());
        spring(
            &mut self.climb,
            &mut self.climb_velocity,
            climb_target,
            t.pitch_response,
            dt,
        );

        self.position += self.velocity() * dt;
    }
}

/// Critically damped spring: fast, no overshoot, stable for any time step.
pub fn spring(value: &mut f32, velocity: &mut f32, target: f32, frequency: f32, dt: f32) {
    let decay = (-frequency * dt).exp();
    let offset = *value - target;
    let c = *velocity + frequency * offset;
    *value = target + (offset + c * dt) * decay;
    *velocity = (*velocity - c * frequency * dt) * decay;
}

pub fn wrap_angle(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// Overrides the turn input outside the play area so the player cannot get lost over open sea.
fn keep_in_area(state: &mut FlightState, input: &mut Controls, radius: f32) {
    let flat = Vec2::new(state.position.x, state.position.z);
    let distance = flat.length();
    let to_centre = (-flat.x).atan2(flat.y);
    let error = wrap_angle(to_centre - state.heading);
    if distance > radius {
        state.leaving_area = true;
    } else if error.abs() < 0.5 || distance < radius - 900.0 {
        state.leaving_area = false;
    }
    if state.leaving_area {
        input.turn = (error * 1.6).clamp(-1.0, 1.0);
    }
}

#[derive(Message)]
pub struct Crashed {
    pub position: Vec3,
    pub velocity: Vec3,
    pub on_water: bool,
}

pub fn fly(
    time: Res<Time>,
    tuning: Res<Tuning>,
    terrain: Res<Terrain>,
    mut input: ResMut<Controls>,
    obstacles: Query<(&GlobalTransform, &Obstacle)>,
    mut aircraft: Single<(&mut FlightState, &mut Transform)>,
    mut crashed: MessageWriter<Crashed>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let (state, transform) = &mut *aircraft;
    let t = &tuning.flight;
    keep_in_area(state, &mut input, t.play_radius);

    // Sub-steps keep collisions reliable at 470 m/s even after a frame hitch.
    let dt = time.delta_secs().min(0.1);
    let steps = (dt / (1.0 / 120.0)).ceil().max(1.0);
    for _ in 0..steps as u32 {
        state.step(*input, t, dt / steps);

        let ground = terrain.height(state.position.x, state.position.z);
        let hit_ground = state.position.y - t.crash_clearance < ground.max(0.0);
        let hit_obstacle = obstacles
            .iter()
            .any(|(place, o)| o.contains(place, state.position));
        if hit_ground || hit_obstacle {
            crashed.write(Crashed {
                position: state.position,
                velocity: state.velocity(),
                on_water: hit_ground && ground < 0.0,
            });
            next_state.set(GameState::Crashed);
            break;
        }
    }

    transform.translation = state.position;
    transform.rotation = state.rotation();
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn tuning() -> FlightTuning {
        Tuning::default().flight
    }

    fn fly_for(state: &mut FlightState, input: Controls, seconds: f32) {
        let t = tuning();
        for _ in 0..(seconds / DT) as u32 {
            state.step(input, &t, DT);
        }
    }

    fn at_speed(speed: f32) -> FlightState {
        FlightState::at(Vec3::Y * 1000.0, 0.0, speed, &tuning())
    }

    #[test]
    fn level_flight_holds_altitude_heading_and_speed() {
        let mut s = at_speed(200.0);
        fly_for(&mut s, Controls::default(), 10.0);
        assert!((s.position.y - 1000.0).abs() < 0.1);
        assert!(s.heading.abs() < 1e-4);
        assert!((s.speed - 200.0).abs() < 2.0);
        assert!(s.position.z < -1900.0, "heading 0 flies north (-Z)");
    }

    #[test]
    fn right_input_banks_right_and_turns_clockwise() {
        let mut s = at_speed(200.0);
        fly_for(
            &mut s,
            Controls {
                turn: 1.0,
                ..default()
            },
            1.0,
        );
        assert!(s.bank > 1.0 && s.heading > 0.3 && s.position.x > 0.0);
        // Model space: banking right lowers the right wing (+X).
        assert!((s.rotation() * Vec3::X).y < -0.5);
    }

    #[test]
    fn turn_radius_grows_with_speed() {
        let t = tuning();
        let radius = |speed: f32| {
            let mut s = at_speed(speed);
            s.bank = t.max_bank.to_radians();
            s.speed / s.turn_rate(&t)
        };
        assert!(radius(105.0) < 130.0);
        assert!(radius(285.0) > 2.0 * radius(150.0));
        assert!(radius(470.0) > 900.0);
    }

    #[test]
    fn afterburner_goes_supersonic_and_releases_back_to_throttle_speed() {
        let t = tuning();
        let mut s = at_speed(200.0);
        fly_for(
            &mut s,
            Controls {
                afterburner: true,
                ..default()
            },
            5.0,
        );
        assert!(s.speed > SPEED_OF_SOUND && s.speed <= t.afterburner_speed + 1.0);
        fly_for(&mut s, Controls::default(), 12.0);
        assert!(
            (s.speed - 200.0).abs() < 5.0,
            "throttle lever is kept, got {}",
            s.speed
        );
    }

    #[test]
    fn climb_stops_at_ceiling_and_levels_out_when_released() {
        let t = tuning();
        let mut s = at_speed(280.0);
        fly_for(
            &mut s,
            Controls {
                climb: 1.0,
                ..default()
            },
            60.0,
        );
        assert!(s.position.y < t.ceiling + 20.0, "altitude {}", s.position.y);
        let mut s = at_speed(200.0);
        fly_for(
            &mut s,
            Controls {
                climb: -1.0,
                ..default()
            },
            1.0,
        );
        assert!(s.climb < -0.5 && s.position.y < 1000.0);
        fly_for(&mut s, Controls::default(), 3.0);
        assert!(s.climb.abs() < 0.01);
    }

    #[test]
    fn model_is_frame_rate_independent() {
        let t = tuning();
        let input = Controls {
            turn: 0.8,
            climb: 0.4,
            ..default()
        };
        let run = |dt: f32| {
            let mut s = at_speed(200.0);
            for _ in 0..(3.0 / dt).round() as u32 {
                s.step(input, &t, dt);
            }
            s
        };
        let (slow, fast) = (run(1.0 / 30.0), run(1.0 / 240.0));
        assert!((slow.position - fast.position).length() < 12.0);
        assert!((slow.heading - fast.heading).abs() < 0.06);
    }

    #[test]
    fn leaving_the_area_turns_the_aircraft_back() {
        let t = tuning();
        let mut s = FlightState::at(Vec3::new(0.0, 500.0, -11_150.0), 0.0, 250.0, &t);
        for _ in 0..(40.0 / DT) as u32 {
            let mut input = Controls::default();
            keep_in_area(&mut s, &mut input, t.play_radius);
            s.step(input, &t, DT);
            assert!(s.position.xz().length() < t.play_radius + 2500.0);
        }
        assert!(s.position.xz().length() < t.play_radius);
    }
}
