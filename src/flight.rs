//! Arcade flight model. `FlightState::step` is plain math without ECS types, so it can be tested.
//! It runs in `FixedUpdate`; the picture shows the state between the last two ticks (`Shown`).

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::{
    GameState,
    config::{FlightTuning, Tuning},
    damage::DamageState,
    handling::Handling,
    input::Controls,
    landmarks::Obstacle,
    missile::Rack,
    terrain::Terrain,
};

pub const KNOTS: f32 = 1.943_84;
pub const FEET: f32 = 3.280_84;
pub const SPEED_OF_SOUND: f32 = 340.0;
const GRAVITY: f32 = 9.81;
const TICKS_PER_SECOND: f64 = 120.0;

/// The player starts over the sea, passes the carrier and heads for the fjord. X and Z; the
/// altitude is a tuning value.
const START_POSITION: Vec2 = Vec2::new(-1385.0, 5700.0);
const START_HEADING: f32 = 0.0;

/// The aircraft flown by the person at the controls. There is exactly one. Camera, instruments and the
/// end of the flight belong to it; other aircraft have a `FlightState` as well.
#[derive(Component)]
pub struct Player;

/// The one authoritative state of a flight.
#[derive(Component, Clone, PartialEq, Debug)]
pub struct FlightState {
    pub position: Vec3,
    /// Radians, 0 = north (-Z), clockwise positive like a compass.
    pub heading: f32,
    /// Flight path angle in radians, positive climbs.
    pub climb: f32,
    pub climb_velocity: f32,
    /// -1..1, share of the possible turn rate, positive turns right. Follows the stick smoothly.
    pub turn: f32,
    pub turn_velocity: f32,
    pub speed: f32,
    /// 0..1, a lever that stays where it was left.
    pub throttle: f32,
    /// 0..1, spools up and down. Thrust, flames and instruments all follow this one value.
    pub afterburner: f32,
    /// Set while the aircraft is being steered back into the play area.
    pub leaving_area: bool,
    stunt: Option<Stunt>,
    /// Each press of the button starts one roll. True at first, so a button still held from
    /// before a restart starts nothing. The same after a pause.
    roll_held: bool,
    /// For how many seconds the stick has been pulled back all the way.
    pull: f32,
    /// Radians of the loop flown so far. Added to `climb` it gives the flight path angle.
    loop_angle: f32,
    /// Radians of the roll so far. Only for the eye: a roll does not change the flight path.
    roll_angle: f32,
    previous: Pose,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stunt {
    /// `direction` is 1 to the right and -1 to the left, `time` counts seconds.
    Roll { direction: f32, time: f32 },
    /// Metres. Measured by distance instead of time, a loop is closed at any change of speed. It goes on
    /// from the climb in which it began: `climb` is its angle, `rise` how fast that still grew, in radians
    /// over the whole length.
    Loop {
        flown: f32,
        length: f32,
        climb: f32,
        rise: f32,
    },
}

/// Up to this share of the stick to one side counts as straight.
const STRAIGHT: f32 = 0.3;
/// The stick is back all the way from this share on. A little less climbs without a loop.
const FULL_PULL: f32 = 0.95;
/// Seconds it has to stay there, so that a short pull to get out of the way is no loop.
const PULL_TIME: f32 = 1.0;
/// Seconds after a loop in which nothing may be in the way either.
const WAY_OUT: f32 = 2.0;

/// What is blended between two ticks.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Pose {
    position: Vec3,
    heading: f32,
    climb: f32,
    turn: f32,
    loop_angle: f32,
    roll_angle: f32,
}

impl FlightState {
    pub fn start(t: &FlightTuning) -> Self {
        let position = Vec3::new(START_POSITION.x, t.start_altitude, START_POSITION.y);
        Self::at(position, START_HEADING, t.start_speed, t)
    }

    pub fn at(position: Vec3, heading: f32, speed: f32, t: &FlightTuning) -> Self {
        Self {
            position,
            heading,
            climb: 0.0,
            climb_velocity: 0.0,
            turn: 0.0,
            turn_velocity: 0.0,
            speed,
            throttle: ((speed - t.min_speed) / (t.max_speed - t.min_speed)).clamp(0.0, 1.0),
            afterburner: 0.0,
            leaving_area: false,
            stunt: None,
            roll_held: true,
            pull: 0.0,
            loop_angle: 0.0,
            roll_angle: 0.0,
            previous: Pose {
                position,
                heading,
                climb: 0.0,
                turn: 0.0,
                loop_angle: 0.0,
                roll_angle: 0.0,
            },
        }
    }

    pub fn forward(&self) -> Vec3 {
        let (sh, ch) = self.heading.sin_cos();
        let (sc, cc) = (self.climb + self.loop_angle).sin_cos();
        Vec3::new(sh * cc, sc, -ch * cc)
    }

    /// Nose, right and up along the flight path, for whoever needs to know its sides. Without lean and rolls,
    /// which are only for the eye.
    pub fn facing(&self) -> Quat {
        Quat::from_rotation_y(-self.heading) * Quat::from_rotation_x(self.climb + self.loop_angle)
    }

    pub fn velocity(&self) -> Vec3 {
        self.forward() * self.speed
    }

    /// 0 at minimum speed, 1 at full afterburner speed.
    pub fn speed_fraction(&self, t: &FlightTuning) -> f32 {
        ((self.speed - t.min_speed) / (t.afterburner_speed - t.min_speed)).clamp(0.0, 1.0)
    }

    /// How hard the aircraft is being pulled around, 0..1. Drives vapour and wing-tip trails.
    pub fn load(&self) -> f32 {
        // Strongest halfway through a stunt.
        let stunt = (1.0 - (self.loop_angle + self.roll_angle).cos()) / 2.0;
        self.turn.abs().max(stunt)
    }

    pub fn looping(&self) -> bool {
        matches!(self.stunt, Some(Stunt::Loop { .. }))
    }

    /// The direction of the present roll: 1 to the right, -1 to the left.
    pub fn rolling(&self) -> Option<f32> {
        match self.stunt {
            Some(Stunt::Roll { direction, .. }) => Some(direction),
            _ => None,
        }
    }

    /// Roughly how high the aircraft is in its loop: 0 at the bottom, 1 at the top.
    pub fn loop_lift(&self) -> f32 {
        (1.0 - self.loop_angle.cos()) / 2.0
    }

    /// How far the drawn aircraft leans, in radians, positive to the right. It shows the turn that
    /// is actually flown. Like `pitch` it is only for the eye: the simulation never reads it.
    pub fn bank(&self, t: &FlightTuning) -> f32 {
        self.turn * t.max_bank.to_radians()
    }

    /// How far the drawn nose is raised, in radians. A fixed share of the flight path angle: at the
    /// full angle the camera would see a diving aircraft edge-on.
    pub fn pitch(&self, t: &FlightTuning) -> f32 {
        self.climb * t.max_pitch / t.max_climb_angle.max(t.max_dive_angle)
    }

    /// The drawn attitude. The model's nose is -Z and its right wing +X, so there is nothing to
    /// correct here or anywhere else.
    pub fn rotation(&self, t: &FlightTuning) -> Quat {
        Quat::from_rotation_y(-self.heading)
            * Quat::from_rotation_x(self.pitch(t) + self.loop_angle)
            * Quat::from_rotation_z(-self.bank(t) - self.roll_angle)
    }

    /// One tick of the aircraft of the player: a `step`, and before it the decision whether the pull goes
    /// over into a loop. Enemies only `step`, so they never fly loops. `touches` tells whether something is
    /// in the way between two points.
    pub fn step_by_hand(
        &mut self,
        input: Controls,
        t: &FlightTuning,
        dt: f32,
        touches: impl Fn(Vec3, Vec3) -> bool,
    ) {
        if self.pulls_over(&input, t, dt) {
            if self.room_for_loop(input, t, dt, touches) {
                self.start_loop(t);
            } else {
                // It climbs on instead, and looks again after a while.
                self.pull = 0.0;
            }
        }
        self.step(input, t, dt);
    }

    /// One tick. Everything changes here exactly once, in this order: engine, speed, stunt,
    /// heading, climb, position. `t.handling` is what damage has left of these values. It only changes what the
    /// aircraft moves towards and how fast, never the state itself, so nothing ever jumps.
    pub fn step(&mut self, mut input: Controls, t: &FlightTuning, dt: f32) {
        self.settle();

        // Braking puts the afterburner out, so the two never work against each other.
        let braking = (-input.throttle).clamp(0.0, 1.0);
        let boost = input.afterburner && braking == 0.0 && t.handling.thrust > 0.0;
        let lever = input.throttle.clamp(-1.0, 1.0) * t.throttle_rate;
        self.throttle = (self.throttle + lever * dt).clamp(0.0, 1.0);
        self.afterburner +=
            (boost as i8 as f32 - self.afterburner) * (1.0 - (-t.afterburner_response * dt).exp());
        self.speed = (self.speed + self.acceleration(braking, t) * dt)
            .min(t.afterburner_speed)
            .max(t.min_speed);

        if !input.roll {
            self.roll_held = false;
        } else if !self.roll_held {
            // The button may come before the turn, but one pressed during a stunt is used up.
            self.roll_held = self.stunt.is_some() || self.start_roll(input.turn);
        }
        self.continue_stunt(t, dt);
        if self.looping() {
            input.turn = 0.0;
        }

        spring(
            &mut self.turn,
            &mut self.turn_velocity,
            input.turn.clamp(-1.0, 1.0) * t.handling.turn(input.turn),
            t.turn_response * t.handling.response,
            dt,
        );
        self.heading = wrap_angle(self.heading + max_turn_rate(self.speed, t) * self.turn * dt);

        if !self.looping() {
            self.follow_stick(input.climb, t, dt);
        }
        self.position += self.velocity() * dt;
    }

    /// The stick asks for a flight path angle, and with it for a climb or sink rate. Releasing it levels the
    /// aircraft at the altitude reached.
    fn follow_stick(&mut self, stick: f32, t: &FlightTuning, dt: f32) {
        let steepest = if stick >= 0.0 {
            t.max_climb_angle * t.handling.climb
        } else {
            t.max_dive_angle
        };
        let wanted = stick.clamp(-1.0, 1.0) * steepest.to_radians();
        let response = t.pitch_response * t.handling.response;
        // Climbs fade out below the ceiling, slowly enough for the spring to follow without
        // swinging (up to 4/27 of its frequency).
        let (lowest, highest) = self.climb_limits(response / 7.0, t);
        spring(
            &mut self.climb,
            &mut self.climb_velocity,
            wanted.clamp(lowest, highest),
            response,
            dt,
        );
        // The spring lags a little behind. This is what guarantees the limits, with the whole response, or
        // damage in a climb just below the ceiling would push the nose down at once.
        let (lowest, highest) = self.climb_limits(t.pitch_response, t);
        self.climb = self.climb.clamp(lowest, highest);
    }

