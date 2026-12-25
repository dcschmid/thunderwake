//! How intact an aircraft is: a `DamageState` with a few parts, the same for the player and for enemies. The
//! parts are parts of this game. They say nothing about where a real aircraft can be hurt.
//!
//! `DamageState` is the one truth. The health that the instruments show is what is left of its hull, and
//! nothing else stores it. Only `combat::apply_damage` takes something away, and `flight::crash` ends it.
//! Without a hull the aircraft is lost; without any other part it flies on, but not as well: `output` says how
//! much a part still does, and `handling` what that means for the flight.
//!
//! What a weapon has struck follows from the side it came from, by a few coarse regions around the aircraft
//! as it flies. Its drawn lean and its rolls are only for the eye and do not count, see `FlightState::facing`.

use std::fmt;

use bevy::prelude::*;

use crate::config::CombatTuning;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Hull,
    /// Counted from 0, from left to right. How many there are is in the profile of the aircraft.
    Engine(u32),
    Wing(Side),
    ControlSurfaces,
    FuelSystem,
    Avionics,
    WeaponSystem,
}

/// The name in scripts and in what they print. Engines are counted from 1 there.
impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Part::Hull => "hull",
            Part::Engine(i) => return write!(f, "engine{}", i + 1),
            Part::Wing(Side::Left) => "left_wing",
            Part::Wing(Side::Right) => "right_wing",
            Part::ControlSurfaces => "controls",
            Part::FuelSystem => "fuel",
            Part::Avionics => "avionics",
            Part::WeaponSystem => "weapons",
        })
    }
}

/// How bad it is. The limits between them are in `tuning.ron`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Condition {
    Healthy,
    Damaged,
    Critical,
    Failed,
}

impl Condition {
    pub fn of(integrity: f32, t: &CombatTuning) -> Self {
        if integrity <= 0.0 {
            Self::Failed
        } else if integrity <= t.critical_at {
            Self::Critical
        } else if integrity <= t.damaged_at {
            Self::Damaged
        } else {
            Self::Healthy
        }
    }
}

/// Where a hit has struck.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    /// The weapon touched the aircraft here. The hull takes the damage, and the part on this side suffers too.
    At(Vec3),
    /// This part and nothing else, for scripts and tests. An aircraft without it is not hit at all.
    Only(Part),
}

/// Less left than this is nothing. Without it, a hundred hits of a hundredth could leave a trace of the hull.
const NOTHING: f64 = 1e-6;

#[derive(Component, Clone, PartialEq, Debug)]
pub struct DamageState {
    /// Every part the aircraft has, the hull first, and how intact it is: 1 as new, 0 failed. As `f64`, so
    /// that many small hits add up to what they should.
    parts: Vec<(Part, f64)>,
    /// The damage that a whole part stands.
    health: f32,
    /// Seconds for which fuel has been leaking.
    leaked: f32,
}

impl DamageState {
    pub fn new(engines: u32, health: f32) -> Self {
        let parts = [Part::Hull].into_iter();
        let parts = parts.chain((0..engines).map(Part::Engine)).chain([
            Part::Wing(Side::Left),
            Part::Wing(Side::Right),
            Part::ControlSurfaces,
            Part::FuelSystem,
            Part::Avionics,
            Part::WeaponSystem,
        ]);
        Self {
            parts: parts.map(|part| (part, 1.0)).collect(),
            health,
            leaked: 0.0,
        }
    }

