//! Target selection and lock-on, an arcade rule and no model of a real sensor.
//!
//! The player chooses one enemy. While it stays in the aim of the selected missile the lock builds up, and
//! once complete it holds until the target has been out of the aim for a moment. How far, how wide and how fast
//! that goes is a value of the missile, so another kind begins again. `track` keeps the time in the simulation,
//! last in every tick, so whatever `Targeting` names is alive when the next tick begins.
//!
//! The cannon does not need any of this. Instruments read `Targeting`, they never change it.

use bevy::{ecs::system::SystemParam, prelude::*};

use crate::{
    combat::{self, Team},
    config::Tuning,
    damage::{DamageState, Part},
    flight::{FlightState, Player, first_contact},
    input::Actions,
    missile::Rack,
    terrain::Terrain,
};

/// Enemies within this angle off the flight path come first. About what the chase view shows.
const AHEAD: f32 = 45.0;

/// How far the lock on the chosen target has come. Without a target there is none, see
/// `Targeting::state`.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Lock {
    /// Not in the aim.
    #[default]
    Selected,
    /// The share of the time needed, 0 to 1.
    Acquiring(f32),
    Locked,
    /// Not in the aim either, but there was a lock, and it has run out.
    Lost,
}

/// Whether the selected missile could lock on now, or the first thing that is in the way.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Aim {
    #[default]
    Clear,
    /// Too far off the flight path.
    Aside,
    Far,
    /// Behind a mountain.
    Hidden,
    /// The avionics have failed. No target helps then.
    Blind,
}

/// Whom the player has chosen. Emptied by a restart and by the end of a flight.
#[derive(Resource, Default, Clone, PartialEq, Debug)]
pub struct Targeting {
    target: Option<Entity>,
    lock: Lock,
    aim: Aim,
    /// Seconds since the target was last in the aim.
    away: f32,
    /// Everybody chosen in this round of switching.
    seen: Vec<Entity>,
}

impl Targeting {
    /// `None` means no target.
    pub fn state(&self) -> Option<(Entity, Lock)> {
        self.target.map(|target| (target, self.lock))
    }

    /// The one question a guided weapon has to ask before it leaves: a living enemy with a complete
    /// lock, or nobody.
    pub fn locked(&self) -> Option<Entity> {
        self.target.filter(|_| self.lock == Lock::Locked)
    }

    /// Tells the player why there is no lock. Only means something with a target.
    pub fn aim(&self) -> Aim {
        self.aim
    }

    /// For whoever selects another kind of missile: what the last one had is worth nothing to the next.
    pub fn begin_again(&mut self) {
        self.lock = Lock::Selected;
    }

    /// Moves on to the best candidate that has not had its turn in this round. So everybody comes once
    /// in every round, however they move in the meantime.
    fn next(&mut self, candidates: &[Entity]) {
        let current = self.target;
        let waiting = |seen: &[Entity]| {
            let mut others = candidates.iter().filter(|c| Some(**c) != current);
            others.find(|c| !seen.contains(c)).copied()
        };
        let next = waiting(&self.seen).or_else(|| {
            self.seen.clear();
            waiting(&[])
        });
        // A target that is the only one stays, with its lock.
        if let Some(next) = next {
            self.seen.push(next);
            self.target = Some(next);
            self.begin_again();
        }
    }

    /// One tick. `time` and `grace` are the seconds until a lock is complete, and until it is lost.
    fn tick(&mut self, aim: Aim, time: f32, grace: f32, dt: f32) {
        self.aim = aim;
        if aim == Aim::Clear {
            self.away = 0.0;
            let share = match self.lock {
                Lock::Locked => return,
                Lock::Acquiring(share) => share,
                Lock::Selected | Lock::Lost => 0.0,
            } + dt / time;
            self.lock = if share < 1.0 {
                Lock::Acquiring(share)
            } else {
                Lock::Locked
            };
            return;
        }
        // For a moment nothing is lost, and nothing is gained either. Without avionics there is nothing to keep.
        self.away += dt;
        if self.away >= grace || aim == Aim::Blind {
            self.lock = match self.lock {
                Lock::Locked | Lock::Lost => Lock::Lost,
                Lock::Selected | Lock::Acquiring(_) => Lock::Selected,
            };
        }
    }
}

