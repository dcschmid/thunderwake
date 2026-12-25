//! The cannon: an arcade weapon with endless ammunition. Each shot is an entity that flies straight
//! on and is gone at the first thing it meets, or when its time is up.
//!
//! Both systems run in every tick between `flight::fly` and `combat::apply_damage`, see
//! `combat::plugin`. A shot never changes health itself, it writes a `DamageRequest`. What it looks
//! like is up to `effects::draw_shots`.

use bevy::{ecs::system::SystemParam, prelude::*};

use crate::{
    combat::{self, DamageRequest, HitRadius, Source, Team},
    config::Tuning,
    damage::{DamageState, Part, Spot},
    enemy::Stick,
    flight::{FlightState, first_contact},
    input::Controls,
    landmarks::Obstacle,
    profile::GunId,
    terrain::Terrain,
};

/// Shots begin this far ahead of the aircraft centre, just in front of the longer nose. That is also
/// outside the sphere in which the aircraft itself is hit.
const MUZZLE: f32 = 11.0;

#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub struct Cannon {
    gun: GunId,
    /// Seconds until the next shot may leave.
    cooldown: f32,
}

impl Cannon {
    pub fn new(gun: GunId) -> Self {
        Self { gun, cooldown: 0.0 }
    }

    /// One tick. True if a shot leaves in it, at most `rate` times per second.
    fn shoots(&mut self, trigger: bool, rate: f32, dt: f32) -> bool {
        if self.cooldown > 0.0 {
            self.cooldown -= dt;
        }
        let shoots = trigger && self.cooldown <= 0.0;
        if shoots {
            // Added, not set: what a tick is too long for one pause shortens the next one.
            self.cooldown += 1.0 / rate;
        }
        shoots
    }
}

#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub struct Shot {
    owner: Entity,
    pub team: Team,
    /// What it was fired from. That says what a hit costs.
    gun: GunId,
    pub position: Vec3,
    pub velocity: Vec3,
    /// Seconds since it was fired.
    pub age: f32,
}

#[cfg(test)]
impl Shot {
    pub fn test(team: Team, position: Vec3, velocity: Vec3, age: f32) -> Self {
        Self {
            owner: Entity::PLACEHOLDER,
            team,
            gun: GunId::FIRST,
            position,
            velocity,
            age,
        }
    }
}

/// Fires along the flight path. Neither the drawn lean of the aircraft nor the camera has any part
/// in it. A wreck does not fire, and neither do weapons that have failed; damaged ones fire more slowly.
/// The same for everybody: an enemy has its trigger on its `Stick`, the player on the real `Controls`.
pub fn fire(
    mut commands: Commands,
    time: Res<Time>,
    controls: Res<Controls>,
    tuning: Res<Tuning>,
    mut aircraft: Query<(
        Entity,
        &FlightState,
        &Team,
        &DamageState,
        &mut Cannon,
        Option<&Stick>,
    )>,
) {
    for (owner, flight, &team, health, mut cannon, stick) in &mut aircraft {
        let gun = tuning.profiles.gun(cannon.gun);
        let works = health.output(Part::WeaponSystem, &tuning.combat);
        let held = stick.map_or(controls.fire, |stick| stick.0.fire);
        let trigger = held && health.alive() && works > 0.0;
        if !cannon.shoots(trigger, gun.fire_rate * works, time.delta_secs()) {
            continue;
        }
        let position = flight.position + flight.forward() * MUZZLE;
        commands.spawn((
            Shot {
                owner,
                team,
                gun: cannon.gun,
                position,
                velocity: flight.velocity() + flight.forward() * gun.speed,
                age: 0.0,
            },
            Transform::from_translation(position),
            Visibility::default(),
        ));
    }
}

