//! Enemies that fly. An enemy is an aircraft like that of the player: the same `FlightState`, the same
//! `step`, the same limits and the same end at a mountain. Only the stick is moved by a `Pilot`.
//!
//! `think` looks at the last tick and writes the `Stick` of every enemy, `fly` then moves them all. Both
//! run in every tick between `flight::fly` and the weapons. A pilot only ever moves its stick, and the
//! trigger is a part of it: shots, hits and damage are those of `cannon`, the same as for the player. Its
//! missiles leave in `missile::enemies_launch`.
//!
//! An attack is always the same short sequence, see `Attack`: it is announced first, and when it is over
//! there is a pause for everybody.

use bevy::{prelude::*, world_serialization::WorldInstanceReady};

use crate::{
    aircraft::{self, Aircraft, Model, Pose},
    combat::{Team, combatant},
    config::{EnemyTuning, FlightTuning, Tuning},
    damage::{DamageState, Part},
    flight::{self, Crashed, FlightState, Player, Shown, max_turn_rate, wrap_angle},
    handling::{Handling, Status},
    input::Controls,
    landmarks::Obstacle,
    missile::{Missile, Rack},
    profile::MissileId,
    terrain::Terrain,
    wear,
};

/// What all enemies fly.
pub const AIRCRAFT: Aircraft = Aircraft::F16;
/// Metres from its centre to the tip of its nose.
const NOSE: f32 = 8.0;
/// Laid over the grey of the model: a dark desert brown, darker than the aircraft of the player.
const PAINT: Color = Color::linear_rgb(0.42, 0.25, 0.13);

/// Where enemies begin: position and heading in radians. Only test scripts add any, a normal flight has
/// none.
#[derive(Resource, Default)]
pub struct Squadron(pub Vec<(Vec3, f32)>);

/// What a pilot is doing. There is none for a destroyed one: it is removed in the same tick, and its
/// pilot with it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    /// Far away, on its way to the player.
    Approach,
    /// Close: flies at the player and past it. The only phase in which its nose points there.
    Engage,
    /// Has passed: swings from side to side in front of the player, then comes back.
    Reposition,
    /// Mountain ahead or edge of the map. Nothing else counts until that is over.
    Recover,
    /// Has given up without an engine, and goes down until it hits the ground. The last phase.
    Down,
}

/// How far an attack has come. With the cannon it gets further than `Watch` only in `Phase::Engage`, with a
/// missile in `Phase::Approach` as well.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Attack {
    /// None for this many seconds.
    Rest(f32),
    /// Waits for a chance, and has had one for this many seconds.
    Watch(f32),
    /// The warning: it aims, everybody can see that, and no shot has left yet.
    Aim(f32),
    /// Holds the trigger.
    Fire(f32),
}

/// What an attack is made with. Chosen when it begins, so the warning can name it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weapon {
    Cannon,
    Missile,
}

/// Decides where an enemy flies and when it fires.
#[derive(Component, Clone, PartialEq, Debug)]
pub struct Pilot {
    /// Its number among the enemies. It gives each its own altitude, side and rhythm.
    number: u32,
    phase: Phase,
    /// Seconds in this phase.
    time: f32,
    /// On which side it passes the player next: 1 right, -1 left.
    side: f32,
    /// Shortest distance in this approach, and the seconds since it last got shorter.
    closest: f32,
    stuck: f32,
    attack: Attack,
    weapon: Weapon,
    /// The missile that would leave next, if one is left and can be launched, whether the cannon fires, and how
    /// the aircraft still flies. `think` looks after these three.
    armed: Option<MissileId>,
    gun: bool,
    handling: Handling,
    /// For how many seconds no engine has worked.
    powerless: f32,
    /// Seconds since the start. Its hand is never quite steady, and this moves it.
    clock: f32,
}

/// An enemy has flown into something. It is gone then, and this is its explosion.
#[derive(Message)]
pub struct Fallen(pub Crashed);

/// A light at the nose of an enemy, for `effects::draw_aim_lights`.
#[derive(Component)]
pub struct AimLight;

/// The controls of an aircraft without a person. (`Controls` itself is a resource, and Bevy allows only
/// one of those.)
#[derive(Component, Clone, Copy, Default, Debug)]
pub struct Stick(pub Controls);

/// Where somebody is and how it moves.
#[derive(Clone, Copy, Debug)]
struct Contact {
    /// `None` for the player.
    number: Option<u32>,
    position: Vec3,
    velocity: Vec3,
}

/// Seconds a phase lasts at least, so that nobody flickers between two.
const SHORTEST: f32 = 1.5;
/// Steepness of the way over the ground ahead, in radians, from which on it is a danger and below which
/// it is over.
const DANGER: (f32, f32) = (0.45, 0.15);
/// Metres above the ground that are higher than every building, see `landmarks::solids`.
pub const BUILDINGS: f32 = 60.0;
/// Metres behind the player from which it attacks after it has let the player come by.
const BEHIND: f32 = 200.0;
/// Seconds it takes to turn round for an attack.
const TURNING: f32 = 4.0;
/// The first shot waits until its nose is this close to the aim, in degrees.
const ALIGNED: f32 = 4.0;
/// The same for a missile, which finds the rest of the way itself.
const POINTING: f32 = 20.0;
/// How hard it turns towards its aim, share of the stick per radian.
const AIMING: f32 = 6.0;

/// The first flies as high as the player, the second above and the third below.
fn level(number: u32) -> f32 {
    [0.0, 1.0, -1.0][number as usize % 3]
}

impl Attack {
    /// The player has to know about it.
    pub fn threat(self) -> bool {
        matches!(self, Self::Aim(_) | Self::Fire(_))
    }

    /// Nothing new for at least this long. What goes on already is not touched.
    fn hold_back(&mut self, seconds: f32) {
        match self {
            Self::Rest(left) => *left = left.max(seconds),
            Self::Watch(_) => *self = Self::Rest(seconds),
            Self::Aim(_) | Self::Fire(_) => {}
        }
    }
}

impl Pilot {
    pub fn new(number: u32, t: &EnemyTuning) -> Self {
        Self {
            number,
            phase: Phase::Approach,
            time: 0.0,
            side: if number.is_multiple_of(2) { 1.0 } else { -1.0 },
            closest: f32::MAX,
            stuck: 0.0,
            attack: Attack::Rest(t.attack_grace),
            weapon: Weapon::Cannon,
            armed: None,
            gun: true,
            handling: Handling::default(),
            powerless: 0.0,
            clock: 0.0,
        }
    }

    pub fn number(&self) -> u32 {
        self.number
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn attack(&self) -> Attack {
        self.attack
    }

    /// What it attacks with, as long as it does.
    pub fn weapon(&self) -> Weapon {
        self.weapon
    }

    /// True in the one tick in which its missile leaves.
    pub fn launches(&self) -> bool {
        self.weapon == Weapon::Missile && matches!(self.attack, Attack::Fire(_))
    }

    /// Seconds between the first warning and the first shot, at least.
    fn warning_time(&self, t: &EnemyTuning) -> f32 {
        match self.weapon {
            Weapon::Cannon => t.warning_time,
            Weapon::Missile => t.launch_warning,
        }
    }

    /// How far the warning is, from 0 (none) to 1, when the first shot may leave.
    pub fn warning(&self, t: &EnemyTuning) -> f32 {
        match self.attack {
            Attack::Rest(_) | Attack::Watch(_) => 0.0,
            Attack::Aim(time) => (time / self.warning_time(t)).clamp(0.01, 1.0),
            Attack::Fire(_) => 1.0,
        }
    }

    /// What it would attack with now. A missile only if the player will still have enough time when it leaves.
    fn choice(&self, me: &FlightState, player: Contact, tuning: &Tuning) -> Weapon {
        let t = &tuning.enemy;
        let way = player.position - me.position;
        let closing = way.normalize_or_zero().dot(me.velocity() - player.velocity);
        let left = way.length() - closing.max(0.0) * (t.launch_warning + 0.2);
        match self.armed {
            Some(missile) if arrival(way, left, player, missile, tuning) > t.launch_time => {
                Weapon::Missile
            }
            _ => Weapon::Cannon,
        }
    }

    /// Everyone has a rhythm of its own, so that several do not move and fire as one.
    fn rhythm(&self) -> f32 {
        0.85 + 0.15 * (self.number % 3) as f32
    }

    fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.time = 0.0;
        self.closest = f32::MAX;
        self.stuck = 0.0;
    }

    /// One tick: what the pilot does with the stick. `ground` is the altitude of ground or sea.
    fn decide(
        &mut self,
        me: &FlightState,
        player: Option<Contact>,
        others: &[Contact],
        ground: impl Fn(Vec3) -> f32,
        tuning: &Tuning,
        dt: f32,
    ) -> Controls {
        let (f, t) = (&tuning.enemy_flight, &tuning.enemy);
        let shot_speed = tuning.gun(AIRCRAFT).speed;
        let (clearance, seconds) = self.caution(t);
        let (slope, way_out) = rising_ground(me, clearance, seconds, &ground);
        self.time += dt;
        self.clock += dt;
        self.change_phase(me, player, slope, f, t, dt);
        self.change_attack(me, player, ground, tuning, dt);

        let (goal, speed) = self.goal(me, player, shot_speed, f, t);
        let way = goal - me.position;
        let eager = if self.attack.threat() { AIMING } else { 1.8 };
        let mut turn = wrap_angle(way.x.atan2(-way.z) - me.heading) * eager;
        let mut angle = way.y.atan2(way.xz().length().max(300.0));

        // Away from everybody who is too close or will be in a moment.
        let right = Vec3::new(me.heading.cos(), 0.0, me.heading.sin());
        for other in others.iter().chain(&player) {
            let now = me.position - other.position;
            let soon = now + (me.velocity() - other.velocity) * 0.8;
            let gap = if soon.length() < now.length() {
                soon
            } else {
                now
            };
            let near = 1.0 - gap.length() / t.separation;
            if near > 0.0 {
                turn += 3.0 * near * gap.normalize_or_zero().dot(right);
                // Each towards its own level, so one goes up and the other down even if both are at the
                // very same place.
                let up = other.number.map_or(level(self.number) >= 0.0, |number| {
                    (level(self.number), self.number) > (level(number), number)
                });
                angle += if up { near } else { -near };
            }
        }

        turn = turn.clamp(-t.agility, t.agility);
        if self.phase == Phase::Recover && slope > DANGER.1 {
            turn = way_out;
        }
        let angle = angle.max(slope);
        let steepest = if angle > 0.0 {
            f.max_climb_angle * self.handling.climb
        } else {
            f.max_dive_angle
        };
        let lever = (speed - f.min_speed) / (f.max_speed - f.min_speed);
        Controls {
            turn,
            climb: (angle / steepest.to_radians()).clamp(-1.0, 1.0),
            throttle: ((lever.clamp(0.0, 1.0) - me.throttle) * 8.0).clamp(-1.0, 1.0),
            afterburner: speed > f.max_speed,
            fire: self.weapon == Weapon::Cannon && matches!(self.attack, Attack::Fire(_)),
            ..default()
        }
    }

    /// Metres it keeps above the ground, and how many seconds it looks ahead for that. For an attack it
    /// goes lower, or whoever flies low could never be reached.
    fn caution(&self, t: &EnemyTuning) -> (f32, f32) {
        if self.phase == Phase::Engage && !matches!(self.attack, Attack::Rest(_)) {
            ((0.5 * t.clearance).max(BUILDINGS), 2.5)
        } else {
            (t.clearance, 5.0)
        }
    }

