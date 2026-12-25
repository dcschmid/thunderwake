//! Teams, health and damage. Whatever takes part in the fight carries the components of `combatant`.
//!
//! There is one way to do damage in an attack: a `DamageRequest`. `apply_damage` checks it, takes it from the
//! `DamageState` of the target and answers each accepted one with a `Hit`. The `Hit` that leaves no health is
//! the destruction. It happens once per aircraft, and `remove_destroyed` acts on it in the same tick. A part
//! in a new condition is a `ConditionChanged`. Effects, sounds and instruments only read, they never do damage.
//!
//! Order within a tick: `flight::fly`, `enemy::think`, `enemy::fly`, `cannon::fire`, `cannon::fly_shots`,
//! `missile::enemies_launch`, `decoy::enemies_release`, `missile::fly`, `decoy::drift`, `apply_damage`,
//! `remove_destroyed`, `handling::watch`, `target::track`, `ending::recover`, `encounter::judge`. So a shot sees
//! where everybody is now and counts in the tick in which it hits, and nobody aims at a target that is gone.

use bevy::prelude::*;

use crate::{
    GameState,
    aircraft::Aircraft,
    alert::{Alerts, RadioCue},
    cannon::{self, Cannon, Shot},
    config::{CombatTuning, Tuning},
    damage::{Condition, DamageState, Part, Spot},
    decoy::{self, Decoy, Dispenser},
    encounter::{self, Encounter},
    ending::{self, WayOut},
    enemy::{self, Fallen, Squadron},
    flight::{self, Crashed, FlightState, Player},
    handling::{self, Status, StatusChanged},
    hud,
    missile::{self, Impact, Missile, Rack},
    profile::{AircraftProfile, Role},
    stores,
    target::{self, Targeting},
    wear,
};

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Team {
    Player,
    Enemy,
}

/// Radius in metres of the sphere around the aircraft centre that counts as a hit. A sphere, because
/// the lean of the drawn aircraft is only for the eye and must not decide what is hit.
/// (`landmarks::Obstacle` is something else: scenery that ends the flight of whoever touches it.)
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub struct HitRadius(pub f32);

/// What makes an aircraft part of the fight, as new and with the weapons of its profile.
pub fn combatant(team: Team, profile: &AircraftProfile, t: &CombatTuning) -> impl Bundle + use<> {
    let (health, missiles, decoys) = match team {
        Team::Player => (t.player_health, u32::MAX, profile.decoys),
        Team::Enemy => (t.enemy_health, t.enemy_missiles, t.enemy_decoys),
    };
    (
        team,
        DamageState::new(profile.engine_count, health),
        Status::default(),
        HitRadius(t.hit_radius),
        Cannon::new(profile.gun),
        Rack::new(&profile.slots, missiles),
        Dispenser::new(decoys),
    )
}

/// What has hit, as a class of this game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Gun,
    Missile(Role),
    /// Not a weapon: a script or a test.
    Script,
}

/// Somebody was hit and should take damage. Not valid until `apply_damage` has checked it.
#[derive(Message, Clone, Copy, Debug)]
pub struct DamageRequest {
    pub attacker: Entity,
    /// Side of the attacker. Sent along, because the attacker may be gone when its shot arrives.
    pub team: Team,
    pub target: Entity,
    pub source: Source,
    pub spot: Spot,
    pub amount: f32,
}

/// Damage that was really done.
#[derive(Message, Clone, Copy, PartialEq, Debug)]
pub struct Hit {
    pub attacker: Entity,
    pub target: Entity,
    /// Side of the target.
    pub team: Team,
    pub source: Source,
    /// What it has struck, apart from the hull.
    pub part: Part,
    pub health_left: f32,
    /// Where the target was and how it moved. Still good when the target itself is gone.
    pub position: Vec3,
    pub velocity: Vec3,
}

impl Hit {
    /// True for exactly one hit per aircraft, the last one.
    pub fn destroyed(&self) -> bool {
        self.health_left <= 0.0
    }
}

