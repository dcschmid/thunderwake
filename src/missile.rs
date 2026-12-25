//! Guided missiles, the second weapon: few, slow to reload, and only for a locked target. They are a
//! game rule and no model of real ones.
//!
//! `launch` answers the button, `enemies_launch` does the same for enemies, and `fly` moves the missiles in
//! every tick between `cannon::fly_shots` and `combat::apply_damage`. Like a shot, a missile never changes
//! health itself, it writes a `DamageRequest`. What it looks like is up to `effects::draw_missiles`.
//!
//! What an aircraft has left is its `Rack` and nothing else. The missiles that are seen on it only follow, see
//! `stores::hang`.

use bevy::prelude::*;

use crate::{
    cannon::{Scenery, entry},
    combat::{self, DamageRequest, HitRadius, Source, Team},
    config::{CombatTuning, FlightTuning, Tuning},
    damage::{DamageState, Part, Spot},
    decoy::Decoy,
    encounter::Encounter,
    enemy::Pilot,
    flight::{FlightState, Player},
    input::Actions,
    profile::{self, MissileId, Profiles, Slot},
    target::Targeting,
};

/// Missiles start this far below the aircraft centre, clear of the belly.
const DROP: f32 = 2.5;
/// A missile that was fooled explodes this close to the burst.
const BURST: f32 = 15.0;

/// The missiles an aircraft still carries, slot by slot.
#[derive(Component, Clone, PartialEq, Debug)]
pub struct Rack {
    /// In the order in which they leave.
    slots: Vec<Slot>,
    /// What the button launches: always a kind that is still there, `None` when everything is gone.
    selected: Option<MissileId>,
    /// Seconds until the next one may leave, whatever is selected.
    cooldown: f32,
}

/// What the button would do now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Readiness {
    Empty,
    /// The weapon system has failed.
    Blocked,
    Reloading,
    NoLock,
    Ready,
}

impl Rack {
    /// The slots of a profile, but not more than so many missiles. The other slots are empty.
    pub fn new(slots: &[Slot], most: u32) -> Self {
        let mut slots = slots.to_vec();
        let loaded = slots.iter_mut().filter(|slot| slot.missile.is_some());
        for slot in loaded.skip(most as usize) {
            slot.missile = None;
        }
        let mut rack = Self {
            slots,
            selected: None,
            cooldown: 0.0,
        };
        rack.switch();
        rack
    }

    pub fn slots(&self) -> &[Slot] {
        &self.slots
    }

    /// Of all kinds together.
    pub fn left(&self) -> u32 {
        self.slots.iter().flat_map(|slot| slot.missile).count() as u32
    }

    /// The kind that leaves next, and how many of it are left.
    pub fn selected(&self) -> Option<(MissileId, u32)> {
        let mut kinds = profile::count(&self.slots).into_iter();
        kinds.find(|(kind, _)| Some(*kind) == self.selected)
    }

    /// Selects the next kind that is still there, or the first one if the selected kind is used up.
    fn switch(&mut self) {
        let kinds = profile::count(&self.slots);
        let now = kinds.iter().position(|(k, _)| Some(*k) == self.selected);
        let next = now.map_or(0, |now| (now + 1) % kinds.len());
        self.selected = kinds.get(next).map(|(kind, _)| *kind);
    }

    /// Both the launch and the instruments ask this, so they cannot disagree. `damage` is that of the aircraft.
    pub fn readiness(&self, locked: bool, damage: &DamageState, t: &CombatTuning) -> Readiness {
        if self.selected.is_none() {
            Readiness::Empty
        } else if damage.output(Part::WeaponSystem, t) <= 0.0 {
            Readiness::Blocked
        } else if self.cooldown > 0.0 {
            Readiness::Reloading
        } else if !locked {
            Readiness::NoLock
        } else {
            Readiness::Ready
        }
    }

    /// Takes one of the selected kind out of its slot. It starts below the aircraft and with its speed.
    fn launch(
        &mut self,
        (owner, team): (Entity, Team),
        target: Entity,
        flight: &FlightState,
        f: &FlightTuning,
        profiles: &Profiles,
    ) -> Option<impl Bundle + use<>> {
        let weapon = self.selected?;
        let mut slots = self.slots.iter_mut();
        let slot = slots.find(|slot| slot.missile == Some(weapon))?;
        slot.missile = None;
        let hung = flight.rotation(f) * slot.at;
        if slots.all(|slot| slot.missile != Some(weapon)) {
            self.switch();
        }
        let t = profiles.missile(weapon);
        self.cooldown = t.cooldown;
        let right = Vec3::new(flight.heading.cos(), 0.0, flight.heading.sin());
        let below = -right.cross(flight.forward()) * DROP;
        let position = flight.position + below;
        Some((
            Missile {
                owner,
                team,
                weapon,
                target: Some(target),
                lure: None,
                position,
                direction: flight.forward(),
                speed: flight.speed,
                age: 0.0,
                remaining: t.lifetime,
                seen_from: hung - below,
            },
            Transform::from_translation(position),
            Visibility::default(),
        ))
    }
}

#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub struct Missile {
    owner: Entity,
    team: Team,
    weapon: MissileId,
    /// The one it was launched at, and the only one it can hit. `None` once it has lost it.
    target: Option<Entity>,
    /// The burst it flies to since it was fooled. Then it has no target any more.
    lure: Option<Entity>,
    pub position: Vec3,
    /// Length 1.
    pub direction: Vec3,
    pub speed: f32,
    /// Seconds since the launch.
    age: f32,
    /// Seconds until it disappears.
    remaining: f32,
    /// From `position` at the launch to the slot on the drawn aircraft. Only for the eye.
    pub seen_from: Vec3,
}

impl Missile {
    pub fn team(&self) -> Team {
        self.team
    }

    pub fn weapon(&self) -> MissileId {
        self.weapon
    }

    pub fn age(&self) -> f32 {
        self.age
    }

    /// Whether it is still after this one. Ask here for a warning: a missile that was fooled is none.
    pub fn chases(&self, target: Entity) -> bool {
        self.target == Some(target)
    }
}