    /// To the side of the turn. Tells whether there was one.
    fn start_roll(&mut self, turn: f32) -> bool {
        if turn.abs() > STRAIGHT {
            self.stunt = Some(Stunt::Roll {
                direction: turn.signum(),
                time: 0.0,
            });
        }
        self.stunt.is_some()
    }

    /// One tick of pulling: whether the climb goes over into a loop now. Fast enough, straight, and the
    /// stick back all the way until the nose is as high as a climb gets. One loop per pull: whoever holds
    /// on climbs on after it. Without an engine it hardly climbs, so it does not go over either.
    fn pulls_over(&mut self, input: &Controls, t: &FlightTuning, dt: f32) -> bool {
        if input.climb < FULL_PULL {
            self.pull = 0.0;
            return false;
        }
        if input.turn.abs() > STRAIGHT || self.leaving_area {
            self.pull = self.pull.min(0.0);
            return false;
        }
        self.pull += dt;
        let steepest = angle_of_rate(t.max_vertical_speed, self.speed);
        let angle = (t.max_climb_angle * t.handling.climb).to_radians();
        self.pull >= PULL_TIME
            && self.stunt.is_none()
            && self.speed >= t.loop_speed
            && t.handling.thrust > 0.0
            && self.climb > 0.9 * steepest.min(angle)
    }

    /// Flies the loop in thought first, and the climb out of it: whether that stays below the ceiling and
    /// touches nothing.
    fn room_for_loop(
        &self,
        input: Controls,
        t: &FlightTuning,
        dt: f32,
        touches: impl Fn(Vec3, Vec3) -> bool,
    ) -> bool {
        let mut ahead = self.clone();
        ahead.start_loop(t);
        let mut after = 0.0;
        while after < WAY_OUT {
            let from = ahead.position;
            ahead.step(input, t, dt);
            if ahead.position.y > t.ceiling || touches(from, ahead.position) {
                return false;
            }
            if !ahead.looping() {
                after += dt;
            }
        }
        true
    }

    fn start_loop(&mut self, t: &FlightTuning) {
        self.stunt = Some(Stunt::Loop {
            flown: 0.0,
            length: self.speed * t.loop_duration,
            climb: self.climb,
            rise: self.climb_velocity * t.loop_duration,
        });
        self.climb_velocity = 0.0;
        // Not again until the stick is let go.
        self.pull = f32::NEG_INFINITY;
    }

    fn continue_stunt(&mut self, t: &FlightTuning, dt: f32) {
        // Starts and ends gently.
        let gently = |progress: f32| progress * progress * (3.0 - 2.0 * progress);
        let angle = |progress: f32| TAU * gently(progress);
        (self.loop_angle, self.roll_angle) = (0.0, 0.0);
        let progress = match &mut self.stunt {
            None => return,
            Some(Stunt::Roll { direction, time }) => {
                *time += dt;
                let progress = *time / t.roll_duration;
                self.roll_angle = *direction * angle(progress);
                progress
            }
            Some(Stunt::Loop {
                flown,
                length,
                climb,
                rise,
            }) => {
                *flown += self.speed * dt;
                let progress = (*flown / *length).min(1.0);
                self.loop_angle = angle(progress);
                // The climb fades out on the way round, so there is no kink at the start and it ends level.
                let left = 1.0 - progress;
                self.climb = *climb * (1.0 - gently(progress)) + *rise * progress * left * left;
                progress
            }
        };
        if progress >= 1.0 {
            self.stunt = None;
            (self.loop_angle, self.roll_angle) = (0.0, 0.0);
        }
    }

    /// Steepest flight path angles down and up at the present speed. `fade` is the climb rate
    /// allowed per metre below the ceiling: none is left at the ceiling itself, so the aircraft
    /// arrives there gently and cannot pass it.
    fn climb_limits(&self, fade: f32, t: &FlightTuning) -> (f32, f32) {
        let headroom = (t.ceiling - self.position.y).max(0.0);
        let angle = |rate: f32| angle_of_rate(rate, self.speed);
        (
            -angle(t.max_vertical_speed),
            angle((headroom * fade).min(t.max_vertical_speed)),
        )
    }

    /// The engine pulls towards a single target speed and eases off just before it, so the speed
    /// never overshoots. Climbing and hard turns cost some of it, diving adds some.
    fn acceleration(&self, braking: f32, t: &FlightTuning) -> f32 {
        let thrust = t.handling.thrust;
        let target = t
            .min_speed
            .lerp(t.max_speed, self.throttle * thrust)
            .lerp(t.afterburner_speed, self.afterburner * thrust);
        let gap = target - self.speed;
        let strength = if gap > 0.0 {
            t.acceleration
                .lerp(t.afterburner_acceleration, self.afterburner)
                * thrust
        } else {
            t.deceleration + t.airbrake * braking
        };
        strength * (gap / t.speed_ease).clamp(-1.0, 1.0)
            - GRAVITY * t.gravity_effect * self.forward().y
            - t.turn_drag * self.turn * self.turn
    }

    /// A button pressed during a pause was not meant for the flight.
    pub fn ignore_held_roll(&mut self) {
        self.roll_held = true;
    }

    /// Ends the flight where it is. The attitude stays, the camera is still looking at it.
    fn wreck(&mut self) {
        self.speed = 0.0;
        self.throttle = 0.0;
        self.afterburner = 0.0;
        self.settle();
    }

    /// Makes the current pose the last one: nothing to blend until the next tick.
    fn settle(&mut self) {
        self.previous = Pose {
            position: self.position,
            heading: self.heading,
            climb: self.climb,
            turn: self.turn,
            loop_angle: self.loop_angle,
            roll_angle: self.roll_angle,
        };
    }

    /// The state for the picture, `t` = 0 at the previous tick and 1 at the current one.
    fn blended(&self, t: f32) -> Self {
        let from = &self.previous;
        // Along the shorter way round, also where a full circle ends at 0 again.
        let angle = |from: f32, to: f32| wrap_angle(from + wrap_angle(to - from) * t);
        Self {
            // Not `Vec3::lerp`, which rounds: a stopped aircraft must stand perfectly still.
            position: from.position + (self.position - from.position) * t,
            heading: angle(from.heading, self.heading),
            climb: from.climb.lerp(self.climb, t),
            turn: from.turn.lerp(self.turn, t),
            loop_angle: angle(from.loop_angle, self.loop_angle),
            roll_angle: angle(from.roll_angle, self.roll_angle),
            ..self.clone()
        }
    }
}

/// The flight path angle at which this speed climbs at this rate.
fn angle_of_rate(rate: f32, speed: f32) -> f32 {
    (rate / speed).min(1.0).asin()
}