/// Moves the shots. Each looks at its whole way since the last tick, so none can jump over a target.
/// Only the first enemy on that way is hit, and none behind a mountain.
pub fn fly_shots(
    mut commands: Commands,
    time: Res<Time>,
    tuning: Res<Tuning>,
    scenery: Scenery,
    targets: Query<(
        Entity,
        &Team,
        &DamageState,
        &HitRadius,
        &Transform,
        Option<&FlightState>,
    )>,
    mut shots: Query<(Entity, &mut Shot)>,
    mut requests: MessageWriter<DamageRequest>,
) {
    let dt = time.delta_secs();
    for (entity, mut shot) in &mut shots {
        let gun = tuning.profiles.gun(shot.gun);
        let (from, way) = (shot.position, shot.velocity * dt);
        shot.position += way;
        shot.age += dt;

        // The side also protects whoever fired the shot.
        let hit = targets
            .iter()
            .filter(|(_, team, health, ..)| **team != shot.team && health.alive())
            .filter_map(|(target, _, _, radius, place, flight)| {
                let centre = combat::position(place, flight);
                Some((entry(from, way, centre, radius.0)?, target))
            })
            // At the same distance always the same one.
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let wall = scenery.contact(from, way);
        if let Some((share, target)) = hit
            && wall.is_none_or(|wall| share <= wall)
        {
            requests.write(DamageRequest {
                attacker: shot.owner,
                team: shot.team,
                target,
                source: Source::Gun,
                spot: Spot::At(from + way * share),
                amount: gun.damage,
            });
        }
        if hit.is_some() || wall.is_some() || shot.age >= gun.lifetime {
            commands.entity(entity).despawn();
        }
    }
}

/// What stops every weapon: the ground, the sea and solid buildings.
#[derive(SystemParam)]
pub struct Scenery<'w, 's> {
    terrain: Res<'w, Terrain>,
    obstacles: Query<'w, 's, (&'static GlobalTransform, &'static Obstacle)>,
}

impl Scenery<'_, '_> {
    /// The share of the way, 0 to 1, at which it meets something solid.
    pub fn contact(&self, from: Vec3, way: Vec3) -> Option<f32> {
        let solid = |p: Vec3| {
            p.y < self.terrain.height(p.x, p.z).max(0.0)
                || self.obstacles.iter().any(|(place, o)| o.contains(place, p))
        };
        first_contact(from, from + way, solid).map(|p| from.distance(p) / way.length())
    }
}