    fn change_phase(
        &mut self,
        me: &FlightState,
        player: Option<Contact>,
        slope: f32,
        f: &FlightTuning,
        t: &EnemyTuning,
        dt: f32,
    ) {
        if self.phase == Phase::Recover {
            if self.time > SHORTEST && slope < DANGER.1 && !me.leaving_area {
                self.enter(Phase::Approach);
            }
            return;
        }
        if slope > DANGER.0 || me.leaving_area {
            self.enter(Phase::Recover);
            return;
        }
        let Some(player) = player else {
            if self.phase != Phase::Approach {
                self.enter(Phase::Approach);
            }
            return;
        };
        let way = player.position - me.position;
        let distance = way.length();
        if self.time < SHORTEST {
            return;
        }
        let rhythm = self.rhythm();
        match self.phase {
            Phase::Approach => {
                let falls_back = self.falls_back(me, player, f, t);
                if distance < self.closest - 20.0 || falls_back {
                    self.closest = distance;
                    self.stuck = 0.0;
                } else {
                    self.stuck += dt;
                }
                // Its nose has to point roughly there, or it would only fly past.
                let facing = me.forward().dot(way) > 0.5 * distance;
                if distance < t.engage_range && facing && !falls_back {
                    self.enter(Phase::Engage);
                } else if self.stuck > t.patience {
                    // Circling, or the player is faster: something else instead of more of the same.
                    self.enter(Phase::Reposition);
                }
            }
            Phase::Engage => {
                let passed = me.forward().dot(way) < 0.0;
                if passed || self.time > t.engage_time * rhythm {
                    self.enter(Phase::Reposition);
                }
            }
            Phase::Reposition => {
                // Far enough away for a run at the player, and ready to attack when it has turned.
                let ready = match self.attack {
                    Attack::Rest(left) => left < TURNING,
                    _ => true,
                };
                let run = ready && (0.8..2.0).contains(&(distance / t.engage_range));
                if run || self.time > t.reposition_time * rhythm {
                    self.side = -self.side;
                    self.enter(Phase::Approach);
                }
            }
            Phase::Recover | Phase::Down => {}
        }
    }

    /// The end of the fight for one without an engine. No attack any more, and the stick forward: the same flight
    /// as always ends it at the ground.
    fn go_down(&mut self) -> Controls {
        if self.phase != Phase::Down {
            self.enter(Phase::Down);
        }
        self.attack = Attack::Rest(f32::INFINITY);
        Controls {
            climb: -1.0,
            ..default()
        }
    }

    /// The next moment of an attack, or of the wait for one. Who may begin to aim is not decided here but
    /// in `think`, because that depends on the others.
    fn change_attack(
        &mut self,
        me: &FlightState,
        player: Option<Contact>,
        ground: impl Fn(Vec3) -> f32,
        tuning: &Tuning,
        dt: f32,
    ) {
        let (t, shot_speed) = (&tuning.enemy, tuning.gun(AIRCRAFT).speed);
        let chance = player.is_some_and(|player| self.chance(me, player, ground, tuning));
        let (near_enough, burst) = match self.weapon {
            Weapon::Cannon => (ALIGNED, t.burst_time),
            // One tick, in which it leaves.
            Weapon::Missile => (POINTING, 0.0),
        };
        let aligned = player.is_some_and(|player| {
            me.forward().angle_between(lead(me, player, shot_speed)) < near_enough.to_radians()
        });
        let warning = self.warning_time(t);
        let rest = Attack::Rest(t.attack_pause * self.rhythm());
        self.attack = match self.attack {
            Attack::Rest(left) if left > dt => Attack::Rest(left - dt),
            Attack::Rest(_) => Attack::Watch(0.0),
            Attack::Watch(time) => Attack::Watch(if chance { time + dt } else { 0.0 }),
            // The player has got away.
            _ if !chance => rest,
            Attack::Aim(time) if time + dt < warning => Attack::Aim(time + dt),
            Attack::Aim(_) if aligned => Attack::Fire(0.0),
            // Still turning in, but not for ever.
            Attack::Aim(time) if time < warning + 1.5 => Attack::Aim(time + dt),
            Attack::Fire(time) if time + dt < burst => Attack::Fire(time + dt),
            Attack::Aim(_) | Attack::Fire(_) => rest,
        };
    }

    /// Whether an attack makes sense now: near, not far off the nose, in sight, and enough time for it
    /// before the two are too close.
    fn chance(
        &self,
        me: &FlightState,
        player: Contact,
        ground: impl Fn(Vec3) -> f32,
        tuning: &Tuning,
    ) -> bool {
        let t = &tuning.enemy;
        let way = player.position - me.position;
        let closing = way.normalize_or_zero().dot(me.velocity() - player.velocity);
        let off = me
            .forward()
            .angle_between(lead(me, player, tuning.gun(AIRCRAFT).speed));
        let begun = self.attack.threat();
        let weapon = if begun {
            self.weapon
        } else {
            self.choice(me, player, tuning)
        };
        // Once begun it does not end because of a small movement.
        let (angle, seconds) = if begun {
            (1.5 * t.attack_angle, 0.8)
        } else {
            // Half as long again, because the player moves on in the meantime.
            let rate = max_turn_rate(me.speed, &tuning.enemy_flight);
            let weaker = self.handling.left.min(self.handling.right);
            let turn = 1.5 * off / (t.agility * weaker * rate);
            (
                t.attack_angle,
                turn.max(t.warning_time) + 0.5 * t.burst_time,
            )
        };
        let engages = self.phase == Phase::Engage
            && (begun || self.time + seconds < t.engage_time * self.rhythm());
        let (fits, range) = match weapon {
            Weapon::Cannon => (engages && self.gun, t.attack_range),
            // It breaks off rather than launch from too close, and is bound to the range in which the player could
            // lock on with the same missile.
            Weapon::Missile => self.armed.map_or((false, 0.0), |missile| {
                let time = arrival(way, way.length(), player, missile, tuning);
                (
                    (engages || self.phase == Phase::Approach) && time > t.launch_time,
                    tuning.profiles.missile(missile).lock_range,
                )
            }),
        };
        let steps = (way.length() / 20.0).ceil();
        fits && way.length() < range
            && way.length() - closing * seconds > t.separation
            && off < angle.to_radians()
            && (1..steps as u32).all(|i| {
                let point = me.position + way * (i as f32 / steps);
                point.y > ground(point)
            })
    }

    /// In front of the player and on the same course it could only turn round and be past in a moment. So
    /// it brakes, lets the player come by and is behind then. A very slow player cannot be let by.
    fn falls_back(
        &self,
        me: &FlightState,
        player: Contact,
        f: &FlightTuning,
        t: &EnemyTuning,
    ) -> bool {
        let way = me.position - player.position;
        let course = player.velocity.normalize_or_zero();
        self.time < t.patience
            && way.length() < t.engage_range
            && way.dot(course) > -BEHIND
            && me.forward().dot(course) > 0.5
            && player.velocity.length() > f.min_speed + 40.0
    }

    /// The point it aims at: where the player will be, missed by a little that changes all the time.
    fn aim(&self, me: &FlightState, player: Contact, shot_speed: f32, t: &EnemyTuning) -> Vec3 {
        // The aircraft follows the stick a little late, most of all up and down.
        let late = (player.velocity - me.velocity()) * Vec3::new(0.1, 0.4, 0.1);
        let way = lead(me, player, shot_speed) + late;
        let right = Vec3::new(-way.z, 0.0, way.x).normalize_or_zero();
        let (time, own) = (self.clock, self.number as f32);
        let error = right * (1.9 * time + 2.1 * own).sin() + Vec3::Y * (2.6 * time + own).sin();
        me.position + way + error * t.aim_error
    }

    /// The point it flies to, and how fast.
    fn goal(
        &self,
        me: &FlightState,
        player: Option<Contact>,
        shot_speed: f32,
        f: &FlightTuning,
        t: &EnemyTuning,
    ) -> (Vec3, f32) {
        let flat = |v: Vec3| v.with_y(0.0).normalize_or(Vec3::NEG_Z);
        let Some(player) = player else {
            // Nobody there: level and straight on.
            return (me.position + flat(me.forward()) * 1000.0, t.cruise_speed);
        };
        let level = Vec3::Y * t.level * level(self.number);
        let way = player.position - me.position;
        let ahead = flat(way);
        let across = Vec3::new(-ahead.z, 0.0, ahead.x) * self.side;
        let lead = player.velocity * (way.length() / 500.0).min(3.0);
        match self.phase {
            Phase::Approach if self.falls_back(me, player, f, t) => {
                let course = flat(player.velocity);
                let beside = Vec3::new(-course.z, 0.0, course.x) * self.side * t.passing * 2.0;
                let along = course * (course.dot(-way) + 600.0);
                (
                    player.position + beside + along + level,
                    player.velocity.length() - 130.0,
                )
            }
            Phase::Approach | Phase::Recover | Phase::Down => {
                let facing = me.forward().dot(way) > 0.5 * way.length();
                // Whoever has missiles need not hurry towards a player who is coming anyway.
                let waits = self.armed.is_some() && facing && player.velocity.dot(way) < 0.0;
                let speed = if way.length() > 1.5 * t.engage_range && !waits {
                    f.afterburner_speed
                } else if facing {
                    f.max_speed
                } else {
                    // Slower it turns tighter.
                    f.min_speed + 40.0
                };
                let place = if way.length() < t.engage_range {
                    // Straight at the player: whoever has the nose there first can attack.
                    player.position + lead * 0.3 + level
                } else {
                    player.position + lead + across * t.passing * 2.0 + level
                };
                (place, speed)
            }
            Phase::Engage => {
                let swing = (self.time * 1.3).sin() * 0.1 * way.length();
                let beside = player.position + lead + across * (t.passing + swing) + level;
                let closing = way.normalize_or_zero().dot(me.velocity() - player.velocity);
                // As long as it hopes for an attack it flies at the player, otherwise past.
                let hopes = !matches!(self.attack, Attack::Rest(_));
                let aims = hopes && way.length() - 0.8 * closing > 1.5 * t.separation;
                let place = if aims {
                    self.aim(me, player, shot_speed, t)
                } else {
                    beside
                };
                // From behind it has to be faster than the player to come past at all, but does not hurry
                // while it aims.
                let speed = if me.forward().dot(player.velocity) > 0.0 {
                    let faster = if self.attack.threat() {
                        0.0
                    } else if aims {
                        0.4 * t.overtaking
                    } else {
                        t.overtaking
                    };
                    player.velocity.length() + faster
                } else {
                    0.8 * f.max_speed
                };
                (place, speed.max(0.8 * f.max_speed))
            }
            Phase::Reposition => {
                let ahead = flat(player.velocity);
                let across = Vec3::new(-ahead.z, 0.0, ahead.x) * self.side;
                let station = player.position + ahead * t.station;
                let swing = 0.45 * t.station * (self.time * 0.9).cos();
                let behind = (station - me.position).dot(ahead);
                let speed = player.velocity.length() + 0.2 * behind;
                (
                    station + across * swing + level,
                    speed.max(f.min_speed + 25.0),
                )
            }
        }
    }
}

/// Seconds this missile would need to the player from this far away. From behind it needs much longer than from
/// the front, so this and not the distance says whether there is time for an answer.
fn arrival(way: Vec3, distance: f32, player: Contact, missile: MissileId, tuning: &Tuning) -> f32 {
    let runs = player.velocity.dot(way.normalize_or_zero());
    let speed = tuning.profiles.missile(missile).speed * tuning.enemy.launch_speed;
    distance / (speed - runs).max(1.0)
}

/// The way a shot has to take to meet the player, as long as nobody changes course.
fn lead(me: &FlightState, player: Contact, shot_speed: f32) -> Vec3 {
    let now = player.position - me.position;
    let after = |way: Vec3| now + player.velocity * (way.length() / (shot_speed + me.speed));
    after(after(after(now)))
}

/// How steeply it has to climb to pass `clearance` metres above everything ahead, in radians, and to
/// which side the ground is lower. Looks this many seconds ahead, less to the sides, and in several
/// directions, because it may turn.
fn rising_ground(
    me: &FlightState,
    clearance: f32,
    seconds: f32,
    ground: impl Fn(Vec3) -> f32,
) -> (f32, f32) {
    let steepest = |offset: f32, reach: f32| {
        let (sin, cos) = (me.heading + offset).sin_cos();
        (0..=14).fold(f32::MIN, |angle, i| {
            let run = reach * i as f32 / 14.0;
            let below = me.position + Vec3::new(sin, 0.0, -cos) * run;
            angle.max((ground(below) + clearance - me.position.y).atan2(run.max(60.0)))
        })
    };
    let reach = seconds * me.speed;
    let left = steepest(-0.9, 0.5 * reach).max(steepest(-0.4, 0.8 * reach));
    let right = steepest(0.9, 0.5 * reach).max(steepest(0.4, 0.8 * reach));
    let slope = steepest(0.0, reach).max(left).max(right);
    (slope, if left < right { -1.0 } else { 1.0 })
}