/// A part has become worse. Never for an aircraft that is lost: its end is `Hit::destroyed` or `Crashed`, and
/// that says everything.
#[derive(Message, Clone, Copy, PartialEq, Debug)]
pub struct ConditionChanged {
    pub target: Entity,
    /// Side of the target.
    pub team: Team,
    pub part: Part,
    pub from: Condition,
    pub to: Condition,
}

/// Where an aircraft really is. The transform of a flying one is blended for the picture.
pub fn position(place: &Transform, flight: Option<&FlightState>) -> Vec3 {
    flight.map_or(place.translation, |flight| flight.position)
}

/// Motionless aircraft to try things on. Only test scripts place them, a normal flight has none.
#[derive(Resource, Default)]
pub struct TestTargets(pub Vec<(Team, Transform)>);

pub fn plugin(app: &mut App) {
    app.add_message::<DamageRequest>()
        .add_message::<Hit>()
        .add_message::<ConditionChanged>()
        .add_message::<StatusChanged>()
        .add_message::<Impact>()
        .add_message::<Fallen>()
        .add_message::<RadioCue>()
        .init_resource::<Alerts>()
        .init_resource::<TestTargets>()
        .init_resource::<Targeting>()
        .init_resource::<Squadron>()
        .add_systems(
            FixedUpdate,
            // Also after the end of the flight: nobody stops in mid-air because the player is gone.
            (enemy::think, enemy::fly)
                .chain()
                .after(flight::fly)
                .before(cannon::fire)
                .run_if(in_state(GameState::Flying).or_else(in_state(GameState::Crashed))),
        )
        .add_systems(
            FixedUpdate,
            (
                cannon::fire,
                cannon::fly_shots,
                missile::enemies_launch,
                decoy::enemies_release,
                missile::fly,
                decoy::drift,
                apply_damage,
                remove_destroyed,
                handling::watch,
                target::track,
                ending::recover,
                encounter::judge.run_if(resource_exists::<Encounter>),
            )
                .chain()
                .after(flight::fly)
                .run_if(in_state(GameState::Flying)),
        )
        .add_systems(
            Update,
            // Pressed together, the missile still goes to the target that was locked.
            (
                missile::launch,
                missile::switch,
                target::switch,
                decoy::release,
            )
                .chain()
                .after(crate::change_state)
                // In the frame in which a missile appears, it is gone from its slot.
                .before(stores::hang)
                .before(hud::mark_target)
                .run_if(in_state(GameState::Flying)),
        )
        .add_systems(OnEnter(GameState::Crashed), clear_air)
        .add_systems(OnEnter(GameState::Ejected), clear_air)
        .add_systems(OnEnter(GameState::Recovered), clear_air);
}

fn apply_damage(
    tuning: Res<Tuning>,
    mut requests: MessageReader<DamageRequest>,
    mut targets: Query<(&Team, &mut DamageState, &Transform, Option<&FlightState>)>,
    next_state: Res<NextState<GameState>>,
    encounter: Option<Res<Encounter>>,
    mut hits: MessageWriter<Hit>,
    mut changes: MessageWriter<ConditionChanged>,
) {
    let t = &tuning.combat;
    // A frame may hold several ticks. When the flight has ended in one, the fight is over as well. After a
    // victory the last shots of the enemies are still in the air and must not turn it into a defeat.
    let decided = encounter.is_some_and(|encounter| encounter.over());
    if decided || !matches!(*next_state, NextState::Unchanged) {
        requests.clear();
        return;
    }
    for request in requests.read() {
        // The target may have disappeared since the shot was fired.
        let Ok((&team, mut state, place, flight)) = targets.get_mut(request.target) else {
            continue;
        };
        let friendly = team == request.team || request.target == request.attacker;
        let sound = request.amount.is_finite() && request.amount > 0.0;
        if friendly || !sound || !state.alive() {
            continue;
        }
        // The transform of a flying aircraft is blended for the picture, its state is the truth.
        let (position, velocity, facing) = flight
            .map_or((place.translation, Vec3::ZERO, place.rotation), |flight| {
                (flight.position, flight.velocity(), flight.facing())
            });
        let from = |point: Vec3| facing.inverse() * (point - position);
        let before = state.clone();
        // The player is hit much less often than enemies, and should feel it when it happens.
        let part_damage = match team {
            Team::Player => t.player_part_damage,
            Team::Enemy => t.part_damage,
        };
        let Some(part) = state.take(request.spot, from, request.amount, part_damage) else {
            warn!("no hit: {team:?} has no {:?}", request.spot);
            continue;
        };
        let target = request.target;
        hits.write(Hit {
            attacker: request.attacker,
            target,
            team,
            source: request.source,
            part,
            health_left: state.health(),
            position,
            velocity,
        });
        if state.alive() {
            let new = state.changes(&before, t);
            changes.write_batch(new.map(|(part, from, to)| ConditionChanged {
                target,
                team,
                part,
                from,
                to,
            }));
        }
    }
}