/// The player and everybody who might be a target.
#[derive(SystemParam)]
pub struct Field<'w, 's> {
    tuning: Res<'w, Tuning>,
    player:
        Single<'w, 's, (&'static FlightState, &'static Team, &'static DamageState), With<Player>>,
    others: Query<
        'w,
        's,
        (
            Entity,
            &'static Team,
            &'static DamageState,
            &'static Transform,
            Option<&'static FlightState>,
        ),
    >,
}

impl Field<'_, '_> {
    /// Where the enemy is, if it may be chosen: on the other side, alive and in range.
    fn enemy(&self, entity: Entity) -> Option<Vec3> {
        let (flight, side, _) = *self.player;
        let (_, team, health, place, other) = self.others.get(entity).ok()?;
        let position = combat::position(place, other);
        let near = flight.position.distance(position) <= self.tuning.combat.target_range;
        (team != side && health.alive() && near).then_some(position)
    }

    /// All of them, the most useful first: those ahead before the rest, near before far.
    fn candidates(&self) -> Vec<Entity> {
        let (flight, ..) = *self.player;
        let mut all: Vec<_> = self
            .others
            .iter()
            .filter_map(|(entity, ..)| {
                let way = self.enemy(entity)? - flight.position;
                let behind = off_nose(flight, way) > AHEAD.to_radians();
                Some((behind, way.length(), entity))
            })
            .collect();
        // At the same distance always the same order.
        all.sort_by(|a, b| {
            let side = a.0.cmp(&b.0);
            side.then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2))
        });
        all.into_iter().map(|(.., entity)| entity).collect()
    }
}

/// Angle between the flight path and this way, in radians. The drawn attitude has no part in it.
fn off_nose(flight: &FlightState, way: Vec3) -> f32 {
    flight.forward().angle_between(way)
}

/// The button. In `Update`, because a press lasts one frame, and that may hold no tick or many.
pub fn switch(actions: Res<Actions>, field: Field, mut targeting: ResMut<Targeting>) {
    if actions.next_target {
        targeting.next(&field.candidates());
    }
}