/// Everybody at the start again. Part of `combat::reset`, which has removed those of the flight before.
pub fn spawn(
    mut commands: Commands,
    tuning: Res<Tuning>,
    assets: Res<AssetServer>,
    squadron: Res<Squadron>,
    // Kept when all of them are gone, otherwise the next restart would load it from the disk again.
    mut model: Local<Handle<WorldAsset>>,
) {
    for (number, &(position, heading)) in squadron.0.iter().enumerate() {
        let f = &tuning.enemy_flight;
        let state = FlightState::at(position, heading, tuning.enemy.cruise_speed, f);
        *model = assets.load(GltfAssetLabel::Scene(0).from_asset(AIRCRAFT.model()));
        commands
            .spawn((
                Pilot::new(number as u32, &tuning.enemy),
                Stick::default(),
                Shown::new(&state),
                Pose::neutral(AIRCRAFT, state.speed),
                Transform::from_translation(position).with_rotation(state.rotation(f)),
                state,
                combatant(Team::Enemy, tuning.profile(AIRCRAFT), &tuning.combat),
                Visibility::default(),
            ))
            .with_children(|jet| {
                jet.spawn((Model, WorldAssetRoot(model.clone())))
                    .observe(aircraft::rig)
                    .observe(paint)
                    .observe(wear::fit);
                jet.spawn((
                    AimLight,
                    Transform::from_xyz(0.0, 0.0, -NOSE),
                    Visibility::Hidden,
                ));
            });
    }
}

/// The colour of the other side, for the loaded model of an enemy.
pub fn paint(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    painted: Query<&MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for entity in children.iter_descendants(ready.entity) {
        // A copy, because the player may fly the same model.
        if let Ok(material) = painted.get(entity)
            && let Some(grey) = materials.get(&material.0).cloned()
        {
            let brown = materials.add(StandardMaterial {
                base_color: PAINT,
                ..grey
            });
            commands.entity(entity).insert(MeshMaterial3d(brown));
        }
    }
}

/// All pilots decide on what they saw in the last tick, so their order does not matter.
pub fn think(
    time: Res<Time>,
    tuning: Res<Tuning>,
    terrain: Res<Terrain>,
    player: Option<Single<(Entity, &FlightState, &DamageState), With<Player>>>,
    mut enemies: Query<
        (
            &FlightState,
            &mut Pilot,
            &mut Stick,
            &Rack,
            &DamageState,
            &Status,
        ),
        Without<Player>,
    >,
    missiles: Query<&Missile>,
    // How many attacked after the last tick.
    mut attacking: Local<u32>,
) {
    let contact = |number, flight: &FlightState| Contact {
        number,
        position: flight.position,
        velocity: flight.velocity(),
    };
    let player = player.filter(|player| player.2.alive());
    // The attack of a missile goes on until it has hit or lost the player.
    let mut active = player.as_ref().map_or(0, |player| {
        missiles.iter().filter(|m| m.chases(player.0)).count() as u32
    });
    let player = player.map(|player| contact(None, player.1));
    let all: Vec<_> = enemies
        .iter()
        .map(|(flight, pilot, ..)| contact(Some(pilot.number), flight))
        .collect();
    let ground = |p: Vec3| terrain.height(p.x, p.z).max(0.0);
    let dt = time.delta_secs();
    for (flight, mut pilot, mut stick, rack, damage, &status) in &mut enemies {
        if status == Status::Emergency {
            pilot.powerless += dt;
            if pilot.powerless > tuning.enemy.gives_up {
                stick.0 = pilot.go_down();
                continue;
            }
        }
        // Whoever cannot attack any more does not warn of an attack either. A missile also needs a lock.
        let works = |part| damage.output(part, &tuning.combat) > 0.0;
        pilot.gun = works(Part::WeaponSystem);
        let guided = pilot.gun && works(Part::Avionics);
        let next = rack.selected().filter(|_| guided);
        pilot.armed = next.map(|(missile, _)| missile);
        pilot.handling = Handling::of(damage, rack, &tuning.combat);
        let mut others = all.clone();
        others.retain(|other| other.number != Some(pilot.number));
        stick.0 = pilot.decide(flight, player, &others, ground, &tuning, dt);
        active += pilot.attack.threat() as u32;
    }
    // Whoever was shot down has ended its attack as well.
    let ended = active < *attacking;

    // Only a few may attack at once. Of those who are ready, the one that has waited longest begins.
    let t = &tuning.enemy;
    let ready = enemies
        .iter()
        .filter_map(|(_, pilot, ..)| match pilot.attack {
            Attack::Watch(time) if time >= t.reaction_time => Some((time, pilot.number)),
            _ => None,
        })
        .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))
        .filter(|_| active < t.attackers && !ended);
    // Whenever one begins or ends, the others hold back for a while.
    *attacking = active + ready.is_some() as u32;
    if ended || ready.is_some() {
        for (flight, mut pilot, ..) in &mut enemies {
            if let Some(player) = player
                && ready.is_some_and(|(_, number)| number == pilot.number)
            {
                pilot.weapon = pilot.choice(flight, player, &tuning);
                pilot.attack = Attack::Aim(0.0);
            } else {
                pilot.attack.hold_back(t.attack_gap);
            }
        }
    }
}

