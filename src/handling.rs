//! What a damaged aircraft can still do, the same for the player and for enemies. A game rule with made-up
//! values, no model of real failures.
//!
//! `Handling` holds a few shares, all of them 1 for an aircraft as new. They are worked out again in every tick
//! from the `DamageState` and are stored nowhere, so nothing can add up and a restart leaves nothing behind.
//! `FlightState::step` multiplies them where it uses the approved flight values, which never change.
//! What the avionics and the weapons still do is asked where it matters: `DamageState::output`.
//!
//! `watch` lets leaking fuel run out and tells once when the state of the whole aircraft is another one.

use bevy::prelude::*;

use crate::{
    combat::Team,
    config::{CombatTuning, FlightTuning, Tuning},
    damage::{Condition, DamageState, Part, Side},
    missile::Rack,
};

/// More than this share of the thrust is never lost to missiles.
const MOST_DRAG: f32 = 0.5;

/// Shares of the flight values that are left, each from 0 to 1.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Handling {
    /// Of the way from the lowest speed to the one that throttle and afterburner ask for, and of the
    /// acceleration. 0 without a working engine: no afterburner, and it slows down to the lowest speed.
    pub thrust: f32,
    /// Of the turn at full stick, to each side.
    pub left: f32,
    pub right: f32,
    /// Of the speed with which it follows the stick.
    pub response: f32,
    /// Of the steepest climb.
    pub climb: f32,
}

impl Default for Handling {
    fn default() -> Self {
        Self {
            thrust: 1.0,
            left: 1.0,
            right: 1.0,
            response: 1.0,
            climb: 1.0,
        }
    }
}

impl Handling {
    pub fn of(damage: &DamageState, rack: &Rack, t: &CombatTuning) -> Self {
        // Written this way round, so that nothing lost is exactly 1.
        let at_least = |least: f32, output: f32| 1.0 - (1.0 - least) * (1.0 - output);
        let control = |part| at_least(t.least_control, damage.output(part, t));
        let surfaces = control(Part::ControlSurfaces);
        let power = damage.power(t);
        // Slow aircraft turn tightest. Without this, one that has lost its engine would be the hardest to hit.
        let turn = surfaces.min(at_least(t.least_control, power));
        let drag = (rack.left() as f32 * t.missile_drag).min(MOST_DRAG);
        Self {
            thrust: power * (1.0 - drag),
            // Only the worst of them counts, so `least_control` is always left.
            left: turn.min(control(Part::Wing(Side::Left))),
            right: turn.min(control(Part::Wing(Side::Right))),
            response: surfaces,
            climb: at_least(t.least_climb, power),
        }
    }

    /// Of the turn to the side of this stick.
    pub fn turn(&self, stick: f32) -> f32 {
        if stick < 0.0 { self.left } else { self.right }
    }
}

impl FlightTuning {
    /// The same values for an aircraft in this state.
    pub fn with(&self, handling: Handling) -> Self {
        Self {
            handling,
            ..self.clone()
        }
    }
}

/// How the whole aircraft is. Later packages show it and offer a way out.
#[derive(Component, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Status {
    #[default]
    Normal,
    /// Something is critical or has failed.
    Severe,
    /// No engine works any more, or there is no fuel left. It can still be flown, slowly.
    Emergency,
}

impl Status {
    fn of(damage: &DamageState, t: &CombatTuning) -> Self {
        let bad = |(_, left)| Condition::of(left, t) >= Condition::Critical;
        if damage.power(t) <= 0.0 {
            Self::Emergency
        } else if damage.parts().any(bad) {
            Self::Severe
        } else {
            Self::Normal
        }
    }
}

/// The whole aircraft is in another state. Once per change, and like `ConditionChanged` never for an aircraft
/// that is lost.
#[derive(Message, Clone, Copy, PartialEq, Debug)]
pub struct StatusChanged {
    pub target: Entity,
    /// Side of the target.
    pub team: Team,
    pub from: Status,
    pub to: Status,
}