/// The player goes down the same way as in a crash, with its screen and restart. Others disappear.
fn remove_destroyed(
    mut commands: Commands,
    mut hits: MessageReader<Hit>,
    mut player: Single<(Entity, &mut FlightState, &mut DamageState), With<Player>>,
    mut crashed: MessageWriter<Crashed>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let (player, state, damage) = &mut *player;
    for hit in hits.read().filter(|hit| hit.destroyed()) {
        if hit.target == *player {
            flight::crash(
                hit.position,
                false,
                state,
                damage,
                &mut crashed,
                &mut next_state,
            );
        } else {
            commands.entity(hit.target).despawn();
        }
    }
}

/// Removes everything that was fired, at the end of a flight and before a new one.
fn clear_air(
    mut commands: Commands,
    fired: Query<Entity, Or<(With<Shot>, With<Missile>, With<Decoy>)>>,
) {
    for entity in &fired {
        commands.entity(entity).despawn();
    }
}

/// Everybody as new, and nothing left on its way from the flight before.
pub fn reset(
    mut commands: Commands,
    tuning: Res<Tuning>,
    flown: Res<Aircraft>,
    assets: Res<AssetServer>,
    targets: Res<TestTargets>,
    squadron: Res<Squadron>,
    encounter: Option<ResMut<Encounter>>,
    // Kept when all targets are gone, otherwise the next restart would load it from the disk again.
    mut model: Local<Handle<WorldAsset>>,
    (mut targeting, mut alerts, mut way): (ResMut<Targeting>, ResMut<Alerts>, ResMut<WayOut>),
    mut requests: ResMut<Messages<DamageRequest>>,
    mut hits: ResMut<Messages<Hit>>,
    mut changes: ResMut<Messages<ConditionChanged>>,
    mut news: ResMut<Messages<StatusChanged>>,
    (mut impacts, mut cues, mut falls): (
        ResMut<Messages<Impact>>,
        ResMut<Messages<RadioCue>>,
        ResMut<Messages<Fallen>>,
    ),
    player: Single<Entity, With<Player>>,
    others: Query<Entity, (With<Team>, Without<Player>)>,
) {
    requests.clear();
    hits.clear();
    changes.clear();
    news.clear();
    impacts.clear();
    cues.clear();
    falls.clear();
    *alerts = default();
    *way = default();
    *targeting = default();
    if let Some(mut encounter) = encounter {
        encounter.restart(squadron.0.len());
    }
    commands.run_system_cached(clear_air);
    commands.entity(*player).insert(combatant(
        Team::Player,
        tuning.profile(*flown),
        &tuning.combat,
    ));
    for entity in &others {
        commands.entity(entity).despawn();
    }
    for &(team, place) in &targets.0 {
        let kind = Aircraft::F16;
        *model = assets.load(GltfAssetLabel::Scene(0).from_asset(kind.model()));
        let mut target = commands.spawn((
            combatant(team, tuning.profile(kind), &tuning.combat),
            place,
            Visibility::default(),
            WorldAssetRoot(model.clone()),
        ));
        if team == Team::Enemy {
            target.observe(enemy::paint);
        }
        target.observe(wear::fit);
    }
    commands.run_system_cached(enemy::spawn);
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{
        profile::{GunProfile, MissileProfile},
        tests::Session,
    };

    pub const PLACE: Vec3 = Vec3::new(-1385.0, 400.0, 4000.0);

    /// The whole game with one test target in the air, and a record of what happened.
    pub struct Fight {
        pub game: Session,
        pub player: Entity,
    }

    #[derive(Resource, Default)]
    pub struct Log {
        pub hits: Vec<Hit>,
        pub crashes: usize,
    }

    /// The player in an F-14 and enemies in what they fly, as in a normal game.
    pub fn equipped(team: Team, tuning: &Tuning) -> impl Bundle + use<> {
        let kind = match team {
            Team::Player => Aircraft::F14,
            Team::Enemy => enemy::AIRCRAFT,
        };
        combatant(team, tuning.profile(kind), &tuning.combat)
    }

    impl Fight {
        pub fn new() -> Self {
            let mut game = Session::new();
            game.app
                .init_resource::<Log>()
                .insert_resource(TestTargets(vec![(
                    Team::Enemy,
                    Transform::from_translation(PLACE),
                )]))
                .add_systems(
                    Update,
                    |mut hits: MessageReader<Hit>,
                     mut crashes: MessageReader<Crashed>,
                     mut log: ResMut<Log>| {
                        log.hits.extend(hits.read());
                        log.crashes += crashes.read().count();
                    },
                );
            let world = game.app.world_mut();
            let mut player = world.query_filtered::<Entity, With<Player>>();
            let player = player.single(world).unwrap();
            game.tap(KeyCode::KeyR);
            game.frames(1);
            Self { game, player }
        }

        pub fn enemies(&mut self) -> Vec<Entity> {
            let world = self.game.app.world_mut();
            let mut all = world.query::<(Entity, &Team)>();
            let enemies = all.iter(world).filter(|(_, team)| **team == Team::Enemy);
            enemies.map(|(entity, _)| entity).collect()
        }

        pub fn enemy(&mut self) -> Entity {
            let enemies = self.enemies();
            assert_eq!(enemies.len(), 1);
            enemies[0]
        }

        /// Another one, beside the test target.
        pub fn spawn(&mut self, team: Team) -> Entity {
            self.spawn_at(team, Vec3::ZERO)
        }

        pub fn spawn_at(&mut self, team: Team, position: Vec3) -> Entity {
            let bundle = (
                equipped(team, &Tuning::default()),
                Transform::from_translation(position),
            );
            self.game.app.world_mut().spawn(bundle).id()
        }

        pub fn put(&mut self, entity: Entity, place: Vec3) {
            let place = Transform::from_translation(place);
            self.game.app.world_mut().entity_mut(entity).insert(place);
        }

        pub fn tuning(&mut self) -> Mut<'_, Tuning> {
            self.game.app.world_mut().resource_mut::<Tuning>()
        }

        /// The values of the gun and of the missile that the player has.
        pub fn gun(&mut self) -> &mut GunProfile {
            self.tuning().into_inner().gun_mut(Aircraft::F14)
        }

        /// The missile of the player that leaves first.
        pub fn missile(&mut self) -> &mut MissileProfile {
            self.tuning().into_inner().missile_mut(Aircraft::F14)
        }

        /// Changes all kinds of missiles of the player.
        pub fn every_missile(&mut self, change: impl Fn(&mut MissileProfile)) {
            let slots = self.tuning().profile(Aircraft::F14).slots.clone();
            for id in slots.into_iter().filter_map(|slot| slot.missile) {
                change(self.tuning().profiles.missile_mut(id));
            }
        }

        pub fn request(&mut self, attacker: Entity, team: Team, target: Entity, amount: f32) {
            self.game.app.world_mut().write_message(DamageRequest {
                attacker,
                team,
                target,
                source: Source::Script,
                spot: Spot::Only(Part::Hull),
                amount,
            });
        }

        /// At least one tick at every frame rate, and at least one frame.
        pub fn tick(&mut self) {
            self.game.frames((self.game.fps / 60.0).ceil() as usize);
        }

        /// The player hits the target, which is over in the next frame.
        fn shoot(&mut self, target: Entity, amount: f32) {
            self.request(self.player, Team::Player, target, amount);
            self.game.frames(1);
        }

        pub fn health(&self, entity: Entity) -> Option<f32> {
            let state = self.game.app.world().get::<DamageState>(entity);
            state.map(DamageState::health)
        }

        pub fn log(&self) -> &Log {
            self.game.app.world().resource::<Log>()
        }

        pub fn health_after_each_hit(&self) -> Vec<f32> {
            self.log().hits.iter().map(|hit| hit.health_left).collect()
        }
    }

    #[test]
    fn damage_counts_once_and_ends_at_zero() {
        let mut fight = Fight::new();
        let enemy = fight.enemy();
        assert_eq!(fight.health(enemy), Some(100.0));
        fight.shoot(enemy, 8.0);
        assert_eq!(fight.health(enemy), Some(92.0));
        fight.game.fly(1.0);
        assert_eq!(fight.health(enemy), Some(92.0), "only once");

        // Far more than is left.
        fight.shoot(enemy, 5000.0);
        assert_eq!(fight.health_after_each_hit(), [92.0, 0.0]);
        assert!(fight.enemies().is_empty(), "gone in the same tick");
        let last = fight.log().hits[1];
        assert!(last.destroyed() && !fight.log().hits[0].destroyed());
        // Still tells effects where it was.
        assert_eq!((last.position, last.velocity), (PLACE, Vec3::ZERO));
        assert_eq!((last.target, last.attacker), (enemy, fight.player));
        assert_eq!(last.team, Team::Enemy);

        // Late shots at something that no longer exists.
        fight.shoot(enemy, 8.0);
        fight.shoot(Entity::PLACEHOLDER, 8.0);
        assert_eq!(fight.log().hits.len(), 2);
        assert_eq!(fight.health(fight.player), Some(100.0));
        assert_eq!(fight.game.state(), GameState::Flying);
    }

    #[test]
    fn friends_the_shooter_and_nonsense_do_no_damage() {
        let mut fight = Fight::new();
        let (player, enemy) = (fight.player, fight.enemy());
        let other_enemy = fight.spawn(Team::Enemy);
        let wingman = fight.spawn(Team::Player);
        for (attacker, team, target) in [
            (player, Team::Player, player),
            (player, Team::Player, wingman),
            (enemy, Team::Enemy, enemy),
            (enemy, Team::Enemy, other_enemy),
            // The wrong side in the request does not help either.
            (player, Team::Enemy, player),
        ] {
            fight.request(attacker, team, target, 50.0);
        }
        for amount in [0.0, -0.0, -8.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            fight.request(player, Team::Player, enemy, amount);
            fight.request(enemy, Team::Enemy, player, amount);
        }
        fight.game.fly(0.5);
        assert!(fight.log().hits.is_empty(), "{:?}", fight.log().hits);
        for entity in [player, enemy, other_enemy, wingman] {
            assert_eq!(fight.health(entity), Some(100.0));
        }
    }

    #[test]
    fn many_hits_in_one_tick_destroy_once() {
        // Also at 8 FPS, where a frame holds many ticks.
        for fps in [240.0, 60.0, 8.0] {
            let mut fight = Fight::new();
            fight.game.fps = fps;
            let (player, enemy) = (fight.player, fight.enemy());
            for _ in 0..6 {
                fight.request(player, Team::Player, enemy, 40.0);
            }
            fight.game.fly(0.5);
            assert_eq!(fight.health_after_each_hit(), [60.0, 20.0, 0.0], "{fps}");
            assert!(fight.enemies().is_empty());
        }
    }

    #[test]
    fn a_shot_still_counts_when_its_shooter_is_gone() {
        let mut fight = Fight::new();
        let (player, enemy) = (fight.player, fight.enemy());
        let friend = fight.spawn(Team::Enemy);
        fight.shoot(enemy, 100.0);
        assert!(fight.health(enemy).is_none());
        fight.request(enemy, Team::Enemy, player, 8.0);
        fight.request(enemy, Team::Enemy, friend, 8.0);
        fight.game.frames(1);
        assert_eq!(fight.health(player), Some(92.0));
        assert_eq!(fight.health(friend), Some(100.0), "never its own side");
    }

    #[test]
    fn a_player_shot_down_ends_like_a_crash_and_only_once() {
        for fps in [240.0, 60.0, 8.0] {
            let mut fight = Fight::new();
            let (player, enemy) = (fight.player, fight.enemy());
            fight.game.fly(1.0);
            fight.game.fps = fps;
            let before = fight.game.flight();
            for _ in 0..5 {
                fight.request(enemy, Team::Enemy, player, 60.0);
            }
            fight.game.frames(3);
            assert_eq!(fight.health_after_each_hit(), [40.0, 0.0]);
            assert_eq!(fight.log().crashes, 1);
            assert_eq!(fight.game.state(), GameState::Crashed);
            assert_eq!(fight.game.screen(), Some("AIRCRAFT LOST".into()));
            let wreck = fight.game.flight();
            assert_eq!((wreck.speed, wreck.afterburner), (0.0, 0.0));
            // Shot down in the first tick, high above the sea, and it stays there.
            let hit = fight.log().hits[1];
            assert_eq!(wreck.position, hit.position);
            assert!(hit.position.distance(before.position) < 2.0 * before.speed / 120.0);
            assert!((hit.velocity.length() - before.speed).abs() < 0.1);

            // The fight is over: nobody is hit any more.
            fight.request(enemy, Team::Enemy, player, 60.0);
            fight.request(player, Team::Player, enemy, 60.0);
            fight.game.fly(1.0);
            assert_eq!(fight.health(enemy), Some(100.0));
            assert_eq!((fight.log().hits.len(), fight.log().crashes), (2, 1));
            assert_eq!(fight.game.flight(), wreck);
        }
    }

    #[test]
    fn both_can_be_destroyed_in_the_same_tick() {
        for player_first in [true, false] {
            let mut fight = Fight::new();
            let (player, enemy) = (fight.player, fight.enemy());
            let mut shots = [(enemy, Team::Enemy, player), (player, Team::Player, enemy)];
            if !player_first {
                shots.reverse();
            }
            for (attacker, team, target) in shots {
                fight.request(attacker, team, target, 100.0);
            }
            fight.game.frames(2);
            assert_eq!(fight.health_after_each_hit(), [0.0, 0.0]);
            assert!(fight.enemies().is_empty());
            assert_eq!(fight.log().crashes, 1);
            assert_eq!(fight.game.state(), GameState::Crashed);
        }
    }

    #[test]
    fn flying_into_the_sea_leaves_no_health_and_no_target() {
        let mut fight = Fight::new();
        let (player, enemy) = (fight.player, fight.enemy());
        // Fatal hits all the way down: the end still comes only once.
        fight.game.crash();
        fight.request(enemy, Team::Enemy, player, 100.0);
        fight.game.fly(0.5);
        assert_eq!(fight.health(player), Some(0.0));
        assert!(fight.log().hits.is_empty(), "a wreck is no target");
        assert_eq!(fight.log().crashes, 1);
        assert_eq!(fight.health(enemy), Some(100.0));
    }

    #[test]
    fn a_pause_freezes_the_fight() {
        let mut fight = Fight::new();
        let enemy = fight.enemy();
        fight.shoot(enemy, 8.0);
        fight.game.tap(KeyCode::Escape);
        fight.shoot(enemy, 8.0);
        fight.game.fly(3.0);
        assert_eq!(fight.game.state(), GameState::Paused);
        assert_eq!(fight.health(enemy), Some(92.0));
        // It arrives when time goes on, once.
        fight.game.tap(KeyCode::Escape);
        fight.game.fly(1.0);
        assert_eq!(fight.health_after_each_hit(), [92.0, 84.0]);

        // A restart out of the pause forgets it.
        fight.game.tap(KeyCode::Escape);
        fight.shoot(enemy, 8.0);
        fight.game.tap(KeyCode::KeyR);
        fight.game.fly(1.0);
        let enemy = fight.enemy();
        assert_eq!(fight.health(enemy), Some(100.0));
        assert_eq!(fight.log().hits.len(), 2);
    }

    #[test]
    fn every_restart_begins_the_fight_anew() {
        let mut fight = Fight::new();
        let entities = fight.game.entities();
        for round in 0..20 {
            let (player, enemy) = (fight.player, fight.enemy());
            match round % 5 {
                0 => {
                    fight.request(enemy, Team::Enemy, player, 30.0);
                    fight.shoot(enemy, 30.0);
                }
                1 => fight.shoot(enemy, 100.0),
                2 => {
                    fight.request(enemy, Team::Enemy, player, 100.0);
                    fight.game.fly(0.5);
                    assert_eq!(fight.game.state(), GameState::Crashed);
                }
                3 => fight.game.crash(),
                _ => {
                    fight.shoot(enemy, 30.0);
                    fight.game.tap(KeyCode::Escape);
                    fight.game.frames(3);
                }
            }
            // A shot on its way during the restart does not reach the new flight.
            fight.request(enemy, Team::Enemy, player, 30.0);
            fight.game.tap(KeyCode::KeyR);
            let hits = fight.log().hits.len();
            fight.game.fly(0.2);
            assert_eq!(fight.log().hits.len(), hits, "round {round}");

            let new = fight.enemy();
            assert_ne!(
                new, enemy,
                "round {round}: a new one, not the old one healed"
            );
            assert_eq!(fight.health(new), Some(100.0), "round {round}");
            assert_eq!(fight.health(player), Some(100.0), "round {round}");
            let world = fight.game.app.world();
            assert_eq!(world.get::<Transform>(new).unwrap().translation, PLACE);
            let radius = Tuning::default().combat.hit_radius;
            assert_eq!(world.get::<HitRadius>(new), Some(&HitRadius(radius)));
            assert_eq!(fight.game.state(), GameState::Flying);
            assert_eq!(fight.game.entities(), entities, "round {round}");
            let keys = [KeyCode::KeyW, KeyCode::KeyA, KeyCode::ShiftLeft];
            fight.game.release(&keys);
            fight.game.frames(1);
        }
    }

    #[test]
    fn a_normal_flight_has_no_enemy() {
        let mut game = Session::new();
        game.tap(KeyCode::KeyR);
        game.fly(1.0);
        let world = game.app.world_mut();
        let teams: Vec<_> = world.query::<&Team>().iter(world).collect();
        assert_eq!(teams, [&Team::Player]);
    }

    /// Stands in for weapons: these shots arrive every `pause` ticks.
    fn attack(fight: &mut Fight, pause: u32, shots: Vec<(Team, Entity, f32)>) {
        fight.game.app.add_systems(
            FixedUpdate,
            (move |mut tick: Local<u32>, mut requests: MessageWriter<DamageRequest>| {
                if tick.is_multiple_of(pause) {
                    requests.write_batch(shots.iter().map(|&(team, target, amount)| {
                        DamageRequest {
                            attacker: Entity::PLACEHOLDER,
                            team,
                            target,
                            source: Source::Script,
                            spot: Spot::Only(Part::Hull),
                            amount,
                        }
                    }));
                }
                *tick += 1;
            })
            .after(flight::fly)
            .before(apply_damage)
            .run_if(in_state(GameState::Flying)),
        );
    }

    #[test]
    fn a_steady_attack_does_the_same_damage_at_every_frame_rate() {
        for fps in [30.0, 60.0, 75.0, 144.0, 240.0] {
            let mut fight = Fight::new();
            fight.game.fps = fps;
            let enemy = fight.enemy();
            attack(&mut fight, 12, vec![(Team::Player, enemy, 8.0)]);
            // Ten shots a second, and time for the first frame to begin.
            fight.game.fly(0.95);
            assert_eq!(fight.log().hits.len(), 10, "{fps} FPS");
            assert_eq!(fight.health(enemy), Some(20.0), "{fps} FPS");
        }
    }

    #[test]
    fn nothing_counts_after_the_end_even_within_the_same_frame() {
        // At 8 FPS a frame holds 15 ticks. The player is destroyed in the second one.
        for fps in [240.0, 60.0, 8.0] {
            let mut fight = Fight::new();
            fight.game.fps = fps;
            let (player, enemy) = (fight.player, fight.enemy());
            let shots = vec![(Team::Enemy, player, 50.0), (Team::Player, enemy, 10.0)];
            attack(&mut fight, 1, shots);
            fight.game.fly(0.5);
            assert_eq!(fight.health_after_each_hit(), [50.0, 90.0, 0.0, 80.0]);
            assert_eq!(fight.log().crashes, 1, "{fps} FPS");
            assert_eq!(fight.health(enemy), Some(80.0), "{fps} FPS");
        }
    }
}