/// The same step, map limit and collision as for the player. Whoever flies into something is gone.
pub fn fly(
    mut commands: Commands,
    time: Res<Time>,
    tuning: Res<Tuning>,
    terrain: Res<Terrain>,
    obstacles: Query<(&GlobalTransform, &Obstacle)>,
    mut enemies: Query<(Entity, &Stick, &mut FlightState, &DamageState, &Rack), With<Pilot>>,
    mut falls: MessageWriter<Fallen>,
) {
    for (entity, stick, mut state, damage, rack) in &mut enemies {
        let handling = Handling::of(damage, rack, &tuning.combat);
        let f = &tuning.enemy_flight.with(handling);
        let mut input = stick.0;
        flight::keep_in_area(&mut state, &mut input, f.play_radius);
        let from = state.position;
        state.step(input, f, time.delta_secs());
        let contact = flight::collision(from, state.position, f, &terrain, &obstacles);
        if let Some((position, on_water)) = contact {
            falls.write(Fallen(Crashed {
                position,
                velocity: state.velocity(),
                on_water,
            }));
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
pub mod tests {
    use std::time::Duration;

    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::{
        GameState,
        cannon::{self, Shot},
        combat::{
            DamageRequest, TestTargets,
            tests::{Fight, equipped},
        },
        config, effects,
        hud::AttackWarning,
        missile::{self, Impact},
    };

    const TICK: f32 = 1.0 / 120.0;
    /// Over the sea in front of the fjord, where a flight begins.
    const START: Vec3 = Vec3::new(-1385.0, 400.0, 5700.0);

    /// The player and enemies in the air, without the rest of the game. After every tick it is checked
    /// that no enemy did what its aircraft cannot do.
    /// Enemies without missiles, for everything about the cannon.
    fn guns_only() -> Tuning {
        let mut tuning = Tuning::default();
        tuning.combat.enemy_missiles = 0;
        tuning
    }

    struct Air {
        world: World,
        ticks: Schedule,
        player: Entity,
    }

    impl Air {
        fn new(terrain: Terrain, player: Vec3, places: &[(Vec3, f32)]) -> Self {
            let mut world = World::new();
            world.init_resource::<Time>();
            world.insert_resource(terrain);
            world.insert_resource(guns_only());
            world.init_resource::<Controls>();
            world.init_resource::<Messages<DamageRequest>>();
            world.init_resource::<Messages<Impact>>();
            world.init_resource::<Messages<Fallen>>();
            let mut ticks = Schedule::default();
            ticks.add_systems(
                (
                    think,
                    fly,
                    cannon::fire,
                    cannon::fly_shots,
                    missile::enemies_launch,
                    missile::fly,
                )
                    .chain(),
            );
            let mut air = Self {
                world,
                ticks,
                player: Entity::PLACEHOLDER,
            };
            air.start(player, places);
            air
        }

        fn over_the_sea(places: &[(Vec3, f32)]) -> Self {
            Self::new(Terrain::flat(0.0), START, places)
        }

        fn start(&mut self, player: Vec3, places: &[(Vec3, f32)]) {
            let mut before = self
                .world
                .query_filtered::<Entity, Or<(With<FlightState>, With<Shot>, With<Missile>)>>();
            for entity in before.iter(&self.world).collect::<Vec<_>>() {
                self.world.despawn(entity);
            }
            let tuning = self.world.resource::<Tuning>().clone();
            let state = FlightState::at(player, 0.0, 200.0, &tuning.flight);
            let combat = equipped(Team::Player, &tuning);
            let place = Transform::default();
            self.player = self.world.spawn((Player, state, combat, place)).id();
            for (number, &(position, heading)) in places.iter().enumerate() {
                self.world.spawn((
                    Pilot::new(number as u32, &tuning.enemy),
                    Stick::default(),
                    FlightState::at(position, heading, 200.0, &tuning.enemy_flight),
                    equipped(Team::Enemy, &tuning),
                    Transform::default(),
                ));
            }
        }

        fn tick(&mut self, stick: Controls) {
            let tuning = self.world.resource::<Tuning>().clone();
            if let Some(mut player) = self.world.get_mut::<FlightState>(self.player) {
                player.step(stick, &tuning.flight, TICK);
            }
            let before = self.enemies();
            let mut time = self.world.resource_mut::<Time>();
            time.advance_by(Duration::from_secs_f32(TICK));
            self.ticks.run(&mut self.world);

            let f = &tuning.enemy_flight;
            for (pilot, now) in self.enemies() {
                let (_, last) = before.iter().find(|b| b.0.number == pilot.number).unwrap();
                let moved = now.position.distance(last.position);
                let turned = wrap_angle(now.heading - last.heading).abs();
                assert!(
                    now.position.is_finite() && now.velocity().is_finite(),
                    "{now:?}"
                );
                assert!(
                    (moved - now.speed * TICK).abs() < 0.01,
                    "jumped {moved} m: {now:?}"
                );
                assert!(
                    turned <= max_turn_rate(now.speed, f) * TICK * 1.01,
                    "{now:?}"
                );
                assert!(
                    (f.min_speed..=f.afterburner_speed).contains(&now.speed),
                    "{now:?}"
                );
                let highest = f.ceiling.max(last.position.y) + 0.1;
                assert!((0.0..=highest).contains(&now.position.y), "{now:?}");
            }
        }

        fn enemies(&mut self) -> Vec<(Pilot, FlightState)> {
            let mut all = self.world.query::<(&Pilot, &FlightState)>();
            let all = all.iter(&self.world);
            let mut all: Vec<_> = all.map(|(p, s)| (p.clone(), s.clone())).collect();
            all.sort_by_key(|(pilot, _)| pilot.number);
            all
        }

        fn player(&self) -> &FlightState {
            self.world.get::<FlightState>(self.player).unwrap()
        }

        /// The missiles that are after the player, and where they are.
        fn chasing(&mut self) -> Vec<(Entity, Vec3)> {
            let mut all = self.world.query::<(Entity, &Missile)>();
            let all = all.iter(&self.world);
            all.filter(|(_, missile)| missile.chases(self.player))
                .map(|(entity, missile)| (entity, missile.position))
                .collect()
        }

        fn ground(&self, p: Vec3) -> f32 {
            self.world.resource::<Terrain>().height(p.x, p.z).max(0.0)
        }

        /// Highest ground within a second of flight.
        fn summit(&self, p: Vec3) -> f32 {
            (0..48)
                .map(|i| Vec2::from_angle(i as f32 * 0.8) * (i as f32 * 8.0))
                .fold(0.0, |top, d| {
                    top.max(self.ground(p + Vec3::new(d.x, 0.0, d.y)))
                })
        }

        /// Three enemies after a player who flies low through mountains and valleys. Tells who was lost,
        /// when and where.
        fn hunt_low(&mut self, run: u64, seconds: u32) -> Vec<String> {
            let mut random = crate::Random::new(run);
            let mut place = |above: f32| {
                let mut at = || random.range(-7000.0..7000.0);
                let p = Vec3::new(at(), 0.0, at());
                (p.with_y(self.summit(p) + above), random.range(-3.0..3.0))
            };
            let player = place(60.0).0;
            let from = [place(100.0), place(100.0), place(100.0)];
            self.start(player, &from);
            let mut lost = Vec::new();
            let mut last = self.enemies();
            for tick in 0..seconds * 120 {
                let s = tick as f32 * TICK;
                let me = self.player().clone();
                // This player ignores the ground, but stays close to it.
                let low = self.ground(me.position + me.forward() * 300.0) + 60.0;
                self.tick(Controls {
                    turn: (s * 0.37 + run as f32).sin(),
                    climb: ((low - me.position.y) / 150.0).clamp(-1.0, 1.0),
                    ..default()
                });
                let now = self.enemies();
                for (pilot, state) in &last {
                    if !now.iter().any(|(other, _)| other.number == pilot.number) {
                        lost.push(format!("run {run} at {s:.1} s: {pilot:?} {state:?}"));
                    }
                }
                last = now;
            }
            lost
        }
    }

    /// The same from many places all over the map.
    fn lost(runs: std::ops::Range<u64>, seconds: u32) -> Vec<String> {
        let runs: Vec<_> = runs.collect();
        std::thread::scope(|scope| {
            let work = |runs: &[u64]| -> Vec<String> {
                let mut air = Air::new(Terrain::generate(), START, &[]);
                let lost = runs.iter().map(|&run| air.hunt_low(run, seconds));
                lost.flatten().collect()
            };
            let threads: Vec<_> = runs
                .chunks(runs.len().div_ceil(8))
                .map(|runs| scope.spawn(move || work(runs)))
                .collect();
            threads
                .into_iter()
                .flat_map(|t| t.join().unwrap())
                .collect()
        })
    }

    #[test]
    fn nobody_flies_into_a_mountain() {
        assert_eq!(lost(0..16, 40), [""; 0]);
    }

    #[test]
    #[ignore = "the same for eight hours of flight, after changes of the pilot"]
    fn nobody_ever_flies_into_a_mountain() {
        let lost = lost(100..260, 60);
        assert!(lost.is_empty(), "{} lost\n{}", lost.len(), lost.join("\n"));
    }

    #[test]
    fn it_comes_passes_swings_and_comes_again() {
        let mut air = Air::over_the_sea(&[(START - Vec3::Z * 3500.0, 3.1)]);
        let mut phases: Vec<(Phase, f32)> = Vec::new();
        // Hardest turns to both sides while it is in front, and how near it came.
        let (mut left, mut right, mut closest) = (0f32, 0f32, f32::MAX);
        // How far it swung to both sides of the player's way in one go, at best.
        let (mut swing, mut widest) = ((0f32, 0f32), 0f32);
        for _ in 0..70 * 120 {
            air.tick(default());
            let (pilot, state) = air.enemies().remove(0);
            match phases.last_mut() {
                Some((phase, time)) if *phase == pilot.phase => *time += TICK,
                _ => phases.push((pilot.phase, 0.0)),
            }
            if pilot.phase == Phase::Reposition {
                left = left.min(state.turn);
                right = right.max(state.turn);
                // The player flies north. The first seconds are for getting there.
                if pilot.time > 3.0 {
                    let aside = state.position.x - air.player().position.x;
                    swing = (swing.0.min(aside), swing.1.max(aside));
                    widest = widest.max(swing.1.min(-swing.0));
                }
            } else {
                swing = (0.0, 0.0);
            }
            closest = closest.min(state.position.distance(air.player().position));
        }
        for pair in phases.windows(2) {
            assert!(
                matches!(
                    (pair[0].0, pair[1].0),
                    (Phase::Approach, Phase::Engage)
                        | (Phase::Engage, Phase::Reposition)
                        | (Phase::Reposition, Phase::Approach)
                ),
                "{phases:?}"
            );
            assert!(pair[0].1 >= SHORTEST - 0.02, "flickers: {phases:?}");
        }
        assert!(phases.len() >= 9, "three rounds: {phases:?}");
        assert!(left < -0.4 && right > 0.4, "{left} {right}");
        // It comes back for an attack before it has swung as far as it could.
        assert!(widest > 50.0, "{widest} m to both sides");
        assert!((40.0..300.0).contains(&closest), "{closest} m");
    }

    /// One decision after the other for a pilot that does not move, and a player always in this place.
    fn sit(pilot: &mut Pilot, me: &FlightState, player: Option<Vec3>, high: f32, seconds: f32) {
        let tuning = Tuning::default();
        let player = player.map(|position| Contact {
            number: None,
            position,
            velocity: Vec3::NEG_Z * 200.0,
        });
        for _ in 0..(seconds / TICK).round() as u32 {
            // Everything ahead is this high.
            let ground = |p: Vec3| {
                if p.z < me.position.z - 200.0 {
                    high
                } else {
                    0.0
                }
            };
            pilot.decide(me, player, &[], ground, &tuning, TICK);
        }
    }

    #[test]
    fn it_gives_up_what_leads_nowhere() {
        let t = Tuning::default().enemy;
        let f = Tuning::default().enemy_flight;
        let me = FlightState::at(START, 0.0, 200.0, &f);
        // Always three kilometres away.
        let far = Some(START + Vec3::X * 3000.0);
        let mut pilot = Pilot::new(0, &t);
        sit(&mut pilot, &me, far, 0.0, t.patience);
        assert_eq!(pilot.phase(), Phase::Approach);
        sit(&mut pilot, &me, far, 0.0, SHORTEST + 0.1);
        assert_eq!(pilot.phase(), Phase::Reposition);
        // And it does not stay with that either.
        sit(&mut pilot, &me, far, 0.0, t.reposition_time);
        assert_eq!(pilot.phase(), Phase::Approach);

        // Never past the player.
        let near = Some(START - Vec3::Z * 500.0);
        let mut pilot = Pilot::new(0, &t);
        sit(&mut pilot, &me, near, 0.0, SHORTEST + 0.1);
        assert_eq!(pilot.phase(), Phase::Engage);
        sit(&mut pilot, &me, near, 0.0, t.engage_time);
        assert_eq!(pilot.phase(), Phase::Reposition);

        // The player is behind it now: at once, and not only when the time is over.
        let behind = Some(START + Vec3::Z * 500.0);
        let mut pilot = Pilot::new(0, &t);
        sit(&mut pilot, &me, near, 0.0, SHORTEST + 0.1);
        sit(&mut pilot, &me, behind, 0.0, SHORTEST + 0.1);
        assert_eq!(pilot.phase(), Phase::Reposition);
        // With the player behind it, it does not even begin.
        let mut pilot = Pilot::new(0, &t);
        sit(&mut pilot, &me, behind, 0.0, 2.0 * SHORTEST + 0.1);
        assert_eq!(pilot.phase(), Phase::Approach);
    }

    #[test]
    fn who_touches_the_ground_is_gone_and_the_others_fly_on() {
        let high = START - Vec3::Z * 2000.0;
        let mut air = Air::over_the_sea(&[(high.with_y(12.0), 0.0), (high, 0.0)]);
        // Too steep and too low for anything the pilot could do.
        let mut all = air.world.query::<(&Pilot, &mut FlightState)>();
        for (pilot, mut state) in all.iter_mut(&mut air.world) {
            if pilot.number == 0 {
                state.climb = -0.8;
            }
        }
        for _ in 0..120 {
            air.tick(default());
        }
        let left: Vec<_> = air
            .enemies()
            .iter()
            .map(|(pilot, _)| pilot.number)
            .collect();
        assert_eq!(left, [1]);
    }

    #[test]
    fn a_mountain_ahead_comes_before_everything_else() {
        let tuning = Tuning::default();
        let (f, t) = (&tuning.enemy_flight, &tuning.enemy);
        let me = FlightState::at(START, 0.0, 200.0, f);
        let near = Some(START - Vec3::Z * 500.0);
        let mut pilot = Pilot::new(0, t);
        // In the very first tick, not only after the shortest time of a phase.
        sit(&mut pilot, &me, near, 1200.0, TICK);
        assert_eq!(pilot.phase(), Phase::Recover);
        sit(&mut pilot, &me, near, 1200.0, 20.0);
        assert_eq!(pilot.phase(), Phase::Recover, "as long as it is there");
        sit(&mut pilot, &me, near, 0.0, TICK);
        assert_eq!(pilot.phase(), Phase::Approach, "over, and long enough");

        // A cliff on the right: away from it, and up.
        let cliff = |p: Vec3| if p.x > START.x + 100.0 { 900.0 } else { 0.0 };
        let mut pilot = Pilot::new(0, t);
        let stick = pilot.decide(&me, None, &[], cliff, &tuning, TICK);
        assert_eq!((stick.turn, stick.climb), (-1.0, 1.0));
    }

    #[test]
    fn nobody_follows_the_player_out_of_the_area() {
        let edge = Vec3::new(10_000.0, 500.0, 0.0);
        let mut air = Air::over_the_sea(&[]);
        let radius = air.world.resource::<Tuning>().enemy_flight.play_radius;
        // This player circles outside of it.
        air.start(Vec3::X * 14_000.0 + Vec3::Y * 500.0, &[(edge, 1.57)]);
        let (mut furthest, mut returns) = (0f32, 0);
        let mut last = Phase::Approach;
        for _ in 0..90 * 120 {
            air.tick(Controls {
                turn: 1.0,
                ..default()
            });
            let (pilot, state) = air.enemies().remove(0);
            furthest = furthest.max(state.position.xz().length());
            returns += (last != Phase::Recover && pilot.phase == Phase::Recover) as u32;
            last = pilot.phase;
        }
        assert!(furthest < radius + 1000.0, "{furthest} m");
        assert!(returns > 1);
    }

    #[test]
    fn without_a_player_it_flies_level_and_straight_on() {
        for how in ["destroyed", "gone"] {
            let mut air = Air::over_the_sea(&[(START - Vec3::Z * 2000.0, 2.0)]);
            // In the middle of an approach, with a turn and a descent.
            for _ in 0..3 * 120 {
                air.tick(default());
            }
            if how == "gone" {
                air.world.despawn(air.player);
            } else {
                air.world
                    .get_mut::<DamageState>(air.player)
                    .unwrap()
                    .destroy();
            }
            for _ in 0..6 * 120 {
                air.tick(default());
            }
            let (pilot, before) = air.enemies().remove(0);
            assert_eq!(pilot.phase(), Phase::Approach, "{how}");
            for _ in 0..120 {
                air.tick(default());
            }
            let (_, state) = air.enemies().remove(0);
            assert!((state.position.y - before.position.y).abs() < 1.0, "{how}");
            assert!(
                wrap_angle(state.heading - before.heading).abs() < 0.01,
                "{how}"
            );
        }
    }

    #[test]
    fn several_keep_apart_even_from_the_same_place() {
        for count in [2, 3] {
            let mut air = Air::over_the_sea(&vec![(START - Vec3::Z * 2500.0, 3.1); count]);
            let (mut close, mut alike, mut ticks, mut altitudes) = (0, 0, 0, [0.0; 3]);
            for tick in 0..60 * 120 {
                let s = tick as f32 * TICK;
                air.tick(Controls {
                    turn: 0.8 * (s * 0.4).sin(),
                    ..default()
                });
                let all = air.enemies();
                assert_eq!(all.len(), count);
                if s < 5.0 {
                    continue;
                }
                ticks += 1;
                for (altitude, (_, state)) in altitudes.iter_mut().zip(&all) {
                    *altitude += state.position.y;
                }
                let gap = |a: usize, b: usize| all[a].1.position.distance(all[b].1.position);
                let nearest = (0..count)
                    .map(|i| gap(i, (i + 1) % count))
                    .fold(f32::MAX, f32::min);
                close += (nearest < 40.0) as u32;
                let same = all.iter().all(|(pilot, _)| pilot.phase == all[0].0.phase);
                alike += (same && nearest < 200.0) as u32;
            }
            // Each has its own altitude, which does not depend on how close they are.
            let high = |i: usize| altitudes[i] / ticks as f32 - START.y;
            assert!(high(1) > high(0) + 15.0, "{} {}", high(0), high(1));
            assert!(
                count < 3 || high(2) < high(0) - 15.0,
                "{} {}",
                high(0),
                high(2)
            );
            // Two aircraft are 15 m long. They may cross, but not stay together.
            assert!(
                close * 50 < ticks,
                "{count}: close in {close} of {ticks} ticks"
            );
            assert!(
                alike * 3 < ticks,
                "{count}: as one in {alike} of {ticks} ticks"
            );
        }
    }

    #[test]
    fn it_flies_with_every_allowed_tuning_value() {
        for (name, tuning) in config::tests::extremes() {
            let places = [
                (START - Vec3::Z * 2000.0, 3.1),
                (START + Vec3::X * 900.0, 0.0),
            ];
            let mut air = Air::over_the_sea(&[]);
            air.world.insert_resource(tuning);
            air.start(START, &places);
            for tick in 0..8 * 120 {
                air.tick(Controls {
                    turn: (tick as f32 * TICK).sin(),
                    ..default()
                });
            }
            assert_eq!(air.enemies().len(), 2, "{name}");
        }
    }

    /// The same, but without missiles. A restart brings them back.
    pub fn scramble(places: &[(Vec3, f32)]) -> Fight {
        let mut fight = scramble_armed(places);
        let world = fight.game.app.world_mut();
        for (mut rack, _) in world.query::<(&mut Rack, &Pilot)>().iter_mut(world) {
            *rack = Rack::new(&[], 0);
        }
        fight
    }

    /// The whole game with these enemies in the air, just restarted.
    pub fn scramble_armed(places: &[(Vec3, f32)]) -> Fight {
        let mut fight = Fight::new();
        let world = fight.game.app.world_mut();
        world.insert_resource(TestTargets::default());
        world.insert_resource(Squadron(places.to_vec()));
        fight.game.tap(KeyCode::KeyR);
        assert_eq!(fight.enemies().len(), places.len());
        fight
    }

    fn three() -> [(Vec3, f32); 3] {
        let ahead = START - Vec3::Z * 3000.0;
        [
            (ahead, 3.1),
            (ahead + Vec3::X * 900.0, 3.4),
            (ahead - Vec3::X * 900.0, 2.8),
        ]
    }

    impl Fight {
        pub fn pilots(&mut self) -> Vec<(Pilot, FlightState, Transform)> {
            let world = self.game.app.world_mut();
            let mut all = world.query::<(&Pilot, &FlightState, &Transform)>();
            let all = all.iter(world);
            let mut all: Vec<_> = all.map(|(p, s, t)| (p.clone(), s.clone(), *t)).collect();
            all.sort_by_key(|(pilot, ..)| pilot.number);
            all
        }

        /// Steers towards this enemy with the keys for one frame, like a person.
        pub fn chase(&mut self, enemy: Entity) {
            use KeyCode::*;
            let me = self.game.flight();
            let state = self.game.app.world().get::<FlightState>(enemy).unwrap();
            // A little ahead of it, because shots take their time.
            let way = state.position - me.position;
            let way = way + (state.velocity() - me.velocity()) * (way.length() / 1000.0);
            let off = wrap_angle(way.x.atan2(-way.z) - me.heading);
            let up = way.y.atan2(way.xz().length()) - me.climb;
            for (key, wanted) in [
                (KeyA, off < -0.02),
                (KeyD, off > 0.02),
                (KeyS, up > 0.02),
                (KeyW, up < -0.02),
                (KeyE, off.abs() < 0.3),
                (KeyQ, off.abs() > 0.8 && me.speed > 170.0),
            ] {
                if wanted {
                    self.game.hold(&[key]);
                } else {
                    self.game.release(&[key]);
                }
            }
            self.game.frames(1);
        }
    }

    #[test]
    fn it_can_be_locked_on_and_shot_down() {
        for weapon in [KeyCode::KeyJ, KeyCode::KeyL] {
            let mut fight = scramble(&three()[..1]);
            let enemy = fight.enemy();
            let (mut frames, mut locks) = (0, 0);
            while fight.health(enemy).is_some() {
                frames += 1;
                assert!(frames < 120 * 60, "{weapon:?}: never in two minutes");
                if fight.targeting().state().is_none() {
                    fight.game.tap(KeyCode::KeyK);
                }
                let locked = fight.targeting().locked() == Some(enemy);
                locks += locked as u32;
                if locked {
                    // The instruments see it as well.
                    let world = fight.game.app.world_mut();
                    let mut texts = world.query::<&Text>();
                    assert!(texts.iter(world).any(|text| text.0.starts_with("LOCK")));
                }
                // The cannon all the time, a missile at every lock.
                if weapon == KeyCode::KeyJ || (locked && frames % 2 == 0) {
                    fight.game.hold(&[weapon]);
                } else {
                    fight.game.release(&[weapon]);
                }
                fight.chase(enemy);
            }
            assert!(locks > 0, "{weapon:?}");
            let last = *fight.log().hits.last().unwrap();
            assert!(
                last.destroyed() && last.velocity.length() > 100.0,
                "{last:?}"
            );
            assert!(
                fight.pilots().is_empty(),
                "no pilot is left without its aircraft"
            );
            assert_eq!(fight.game.state(), GameState::Flying);
            println!("{weapon:?}: {:.0} s", frames as f32 / 60.0);
        }
    }

    #[test]
    fn one_less_does_not_disturb_the_others_and_a_restart_brings_all_back() {
        let mut fight = scramble(&three());
        let (start, entities) = (fight.pilots(), fight.game.entities());
        for round in 0..3 {
            fight.game.fly(4.0);
            let first = fight.enemies()[0];
            fight.request(fight.player, Team::Player, first, 500.0);
            fight.game.frames(1);
            let before = fight.pilots();
            assert_eq!(before.len(), 2, "round {round}");
            fight.game.fly(1.0);
            for ((_, now, _), (_, before, _)) in fight.pilots().iter().zip(&before) {
                assert!(now.position.distance(before.position) > 100.0);
            }
            fight.game.tap(KeyCode::KeyR);
            assert_eq!(fight.pilots(), start, "round {round}");
            assert_eq!(fight.game.entities(), entities, "round {round}");
            for enemy in fight.enemies() {
                assert_eq!(fight.health(enemy), Some(100.0));
            }
        }
    }

    #[test]
    fn a_pause_stops_them_and_a_crash_of_the_player_does_not() {
        let mut fight = scramble(&three());
        fight.game.fly(3.0);
        fight.game.tap(KeyCode::Escape);
        fight.game.frames(1);
        assert_eq!(fight.game.state(), GameState::Paused);
        let before = fight.pilots();
        fight.game.fly(3.0);
        assert_eq!(fight.pilots(), before);
        fight.game.tap(KeyCode::Escape);
        fight.game.frames(2);
        assert_ne!(fight.pilots(), before);

        fight.game.crash();
        let before = fight.pilots();
        fight.game.fly(5.0);
        let after = fight.pilots();
        assert_eq!(after.len(), 3);
        for ((pilot, now, _), (_, before, _)) in after.iter().zip(&before) {
            assert_eq!(pilot.phase(), Phase::Approach);
            assert!(now.position.distance(before.position) > 500.0);
        }
    }

    #[test]
    fn the_frame_rate_does_not_change_how_they_fly() {
        let places = |fps: f64| {
            let mut fight = scramble(&three());
            fight.game.fps = fps;
            fight.game.fly(12.0);
            fight.pilots()
        };
        let expected = places(120.0);
        for fps in [30.0, 60.0, 240.0] {
            for ((pilot, state, shown), (other, same, _)) in places(fps).iter().zip(&expected) {
                assert_eq!(pilot.phase, other.phase, "{fps} FPS");
                // One tick more or less.
                let off = state.position.distance(same.position);
                assert!(off < 2.0 * same.speed * TICK + 1.0, "{fps} FPS: {off} m");
                // The picture is at most one tick behind.
                let behind = state.position.distance(shown.translation);
                assert!(behind <= state.speed * TICK + 0.01, "{fps} FPS: {behind} m");
            }
        }
    }

    #[test]
    #[ignore = "prints how the enemies fly, for tuning"]
    fn look_at_the_flight() {
        for count in [1, 3] {
            for (name, hands) in HANDS {
                let places: Vec<_> = (0..count)
                    .map(|i| (START + Vec3::new(i as f32 * 400.0, 50.0, -3500.0), 3.1))
                    .collect();
                let mut air = Air::new(Terrain::generate(), START, &places);
                let mut seconds = std::collections::BTreeMap::new();
                let (mut changes, mut closest, mut player_gap) =
                    (String::new(), f32::MAX, f32::MAX);
                let (mut ahead, mut shootable, mut far, mut lowest) = (0, 0, 0.0f32, f32::MAX);
                let mut last = None;
                let total = 90 * 120;
                for tick in 0..total {
                    let me = air.player().clone();
                    let near = |s: &FlightState| s.position.distance(me.position);
                    let mut all = air.enemies();
                    all.sort_by(|a, b| near(&a.1).total_cmp(&near(&b.1)));
                    let target = all.first().map(|(_, state)| state.position);
                    let threat = all.iter().any(|(pilot, _)| pilot.attack.threat());
                    air.tick(hands(tick as f32 * TICK, &me, target, threat));
                    let me = air.player().clone();
                    let all = air.enemies();
                    for (i, (pilot, state)) in all.iter().enumerate() {
                        *seconds.entry(format!("{:?}", pilot.phase)).or_insert(0.0) +=
                            TICK / count as f32;
                        let way = state.position - me.position;
                        let off = me.forward().angle_between(way).to_degrees();
                        ahead += (off < 35.0 && way.length() < 3000.0) as usize;
                        shootable += (off < 20.0 && way.length() < 1200.0) as usize;
                        far = far.max(way.length());
                        player_gap = player_gap.min(way.length());
                        let h = air
                            .world
                            .resource::<Terrain>()
                            .height(state.position.x, state.position.z)
                            .max(0.0);
                        lowest = lowest.min(state.position.y - h);
                        for (_, other) in &all[i + 1..] {
                            closest = closest.min(state.position.distance(other.position));
                        }
                    }
                    if let Some((pilot, _)) = all.first()
                        && last != Some(pilot.phase)
                    {
                        last = Some(pilot.phase);
                        changes += &format!(
                            "{:.0}{} ",
                            tick as f32 * TICK,
                            &format!("{:?}", pilot.phase)[..2]
                        );
                    }
                }
                let share = |n: usize| 100 * n / (total * count);
                println!(
                    "{count} {name:9} ahead {:2}% shootable {:2}% far {far:.0} gap {player_gap:.0} each other {closest:.0} lowest {lowest:.0} left {} {seconds:.0?}\n    {changes}",
                    share(ahead),
                    share(shootable),
                    air.enemies().len()
                );
            }
        }
    }

    /// What a person does while enemies attack. Gets the time, the own state, the nearest enemy and whether
    /// somebody aims or fires.
    type Hands = fn(f32, &FlightState, Option<Vec3>, bool) -> Controls;

    const HANDS: [(&str, Hands); 9] = [
        ("straight", |_, _, _, _| default()),
        ("gentle", |s, _, _, _| Controls {
            turn: 0.25 * (s * 0.5).sin(),
            ..default()
        }),
        ("weaving", |s, _, _, _| Controls {
            turn: (s * 0.5).sin(),
            climb: 0.4 * (s * 0.23).sin(),
            ..default()
        }),
        ("circling", |_, _, _, _| Controls {
            turn: 0.6,
            ..default()
        }),
        ("fast", |s, _, _, _| Controls {
            turn: 0.5 * (s * 0.2).sin(),
            afterburner: true,
            ..default()
        }),
        ("hunting", hunt),
        ("dodging", |s, me, target, threat| {
            if threat {
                Controls {
                    turn: 1.0,
                    climb: 0.5,
                    ..default()
                }
            } else {
                hunt(s, me, target, threat)
            }
        }),
        ("evading", evade),
        ("low", |s, me, _, _| Controls {
            turn: 0.25 * (s * 0.5).sin(),
            climb: ((60.0 - me.position.y) / 100.0).clamp(-1.0, 1.0),
            ..default()
        }),
    ];

    /// Flies straight on, and turns hard as soon as it is warned.
    fn evade(_: f32, _: &FlightState, _: Option<Vec3>, threat: bool) -> Controls {
        Controls {
            turn: if threat { 1.0 } else { 0.0 },
            climb: if threat { 0.5 } else { 0.0 },
            ..default()
        }
    }

    fn hunt(_: f32, me: &FlightState, target: Option<Vec3>, _: bool) -> Controls {
        let way = target.unwrap_or(START) - me.position;
        let off = wrap_angle(way.x.atan2(-way.z) - me.heading);
        let up = way.y.atan2(way.xz().length().max(200.0));
        Controls {
            turn: (off * 1.5).clamp(-1.0, 1.0),
            climb: (up * 1.5).clamp(-1.0, 1.0),
            // Slower in a hard turn, as a person would.
            throttle: if off.abs() > 1.0 && me.speed > 190.0 {
                -1.0
            } else {
                1.0
            },
            ..default()
        }
    }

    /// Eyes and head of a person: sees everything a little late, and does not know at once where somebody
    /// is who has left the picture.
    #[derive(Default)]
    struct Eyes {
        seen: std::collections::VecDeque<(Option<Vec3>, bool)>,
        hidden: f32,
    }

    impl Eyes {
        fn look(&mut self, me: &FlightState, now: (Option<Vec3>, bool)) -> (Option<Vec3>, bool) {
            self.seen.push_back(now);
            if self.seen.len() > 48 {
                self.seen.pop_front();
            }
            let (target, threat) = self.seen[0];
            let off = |target: Vec3| me.forward().angle_between(target - me.position);
            let visible = target.is_none_or(|target| off(target) < 0.8);
            self.hidden = if visible { 0.0 } else { self.hidden + TICK };
            if !visible && self.hidden < 1.2 {
                return (Some(me.position + me.forward() * 1000.0), threat);
            }
            (target, threat)
        }
    }

    /// One attack as it was seen, in seconds since the start of its run.
    #[derive(Clone, Copy, Debug)]
    struct Seen {
        run: u64,
        number: u32,
        /// The warning begins.
        from: f32,
        /// It begins to fire, and from how far away.
        fires: Option<(f32, f32)>,
        shots: usize,
        to: f32,
    }

    /// A missile after the player, from the launch to its end.
    #[derive(Clone, Copy, Debug)]
    struct Launch {
        missile: Entity,
        run: u64,
        at: f32,
        distance: f32,
        to: f32,
        hit: bool,
    }

    /// Everything that happened in some fights over the sea.
    #[derive(Default)]
    struct Record {
        attacks: Vec<Seen>,
        launches: Vec<Launch>,
        /// Run and second of every hit.
        hits: Vec<(u64, f32)>,
        /// Share of the time in which an enemy is in front of the player, and in reach of its cannon.
        ahead: f32,
        reach: f32,
    }

    /// Several fights against these enemies, each from other places. The player cannot be shot down.
    fn duel(tuning: &Tuning, count: usize, hands: Hands, runs: u64, seconds: u32) -> Record {
        let mut air = Air::over_the_sea(&[]);
        air.world.insert_resource(tuning.clone());
        let mut record = Record::default();
        let blow = tuning.missile(AIRCRAFT).damage * tuning.enemy.launch_damage;
        let share = 1.0 / (runs as f32 * seconds as f32 * 120.0 * count as f32);
        for run in 0..runs {
            let mut random = crate::Random::new(run);
            let places: Vec<_> = (0..count)
                .map(|i| {
                    let aside = i as f32 * 900.0 + random.range(-600.0..600.0);
                    let ahead = random.range(-3800.0..-3000.0);
                    (START + Vec3::new(aside, 50.0, ahead), 3.1)
                })
                .collect();
            air.start(START, &places);
            let mut eyes = Eyes::default();
            let mut open: Vec<Seen> = Vec::new();
            for tick in 0..seconds * 120 {
                let s = tick as f32 * TICK;
                let me = air.player().clone();
                let all = air.enemies();
                let nearest = all.iter().map(|(_, state)| state.position).min_by(|a, b| {
                    let far = |p: &Vec3| p.distance(me.position);
                    far(a).total_cmp(&far(b))
                });
                for (_, state) in &all {
                    let way = state.position - me.position;
                    let off = me.forward().angle_between(way).to_degrees();
                    record.ahead += share * (off < 35.0 && way.length() < 3000.0) as u32 as f32;
                    record.reach += share * (off < 20.0 && way.length() < 1200.0) as u32 as f32;
                }
                let threat = all.iter().any(|(pilot, _)| pilot.attack.threat());
                let chased = air.chasing();
                let (nearest, threat) = eyes.look(&me, (nearest, threat || !chased.is_empty()));
                let before = air.shots();
                air.tick(hands(s, &me, nearest, threat));
                let mut fresh = air.shots();
                fresh.retain(|shot| !before.contains(shot));

                let mut firing = 0;
                for (pilot, state) in air.enemies() {
                    let running = open.iter().position(|seen| seen.number == pilot.number);
                    if pilot.attack.threat() {
                        let missile = pilot.weapon == Weapon::Missile;
                        assert!(
                            pilot.phase == Phase::Engage
                                || (missile && pilot.phase == Phase::Approach)
                        );
                        if running.is_none() {
                            assert_eq!(pilot.attack, Attack::Aim(0.0), "always a warning first");
                            let mut last = all.iter().filter(|(p, _)| p.number == pilot.number);
                            let Some((
                                Pilot {
                                    attack: Attack::Watch(time),
                                    ..
                                },
                                _,
                            )) = last.next()
                            else {
                                panic!("out of a pause: {pilot:?}");
                            };
                            assert!(time + 1.5 * TICK > tuning.enemy.reaction_time, "{time}");
                            open.push(Seen {
                                run,
                                number: pilot.number,
                                from: s,
                                fires: None,
                                shots: 0,
                                to: s,
                            });
                        }
                    } else if let Some(i) = running {
                        record.attacks.push(Seen {
                            to: s,
                            ..open.remove(i)
                        });
                    }
                    if let (Attack::Fire(_), Some(i)) = (pilot.attack, running) {
                        firing += 1;
                        let distance = state.position.distance(me.position);
                        if open[i].fires.is_none() {
                            open[i].fires = Some((s, distance));
                            let player = Contact {
                                number: None,
                                position: me.position,
                                velocity: me.velocity(),
                            };
                            let aim = lead(&state, player, tuning.gun(AIRCRAFT).speed);
                            let off = state.forward().angle_between(aim).to_degrees();
                            // One degree for the tick in between.
                            let most = match pilot.weapon {
                                Weapon::Cannon => ALIGNED,
                                Weapon::Missile => POINTING,
                            };
                            assert!(off < most + 1.0, "fires {off} degrees beside: {pilot:?}");
                        }
                        open[i].shots += fresh.len();
                    }
                }
                assert!(fresh.len() <= firing, "somebody fires without the trigger");
                // A missile on its way counts like an enemy that attacks.
                let now = air.chasing();
                let attacks = open.len() + chased.iter().filter(|m| now.contains(m)).count();
                assert!(attacks <= tuning.enemy.attackers as usize, "{open:?}");
                let mut requests = air.world.resource_mut::<Messages<DamageRequest>>();
                let hits: Vec<_> = requests.drain().map(|request| request.amount).collect();
                let hit = hits.contains(&blow);
                record.hits.extend(hits.iter().map(|_| (run, s)));
                for (missile, position) in now.iter().copied() {
                    if !chased.iter().any(|(before, _)| *before == missile) {
                        record.launches.push(Launch {
                            missile,
                            run,
                            at: s,
                            distance: position.distance(me.position),
                            to: f32::MAX,
                            hit: false,
                        });
                    }
                }
                for launch in &mut record.launches {
                    let over = !now.iter().any(|(missile, _)| *missile == launch.missile);
                    if launch.run == run && launch.to == f32::MAX && over {
                        (launch.to, launch.hit) = (s, hit);
                    }
                }
            }
        }
        record
    }

    /// The rules of a fair fight, for everything that was seen.
    fn assert_fair(seen: &[Seen], tuning: &Tuning, how: &str) {
        let t = &tuning.enemy;
        // Less than two ticks.
        let nearly = 0.015;
        for a in seen {
            assert!(a.from > t.attack_grace - nearly, "{how}: {a:?}");
            if let Some((fires, _)) = a.fires {
                assert!(fires - a.from > t.warning_time - nearly, "{how}: {a:?}");
                assert!(a.to - fires < t.burst_time + nearly, "{how}: {a:?}");
                let most = (t.burst_time * tuning.gun(AIRCRAFT).fire_rate).ceil() as usize
                    * t.attackers as usize;
                assert!((1..=most).contains(&a.shots), "{how}: {a:?}");
            } else {
                assert_eq!(a.shots, 0, "{how}: {a:?}");
            }
            for b in seen {
                if a.run != b.run || b.from <= a.from {
                    continue;
                }
                assert!(
                    b.from - a.from > t.attack_gap - nearly,
                    "{how}: {a:?} {b:?}"
                );
                let since = b.from - a.to;
                if a.number == b.number {
                    assert!(since > 0.85 * t.attack_pause - nearly, "{how}: {a:?} {b:?}");
                } else if since >= 0.0 {
                    assert!(since > t.attack_gap - nearly, "{how}: {a:?} {b:?}");
                }
            }
        }
    }

    fn hands(wanted: &str) -> Hands {
        HANDS.iter().find(|(name, _)| *name == wanted).unwrap().1
    }

    #[test]
    fn every_attack_is_announced_and_short_and_a_pause_follows() {
        let tuning = guns_only();
        let fights = [
            (1, "straight"),
            (1, "circling"),
            (1, "hunting"),
            (2, "evading"),
            (3, "straight"),
            (3, "weaving"),
            (3, "hunting"),
        ];
        std::thread::scope(|scope| {
            for (count, name) in fights {
                let tuning = &tuning;
                scope.spawn(move || {
                    let how = format!("{count} against {name}");
                    let record = duel(tuning, count, hands(name), 2, 60);
                    assert_fair(&record.attacks, tuning, &how);
                    // And there are some, but not all the time.
                    let bursts = record.attacks.iter().filter(|a| a.fires.is_some());
                    assert!((1..=18).contains(&bursts.count()), "{how}");
                    let mut who: Vec<_> = record.attacks.iter().map(|a| a.number).collect();
                    who.sort();
                    who.dedup();
                    assert_eq!(who.len(), count, "{how}: everybody gets a turn");
                });
            }
        });
    }

    /// Also when somebody else is already waiting for its turn.
    #[test]
    fn nobody_begins_in_the_moment_another_one_ends() {
        let mut tuning = guns_only();
        // Shorter than an attack, so that the pause after it counts and not the one after its beginning.
        tuning.enemy.attack_gap = 1.5;
        for name in ["circling", "weaving"] {
            let record = duel(&tuning, 3, hands(name), 3, 60);
            assert!(record.attacks.len() > 10);
            assert_fair(&record.attacks, &tuning, name);
        }
    }

    #[test]
    fn who_shoots_down_an_attacker_has_a_pause_as_well() {
        let gap = Tuning::default().enemy.attack_gap;
        for warned in [0.5, 1.0, 1.7, 2.4] {
            let places: Vec<_> = (0..3)
                .map(|i| (START + Vec3::new(i as f32 * 400.0, 50.0, -3500.0), 3.1))
                .collect();
            let mut air = Air::over_the_sea(&places);
            let circling = Controls {
                turn: 0.6,
                ..default()
            };
            let attacker = |air: &mut Air| {
                let mut all = air.world.query::<(Entity, &Pilot)>();
                let mut all = all.iter(&air.world);
                all.find(|(_, pilot)| pilot.attack.threat())
                    .map(|(enemy, _)| enemy)
            };
            // Whoever attacks for that long is shot down.
            let (mut tick, mut since, mut shot_down) = (0, 0.0, 0);
            while shot_down < 2 {
                tick += 1;
                assert!(tick < 180 * 120, "nobody attacks");
                air.tick(circling);
                let Some(enemy) = attacker(&mut air) else {
                    since = 0.0;
                    continue;
                };
                since += TICK;
                if since < warned {
                    continue;
                }
                air.world.despawn(enemy);
                (since, shot_down) = (0.0, shot_down + 1);
                for passed in 1..(gap / TICK) as u32 {
                    air.tick(circling);
                    let next = attacker(&mut air);
                    assert!(next.is_none(), "after {} s", passed as f32 * TICK);
                }
            }
        }
    }

    #[test]
    fn never_more_than_allowed_attack_at_once() {
        // Eager enemies, so that they would like to attack together.
        let mut tuning = guns_only();
        tuning.enemy.attackers = 2;
        tuning.enemy.attack_grace = 0.0;
        tuning.enemy.attack_pause = 1.0;
        tuning.enemy.attack_gap = 0.4;
        let record = duel(&tuning, 3, hands("straight"), 3, 60);
        assert_fair(&record.attacks, &tuning, "two of three");
        let together = record.attacks.iter().any(|a| {
            let mut others = record.attacks.iter();
            others.any(|b| a.run == b.run && a.from < b.from && b.from < a.to)
        });
        assert!(together, "the rule was never needed");

        tuning.enemy.attackers = 0;
        let record = duel(&tuning, 3, hands("straight"), 1, 40);
        assert!(record.attacks.is_empty() && record.hits.is_empty());
    }

    #[test]
    fn who_ignores_the_warning_is_hit_and_who_turns_away_is_not() {
        let tuning = guns_only();
        let count = |name| {
            let record = duel(&tuning, 1, hands(name), 3, 70);
            let shots: usize = record.attacks.iter().map(|a| a.shots).sum();
            (shots, record.hits.len())
        };
        let ((shots, straight), (_, evading)) = std::thread::scope(|scope| {
            let straight = scope.spawn(|| count("straight"));
            let evading = count("evading");
            (straight.join().unwrap(), evading)
        });
        println!("{straight} hits of {shots} flying straight on, {evading} turning away");
        assert!(straight >= 6, "{straight}");
        assert!(evading * 4 <= straight, "{evading} of {straight}");
        // Nobody aims perfectly, not even at somebody who does nothing.
        assert!(straight * 10 <= shots * 7, "{straight} of {shots}");
    }

    #[test]
    fn it_only_attacks_what_it_can_see_and_reach_in_time() {
        let tuning = Tuning::default();
        let me = FlightState::at(START, 0.0, 200.0, &tuning.enemy_flight);
        let mut pilot = Pilot::new(0, &tuning.enemy);
        pilot.enter(Phase::Engage);
        pilot.attack = Attack::Watch(0.0);
        let chance = |pilot: &Pilot, way: Vec3, speed: f32, wall: f32| {
            let player = Contact {
                number: None,
                position: START + way,
                velocity: Vec3::NEG_Z * speed,
            };
            // A narrow ridge between the two.
            let ground = |p: Vec3| {
                if (300.0..340.0).contains(&(START.z - p.z)) {
                    wall
                } else {
                    0.0
                }
            };
            pilot.chance(&me, player, ground, &tuning)
        };
        let ahead = Vec3::NEG_Z * 800.0;
        assert!(chance(&pilot, ahead, 200.0, 0.0));
        assert!(chance(&pilot, ahead, 200.0, START.y - 20.0), "above it");
        assert!(!chance(&pilot, ahead, 200.0, START.y + 20.0), "no view");
        assert!(!chance(&pilot, -ahead, 200.0, 0.0), "behind it");
        assert!(!chance(&pilot, Vec3::X * 800.0, 200.0, 0.0), "beside it");
        assert!(!chance(&pilot, 2.0 * ahead, 200.0, 0.0), "too far");
        assert!(!chance(&pilot, 0.15 * ahead, 200.0, 0.0), "too close");
        // They meet before the warning is over.
        assert!(!chance(&pilot, ahead, -300.0, 0.0), "no time");
        for phase in [Phase::Approach, Phase::Reposition, Phase::Recover] {
            pilot.enter(phase);
            assert!(!chance(&pilot, ahead, 200.0, 0.0), "{phase:?}");
        }
    }

    #[test]
    fn it_goes_lower_for_an_attack_but_never_as_low_as_the_buildings() {
        let mut t = Tuning::default().enemy;
        let mut pilot = Pilot::new(0, &t);
        pilot.enter(Phase::Engage);
        assert_eq!(pilot.caution(&t).0, t.clearance);
        pilot.attack = Attack::Watch(0.0);
        assert_eq!(pilot.caution(&t).0, 0.5 * t.clearance);
        t.clearance = 60.0;
        assert_eq!(pilot.caution(&t).0, BUILDINGS);
        pilot.enter(Phase::Recover);
        assert_eq!(pilot.caution(&t).0, t.clearance);
    }

    impl Air {
        fn shots(&mut self) -> Vec<Entity> {
            let mut all = self.world.query_filtered::<Entity, With<Shot>>();
            all.iter(&self.world).collect()
        }

        /// Until the only enemy has begun to fire at a player who flies straight on.
        fn until_it_fires(&mut self) {
            for _ in 0..60 * 120 {
                self.tick(default());
                if !self.shots().is_empty() {
                    return;
                }
            }
            panic!("no attack within a minute");
        }
    }

    #[test]
    fn nobody_fires_at_a_player_who_is_gone() {
        // Destroyed, or not even there any more.
        for despawned in [false, true] {
            let mut air = Air::over_the_sea(&[(START - Vec3::Z * 3500.0, 3.1)]);
            air.until_it_fires();
            let player = air.player;
            if despawned {
                air.world.despawn(player);
            } else {
                air.world.get_mut::<DamageState>(player).unwrap().destroy();
            }
            let before = air.shots();
            for _ in 0..20 * 120 {
                air.tick(default());
                assert!(!air.enemies()[0].0.attack.threat());
                let shots = air.shots();
                assert!(shots.iter().all(|shot| before.contains(shot)));
            }
            assert!(air.shots().is_empty(), "the last ones do not stay");
        }
    }

    #[test]
    fn enemies_never_hit_each_other() {
        // One right behind the other, and the player in front of both.
        let places = [
            (START + Vec3::Z * 600.0, 0.0),
            (START + Vec3::Z * 300.0, 0.0),
        ];
        let mut air = Air::over_the_sea(&places);
        let mut sticks = air.world.query::<(Entity, &Pilot, &mut Stick)>();
        let mut last = None;
        for (entity, pilot, mut stick) in sticks.iter_mut(&mut air.world) {
            if pilot.number == 0 {
                stick.0.fire = true;
                last = Some(entity);
            }
        }
        let mut weapons = Schedule::default();
        weapons.add_systems((cannon::fire, cannon::fly_shots).chain());
        for _ in 0..120 {
            let mut time = air.world.resource_mut::<Time>();
            time.advance_by(Duration::from_secs_f32(TICK));
            weapons.run(&mut air.world);
        }
        let player = air.player;
        let mut requests = air.world.resource_mut::<Messages<DamageRequest>>();
        let requests: Vec<_> = requests.drain().collect();
        assert!(requests.len() >= 2, "{requests:?}");
        for request in requests {
            assert_eq!(request.target, player, "through the friend, not into it");
            assert_eq!(Some(request.attacker), last);
            assert_eq!(request.team, Team::Enemy);
            assert_eq!(request.amount, Tuning::default().gun(AIRCRAFT).damage);
        }
    }

    /// One that comes from the front and attacks in its first approach.
    fn head_on() -> [(Vec3, f32); 1] {
        [(Vec3::new(START.x, 450.0, 700.0), 3.1)]
    }

    impl Fight {
        pub fn flying(&mut self) -> Vec<Entity> {
            let world = self.game.app.world_mut();
            let mut all = world.query_filtered::<Entity, With<Shot>>();
            all.iter(world).collect()
        }

        /// The warning in the instruments, if there is one.
        fn warning(&mut self) -> Option<String> {
            let world = self.game.app.world_mut();
            let mut line = world.query_filtered::<(&Text, &Visibility), With<AttackWarning>>();
            let (text, visibility) = line.single(world).unwrap();
            (*visibility != Visibility::Hidden).then(|| text.0.clone())
        }

        /// Whether the light at the nose of the only enemy is lit, and how large it is.
        fn light(&mut self) -> Option<f32> {
            let world = self.game.app.world_mut();
            world.run_system_once(effects::draw_aim_lights).unwrap();
            let mut light = world.query_filtered::<(&Transform, &Visibility), With<AimLight>>();
            let (place, visibility) = light.single(world).unwrap();
            (*visibility != Visibility::Hidden).then_some(place.scale.x)
        }

        fn until(&mut self, wanted: fn(Attack) -> bool) {
            for _ in 0..60 * 60 {
                if self.pilots().iter().any(|(pilot, ..)| wanted(pilot.attack)) {
                    return;
                }
                self.game.frames(1);
            }
            panic!("no attack within a minute");
        }
    }

    /// Enemies with six missiles for a clear picture, all like the two that they really have.
    fn well_armed() -> Tuning {
        let mut tuning = Tuning::default();
        tuning.combat.enemy_missiles = 6;
        let own = tuning.missile(AIRCRAFT).clone();
        for slot in tuning.profile(AIRCRAFT).slots.clone() {
            *tuning.profiles.missile_mut(slot.missile.unwrap()) = own.clone();
        }
        tuning
    }

    #[test]
    fn every_missile_is_announced_and_leaves_time_for_an_answer() {
        let few = Tuning::default();
        let many = well_armed();
        let fights = [
            (1, "straight", &few),
            (3, "weaving", &few),
            (1, "straight", &many),
            (1, "weaving", &many),
            (3, "straight", &many),
            (3, "hunting", &many),
            (3, "evading", &many),
        ];
        let seen: Vec<_> = std::thread::scope(|scope| {
            let threads = fights.map(|(count, name, tuning)| {
                scope.spawn(move || {
                    let how = format!("{count} against {name}");
                    let record = duel(tuning, count, hands(name), 2, 60);
                    let t = &tuning.enemy;
                    for launch in &record.launches {
                        assert!(launch.at > t.attack_grace + t.launch_warning - 0.015);
                        let mut attacks = record.attacks.iter().filter(|a| a.run == launch.run);
                        let attack = attacks
                            .find(|a| a.fires.is_some_and(|(at, _)| (at - launch.at).abs() < 0.02));
                        let attack = attack.unwrap_or_else(|| panic!("{how}: {launch:?}"));
                        let warning = launch.at - attack.from;
                        assert!(warning > t.launch_warning - 0.015, "{how}: {warning} s");
                        // Not from further away than the player could with the same missile.
                        let most = tuning.missile(AIRCRAFT).lock_range;
                        assert!(launch.distance < most, "{how}: {launch:?}");
                        let flight = launch.to - launch.at;
                        assert!(
                            !launch.hit || flight > 0.9 * t.launch_time,
                            "{how}: {flight}"
                        );
                    }
                    for run in 0..2 {
                        let launches = record.launches.iter().filter(|l| l.run == run);
                        let most = count * tuning.combat.enemy_missiles as usize;
                        assert!(launches.count() <= most, "{how}");
                    }
                    record
                        .launches
                        .iter()
                        .map(|launch| launch.hit)
                        .collect::<Vec<_>>()
                })
            });
            threads
                .into_iter()
                .flat_map(|t| t.join().unwrap())
                .collect()
        });
        let hits = seen.iter().filter(|hit| **hit).count();
        println!("{} launches, {hits} hit", seen.len());
        // Who flies straight on is hit, who turns away hard mostly is not.
        assert!(seen.len() >= 20 && hits > 0 && hits < seen.len());
    }

    #[test]
    fn nobody_is_warned_of_an_attack_after_the_end_of_the_flight() {
        let mut fight = scramble_armed(&[(Vec3::new(START.x, 450.0, -100.0), 3.1)]);
        fight.until(|attack| matches!(attack, Attack::Aim(_)));
        fight.game.frames(1);
        assert!(fight.warning().is_some());
        for _ in 0..2 {
            fight.game.tap(KeyCode::Backspace);
            fight.game.frames(1);
        }
        assert_eq!(fight.game.state(), GameState::Ejected);
        // The picture stands still in the middle of the attack.
        let (pilot, ..) = fight.pilots().pop().unwrap();
        assert!(matches!(pilot.attack, Attack::Aim(_)));
        assert_eq!(fight.warning(), None);
    }

    #[test]
    fn the_player_can_read_that_a_missile_comes_and_that_it_is_gone() {
        let far = [(Vec3::new(START.x, 450.0, -100.0), 3.1)];
        for answer in [false, true] {
            let mut fight = scramble_armed(&far);
            let mut words = Vec::new();
            let mut seconds = std::collections::BTreeMap::new();
            for _ in 0..14 * 60 {
                fight.game.frames(1);
                let chased = !fight.log().hits.is_empty();
                let warning = fight.warning();
                let word = warning.map(|line| line.split("  ").next().unwrap().to_string());
                *seconds.entry(word.clone()).or_insert(0.0) += 1.0 / 60.0;
                let flares = answer && word.as_deref() == Some("MISSILE");
                if words.last() != Some(&word) {
                    words.push(word);
                }
                if chased || words.len() == 4 {
                    break;
                }
                // A second later, as somebody would who has to read it first.
                if flares && seconds[&Some("MISSILE".to_string())] > 1.0 {
                    fight.game.tap(KeyCode::KeyM);
                }
            }
            let word = |word: &str| Some(word.to_string());
            let expected = [None, word("MISSILE LOCK"), word("MISSILE")];
            assert_eq!(words[..3], expected, "{answer}");
            let warned = seconds[&expected[1]];
            assert!((1.45..1.8).contains(&warned), "{warned} s");
            fight.game.fly(3.0);
            let health = if answer { 100.0 } else { 70.0 };
            assert_eq!(fight.health(fight.player), Some(health));
        }
    }

    #[test]
    fn everybody_can_see_and_read_who_attacks() {
        let mut fight = scramble(&head_on());
        let (mut seconds, mut sides) = (0.0, std::collections::BTreeSet::new());
        let mut light = 0.0;
        let mut attacks = 0;
        for _ in 0..70 * 60 {
            let shots = fight.flying();
            fight.game.frames(1);
            let (pilot, state, _) = fight.pilots().remove(0);
            let (warning, lit) = (fight.warning(), fight.light());
            let me = fight.game.flight();
            match pilot.attack {
                Attack::Rest(_) | Attack::Watch(_) => {
                    assert_eq!((warning, lit), (None, None));
                    seconds = 0.0;
                }
                Attack::Aim(_) => {
                    assert!(warning.unwrap().starts_with("ENEMY AIMING"));
                    assert!(lit.is_some());
                    if seconds == 0.0 {
                        light = lit.unwrap() / state.position.distance(me.position);
                    }
                    seconds += 1.0 / 60.0;
                }
                Attack::Fire(_) => {
                    let warning = warning.unwrap();
                    assert!(warning.starts_with("UNDER FIRE"));
                    let full = lit.unwrap() / state.position.distance(me.position);
                    assert!(full > 2.0 * light, "it has grown: {light} {full}");
                    let way = state.position - me.position;
                    if me.forward().dot(way) < -0.9 * way.length() {
                        assert!(warning.ends_with("BEHIND"), "{warning}");
                    } else if me.forward().dot(way) > 0.9 * way.length() {
                        assert!(warning.ends_with("AHEAD"), "{warning}");
                    }
                    sides.insert(warning);
                    if fight.flying().iter().any(|shot| !shots.contains(shot)) {
                        attacks += 1;
                        // It was on the screen for long enough.
                        assert!(seconds > Tuning::default().enemy.warning_time - 0.04);
                    }
                }
            }
        }
        assert!(attacks > 0 && !sides.is_empty(), "{sides:?}");
    }

    #[test]
    fn a_player_who_flies_on_is_shot_down_and_a_restart_begins_anew() {
        let mut fight = scramble(&three());
        // Better shots than usual, or it would take minutes.
        fight.tuning().enemy.aim_error = 0.0;
        let (start, entities) = (fight.pilots(), fight.game.entities());
        let enemies = fight.enemies();
        for _ in 0..180 {
            fight.game.fly(1.0);
            if fight.game.state() != GameState::Flying {
                break;
            }
        }
        assert_eq!(fight.game.state(), GameState::Crashed);
        assert_eq!(fight.game.screen(), Some("AIRCRAFT LOST".into()));
        assert_eq!(fight.enemies(), enemies, "nobody else was hurt");
        let step = Tuning::default().gun(AIRCRAFT).damage;
        let mut left = 100.0;
        for hit in &fight.log().hits {
            left = f32::max(left - step, 0.0);
            assert_eq!((hit.target, hit.team), (fight.player, Team::Player));
            assert_eq!(hit.health_left, left);
            assert!(enemies.contains(&hit.attacker));
        }
        assert_eq!(left, 0.0);
        assert_eq!(fight.log().crashes, 1);

        // Nobody fires at the wreck.
        for _ in 0..5 * 60 {
            fight.game.frames(1);
            assert!(fight.flying().is_empty());
            assert!(fight.warning().is_none());
        }
        // The next flight: healthy, and as long without an attack as the first.
        fight.game.tap(KeyCode::KeyR);
        assert_eq!(fight.pilots(), start);
        assert_eq!(fight.game.entities(), entities);
        assert_eq!(fight.health(fight.player), Some(100.0));
        for _ in 0..(Tuning::default().enemy.attack_grace * 60.0) as u32 - 1 {
            fight.game.frames(1);
            assert!(!fight.pilots().iter().any(|(p, ..)| p.attack.threat()));
        }
    }

    #[test]
    fn a_destroyed_enemy_and_a_restart_end_an_attack_at_once() {
        for restart in [false, true] {
            let mut fight = scramble(&head_on());
            fight.until(|attack| matches!(attack, Attack::Fire(_)));
            fight.game.frames(1);
            let before = fight.flying();
            assert!(!before.is_empty());
            if restart {
                fight.game.tap(KeyCode::KeyR);
                assert!(fight.flying().is_empty());
            } else {
                let enemy = fight.enemy();
                fight.request(fight.player, Team::Player, enemy, 500.0);
                fight.game.frames(1);
                assert!(fight.pilots().is_empty());
            }
            assert_eq!(fight.warning(), None);
            for _ in 0..3 * 60 {
                fight.game.frames(1);
                let shots = fight.flying();
                assert!(shots.iter().all(|shot| before.contains(shot)));
            }
            assert!(fight.flying().is_empty());
        }
    }

    #[test]
    fn a_pause_holds_an_attack() {
        let mut fight = scramble(&head_on());
        for wanted in [
            |attack| matches!(attack, Attack::Aim(_)),
            |attack| matches!(attack, Attack::Fire(_)),
        ] {
            fight.until(wanted);
            fight.game.frames(1);
            fight.game.tap(KeyCode::Escape);
            fight.game.frames(1);
            let (pilots, shots) = (fight.pilots(), fight.flying());
            fight.game.fly(4.0);
            assert_eq!((fight.pilots(), fight.flying()), (pilots.clone(), shots));
            fight.game.tap(KeyCode::Escape);
            fight.game.frames(2);
            assert_ne!(fight.pilots(), pilots);
        }
    }

    #[test]
    fn the_frame_rate_does_not_change_an_attack() {
        let result = |fps: f64| {
            let mut fight = scramble(&head_on());
            fight.tuning().enemy.aim_error = 0.0;
            fight.game.fps = fps;
            let mut seen = std::collections::HashSet::new();
            for _ in 0..(40.0 * fps) as u32 {
                fight.game.frames(1);
                seen.extend(fight.flying());
            }
            let health = fight.health(fight.player).unwrap();
            (seen.len(), health)
        };
        let expected = result(120.0);
        assert!(expected.0 >= 6 && expected.1 < 100.0, "{expected:?}");
        for fps in [30.0, 60.0, 240.0] {
            assert_eq!(result(fps), expected, "{fps} FPS");
        }
    }

    #[test]
    #[ignore = "prints how often enemies attack and hit, for tuning"]
    fn look_at_the_attacks() {
        const RUNS: u64 = 6;
        const SECONDS: u32 = 120;
        let measure = |count: usize, name: &str, hands: Hands| -> String {
            let record = duel(&Tuning::default(), count, hands, RUNS, SECONDS);
            let bursts = record.attacks.iter().filter_map(|a| a.fires);
            let mut distances: Vec<_> = bursts.map(|(_, distance)| distance).collect();
            distances.sort_by(f32::total_cmp);
            let of = |run: u64| record.hits.iter().filter(move |hit| hit.0 == run);
            // The thirteenth hit is the last one: 13 * 8 > 100.
            let down: Vec<_> = (0..RUNS).filter_map(|run| of(run).nth(12)).collect();
            let within =
                |run: u64, s: f32| of(run).filter(move |hit| (s..s + 5.0).contains(&hit.1));
            let worst = record.hits.iter().map(|&(run, s)| within(run, s).count());
            let minutes = (RUNS as u32 * SECONDS) as f32 / 60.0;
            let each = |count: usize| count as f32 / minutes;
            format!(
                "{count} {name:9} per minute {:.1} warnings {:.1} bursts {:.0} shots {:.1} hits; from {:.0} m; down {} of {RUNS} after {:.0} s; most in 5 s {}; in front {:.0} % in reach {:.0} %",
                each(record.attacks.len()),
                each(distances.len()),
                each(record.attacks.iter().map(|a| a.shots).sum()),
                each(record.hits.len()),
                distances.get(distances.len() / 2).unwrap_or(&0.0),
                down.len(),
                down.iter().map(|hit| hit.1).sum::<f32>() / down.len().max(1) as f32,
                8 * worst.max().unwrap_or(0),
                100.0 * record.ahead,
                100.0 * record.reach,
            )
        };
        std::thread::scope(|scope| {
            let measure = &measure;
            let threads: Vec<_> = [1, 2, 3]
                .into_iter()
                .flat_map(|count| HANDS.map(|(name, hands)| (count, name, hands)))
                .map(|(count, name, hands)| scope.spawn(move || measure(count, name, hands)))
                .collect();
            for thread in threads {
                println!("{}", thread.join().unwrap());
            }
        });
    }

    #[test]
    #[ignore = "prints how missiles of enemies are launched and dodged, for tuning"]
    fn look_at_the_missiles() {
        const RUNS: u64 = 8;
        let mut tuning = well_armed();
        if let Ok(changes) = std::env::var("MISSILES") {
            for change in changes.split(',') {
                let (name, value) = change.split_once('=').unwrap();
                let value: f32 = value.parse().unwrap();
                match name {
                    "speed" => tuning.enemy.launch_speed = value,
                    "turn" => tuning.enemy.launch_turn_rate = value,
                    "time" => tuning.enemy.launch_time = value,
                    "warning" => tuning.enemy.launch_warning = value,
                    _ => panic!("{name}"),
                }
            }
        }
        let measure = |count: usize, name: &str, hands: Hands| -> String {
            let record = duel(&tuning, count, hands, RUNS, 90);
            let sorted = |of: fn(&Launch) -> f32| {
                let ended = record.launches.iter().filter(|l| l.to < f32::MAX);
                let mut all: Vec<_> = ended.map(of).collect();
                all.sort_by(f32::total_cmp);
                match all.len() {
                    0 => "none".into(),
                    n => format!("{:.1} / {:.1} / {:.1}", all[0], all[n / 2], all[n - 1]),
                }
            };
            let hits: Vec<_> = record.launches.iter().filter(|l| l.hit).collect();
            let soonest = hits.iter().map(|l| l.to - l.at).fold(f32::MAX, f32::min);
            format!(
                "{count} {name:9} {:2} launches, {:2} hit, soonest after {soonest:.1} s; in the air {} s; from {} m",
                record.launches.len(),
                hits.len(),
                sorted(|l| l.to - l.at),
                sorted(|l| l.distance),
            )
        };
        std::thread::scope(|scope| {
            let measure = &measure;
            let threads: Vec<_> = [1, 3]
                .into_iter()
                .flat_map(|count| HANDS.map(|(name, hands)| (count, name, hands)))
                .map(|(count, name, hands)| scope.spawn(move || measure(count, name, hands)))
                .collect();
            for thread in threads {
                println!("{}", thread.join().unwrap());
            }
        });
    }
}
