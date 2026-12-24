//! Enemies that fly. An enemy is an aircraft like that of the player: the same `FlightState`, the same
//! `step`, the same limits and the same end at a mountain. Only the stick is moved by a `Pilot`.
//!
//! `think` looks at the last tick and writes the `Stick` of every enemy, `fly` then moves them all. Both
//! run in every tick between `flight::fly` and the weapons. A pilot only ever moves its stick. It does
//! not fire: that decision comes with package 04.6, see `Pilot::phase`.

use bevy::{prelude::*, world_serialization::WorldInstanceReady};

use crate::{
    aircraft::{self, Aircraft, Model, Pose},
    combat::{Health, Team, combatant},
    config::{EnemyTuning, FlightTuning, Tuning},
    flight::{self, FlightState, Player, Shown, wrap_angle},
    input::Controls,
    landmarks::Obstacle,
    terrain::Terrain,
};

/// What all enemies fly.
pub const AIRCRAFT: Aircraft = Aircraft::F16;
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
}

/// Decides where an enemy flies.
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
}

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

/// The first flies as high as the player, the second above and the third below.
fn level(number: u32) -> f32 {
    [0.0, 1.0, -1.0][number as usize % 3]
}

impl Pilot {
    pub fn new(number: u32) -> Self {
        Self {
            number,
            phase: Phase::Approach,
            time: 0.0,
            side: if number.is_multiple_of(2) { 1.0 } else { -1.0 },
            closest: f32::MAX,
            stuck: 0.0,
        }
    }

    pub fn number(&self) -> u32 {
        self.number
    }

