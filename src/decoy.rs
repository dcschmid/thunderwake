//! Flares and chaff, the answer to a guided missile. One button releases both. They are a game rule and no
//! model of real ones: as long as a burst burns, the first missile near it that is after its owner flies to
//! the burst instead and explodes there. That still hurts whoever is close, so releasing at the last moment
//! only helps a little. See `missile::fly`.
//!
//! `release` answers the button, `enemies_release` does the same for enemies, and `drift` moves the bursts in
//! every tick. What they look like is up to `effects::draw_decoys`.

use bevy::prelude::*;

use crate::{
    combat::Team,
    config::{CombatTuning, Tuning},
    enemy::Pilot,
    flight::{FlightState, Player},
    input::Actions,
    missile::Missile,
};

/// A burst stays behind: it keeps this share of the speed of its aircraft, and sinks this fast in m/s.
const DRAG_ALONG: f32 = 0.5;
const SINKING: f32 = 12.0;

/// The bursts an aircraft still carries.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub struct Dispenser {
    left: u32,
    /// Seconds until the next one may leave.
    cooldown: f32,
}

impl Dispenser {
    pub fn new(bursts: u32) -> Self {
        Self {
            left: bursts,
            cooldown: 0.0,
        }
    }

    pub fn left(&self) -> u32 {
        self.left
    }

    /// Both the button and the instruments ask this, so they cannot disagree.
    pub fn ready(&self) -> bool {
        self.left > 0 && self.cooldown <= 0.0
    }

    fn burst(
        &mut self,
        owner: Entity,
        team: Team,
        flight: &FlightState,
        t: &CombatTuning,
    ) -> Decoy {
        self.left -= 1;
        self.cooldown = t.decoy_cooldown;
        Decoy {
            owner,
            team,
            position: flight.position,
            velocity: flight.velocity() * DRAG_ALONG - Vec3::Y * SINKING,
            remaining: t.decoy_time,
            taken: false,
        }
    }
}

/// A burst in the air.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub struct Decoy {
    pub owner: Entity,
    pub team: Team,
    pub position: Vec3,
    pub velocity: Vec3,
    /// Seconds until it is burnt out.
    remaining: f32,
    /// A missile flies here already. Others are not fooled any more.
    taken: bool,
}

impl Decoy {
    /// Whether a missile at this place that is after `target` flies here from now on.
    pub fn lures(&mut self, target: Entity, missile: Vec3, t: &CombatTuning) -> bool {
        let near = self.position.distance(missile) <= t.decoy_range;
        let lured = !self.taken && self.owner == target && near;
        self.taken |= lured;
        lured
    }
}

/// The button. In `Update` for the same reason as `missile::launch`.
pub fn release(
    mut commands: Commands,
    actions: Res<Actions>,
    tuning: Res<Tuning>,
    player: Single<(Entity, &FlightState, &Team, &mut Dispenser), With<Player>>,
) {
    let (owner, flight, &team, mut dispenser) = player.into_inner();
    if actions.flares && dispenser.ready() {
        commands.spawn(dispenser.burst(owner, team, flight, &tuning.combat));
    }
}

/// An enemy needs a while to notice a missile, and then waits until it is near enough to be lured. So one from
/// far away explodes well behind the enemy, one from close by still hurts it or arrives before the flares.
pub fn enemies_release(
    mut commands: Commands,
    tuning: Res<Tuning>,
    missiles: Query<&Missile>,
    mut enemies: Query<(Entity, &FlightState, &Team, &mut Dispenser), With<Pilot>>,
) {
    for (owner, flight, &team, mut dispenser) in &mut enemies {
        let t = &tuning.combat;
        let noticed = missiles.iter().any(|missile| {
            missile.chases(owner)
                && missile.age() >= tuning.enemy.decoy_delay
                && missile.position.distance(flight.position) <= t.decoy_range
        });
        if noticed && dispenser.ready() {
            commands.spawn(dispenser.burst(owner, team, flight, t));
        }
    }
}