    /// Every part and how intact it is, 0 to 1. The hull comes first.
    pub fn parts(&self) -> impl Iterator<Item = (Part, f32)> + '_ {
        self.parts.iter().map(|&(part, left)| (part, left as f32))
    }

    /// What is left of the hull, in the same measure as the damage of weapons.
    pub fn health(&self) -> f32 {
        (self.parts[0].1 * f64::from(self.health)) as f32
    }

    /// Only the living can be selected as a target or be hit.
    pub fn alive(&self) -> bool {
        self.parts[0].1 > 0.0
    }

    /// `None` for a part that the aircraft does not have.
    pub fn condition(&self, part: Part, t: &CombatTuning) -> Option<Condition> {
        let mut parts = self.parts();
        let (_, left) = parts.find(|(other, _)| *other == part)?;
        Some(Condition::of(left, t))
    }

    /// How much this part still does: 1 as new, 0 failed, in one step for each condition. A step can be felt
    /// and named, a slow fade could not. Nothing at all from a part that the aircraft does not have.
    pub fn output(&self, part: Part, t: &CombatTuning) -> f32 {
        self.condition(part, t)
            .map_or(0.0, |condition| match condition {
                Condition::Healthy => 1.0,
                Condition::Damaged => t.damaged_output,
                Condition::Critical => t.critical_output,
                Condition::Failed => 0.0,
            })
    }

    /// The same for one engine, and nothing without fuel.
    pub fn engine(&self, number: u32, t: &CombatTuning) -> f32 {
        if self.fuel_time(t) == Some(0.0) {
            return 0.0;
        }
        self.output(Part::Engine(number), t)
    }

    /// How many the aircraft has, whatever they still do.
    pub fn engines(&self) -> u32 {
        let engines = self.parts.iter().map(|(part, _)| *part);
        let engines = engines.filter(|part| matches!(part, Part::Engine(_)));
        engines.count() as u32
    }

    /// The mean of all engines.
    pub fn power(&self, t: &CombatTuning) -> f32 {
        let count = self.engines();
        let sum: f32 = (0..count).map(|number| self.engine(number, t)).sum();
        sum / count.max(1) as f32
    }

    /// Whether fuel is leaking: from a critical fuel system on. A simple timer of the game, there is no fuel
    /// otherwise. A `leak_time` of 0 switches it off.
    pub fn leaks(&self, t: &CombatTuning) -> bool {
        let mut parts = self.parts();
        t.leak_time > 0.0
            && parts.any(|(part, left)| {
                part == Part::FuelSystem && Condition::of(left, t) >= Condition::Critical
            })
    }

    pub fn leak(&mut self, seconds: f32) {
        self.leaked += seconds;
    }

    /// Seconds until the fuel has run out, `None` if none is leaking.
    pub fn fuel_time(&self, t: &CombatTuning) -> Option<f32> {
        self.leaks(t).then(|| (t.leak_time - self.leaked).max(0.0))
    }

    /// For an end without an attacker, such as flying into a mountain.
    pub fn destroy(&mut self) {
        self.parts[0].1 = 0.0;
    }

    /// The answer is the part that was struck, `None` if there is none and nothing has happened. `from` is the
    /// way from the centre of the aircraft to a point, seen from its seat: right, up and back. `part_damage` is
    /// how many times the damage of the hull the part takes.
    pub fn take(
        &mut self,
        spot: Spot,
        from: impl Fn(Vec3) -> Vec3,
        amount: f32,
        part_damage: f32,
    ) -> Option<Part> {
        let part = match spot {
            Spot::At(point) => self.part_at(from(point)),
            Spot::Only(part) => part,
        };
        let struck = self.parts.iter().position(|(other, _)| *other == part)?;
        let share = f64::from(amount) / f64::from(self.health);
        if let Spot::At(_) = spot
            && part != Part::Hull
        {
            self.lose(0, share);
            self.lose(struck, share * f64::from(part_damage));
        } else {
            self.lose(struck, share);
        }
        Some(part)
    }

    fn lose(&mut self, index: usize, share: f64) {
        let left = &mut self.parts[index].1;
        *left = (*left - share).clamp(0.0, 1.0);
        if *left < NOTHING {
            *left = 0.0;
        }
    }

    /// The part on this side of the aircraft: right, up and back from its centre, of any length. Coarse and
    /// made up, only the direction counts. Whatever makes no sense strikes the hull.
    fn part_at(&self, from: Vec3) -> Part {
        let Some(Vec3 { x, y, z }) = from.try_normalize() else {
            return Part::Hull;
        };
        let right = x >= 0.0;
        if z > 0.7 {
            let last = self.parts.iter().rev().find_map(|(part, _)| match part {
                Part::Engine(i) => Some(*i),
                _ => None,
            });
            match last {
                Some(last) if y < 0.25 => Part::Engine(if right { last } else { 0 }),
                _ => Part::ControlSurfaces,
            }
        } else if z < -0.7 {
            if y < 0.0 {
                Part::WeaponSystem
            } else {
                Part::Avionics
            }
        } else if x.abs() >= y.abs() {
            Part::Wing(if right { Side::Right } else { Side::Left })
        } else if y < 0.0 {
            Part::FuelSystem
        } else {
            Part::Hull
        }
    }

    /// Parts in another condition than `before`, with the old and the new one.
    pub fn changes<'a>(
        &'a self,
        before: &'a Self,
        t: &'a CombatTuning,
    ) -> impl Iterator<Item = (Part, Condition, Condition)> + 'a {
        let pairs = before.parts().zip(self.parts());
        pairs
            .map(|((part, old), (_, new))| (part, Condition::of(old, t), Condition::of(new, t)))
            .filter(|(_, old, new)| old != new)
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::*;
    use crate::{
        GameState, Random,
        aircraft::Aircraft,
        combat::{
            ConditionChanged, DamageRequest, Hit, Source, Team,
            tests::{Fight, PLACE},
        },
        config::Tuning,
        flight::FlightState,
        missile::Missile,
        target::tests::range,
        tests::Session,
    };
    use Condition::*;
    use Part::*;

    const LEFT: Part = Wing(Side::Left);
    const RIGHT: Part = Wing(Side::Right);

    impl DamageState {
        /// `None` if this aircraft has no such part.
        pub fn integrity(&self, part: Part) -> Option<f32> {
            let mut parts = self.parts();
            parts
                .find(|(other, _)| *other == part)
                .map(|(_, left)| left)
        }
    }

    #[derive(Resource, Default)]
    struct Changes(Vec<ConditionChanged>);

    /// The game with its test target and a record of all changes.
    fn recorded() -> Fight {
        let mut fight = Fight::new();
        record(&mut fight.game);
        fight
    }

    fn record(game: &mut Session) {
        game.app.init_resource::<Changes>().add_systems(
            Update,
            |mut news: MessageReader<ConditionChanged>, mut all: ResMut<Changes>| {
                all.0.extend(news.read());
            },
        );
    }

    impl Fight {
        pub fn damage(&self, entity: Entity) -> DamageState {
            self.game
                .app
                .world()
                .get::<DamageState>(entity)
                .unwrap()
                .clone()
        }

        /// A hit without a weapon on this part, by the other side. Not yet counted.
        pub fn strike(&mut self, target: Entity, part: Part, amount: f32) {
            self.hit_at(target, Spot::Only(part), amount);
        }

        fn hit_at(&mut self, target: Entity, spot: Spot, amount: f32) {
            let own = target == self.player;
            self.game.app.world_mut().write_message(DamageRequest {
                attacker: Entity::PLACEHOLDER,
                team: if own { Team::Enemy } else { Team::Player },
                target,
                source: Source::Script,
                spot,
                amount,
            });
        }

        /// What has changed since the last call.
        fn changes(&mut self) -> Vec<(Part, Condition, Condition)> {
            let mut all = self.game.app.world_mut().resource_mut::<Changes>();
            let all = std::mem::take(&mut all.0).into_iter();
            all.map(|c| (c.part, c.from, c.to)).collect()
        }
    }

    fn state(engines: u32) -> DamageState {
        DamageState::new(engines, 100.0)
    }

    fn names(state: &DamageState) -> Vec<String> {
        state.parts().map(|(part, _)| part.to_string()).collect()
    }

    /// Seen from the centre: right, up and back.
    fn at(right: f32, up: f32, back: f32) -> Vec3 {
        Vec3::new(right, up, back)
    }

    #[test]
    fn an_aircraft_has_the_engines_of_its_profile() {
        let tuning = Tuning::default();
        for (aircraft, engines) in [
            (Aircraft::F14, ["engine1", "engine2"].as_slice()),
            (Aircraft::F16, &["engine1"]),
        ] {
            let state = DamageState::new(tuning.profile(aircraft).engine_count, 100.0);
            let rest = [
                "left_wing",
                "right_wing",
                "controls",
                "fuel",
                "avionics",
                "weapons",
            ];
            assert_eq!(names(&state), [&["hull"], engines, &rest].concat());
            assert!(state.parts().all(|(_, left)| left == 1.0));
            assert_eq!(state.health(), 100.0);
        }
        // The one that is flown, and that of the target.
        let mut game = Session::new();
        let world = game.app.world_mut();
        let own = world.query::<&DamageState>().single(world).unwrap();
        assert_eq!(names(own).len(), 9, "F-14");
        let mut fight = Fight::new();
        let enemy = fight.enemy();
        assert_eq!(names(&fight.damage(enemy)).len(), 8, "F-16");
    }

    #[test]
    fn every_part_can_be_hurt_alone_on_both_sides() {
        let mut fight = recorded();
        let mut hits = 0;
        for target in [fight.player, fight.enemy()] {
            for (part, _) in state(2).parts().collect::<Vec<_>>() {
                let before = fight.damage(target);
                let Some(whole) = before.integrity(part) else {
                    assert_eq!((part, target != fight.player), (Engine(1), true));
                    continue;
                };
                assert_eq!(whole, 1.0);
                fight.strike(target, part, 40.0);
                fight.game.frames(1);
                hits += 1;
                let hit = *fight.log().hits.last().unwrap();
                assert_eq!(
                    (hit.target, hit.part, hit.source),
                    (target, part, Source::Script)
                );
                assert_eq!(fight.changes(), [(part, Healthy, Damaged)]);
                let after = fight.damage(target);
                assert_eq!(after.integrity(part), Some(0.6));
                for (other, left) in after.parts().filter(|(other, _)| *other != part) {
                    assert_eq!(before.integrity(other), Some(left), "{part} and {other}");
                }
                assert_eq!(hit.health_left, after.health());
            }
        }
        assert_eq!((hits, fight.log().hits.len()), (17, 17));
    }

    #[test]
    fn a_part_that_an_aircraft_does_not_have_cannot_be_hit() {
        let mut fight = recorded();
        let (player, enemy) = (fight.player, fight.enemy());
        let new = [player, enemy].map(|target| fight.damage(target));
        // The F-16 has one engine and the F-14 two.
        for (target, engine) in [(enemy, 1), (enemy, u32::MAX), (player, 2)] {
            fight.strike(target, Engine(engine), 500.0);
        }
        fight.game.fly(0.5);
        assert!(fight.log().hits.is_empty() && fight.changes().is_empty());
        assert_eq!([player, enemy].map(|target| fight.damage(target)), new);
    }

    #[test]
    fn the_condition_changes_at_its_limits_and_only_then() {
        let mut fight = recorded();
        let enemy = fight.enemy();
        // What is left after each hit, in percent, and what is new.
        for (amount, left, news) in [
            (29.0, 71.0, None),
            (1.0, 70.0, Some((Healthy, Damaged))),
            (0.5, 69.5, None),
            (34.0, 35.5, None),
            (0.5, 35.0, Some((Damaged, Critical))),
            (34.0, 1.0, None),
            (5000.0, 0.0, Some((Critical, Failed))),
            // It cannot get worse.
            (30.0, 0.0, None),
        ] {
            fight.strike(enemy, Avionics, amount);
            fight.game.frames(3);
            let state = fight.damage(enemy);
            assert_eq!(state.integrity(Avionics), Some(left / 100.0));
            let news: Vec<_> = news
                .map(|(from, to)| (Avionics, from, to))
                .into_iter()
                .collect();
            assert_eq!(fight.changes(), news, "{left} left");
            assert_eq!(fight.health(enemy), Some(100.0));
        }
        // From new to failed in one step, once, and for two at the same moment.
        fight.strike(enemy, LEFT, 100.0);
        fight.strike(enemy, LEFT, 100.0);
        fight.strike(enemy, RIGHT, 100.0);
        fight.game.fly(0.5);
        let failed = [LEFT, RIGHT].map(|part| (part, Healthy, Failed));
        assert_eq!(fight.changes(), failed);
    }

    #[test]
    fn nothing_leaves_the_range_from_0_to_1() {
        let tuning = Tuning::default().combat;
        let mut random = Random::new(4);
        for engines in [1, 2] {
            for _ in 0..200 {
                let mut state = state(engines);
                for _ in 0..40 {
                    let mut coordinate = || random.unit() * 40.0 - 20.0;
                    let point = at(coordinate(), coordinate(), coordinate());
                    let amount = random.unit() * 30.0;
                    let before = state.clone();
                    let part = state.take(Spot::At(point), |p| p, amount, tuning.part_damage);
                    let part = part.expect("a point is always somewhere");
                    for ((other, was), (_, is)) in before.parts().zip(state.parts()) {
                        assert!((0.0..=1.0).contains(&is) && is <= was);
                        assert!(is == was || other == part || other == Hull, "{other}");
                    }
                }
            }
        }
    }

    #[test]
    fn many_small_hits_add_up_to_what_they_should() {
        for (health, amount, hits) in [
            (100.0, 20.0, 5),
            (100.0, 10.0, 10),
            (300.0, 100.0, 3),
            (70.0, 0.7, 100),
            (100_000.0, 10.0, 10_000),
        ] {
            let mut state = DamageState::new(1, health);
            let tuning = Tuning::default().combat;
            for hit in 1..=hits {
                assert!(state.alive(), "{hit} of {hits} with {amount}");
                state.take(Spot::Only(Hull), |p| p, amount, tuning.part_damage);
                let left = health - amount * hit as f32;
                assert!((state.health() - left).abs() < 1e-3 * amount, "{left}");
            }
            assert!(!state.alive() && state.health() == 0.0);
        }
    }

    #[test]
    fn each_side_has_its_parts() {
        let (f14, f16) = (state(2), state(1));
        for (from, first, second) in [
            (at(-1.0, 0.0, 9.0), Engine(0), Engine(0)),
            (at(1.0, 0.0, 9.0), Engine(1), Engine(0)),
            (at(1.0, 5.0, 9.0), ControlSurfaces, ControlSurfaces),
            (at(-1.0, 5.0, 9.0), ControlSurfaces, ControlSurfaces),
            (at(-9.0, 1.0, 2.0), LEFT, LEFT),
            (at(9.0, -1.0, -2.0), RIGHT, RIGHT),
            (at(0.0, 1.0, -9.0), Avionics, Avionics),
            (at(0.0, -1.0, -9.0), WeaponSystem, WeaponSystem),
            (at(1.0, -9.0, 0.0), FuelSystem, FuelSystem),
            (at(1.0, 9.0, 0.0), Hull, Hull),
            // From nowhere.
            (Vec3::ZERO, Hull, Hull),
            (Vec3::NAN, Hull, Hull),
            (at(f32::INFINITY, 0.0, 1.0), Hull, Hull),
        ] {
            assert_eq!(
                (f14.part_at(from), f16.part_at(from)),
                (first, second),
                "{from}"
            );
            // How far away does not matter.
            assert_eq!(f14.part_at(from * 0.01), first, "{from}");
        }
        // Without engines there is still something behind.
        assert_eq!(state(0).part_at(Vec3::Z), ControlSurfaces);
        // Nothing is out of reach.
        for state in [f14, f16] {
            let mut random = Random::new(7);
            let mut missing: Vec<_> = state.parts().map(|(part, _)| part).collect();
            for _ in 0..500 {
                let mut coordinate = || random.unit() * 2.0 - 1.0;
                let part = state.part_at(at(coordinate(), coordinate(), coordinate()));
                missing.retain(|other| *other != part);
            }
            assert!(missing.is_empty(), "{missing:?}");
        }
    }

    #[test]
    fn the_sides_turn_with_the_flight_path_and_not_with_the_drawn_lean() {
        let t = &Tuning::default().flight;
        for heading in [0.0, 1.3, -2.9] {
            for climb in [0.0, 0.7, -0.6] {
                let mut flight = FlightState::at(PLACE, heading, 200.0, t);
                flight.climb = climb;
                let level = flight.facing();
                assert!((level * Vec3::NEG_Z).distance(flight.forward()) < 1e-6);
                assert!((level * Vec3::X).y.abs() < 1e-6, "wings level");
                assert!((level * Vec3::Y).y > 0.0);
                flight.turn = 1.0;
                assert!(
                    flight.rotation(t).angle_between(level) > 0.5,
                    "drawn leaning"
                );
                assert_eq!(flight.facing(), level);
            }
        }
    }

    #[test]
    fn a_hit_costs_the_hull_what_the_weapon_does_and_its_part_more() {
        let mut fight = recorded();
        let (player, enemy) = (fight.player, fight.enemy());
        let behind = PLACE + Vec3::Z * 10.0;
        // The test target looks north, so south is behind it.
        fight.hit_at(enemy, Spot::At(behind), 20.0);
        fight.game.frames(1);
        let state = fight.damage(enemy);
        assert_eq!(state.integrity(Engine(0)), Some(0.6));
        assert_eq!((state.integrity(Hull), state.health()), (Some(0.8), 80.0));
        assert_eq!(fight.changes(), [(Engine(0), Healthy, Damaged)]);
        // From above only the hull, and that not twice.
        fight.hit_at(enemy, Spot::At(PLACE + Vec3::Y * 10.0), 20.0);
        fight.game.frames(1);
        assert_eq!(fight.health(enemy), Some(60.0));
        assert_eq!(fight.changes(), [(Hull, Healthy, Damaged)]);

        // The player flies east, then north is on the left.
        fight.game.place(PLACE + Vec3::Y * 500.0, PI / 2.0, 190.0);
        fight.game.frames(1);
        let north = fight.game.flight().position + Vec3::NEG_Z * 10.0;
        fight.hit_at(player, Spot::At(north), 20.0);
        fight.game.frames(1);
        assert_eq!(fight.log().hits.last().unwrap().part, LEFT);
        // It costs the hull of the player the same, and the part more.
        let state = fight.damage(player);
        assert_eq!((state.health(), state.integrity(LEFT)), (80.0, Some(0.4)));
    }

    #[test]
    fn weapons_strike_what_is_on_their_side() {
        // From behind, from the left and from ahead of a target that looks north.
        for (from, part) in [
            (Vec3::Z, Engine(0)),
            (Vec3::NEG_X, LEFT),
            (Vec3::NEG_Z, Avionics),
        ] {
            let mut fight = range();
            let enemy = fight.enemy();
            let place = PLACE + from * 300.0;
            let missile = Missile::test(Team::Player, enemy, place, from * -600.0);
            let missile = fight.game.app.world_mut().spawn(missile).id();
            fight.game.fly(1.0);
            assert!(fight.game.app.world().get_entity(missile).is_err());
            let [hit] = fight.log().hits[..] else {
                panic!("{:?}", fight.log().hits);
            };
            assert_eq!((hit.part, hit.health_left), (part, 60.0));
            assert!(matches!(hit.source, Source::Missile(_)));
            let left = fight.damage(enemy).integrity(part).unwrap();
            assert!((left - 0.2).abs() < 1e-6, "{left}");
        }
        // The cannon, from exactly behind.
        let mut fight = range();
        fight.game.place(PLACE + Vec3::Z * 500.0, 0.0, 190.0);
        fight.game.hold(&[KeyCode::KeyJ]);
        fight.game.fly(0.8);
        let hits = &fight.log().hits;
        assert!(!hits.is_empty());
        let engine = |hit: &Hit| (hit.source, hit.part) == (Source::Gun, Engine(0));
        assert!(hits.iter().all(engine), "{hits:?}");
    }

    #[test]
    fn hits_at_the_same_moment_do_the_same_in_any_order() {
        let shots = [
            (Vec3::Z, 8.0),
            (Vec3::X, 40.0),
            (Vec3::NEG_X, 8.0),
            (Vec3::new(-0.1, 0.0, 1.0), 30.0),
            (Vec3::NEG_Z, 8.0),
        ];
        let mut states = Vec::new();
        for turn in 0..shots.len() {
            let mut fight = recorded();
            let enemy = fight.enemy();
            let mut shots = shots;
            shots.rotate_left(turn);
            for (from, amount) in shots {
                fight.hit_at(enemy, Spot::At(PLACE + from * 10.0), amount);
            }
            fight.game.frames(2);
            assert_eq!(fight.log().hits.len(), shots.len());
            let state = fight.damage(enemy);
            states.push(state.parts().collect::<Vec<_>>());
        }
        assert!(states.iter().all(|state| *state == states[0]), "{states:?}");
    }

    #[test]
    fn only_the_hull_ends_an_aircraft() {
        let mut fight = recorded();
        let (player, enemy) = (fight.player, fight.enemy());
        for target in [player, enemy] {
            for (part, _) in fight.damage(target).parts().skip(1).collect::<Vec<_>>() {
                fight.strike(target, part, 500.0);
            }
        }
        fight.game.hold(&[KeyCode::KeyA, KeyCode::ShiftLeft]);
        fight.game.fly(2.0);
        for target in [player, enemy] {
            let state = fight.damage(target);
            assert!(state.alive() && state.health() == 100.0);
            assert!(state.parts().skip(1).all(|(_, left)| left == 0.0));
        }
        assert_eq!(fight.changes().len(), 8 + 7);
        assert_eq!(fight.game.state(), GameState::Flying);
        assert_eq!(fight.log().crashes, 0);
    }

    #[test]
    fn an_aircraft_that_is_lost_has_one_end_and_no_other_news() {
        for fps in [240.0, 60.0, 8.0] {
            let mut fight = recorded();
            fight.game.fps = fps;
            let (player, enemy) = (fight.player, fight.enemy());
            for target in [enemy, player] {
                // The second one is the last. It also strikes the wing.
                for _ in 0..4 {
                    let place = if target == player {
                        fight.game.flight().position
                    } else {
                        PLACE
                    };
                    fight.hit_at(target, Spot::At(place + Vec3::X * 10.0), 60.0);
                }
                fight.game.fly(0.5);
            }
            let ends = fight.log().hits.iter().filter(|hit| hit.destroyed());
            assert_eq!((ends.count(), fight.log().hits.len()), (2, 4), "{fps}");
            assert_eq!(fight.log().crashes, 1, "{fps}");
            assert!(fight.enemies().is_empty());
            // Only those of the first hit of each.
            let changes = fight.changes();
            let of_the_first = [(Hull, Healthy, Damaged), (RIGHT, Healthy, Failed)];
            assert_eq!(changes, [of_the_first, of_the_first].concat(), "{fps}");
            assert!(!fight.damage(player).alive());
        }
    }

    #[test]
    fn a_new_flight_begins_with_every_part_as_new() {
        let mut fight = recorded();
        let new = [fight.player, fight.enemy()].map(|target| fight.damage(target));
        let entities = fight.game.entities();
        for round in 0..6 {
            let (player, enemy) = (fight.player, fight.enemy());
            for target in [player, enemy] {
                for (part, _) in fight.damage(target).parts().collect::<Vec<_>>() {
                    fight.strike(target, part, 70.0);
                }
            }
            fight.game.fly(0.3);
            assert_eq!(fight.changes().len(), 9 + 8, "round {round}");
            assert_ne!(fight.damage(player), new[0]);
            match round % 3 {
                0 => {}
                1 => fight.game.crash(),
                _ => {
                    fight.strike(enemy, Hull, 500.0);
                    fight.game.frames(3);
                    fight.game.tap(KeyCode::Escape);
                }
            }
            // One on its way during the restart still counts for the old flight, or not at all.
            fight.strike(player, Avionics, 50.0);
            fight.game.tap(KeyCode::KeyR);
            fight.changes();
            fight.game.frames(3);
            let now = [player, fight.enemy()].map(|target| fight.damage(target));
            assert_eq!(now, new, "round {round}");
            assert!(fight.changes().is_empty(), "round {round}");
            assert_eq!(fight.game.entities(), entities, "round {round}");
            fight.game.release(&[KeyCode::KeyW]);
        }
    }
}