/// Once per tick, when all damage of this tick is done.
pub fn watch(
    time: Res<Time>,
    tuning: Res<Tuning>,
    mut aircraft: Query<(Entity, &Team, &mut DamageState, &mut Status)>,
    mut news: MessageWriter<StatusChanged>,
) {
    let t = &tuning.combat;
    for (target, &team, mut damage, mut status) in &mut aircraft {
        if !damage.alive() {
            continue;
        }
        if damage.leaks(t) {
            damage.leak(time.delta_secs());
        }
        let (from, to) = (*status, Status::of(&damage, t));
        if from != to {
            *status = to;
            news.write(StatusChanged {
                target,
                team,
                from,
                to,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::*;
    use crate::{
        GameState, Random,
        aircraft::Aircraft,
        cannon::Shot,
        combat::tests::{Fight, PLACE},
        damage::Spot,
        enemy::{Attack, Weapon, tests::scramble_armed},
        flight::FlightState,
        hud::{Line, Readout},
        input::Controls,
        target::{Lock, tests::range},
    };
    use KeyCode::*;
    use Part::*;

    const TICK: f32 = 1.0 / 120.0;
    const LEFT: Part = Wing(Side::Left);
    const RIGHT: Part = Wing(Side::Right);
    /// What is left of a part in this condition.
    const DAMAGED: f32 = 0.5;
    const CRITICAL: f32 = 0.25;
    const FAILED: f32 = 0.0;

    /// One aircraft and its values, high above everything, without the rest of the game.
    struct Jet {
        tuning: Tuning,
        damage: DamageState,
        rack: Rack,
        state: FlightState,
    }

    impl Jet {
        fn new(aircraft: Aircraft) -> Self {
            let tuning = Tuning::built_in(aircraft);
            let profile = tuning.profile(aircraft);
            let speed = tuning.flight.start_speed;
            Self {
                damage: DamageState::new(profile.engine_count, 100.0),
                rack: Rack::new(&profile.slots, u32::MAX),
                state: FlightState::at(Vec3::Y * 1000.0, 0.0, speed, &tuning.flight),
                tuning,
            }
        }

        /// Leaves this much of a part.
        fn wear(&mut self, part: Part, left: f32) {
            let lost = (self.damage.integrity(part).unwrap() - left) * 100.0;
            self.damage.take(Spot::Only(part), |p| p, lost, 1.0);
        }

        fn worn(aircraft: Aircraft, parts: &[(Part, f32)]) -> Self {
            let mut jet = Self::new(aircraft);
            for &(part, left) in parts {
                jet.wear(part, left);
            }
            jet
        }

        fn handling(&self) -> Handling {
            Handling::of(&self.damage, &self.rack, &self.tuning.combat)
        }

        fn status(&self) -> Status {
            Status::of(&self.damage, &self.tuning.combat)
        }

        /// As `flight::fly` does it: worked out again in every tick.
        fn tick(&mut self, stick: Controls) {
            let t = self.tuning.flight.with(self.handling());
            self.state.step(stick, &t, TICK);
        }

        fn fly(&mut self, stick: Controls, seconds: f32) {
            for _ in 0..(seconds / TICK).round() as u32 {
                self.tick(stick);
            }
        }
    }

    fn stick(turn: f32, climb: f32, throttle: f32, afterburner: bool) -> Controls {
        Controls {
            turn,
            climb,
            throttle,
            afterburner,
            ..default()
        }
    }

    #[derive(Resource, Default)]
    struct News(Vec<StatusChanged>);

    fn record(fight: &mut Fight) {
        fight.game.app.init_resource::<News>().add_systems(
            Update,
            |mut news: MessageReader<StatusChanged>, mut all: ResMut<News>| {
                all.0.extend(news.read());
            },
        );
    }

    impl Fight {
        /// What has changed since the last call.
        fn news(&mut self) -> Vec<(Entity, Status, Status)> {
            let mut all = self.game.app.world_mut().resource_mut::<News>();
            let all = std::mem::take(&mut all.0).into_iter();
            all.map(|news| (news.target, news.from, news.to)).collect()
        }

        fn shots_flying(&mut self) -> usize {
            let world = self.game.app.world_mut();
            world.query::<&Shot>().iter(world).count()
        }

        fn carried(&self) -> Rack {
            let rack = self.game.app.world().get::<Rack>(self.player);
            rack.unwrap().clone()
        }

        /// The most urgent warning after this frame.
        fn first_warning(&mut self) -> String {
            self.game.frames(1);
            let first = self.game.lines(|line| *line == Line::Alert(0));
            first.concat()
        }
    }

    #[test]
    fn an_aircraft_as_new_flies_exactly_as_approved() {
        for aircraft in Aircraft::ALL {
            let mut jet = Jet::new(aircraft);
            assert_eq!(jet.handling(), Handling::default());
            assert_eq!(jet.tuning.flight.handling, Handling::default());
            let mut plain = jet.state.clone();
            let mut random = Random::new(3);
            for _ in 0..200 {
                let mut any = || random.range(-1.0..1.0);
                let stick = stick(any(), any(), any(), any() > 0.0);
                for _ in 0..30 {
                    jet.tick(stick);
                    plain.step(stick, &jet.tuning.flight, TICK);
                }
                assert_eq!(jet.state, plain);
            }
        }
    }

    #[test]
    fn engines_decide_how_fast_it_is() {
        let engines = [Engine(0), Engine(1)];
        for (aircraft, left, military, burner, status) in [
            (
                Aircraft::F14,
                [1.0, 1.0].as_slice(),
                285.0,
                470.0,
                Status::Normal,
            ),
            (Aircraft::F14, &[DAMAGED, 1.0], 267.0, 449.7, Status::Normal),
            (
                Aircraft::F14,
                &[1.0, CRITICAL],
                240.0,
                412.5,
                Status::Severe,
            ),
            (Aircraft::F14, &[FAILED, 1.0], 195.0, 332.5, Status::Severe),
            (
                Aircraft::F14,
                &[FAILED, FAILED],
                105.0,
                105.0,
                Status::Emergency,
            ),
            (Aircraft::F16, &[1.0], 285.0, 410.0, Status::Normal),
            (Aircraft::F16, &[DAMAGED], 251.0, 378.2, Status::Normal),
            (Aircraft::F16, &[CRITICAL], 200.0, 305.0, Status::Severe),
            (Aircraft::F16, &[FAILED], 115.0, 115.0, Status::Emergency),
        ] {
            let parts: Vec<_> = engines.into_iter().zip(left.iter().copied()).collect();
            for (afterburner, expected) in [(false, military), (true, burner)] {
                let mut jet = Jet::worn(aircraft, &parts);
                jet.fly(stick(0.0, 0.0, 1.0, afterburner), 60.0);
                let speed = jet.state.speed;
                assert!(
                    (speed - expected).abs() < 1.0,
                    "{aircraft:?} {left:?} {afterburner}: {speed}"
                );
                assert_eq!(jet.status(), status, "{aircraft:?} {left:?}");
                // No flame without an engine.
                let lit = afterburner && status != Status::Emergency;
                assert_eq!(jet.state.afterburner > 0.5, lit);
            }
        }
    }

    #[test]
    fn wings_and_controls_weaken_turns_but_never_stop_them() {
        // Degrees turned to the left and to the right in two seconds at the same speed.
        let turned = |aircraft, parts: &[(Part, f32)]| {
            [-1.0, 1.0].map(|side| {
                let mut jet = Jet::worn(aircraft, parts);
                jet.fly(stick(side, 0.0, 0.0, false), 2.0);
                (jet.state.heading.to_degrees() * side, jet.state.turn.abs())
            })
        };
        for aircraft in Aircraft::ALL {
            let [(left, full), (right, _)] = turned(aircraft, &[]);
            assert!((left - right).abs() < 0.1 && (full - 1.0).abs() < 0.01);
            // A wing only weakens the turn to its own side.
            for (wing, hurt, whole) in [(LEFT, 0, 1), (RIGHT, 1, 0)] {
                let mut last = left;
                for (rest, share) in [(DAMAGED, 0.9), (CRITICAL, 0.75), (FAILED, 0.5)] {
                    let now = turned(aircraft, &[(wing, rest)]);
                    assert!((now[whole].0 - left).abs() < 0.1, "{wing}");
                    assert!((now[hurt].1 - share).abs() < 0.01, "{wing} {rest}");
                    assert!(now[hurt].0 < last - 3.0, "{wing} {rest}: {now:?}");
                    last = now[hurt].0;
                }
            }
            // The controls weaken both sides, and it follows the stick later.
            let both = turned(aircraft, &[(ControlSurfaces, FAILED)]);
            let wing = turned(aircraft, &[(LEFT, FAILED)]);
            assert!(both[0].0 < wing[0].0 - 1.0 && both[1].0 < wing[0].0 - 1.0);
            let climbed = |parts: &[(Part, f32)]| {
                let mut jet = Jet::worn(aircraft, parts);
                jet.fly(stick(0.0, 1.0, 0.0, false), 0.5);
                jet.state.climb
            };
            let (new, worn) = (climbed(&[]), climbed(&[(ControlSurfaces, FAILED)]));
            assert!(
                (0.2 * new..0.7 * new).contains(&worn),
                "{worn} instead of {new}"
            );
            // Everything at once is not worse than the worst of it.
            let all = [
                (LEFT, FAILED),
                (RIGHT, FAILED),
                (ControlSurfaces, FAILED),
                (Engine(0), FAILED),
            ];
            for (_, share) in turned(aircraft, &all) {
                assert!((share - 0.5).abs() < 0.03, "{share}");
            }
        }
    }

    #[test]
    fn without_an_engine_it_hardly_climbs_and_stays_level() {
        for (aircraft, parts) in [
            (
                Aircraft::F14,
                [(Engine(0), FAILED), (Engine(1), FAILED)].as_slice(),
            ),
            (Aircraft::F16, &[(Engine(0), FAILED)]),
        ] {
            let mut jet = Jet::worn(aircraft, parts);
            let slowest = jet.tuning.flight.min_speed;
            jet.fly(default(), 20.0);
            assert!((jet.state.speed - slowest).abs() < 0.1);
            assert!((jet.state.position.y - 1000.0).abs() < 0.1, "level");
            jet.fly(stick(0.0, 1.0, 1.0, true), 60.0);
            let gained = jet.state.position.y - 1000.0;
            assert!((100.0..400.0).contains(&gained), "{gained} m in a minute");
        }
    }

    #[test]
    fn without_an_engine_no_loop_begins_however_fast_it_still_is() {
        for aircraft in Aircraft::ALL {
            for (failed, looped) in [(false, true), (true, false)] {
                let mut fight = Fight::new();
                fight.game.app.insert_resource(aircraft);
                *fight.tuning() = Tuning::built_in(aircraft);
                fight.game.tap(KeyR);
                fight.game.release(&[KeyR]);
                fight.game.place(PLACE, PI, 380.0);
                for engine in 0..fight.damage(fight.player).engines() {
                    let lost = if failed { 100.0 } else { 0.0 };
                    fight.strike(fight.player, Engine(engine), lost);
                }
                fight.tick();
                fight.game.hold(&[KeyS]);
                let mut looping = false;
                for _ in 0..180 {
                    fight.game.frames(1);
                    looping |= fight.game.flight().looping();
                }
                assert_eq!(looping, looped, "{aircraft:?}, failed: {failed}");
            }
        }
    }

    #[test]
    fn nothing_jumps_when_something_breaks() {
        let everything = [
            Engine(0),
            Engine(1),
            LEFT,
            RIGHT,
            ControlSurfaces,
            FuelSystem,
        ];
        for aircraft in Aircraft::ALL {
            // In a climbing turn at full speed, and in a climb just below the ceiling.
            for (altitude, turn) in [(1000.0, 1.0), (3150.0, 0.0), (3199.0, -1.0)] {
                let mut jet = Jet::new(aircraft);
                let f = jet.tuning.flight.clone();
                jet.state = FlightState::at(Vec3::Y * altitude, 0.0, f.afterburner_speed - 1.0, &f);
                let input = stick(turn, 1.0, 1.0, true);
                jet.fly(input, 0.7);
                for part in everything {
                    if jet.damage.integrity(part).is_some() {
                        jet.wear(part, FAILED);
                    }
                }
                for tick in 0..600 {
                    let was = jet.state.clone();
                    jet.tick(input);
                    let now = &jet.state;
                    let braking = f.deceleration + f.turn_drag + 10.0;
                    assert!((now.speed - was.speed).abs() < 1.01 * braking * TICK);
                    assert!((now.turn - was.turn).abs() < 0.06, "{tick}");
                    assert!((now.climb - was.climb).abs() < 0.03, "{tick}");
                    let way = now.position.distance(was.position);
                    assert!((way - now.speed * TICK).abs() < 1e-2);
                }
            }
        }
    }

    #[test]
    fn whatever_breaks_the_flight_stays_sound_and_can_be_steered() {
        let mut random = Random::new(45);
        for round in 0..80 {
            let aircraft = Aircraft::ALL[round % 2];
            let mut jet = Jet::new(aircraft);
            let f = jet.tuning.flight.clone();
            for _ in 0..12 {
                // Something breaks a little more, then it is flown around for a while.
                let parts: Vec<_> = jet.damage.parts().skip(1).collect();
                let (part, left) = parts[random.range(0.0..parts.len() as f32) as usize];
                jet.wear(part, left * random.unit());
                let h = jet.handling();
                for share in [h.thrust, h.climb] {
                    assert!((0.0..=1.0).contains(&share), "{h:?}");
                }
                for share in [h.left, h.right, h.response] {
                    assert!((0.5..=1.0).contains(&share), "{h:?}");
                }
                let mut any = || random.range(-1.0..1.0);
                let stick = Controls {
                    roll: any() > 0.8,
                    ..stick(any(), any(), any(), any() > 0.0)
                };
                for _ in 0..240 {
                    jet.tick(stick);
                    let s = &jet.state;
                    assert!(s.position.is_finite() && s.heading.is_finite());
                    assert!((f.min_speed..=f.afterburner_speed).contains(&s.speed));
                    assert!(s.position.y <= f.ceiling && s.turn.abs() <= 1.001);
                    assert!(s.climb.abs() <= f.max_climb_angle.to_radians() + 1e-3);
                }
            }
            // Nothing is left of it when the stick is let go.
            jet.fly(default(), 8.0);
            let s = &jet.state;
            assert!(s.turn.abs() < 1e-2 && s.climb.abs() < 1e-2, "{s:?}");
        }
    }

    #[test]
    fn nothing_adds_up_however_long_it_flies() {
        let mut jet = Jet::worn(
            Aircraft::F14,
            &[
                (Engine(0), FAILED),
                (LEFT, CRITICAL),
                (ControlSurfaces, DAMAGED),
            ],
        );
        let (first, new) = (jet.handling(), jet.tuning.flight.clone());
        jet.fly(stick(1.0, 0.0, 1.0, true), 5.0);
        let turning = jet.state.clone();
        jet.fly(stick(1.0, 0.0, 1.0, true), 300.0);
        assert_eq!(jet.handling(), first);
        assert_eq!(format!("{new:?}"), format!("{:?}", jet.tuning.flight));
        assert!((jet.state.speed - turning.speed).abs() < 15.0);
        assert!((jet.state.turn - turning.turn).abs() < 1e-3);
        // As new again, it flies the same way as one that was never hit.
        jet.damage = Jet::new(Aircraft::F14).damage;
        let start = FlightState::start(&new);
        jet.state = start.clone();
        jet.fly(stick(0.7, 0.3, 1.0, false), 5.0);
        let mut other = Jet::new(Aircraft::F14);
        other.state = start;
        other.fly(stick(0.7, 0.3, 1.0, false), 5.0);
        assert_eq!(jet.state, other.state);
    }

    #[test]
    fn missiles_only_slow_it_down_if_the_file_says_so() {
        let mut jet = Jet::new(Aircraft::F14);
        assert_eq!(jet.handling().thrust, 1.0, "approved without");
        jet.tuning.combat.missile_drag = 0.02;
        assert!((jet.handling().thrust - 0.86).abs() < 1e-6, "seven of them");
        // Together with damage, and still an engine that works.
        jet.wear(Engine(0), FAILED);
        assert!((jet.handling().thrust - 0.43).abs() < 1e-6);
        assert_eq!(jet.status(), Status::Severe);
        // Never more than half.
        jet.tuning.combat.missile_drag = 0.1;
        assert!((jet.handling().thrust - 0.25).abs() < 1e-6);
        jet.rack = Rack::new(&[], 0);
        assert_eq!(jet.handling().thrust, 0.5);
    }

    #[test]
    fn a_restart_brings_back_the_approved_flight() {
        let mut fight = Fight::new();
        let fly = |fight: &mut Fight| {
            fight.game.tap(KeyR);
            fight.game.hold(&[KeyD, KeyE]);
            fight.game.fly(4.0);
            fight.game.release(&[KeyD, KeyE]);
            fight.game.fly(1.0);
            fight.game.flight()
        };
        let new = fly(&mut fight);
        for round in 0..4 {
            let player = fight.player;
            for (part, _) in fight.damage(player).parts().skip(1).collect::<Vec<_>>() {
                fight.strike(player, part, 100.0);
            }
            fight.game.fly(5.0);
            assert!(fight.game.flight().speed < 115.0, "{round}");
            match round {
                1 => fight.game.crash(),
                2 => fight.game.tap(Escape),
                _ => {}
            }
            fight
                .game
                .release(&[KeyW, KeyA, KeyCode::ShiftLeft, Escape]);
            fight.game.frames(2);
            assert_eq!(fly(&mut fight), new, "{round}");
        }
    }

    #[test]
    fn the_frame_rate_does_not_change_a_damaged_flight() {
        let mut flights = Vec::new();
        for fps in [240.0, 144.0, 60.0, 30.0, 8.0] {
            let mut fight = Fight::new();
            record(&mut fight);
            fight.game.fps = fps;
            fight.tuning().combat.leak_time = 3.0;
            let player = fight.player;
            for part in [Engine(0), LEFT, FuelSystem] {
                fight.strike(player, part, 80.0);
            }
            fight.game.hold(&[KeyA, KeyE, ShiftLeft]);
            fight.game.fly(6.0);
            let news = fight.news();
            assert_eq!(
                news,
                [
                    (player, Status::Normal, Status::Severe),
                    (player, Status::Severe, Status::Emergency)
                ],
                "{fps}"
            );
            flights.push(fight.game.flight());
        }
        for flight in &flights {
            // A frame more or less of it, at 8 per second.
            assert!((flight.speed - flights[0].speed).abs() < 6.0);
            assert!(flight.position.distance(flights[0].position) < 40.0);
        }
    }

    #[test]
    fn the_status_changes_once_and_ends_with_the_aircraft() {
        let mut fight = Fight::new();
        record(&mut fight);
        let (player, enemy) = (fight.player, fight.enemy());
        let mut hit = |target, part, amount| {
            fight.strike(target, part, amount);
            fight.game.fly(0.2);
            fight.news()
        };
        use Status::*;
        // The F-14 has two engines ...
        assert_eq!(hit(player, Engine(0), 40.0), []);
        assert_eq!(hit(player, Engine(0), 60.0), [(player, Normal, Severe)]);
        assert_eq!(hit(player, LEFT, 100.0), []);
        assert_eq!(hit(player, Engine(1), 100.0), [(player, Severe, Emergency)]);
        assert_eq!(hit(player, Avionics, 100.0), []);
        // ... and the F-16 one.
        assert_eq!(hit(enemy, Engine(0), 100.0), [(enemy, Normal, Emergency)]);
        // Its end is another message.
        assert_eq!(hit(enemy, Hull, 100.0), []);
        assert_eq!(hit(player, Hull, 100.0), []);
        assert_eq!(fight.log().crashes, 1);
        fight.game.fly(0.5);
        fight.game.tap(KeyR);
        fight.game.fly(0.5);
        assert_eq!(fight.news(), [], "a restart is no news");
        let status = |fight: &Fight, of| *fight.game.app.world().get::<Status>(of).unwrap();
        assert_eq!(status(&fight, player), Normal);
        // In one moment from new to lost.
        fight.strike(player, Engine(0), 100.0);
        fight.strike(player, Hull, 100.0);
        fight.game.fly(0.5);
        assert_eq!(fight.news(), []);
    }

    #[test]
    fn leaking_fuel_warns_and_then_stops_the_engines() {
        let mut fight = Fight::new();
        record(&mut fight);
        fight
            .game
            .place(PLACE + Vec3::new(3000.0, 500.0, 0.0), 0.0, 190.0);
        let player = fight.player;
        fight.tuning().combat.leak_time = 5.0;
        fight.strike(player, FuelSystem, 50.0);
        assert_eq!(fight.first_warning(), "", "only damaged");
        assert_eq!(fight.news(), []);
        fight.strike(player, FuelSystem, 20.0);
        assert_eq!(fight.first_warning(), "FUEL LEAK  5 S");
        // A pause holds it.
        fight.game.tap(Escape);
        fight.game.fly(20.0);
        fight.game.tap(Escape);
        fight.game.fly(3.0);
        assert_eq!(fight.first_warning(), "FUEL LEAK  2 S");
        assert_eq!(fight.news(), [(player, Status::Normal, Status::Severe)]);
        assert_eq!(fight.game.text(Readout::Engine), "THR 47 %");
        fight.game.fly(2.5);
        assert_eq!(fight.news(), [(player, Status::Severe, Status::Emergency)]);
        assert_eq!(fight.game.text(Readout::Engine), "NO FUEL");
        assert_eq!(fight.first_warning(), "EMERGENCY  NO FUEL");
        // It never ends the flight by itself.
        fight.game.fly(60.0);
        assert_eq!(fight.game.state(), GameState::Flying);
        assert_eq!(fight.health(player), Some(100.0));
        fight.game.tap(KeyR);
        fight.game.fly(1.0);
        assert_eq!(fight.game.text(Readout::Engine), "THR 47 %");
        assert!(fight.game.flight().speed > 180.0);

        // Switched off.
        fight.tuning().combat.leak_time = 0.0;
        fight.strike(player, FuelSystem, 100.0);
        assert_eq!(fight.first_warning(), "");
        fight.game.fly(30.0);
        assert_eq!(fight.game.text(Readout::Engine), "THR 47 %");
    }

    #[test]
    fn failed_weapons_do_nothing_and_cost_nothing() {
        let mut fight = range();
        let player = fight.player;
        fight.game.tap(KeyK);
        fight.game.fly(1.0);
        assert!(fight.targeting().locked().is_some());
        fight.strike(player, WeaponSystem, 100.0);
        fight.game.frames(2);
        let carried = fight.carried();
        assert_eq!(fight.missile_status(), "SIDEWINDER 2  UNAVAILABLE");
        fight.game.hold(&[KeyJ]);
        for key in [KeyL, KeyV] {
            fight.game.tap(key);
            fight.game.fly(0.3);
            assert_eq!((fight.shots_flying(), fight.missiles_flying()), (0, 0));
            assert_eq!(fight.carried(), carried);
        }
        // Choosing another one still works, and so do the lock and the flares.
        fight.game.tap(KeyN);
        fight.game.frames(1);
        assert_eq!(fight.missile_status(), "SPARROW 3  UNAVAILABLE");
        fight.game.tap(KeyM);
        fight.game.frames(1);
        assert_eq!(fight.flares_left(), 7);
        // The trigger is still held: after a restart it waits, and then it fires.
        fight.game.tap(KeyR);
        fight.game.release(&[KeyJ]);
        fight.game.frames(2);
        fight.game.hold(&[KeyJ]);
        fight.game.fly(0.5);
        assert!(fight.shots_flying() > 2);
    }

    #[test]
    fn worn_weapons_fire_more_slowly() {
        let mut counts = Vec::new();
        for lost in [0.0, 50.0, 75.0, 100.0] {
            let mut fight = range();
            fight.strike(fight.player, WeaponSystem, lost);
            // Away from the target, or the shots end there.
            fight.game.place(PLACE, PI, 190.0);
            fight.game.frames(1);
            fight.game.hold(&[KeyJ]);
            // Less than a shot lives, at 7 per second.
            fight.game.fly(1.3);
            counts.push(fight.shots_flying());
        }
        assert_eq!(counts, [10, 8, 5, 0]);
    }

    #[test]
    fn avionics_decide_how_quickly_it_locks_on() {
        let mut times = Vec::new();
        for lost in [0.0, 50.0, 75.0] {
            let mut fight = range();
            fight.strike(fight.player, Avionics, lost);
            fight.game.frames(1);
            fight.game.tap(KeyK);
            let mut frames = 1;
            while fight.targeting().locked().is_none() {
                fight.game.frames(1);
                frames += 1;
                assert!(frames < 600);
            }
            times.push(frames as f32 / 60.0);
        }
        for (time, expected) in times.iter().zip([0.6, 0.75, 1.2]) {
            assert!((time - expected).abs() < 0.04, "{times:?}");
        }
        // Without any the lock is gone at once, so nothing leaves while the instruments say why not.
        let mut fight = range();
        fight.game.tap(KeyK);
        fight.game.fly(1.0);
        assert!(fight.targeting().locked().is_some());
        fight.strike(fight.player, Avionics, 100.0);
        fight.tick();
        assert_eq!(fight.targeting().locked(), None);
        fight.game.tap(KeyL);
        fight.game.frames(1);
        assert_eq!((fight.carried().left(), fight.missiles_flying()), (7, 0));
        // It does not get another one either.
        let mut fight = range();
        fight.game.tap(KeyK);
        fight.game.fly(1.0);
        assert!(fight.targeting().locked().is_some());
        fight.strike(fight.player, Avionics, 100.0);
        fight.game.fly(0.5);
        assert_eq!(fight.missile_status(), "SIDEWINDER 2  AVIONICS OFFLINE");
        assert_eq!(fight.targeting().state().unwrap().1, Lock::Lost);
        let carried = fight.carried();
        for key in [KeyL, KeyN, KeyK, KeyL] {
            fight.game.tap(key);
            fight.game.fly(1.0);
            assert!(fight.targeting().locked().is_none());
        }
        assert_eq!((fight.carried().left(), fight.missiles_flying()), (7, 0));
        assert_eq!(fight.carried().slots(), carried.slots());
        // The cannon needs none.
        fight.game.place(PLACE, PI, 190.0);
        fight.game.hold(&[KeyJ]);
        fight.game.fly(0.5);
        assert!(fight.shots_flying() > 2);
    }

    /// An enemy ahead that comes at the player, with this part gone. The attacks of 40 seconds.
    fn attacks(broken: Option<Part>) -> Vec<Weapon> {
        let ahead = Vec3::new(-1385.0, 300.0, 2700.0);
        let mut fight = scramble_armed(&[(ahead, PI)]);
        // Both stay as they are.
        fight.tuning().combat.player_part_damage = 0.0;
        let enemy = fight.enemy();
        if let Some(part) = broken {
            fight.strike(enemy, part, 100.0);
        }
        let (mut attacks, mut threat) = (Vec::new(), false);
        for _ in 0..40 * 60 {
            fight.game.frames(1);
            let Some((pilot, ..)) = fight.pilots().pop() else {
                panic!("it is gone");
            };
            let now = pilot.attack().threat();
            if now && !threat {
                assert!(matches!(pilot.attack(), Attack::Aim(_)));
                attacks.push(pilot.weapon());
            }
            threat = now;
            if fight.game.state() != GameState::Flying {
                break;
            }
        }
        attacks
    }

    #[test]
    fn a_damaged_enemy_only_warns_of_what_it_can_still_do() {
        let healthy = attacks(None);
        assert_eq!(healthy[0], Weapon::Missile, "{healthy:?}");
        assert_eq!(attacks(Some(WeaponSystem)), []);
        let blind = attacks(Some(Avionics));
        assert!(!blind.is_empty() && blind.iter().all(|w| *w == Weapon::Cannon));
    }

    #[test]
    fn an_enemy_follows_the_same_rules() {
        let ahead = Vec3::new(-1385.0, 900.0, 2700.0);
        let mut fight = scramble_armed(&[(ahead, 0.0)]);
        record(&mut fight);
        // How it flies, not when its pilot gives up.
        let mut tuning = fight.game.app.world_mut().resource_mut::<Tuning>();
        tuning.enemy.gives_up = 600.0;
        let enemy = fight.enemy();
        fight.strike(enemy, Engine(0), 100.0);
        let mut highest: f32 = 0.0;
        for _ in 0..30 {
            fight.game.fly(1.0);
            let (_, state, _) = fight.pilots().pop().unwrap();
            highest = highest.max(state.position.y);
            assert!(state.afterburner < 0.5 && state.turn.abs() < 0.42);
        }
        let (_, state, _) = fight.pilots().pop().unwrap();
        assert!((state.speed - 115.0).abs() < 5.0, "{}", state.speed);
        assert!(highest < 1000.0, "{highest}");
        let news = [(enemy, Status::Normal, Status::Emergency)];
        assert_eq!(fight.news(), news);
    }
}