pub fn drift(
    mut commands: Commands,
    time: Res<Time>,
    mut dispensers: Query<&mut Dispenser>,
    mut decoys: Query<(Entity, &mut Decoy)>,
) {
    let dt = time.delta_secs();
    for mut dispenser in &mut dispensers {
        dispenser.cooldown = (dispenser.cooldown - dt).max(0.0);
    }
    for (entity, mut decoy) in &mut decoys {
        let way = decoy.velocity * dt;
        decoy.position += way;
        decoy.remaining -= dt;
        if decoy.remaining <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{
        GameState,
        combat::tests::Fight,
        enemy::tests::scramble,
        target::tests::{START, range},
    };
    use KeyCode::*;

    const FRAME_RATES: [f64; 5] = [8.0, 30.0, 60.0, 144.0, 240.0];
    /// What the player carries.
    const FULL: u32 = 8;

    impl Fight {
        fn dispenser(&self, entity: Entity) -> Dispenser {
            *self.game.app.world().get::<Dispenser>(entity).unwrap()
        }

        pub fn flares_left(&self) -> u32 {
            self.dispenser(self.player).left()
        }

        fn bursts(&mut self) -> Vec<Decoy> {
            let world = self.game.app.world_mut();
            world.query::<&Decoy>().iter(world).copied().collect()
        }

        pub fn missiles_flying(&mut self) -> usize {
            let world = self.game.app.world_mut();
            world.query::<&Missile>().iter(world).count()
        }

        /// A missile at this target that nobody launched.
        pub fn throw_at(&mut self, target: Entity, team: Team, from: Vec3, velocity: Vec3) {
            let missile = Missile::test(team, target, from, velocity);
            let bundle = (missile, Transform::default(), Visibility::default());
            self.game.app.world_mut().spawn(bundle);
        }

        /// A missile of an enemy, this far behind the player.
        pub fn chased_from(&mut self, distance: f32) {
            let from = self.game.flight().position + Vec3::Z * distance;
            self.throw_at(self.player, Team::Enemy, from, Vec3::NEG_Z * 480.0);
        }

        /// Presses the button, which must do nothing at all.
        fn no_flares(&mut self, why: &str) {
            let before = (self.dispenser(self.player), self.bursts().len());
            for key in [KeyM, KeyB] {
                self.game.tap(key);
                let after = (self.dispenser(self.player), self.bursts().len());
                assert_eq!((after.0.left, after.1), (before.0.left, before.1), "{why}");
            }
        }
    }

    #[test]
    fn one_burst_for_each_press_and_none_too_many() {
        for fps in FRAME_RATES {
            for key in [KeyM, KeyB] {
                let mut fight = range();
                fight.game.fps = fps;
                assert_eq!(fight.dispenser(fight.player), Dispenser::new(FULL));
                let flight = fight.game.flight();
                fight.game.hold(&[key]);
                fight.game.frames(1);
                assert_eq!(fight.dispenser(fight.player).left, FULL - 1, "{fps} FPS");
                let burst = fight.bursts()[0];
                assert_eq!((burst.owner, burst.team), (fight.player, Team::Player));
                assert!(burst.position.distance(flight.position) < 30.0);
                assert!(
                    burst.velocity.length() < 0.6 * flight.speed,
                    "it stays behind"
                );
                // Held, it does not go on by itself.
                fight.game.fly(3.0);
                assert_eq!(fight.dispenser(fight.player).left, FULL - 1, "{fps} FPS");
                assert!(fight.bursts().is_empty(), "burnt out after two seconds");
                fight.game.release(&[key]);
                fight.game.frames(1);

                // Hammering on the button: every two seconds one, until nothing is left.
                let mut seen = Vec::new();
                for frame in 0..(16.0 * fps) as usize / 2 {
                    let before = fight.dispenser(fight.player).left;
                    fight.game.tap(key);
                    fight.game.frames(1);
                    let left = fight.dispenser(fight.player).left;
                    assert!(fight.bursts().len() <= 2);
                    if left != before {
                        assert_eq!(left, before - 1);
                        seen.push(2.0 * frame as f64 / fps);
                    }
                }
                assert_eq!(seen.len(), FULL as usize - 1, "{fps} FPS");
                for pair in seen.windows(2) {
                    let late = 3.0 / fps + 0.02;
                    assert!((1.98 - 1.0 / fps..2.0 + late).contains(&(pair[1] - pair[0])));
                }
                fight.game.fly(3.0);
                fight.no_flares("empty");
                assert!(!fight.dispenser(fight.player).ready());
            }
        }
    }

    #[test]
    fn no_burst_is_lost_when_none_can_leave() {
        let mut fight = range();
        fight.game.tap(Escape);
        fight.no_flares("paused");
        fight.game.tap(Escape);
        fight.game.frames(1);
        assert!(fight.bursts().is_empty(), "not made up for later");
        fight.game.tap(KeyM);
        fight.no_flares("reloading");
        fight.game.crash();
        fight.no_flares("crashed");
        assert!(fight.bursts().is_empty());
    }

    #[test]
    fn a_burst_in_time_saves_the_player_at_every_frame_rate() {
        for fps in FRAME_RATES {
            let mut fight = range();
            fight.game.fps = fps;
            // Without an answer it hits.
            fight.chased_from(700.0);
            fight.game.fly(4.0);
            assert_eq!(fight.health_after_each_hit(), [70.0], "{fps} FPS");
            fight.game.place(START, 0.0, 190.0);
            fight.chased_from(700.0);
            fight.game.tap(KeyM);
            fight.game.fly(4.0);
            assert_eq!(fight.missiles_flying(), 0);
            assert_eq!(fight.log().hits.len(), 1, "{fps} FPS: nothing more");
        }
    }

    #[test]
    fn at_the_last_moment_it_still_hurts() {
        let mut costs = Vec::new();
        for distance in [30.0, 90.0, 150.0, 210.0, 270.0, 400.0] {
            let mut fight = range();
            fight.chased_from(distance);
            fight.game.tap(KeyM);
            fight.game.fly(4.0);
            assert!(fight.log().hits.len() <= 1 && fight.missiles_flying() == 0);
            costs.push(100.0 - fight.health(fight.player).unwrap());
        }
        println!("{costs:?}");
        assert!(costs.is_sorted_by(|a, b| a >= b), "{costs:?}");
        assert!(costs[0] >= 20.0 && costs[5] == 0.0, "{costs:?}");
        assert!((5.0..=22.0).contains(&costs[2]), "{costs:?}");
        assert!(costs.iter().all(|cost| cost.fract() == 0.0));
    }

    #[test]
    fn only_a_burst_of_its_own_near_enough_and_still_burning_helps() {
        let t = Tuning::default().combat;
        // Too early: burnt out before the missile is near enough.
        let mut fight = range();
        fight.game.tap(KeyM);
        fight.chased_from(t.decoy_range + 900.0);
        fight.game.fly(7.5);
        assert_eq!(fight.health_after_each_hit(), [70.0], "too early");

        // The one of a wingman and the one of an enemy.
        for team in [Team::Player, Team::Enemy] {
            let mut fight = range();
            let other = fight.spawn(team);
            let flight = fight.game.flight();
            let burst = Dispenser::new(1).burst(other, team, &flight, &t);
            fight.game.app.world_mut().spawn(burst);
            fight.chased_from(500.0);
            fight.game.fly(4.0);
            assert_eq!(fight.health_after_each_hit(), [70.0], "{team:?}");
        }

        // One burst, two missiles.
        let mut fight = range();
        fight.chased_from(500.0);
        fight.chased_from(560.0);
        fight.game.tap(KeyM);
        fight.game.fly(4.0);
        assert_eq!(fight.health_after_each_hit(), [70.0], "only one is fooled");
        // And two bursts for two.
        let mut fight = range();
        fight.tuning().combat.decoy_cooldown = 0.0;
        fight.chased_from(500.0);
        fight.chased_from(560.0);
        fight.game.tap(KeyM);
        fight.game.tap(KeyM);
        fight.game.fly(4.0);
        assert!(fight.log().hits.is_empty());
    }

    /// One missile of the player at an enemy that flies on its own, from this distance and this many degrees
    /// off its tail. The health it costs.
    fn shoot_at_an_enemy(distance: f32, degrees: f32) -> f32 {
        let place = Vec3::new(-1385.0, 900.0, 3000.0);
        let mut fight = scramble(&[(place, 0.0)]);
        let enemy = fight.enemy();
        let way = Quat::from_rotation_y(degrees.to_radians()) * Vec3::Z;
        let from = place + way * distance;
        fight.game.place(from, (-way.x).atan2(way.z), 240.0);
        fight.throw_at(enemy, Team::Player, from, way * -240.0);
        fight.game.fly(7.0);
        assert!(fight.log().hits.len() <= 1 && fight.missiles_flying() == 0);
        100.0 - fight.health(enemy).unwrap()
    }

    #[test]
    fn the_nearer_the_launch_the_more_it_hurts_an_enemy() {
        // From behind and from the front.
        for (degrees, distances) in [
            (0.0, [500.0, 800.0, 1800.0]),
            (180.0, [900.0, 1500.0, 2600.0]),
        ] {
            let costs = distances.map(|distance| shoot_at_an_enemy(distance, degrees));
            println!("{degrees} degrees: {costs:?}");
            assert_eq!((costs[0], costs[2]), (40.0, 0.0), "{degrees} degrees");
            assert!((10.0..35.0).contains(&costs[1]), "{degrees}: {costs:?}");
        }
    }

    #[test]
    fn an_enemy_has_only_one_burst_and_a_target_without_pilot_uses_none() {
        let place = Vec3::new(-1385.0, 900.0, 3000.0);
        let mut fight = scramble(&[(place, 0.0)]);
        let enemy = fight.enemy();
        for left in [100.0, 60.0] {
            let flight = fight.game.app.world().get::<FlightState>(enemy).unwrap();
            let back = flight.forward().with_y(0.0).normalize();
            let from = flight.position - back * 2000.0;
            fight.throw_at(enemy, Team::Player, from, back * 700.0);
            fight.game.fly(7.0);
            assert_eq!(fight.health(enemy), Some(left));
            assert_eq!(fight.dispenser(enemy).left, 0);
        }

        let mut fight = range();
        let target = fight.enemy();
        fight.throw_at(target, Team::Player, START, Vec3::NEG_Z * 200.0);
        fight.game.fly(4.0);
        assert_eq!(fight.health(target), Some(60.0));
        assert_eq!(fight.dispenser(target).left, 1);
    }

    #[test]
    fn a_missile_that_is_fooled_never_comes_back() {
        let mut fight = range();
        fight.chased_from(600.0);
        fight.game.tap(KeyM);
        let chased = |fight: &mut Fight| {
            let player = fight.player;
            let world = fight.game.app.world_mut();
            world
                .query::<&Missile>()
                .iter(world)
                .any(|m| m.chases(player))
        };
        fight.game.frames(2);
        assert!(fight.missiles_flying() == 1 && !chased(&mut fight));
        // Its burst disappears, and the player flies on right in front of it.
        let world = fight.game.app.world_mut();
        let burst = world.query_filtered::<Entity, With<Decoy>>().single(world);
        let burst = burst.unwrap();
        world.despawn(burst);
        fight.game.frames(2);
        assert!(!chased(&mut fight));
        fight.game.fly(1.0);
        assert!(fight.missiles_flying() == 0 && fight.log().hits.is_empty());
    }

    #[test]
    fn a_pause_holds_the_burst_and_restart_and_crash_remove_it() {
        let mut fight = range();
        let entities = fight.game.entities();
        fight.chased_from(600.0);
        fight.game.tap(KeyM);
        fight.game.fly(0.3);
        fight.game.tap(Escape);
        let before = (fight.bursts(), fight.dispenser(fight.player));
        assert!(before.0.len() == 1 && before.1.cooldown > 1.0);
        fight.game.fly(10.0);
        assert_eq!((fight.bursts(), fight.dispenser(fight.player)), before);

        for round in 0..6 {
            // Also pressed together with the restart.
            fight.game.hold(&[KeyM, KeyR]);
            fight.game.frames(2);
            fight.game.release(&[KeyM, KeyR]);
            assert_eq!(fight.game.state(), GameState::Flying);
            assert!(fight.bursts().is_empty(), "round {round}");
            assert_eq!(fight.dispenser(fight.player), Dispenser::new(FULL));
            assert_eq!(fight.game.entities(), entities, "round {round}");
            fight.game.fly(0.5);
            fight.game.tap(KeyM);
            fight.game.fly(0.2);
            assert_eq!(fight.bursts().len(), 1);
            if round % 2 == 0 {
                fight.game.crash();
                fight.game.frames(1);
                assert!(fight.bursts().is_empty(), "round {round}");
                fight.game.release(&[KeyW, KeyA, ShiftLeft]);
            }
        }
    }

    #[test]
    fn an_explosion_beside_the_flares_can_be_the_end() {
        let mut fight = range();
        let enemy = fight.enemy();
        fight.request(enemy, Team::Enemy, fight.player, 97.0);
        fight.game.frames(1);
        fight.chased_from(120.0);
        fight.game.tap(KeyM);
        fight.game.fly(1.0);
        assert_eq!(fight.game.state(), GameState::Crashed);
        assert_eq!(fight.health_after_each_hit(), [3.0, 0.0]);
        assert_eq!(fight.log().crashes, 1);
    }
}