    pub fn phase(&self) -> Phase {
        self.phase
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
        f: &FlightTuning,
        t: &EnemyTuning,
        dt: f32,
    ) -> Controls {
        let (slope, way_out) = rising_ground(me, t.clearance, ground);
        self.time += dt;
        self.change_phase(me, player, slope, t, dt);

        let (goal, speed) = self.goal(me, player, f, t);
        let way = goal - me.position;
        let mut turn = wrap_angle(way.x.atan2(-way.z) - me.heading) * 1.8;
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
            f.max_climb_angle
        } else {
            f.max_dive_angle
        };
        let lever = (speed - f.min_speed) / (f.max_speed - f.min_speed);
        Controls {
            turn,
            climb: (angle / steepest.to_radians()).clamp(-1.0, 1.0),
            throttle: ((lever.clamp(0.0, 1.0) - me.throttle) * 8.0).clamp(-1.0, 1.0),
            afterburner: speed > f.max_speed,
            ..default()
        }
    }

    fn change_phase(
        &mut self,
        me: &FlightState,
        player: Option<Contact>,
        slope: f32,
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
        // Everyone has a rhythm of its own, so that several do not move as one.
        let rhythm = 0.85 + 0.15 * (self.number % 3) as f32;
        match self.phase {
            Phase::Approach => {
                if distance < self.closest - 20.0 {
                    self.closest = distance;
                    self.stuck = 0.0;
                } else {
                    self.stuck += dt;
                }
                if distance < t.engage_range {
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
                if self.time > t.reposition_time * rhythm {
                    self.side = -self.side;
                    self.enter(Phase::Approach);
                }
            }
            Phase::Recover => {}
        }
    }

    /// The point it flies to, and how fast.
    fn goal(
        &self,
        me: &FlightState,
        player: Option<Contact>,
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
            Phase::Approach | Phase::Recover => {
                let hurry = way.length() > 1.5 * t.engage_range;
                let speed = if hurry {
                    f.afterburner_speed
                } else {
                    f.max_speed
                };
                (
                    player.position + lead + across * t.passing * 2.0 + level,
                    speed,
                )
            }
            Phase::Engage => {
                let swing = (self.time * 1.3).sin() * 0.1 * way.length();
                let place = player.position + lead + across * (t.passing + swing) + level;
                // From behind it has to be faster than the player to come past at all.
                let speed = if me.forward().dot(player.velocity) > 0.0 {
                    player.velocity.length() + t.overtaking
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

/// How steeply it has to climb to pass `clearance` metres above everything ahead, in radians, and to
/// which side the ground is lower. Looks in several directions, because it may turn.
fn rising_ground(me: &FlightState, clearance: f32, ground: impl Fn(Vec3) -> f32) -> (f32, f32) {
    let steepest = |offset: f32, reach: f32| {
        let (sin, cos) = (me.heading + offset).sin_cos();
        (0..=14).fold(f32::MIN, |angle, i| {
            let run = reach * i as f32 / 14.0;
            let below = me.position + Vec3::new(sin, 0.0, -cos) * run;
            angle.max((ground(below) + clearance - me.position.y).atan2(run.max(60.0)))
        })
    };
    // About five seconds ahead, less to the sides.
    let reach = 5.0 * me.speed;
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
                Pilot::new(number as u32),
                Stick::default(),
                Shown::new(&state),
                Pose::neutral(AIRCRAFT, state.speed),
                Transform::from_translation(position).with_rotation(state.rotation(f)),
                state,
                combatant(Team::Enemy, &tuning.combat),
                Visibility::default(),
            ))
            .with_children(|jet| {
                jet.spawn((Model, WorldAssetRoot(model.clone())))
                    .observe(aircraft::rig)
                    .observe(paint);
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
    player: Option<Single<(&FlightState, &Health), With<Player>>>,
    mut enemies: Query<(&FlightState, &mut Pilot, &mut Stick), Without<Player>>,
) {
    let contact = |number, flight: &FlightState| Contact {
        number,
        position: flight.position,
        velocity: flight.velocity(),
    };
    let player = player
        .filter(|player| player.1.alive())
        .map(|player| contact(None, player.0));
    let all: Vec<_> = enemies
        .iter()
        .map(|(flight, pilot, _)| contact(Some(pilot.number), flight))
        .collect();
    let ground = |p: Vec3| terrain.height(p.x, p.z).max(0.0);
    for (flight, mut pilot, mut stick) in &mut enemies {
        let mut others = all.clone();
        others.retain(|other| other.number != Some(pilot.number));
        let (f, t) = (&tuning.enemy_flight, &tuning.enemy);
        stick.0 = pilot.decide(flight, player, &others, ground, f, t, time.delta_secs());
    }
}

/// The same step, map limit and collision as for the player. Whoever flies into something is gone.
pub fn fly(
    mut commands: Commands,
    time: Res<Time>,
    tuning: Res<Tuning>,
    terrain: Res<Terrain>,
    obstacles: Query<(&GlobalTransform, &Obstacle)>,
    mut enemies: Query<(Entity, &Stick, &mut FlightState), With<Pilot>>,
) {
    let f = &tuning.enemy_flight;
    for (entity, stick, mut state) in &mut enemies {
        let mut input = stick.0;
        flight::keep_in_area(&mut state, &mut input, f.play_radius);
        let from = state.position;
        state.step(input, f, time.delta_secs());
        if flight::collision(from, state.position, f, &terrain, &obstacles).is_some() {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::{
        GameState,
        combat::{TestTargets, tests::Fight},
        config,
        flight::max_turn_rate,
    };

    const TICK: f32 = 1.0 / 120.0;
    /// Over the sea in front of the fjord, where a flight begins.
    const START: Vec3 = Vec3::new(-1385.0, 400.0, 5700.0);

    /// The player and enemies in the air, without the rest of the game. After every tick it is checked
    /// that no enemy did what its aircraft cannot do.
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
            world.insert_resource(Tuning::built_in(Aircraft::F14));
            let mut ticks = Schedule::default();
            ticks.add_systems((think, fly).chain());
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
            let mut before = self.world.query_filtered::<Entity, With<FlightState>>();
            for entity in before.iter(&self.world).collect::<Vec<_>>() {
                self.world.despawn(entity);
            }
            let tuning = self.world.resource::<Tuning>().clone();
            let state = FlightState::at(player, 0.0, 200.0, &tuning.flight);
            let combat = combatant(Team::Player, &tuning.combat);
            self.player = self.world.spawn((Player, state, combat)).id();
            for (number, &(position, heading)) in places.iter().enumerate() {
                self.world.spawn((
                    Pilot::new(number as u32),
                    Stick::default(),
                    FlightState::at(position, heading, 200.0, &tuning.enemy_flight),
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
        assert!(widest > 60.0, "{widest} m to both sides");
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
            let (f, t) = (&tuning.enemy_flight, &tuning.enemy);
            pilot.decide(me, player, &[], ground, f, t, TICK);
        }
    }

    #[test]
    fn it_gives_up_what_leads_nowhere() {
        let t = Tuning::default().enemy;
        let f = Tuning::default().enemy_flight;
        let me = FlightState::at(START, 0.0, 200.0, &f);
        // Always three kilometres away.
        let far = Some(START + Vec3::X * 3000.0);
        let mut pilot = Pilot::new(0);
        sit(&mut pilot, &me, far, 0.0, t.patience);
        assert_eq!(pilot.phase(), Phase::Approach);
        sit(&mut pilot, &me, far, 0.0, SHORTEST + 0.1);
        assert_eq!(pilot.phase(), Phase::Reposition);
        // And it does not stay with that either.
        sit(&mut pilot, &me, far, 0.0, t.reposition_time);
        assert_eq!(pilot.phase(), Phase::Approach);

        // Never past the player.
        let near = Some(START - Vec3::Z * 500.0);
        let mut pilot = Pilot::new(0);
        sit(&mut pilot, &me, near, 0.0, SHORTEST + 0.1);
        assert_eq!(pilot.phase(), Phase::Engage);
        sit(&mut pilot, &me, near, 0.0, t.engage_time);
        assert_eq!(pilot.phase(), Phase::Reposition);

        // The player is behind it now: at once, and not only when the time is over.
        let behind = Some(START + Vec3::Z * 500.0);
        let mut pilot = Pilot::new(0);
        sit(&mut pilot, &me, behind, 0.0, 2.0 * SHORTEST + 0.1);
        assert_eq!(pilot.phase(), Phase::Reposition);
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
        let f = Tuning::default().enemy_flight;
        let me = FlightState::at(START, 0.0, 200.0, &f);
        let near = Some(START - Vec3::Z * 500.0);
        let mut pilot = Pilot::new(0);
        // In the very first tick, not only after the shortest time of a phase.
        sit(&mut pilot, &me, near, 1200.0, TICK);
        assert_eq!(pilot.phase(), Phase::Recover);
        sit(&mut pilot, &me, near, 1200.0, 20.0);
        assert_eq!(pilot.phase(), Phase::Recover, "as long as it is there");
        sit(&mut pilot, &me, near, 0.0, TICK);
        assert_eq!(pilot.phase(), Phase::Approach, "over, and long enough");

        // A cliff on the right: away from it, and up.
        let cliff = |p: Vec3| if p.x > START.x + 100.0 { 900.0 } else { 0.0 };
        let t = Tuning::default().enemy;
        let mut pilot = Pilot::new(0);
        let stick = pilot.decide(&me, None, &[], cliff, &f, &t, TICK);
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
                air.world.get_mut::<Health>(air.player).unwrap().destroy();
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

    /// The whole game with these enemies in the air, just restarted.
    fn scramble(places: &[(Vec3, f32)]) -> Fight {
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
        fn pilots(&mut self) -> Vec<(Pilot, FlightState, Transform)> {
            let world = self.game.app.world_mut();
            let mut all = world.query::<(&Pilot, &FlightState, &Transform)>();
            let all = all.iter(world);
            let mut all: Vec<_> = all.map(|(p, s, t)| (p.clone(), s.clone(), *t)).collect();
            all.sort_by_key(|(pilot, ..)| pilot.number);
            all
        }

        /// Steers towards this enemy with the keys for one frame, like a person.
        fn chase(&mut self, enemy: Entity) {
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
        type Hands = fn(f32, &FlightState, Option<Vec3>) -> Controls;
        let hands: [(&str, Hands); 5] = [
            ("hunting", |_, me, target| {
                let way = target.unwrap_or(START) - me.position;
                let off = wrap_angle(way.x.atan2(-way.z) - me.heading);
                let up = way.y.atan2(way.xz().length().max(200.0));
                Controls {
                    turn: (off * 2.0).clamp(-1.0, 1.0),
                    climb: (up * 1.5).clamp(-1.0, 1.0),
                    // Slower in a hard turn, as a person would.
                    throttle: if off.abs() > 0.6 && me.speed > 170.0 {
                        -1.0
                    } else {
                        1.0
                    },
                    ..default()
                }
            }),
            ("straight", |_, _, _| default()),
            ("weaving", |s, _, _| Controls {
                turn: (s * 0.5).sin(),
                climb: 0.4 * (s * 0.23).sin(),
                ..default()
            }),
            ("circling", |_, _, _| Controls {
                turn: 0.6,
                ..default()
            }),
            ("fast", |s, _, _| Controls {
                turn: 0.5 * (s * 0.2).sin(),
                afterburner: true,
                ..default()
            }),
        ];
        for count in [1, 3] {
            for (name, hands) in hands {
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
                    air.tick(hands(tick as f32 * TICK, &me, target));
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
}