#[cfg(test)]
impl Missile {
    pub fn test(team: Team, target: Entity, position: Vec3, velocity: Vec3) -> Self {
        let (direction, speed) = velocity.normalize_and_length();
        Self {
            owner: Entity::PLACEHOLDER,
            team,
            weapon: MissileId::FIRST,
            target: Some(target),
            lure: None,
            position,
            direction,
            speed,
            age: 0.0,
            remaining: 8.0,
            seen_from: Vec3::ZERO,
        }
    }
}

/// A missile has exploded: at its target, at the ground, in flares, or by itself because it has lost its
/// target or its time was up. Only for the eye, the damage is a `Hit`.
#[derive(Message, Clone, Copy, Debug)]
pub struct Impact {
    pub position: Vec3,
}

/// The button. In `Update`, because a press lasts one frame, and that may hold no tick or many. Only a
/// missile that really leaves is taken from the rack. After a crash the state is no longer `Flying`,
/// and a wreck has no lock either.
pub fn launch(
    mut commands: Commands,
    actions: Res<Actions>,
    tuning: Res<Tuning>,
    mut targeting: ResMut<Targeting>,
    player: Single<(Entity, &FlightState, &Team, &DamageState, &mut Rack), With<Player>>,
) {
    let (owner, flight, &team, damage, mut rack) = player.into_inner();
    let locked = targeting.locked().is_some();
    let ready = rack.readiness(locked, damage, &tuning.combat) == Readiness::Ready;
    if let Some(target) = targeting.locked().filter(|_| actions.launch && ready) {
        let (f, profiles, kind) = (&tuning.flight, &tuning.profiles, rack.selected);
        if let Some(missile) = rack.launch((owner, team), target, flight, f, profiles) {
            commands.spawn(missile);
        }
        // It was the last one of its kind.
        if rack.selected != kind {
            targeting.begin_again();
        }
    }
}

/// The other button. Pressed together with the first, what was selected before still leaves.
pub fn switch(
    actions: Res<Actions>,
    mut rack: Single<&mut Rack, With<Player>>,
    mut targeting: ResMut<Targeting>,
) {
    if actions.next_weapon {
        let kind = rack.selected;
        rack.switch();
        if rack.selected != kind {
            targeting.begin_again();
        }
    }
}

/// The attack of an enemy with a missile, after its warning. When it may begin is decided in `enemy::think`.
pub fn enemies_launch(
    mut commands: Commands,
    tuning: Res<Tuning>,
    player: Single<Entity, With<Player>>,
    mut enemies: Query<(Entity, &Pilot, &FlightState, &Team, &DamageState, &mut Rack)>,
) {
    for (owner, pilot, flight, &team, damage, mut rack) in &mut enemies {
        let ready = rack.readiness(true, damage, &tuning.combat) == Readiness::Ready;
        if pilot.launches() && ready {
            let (f, profiles) = (&tuning.enemy_flight, &tuning.profiles);
            if let Some(missile) = rack.launch((owner, team), *player, flight, f, profiles) {
                commands.spawn(missile);
            }
        }
    }
}