/// The share of the way, 0 to 1, at which it enters the sphere. 0 if it begins inside.
pub fn entry(from: Vec3, way: Vec3, centre: Vec3, radius: f32) -> Option<f32> {
    let to_centre = centre - from;
    let outside = to_centre.length_squared() - radius * radius;
    if outside <= 0.0 {
        return Some(0.0);
    }
    // from + way * share is `radius` away from the centre: a quadratic equation for the share.
    let (a, b) = (way.length_squared(), way.dot(to_centre));
    let root = b * b - a * outside;
    if b <= 0.0 || root < 0.0 {
        return None;
    }
    let share = (b - root.sqrt()) / a;
    (share <= 1.0).then_some(share)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        GameState, Random,
        combat::tests::{Fight, PLACE},
        flight::Player,
    };

    const TICK: f32 = 1.0 / 120.0;
    const FRAME_RATES: [f64; 7] = [8.0, 24.0, 30.0, 60.0, 75.0, 144.0, 240.0];

    /// Every shot in the moment it was fired: when, the shot, and the aircraft in that tick.
    #[derive(Resource, Default)]
    struct Fired(Vec<(f64, Shot, FlightState)>);

    /// The game with its test target, 1200 m behind it and at its altitude.
    fn range() -> Fight {
        let mut fight = Fight::new();
        fight.game.app.init_resource::<Fired>().add_observer(
            |new: On<Add<Shot>>,
             time: Res<Time<Fixed>>,
             shots: Query<&Shot>,
             flight: Single<&FlightState, With<Player>>,
             mut fired: ResMut<Fired>| {
                let shot = *shots.get(new.entity).unwrap();
                fired
                    .0
                    .push((time.elapsed_secs_f64(), shot, flight.clone()));
            },
        );
        fight.game.place(PLACE + Vec3::Z * 1200.0, 0.0, 190.0);
        fight
    }

    impl Fight {
        fn fired(&self) -> &[(f64, Shot, FlightState)] {
            &self.game.app.world().resource::<Fired>().0
        }

        fn shots(&mut self) -> Vec<Shot> {
            let world = self.game.app.world_mut();
            world.query::<&Shot>().iter(world).copied().collect()
        }

        /// One shot, and time for it to arrive or to disappear.
        fn single_shot(&mut self) {
            let before = self.fired().len();
            self.game.tap(KeyCode::KeyJ);
            self.game.fly(1.5);
            assert_eq!(self.fired().len(), before + 1);
            assert!(self.shots().is_empty());
        }

        fn assert_even(&self, what: &str) {
            for pair in self.fired().windows(2) {
                let pause = (pair[1].0 - pair[0].0) as f32;
                let off = (pause - 1.0 / 7.0).abs();
                assert!(off <= TICK + 1e-4, "{what}: {pause} s between two shots");
            }
        }
    }

    #[test]
    fn holding_fires_evenly_and_letting_go_stops() {
        for key in [KeyCode::KeyJ, KeyCode::KeyF] {
            for fps in FRAME_RATES {
                let mut fight = range();
                fight.game.fps = fps;
                fight.game.hold(&[key]);
                fight.game.fly(3.0);
                let count = fight.fired().len();
                assert!((21..=22).contains(&count), "{fps} FPS: {count} in 3 s");
                fight.assert_even(&format!("{fps} FPS"));
                fight.game.release(&[key]);
                fight.game.fly(1.0);
                assert_eq!(fight.fired().len(), count, "{fps} FPS: released");
            }
        }
    }

    #[test]
    fn the_rate_holds_for_a_long_time() {
        let mut fight = range();
        fight.game.place(Vec3::new(0.0, 1500.0, 0.0), 0.0, 190.0);
        fight.game.hold(&[KeyCode::KeyJ]);
        fight.game.fly(30.0);
        assert!((210..=211).contains(&fight.fired().len()));
        fight.assert_even("30 s");
    }

    #[test]
    fn quick_tapping_is_not_faster_than_holding() {
        let mut fight = range();
        for _ in 0..90 {
            fight.game.tap(KeyCode::KeyJ);
            fight.game.frames(1);
        }
        let count = fight.fired().len();
        assert!((18..=22).contains(&count), "{count} in 3 s");
        let pauses = fight.fired().windows(2).map(|w| w[1].0 - w[0].0);
        assert!(pauses.min_by(f64::total_cmp).unwrap() as f32 > 1.0 / 7.0 - TICK - 1e-4);
    }

    #[test]
    fn a_pause_stops_the_cannon_and_holds_the_shots_in_the_air() {
        for fps in [30.0, 60.0, 144.0] {
            let mut fight = range();
            fight.game.fps = fps;
            fight.game.hold(&[KeyCode::KeyJ]);
            fight.game.fly(0.5);
            fight.game.tap(KeyCode::Escape);
            let (count, shots) = (fight.fired().len(), fight.shots());
            assert!(!shots.is_empty());
            fight.game.fly(3.0);
            assert_eq!(fight.game.state(), GameState::Paused);
            assert_eq!((fight.fired().len(), fight.shots()), (count, shots));
            // Still held: it goes on in the same rhythm, without a burst for the time in between.
            fight.game.tap(KeyCode::Escape);
            fight.game.fly(1.0);
            assert!(fight.fired().len() >= count + 6);
            fight.assert_even("across the pause");
            // Pressed during the pause and let go again: nothing.
            fight.game.release(&[KeyCode::KeyJ]);
            fight.game.tap(KeyCode::Escape);
            let count = fight.fired().len();
            fight.game.hold(&[KeyCode::KeyJ]);
            fight.game.fly(0.5);
            fight.game.release(&[KeyCode::KeyJ]);
            fight.game.tap(KeyCode::Escape);
            fight.game.fly(1.0);
            assert_eq!(fight.fired().len(), count);
        }
    }

    #[test]
    fn a_lost_aircraft_does_not_fire_and_leaves_no_shots() {
        // At 8 FPS the end comes in the middle of a frame with 15 ticks.
        for fps in [8.0, 60.0, 240.0] {
            for shot_down in [true, false] {
                let mut fight = range();
                fight.game.fps = fps;
                // One in every second tick, or the rest of the frame may be too short for a shot.
                fight.gun().fire_rate = 60.0;
                let (player, enemy) = (fight.player, fight.enemy());
                fight.game.hold(&[KeyCode::KeyJ]);
                fight.game.fly(1.0);
                let before = fight.fired().len();
                if shot_down {
                    fight.request(enemy, Team::Enemy, player, 100.0);
                    // At 240 FPS not every frame holds a tick.
                    fight.game.frames(3);
                    // At most the one of the tick in which it was hit.
                    assert!(fight.fired().len() <= before + 1, "{fps} FPS");
                } else {
                    // `crash` waits for 240 frames, which must be long enough to fall.
                    fight.game.fps = fps.min(120.0);
                    fight.game.crash();
                }
                assert_eq!(fight.game.state(), GameState::Crashed);
                assert!(fight.shots().is_empty(), "{fps} FPS");
                let wreck = fight.game.flight().position;
                let last = &fight.fired().last().unwrap().2;
                assert!(shot_down || last.position != wreck, "fired by a wreck");
                let count = fight.fired().len();
                fight.game.fly(2.0);
                assert_eq!(fight.fired().len(), count, "{fps} FPS");
            }
        }
    }

    #[test]
    fn thirteen_hits_bring_the_target_down_at_every_frame_rate() {
        for fps in FRAME_RATES {
            let mut fight = range();
            fight.game.fps = fps;
            fight.game.hold(&[KeyCode::KeyJ]);
            fight.game.fly(2.0);
            // 1181 m to the sphere at 1090 m/s, then seven more every second.
            let hits = fight.log().hits.len();
            assert!((7..=8).contains(&hits), "{fps} FPS: {hits} after 2 s");
            fight.game.fly(2.0);
            let left: Vec<f32> = (0..13).map(|i| (92.0 - 8.0 * i as f32).max(0.0)).collect();
            assert_eq!(fight.health_after_each_hit(), left, "{fps} FPS");
            assert!(fight.enemies().is_empty());
            // The rest flies on and disappears as well.
            fight.game.release(&[KeyCode::KeyJ]);
            fight.game.fly(1.5);
            assert!(fight.shots().is_empty());
            assert_eq!(fight.log().hits.len(), 13);
            assert!(fight.log().hits.iter().all(|h| h.attacker == fight.player));
            assert_eq!(fight.health(fight.player), Some(100.0));
        }
    }

    #[test]
    fn no_shot_jumps_over_a_small_target() {
        // Up to 43 m in one tick, at a target two metres across.
        for speed in [100.0, 900.0, 5000.0] {
            let mut fight = range();
            let enemy = fight.enemy();
            let world = fight.game.app.world_mut();
            world.entity_mut(enemy).insert(HitRadius(1.0));
            fight.gun().speed = speed;
            fight.gun().damage = 0.1;
            for step in 0..45 {
                let distance = 200.0 + step as f32;
                fight.game.place(PLACE + Vec3::Z * distance, 0.0, 190.0);
                fight.game.tap(KeyCode::KeyJ);
                while !fight.shots().is_empty() {
                    fight.game.frames(1);
                }
                fight.game.fly(0.15);
                assert_eq!(fight.fired().len(), step + 1);
                let hits = fight.log().hits.len();
                assert_eq!(hits, step + 1, "{speed} m/s from {distance} m");
            }
        }
    }

    #[test]
    fn entry_agrees_with_looking_at_every_centimetre() {
        let mut random = Random::new(17);
        let mut any = |size: f32| {
            Vec3::new(
                random.range(-size..size),
                random.range(-size..size),
                random.range(-size..size),
            )
        };
        let mut found = 0;
        for _ in 0..8000 {
            let (from, way, centre) = (any(20.0), any(25.0), any(12.0));
            let steps = (way.length() * 100.0).ceil() as u32;
            let sampled = (0..=steps)
                .map(|i| i as f32 / steps as f32)
                .find(|share| (from + way * share).distance(centre) <= 8.0);
            match (entry(from, way, centre, 8.0), sampled) {
                (Some(exact), Some(sampled)) => {
                    assert!((exact - sampled).abs() * way.length() < 0.02);
                    found += 1;
                }
                // Between two samples it may graze the sphere, never deeper than this.
                (Some(exact), None) => {
                    assert!((from + way * (exact + 0.5 / steps as f32)).distance(centre) > 7.99);
                }
                (None, Some(share)) => {
                    assert!((from + way * share).distance(centre) > 7.999);
                }
                (None, None) => {}
            }
        }
        assert!(found > 500, "only {found} hits to compare");
    }

    #[test]
    fn only_the_first_enemy_on_the_way_is_hit() {
        // Four metres apart, and up to 43 m on the way in one tick: both are in reach at once.
        for (gap, speed) in [(4.0, 5000.0), (4.0, 900.0), (100.0, 900.0)] {
            for swapped in [false, true] {
                let mut fight = range();
                fight.gun().speed = speed;
                let (old, new) = (fight.enemy(), fight.spawn(Team::Enemy));
                let (near, far) = if swapped { (new, old) } else { (old, new) };
                fight.put(near, PLACE + Vec3::Z * 600.0);
                fight.put(far, PLACE + Vec3::Z * (600.0 - gap));
                // Friends in front of them neither catch the shot nor suffer from it.
                let wingman = fight.spawn(Team::Player);
                fight.put(wingman, PLACE + Vec3::Z * 800.0);
                fight.single_shot();
                let health = |fight: &Fight| {
                    [near, far, wingman, fight.player].map(|entity| fight.health(entity))
                };
                let expected = [Some(92.0), Some(100.0), Some(100.0), Some(100.0)];
                assert_eq!(health(&fight), expected, "{gap} m, swapped: {swapped}");

                // Once it is gone, the way to the other one is free.
                fight.request(fight.player, Team::Player, near, 100.0);
                fight.game.frames(1);
                fight.game.place(PLACE + Vec3::Z * 1200.0, 0.0, 190.0);
                fight.single_shot();
                let expected = [None, Some(92.0), Some(100.0), Some(100.0)];
                assert_eq!(health(&fight), expected, "{gap} m, swapped: {swapped}");
            }
        }
    }

    #[test]
    fn shots_of_the_other_side_hit_the_player_where_it_really_is() {
        // At 8 FPS the drawn aircraft is up to 24 m behind, three times the radius for a hit.
        for fps in [8.0, 60.0, 240.0] {
            for team in [Team::Enemy, Team::Player] {
                let mut fight = range();
                fight.game.fps = fps;
                // From the side, to the point where the aircraft will be in 0.6 seconds. At 8 FPS
                // that is late in a frame, when the picture is oldest.
                let there = PLACE + Vec3::new(0.0, 0.0, 1200.0 - 0.6 * 190.0);
                let shot = Shot::test(team, there + Vec3::X * 540.0, Vec3::X * -900.0, 0.0);
                fight
                    .game
                    .app
                    .world_mut()
                    .spawn((shot, Transform::default()));
                fight.game.fly(1.0);
                let hit = team == Team::Enemy;
                let expected = if hit { 92.0 } else { 100.0 };
                assert_eq!(fight.health(fight.player), Some(expected), "{fps} FPS");
                assert_eq!(fight.shots().is_empty(), hit, "its own side lets it pass");
            }
        }
    }

    #[test]
    fn shots_follow_the_flight_path_and_not_the_lean_or_the_camera() {
        use KeyCode::*;
        let manoeuvres: [(&str, &[KeyCode]); 8] = [
            ("level", &[]),
            ("right turn", &[KeyD]),
            ("left turn with afterburner", &[KeyA, ShiftLeft]),
            ("climb", &[KeyS]),
            ("dive", &[KeyW]),
            ("climbing turn", &[KeyS, KeyD]),
            ("loop", &[KeyS, ShiftLeft]),
            ("roll", &[KeyD, Space]),
        ];
        for (name, keys) in manoeuvres {
            let flown = [false, true].map(|overview| {
                let mut fight = range();
                fight.game.place(Vec3::new(0.0, 1500.0, 0.0), 1.0, 285.0);
                if overview {
                    fight.game.tap(KeyC);
                } else {
                    fight.game.frames(1);
                }
                fight.game.hold(keys);
                fight.game.hold(&[KeyJ]);
                fight.game.fly(2.0);
                let shots: Vec<_> = fight.fired().iter().map(|f| (f.1, f.2.clone())).collect();
                shots
            });
            assert_eq!(flown[0], flown[1], "{name}: same shots in both views");
            assert!(flown[0].len() >= 14, "{name}");
            let t = Tuning::default().flight;
            for (shot, flight) in &flown[0] {
                let direction = shot.velocity.normalize();
                assert!(direction.distance(flight.forward()) < 1e-4, "{name}");
                let muzzle = shot.position - flight.position;
                assert!(muzzle.distance(direction * MUZZLE) < 1e-2, "{name}");
                let speed = shot.velocity.length();
                assert!((speed - flight.speed - 900.0).abs() < 0.1, "{name}");
                if name.contains("left") || name.starts_with("right") {
                    // Leaning far over, but the shot stays level and goes where the nose points.
                    let yaw = direction.x.atan2(-direction.z);
                    assert!((yaw - flight.heading).abs() < 1e-3 && direction.y.abs() < 1e-3);
                }
            }
            let leaning = |(_, flight): &(Shot, FlightState)| flight.bank(&t).abs() > 0.7;
            assert_eq!(
                flown[0].iter().any(leaning),
                name.contains("turn") || name == "roll"
            );
        }
        assert!(MUZZLE > Tuning::default().combat.hit_radius);
    }

    #[test]
    fn misses_disappear_and_their_number_is_limited() {
        // The usual cannon, and the wildest one the tuning file may ask for.
        for (rate, lifetime, most) in [(7.0, 1.4, 11), (60.0, 5.0, 301)] {
            let mut fight = range();
            fight.game.place(Vec3::new(0.0, 1500.0, 0.0), 0.0, 190.0);
            fight.gun().fire_rate = rate;
            fight.gun().lifetime = lifetime;
            fight.game.hold(&[KeyCode::KeyJ]);
            let mut highest = 0;
            for _ in 0..60 * 12 {
                fight.game.frames(1);
                highest = highest.max(fight.shots().len());
            }
            assert!((most - 3..=most).contains(&highest), "{highest} of {most}");
            fight.game.release(&[KeyCode::KeyJ]);
            fight.game.fly(lifetime as f64 + 0.1);
            assert!(fight.shots().is_empty());
        }
    }

    #[test]
    fn shots_across_the_edge_of_the_map_disappear_as_well() {
        for (place, heading) in [
            (Vec3::new(0.0, 600.0, -11_150.0), 0.0),
            (Vec3::new(11_600.0, 600.0, 0.0), 1.57),
        ] {
            let mut fight = range();
            fight.game.place(place, heading, 285.0);
            fight.game.hold(&[KeyCode::KeyJ]);
            for _ in 0..120 {
                fight.game.frames(1);
                assert!(fight.shots().iter().all(|shot| shot.position.is_finite()));
            }
            fight.game.release(&[KeyCode::KeyJ]);
            fight.game.fly(1.5);
            assert!(fight.shots().is_empty() && fight.fired().len() > 12);
            assert_eq!(fight.game.state(), GameState::Flying);
        }
    }

    #[test]
    fn the_sea_and_solid_buildings_stop_shots() {
        let mut fight = range();
        fight.game.place(Vec3::new(0.0, 300.0, 0.0), 0.0, 190.0);
        fight.game.hold(&[KeyCode::KeyW, KeyCode::KeyJ]);
        for _ in 0..90 {
            fight.game.frames(1);
            assert!(fight.shots().iter().all(|shot| shot.position.y >= 0.0));
        }
        assert_eq!(fight.game.state(), GameState::Flying);
        assert!(fight.fired().len() >= 10);

        // A wall 600 m in front of the aircraft, and a target far or just behind it, or before it.
        // The fast shots meet the wall and the near targets in the same tick.
        for (target, speed, health) in [
            (500.0, 900.0, 100.0),
            (590.0, 900.0, 100.0),
            (590.0, 5000.0, 100.0),
            (610.0, 5000.0, 92.0),
            (610.0, 900.0, 92.0),
            (700.0, 900.0, 92.0),
        ] {
            let mut fight = range();
            fight.gun().speed = speed;
            let enemy = fight.enemy();
            fight.put(enemy, PLACE + Vec3::Z * target);
            fight.game.app.world_mut().spawn((
                Obstacle {
                    centre: Vec3::ZERO,
                    half: Vec3::new(50.0, 50.0, 1.0),
                },
                GlobalTransform::from_translation(PLACE + Vec3::Z * 600.0),
            ));
            fight.single_shot();
            let left = fight.health(enemy);
            assert_eq!(left, Some(health), "target at {target}, {speed} m/s");
        }
    }

    #[test]
    fn a_restart_removes_all_shots_and_waits_for_a_new_press() {
        let mut fight = range();
        let entities = fight.game.entities();
        for round in 0..12 {
            fight.game.hold(&[KeyCode::KeyJ]);
            fight.game.fly(0.7);
            assert!(fight.shots().len() >= 4, "round {round}");
            match round % 3 {
                0 => {}
                1 => fight.game.tap(KeyCode::Escape),
                _ => fight.game.crash(),
            }
            fight.game.tap(KeyCode::KeyR);
            assert!(fight.shots().is_empty(), "round {round}");
            assert_eq!(fight.game.state(), GameState::Flying);
            // Still held from the flight before.
            let count = fight.fired().len();
            fight.game.fly(0.5);
            assert_eq!(fight.fired().len(), count, "round {round}");
            assert_eq!(fight.game.entities(), entities, "round {round}");
            assert_eq!(fight.enemies().len(), 1);
            fight.game.release(&[
                KeyCode::KeyJ,
                KeyCode::KeyW,
                KeyCode::KeyA,
                KeyCode::ShiftLeft,
            ]);
            fight.game.frames(1);
            // Ready at once, nothing is left of the last cooldown.
            fight.game.tap(KeyCode::KeyJ);
            assert_eq!(fight.fired().len(), count + 1, "round {round}");
            fight.game.tap(KeyCode::KeyR);
            fight.game.frames(1);
        }
    }
}