/// Turn rate at full stick in radians per second. A power curve from `turn_rate_slow` at minimum
/// speed to `turn_rate_fast` at afterburner speed: it falls steadily, without steps or kinks.
pub fn max_turn_rate(speed: f32, t: &FlightTuning) -> f32 {
    let fade =
        (t.turn_rate_fast / t.turn_rate_slow).ln() / (t.afterburner_speed / t.min_speed).ln();
    (t.turn_rate_slow * (speed / t.min_speed).powf(fade)).to_radians()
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

/// Overrides the turn input outside the play area so nobody can get lost over open sea.
pub fn keep_in_area(state: &mut FlightState, input: &mut Controls, radius: f32) {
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

/// The first point between two ticks where the aircraft touches something. Looking at every metre
/// of the way keeps it from passing through at high speed.
pub fn first_contact(from: Vec3, to: Vec3, touches: impl Fn(Vec3) -> bool) -> Option<Vec3> {
    let steps = from.distance(to).ceil().max(1.0);
    (1..=steps as u32)
        .map(|i| from + (to - from) * (i as f32 / steps))
        .find(|&point| touches(point))
}

#[derive(Message)]
pub struct Crashed {
    pub position: Vec3,
    pub velocity: Vec3,
    pub on_water: bool,
}

/// The flight as it is drawn in this frame. Camera, effects and instruments read this, so they
/// agree with each other and move smoothly at any frame rate.
#[derive(Component, Deref)]
pub struct Shown(FlightState);

impl Shown {
    pub fn new(state: &FlightState) -> Self {
        Self(state.clone())
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
        .add_message::<Crashed>()
        .add_systems(FixedUpdate, fly.run_if(in_state(GameState::Flying)));
}

pub fn fly(
    time: Res<Time>,
    tuning: Res<Tuning>,
    terrain: Res<Terrain>,
    controls: Res<Controls>,
    obstacles: Query<(&GlobalTransform, &Obstacle)>,
    mut player: Single<(&mut FlightState, &mut DamageState, &Rack), With<Player>>,
    mut crashed: MessageWriter<Crashed>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    // A frame may hold several ticks, but the game state only changes with the next frame.
    if !matches!(*next_state, NextState::Unchanged) {
        return;
    }
    let (state, damage, rack) = &mut *player;
    let handling = Handling::of(damage, rack, &tuning.combat);
    let t = &tuning.flight.with(handling);
    let mut input = *controls;
    keep_in_area(state, &mut input, t.play_radius);
    let from = state.position;
    let touches = |from, to| collision(from, to, t, &terrain, &obstacles).is_some();
    state.step_by_hand(input, t, time.delta_secs(), touches);

    let contact = collision(from, state.position, t, &terrain, &obstacles);
    if let Some((point, on_water)) = contact {
        crash(
            point,
            on_water,
            state,
            damage,
            &mut crashed,
            &mut next_state,
        );
    }
}

/// Where an aircraft touches ground, sea or a building between two ticks, and whether that is water.
/// The sea is at 0. Nothing holds an aircraft above the surface: touching it is the end.
pub fn collision(
    from: Vec3,
    to: Vec3,
    t: &FlightTuning,
    terrain: &Terrain,
    obstacles: &Query<(&GlobalTransform, &Obstacle)>,
) -> Option<(Vec3, bool)> {
    let ground = |p: Vec3| terrain.height(p.x, p.z);
    let on_ground = |p: Vec3| p.y - t.crash_clearance < ground(p).max(0.0);
    let on_obstacle = |p: Vec3| obstacles.iter().any(|(place, o)| o.contains(place, p));
    let point = first_contact(from, to, |p| on_ground(p) || on_obstacle(p))?;
    Some((point, on_ground(point) && ground(point) < 0.0))
}

/// Ends the player's flight at this point, flown into something or shot down: explosion, wreck and
/// crash screen, once.
pub fn crash(
    position: Vec3,
    on_water: bool,
    state: &mut FlightState,
    damage: &mut DamageState,
    crashed: &mut MessageWriter<Crashed>,
    next_state: &mut NextState<GameState>,
) {
    crashed.write(Crashed {
        position,
        velocity: state.velocity(),
        on_water,
    });
    state.position = position;
    state.wreck();
    damage.destroy();
    next_state.set(GameState::Crashed);
}

/// Once per frame, before anything that looks at the aircraft.
pub fn show(
    time: Res<Time<Fixed>>,
    tuning: Res<Tuning>,
    mut aircraft: Query<(&FlightState, &mut Shown, &mut Transform, Has<Player>)>,
) {
    for (state, mut shown, mut transform, player) in &mut aircraft {
        let t = if player {
            &tuning.flight
        } else {
            &tuning.enemy_flight
        };
        shown.0 = state.blended(time.overstep_fraction());
        transform.translation = shown.position;
        transform.rotation = shown.rotation(t);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};

    use super::*;
    use crate::{
        aircraft::{Aircraft, Pose},
        camera,
        combat::{self, Team, tests::equipped},
        input::Actions,
    };

    const TICK: f32 = 1.0 / TICKS_PER_SECOND as f32;

    fn tuning() -> FlightTuning {
        Tuning::default().flight
    }

    fn both() -> [FlightTuning; 2] {
        Aircraft::ALL.map(|aircraft| Tuning::built_in(aircraft).flight)
    }

    fn fly_for(state: &mut FlightState, input: Controls, seconds: f32) {
        fly_with(&tuning(), state, input, seconds);
    }

    fn fly_with(t: &FlightTuning, state: &mut FlightState, input: Controls, seconds: f32) {
        for _ in 0..(seconds / TICK).round() as u32 {
            state.step(input, t, TICK);
        }
    }

    /// As the player flies, with nothing in the way; returns every tick.
    fn by_hand(
        t: &FlightTuning,
        state: &mut FlightState,
        input: Controls,
        seconds: f32,
    ) -> Vec<FlightState> {
        (0..(seconds / TICK).round() as u32)
            .map(|_| {
                state.step_by_hand(input, t, TICK, |_, _| false);
                state.clone()
            })
            .collect()
    }

    fn at_speed(speed: f32) -> FlightState {
        level(&tuning(), speed)
    }

    fn level(t: &FlightTuning, speed: f32) -> FlightState {
        FlightState::at(Vec3::Y * 1000.0, 0.0, speed, t)
    }

    fn turning(turn: f32) -> Controls {
        Controls { turn, ..default() }
    }

    fn throttling(throttle: f32) -> Controls {
        Controls {
            throttle,
            ..default()
        }
    }

    const BOOST: Controls = Controls {
        turn: 0.0,
        climb: 0.0,
        throttle: 0.0,
        afterburner: true,
        roll: false,
        fire: false,
    };

    #[test]
    fn without_input_nothing_changes() {
        for speed in [105.0, 200.0, 285.0] {
            let mut s = at_speed(speed);
            fly_for(&mut s, Controls::default(), 10.0);
            assert!((s.position.y - 1000.0).abs() < 0.1);
            assert_eq!((s.heading, s.position.x), (0.0, 0.0));
            assert!((s.speed - speed).abs() < 0.01);
            assert!((s.position.z + 10.0 * speed).abs() < 1.0, "flies north");
        }
    }

    #[test]
    fn throttle_stays_where_it_was_left() {
        let mut s = at_speed(200.0);
        fly_for(&mut s, throttling(1.0), 0.5);
        let throttle = s.throttle;
        fly_for(&mut s, Controls::default(), 10.0);
        let speed = s.speed;
        assert!(speed > 230.0 && s.throttle == throttle);
        fly_for(&mut s, turning(1.0), 5.0);
        assert!(s.speed < speed - 5.0, "hard turns cost speed");
        fly_for(&mut s, Controls::default(), 15.0);
        assert!((s.speed - speed).abs() < 0.5, "and it comes back");
    }

    #[test]
    fn speed_changes_never_jump_or_overshoot() {
        for t in both() {
            let mut s = level(&t, t.min_speed);
            for (input, seconds, target) in [
                (throttling(1.0), 15.0, t.max_speed),
                (throttling(-1.0), 15.0, t.min_speed),
                (BOOST, 15.0, t.afterburner_speed),
                (Controls::default(), 30.0, t.min_speed),
            ] {
                let direction = (target - s.speed).signum();
                for _ in 0..(seconds / TICK) as u32 {
                    let before = s.speed;
                    s.step(input, &t, TICK);
                    let change = (s.speed - before) * direction;
                    assert!((-1e-4..1.1).contains(&change), "{change} m/s in one tick");
                    assert!((target - s.speed) * direction > -0.01, "overshoot");
                }
                assert!((s.speed - target).abs() < 1.0, "{} of {target}", s.speed);
            }
        }
    }

    #[test]
    fn speed_stays_within_its_limits_whatever_the_player_does() {
        for t in both() {
            let mut random = crate::Random::new(3);
            let mut s = level(&t, 200.0);
            for _ in 0..600 {
                // Beyond -1..1 on purpose.
                let input = Controls {
                    turn: random.range(-1.5..1.5),
                    climb: random.range(-1.0..1.0),
                    throttle: random.range(-1.0..1.0),
                    afterburner: random.unit() < 0.4,
                    roll: random.unit() < 0.2,
                    fire: false,
                };
                for _ in 0..60 {
                    let before = s.clone();
                    s.step(input, &t, TICK);
                    assert!((t.min_speed..=t.afterburner_speed).contains(&s.speed));
                    assert!((-PI..=PI).contains(&s.heading) && s.position.is_finite());
                    let moved = s.position.distance(before.position);
                    assert!(
                        (moved - s.speed * TICK).abs() < 0.02,
                        "moves as fast as it says"
                    );
                    let turned = wrap_angle(s.heading - before.heading).abs();
                    assert!(turned <= max_turn_rate(s.speed, &t) * TICK * 1.001);
                }
            }
        }
    }

    #[test]
    fn hard_turn_at_minimum_speed_does_not_slow_down_further() {
        let t = tuning();
        let mut s = at_speed(t.min_speed);
        fly_for(&mut s, turning(1.0), 10.0);
        assert_eq!(s.speed, t.min_speed);
    }

    #[test]
    fn afterburner_is_faster_than_full_throttle_and_fades_out() {
        let t = tuning();
        let mut dry = at_speed(200.0);
        fly_for(&mut dry, throttling(1.0), 2.0);
        let mut s = at_speed(200.0);
        fly_for(&mut s, BOOST, 2.0);
        assert!(s.speed > dry.speed + 80.0 && s.afterburner > 0.99);
        fly_for(&mut s, BOOST, 10.0);
        assert!(s.speed > t.afterburner_speed - 1.0 && s.speed <= t.afterburner_speed);

        fly_for(&mut s, Controls::default(), 0.5);
        assert!(s.afterburner < 0.05, "flame out");
        assert!(s.speed > 440.0, "no sudden brake");
        fly_for(&mut s, Controls::default(), 15.0);
        assert!((s.speed - 200.0).abs() < 1.0, "back to the throttle speed");
    }

    #[test]
    fn braking_wins_over_the_afterburner() {
        let both = Controls {
            throttle: -1.0,
            ..BOOST
        };
        let mut s = at_speed(285.0);
        fly_for(&mut s, BOOST, 2.0);
        let mut brake_only = s.clone();
        fly_for(&mut s, both, 3.0);
        fly_for(&mut brake_only, throttling(-1.0), 3.0);
        assert_eq!(s, brake_only);
        assert!(s.afterburner < 0.01 && s.speed < 200.0);
    }

    #[test]
    fn right_input_banks_right_and_turns_clockwise() {
        let mut s = at_speed(200.0);
        fly_for(&mut s, turning(1.0), 1.0);
        assert!(s.turn > 0.9 && s.heading > 0.3 && s.position.x > 0.0);
        // Model space: banking right lowers the right wing (+X).
        assert!((s.rotation(&tuning()) * Vec3::X).y < -0.5);
    }

    #[test]
    fn left_and_right_turns_mirror_each_other() {
        let (mut left, mut right) = (at_speed(200.0), at_speed(200.0));
        fly_for(&mut left, turning(-0.7), 6.0);
        fly_for(&mut right, turning(0.7), 6.0);
        assert!((left.position.x + right.position.x).abs() < 0.05);
        assert!((left.position.z - right.position.z).abs() < 0.05);
        assert!(wrap_angle(left.heading + right.heading).abs() < 1e-4);
    }

    #[test]
    fn turn_rate_falls_smoothly_with_speed_and_follows_the_stick() {
        for t in both() {
            let rate = |speed| max_turn_rate(speed, &t).to_degrees();
            assert!((rate(t.min_speed) - t.turn_rate_slow).abs() < 0.01);
            assert!((rate(t.afterburner_speed) - t.turn_rate_fast).abs() < 0.01);
            let speeds = t.min_speed as u32..t.afterburner_speed as u32;
            let falls: Vec<f32> = speeds
                .map(|v| rate(v as f32) - rate(v as f32 + 1.0))
                .collect();
            assert!(falls.iter().all(|f| (0.0..0.5).contains(f)), "no step");
            assert!(
                falls.windows(2).all(|w| (w[0] - w[1]).abs() < 0.01),
                "no kink"
            );

            for stick in [0.25, 0.5, 1.0] {
                let mut s = level(&t, 200.0);
                fly_with(&t, &mut s, turning(stick), 3.0);
                assert!((s.turn - stick).abs() < 0.001);
            }
        }
    }

    #[test]
    fn slower_turns_are_tighter() {
        let t = tuning();
        // Width of a half circle flown from level flight.
        let width = |speed: f32, burner: bool| {
            let mut s = at_speed(speed);
            let mut turned = 0.0;
            while turned < PI {
                let before = s.heading;
                let input = Controls {
                    afterburner: burner,
                    ..turning(1.0)
                };
                s.step(input, &t, TICK);
                turned += wrap_angle(s.heading - before);
            }
            s.position.x
        };
        let widths = [
            width(t.min_speed, false),
            width(190.0, false),
            width(t.max_speed, false),
            width(t.afterburner_speed, true),
        ];
        assert!(widths.windows(2).all(|w| w[1] > 1.7 * w[0]), "{widths:?}");
    }

    #[test]
    fn heading_passes_south_in_both_directions() {
        for direction in [1.0, -1.0] {
            let t = tuning();
            let mut s = at_speed(200.0);
            let mut total = 0.0;
            for _ in 0..120 * 20 {
                let before = s.heading;
                s.step(turning(direction), &t, TICK);
                let change = wrap_angle(s.heading - before) * direction;
                assert!((0.0..0.02).contains(&change), "turns on without a jump");
                total += change;
            }
            assert!(total > 2.0 * TAU, "two full circles");
        }
    }

    #[test]
    fn looks_have_no_effect_on_the_flight_path() {
        let flat = FlightTuning {
            max_bank: 5.0,
            max_pitch: 1.0,
            ..tuning()
        };
        let input = Controls {
            turn: 0.8,
            climb: 0.6,
            ..BOOST
        };
        let (mut a, mut b) = (at_speed(200.0), at_speed(200.0));
        for _ in 0..600 {
            a.step(input, &tuning(), TICK);
            b.step(input, &flat, TICK);
        }
        assert_eq!(a, b);
        assert!(a.bank(&tuning()) > 5.0 * b.bank(&flat));
        assert!(a.pitch(&tuning()) > 5.0 * b.pitch(&flat));
    }

    #[test]
    fn drawn_aircraft_leans_into_the_turn_and_points_where_it_flies() {
        let t = tuning();
        for turn in [-1.0, -0.4, 0.0, 0.4, 1.0] {
            for climb in [-1.0, 0.0, 1.0] {
                let mut s = at_speed(200.0);
                let input = Controls {
                    turn,
                    climb,
                    ..default()
                };
                fly_for(&mut s, input, 3.0);
                let drawn = s.rotation(&t);
                let (nose, right, up) = (drawn * Vec3::NEG_Z, drawn * Vec3::X, drawn * Vec3::Y);
                assert!(
                    (nose.x.atan2(-nose.z) - s.heading).abs() < 1e-3,
                    "nose off course"
                );
                assert!((nose.y.asin().to_degrees() - s.pitch(&t).to_degrees()).abs() < 0.01);
                let steepest = if climb > 0.0 { 46.0 } else { 42.0 };
                let expected = t.max_pitch * climb * steepest / 46.0;
                assert!((s.pitch(&t).to_degrees() - expected).abs() < 0.1);
                assert!((s.bank(&t).to_degrees() - t.max_bank * turn).abs() < 0.1);
                assert!(right.y * turn <= 0.0 && (turn == 0.0) == (right.y.abs() < 1e-4));
                assert!(up.y > 0.6, "never on its back");
            }
        }
    }

    #[test]
    fn attitude_stays_within_its_limits_and_changes_smoothly() {
        let t = tuning();
        let mut random = crate::Random::new(11);
        let mut s = FlightState::at(Vec3::Y * 1500.0, 3.0, 200.0, &t);
        let (mut last, mut last_change) = (s.rotation(&t), 0.0f32);
        for _ in 0..400 {
            // Full keys, changing up to four times a second: the hardest a player can ask for.
            let mut key = || random.range(-1.5..1.5f32).round();
            let input = Controls {
                turn: key(),
                climb: key(),
                throttle: key(),
                afterburner: key() > 0.0,
                roll: false,
                fire: false,
            };
            for _ in 0..30 {
                s.step(input, &t, TICK);
                assert!(s.bank(&t).to_degrees().abs() <= t.max_bank + 0.01);
                assert!(s.pitch(&t).to_degrees().abs() <= t.max_pitch + 0.01);
                let now = s.rotation(&t);
                assert!(now.is_normalized());
                let change = last.angle_between(now).to_degrees();
                assert!(change < 3.0, "jumps {change} degrees in a tick");
                assert!((change - last_change).abs() < 0.6, "jerks");
                (last, last_change) = (now, change);
            }
        }
    }

    #[test]
    fn attitude_returns_to_level_without_swinging() {
        let t = tuning();
        for (turn, climb) in [(1.0, 0.0), (-1.0, 1.0), (1.0, -1.0), (0.0, -1.0)] {
            let mut s = at_speed(200.0);
            let input = Controls {
                turn,
                climb,
                ..default()
            };
            fly_for(&mut s, input, 2.0);
            let (mut bank, mut pitch) = (s.bank(&t) * turn, s.pitch(&t) * climb);
            for _ in 0..(3.0 / TICK) as u32 {
                s.step(Controls::default(), &t, TICK);
                let (b, p) = (s.bank(&t) * turn, s.pitch(&t) * climb);
                assert!(b >= 0.0 && b <= bank, "bank swings");
                assert!(p >= 0.0 && p <= pitch + 1e-3, "pitch swings");
                (bank, pitch) = (b, p);
            }
            assert!(bank < 0.001 && pitch < 0.001, "{bank} {pitch}");
        }
    }

    #[test]
    fn keys_turn_smoothly_and_reverse_without_overshoot() {
        let t = tuning();
        let mut s = at_speed(200.0);
        let (mut previous, mut last_change) = (0.0, 0.0f32);
        for (turn, direction, seconds) in [(1.0, 1.0, 1.5), (-1.0, -1.0, 2.0), (0.0, 1.0, 2.0)] {
            for _ in 0..(seconds / TICK) as u32 {
                s.step(turning(turn), &t, TICK);
                let change = s.turn - previous;
                assert!(change * direction > -1e-5, "swings back");
                assert!(s.turn.abs() <= 1.0, "overshoots");
                assert!((change - last_change).abs() < 0.01, "jerks");
                (previous, last_change) = (s.turn, change);
            }
            assert!((s.turn - turn).abs() < 0.001);
        }
        assert_eq!(s.climb, 0.0, "turning never commands a climb");
    }

    fn climbing(climb: f32) -> Controls {
        Controls { climb, ..default() }
    }

    #[test]
    fn released_stick_levels_out_and_holds_the_altitude() {
        for speed in [105.0, 200.0, 285.0] {
            for climb in [1.0, -1.0, 0.3] {
                let mut s = at_speed(speed);
                fly_for(&mut s, climbing(climb), 1.5);
                assert!((s.position.y - 1000.0) * climb > 5.0);
                let mut angle = s.climb.abs();
                for _ in 0..(4.0 / TICK) as u32 {
                    s.step(Controls::default(), &tuning(), TICK);
                    assert!(s.climb * climb >= 0.0, "swings through level");
                    assert!(s.climb.abs() < angle + 0.02, "keeps climbing");
                    angle = s.climb.abs();
                }
                let level = s.position.y;
                fly_for(&mut s, Controls::default(), 60.0);
                assert!((s.position.y - level).abs() < 0.05, "drifts");
            }
        }
    }

    #[test]
    fn climb_rate_follows_the_stick_without_jumps_or_overshoot() {
        let t = tuning();
        for (stick, angle) in [
            (1.0, t.max_climb_angle),
            (0.5, 0.5 * t.max_climb_angle),
            (-0.5, -0.5 * t.max_dive_angle),
            (-1.0, -t.max_dive_angle),
            // Beyond the stick's range.
            (7.0, t.max_climb_angle),
        ] {
            let mut s = at_speed(200.0);
            for _ in 0..(3.0 / TICK) as u32 {
                let before = s.velocity().y;
                s.step(climbing(stick), &t, TICK);
                assert!((s.velocity().y - before).abs() < 3.0, "jumps");
                assert!(s.climb.abs() <= angle.to_radians().abs() + 1e-4);
            }
            assert!((s.climb.to_degrees() - angle).abs() < 0.1);
        }
    }

    #[test]
    fn ceiling_is_reached_gently_and_never_passed() {
        for t in both() {
            for (speed, boost) in [
                (105.0, false),
                (190.0, false),
                (285.0, false),
                (470.0, true),
            ] {
                let input = Controls {
                    afterburner: boost,
                    ..climbing(1.0)
                };
                let mut s = level(&t, speed);
                let mut arrived = false;
                for _ in 0..(90.0 / TICK) as u32 {
                    let before = s.clone();
                    s.step(input, &t, TICK);
                    assert!(s.position.y <= t.ceiling, "{speed}: {}", s.position.y);
                    assert!(s.position.y >= before.position.y - 0.001, "sinks back");
                    assert!((s.climb - before.climb).abs() < 0.02, "jerks");
                    arrived |= s.position.y > t.ceiling - 1.0;
                }
                assert!(arrived && s.velocity().y.abs() < 0.01, "{}", s.position.y);

                // Held against the ceiling for a minute, it still dives as readily as anywhere else.
                let mut free = FlightState::at(Vec3::Y * 1000.0, 0.0, s.speed, &t);
                free.afterburner = s.afterburner;
                let input = Controls {
                    climb: -1.0,
                    ..input
                };
                fly_with(&t, &mut s, input, 1.0);
                fly_with(&t, &mut free, input, 1.0);
                let (down, free_down) = (t.ceiling - s.position.y, 1000.0 - free.position.y);
                assert!(
                    (down - free_down).abs() < 1.0,
                    "{down} m against {free_down} m"
                );
            }
        }
    }

    #[test]
    fn vertical_speed_limit_holds_at_any_speed() {
        let t = FlightTuning {
            max_vertical_speed: 65.0,
            ..tuning()
        };
        for climb in [1.0, -1.0] {
            let mut s = FlightState::at(Vec3::Y * 1600.0, 0.0, 200.0, &t);
            let input = Controls { climb, ..BOOST };
            for _ in 0..(12.0 / TICK) as u32 {
                s.step(input, &t, TICK);
                assert!(s.velocity().y.abs() < 65.01, "{}", s.velocity().y);
            }
            assert!(s.velocity().y * climb > 64.0, "and is used");
            assert!(s.speed > 450.0);
        }
    }

    #[test]
    fn climbing_and_diving_combine_with_turns_and_speed_changes() {
        let t = tuning();
        for climb in [1.0, -1.0] {
            for (throttle, afterburner) in [(1.0, false), (-1.0, false), (0.0, true)] {
                let fly = |turn: f32, climb: f32| {
                    let mut s = FlightState::at(Vec3::Y * 1500.0, 0.0, 200.0, &t);
                    let input = Controls {
                        turn,
                        climb,
                        throttle,
                        afterburner,
                        roll: false,
                        fire: false,
                    };
                    let mut turned = 0.0;
                    for _ in 0..(3.0 / TICK) as u32 {
                        let before = s.heading;
                        s.step(input, &t, TICK);
                        turned += wrap_angle(s.heading - before);
                    }
                    (s, turned)
                };
                let (right, turned) = fly(1.0, climb);
                let (left, turned_left) = fly(-1.0, climb);
                let (level, turned_level) = fly(1.0, 0.0);
                let (straight, _) = fly(0.0, climb);
                assert!((right.position.y - left.position.y).abs() < 0.05);
                assert!((turned + turned_left).abs() < 1e-3, "mirrored");
                assert!(
                    (turned / turned_level - 1.0).abs() < 0.06,
                    "turns as when level"
                );
                assert_eq!(right.climb, straight.climb, "climbs as when straight");
                assert!((right.speed - level.speed).abs() < 12.0);
                assert!((right.position.y - 1500.0) * climb > 150.0);
            }
        }
    }

    /// Flies on with `input` and the button held until the roll is over; returns every tick.
    fn roll(t: &FlightTuning, s: &mut FlightState, input: Controls) -> Vec<FlightState> {
        s.roll_held = false;
        let mut ticks = vec![s.clone()];
        while ticks.len() == 1 || s.stunt.is_some() {
            let input = Controls {
                roll: true,
                ..input
            };
            s.step(input, t, TICK);
            ticks.push(s.clone());
            assert!(ticks.len() < 120 * 20, "never ends");
        }
        ticks
    }

    /// See `docs/aircraft/flight-values.md`.
    #[test]
    fn the_two_aircraft_differ_like_the_real_ones() {
        let [f14, f16] = both();
        // Seconds from level flight at `from` until `done`.
        let time =
            |t: &FlightTuning, from: f32, input: Controls, done: fn(&FlightState) -> bool| {
                let mut s = level(t, from);
                (1..120 * 60)
                    .find(|_| {
                        s.step(input, t, TICK);
                        done(&s)
                    })
                    .expect("gets there") as f32
                    * TICK
            };
        let half_turn = |t: &FlightTuning, speed: f32, burner: bool| {
            let input = Controls {
                afterburner: burner,
                ..turning(1.0)
            };
            // Heading runs from 0 to 180 degrees, then jumps to -180.
            time(t, speed, input, |s| s.heading < -1.0)
        };
        let ratio = |f: &dyn Fn(&FlightTuning) -> f32| f(&f16) / f(&f14);

        // The F-16 speeds up faster, the F-14 ends up faster and flies slower.
        assert!(ratio(&|t| time(t, 190.0, throttling(1.0), |s| s.speed > 270.0)) < 0.9);
        assert!(ratio(&|t| time(t, 190.0, BOOST, |s| s.speed > 370.0)) < 0.9);
        let mut fastest = level(&f14, 400.0);
        fly_with(&f14, &mut fastest, BOOST, 20.0);
        assert!(fastest.speed > f16.afterburner_speed + 50.0);
        assert!(f14.min_speed < f16.min_speed);

        // Slow, the F-14 turns better with its wings spread; fast, the F-16 does.
        assert!(ratio(&|t| half_turn(t, 130.0, false)) > 1.1);
        assert!(ratio(&|t| half_turn(t, 285.0, false)) < 0.95);
        assert!(ratio(&|t| half_turn(t, 400.0, true)) < 0.9);
        let crossing = (115..410)
            .find(|v| max_turn_rate(*v as f32, &f16) > max_turn_rate(*v as f32, &f14))
            .unwrap() as f32;
        let mach = crossing / SPEED_OF_SOUND;
        assert!((0.6..0.7).contains(&mach), "equal at Mach {mach}");

        // It also leans over, rolls and loops faster.
        assert!(ratio(&|t| time(t, 200.0, turning(1.0), |s| s.turn > 0.9)) < 0.75);
        assert!(ratio(&|t| roll(t, &mut level(t, 200.0), turning(1.0)).len() as f32) < 0.75);
        let looping = |t: &FlightTuning| {
            let ticks = by_hand(t, &mut level(t, 285.0), climbing(1.0), 8.0);
            ticks.iter().filter(|s| s.looping()).count() as f32
        };
        assert!(ratio(&looping) < 0.9);
    }

    #[test]
    fn pulling_back_all_the_way_at_speed_ends_in_a_loop() {
        for t in both() {
            for (speed, input) in [
                (t.loop_speed + 3.0, BOOST),
                (t.max_speed, throttling(1.0)),
                (t.max_speed, throttling(-0.05)),
                (t.afterburner_speed, BOOST),
            ] {
                let mut s = level(&t, speed);
                s.afterburner = input.afterburner as i8 as f32;
                let pull = Controls {
                    climb: 1.0,
                    ..input
                };
                let start = s.clone();
                let mut ticks = vec![s.clone()];
                while !s.looping() {
                    ticks.extend(by_hand(&t, &mut s, pull, TICK));
                    assert!(ticks.len() < 180, "{speed}: no loop");
                }
                let seconds = ticks.len() as f32 * TICK;
                assert!((1.0..1.5).contains(&seconds), "{speed}: after {seconds} s");
                let begin = s.clone();
                // The stick is ignored until it is over, whatever it asks for.
                let other = Controls {
                    climb: -1.0,
                    turn: 1.0,
                    ..input
                };
                while s.looping() {
                    ticks.extend(by_hand(&t, &mut s, other, TICK));
                    assert!(ticks.len() < 120 * 8, "never ends");
                }

                // Once around, always the same way, without a kink, and level at the end.
                let (mut around, mut last_step) = (0.0, 0.0);
                for pair in ticks.windows(2) {
                    let angle = |s: &FlightState| s.climb + s.loop_angle;
                    let step = wrap_angle(angle(&pair[1]) - angle(&pair[0]));
                    // In the last tick the stick counts again, and it pushes.
                    assert!(step > -1e-3, "{speed}: the nose drops by {step}");
                    let jerk = (step - last_step).abs().to_degrees();
                    assert!(jerk < 0.06, "{speed}: kink of {jerk} degrees");
                    let drawn = pair[0].rotation(&t).angle_between(pair[1].rotation(&t));
                    assert!(drawn.to_degrees() < 3.0, "{speed}: jumps {drawn}");
                    around += step;
                    last_step = step;
                }
                assert!((around - TAU).abs() < 1e-2, "{speed}: {around}");
                assert!(s.climb.abs() < 1e-3 && s.loop_angle == 0.0);
                let aside = s.position.x.abs() + s.heading.abs();
                assert!(aside < 1e-3, "stays in line: {aside}");
                let inverted = |s: &&FlightState| (s.rotation(&t) * Vec3::Y).y < -0.99;
                assert!(ticks.iter().any(|s| inverted(&s)), "on its back at the top");

                // Never lower than where the pull began, so it is safe close to the ground.
                let length = begin.speed * t.loop_duration;
                let height = |s: &FlightState| s.position.y - start.position.y;
                let highest = ticks.iter().map(height).fold(0.0, f32::max);
                assert!(
                    (0.35..0.6).contains(&(highest / length)),
                    "{speed}: {highest}"
                );
                assert!((0.05..0.3).contains(&(height(&s) / length)), "{speed}");
                assert!(ticks.iter().all(|s| height(s) >= -0.01));
            }
        }
    }

    #[test]
    fn everything_else_only_climbs() {
        for t in both() {
            let fast = |input: Controls| Controls {
                afterburner: true,
                ..input
            };
            let full = climbing(1.0);
            for (name, speed, input) in [
                ("too slow", t.start_speed, full),
                ("just too slow", t.loop_speed - 3.0, full),
                ("not all the way", t.max_speed, fast(climbing(0.9))),
                (
                    "in a turn",
                    t.max_speed,
                    fast(Controls { turn: 0.5, ..full }),
                ),
                (
                    "in a turn",
                    t.max_speed,
                    fast(Controls { turn: -1.0, ..full }),
                ),
                ("pushing", t.max_speed, fast(climbing(-0.5))),
                ("level", t.afterburner_speed, BOOST),
            ] {
                let mut s = level(&t, speed);
                let ticks = by_hand(&t, &mut s, input, 5.0);
                assert!(!ticks.iter().any(|s| s.looping()), "{name}");
                assert_eq!(s.climb > 0.3, input.climb > 0.3, "{name}: climbs as before");
            }
            // Short pulls to get out of the way, one after the other.
            let mut s = level(&t, t.max_speed);
            for _ in 0..8 {
                for (input, seconds) in [(fast(full), 0.9), (BOOST, 0.1)] {
                    let ticks = by_hand(&t, &mut s, input, seconds);
                    assert!(!ticks.iter().any(|s| s.looping()));
                }
            }
            // An enemy that climbs just as hard.
            let mut s = level(&t, t.max_speed);
            for _ in 0..600 {
                s.step(fast(full), &t, TICK);
                assert!(!s.looping());
            }
        }
    }

    #[test]
    fn who_gets_fast_enough_while_climbing_goes_over_then() {
        let t = tuning();
        let mut s = at_speed(200.0);
        let pull = Controls {
            climb: 1.0,
            ..BOOST
        };
        assert!(
            !by_hand(&t, &mut s, climbing(1.0), 2.0)
                .iter()
                .any(|s| s.looping())
        );
        let ticks = by_hand(&t, &mut s, pull, 2.0);
        let first = ticks.iter().find(|s| s.looping()).unwrap();
        assert!((first.speed - t.loop_speed).abs() < 3.0, "{}", first.speed);

        // Straight out of a climbing turn it takes a second as well.
        let mut s = at_speed(285.0);
        by_hand(&t, &mut s, Controls { turn: 1.0, ..pull }, 3.0);
        let ticks = by_hand(&t, &mut s, pull, 2.0);
        let wait = ticks.iter().position(|s| s.looping()).unwrap() as f32 * TICK;
        assert!((0.9..1.2).contains(&wait), "{wait} s");
    }

    #[test]
    fn each_pull_flies_one_loop() {
        let t = tuning();
        let pull = Controls {
            climb: 1.0,
            ..throttling(1.0)
        };
        let loops = |ticks: &[FlightState]| {
            let begins = |pair: &&[FlightState]| !pair[0].looping() && pair[1].looping();
            ticks.windows(2).filter(begins).count()
        };
        let mut s = at_speed(285.0);
        s.position.y = 100.0;
        let ticks = by_hand(&t, &mut s, pull, 10.0);
        assert_eq!(loops(&ticks), 1);
        assert!(s.climb > 0.7, "climbs on after it");
        // Let go, also only a little, and pull again.
        by_hand(&t, &mut s, climbing(0.5), 0.1);
        assert_eq!(loops(&by_hand(&t, &mut s, pull, 3.0)), 1);
        // Let go and pulled again during the loop: another one follows, a second after this one.
        by_hand(&t, &mut s, Controls::default(), 0.1);
        assert!(s.looping());
        assert_eq!(loops(&by_hand(&t, &mut s, pull, 5.0)), 1);
    }

    #[test]
    fn each_press_flies_one_roll() {
        let t = tuning();
        let held = Controls {
            roll: true,
            ..turning(1.0)
        };
        let alone = Controls {
            roll: true,
            ..default()
        };
        // Held since before the start: nothing.
        let mut s = FlightState::start(&t);
        fly_for(&mut s, held, 2.0);
        assert!(s.stunt.is_none());
        // Held for long: one roll.
        fly_for(&mut s, turning(1.0), 0.1);
        fly_for(&mut s, held, 0.5);
        assert_eq!(s.rolling(), Some(1.0));
        fly_for(&mut s, held, 3.0);
        assert!(s.stunt.is_none());
        // Pressed again during a roll: it goes on and no second one follows.
        fly_for(&mut s, turning(-1.0), 0.5);
        let left = Controls { turn: -1.0, ..held };
        fly_for(&mut s, left, 0.3);
        fly_for(&mut s, turning(-1.0), 0.1);
        fly_for(&mut s, left, 0.1);
        assert_eq!(s.rolling(), Some(-1.0));
        fly_for(&mut s, left, 0.7);
        assert!(s.stunt.is_none());
        // Without a side nothing happens until there is one.
        fly_for(&mut s, Controls::default(), 0.5);
        fly_for(&mut s, alone, 1.0);
        assert!(s.stunt.is_none());
        fly_for(&mut s, held, 0.1);
        assert_eq!(s.rolling(), Some(1.0));
    }

    #[test]
    fn a_roll_turns_once_around_and_leaves_the_flight_path_alone() {
        let t = tuning();
        for direction in [1.0, -1.0] {
            let input = Controls {
                climb: 0.4,
                ..turning(direction)
            };
            let (mut plain, mut s) = (at_speed(200.0), at_speed(200.0));
            let ticks = roll(&t, &mut s, input);
            fly_for(&mut plain, input, (ticks.len() - 1) as f32 * TICK);
            assert_eq!((s.position, s.speed), (plain.position, plain.speed));
            assert_eq!((s.heading, s.climb), (plain.heading, plain.climb));
            assert!((ticks.len() as f32 * TICK - t.roll_duration).abs() < 0.02);

            let (mut rolled, mut lowest) = (0.0, 1.0f32);
            for pair in ticks.windows(2) {
                let step = wrap_angle(pair[1].roll_angle - pair[0].roll_angle) * direction;
                assert!((0.0..0.1).contains(&step), "rolls steadily one way");
                rolled += step;
                lowest = lowest.min((pair[1].rotation(&t) * Vec3::Y).y);
            }
            assert!((rolled - TAU).abs() < 1e-3 && lowest < -0.9);
            // A quarter into a roll to the right the right wing points down.
            let quarter = ticks.iter().find(|s| s.roll_angle.abs() > 0.5).unwrap();
            assert!((quarter.rotation(&t) * Vec3::X).y * direction < -0.4);
        }
    }

    #[test]
    fn no_loop_without_room() {
        for t in both() {
            let pull = Controls {
                climb: 1.0,
                ..BOOST
            };
            // Below the ceiling: it climbs up to there, or loops where that is possible.
            let mut flown = 0;
            for below in (50..2000).step_by(50) {
                let start = Vec3::Y * (t.ceiling - below as f32);
                let mut s = FlightState::at(start, 0.0, t.max_speed, &t);
                let ticks = by_hand(&t, &mut s, pull, 6.0);
                assert!(ticks.iter().all(|s| s.position.y <= t.ceiling));
                let looped = ticks.iter().any(|s| s.looping());
                assert!(!looped || below > 300, "{below} m below the ceiling");
                flown += looped as u32;
            }
            assert!((10..35).contains(&flown), "{flown} loops");

            // The autopilot has the controls, also when it hardly has to turn any more.
            for heading in [0.0, PI] {
                let outside = Vec3::new(0.0, 500.0, -t.play_radius - 1000.0);
                let mut s = FlightState::at(outside, heading, 285.0, &t);
                for _ in 0..240 {
                    let mut input = pull;
                    keep_in_area(&mut s, &mut input, t.play_radius);
                    s.step_by_hand(input, &t, TICK, |_, _| false);
                    assert!(s.leaving_area && !s.looping());
                }
            }
        }
    }

    /// Everybody who pulls up in the mountains with room for a climb has to get away with it.
    #[test]
    fn a_loop_never_ends_in_a_mountain() {
        let terrain = Terrain::generate();
        let ground = |p: Vec3| terrain.height(p.x, p.z).max(0.0);
        for t in both() {
            let hits = |from: Vec3, to: Vec3| {
                let touches = |p: Vec3| p.y < ground(p) + t.crash_clearance;
                first_contact(from, to, touches).is_some()
            };
            let mut random = crate::Random::new(5);
            let (mut loops, mut refused) = (0, 0);
            for _ in 0..1500 {
                let mut at = || random.range(-8000.0..8000.0);
                let place = Vec3::new(at(), 0.0, at());
                let place = place.with_y(ground(place) + random.range(30.0..150.0));
                let heading = random.range(-3.0..3.0);
                let mut s = FlightState::at(place, heading, t.max_speed, &t);
                let pull = Controls {
                    climb: 1.0,
                    ..throttling(1.0)
                };
                let mut looped = false;
                for _ in 0..7 * 120 {
                    let from = s.position;
                    s.step_by_hand(pull, &t, TICK, hits);
                    let crashed = hits(from, s.position);
                    assert!(!crashed || !looped, "a loop from {place} to {}", s.position);
                    if crashed {
                        break;
                    }
                    // As far as it has looked ahead.
                    if looped && !s.looping() && s.climb > 0.5 {
                        break;
                    }
                    looped |= s.looping();
                    refused += (s.pull == 0.0) as u32;
                }
                loops += looped as u32;
            }
            assert!(
                loops > 700 && refused > 20,
                "{loops} loops, {refused} refused"
            );
        }
    }

    #[test]
    fn every_accepted_tuning_keeps_the_state_sound() {
        let extremes = crate::config::tests::extremes();
        assert!(extremes.len() > 35, "only {} usable", extremes.len());
        for (label, tuning) in extremes {
            let t = &tuning.flight;
            let mut random = crate::Random::new(7);
            let mut s = FlightState::start(t);
            for _ in 0..80 {
                let input = Controls {
                    turn: random.range(-1.5..1.5),
                    climb: random.range(-1.5..1.5),
                    throttle: random.range(-1.5..1.5),
                    afterburner: random.unit() < 0.4,
                    roll: random.unit() < 0.2,
                    fire: false,
                };
                // Some pulls long enough for a loop.
                let pulling = Controls {
                    turn: 0.0,
                    climb: 1.0,
                    roll: false,
                    ..input
                };
                let long = random.unit() < 0.2;
                for _ in 0..if long { 240 } else { 60 } {
                    let input = if long { pulling } else { input };
                    s.step_by_hand(input, t, TICK, |_, _| false);
                    let fields = [
                        s.heading,
                        s.climb,
                        s.climb_velocity,
                        s.turn,
                        s.turn_velocity,
                        s.rotation(t).length(),
                        s.velocity().length(),
                    ];
                    let finite = s.position.is_finite() && fields.iter().all(|f| f.is_finite());
                    assert!(finite, "{label}: {s:?}");
                    assert!(
                        (t.min_speed..=t.afterburner_speed).contains(&s.speed),
                        "{label}"
                    );
                    assert!(
                        s.position.y <= t.ceiling + 0.01,
                        "{label}: {}",
                        s.position.y
                    );
                    assert!((0.0..=1.0).contains(&s.throttle), "{label}");
                }
            }
        }
    }

    #[test]
    fn nothing_thin_is_skipped_at_high_speed() {
        let wall = |p: Vec3| (100.0..101.5).contains(&p.x);
        for step in [0.5, 3.9, 17.0, 250.0] {
            let mut from = Vec3::ZERO;
            let hit = loop {
                let to = from + Vec3::X * step;
                if let Some(point) = first_contact(from, to, wall) {
                    break point;
                }
                assert!(to.x < 100.0, "passed through with {step} m per tick");
                from = to;
            };
            assert!((100.0..101.01).contains(&hit.x), "{hit}");
        }
        assert_eq!(
            first_contact(Vec3::ZERO, Vec3::ZERO, |_| true),
            Some(Vec3::ZERO)
        );
    }

    #[test]
    fn start_is_safe() {
        for t in both() {
            let terrain = Terrain::generate();
            let mut s = FlightState::start(&t);
            assert_eq!(s.position.y, t.start_altitude);
            for _ in 0..(20.0 / TICK) as u32 {
                s.step(Controls::default(), &t, TICK);
                let ground = terrain.height(s.position.x, s.position.z).max(0.0);
                assert!(
                    s.position.y - ground > 60.0,
                    "{} above {ground}",
                    s.position
                );
            }
        }
    }

    #[test]
    fn leaving_the_area_turns_the_aircraft_back() {
        for t in both() {
            let mut s = FlightState::at(Vec3::new(0.0, 500.0, -11_150.0), 0.0, 250.0, &t);
            for _ in 0..(40.0 / TICK) as u32 {
                let mut input = Controls::default();
                keep_in_area(&mut s, &mut input, t.play_radius);
                s.step(input, &t, TICK);
                assert!(s.position.xz().length() < t.play_radius + 2500.0);
            }
            assert!(s.position.xz().length() < t.play_radius);
        }
    }

    /// The real schedules around the flight: fixed ticks, game states, restart and `show`.
    struct Game(App);

    #[derive(Resource, Default)]
    struct Log {
        ticks: Vec<FlightState>,
        crashes: usize,
    }

    impl Game {
        fn new(state: FlightState, input: Controls) -> Self {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()));
            crate::states(&mut app);
            plugin(&mut app);
            combat::plugin(&mut app);
            app.init_resource::<Tuning>()
                .init_resource::<Actions>()
                .init_resource::<Log>()
                .init_resource::<crate::effects::EffectAssets>()
                .init_resource::<Aircraft>()
                .insert_resource(Terrain::flat(0.0))
                .insert_resource(input)
                .add_systems(
                    FixedUpdate,
                    (|state: Single<&FlightState>, mut log: ResMut<Log>| {
                        log.ticks.push(state.clone());
                    })
                    .after(fly)
                    .run_if(in_state(GameState::Flying)),
                )
                .add_systems(
                    Update,
                    (
                        show,
                        |mut crashes: MessageReader<Crashed>, mut log: ResMut<Log>| {
                            log.crashes += crashes.read().count();
                        },
                    )
                        .chain()
                        .after(crate::change_state),
                );
            app.world_mut().spawn(camera::Rig::default());
            app.world_mut().spawn((
                Player,
                Shown::new(&state),
                Pose::default(),
                state,
                equipped(Team::Player, &Tuning::default()),
                Transform::default(),
                Visibility::default(),
            ));
            app.world_mut()
                .resource_mut::<NextState<GameState>>()
                .set(GameState::Flying);
            Self(app)
        }

        fn frame(&mut self, seconds: f64) {
            self.0
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                    seconds,
                )));
            self.0.update();
        }

        fn frames(&mut self, count: usize, fps: f64) {
            for _ in 0..count {
                self.frame(1.0 / fps);
            }
        }

        /// Presses a button for one frame.
        fn press(&mut self, actions: Actions) {
            self.0.insert_resource(actions);
            self.frame(1.0 / 60.0);
            self.0.insert_resource(Actions::default());
        }

        fn state(&mut self) -> FlightState {
            let world = self.0.world_mut();
            world.query::<&FlightState>().single(world).unwrap().clone()
        }

        fn crashes(&self) -> usize {
            self.0.world().resource::<Log>().crashes
        }

        fn game_state(&self) -> GameState {
            *self.0.world().resource::<State<GameState>>().get()
        }

        fn shown(&mut self) -> Vec3 {
            self.drawn().translation
        }

        /// The model as it is on screen. Camera and effects follow the same position.
        fn drawn(&mut self) -> Transform {
            let world = self.0.world_mut();
            let mut drawn = world.query::<(&Shown, &Transform)>();
            let (shown, transform) = drawn.single(world).unwrap();
            assert_eq!(shown.position, transform.translation);
            *transform
        }
    }

    const PAUSE: Actions = Actions {
        camera: false,
        next_target: false,
        launch: false,
        next_weapon: false,
        flares: false,
        eject: false,
        pause: true,
        restart: false,
        confirm: false,
        quit: false,
        toggle_fps: false,
        toggle_help: false,
    };
    const RESTART: Actions = Actions {
        pause: false,
        restart: true,
        ..PAUSE
    };

    #[test]
    fn the_flight_is_identical_at_every_frame_rate() {
        let input = Controls {
            turn: 0.7,
            climb: 0.2,
            ..BOOST
        };
        let ticks = |frame: &dyn Fn(usize) -> f64| {
            let mut game = Game::new(at_speed(200.0), input);
            for i in 0.. {
                if game.0.world().resource::<Log>().ticks.len() >= 600 {
                    break;
                }
                game.frame(frame(i));
            }
            let mut ticks = game.0.world_mut().resource_mut::<Log>().ticks.split_off(0);
            ticks.truncate(600);
            ticks
        };
        let reference = ticks(&|_| 1.0 / 60.0);
        for fps in [20.0, 30.0, 75.0, 120.0, 144.0, 240.0] {
            assert!(ticks(&|_| 1.0 / fps) == reference, "{fps} FPS");
        }
        let uneven = [0.004, 0.031, 0.016, 0.09, 0.007];
        assert!(ticks(&|i| uneven[i % 5]) == reference, "uneven frames");
    }

    #[test]
    fn the_picture_moves_evenly_at_every_frame_rate() {
        for fps in [30.0, 50.0, 60.0, 75.0, 120.0, 144.0, 165.0, 240.0] {
            let mut game = Game::new(at_speed(200.0), Controls::default());
            game.frames(10, fps);
            let mut last = game.shown();
            for _ in 0..200 {
                game.frame(1.0 / fps);
                let now = game.shown();
                let share = now.distance(last) / (200.0 / fps as f32);
                assert!((share - 1.0).abs() < 0.01, "{fps} FPS: {share} of a step");
                last = now;
            }
        }
    }

    #[test]
    fn the_model_turns_evenly_through_south_at_every_frame_rate() {
        for fps in [30.0, 60.0, 75.0, 120.0, 144.0, 240.0] {
            for turn in [1.0, -1.0] {
                let mut game = Game::new(at_speed(105.0), turning(turn));
                game.frames((1.5 * fps) as usize, fps);
                let expected = 70.0 / fps as f32;
                let mut last = game.drawn().rotation;
                let mut turned = 0.0;
                while turned < 400.0 {
                    game.frame(1.0 / fps);
                    let now = game.drawn().rotation;
                    let step = last.angle_between(now).to_degrees();
                    assert!(
                        (step / expected - 1.0).abs() < 0.03,
                        "{fps} FPS: {step} degrees"
                    );
                    turned += step;
                    last = now;
                }
            }
        }
    }

    #[test]
    fn stunts_are_drawn_without_a_jump_at_every_frame_rate() {
        for fps in [30.0, 60.0, 144.0, 240.0] {
            for turn in [0.0, 1.0] {
                let mut game = Game::new(at_speed(285.0), turning(turn));
                game.frames(10, fps);
                // A loop, or a roll.
                game.0.insert_resource(Controls {
                    climb: 1.0 - turn,
                    roll: turn > 0.0,
                    ..turning(turn)
                });
                let mut last = game.drawn().rotation;
                let mut turned = 0.0;
                for _ in 0..(5.0 * fps) as usize {
                    game.frame(1.0 / fps);
                    let now = game.drawn().rotation;
                    let step = last.angle_between(now).to_degrees();
                    // A roll peaks at 540 degrees a second, plus rolling into the turn.
                    assert!(step < 660.0 / fps as f32, "{fps} FPS: jumps {step} degrees");
                    turned += step;
                    last = now;
                }
                assert!(turned > 355.0 && game.state().stunt.is_none());
            }
        }
    }

    #[test]
    fn pause_restart_and_crash_during_a_loop() {
        let looping = |height: f32| {
            let mut state = at_speed(285.0);
            state.position.y = height;
            let mut game = Game::new(state, climbing(1.0));
            game.frames(180, 60.0);
            assert!(game.state().looping() && game.state().loop_angle > PI);
            game
        };
        let mut game = looping(500.0);
        game.press(PAUSE);
        game.frame(1.0 / 60.0);
        let (state, drawn) = (game.state(), game.drawn());
        game.frames(60, 60.0);
        assert_eq!((game.state(), game.drawn()), (state, drawn));

        let start = FlightState::start(&Tuning::load(Aircraft::F14).flight);
        game.press(RESTART);
        assert_eq!(
            (game.state(), game.shown()),
            (start.clone(), start.position)
        );
        game.frames(60, 60.0);
        assert!(!game.state().looping(), "too slow again");

        // Ground that nobody could foresee, on the way down.
        let mut game = looping(500.0);
        game.0.insert_resource(Terrain::flat(750.0));
        game.frames(120, 60.0);
        assert_eq!((game.crashes(), game.game_state()), (1, GameState::Crashed));
    }

    #[test]
    fn pause_freezes_the_flight_and_resume_does_not_catch_up() {
        // Paused in the middle of rolling into a climbing turn.
        let mut game = Game::new(at_speed(300.0), BOOST);
        game.frames(50, 60.0);
        game.0.insert_resource(Controls {
            turn: 1.0,
            climb: 1.0,
            ..BOOST
        });
        game.frames(10, 60.0);
        game.press(PAUSE);
        game.frame(1.0 / 60.0);
        let (state, drawn) = (game.state(), game.drawn());
        assert!(state.afterburner > 0.9 && state.turn_velocity > 1.0);
        game.frames(120, 60.0);
        assert_eq!((game.state(), game.drawn()), (state.clone(), drawn));
        let shown = drawn.translation;

        // Released during the pause: the afterburner fades from where it was.
        game.0.insert_resource(Controls::default());
        game.press(PAUSE);
        game.frame(1.0 / 60.0);
        let step = game.shown().distance(shown);
        assert!((step - state.speed / 60.0).abs() < 0.1, "jumps {step} m");
        game.frames(60, 60.0);
        assert!(game.state().afterburner < 0.01);
    }

    #[test]
    fn restart_clears_speed_and_afterburner_at_once() {
        for paused in [false, true] {
            let start = FlightState::start(&Tuning::load(Aircraft::F14).flight);
            let mut game = Game::new(at_speed(300.0), Controls { turn: 1.0, ..BOOST });
            game.frames(120, 60.0);
            if paused {
                game.press(PAUSE);
                game.frame(1.0 / 60.0);
            }
            game.0.insert_resource(Controls::default());
            game.press(RESTART);
            assert_eq!(game.state(), start, "paused: {paused}");
            let level = start.rotation(&Tuning::load(Aircraft::F14).flight);
            let drawn = game.drawn();
            assert_eq!((drawn.translation, drawn.rotation), (start.position, level));
            game.frames(60, 60.0);
            let s = game.state();
            assert!((s.speed - start.speed).abs() < 0.01 && s.afterburner == 0.0);
            assert!(s.position.z < start.position.z - 150.0, "flies again");
        }
    }

    /// Diving at the flat ground, `height` metres above it.
    fn diving(speed: f32, height: f32) -> Game {
        let mut state = at_speed(speed);
        state.position.y = height;
        state.climb = -0.6;
        let input = Controls {
            climb: -1.0,
            afterburner: speed > 285.0,
            ..default()
        };
        Game::new(state, input)
    }

    #[test]
    fn ground_contact_crashes_once_and_holds_still() {
        let t = tuning();
        // Down to 8 FPS, where one frame holds many ticks.
        for (speed, fps) in [(105.0, 60.0), (285.0, 144.0), (470.0, 60.0), (470.0, 8.0)] {
            let mut game = diving(speed, 60.0);
            game.frames((2.0 * fps) as usize, fps);
            assert_eq!((game.crashes(), game.game_state()), (1, GameState::Crashed));
            let (state, shown) = (game.state(), game.shown());
            assert_eq!(shown, state.position);
            let height = state.position.y;
            assert!(
                (t.crash_clearance - 1.0..t.crash_clearance).contains(&height),
                "{height}"
            );
            for _ in 0..50 {
                game.frame(0.007);
                assert_eq!((game.state(), game.shown()), (state.clone(), shown));
            }
            assert_eq!(game.crashes(), 1);
        }
    }

    #[test]
    fn restart_after_a_crash_is_a_fresh_flight_every_time() {
        let start = FlightState::start(&Tuning::load(Aircraft::F14).flight);
        let mut game = diving(470.0, 60.0);
        for round in 1..=5 {
            // The dive is still held during the restart and leads to the next crash.
            while game.crashes() < round {
                game.frame(1.0 / 60.0);
            }
            game.frame(1.0 / 60.0);
            assert_eq!(
                (game.crashes(), game.game_state()),
                (round, GameState::Crashed)
            );
            game.press(RESTART);
            assert_eq!(
                (game.state(), game.shown()),
                (start.clone(), start.position)
            );
        }
        game.0.insert_resource(Controls::default());
        game.press(RESTART);
        game.frames(120, 60.0);
        let s = game.state();
        assert_eq!(
            (s.position.y, s.climb, s.speed),
            (start.position.y, 0.0, start.speed)
        );
        assert_eq!((game.crashes(), game.game_state()), (5, GameState::Flying));
    }

    #[test]
    fn a_button_in_the_very_frame_of_the_crash_changes_nothing() {
        let mut frames = 0;
        let mut game = diving(285.0, 40.0);
        while game.crashes() == 0 {
            game.frame(1.0 / 60.0);
            frames += 1;
        }
        for button in [PAUSE, RESTART] {
            let mut game = diving(285.0, 40.0);
            game.frames(frames - 1, 60.0);
            assert_eq!(game.crashes(), 0);
            game.press(button);
            game.frames(5, 60.0);
            assert_eq!((game.crashes(), game.game_state()), (1, GameState::Crashed));
        }
    }

    #[test]
    fn altitude_manoeuvres_and_crash_are_identical_at_every_frame_rate() {
        // Climb into the ceiling, push over, roll, turn while climbing, loop, dive into the ground.
        const PLAN: [(usize, Controls); 7] = [
            (0, BOOST),
            (
                120,
                Controls {
                    climb: 1.0,
                    ..BOOST
                },
            ),
            (
                960,
                Controls {
                    climb: -1.0,
                    turn: 1.0,
                    ..BOOST
                },
            ),
            (
                1000,
                Controls {
                    climb: -1.0,
                    turn: 1.0,
                    roll: true,
                    ..BOOST
                },
            ),
            (
                1300,
                Controls {
                    climb: 0.6,
                    turn: -1.0,
                    throttle: -1.0,
                    afterburner: false,
                    roll: false,
                    fire: false,
                },
            ),
            (
                1500,
                Controls {
                    climb: 1.0,
                    ..BOOST
                },
            ),
            (
                1800,
                Controls {
                    climb: -1.0,
                    ..BOOST
                },
            ),
        ];
        let flight = |fps: f64| {
            let mut state = at_speed(285.0);
            state.position.y = 2600.0;
            let mut game = Game::new(state, Controls::default());
            game.0.add_systems(
                FixedUpdate,
                (|mut tick: Local<usize>, mut controls: ResMut<Controls>| {
                    *controls = PLAN.iter().rev().find(|(at, _)| *at <= *tick).unwrap().1;
                    *tick += 1;
                })
                .before(fly)
                .run_if(in_state(GameState::Flying)),
            );
            while game.game_state() != GameState::Crashed {
                game.frame(1.0 / fps);
            }
            game.frames(3, fps);
            assert_eq!(game.crashes(), 1);
            // After the crash the log repeats the frozen state until the frame ends.
            let mut ticks = std::mem::take(&mut game.0.world_mut().resource_mut::<Log>().ticks);
            ticks.dedup();
            ticks
        };
        let reference = flight(60.0);
        let highest = reference.iter().fold(0.0f32, |h, s| h.max(s.position.y));
        assert!(highest > tuning().ceiling - 5.0, "{highest}");
        assert!(
            reference.iter().any(|s| s.looping()) && reference.iter().any(|s| s.roll_angle > PI)
        );
        assert!(reference.last().unwrap().position.y < tuning().crash_clearance);
        for fps in [12.0, 30.0, 75.0, 144.0, 240.0] {
            assert!(flight(fps) == reference, "{fps} FPS");
        }
    }

    /// Prints the flight figures compared in `docs/sprint-02-report.md`; checks nothing.
    /// `cargo test --locked flight_baseline -- --ignored --nocapture`
    #[test]
    #[ignore = "prints measurements"]
    fn flight_baseline() {
        for aircraft in Aircraft::ALL {
            println!("\n=== {} ===", aircraft.id());
            print_figures(Tuning::built_in(aircraft).flight);
        }
    }

    fn print_figures(t: FlightTuning) {
        let at_speed = |speed: f32| level(&t, speed);
        let input = |turn: f32, climb: f32, throttle: f32, afterburner: bool| Controls {
            turn,
            climb,
            throttle,
            afterburner,
            roll: false,
            fire: false,
        };
        let neutral = Controls::default();
        // Seconds until `done`, or infinity after two minutes.
        let until = |s: &mut FlightState, c: Controls, done: &dyn Fn(&FlightState) -> bool| {
            let mut ticks = 0;
            while !done(s) {
                if ticks == 120 * 120 {
                    return f32::INFINITY;
                }
                s.step(c, &t, TICK);
                ticks += 1;
            }
            ticks as f32 * TICK
        };
        let hold = |s: &mut FlightState, c: Controls, seconds: f32| {
            for _ in 0..(seconds / TICK).round() as u32 {
                s.step(c, &t, TICK);
            }
        };

        println!("\nstraight and level, 10 s, no input");
        for speed in [t.min_speed, t.start_speed, t.max_speed] {
            let mut s = at_speed(speed);
            hold(&mut s, neutral, 10.0);
            println!(
                "  {speed:.0} m/s: speed {:+.2} m/s, altitude {:+.2} m, heading {:+.2} deg",
                s.speed - speed,
                s.position.y - 1000.0,
                s.heading.to_degrees()
            );
        }

        println!("speed changes, level: seconds (metres flown) to reach");
        for (label, from, c, marks) in [
            (
                "accelerate",
                t.min_speed,
                input(0.0, 0.0, 1.0, false),
                [150.0, 200.0, 250.0, 280.0],
            ),
            (
                "afterburner",
                t.start_speed,
                input(0.0, 0.0, 0.0, true),
                [285.0, SPEED_OF_SOUND, 400.0, 460.0],
            ),
            (
                "brake",
                t.max_speed,
                input(0.0, 0.0, -1.0, false),
                [250.0, 200.0, 150.0, 110.0],
            ),
            (
                "brake",
                t.afterburner_speed,
                input(0.0, 0.0, -1.0, false),
                [400.0, 285.0, 200.0, 110.0],
            ),
        ] {
            print!("  {label} from {from:.0} m/s:");
            for mark in marks {
                let mut s = at_speed(from);
                let time = until(&mut s, c, &|s| {
                    (s.speed - from).abs() >= (mark - from).abs()
                });
                print!("  {mark:.0} in {time:.2} ({:.0})", -s.position.z);
            }
            println!();
        }
        let mut s = at_speed(t.start_speed);
        hold(&mut s, input(0.0, 0.0, 0.0, true), 20.0);
        let top = s.speed;
        let back = until(&mut s, neutral, &|s| s.speed < t.start_speed + 5.0);
        println!("  afterburner top speed {top:.1} m/s, released: back at 195 in {back:.2}");

        println!("full turn from level flight, throttle untouched");
        for (speed, burner) in [
            (t.min_speed, false),
            (t.start_speed, false),
            (t.max_speed, false),
            (t.afterburner_speed, true),
        ] {
            let mut s = at_speed(speed);
            let (mut turned, mut ticks, mut after) = (0.0f32, 0, Vec::new());
            let mut marks = [90.0, 180.0, 360.0f32].into_iter().peekable();
            print!("  {speed:.0} m/s:");
            while let Some(mark) = marks.peek() {
                let before = s.heading;
                s.step(input(1.0, 0.0, 0.0, burner), &t, TICK);
                turned += wrap_angle(s.heading - before).to_degrees();
                ticks += 1;
                if ticks % 120 == 0 && ticks <= 360 {
                    after.push(turned.round());
                }
                if turned >= *mark {
                    print!("  {mark:.0} deg in {:.2}", ticks as f32 * TICK);
                    if *mark == 180.0 {
                        print!(" (width {:.0} m)", s.position.x);
                    }
                    marks.next();
                }
            }
            println!("  end speed {:.0}, deg after 1/2/3 s {after:?}", s.speed);
        }

        println!("full climb and dive for 3 s, then released, from 1000 m");
        for speed in [t.min_speed, t.start_speed, t.max_speed] {
            for climb in [1.0, -1.0] {
                let mut s = at_speed(speed);
                hold(&mut s, input(0.0, climb, 0.0, false), 3.0);
                let (gain, rate, end) = (s.position.y - 1000.0, s.velocity().y, s.speed);
                let level = until(&mut s, neutral, &|s| s.climb.abs() < 1f32.to_radians());
                println!(
                    "  {speed:.0} m/s: {gain:+.0} m, rate {rate:+.0} m/s, speed {end:.0}; \
                     level after {level:.2} s and {:+.0} m more",
                    s.position.y - 1000.0 - gain
                );
            }
        }
        for (speed, burner) in [
            (t.min_speed, false),
            (t.start_speed, false),
            (t.max_speed, false),
            (t.afterburner_speed, true),
        ] {
            print!("  {speed:.0} m/s: short pull of");
            for tap in [0.1, 0.25, 0.5] {
                let mut s = at_speed(speed);
                hold(&mut s, input(0.0, 1.0, 0.0, burner), tap);
                hold(&mut s, input(0.0, 0.0, 0.0, burner), 5.0);
                print!(" {tap} s {:+.0} m,", s.position.y - 1000.0);
            }
            let mut s = at_speed(speed);
            let up = input(0.0, 1.0, 0.0, burner);
            let near = until(&mut s, up, &|s| s.position.y > t.ceiling - 10.0);
            let mut highest = 0.0f32;
            for _ in 0..120 * 60 {
                s.step(up, &t, TICK);
                highest = highest.max(s.position.y);
            }
            println!(
                " from 1000 m to 10 m below the ceiling in {near:.1} s, highest {highest:.2} m"
            );
        }

        println!("response, seconds");
        let right = input(1.0, 0.0, 0.0, false);
        let mut s = at_speed(t.start_speed);
        let half = until(&mut s, right, &|s| s.turn > 0.5);
        let most = half + until(&mut s, right, &|s| s.turn > 0.9);
        hold(&mut s, right, 2.0);
        let mut other = s.clone();
        let reverse = until(&mut s, input(-1.0, 0.0, 0.0, false), &|s| s.turn < -0.9);
        let level = until(&mut other, neutral, &|s| s.bank(&t) < 1f32.to_radians());
        let climb = until(
            &mut at_speed(t.start_speed),
            input(0.0, 1.0, 0.0, false),
            &|s| s.climb > 0.9 * t.max_climb_angle.to_radians(),
        );
        println!(
            "  turn rate 50 % {half:.2}, 90 % {most:.2}; full left after full right {reverse:.2}; \
             released, wings within 1 deg {level:.2}; climb angle 90 % {climb:.2}"
        );

        println!("turn rate at full stick, deg/s");
        for speed in [105.0, 150.0, 190.0, 240.0, 285.0, 340.0, 400.0, 470.0] {
            print!("  {speed:.0}: {:.1}", max_turn_rate(speed, &t).to_degrees());
        }
        println!();

        println!("map edge, flying straight out at {:.0} m", t.play_radius);
        for (speed, burner) in [(t.max_speed, false), (t.afterburner_speed, true)] {
            let mut s = FlightState::at(Vec3::new(0.0, 1000.0, -t.play_radius), 0.0, speed, &t);
            let (mut farthest, mut ticks, mut inside) = (0.0f32, 0, 0);
            while ticks < 120 || s.leaving_area {
                let mut c = input(0.0, 0.0, 0.0, burner);
                keep_in_area(&mut s, &mut c, t.play_radius);
                s.step(c, &t, TICK);
                ticks += 1;
                farthest = farthest.max(s.position.xz().length());
                if inside == 0 && ticks > 120 && s.position.xz().length() < t.play_radius {
                    inside = ticks;
                }
            }
            println!(
                "  {speed:.0} m/s: overshoot {:.0} m, inside after {:.1} s, control back after {:.1} s",
                farthest - t.play_radius,
                inside as f32 * TICK,
                ticks as f32 * TICK
            );
        }
    }
}