/// Steers each missile towards its target, never faster than it can turn, and moves it. One that has
/// lost its target, because that is gone or lies behind it, flies straight on for a moment and
/// explodes there without doing any harm. It never looks for another one. Only flares and chaff can lure it away, for good.
pub fn fly(
    mut commands: Commands,
    time: Res<Time>,
    tuning: Res<Tuning>,
    scenery: Scenery,
    encounter: Option<Res<Encounter>>,
    targets: Query<(
        &Team,
        &DamageState,
        &HitRadius,
        &Transform,
        Option<&FlightState>,
    )>,
    mut decoys: Query<(Entity, &mut Decoy)>,
    mut racks: Query<&mut Rack>,
    mut missiles: Query<(Entity, &mut Missile)>,
    mut requests: MessageWriter<DamageRequest>,
    mut impacts: MessageWriter<Impact>,
) {
    let dt = time.delta_secs();
    let (t, e) = (&tuning.combat, &tuning.enemy);
    // After the last enemy its missiles let go of the player as well.
    let decided = encounter.is_some_and(|encounter| encounter.over());
    for mut rack in &mut racks {
        rack.cooldown = (rack.cooldown - dt).max(0.0);
    }
    for (entity, mut missile) in &mut missiles {
        let weapon = tuning.profiles.missile(missile.weapon);
        // The same weapon for both sides, but how dangerous it is to the player is a question of difficulty.
        let (speed, turn, damage) = match missile.team {
            Team::Player => (1.0, 1.0, 1.0),
            Team::Enemy => (e.launch_speed, e.launch_turn_rate, e.launch_damage),
        };
        let (top_speed, turn_rate) = (weapon.speed * speed, weapon.turn_rate * turn);
        let (damage, source) = (weapon.damage * damage, Source::Missile(weapon.role));
        let from = missile.position;
        if let Some(target) = missile.target
            && let Some(burst) = decoys
                .iter_mut()
                .find_map(|(burst, mut decoy)| decoy.lures(target, from, t).then_some(burst))
        {
            missile.target = None;
            missile.lure = Some(burst);
        }
        let target = missile.target.and_then(|target| {
            let (team, health, radius, place, flight) = targets.get(target).ok()?;
            let centre = combat::position(place, flight);
            let ahead = missile.direction.dot(centre - from) > -radius.0;
            let hunted = !(decided && missile.team == Team::Enemy);
            (hunted && *team != missile.team && health.alive() && ahead).then_some((
                target,
                centre,
                radius.0 + weapon.reach,
            ))
        });
        let lure = missile.lure.and_then(|burst| {
            let decoy = decoys.get(burst).ok()?.1;
            let ahead = missile.direction.dot(decoy.position - from) > -BURST;
            ahead.then_some((decoy.position, decoy.owner))
        });
        let goal = target.map(|(_, centre, _)| centre);
        if let Some(centre) = goal.or(lure.map(|(place, _)| place)) {
            let wanted = (centre - from).normalize_or(missile.direction);
            let most = turn_rate.to_radians() * dt;
            missile.direction = missile.direction.rotate_towards(wanted, most).normalize();
        } else if missile.target.take().or(missile.lure.take()).is_some() {
            missile.remaining = missile.remaining.min(t.missile_linger);
        }
        // Launched by something faster, it stays as fast.
        if missile.speed < top_speed {
            missile.speed = (missile.speed + weapon.acceleration * dt).min(top_speed);
        }
        let way = missile.direction * missile.speed * dt;
        missile.position += way;
        missile.age += dt;
        missile.remaining -= dt;

        let hit = target
            .and_then(|(target, centre, radius)| Some((entry(from, way, centre, radius)?, target)));
        let wall = scenery.contact(from, way);
        if let Some((share, target)) = hit
            && wall.is_none_or(|wall| share <= wall)
        {
            requests.write(DamageRequest {
                attacker: missile.owner,
                team: missile.team,
                target,
                source,
                spot: Spot::At(from + way * share),
                amount: damage,
            });
        }
        // It explodes in the burst. Whoever has released that at the last moment is still close to it.
        let fooled = lure
            .and_then(|(place, owner)| Some((entry(from, way, place, BURST)?, owner)))
            .filter(|(share, _)| wall.is_none_or(|wall| *share <= wall));
        if let Some((share, owner)) = fooled
            && let Ok((.., place, flight)) = targets.get(owner)
        {
            let gap = combat::position(place, flight).distance(from + way * share);
            let amount = (damage * (1.0 - gap / t.missile_blast)).round();
            if amount > 0.0 {
                requests.write(DamageRequest {
                    attacker: missile.owner,
                    team: missile.team,
                    target: owner,
                    source,
                    spot: Spot::At(from + way * share),
                    amount,
                });
            }
        }
        let end = [
            hit.map(|(share, _)| share),
            fooled.map(|(share, _)| share),
            wall,
            (missile.remaining <= 0.0).then_some(1.0),
        ];
        if let Some(share) = end.into_iter().flatten().min_by(f32::total_cmp) {
            impacts.write(Impact {
                position: from + way * share,
            });
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        GameState,
        aircraft::Aircraft,
        combat::tests::{Fight, PLACE},
        landmarks::Obstacle,
        target::tests::{START, range},
    };
    use KeyCode::*;

    const TICK: f32 = 1.0 / 120.0;
    const FRAME_RATES: [f64; 5] = [8.0, 30.0, 60.0, 144.0, 240.0];
    /// What the player carries.
    const FULL: u32 = 7;

    fn full() -> Rack {
        let tuning = Tuning::default();
        let rack = Rack::new(&tuning.profile(Aircraft::F14).slots, u32::MAX);
        assert_eq!(rack.left(), FULL);
        rack
    }

    /// Every tick of every missile, and when each was launched.
    #[derive(Resource, Default)]
    struct Flown {
        launches: Vec<(f64, Missile)>,
        ticks: Vec<Missile>,
        impacts: Vec<Vec3>,
    }

    /// The shooting range of the target tests, with a record of all missiles.
    fn missile_range() -> Fight {
        let mut fight = range();
        fight
            .game
            .app
            .init_resource::<Flown>()
            .add_observer(
                |new: On<Add<Missile>>,
                 time: Res<Time<Virtual>>,
                 missiles: Query<&Missile>,
                 mut flown: ResMut<Flown>| {
                    let missile = *missiles.get(new.entity).unwrap();
                    flown.launches.push((time.elapsed_secs_f64(), missile));
                },
            )
            .add_systems(
                FixedUpdate,
                (|missiles: Query<&Missile>,
                  mut impacts: MessageReader<Impact>,
                  mut flown: ResMut<Flown>| {
                    flown.ticks.extend(&missiles);
                    flown.impacts.extend(impacts.read().map(|i| i.position));
                })
                .after(fly),
            );
        fight
    }

    impl Fight {
        fn rack(&self) -> Rack {
            let rack = self.game.app.world().get::<Rack>(self.player);
            rack.unwrap().clone()
        }

        /// What the button would launch, and how many of it are left.
        fn selected(&self) -> Option<(String, u32)> {
            let tuning = self.game.app.world().resource::<Tuning>();
            let (kind, left) = self.rack().selected()?;
            Some((tuning.profiles.missile(kind).id.clone(), left))
        }

        fn missiles(&mut self) -> Vec<Missile> {
            let world = self.game.app.world_mut();
            world.query::<&Missile>().iter(world).copied().collect()
        }

        fn flown(&self) -> &Flown {
            self.game.app.world().resource::<Flown>()
        }

        /// A missile that nobody launched.
        fn throw(&mut self, missile: Missile) {
            let world = self.game.app.world_mut();
            world.spawn((missile, Transform::default(), Visibility::default()));
        }

        /// Presses the button, which must do nothing at all.
        fn refused(&mut self, why: &str) {
            let (rack, count) = (self.rack(), self.missiles().len());
            for key in [KeyL, KeyV] {
                self.game.tap(key);
                self.game.frames(1);
                assert_eq!(self.rack().slots, rack.slots, "{why}");
                assert_eq!(self.rack().selected, rack.selected, "{why}");
                assert_eq!(self.missiles().len(), count, "{why}");
            }
        }
    }

    #[test]
    fn a_launch_takes_exactly_one_missile_off_the_rack() {
        for fps in FRAME_RATES {
            for key in [KeyL, KeyV] {
                let mut fight = missile_range();
                fight.game.fps = fps;
                assert_eq!(fight.rack(), full());
                let target = fight.lock_on();
                let flight = fight.game.flight();
                fight.game.tap(key);
                assert_eq!(fight.rack().left(), FULL - 1, "{fps} FPS");
                assert_eq!(fight.missiles().len(), 1, "{fps} FPS");
                let launched = fight.flown().launches[0].1;
                assert_eq!(
                    (launched.owner, launched.team),
                    (fight.player, Team::Player)
                );
                assert_eq!(launched.target, Some(target));
                assert_eq!(launched.speed, flight.speed);
                assert!(launched.direction.distance(flight.forward()) < 1e-5);
                // Nothing is hit in the moment of the launch.
                assert!(fight.log().hits.is_empty());
                assert_eq!(fight.health(target), Some(100.0));
            }
        }
    }

    #[test]
    fn the_selected_kind_leaves_from_the_first_slot_that_has_it() {
        for fps in FRAME_RATES {
            let mut fight = missile_range();
            fight.game.fps = fps;
            fight.every_missile(|missile| missile.damage = 1.0);
            fight.missile().cooldown = 0.0;
            fight.lock_on();
            let kind = |name: &str, left: u32| Some((name.to_string(), left));
            assert_eq!(fight.selected(), kind("aim9", 2));
            for next in [("aim7", 3), ("aim54", 2), ("aim9", 2), ("aim7", 3)] {
                fight.game.tap(KeyN);
                fight.game.frames(1);
                assert_eq!(fight.selected(), kind(next.0, next.1), "{fps} FPS");
            }
            assert_eq!(fight.rack().slots, full().slots, "choosing costs nothing");
            fight.game.fly(1.5);
            fight.game.place(START, 0.0, 190.0);

            // Pressed together, the one that was announced leaves.
            fight.game.hold(&[KeyL, KeyN]);
            fight.game.frames(1);
            fight.game.release(&[KeyL, KeyN]);
            fight.game.frames(1);
            let launched = fight.flown().launches[0].1;
            let mut expected = full().slots;
            assert_eq!(expected[2].missile, Some(launched.weapon), "pylon_l");
            expected[2].missile = None;
            assert_eq!(fight.rack().slots, expected, "{fps} FPS");
            assert_eq!(fight.selected(), kind("aim54", 2));

            // Another kind does not reload faster.
            fight.refused("reloading");
            fight.game.tap(KeyN);
            fight.refused("still reloading");
            fight.game.tap(KeyN);
            for (slot, left) in [(3, 2), (4, 1)] {
                // Back to the start, or the target would be passed.
                fight.game.place(START, 0.0, 190.0);
                fight.game.fly(2.1);
                assert_eq!(fight.selected(), kind("aim7", left));
                fight.game.tap(KeyL);
                expected[slot].missile = None;
                assert_eq!(fight.rack().slots, expected, "{fps} FPS");
            }
            // The last one of a kind: the first kind that is still there follows, and the empty one never again.
            assert_eq!(fight.selected(), kind("aim9", 2));
            for next in [("aim54", 2), ("aim9", 2)] {
                fight.game.tap(KeyN);
                assert_eq!(fight.selected(), kind(next.0, next.1), "{fps} FPS");
                fight.game.frames(1);
            }
        }
    }

    #[test]
    fn choosing_works_only_in_flight_and_a_restart_begins_with_the_first_kind() {
        let mut fight = missile_range();
        let first = fight.selected();
        fight.game.tap(Escape);
        fight.game.tap(KeyN);
        assert_eq!(fight.selected(), first, "paused");
        fight.game.tap(Escape);
        fight.game.frames(1);
        assert_eq!(fight.selected(), first, "not made up for later");
        fight.game.hold(&[KeyN]);
        fight.game.fly(1.0);
        assert_eq!(fight.selected().unwrap().0, "aim7", "once per press");
        fight.game.release(&[KeyN]);
        fight.game.crash();
        let at_the_end = fight.selected();
        fight.game.tap(KeyN);
        assert_eq!(fight.selected(), at_the_end, "crashed");
        // Together with the restart it does not count for the new flight.
        fight.game.hold(&[KeyN, KeyR]);
        fight.game.frames(2);
        assert_eq!(fight.game.state(), GameState::Flying);
        assert_eq!(fight.rack(), full());

        // With nothing left there is nothing to choose.
        let player = fight.player;
        let mut world = fight.game.app.world_mut().entity_mut(player);
        *world.get_mut::<Rack>().unwrap() = Rack::new(&full().slots, 0);
        fight.game.release(&[KeyN, KeyR]);
        fight.game.tap(KeyN);
        assert_eq!(fight.selected(), None);
        let (new, t) = (fight.damage(fight.player), Tuning::default().combat);
        assert_eq!(fight.rack().readiness(true, &new, &t), Readiness::Empty);
        assert_eq!(fight.rack().slots().len(), FULL as usize);
    }

    #[test]
    fn a_missile_is_seen_leaving_its_slot() {
        for keys in [&[][..], &[KeyD], &[KeyS, KeyA]] {
            let mut fight = missile_range();
            fight.lock_on();
            fight.game.hold(keys);
            fight.game.frames(12);
            fight.game.tap(KeyL);
            let (flight, t) = (fight.game.flight(), Tuning::default());
            let missile = fight.flown().launches[0].1;
            let slot = flight.position + flight.rotation(&t.flight) * full().slots[0].at;
            let seen = missile.position + missile.seen_from;
            assert!(seen.distance(slot) < 1e-3, "{keys:?}");
        }
    }

    #[test]
    fn a_missile_starts_below_the_aircraft_whatever_that_does() {
        for keys in [&[][..], &[KeyS], &[KeyW], &[KeyD], &[KeyS, KeyA]] {
            let mut fight = missile_range();
            fight.lock_on();
            fight.game.hold(keys);
            fight.game.frames(12);
            // The launch is after the ticks of its frame.
            fight.game.tap(KeyL);
            let flight = fight.game.flight();
            let start = fight.flown().launches[0].1;
            let below = start.position - flight.position;
            assert!((below.length() - DROP).abs() < 1e-3, "{keys:?}");
            assert!(below.dot(flight.forward()).abs() < 1e-3, "{keys:?}");
            assert!(below.y < -0.8 * DROP, "{keys:?}: {below}");
        }
    }

    #[test]
    fn nothing_is_lost_when_no_missile_can_leave() {
        for fps in FRAME_RATES {
            let mut fight = missile_range();
            fight.game.fps = fps;
            fight.missile().cooldown = 1.5;
            fight.refused("nobody chosen");
            fight.game.tap(KeyK);
            fight.refused("still locking");
            fight.game.fly(1.0);
            let target = fight.targeting().locked().unwrap();
            fight.game.tap(Escape);
            fight.refused("paused");
            assert_eq!(fight.game.state(), GameState::Paused);
            fight.game.tap(Escape);
            fight.game.frames(1);
            assert!(fight.missiles().is_empty(), "not made up for later");

            fight.game.tap(KeyL);
            assert_eq!(fight.missiles().len(), 1);
            fight.refused("reloading");
            fight.game.tap(Escape);
            fight.game.fly(3.0);
            fight.game.tap(Escape);
            fight.game.frames(1);
            fight.refused("the pause does not reload");

            // To the side, out of the aim.
            fight.game.place(START, 1.5, 190.0);
            fight.game.fly(2.0);
            assert!(fight.targeting().state().is_some() && fight.missiles().is_empty());
            fight.refused("lock lost");
            assert_eq!(fight.rack().left(), FULL - 1);
            assert_eq!(fight.health(target), Some(60.0));

            // `crash` waits for 240 frames, which must be long enough to fall.
            fight.game.fps = fps.min(120.0);
            fight.game.crash();
            fight.refused("crashed");
            assert!(fight.missiles().is_empty());
        }
    }

    #[test]
    fn a_wreck_launches_nothing() {
        // Pressed in the frame of the crash. At 8 FPS that holds 15 ticks.
        for fps in [8.0, 60.0, 120.0] {
            let mut fight = missile_range();
            fight.game.fps = fps;
            let enemy = fight.lock_on();
            fight.request(enemy, Team::Enemy, fight.player, 100.0);
            fight.game.tap(KeyL);
            assert_eq!(fight.rack().left(), FULL, "{fps} FPS");
            fight.game.frames(2);
            assert_eq!(fight.game.state(), GameState::Crashed);
            assert!(fight.flown().launches.is_empty(), "{fps} FPS");
        }
    }

    #[test]
    fn holding_the_button_launches_only_one() {
        for fps in FRAME_RATES {
            let mut fight = missile_range();
            fight.game.fps = fps;
            fight.missile().damage = 1.0;
            fight.game.place(START + Vec3::Z * 1500.0, 0.0, 190.0);
            fight.lock_on();
            fight.game.hold(&[KeyL]);
            fight.game.fly(4.0);
            assert_eq!(fight.flown().launches.len(), 1, "{fps} FPS");
            assert_eq!(fight.rack().left(), FULL - 1);
            fight.game.release(&[KeyL]);
            fight.game.frames(1);
            fight.game.tap(KeyL);
            assert_eq!(fight.flown().launches.len(), 2, "{fps} FPS");
        }
    }

    #[test]
    fn every_kind_takes_its_own_time_until_the_next_one_leaves() {
        for fps in FRAME_RATES {
            let mut fight = missile_range();
            fight.game.fps = fps;
            fight.every_missile(|missile| missile.damage = 1.0);
            let target = fight.lock_on();
            // Hammering on the button, and never getting closer.
            for _ in 0..(16.0 * fps) as usize / 2 {
                let place = fight.game.flight().position + Vec3::NEG_Z * 1200.0;
                fight.put(target, place);
                fight.game.tap(KeyL);
                fight.game.frames(1);
            }
            let tuning = Tuning::default();
            let launches = &fight.flown().launches;
            assert_eq!(launches.len(), FULL as usize, "{fps} FPS");
            for pair in launches.windows(2) {
                let pause = pair[1].0 - pair[0].0;
                let [first, second] = [0, 1].map(|i| tuning.profiles.missile(pair[i].1.weapon));
                // Another kind has to lock on first, meanwhile.
                let lock = if first.id == second.id {
                    0.0
                } else {
                    second.lock_time
                };
                let least = first.cooldown.max(lock) as f64;
                // Every second frame there is a press, and every tick counts down.
                let late = 3.0 / fps + 2.0 * TICK as f64;
                assert!(
                    (least - 0.01..least + late).contains(&pause),
                    "{fps} FPS, {}: {pause} s",
                    first.id
                );
            }
            assert_eq!(fight.rack().left(), 0);
            fight.refused("empty");
            fight.game.fly(3.0);
            fight.refused("empty for good");
            assert_eq!(fight.log().hits.len(), FULL as usize, "{fps} FPS");
            assert_eq!(fight.health(target), Some(100.0 - FULL as f32));
        }
    }

    #[test]
    fn a_missile_flies_the_same_way_at_every_frame_rate() {
        let flown = FRAME_RATES.map(|fps| {
            let mut fight = missile_range();
            fight.game.fps = fps;
            let enemy = fight.enemy();
            let from = PLACE + Vec3::new(500.0, -150.0, 900.0);
            fight.throw(Missile::test(Team::Player, enemy, from, Vec3::Z * -200.0));
            fight.game.fly(4.0);
            assert_eq!(fight.health_after_each_hit(), [60.0], "{fps} FPS");
            assert_eq!(fight.flown().impacts.len(), 1, "{fps} FPS");
            fight.flown().ticks.clone()
        });
        assert!(flown[0].len() > 150);
        assert!(flown.iter().all(|other| *other == flown[0]));
    }

    #[test]
    fn it_turns_and_accelerates_within_its_limits() {
        let tuning = Tuning::default();
        let t = tuning.missile(Aircraft::F14);
        let from = PLACE + Vec3::new(0.0, 100.0, 1500.0);
        for (degrees, speed) in [(0.0, 190.0), (20.0, 285.0), (60.0, 470.0), (85.0, 900.0)] {
            for axis in [Vec3::Y, Vec3::X, Vec3::new(0.6, 0.8, 0.0)] {
                let mut fight = missile_range();
                let enemy = fight.enemy();
                let aim = (PLACE - from).normalize();
                let way = Quat::from_axis_angle(axis, f32::to_radians(degrees)) * aim * speed;
                let first = Missile::test(Team::Player, enemy, from, way);
                fight.throw(first);
                fight.game.fly(5.0);
                let what = format!("{degrees} degrees at {speed} m/s around {axis}");
                assert_eq!(fight.health_after_each_hit(), [60.0], "{what}");
                let mut last = first;
                let mut axis = Vec3::ZERO;
                for &now in &fight.flown().ticks {
                    let turn = last.direction.angle_between(now.direction).to_degrees();
                    assert!(turn <= t.turn_rate * TICK + 0.05, "{what}: {turn}");
                    // In one curve, without swinging from side to side.
                    let around = last.direction.cross(now.direction);
                    // The angle is only exact to 0.02 degrees, so 0.06 back and forth do not count.
                    assert!(axis.dot(around) >= -1e-6, "{what}");
                    axis = around;
                    let gain = now.speed - last.speed;
                    assert!((-1e-3..=t.acceleration * TICK + 1e-3).contains(&gain));
                    assert!(now.speed <= t.speed.max(speed) + 1e-3, "{what}");
                    let step = now.position - last.position;
                    let expected = now.direction * now.speed * TICK;
                    assert!(step.distance(expected) < 2e-3, "{what}");
                    last = now;
                }
            }
        }
    }

    #[test]
    fn only_its_own_target_is_hit_and_only_once() {
        for fps in FRAME_RATES {
            let mut fight = missile_range();
            fight.game.fps = fps;
            let target = fight.lock_on();
            // All of them exactly in the way.
            let others = [Team::Player, Team::Enemy, Team::Player].map(|team| fight.spawn(team));
            for (i, other) in others.into_iter().enumerate() {
                fight.put(other, PLACE + Vec3::Z * (150.0 + 200.0 * i as f32));
            }
            fight.game.tap(KeyL);
            assert_eq!(fight.flown().launches[0].1.target, Some(target));
            fight.game.fly(4.0);
            assert_eq!(fight.health_after_each_hit(), [60.0], "{fps} FPS");
            let hit = &fight.log().hits[0];
            assert_eq!((hit.attacker, hit.target), (fight.player, target));
            let flight = fight.game.flight();
            assert!(flight.position.z > PLACE.z, "still on the way there");
            for other in others.into_iter().chain([fight.player]) {
                assert_eq!(fight.health(other), Some(100.0), "{fps} FPS");
            }
            assert!(fight.missiles().is_empty());
        }
    }

    #[test]
    fn neither_the_owner_nor_its_side_can_be_a_target() {
        for team in [Team::Player, Team::Enemy] {
            let mut fight = missile_range();
            let friend = fight.spawn_at(team, PLACE + Vec3::X * 300.0);
            let target = if team == Team::Player {
                fight.player
            } else {
                friend
            };
            let place = if team == Team::Player {
                START
            } else {
                PLACE + Vec3::X * 300.0
            };
            let mut missile =
                Missile::test(team, target, place + Vec3::X * 200.0, Vec3::X * -500.0);
            missile.owner = target;
            fight.throw(missile);
            fight.game.fly(1.0);
            assert_eq!(fight.health(target), Some(100.0));
            assert!(fight.log().hits.is_empty() && fight.missiles().is_empty());
            let past = fight.flown().impacts[0].distance(place);
            assert!(past > 50.0, "{past} m: it flies past and explodes there");
        }
    }

    #[test]
    fn three_hits_destroy_the_target_and_the_fourth_missile_finds_nobody() {
        for fps in [8.0, 60.0, 144.0] {
            let mut fight = missile_range();
            fight.game.fps = fps;
            fight.every_missile(|missile| {
                (missile.damage, missile.cooldown, missile.lock_time) = (40.0, 0.0, 0.01);
            });
            let target = fight.lock_on();
            for _ in 0..4 {
                fight.game.tap(KeyL);
                fight.game.fly(0.25);
            }
            // Right behind the target, where the last missile comes by.
            let bystander = fight.spawn(Team::Enemy);
            fight.put(bystander, PLACE - Vec3::Z * 60.0);
            assert_eq!(fight.missiles().len(), 4, "{fps} FPS");
            fight.game.fly(4.0);
            assert_eq!(
                fight.health_after_each_hit(),
                [60.0, 20.0, 0.0],
                "{fps} FPS"
            );
            assert_eq!(fight.health(target), None);
            assert_eq!(fight.health(bystander), Some(100.0), "{fps} FPS");
            assert!(fight.missiles().is_empty());
        }
    }

    #[test]
    fn choosing_another_target_does_not_redirect_a_missile() {
        for fps in FRAME_RATES {
            // In the same frame as the launch, or on the way.
            for together in [true, false] {
                let mut fight = missile_range();
                fight.game.fps = fps;
                let first = fight.lock_on();
                let second = fight.spawn_at(Team::Enemy, PLACE + Vec3::X * 250.0);
                if together {
                    fight.game.hold(&[KeyL, KeyK]);
                    fight.game.frames(1);
                } else {
                    fight.game.tap(KeyL);
                    fight.game.fly(0.5);
                    fight.game.tap(KeyK);
                }
                assert_eq!(fight.flown().launches.len(), 1);
                let chosen = |fight: &Fight| fight.targeting().state().map(|(target, _)| target);
                assert_eq!(chosen(&fight), Some(second), "{fps} FPS");
                fight.game.fly(3.0);
                assert_eq!(fight.health(first), Some(60.0), "{fps} FPS");
                assert_eq!(fight.health(second), Some(100.0), "{fps} FPS");
                assert_eq!(chosen(&fight), Some(second), "{fps} FPS");
            }
        }
    }

    #[test]
    fn without_its_target_it_flies_straight_on_and_disappears() {
        for fps in FRAME_RATES {
            for end in ["despawned", "shot down", "wreck"] {
                let mut fight = missile_range();
                fight.game.fps = fps;
                fight.lock_on();
                // To one side, so that it is in a curve.
                let target = fight.enemy();
                fight.put(target, PLACE + Vec3::X * 400.0);
                fight.game.tap(KeyL);
                fight.game.fly(0.5);
                let bystander = fight.spawn(Team::Enemy);
                let world = fight.game.app.world_mut();
                match end {
                    "despawned" => assert!(world.despawn(target)),
                    "wreck" => world.get_mut::<DamageState>(target).unwrap().destroy(),
                    _ => fight.request(fight.player, Team::Player, target, 100.0),
                }
                // Two ticks. At 240 FPS only every second frame holds one.
                fight.game.frames(if fps > 200.0 { 4 } else { 2 });
                let missile = fight.missiles()[0];
                assert_eq!(missile.target, None, "{fps} FPS, {end}");
                assert!(missile.remaining <= 0.5);
                let ahead = missile.position + missile.direction * 100.0;
                fight.put(bystander, ahead);
                let seen = fight.flown().ticks.len();
                fight.game.fly(0.6);
                assert!(fight.missiles().is_empty(), "{fps} FPS");
                let rest = &fight.flown().ticks[seen..];
                assert!(rest.iter().all(|m| m.direction == missile.direction));
                assert!(
                    rest.last().unwrap().position.distance(ahead) > 20.0,
                    "went past"
                );
                assert!(rest.len() <= 60, "{fps} FPS: {} ticks", rest.len());
                assert_eq!(fight.health(bystander), Some(100.0));
                // It can be seen that this was all.
                assert_eq!(fight.flown().impacts.len(), 1, "{fps} FPS, {end}");
            }
        }
    }

    #[test]
    fn one_that_has_flown_past_does_not_come_back() {
        for side in [60.0, 150.0, 400.0] {
            let mut fight = missile_range();
            let enemy = fight.enemy();
            // Far too close and too fast for the curve.
            let from = PLACE + Vec3::X * side;
            fight.throw(Missile::test(Team::Player, enemy, from, Vec3::Z * -700.0));
            fight.game.fly(3.0);
            assert!(fight.missiles().is_empty(), "{side} m");
            assert!(fight.log().hits.is_empty(), "{side} m");
            assert_eq!(fight.flown().ticks.last().unwrap().target, None);
            assert_eq!(fight.flown().impacts.len(), 1, "{side} m");
        }
    }

    #[test]
    fn it_disappears_after_its_lifetime() {
        let mut fight = missile_range();
        fight.game.place(Vec3::new(0.0, 1500.0, 0.0), 0.0, 190.0);
        let enemy = fight.enemy();
        fight.put(enemy, Vec3::new(0.0, 1500.0, -9000.0));
        let from = Vec3::new(0.0, 1500.0, -10.0);
        fight.throw(Missile::test(Team::Player, enemy, from, Vec3::Z * -200.0));
        fight.game.fly(7.9);
        assert_eq!(fight.missiles().len(), 1);
        fight.game.fly(0.2);
        assert!(fight.missiles().is_empty() && fight.log().hits.is_empty());
        assert_eq!(fight.flown().impacts.len(), 1);
    }

    #[test]
    fn a_missile_is_the_same_for_both_sides() {
        let mut shares = Tuning::default();
        let e = &mut shares.enemy;
        (e.launch_speed, e.launch_turn_rate, e.launch_damage) = (1.0, 1.0, 1.0);
        for (tuning, damage) in [(shares, [40.0, 40.0]), (Tuning::default(), [40.0, 30.0])] {
            let [ours, theirs] = [Team::Player, Team::Enemy].map(|team| {
                let mut fight = missile_range();
                *fight.tuning() = tuning.clone();
                let other = match team {
                    Team::Player => Team::Enemy,
                    Team::Enemy => Team::Player,
                };
                let place = PLACE + Vec3::X * 900.0;
                let target = fight.spawn_at(other, place);
                let from = place + Vec3::new(500.0, 100.0, 900.0);
                fight.throw(Missile::test(team, target, from, Vec3::Z * -200.0));
                fight.game.fly(5.0);
                assert_eq!(fight.log().hits.len(), 1, "{team:?}");
                let ways = fight.flown().ticks.iter().map(|m| (m.position, m.speed));
                (
                    ways.collect::<Vec<_>>(),
                    100.0 - fight.health(target).unwrap(),
                )
            });
            assert_eq!([ours.1, theirs.1], damage);
            assert_eq!(ours.0 == theirs.0, damage[0] == damage[1]);
            let top = |ways: &[(Vec3, f32)]| ways.last().unwrap().1;
            assert!(top(&ours.0) >= top(&theirs.0));
        }
    }

    #[test]
    fn several_at_the_same_moment_destroy_a_target_once() {
        for fps in FRAME_RATES {
            let mut fight = missile_range();
            fight.game.fps = fps;
            let entities = fight.game.entities();
            let target = fight.enemy();
            fight.request(fight.player, Team::Player, target, 30.0);
            // From four sides, all equally far away, and one of them late.
            for way in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::Z * 1.5] {
                let from = PLACE + way * 600.0;
                fight.throw(Missile::test(Team::Player, target, from, way * -640.0));
            }
            fight.game.fly(0.5);
            // A pause in between changes nothing.
            fight.game.tap(Escape);
            fight.game.fly(1.0);
            assert_eq!(fight.missiles().len(), 4, "{fps} FPS");
            fight.game.tap(Escape);
            fight.game.fly(2.0);
            assert_eq!(
                fight.health_after_each_hit(),
                [70.0, 30.0, 0.0],
                "{fps} FPS"
            );
            assert!(fight.missiles().is_empty() && fight.health(target).is_none());
            assert_eq!(fight.flown().impacts.len(), 4, "every one has an end");
            // The smoke of the target stays for nine seconds.
            fight.game.fly(8.5);
            assert!(
                fight.game.entities() < entities,
                "{fps} FPS: only it is gone"
            );
        }
    }

    #[test]
    fn a_target_that_flies_straight_is_hit_from_every_side_and_a_hard_turn_may_help() {
        const SIDES: usize = 24;
        let hits = |weapon: MissileId, speed: f32, turn: f32| {
            let mut hits = 0;
            for side in 0..SIDES {
                let heading = side as f32 / SIDES as f32 * std::f32::consts::TAU;
                let mut fight = missile_range();
                let target = fight.enemy();
                fight.game.app.add_systems(
                    FixedUpdate,
                    (move |time: Res<Time>, mut all: Query<&mut Transform>| {
                        let angle = heading + turn * time.elapsed_secs();
                        let way = Vec3::new(angle.sin(), 0.0, -angle.cos());
                        if let Ok(mut place) = all.get_mut(target) {
                            place.translation += way * speed * time.delta_secs();
                        }
                    })
                    .before(fly),
                );
                let velocity = Quat::from_rotation_y(0.3) * Vec3::NEG_Z * 190.0;
                let missile = Missile::test(Team::Player, target, START, velocity);
                fight.throw(Missile { weapon, ..missile });
                while !fight.missiles().is_empty() {
                    fight.game.frames(1);
                }
                fight.game.frames(1);
                hits += fight.log().hits.len();
            }
            println!("{weapon:?}, {speed} m/s, {turn} rad/s: {hits} of {SIDES}");
            hits
        };
        let tuning = Tuning::default();
        let kinds = profile::count(&tuning.profile(Aircraft::F14).slots);
        let all: Vec<_> = std::thread::scope(|scope| {
            let hits = &hits;
            let runs = kinds.iter().map(|&(kind, _)| {
                [(190.0, 0.0), (285.0, 0.0), (285.0, 0.9)]
                    .map(|(speed, turn)| scope.spawn(move || hits(kind, speed, turn)))
            });
            let runs: Vec<_> = runs.collect();
            let ended = runs
                .into_iter()
                .map(|run| run.map(|run| run.join().unwrap()));
            ended.collect()
        });
        for [slow, straight, turning] in &all {
            assert!(*slow == SIDES && straight > turning && *straight >= SIDES / 2);
            assert!(*turning >= SIDES / 3, "none is useless, and none is sure");
        }
        // The further a kind reaches, the more a hard turn helps against it.
        assert!(all.is_sorted_by(|a, b| a[2] > b[2]), "{all:?}");
    }

    #[test]
    fn the_sea_and_solid_buildings_stop_missiles() {
        let mut fight = missile_range();
        let enemy = fight.enemy();
        fight.put(enemy, Vec3::new(PLACE.x, -40.0, PLACE.z));
        let from = PLACE + Vec3::new(0.0, -200.0, 800.0);
        fight.throw(Missile::test(Team::Player, enemy, from, Vec3::Z * -400.0));
        fight.game.fly(4.0);
        assert!(fight.missiles().is_empty() && fight.log().hits.is_empty());
        let impact = fight.flown().impacts[0];
        assert!(impact.y.abs() < 1.0 && impact.z > PLACE.z, "{impact}");

        // A wall 600 m before the aircraft; the target behind or in front of it.
        for (target, health, speed) in [
            (500.0, 100.0, 700.0),
            (575.0, 100.0, 5000.0),
            (612.0, 60.0, 5000.0),
            (700.0, 60.0, 700.0),
        ] {
            let mut fight = missile_range();
            fight.missile().speed = speed;
            let enemy = fight.enemy();
            fight.put(enemy, PLACE + Vec3::Z * target);
            fight.game.app.world_mut().spawn((
                Obstacle {
                    centre: Vec3::ZERO,
                    half: Vec3::new(80.0, 80.0, 1.0),
                },
                GlobalTransform::from_translation(PLACE + Vec3::Z * 600.0),
            ));
            // At 5000 m/s the wall and the target near it are met in the same tick.
            let from = PLACE + Vec3::Z * 1080.0;
            fight.throw(Missile::test(Team::Player, enemy, from, Vec3::Z * -speed));
            fight.game.fly(2.0);
            assert_eq!(fight.health(enemy), Some(health), "target at {target}");
            assert_eq!(fight.flown().impacts.len(), 1);
            assert!(fight.missiles().is_empty());
        }
    }

    #[test]
    fn a_pause_holds_missiles_in_the_air() {
        let mut fight = missile_range();
        fight.lock_on();
        fight.game.tap(KeyL);
        fight.game.fly(0.5);
        fight.game.tap(Escape);
        let (missiles, rack) = (fight.missiles(), fight.rack());
        assert!(missiles.len() == 1 && rack.cooldown > 0.4);
        fight.game.fly(10.0);
        assert_eq!((fight.missiles(), fight.rack()), (missiles, rack));
        fight.game.tap(Escape);
        fight.game.fly(3.0);
        assert_eq!(fight.health_after_each_hit(), [60.0]);
    }

    #[test]
    fn a_restart_and_a_crash_leave_nothing() {
        let mut fight = missile_range();
        let entities = fight.game.entities();
        for round in 0..12 {
            // The restart has read the values from the file again.
            fight.every_missile(|missile| (missile.damage, missile.cooldown) = (1.0, 1.5));
            fight.game.place(START + Vec3::Z * 1000.0, 0.0, 190.0);
            fight.lock_on();
            for _ in 0..=round % 4 {
                fight.game.tap(KeyL);
                fight.game.fly(1.55);
            }
            assert_eq!(fight.rack().left(), FULL - 1 - round % 4, "round {round}");
            assert!(!fight.missiles().is_empty(), "round {round}");
            match round % 3 {
                0 => {}
                1 => fight.game.tap(Escape),
                _ => {
                    fight.game.crash();
                    assert!(fight.missiles().is_empty(), "round {round}");
                }
            }
            // Pressed together with the restart, nothing may slip into the new flight.
            fight.game.hold(&[KeyL, KeyR]);
            fight.game.frames(2);
            fight.game.release(&[KeyL, KeyR, KeyW, KeyA, ShiftLeft]);
            assert_eq!(fight.game.state(), GameState::Flying);
            assert!(fight.missiles().is_empty(), "round {round}");
            assert_eq!(fight.rack(), full(), "round {round}");
            assert_eq!(fight.game.entities(), entities, "round {round}");
            let enemy = fight.enemy();
            assert_eq!(fight.health(enemy), Some(100.0), "round {round}");
            fight.game.fly(0.5);
            assert!(fight.missiles().is_empty(), "round {round}");
        }
    }

    #[test]
    fn a_missile_of_an_enemy_finds_the_player() {
        // At 8 FPS the drawn aircraft is up to 24 m behind, three times the radius for a hit.
        for fps in [8.0, 60.0, 240.0] {
            let mut fight = missile_range();
            fight.game.fps = fps;
            // A target without a pilot carries some and never launches one.
            let enemy = fight.enemy();
            let rack = fight.game.app.world().get::<Rack>(enemy).unwrap();
            let tuning = Tuning::default();
            assert_eq!(*rack, Rack::new(&tuning.profile(Aircraft::F16).slots, 2));
            assert_eq!(rack.left(), 2);
            fight.game.fly(3.0);
            assert!(fight.flown().launches.is_empty());

            fight.game.place(START, 0.0, 190.0);
            let from = START + Vec3::new(400.0, 100.0, 900.0);
            fight.throw(Missile::test(
                Team::Enemy,
                fight.player,
                from,
                Vec3::Z * -400.0,
            ));
            fight.game.fly(5.0);
            assert_eq!(fight.health_after_each_hit(), [70.0], "{fps} FPS");
            assert_eq!(fight.health(fight.player), Some(70.0), "{fps} FPS");
            // It came as close as it has to, and not to where the aircraft was drawn.
            let gap = fight.flown().impacts[0].distance(fight.log().hits[0].position);
            let t = Tuning::default();
            let near = t.combat.hit_radius + t.missile(Aircraft::F16).reach;
            assert!((gap - near).abs() < 0.1, "{fps} FPS: {gap} m");
        }
    }
}