/// Keeps the lock up to date. A target that is destroyed or has left the range is replaced at once by
/// the best one left. If there is none, nobody is chosen until the player asks again.
pub fn track(
    time: Res<Time>,
    terrain: Res<Terrain>,
    field: Field,
    rack: Single<&Rack, With<Player>>,
    mut targeting: ResMut<Targeting>,
) {
    let (flight, _, health) = *field.player;
    if !health.alive() {
        targeting.set_if_neq(default());
        return;
    }
    let Some(target) = targeting.target else {
        return;
    };
    let Some(position) = field.enemy(target) else {
        *targeting = default();
        targeting.next(&field.candidates());
        return;
    };
    // The lock went with the last missile, and nothing is left that could build up another one.
    let Some((kind, _)) = rack.selected() else {
        return;
    };
    let missile = field.tuning.profiles.missile(kind);
    let avionics = health.output(Part::Avionics, &field.tuning.combat);
    let way = position - flight.position;
    let ground = |p: Vec3| p.y < terrain.height(p.x, p.z);
    let aim = if avionics <= 0.0 {
        Aim::Blind
    } else if off_nose(flight, way) > missile.lock_angle.to_radians() {
        Aim::Aside
    } else if way.length() > missile.lock_range {
        Aim::Far
    } else if first_contact(flight.position, position, ground).is_some() {
        Aim::Hidden
    } else {
        Aim::Clear
    };
    let grace = field.tuning.combat.lock_grace;
    // Half of the avionics need twice as long. Without any the time does not matter.
    let time_needed = missile.lock_time / avionics.max(0.01);
    targeting.tick(aim, time_needed, grace, time.delta_secs());
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{
        GameState,
        aircraft::Aircraft,
        combat::{
            TestTargets,
            tests::{Fight, PLACE},
        },
        profile::{MissileProfile, count},
        terrain::Terrain,
    };

    const FRAME_RATES: [f64; 5] = [8.0, 30.0, 60.0, 144.0, 240.0];

    /// Where the player is after `range` or a restart, heading north.
    pub const START: Vec3 = Vec3::new(PLACE.x, PLACE.y, PLACE.z + 1200.0);

    /// The game with its test target 1200 m straight ahead. In every tick it is checked that nobody can
    /// lock on anything but a living enemy.
    pub fn range() -> Fight {
        let mut fight = Fight::new();
        fight.game.app.add_systems(
            FixedUpdate,
            (|targeting: Res<Targeting>, all: Query<(&Team, &DamageState)>| {
                if let Some((target, _)) = targeting.state() {
                    let (team, health) = all.get(target).expect("the target exists");
                    assert!(*team == Team::Enemy && health.alive());
                }
            })
            .after(track),
        );
        fight.game.place(START, 0.0, 190.0);
        fight
    }

    impl Fight {
        pub fn targeting(&self) -> &Targeting {
            self.game.app.world().resource::<Targeting>()
        }

        fn lock(&self) -> Option<Lock> {
            self.targeting().state().map(|(_, lock)| lock)
        }

        /// Presses the button and says who is chosen then.
        fn press(&mut self) -> Option<Entity> {
            self.game.tap(KeyCode::KeyK);
            self.targeting().state().map(|(target, _)| target)
        }

        pub fn lock_on(&mut self) -> Entity {
            let target = self.press().expect("somebody to choose");
            self.game.fly(1.0);
            assert_eq!(self.targeting().locked(), Some(target));
            target
        }

        /// Puts the target this many degrees beside the flight path and lets half a second pass.
        fn aim_beside(&mut self, target: Entity, degrees: f32, distance: f32) -> Lock {
            self.game.place(START, 0.0, 190.0);
            let way = Quat::from_rotation_y(-degrees.to_radians()) * Vec3::NEG_Z * distance;
            // Where the player will be half way through.
            self.put(target, START + Vec3::NEG_Z * 48.0 + way);
            self.game.fly(0.5);
            self.lock().unwrap()
        }
    }

    #[test]
    fn switching_goes_through_all_living_enemies_in_range_and_nobody_else() {
        let place =
            |x: f32, y: f32, z: f32| Transform::from_translation(START + Vec3::new(x, y, z));
        let targets = vec![
            (Team::Enemy, place(0.0, 0.0, 900.0)),       // 3: behind, near
            (Team::Player, place(0.0, 0.0, -400.0)),     // own side, nearest of all
            (Team::Enemy, place(0.0, 0.0, -2500.0)),     // 2: ahead, far
            (Team::Enemy, place(0.0, 0.0, -9000.0)),     // out of range
            (Team::Enemy, place(-1500.0, 50.0, 0.0)),    // 4: beside
            (Team::Enemy, place(300.0, 100.0, -1000.0)), // 1: ahead, near
        ];
        let order = [5, 2, 0, 4].map(|i: usize| targets[i].1.translation);
        let mut fight = range();
        *fight.game.app.world_mut().resource_mut::<TestTargets>() = TestTargets(targets);
        // The same after every restart, although the entities are others each time.
        for round in 0..5 {
            fight.game.tap(KeyCode::KeyR);
            fight.game.place(START, 0.0, 190.0);
            // Destroyed, but still there.
            let wreck = fight.spawn_at(Team::Enemy, START + Vec3::NEG_Z * 600.0);
            let world = fight.game.app.world_mut();
            world.get_mut::<DamageState>(wreck).unwrap().destroy();

            assert_eq!(fight.targeting(), &default(), "nobody is chosen by itself");
            let mut chosen = Vec::new();
            for _ in 0..10 {
                let target = fight.press().unwrap();
                let world = fight.game.app.world();
                chosen.push(world.get::<Transform>(target).unwrap().translation);
            }
            assert_eq!(chosen[..4], order, "round {round}");
            for four in chosen.windows(4) {
                assert!(order.iter().all(|place| four.contains(place)), "{four:?}");
            }
            fight.game.app.world_mut().despawn(wreck);
        }
    }

    #[test]
    fn everybody_has_a_turn_even_if_they_keep_changing_places() {
        let mut fight = range();
        let mut all = vec![fight.enemy()];
        for _ in 0..4 {
            all.push(fight.spawn_at(Team::Enemy, PLACE));
        }
        for round in 0..6 {
            let mut chosen = Vec::new();
            for step in 0..all.len() {
                // Whoever was chosen last is the nearest now, the first candidate of all.
                for (i, &enemy) in all.iter().enumerate() {
                    let near = chosen.last() == Some(&enemy);
                    let distance = if near {
                        300.0
                    } else {
                        500.0 + 100.0 * i as f32
                    };
                    let position = fight.game.flight().position;
                    fight.put(enemy, position + Vec3::NEG_Z * distance);
                }
                chosen.push(fight.press().unwrap());
                assert_eq!(chosen.len(), step + 1);
            }
            chosen.sort();
            chosen.dedup();
            assert_eq!(chosen.len(), all.len(), "round {round}");
        }
    }

    #[test]
    fn at_the_same_distance_the_order_stays_the_same() {
        let orders: Vec<Vec<Entity>> = (0..2)
            .map(|_| {
                let mut fight = range();
                for _ in 0..3 {
                    fight.spawn_at(Team::Enemy, PLACE);
                }
                (0..8).map(|_| fight.press().unwrap()).collect()
            })
            .collect();
        assert_eq!(orders[0], orders[1]);
        assert_eq!(orders[0][..4], orders[0][4..]);
    }

    /// The missiles of the player in the order of the button, from the first one on.
    fn kinds() -> Vec<MissileProfile> {
        let tuning = Tuning::default();
        let kinds = count(&tuning.profile(Aircraft::F14).slots).into_iter();
        kinds
            .map(|(kind, _)| tuning.profiles.missile(kind).clone())
            .collect()
    }

    #[test]
    fn each_missile_takes_its_own_time_to_lock_on_at_every_frame_rate() {
        #[derive(Resource, Default)]
        struct Ticks(Vec<Lock>);
        let all = FRAME_RATES.map(|fps| kinds().into_iter().enumerate().map(move |k| (fps, k)));
        for (fps, (number, kind)) in all.into_iter().flatten() {
            let mut fight = range();
            fight.game.fps = fps;
            for _ in 0..number {
                fight.game.tap(KeyCode::KeyN);
            }
            fight.game.app.init_resource::<Ticks>().add_systems(
                FixedUpdate,
                (|targeting: Res<Targeting>, mut ticks: ResMut<Ticks>| {
                    ticks.0.extend(targeting.state().map(|(_, lock)| lock));
                })
                .after(track),
            );
            fight.press();
            assert_eq!(fight.lock(), Some(Lock::Selected));
            assert_eq!(fight.targeting().locked(), None);
            fight.game.fly(2.5);
            let ticks = &fight.game.app.world().resource::<Ticks>().0;
            let building = ticks
                .iter()
                .take_while(|l| matches!(l, Lock::Acquiring(_)))
                .count();
            // The last tick completes the lock.
            let expected = kind.lock_time * 120.0;
            assert!(
                (-1.6..0.6).contains(&(building as f32 - expected)),
                "{fps} FPS, {}: {building} ticks",
                kind.id
            );
            assert!(ticks[building..].iter().all(|l| *l == Lock::Locked));
            let shares: Vec<_> = ticks[..building]
                .iter()
                .map(|l| match l {
                    Lock::Acquiring(share) => *share,
                    _ => unreachable!(),
                })
                .collect();
            assert!(shares.windows(2).all(|pair| pair[0] < pair[1]));
            assert!(shares[0] < 0.02 && *shares.last().unwrap() < 1.0);
        }
    }

    #[test]
    fn only_what_is_in_front_and_near_enough_for_this_missile_can_be_locked() {
        let mut fight = range();
        let target = fight.press().unwrap();
        for (number, kind) in kinds().into_iter().enumerate() {
            if number > 0 {
                fight.game.tap(KeyCode::KeyN);
            }
            let (angle, range) = (kind.lock_angle, kind.lock_range);
            for (degrees, distance, aim) in [
                (0.0, 1000.0, Aim::Clear),
                (angle - 2.0, 1000.0, Aim::Clear),
                (2.0 - angle, 1000.0, Aim::Clear),
                (angle + 2.0, 1000.0, Aim::Aside),
                (-angle - 2.0, 1000.0, Aim::Aside),
                (90.0, 1000.0, Aim::Aside),
                (180.0, 1000.0, Aim::Aside),
                (0.0, range - 100.0, Aim::Clear),
                (0.0, range + 100.0, Aim::Far),
                // First it has to be turned to.
                (180.0, range + 100.0, Aim::Aside),
            ] {
                // Out of the aim first, so every case begins from nothing.
                fight.aim_beside(target, 180.0, 1000.0);
                let lock = fight.aim_beside(target, degrees, distance);
                let what = format!("{}, {degrees} degrees, {distance} m: {lock:?}", kind.id);
                assert_eq!(fight.targeting().aim(), aim, "{what}");
                let building = matches!(lock, Lock::Acquiring(_));
                assert_eq!(building, aim == Aim::Clear, "{what}");
                assert_eq!(fight.targeting().locked(), None, "{what}");
            }
        }

        // The ground between them: the target is in a valley below the plain.
        fight.aim_beside(target, 180.0, 1000.0);
        fight.game.app.insert_resource(Terrain::flat(300.0));
        fight.game.place(START, 0.0, 190.0);
        fight.put(target, START + Vec3::new(0.0, -150.0, -1500.0));
        fight.game.fly(0.5);
        assert_eq!(fight.lock(), Some(Lock::Selected));
        assert_eq!(fight.targeting().aim(), Aim::Hidden);
    }

    #[test]
    fn another_missile_begins_without_a_lock() {
        for fps in FRAME_RATES {
            let mut fight = range();
            let target = fight.lock_on();
            fight.game.fps = fps;
            // In the same frame, even if that holds no tick, so the next press cannot use the old lock.
            fight.game.tap(KeyCode::KeyN);
            assert_eq!(fight.targeting().locked(), None, "{fps} FPS");
            assert_eq!(fight.targeting().state().unwrap().0, target);
            fight.game.tap(KeyCode::KeyL);
            assert_eq!(fight.missiles_flying(), 0, "{fps} FPS");
            fight.game.fly(1.5);
            assert_eq!(fight.targeting().locked(), Some(target), "{fps} FPS");
        }

        // The last one of its kind takes the lock along, and the last one of all leaves none behind.
        let mut fight = range();
        fight.every_missile(|missile| {
            (missile.damage, missile.cooldown, missile.lock_time) = (1.0, 0.0, 0.3);
        });
        fight.lock_on();
        let mut kinds = kinds().len();
        while kinds > 0 {
            let rack = |fight: &Fight| {
                let rack = fight.game.app.world().get::<Rack>(fight.player).unwrap();
                rack.selected()
            };
            let before = rack(&fight).unwrap();
            fight.game.tap(KeyCode::KeyL);
            let after = rack(&fight);
            if after.is_some_and(|(kind, _)| kind == before.0) {
                assert!(fight.targeting().locked().is_some());
            } else {
                kinds -= 1;
                assert_eq!(fight.targeting().locked(), None);
                fight.game.fly(0.4);
                assert_eq!(fight.targeting().locked().is_some(), after.is_some());
            }
        }
        assert_eq!(
            fight.lock(),
            Some(Lock::Selected),
            "nothing to lock on with"
        );

        // With only one kind left there is no other to choose, and the lock stays.
        let mut fight = range();
        let tuning = Tuning::default();
        let first = &tuning.profile(Aircraft::F14).slots[..2];
        let player = fight.player;
        let few = Rack::new(first, 2);
        fight.game.app.world_mut().entity_mut(player).insert(few);
        let target = fight.lock_on();
        fight.game.tap(KeyCode::KeyN);
        assert_eq!(fight.targeting().locked(), Some(target));
    }

    #[test]
    fn a_moment_outside_the_aim_is_forgiven_a_longer_one_is_not() {
        const TICK: f32 = 1.0 / 120.0;
        let grace = Tuning::default().combat.lock_grace;
        let after = |mut targeting: Targeting, inside: bool, ticks: usize| {
            let aim = if inside { Aim::Clear } else { Aim::Aside };
            for _ in 0..ticks {
                targeting.tick(aim, 0.8, grace, TICK);
            }
            targeting
        };
        let chosen = Targeting {
            target: Some(Entity::PLACEHOLDER),
            ..default()
        };
        // 0.25 s are 30 ticks.
        let locked = after(chosen.clone(), true, 100);
        assert_eq!(locked.locked(), chosen.target);
        let brief = after(locked.clone(), false, 28);
        assert_eq!(brief.locked(), chosen.target);
        // Back in time, the count begins again.
        let back = after(after(brief, true, 1), false, 28);
        assert_eq!(back.locked(), chosen.target);

        let lost = after(locked, false, 32);
        assert_eq!((lost.lock, lost.locked()), (Lock::Lost, None));
        assert_eq!(after(lost.clone(), false, 500).lock, Lock::Lost);
        let again = after(lost, true, 1);
        assert!(matches!(again.lock, Lock::Acquiring(share) if share < 0.02));
        assert_eq!(after(again, true, 97).lock, Lock::Locked);

        // A lock that is not complete yet waits, and then begins again as well.
        let half = after(chosen, true, 48);
        let waiting = after(half.clone(), false, 28);
        assert_eq!(waiting.lock, half.lock);
        assert_eq!(after(waiting, false, 4).lock, Lock::Selected);
    }

    #[test]
    fn another_target_begins_without_a_lock_and_the_only_one_keeps_it() {
        let mut fight = range();
        let first = fight.lock_on();
        assert_eq!(fight.press(), Some(first));
        assert_eq!(fight.targeting().locked(), Some(first));

        let second = fight.spawn_at(Team::Enemy, PLACE + Vec3::X * 100.0);
        assert_eq!(fight.press(), Some(second));
        assert_eq!(fight.lock(), Some(Lock::Selected));
        fight.game.fly(0.5);
        assert!(matches!(fight.lock(), Some(Lock::Acquiring(_))));
        // Half a lock is not carried back to the first one.
        assert_eq!(fight.press(), Some(first));
        assert_eq!(fight.lock(), Some(Lock::Selected));
        // Held down it is one press.
        fight.game.hold(&[KeyCode::KeyG]);
        fight.game.fly(1.0);
        assert_eq!(fight.targeting().locked(), Some(second));
    }

    #[test]
    fn a_target_that_is_gone_is_replaced_once() {
        type End = fn(&mut Fight, Entity);
        let ends: [(&str, End); 4] = [
            ("destroyed", |fight, target| {
                fight.request(fight.player, Team::Player, target, 500.0);
            }),
            ("despawned", |fight, target| {
                fight.game.app.world_mut().despawn(target);
            }),
            ("no health left", |fight, target| {
                let world = fight.game.app.world_mut();
                world.get_mut::<DamageState>(target).unwrap().destroy();
            }),
            ("out of range", |fight, target| {
                fight.put(target, PLACE + Vec3::NEG_Z * 9000.0);
            }),
        ];
        for (how, end) in ends {
            for fps in FRAME_RATES {
                let mut fight = range();
                let first = fight.lock_on();
                let far = fight.spawn_at(Team::Enemy, START + Vec3::new(900.0, 0.0, -3000.0));
                let near = fight.spawn_at(Team::Enemy, START + Vec3::new(100.0, 0.0, -1500.0));
                fight.game.fps = fps;
                end(&mut fight, first);
                // Until the next tick has run.
                fight.game.frames(3);
                let (target, lock) = fight.targeting().state().unwrap();
                assert_eq!(target, near, "{how}, {fps} FPS: the best one left");
                assert_ne!(lock, Lock::Locked, "{how}, {fps} FPS");

                for enemy in [near, far] {
                    fight.game.app.world_mut().despawn(enemy);
                }
                fight.game.frames(3);
                assert_eq!(fight.targeting(), &default(), "{how}, {fps} FPS");
                // Somebody new is not chosen without being asked for.
                let new = fight.spawn_at(Team::Enemy, PLACE);
                fight.game.fly(0.5);
                assert_eq!(fight.targeting(), &default(), "{how}, {fps} FPS");
                assert_eq!(fight.press(), Some(new));
            }
        }
    }

    #[test]
    fn a_pause_holds_the_lock_as_it_is() {
        let mut fight = range();
        let first = fight.press().unwrap();
        fight.spawn_at(Team::Enemy, PLACE + Vec3::X * 100.0);
        fight.game.fly(0.4);
        fight.game.tap(KeyCode::Escape);
        assert_eq!(fight.game.state(), GameState::Paused);
        let before = fight.targeting().clone();
        assert!(matches!(before.lock, Lock::Acquiring(_)));
        fight.game.fly(3.0);
        assert_eq!(fight.press(), Some(first), "nothing is chosen in a pause");
        assert_eq!(fight.targeting(), &before);
        fight.game.tap(KeyCode::Escape);
        fight.game.fly(0.1);
        assert_eq!(fight.targeting().locked(), None);
        fight.game.fly(0.3);
        assert_eq!(fight.targeting().locked(), Some(first));

        // The moment outside the aim does not pass either.
        fight.game.place(START, 3.0, 190.0);
        fight.game.fly(0.1);
        fight.game.tap(KeyCode::Escape);
        fight.game.fly(3.0);
        assert_eq!(fight.targeting().locked(), Some(first));
        fight.game.tap(KeyCode::Escape);
        fight.game.fly(0.3);
        assert_eq!(fight.lock(), Some(Lock::Lost));
    }

    #[test]
    fn restart_crash_and_loss_leave_no_target() {
        for fps in FRAME_RATES {
            let mut fight = range();
            fight.lock_on();
            fight.game.fps = fps;
            fight.game.tap(KeyCode::KeyR);
            assert_eq!(fight.targeting(), &default(), "restart at {fps} FPS");
            fight.game.fly(0.5);
            assert_eq!(fight.targeting(), &default(), "restart at {fps} FPS");

            // Shot down with a complete lock.
            fight.game.fps = 60.0;
            fight.game.place(START, 0.0, 190.0);
            let target = fight.lock_on();
            fight.game.fps = fps;
            fight.request(target, Team::Enemy, fight.player, 500.0);
            fight.game.frames(3);
            assert_eq!(fight.game.state(), GameState::Crashed);
            assert_eq!(fight.targeting(), &default(), "shot down at {fps} FPS");
            assert_eq!(fight.press(), None, "a wreck chooses nobody");
        }
        let mut fight = range();
        fight.lock_on();
        fight.game.crash();
        assert_eq!(fight.targeting(), &default());
        fight.game.tap(KeyCode::KeyR);
        fight.game.fly(0.2);
        assert_eq!(fight.targeting(), &default());
        assert!(fight.press().is_some());
    }
}
