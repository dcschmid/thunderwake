//! The test encounter: a small fight with a beginning and an end, to try everything together. It is no
//! mission. `--encounter a` or `b` starts it. A flight without that option has no `Encounter` at all, and
//! nothing here runs.
//!
//! `judge` is the last to look at every tick and the only one that changes the stage, always forwards. What
//! is over stays over: `combat::apply_damage` does nothing any more, whatever is still in the air. Only a
//! restart begins anew, see `combat::reset`.

use std::f32::consts::PI;

use bevy::prelude::*;

use crate::{
    combat::{self, Health, Hit},
    config::Tuning,
    enemy::{Pilot, Squadron},
    flight::Player,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Profile {
    /// One enemy.
    A,
    /// Three, to change targets under fire.
    B,
}

impl Profile {
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "a" => Some(Self::A),
            "b" => Some(Self::B),
            _ => None,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::A => "TEST ENCOUNTER A",
            Self::B => "TEST ENCOUNTER B",
        }
    }

    /// Position and heading, always the same: ahead of the start, on their way to the player. The same places
    /// as in `tools/enemy.txt` and `tools/enemies.txt`.
    fn enemies(self) -> Vec<(Vec3, f32)> {
        match self {
            Self::A => vec![(Vec3::new(-1385.0, 450.0, 700.0), PI)],
            Self::B => vec![
                (Vec3::new(-1385.0, 450.0, 2200.0), PI),
                (Vec3::new(-300.0, 500.0, 1900.0), 200_f32.to_radians()),
                (Vec3::new(-2500.0, 550.0, 2000.0), 160_f32.to_radians()),
            ],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    /// Time to look around. Lasts until the enemies may attack, or until somebody is hit.
    Ready,
    Active,
    /// Every enemy is gone, shot down or flown into something. The flight goes on.
    Won,
    /// The player is gone, shot down or flown into something. Counts more than `Won` in the same tick.
    Lost,
}

#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Encounter {
    pub profile: Profile,
    stage: Stage,
    /// Seconds since the start.
    clock: f32,
    enemies: usize,
    left: usize,
}

impl Encounter {
    pub fn new(profile: Profile) -> Self {
        Self {
            profile,
            stage: Stage::Ready,
            clock: 0.0,
            enemies: 0,
            left: 0,
        }
    }

    /// Part of `combat::reset`, with the number of enemies that are placed now.
    pub fn restart(&mut self, enemies: usize) {
        *self = Self {
            enemies,
            left: enemies,
            ..Self::new(self.profile)
        };
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    pub fn over(&self) -> bool {
        matches!(self.stage, Stage::Won | Stage::Lost)
    }

    /// How many there were at the start.
    pub fn enemies(&self) -> usize {
        self.enemies
    }

    /// How many of them are left. Does not change any more when it is over.
    pub fn left(&self) -> usize {
        self.left
    }
}

pub fn plugin(app: &mut App, profile: Profile) {
    app.insert_resource(Squadron(profile.enemies()))
        .insert_resource(Encounter::new(profile))
        // Still behind the title, so that their model is loaded when the flight begins.
        .add_systems(PostStartup, combat::reset);
}

pub fn judge(
    time: Res<Time>,
    tuning: Res<Tuning>,
    mut encounter: ResMut<Encounter>,
    mut hits: MessageReader<Hit>,
    player: Single<&Health, With<Player>>,
    enemies: Query<(), With<Pilot>>,
) {
    let hit = hits.read().count() > 0;
    if encounter.over() {
        return;
    }
    encounter.clock += time.delta_secs();
    encounter.left = enemies.iter().count();
    if !player.alive() {
        encounter.stage = Stage::Lost;
    } else if encounter.left == 0 {
        encounter.stage = Stage::Won;
    } else if hit || encounter.clock >= tuning.enemy.attack_grace {
        encounter.stage = Stage::Active;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        GameState,
        aircraft::Aircraft,
        combat::{DamageRequest, Team, TestTargets, tests::Fight},
        flight::{self, FlightState},
        hud,
        missile::Rack,
        sound::Voice,
        target::Targeting,
        terrain::Terrain,
        tests,
    };

    const PROFILES: [Profile; 2] = [Profile::A, Profile::B];
    const FRAME_RATES: [f64; 4] = [8.0, 30.0, 60.0, 240.0];

    /// Every stage in the order in which it came.
    #[derive(Resource, Default)]
    struct Stages(Vec<Stage>);

    fn start(profile: Profile) -> Fight {
        let mut fight = Fight::new();
        fight
            .game
            .app
            .insert_resource(TestTargets::default())
            .insert_resource(Squadron(profile.enemies()))
            .insert_resource(Encounter::new(profile))
            .init_resource::<Stages>()
            .add_systems(
                FixedUpdate,
                (|encounter: Res<Encounter>, mut stages: ResMut<Stages>| {
                    if stages.0.last() != Some(&encounter.stage) {
                        stages.0.push(encounter.stage);
                    }
                })
                .after(judge),
            );
        fight.game.tap(KeyCode::KeyR);
        // Those of the flight before do not count.
        fight.game.app.insert_resource(Stages::default());
        assert_eq!(fight.enemies().len(), profile.enemies().len());
        fight
    }

    impl Fight {
        fn encounter(&self) -> &Encounter {
            self.game.app.world().resource::<Encounter>()
        }

        fn stage(&self) -> Stage {
            self.encounter().stage
        }

        fn stages(&self) -> &[Stage] {
            &self.game.app.world().resource::<Stages>().0
        }

        /// All enemies are shot down in the next tick.
        fn win(&mut self) {
            for enemy in self.enemies() {
                self.request(self.player, Team::Player, enemy, 500.0);
            }
            self.tick();
        }

        /// The player is shot down in the next tick.
        fn lose(&mut self) {
            let enemy = self.enemies()[0];
            self.request(enemy, Team::Enemy, self.player, 500.0);
            self.tick();
            assert_eq!(self.game.state(), GameState::Crashed);
        }

        /// The line in the corner, and whether the victory is announced.
        fn announced(&mut self) -> (Option<String>, bool) {
            let world = self.game.app.world_mut();
            let mut line = world.query_filtered::<(&Text, &Node), With<hud::EncounterStatus>>();
            let (text, node) = line.single(world).unwrap();
            let line = (node.display != Display::None).then(|| text.0.clone());
            let mut victory = world.query_filtered::<&Visibility, With<hud::Victory>>();
            let victory = *victory.single(world).unwrap() != Visibility::Hidden;
            (line, victory)
        }

        fn body(&mut self) -> String {
            let world = self.game.app.world_mut();
            let mut texts = world.query::<(&hud::BannerText, &Text)>();
            let mut texts = texts.iter(world);
            let body = texts.find(|(kind, _)| matches!(kind, hud::BannerText::Body));
            body.unwrap().1.0.clone()
        }

        fn sounds(&mut self) -> usize {
            let world = self.game.app.world_mut();
            world.query::<&Voice>().iter(world).count()
        }
    }

    #[test]
    fn the_enemies_begin_in_sight_in_the_air_and_far_enough_away() {
        let terrain = Terrain::generate();
        for aircraft in [Aircraft::F14, Aircraft::F16] {
            let tuning = Tuning::built_in(aircraft);
            let player = FlightState::start(&tuning.flight);
            for (count, profile) in [(1, Profile::A), (3, Profile::B)] {
                let enemies = profile.enemies();
                assert_eq!(enemies.len(), count);
                for (i, &(place, heading)) in enemies.iter().enumerate() {
                    let way = place - player.position;
                    assert!(player.forward().angle_between(way).to_degrees() < 25.0);
                    // They meet half way, and nobody attacks in the first seconds.
                    assert!((3000.0..6000.0).contains(&way.length()), "{way}");
                    let state = FlightState::at(place, heading, 200.0, &tuning.enemy_flight);
                    assert!(
                        state.forward().dot(-way) > 0.7 * way.length(),
                        "comes closer"
                    );
                    assert!(place.y > terrain.height(place.x, place.z).max(0.0) + 200.0);
                    assert!(place.xz().length() < tuning.enemy_flight.play_radius - 1000.0);
                    for &(other, _) in &enemies[i + 1..] {
                        assert!(place.distance(other) > 2.0 * tuning.enemy.separation);
                    }
                }
            }
        }
    }

    #[test]
    fn a_player_who_fights_wins_with_the_real_weapons() {
        for profile in PROFILES {
            let mut fight = start(profile);
            let (mut frames, mut targets, mut left) = (0, Vec::new(), fight.encounter().enemies);
            while fight.game.state() == GameState::Flying && !fight.encounter().over() {
                frames += 1;
                assert!(
                    frames < 60 * 60 * 6,
                    "{profile:?}: nothing after six minutes"
                );
                let targeting = fight.game.app.world().resource::<Targeting>().clone();
                let Some((target, _)) = targeting.state() else {
                    fight.game.tap(KeyCode::KeyK);
                    continue;
                };
                if !targets.contains(&target) {
                    targets.push(target);
                }
                fight.game.hold(&[KeyCode::KeyJ]);
                if targeting.locked().is_some() && frames % 2 == 0 {
                    fight.game.hold(&[KeyCode::KeyL]);
                } else {
                    fight.game.release(&[KeyCode::KeyL]);
                }
                fight.chase(target);
                assert!(fight.encounter().left <= left, "nobody comes back");
                left = fight.encounter().left;
            }
            let health = fight.health(fight.player);
            println!("{profile:?}: {} s, health {health:?}", frames / 60);
            assert_eq!(fight.stage(), Stage::Won, "{profile:?}");
            assert_eq!(fight.stages(), [Stage::Ready, Stage::Active, Stage::Won]);
            assert_eq!(targets.len(), profile.enemies().len());
            assert!(fight.enemies().is_empty());
            let destroyed = fight.log().hits.iter().filter(|hit| hit.destroyed());
            assert_eq!(destroyed.count(), profile.enemies().len());
        }
    }

    #[test]
    fn a_player_who_does_nothing_loses() {
        for profile in PROFILES {
            let mut fight = start(profile);
            // Better shots than usual, or it would take minutes.
            fight.tuning().enemy.aim_error = 0.0;
            for _ in 0..240 {
                fight.game.fly(1.0);
                if fight.encounter().over() {
                    break;
                }
            }
            assert_eq!(fight.stages(), [Stage::Ready, Stage::Active, Stage::Lost]);
            assert_eq!(fight.game.state(), GameState::Crashed);
            assert_eq!(fight.log().crashes, 1);
            assert_eq!(fight.encounter().left, profile.enemies().len());
            // The enemies fly on, but there is nothing left to decide.
            let before = fight.encounter().clone();
            fight.game.fly(10.0);
            assert_eq!(*fight.encounter(), before);
            assert_eq!(fight.stages().len(), 3);
            assert_eq!(fight.log().crashes, 1);
        }
    }

    #[test]
    fn everybody_destroyed_in_the_same_tick_is_a_defeat() {
        for fps in FRAME_RATES {
            for player_first in [true, false] {
                let mut fight = start(Profile::A);
                fight.game.fps = fps;
                let (player, enemy) = (fight.player, fight.enemy());
                let mut shots = [(enemy, Team::Enemy, player), (player, Team::Player, enemy)];
                if !player_first {
                    shots.reverse();
                }
                for (attacker, team, target) in shots {
                    fight.request(attacker, team, target, 500.0);
                }
                fight.game.fly(1.0);
                assert_eq!(fight.log().hits.len(), 2, "both were hit");
                assert!(fight.enemies().is_empty());
                assert_eq!(fight.stage(), Stage::Lost, "{fps} FPS, {player_first}");
                assert_eq!(fight.game.state(), GameState::Crashed);
                assert_eq!(fight.log().crashes, 1);
                let results = fight
                    .stages()
                    .iter()
                    .filter(|stage| **stage != Stage::Ready);
                assert_eq!(results.collect::<Vec<_>>(), [&Stage::Lost]);
                assert!(!fight.announced().1);
            }
        }
    }

    #[test]
    fn a_crash_in_the_tick_of_the_last_shot_is_a_defeat() {
        for fps in FRAME_RATES {
            let mut fight = start(Profile::A);
            fight.game.fps = fps;
            fight.game.place(Vec3::new(0.0, 0.5, 0.0), 0.0, 200.0);
            fight.win();
            assert_eq!(fight.game.state(), GameState::Crashed);
            assert_eq!(fight.stage(), Stage::Lost);
            fight.game.fly(1.0);
            assert_eq!(fight.stage(), Stage::Lost);
            assert_eq!(fight.encounter().left, 1);
        }
    }

    #[test]
    fn who_wins_one_tick_earlier_has_won_at_every_frame_rate() {
        for fps in FRAME_RATES {
            let mut fight = start(Profile::A);
            fight.game.fps = fps;
            let (player, enemy) = (fight.player, fight.enemy());
            // The enemy goes down in tick 5, its last shots arrive from tick 6 on. At 8 FPS that is the same
            // frame.
            fight.game.app.add_systems(
                FixedUpdate,
                (move |mut tick: Local<u32>, mut requests: MessageWriter<DamageRequest>| {
                    *tick += 1;
                    let (attacker, team, target) = match *tick {
                        5 => (player, Team::Player, enemy),
                        6..30 => (enemy, Team::Enemy, player),
                        _ => return,
                    };
                    requests.write(DamageRequest {
                        attacker,
                        team,
                        target,
                        amount: 500.0,
                    });
                })
                .after(flight::fly)
                .before(judge)
                .before(crate::cannon::fire),
            );
            fight.game.fly(1.0);
            assert_eq!(fight.stage(), Stage::Won, "{fps} FPS");
            assert_eq!(fight.game.state(), GameState::Flying);
            assert_eq!(fight.health(player), Some(100.0));
            assert_eq!(fight.log().hits.len(), 1);
        }
    }

    #[test]
    fn shots_in_the_air_do_no_harm_after_a_victory() {
        let mut fight = start(Profile::A);
        fight.tuning().enemy.aim_error = 0.0;
        while fight.flying().is_empty() {
            fight.game.frames(1);
        }
        // Until one of them would hit in the next moment.
        fight.game.frames(12);
        fight.win();
        assert_eq!(fight.stage(), Stage::Won);
        assert!(!fight.flying().is_empty());
        let (hits, health) = (fight.log().hits.len(), fight.health(fight.player));
        // Even one that hits for certain.
        fight.request(Entity::PLACEHOLDER, Team::Enemy, fight.player, 500.0);
        fight.game.fly(5.0);
        assert_eq!(fight.log().hits.len(), hits);
        assert_eq!(fight.health(fight.player), health);
        assert!(fight.flying().is_empty(), "they do not stay either");
        assert_eq!(fight.stage(), Stage::Won);
        assert_eq!(fight.game.state(), GameState::Flying);
    }

    #[test]
    fn a_crash_after_the_victory_does_not_change_the_result() {
        let mut fight = start(Profile::B);
        fight.game.fly(1.0);
        fight.win();
        assert!(fight.announced().1);
        fight.game.crash();
        fight.game.frames(2);
        assert_eq!(fight.stage(), Stage::Won);
        assert_eq!(fight.stages(), [Stage::Ready, Stage::Won]);
        assert_eq!(fight.game.screen(), Some("AIRCRAFT LOST".into()));
        assert!(fight.body().contains("already won"), "{}", fight.body());
        assert!(!fight.announced().1, "one message at a time");
    }

    #[test]
    fn an_enemy_that_flies_into_the_sea_counts_as_destroyed() {
        let mut fight = start(Profile::B);
        for left in [2, 1, 0] {
            assert!(!fight.encounter().over());
            let enemy = fight.enemies()[0];
            let world = fight.game.app.world_mut();
            world.get_mut::<FlightState>(enemy).unwrap().position.y = -5.0;
            fight.tick();
            assert_eq!(fight.encounter().left, left);
        }
        assert_eq!(fight.stage(), Stage::Won);
        assert!(fight.log().hits.is_empty());
    }

    #[test]
    fn it_begins_with_the_first_hit_or_when_the_enemies_may_attack() {
        let grace = Tuning::default().enemy.attack_grace as f64;
        for fps in FRAME_RATES {
            let mut fight = start(Profile::A);
            fight.game.fps = fps;
            fight.game.fly(grace - 0.3);
            assert_eq!(fight.stage(), Stage::Ready, "{fps} FPS");
            fight.game.fly(0.5);
            assert_eq!(fight.stage(), Stage::Active, "{fps} FPS");

            fight.game.tap(KeyCode::KeyR);
            assert_eq!(fight.stage(), Stage::Ready);
            let enemy = fight.enemy();
            fight.request(fight.player, Team::Player, enemy, 8.0);
            fight.tick();
            assert_eq!(fight.stage(), Stage::Active, "{fps} FPS");
        }
    }

    #[test]
    fn a_pause_stops_it_and_a_restart_out_of_the_pause_begins_anew() {
        let fresh = tests::fresh();
        for seconds in [2.0, 9.0] {
            let mut fight = start(Profile::B);
            let begin = fight.encounter().clone();
            fight.game.fly(seconds);
            fight.game.tap(KeyCode::Escape);
            fight.game.frames(1);
            assert_eq!(fight.game.state(), GameState::Paused);
            let before = (fight.encounter().clone(), fight.pilots(), fight.flying());
            assert_ne!(before.0, begin);
            fight.game.fly(20.0);
            let after = (fight.encounter().clone(), fight.pilots(), fight.flying());
            assert!(before == after, "{seconds} s");
            fight.game.tap(KeyCode::KeyR);
            assert_eq!(*fight.encounter(), begin);
            fight.game.assert_fresh(&fresh, "out of the pause");
        }
    }

    #[test]
    fn a_restart_leaves_nothing_behind_from_any_stage() {
        let fresh = tests::fresh();
        type Before = fn(&mut Fight);
        let situations: [(&str, KeyCode, Before); 8] = [
            ("ready", KeyCode::KeyR, |f| f.game.fly(1.0)),
            ("active", KeyCode::KeyR, |f| {
                f.game.fly(8.0);
                assert_eq!(f.stage(), Stage::Active);
            }),
            (
                "under fire, with a missile on its way",
                KeyCode::KeyR,
                |f| {
                    f.game.tap(KeyCode::KeyK);
                    f.game.hold(&[KeyCode::KeyJ]);
                    f.game.fly(1.5);
                    f.game.tap(KeyCode::KeyL);
                    let enemy = f.enemies()[0];
                    f.request(enemy, Team::Enemy, f.player, 30.0);
                    f.game.frames(2);
                    f.game.release(&[KeyCode::KeyJ]);
                    assert!(!f.flying().is_empty() && f.sounds() > 0);
                },
            ),
            ("paused", KeyCode::KeyR, |f| {
                f.game.fly(7.0);
                f.game.tap(KeyCode::Escape);
                f.game.frames(3);
                assert_eq!(f.game.state(), GameState::Paused);
            }),
            ("won", KeyCode::KeyR, |f| {
                f.win();
                f.game.frames(5);
                assert_eq!(f.stage(), Stage::Won);
            }),
            ("won, with the other key", KeyCode::Enter, |f| {
                f.win();
                f.game.fly(2.0);
                assert_eq!(f.stage(), Stage::Won);
            }),
            ("won and paused", KeyCode::KeyR, |f| {
                f.win();
                f.game.tap(KeyCode::Escape);
                f.game.frames(3);
                assert_eq!(f.game.state(), GameState::Paused);
            }),
            ("lost", KeyCode::Enter, |f| {
                f.lose();
                f.game.fly(1.0);
            }),
        ];
        for profile in PROFILES {
            let mut fight = start(profile);
            let begin = (fight.encounter().clone(), fight.pilots());
            let entities = fight.game.entities();
            for round in 0..3 * situations.len() {
                let (name, key, before) = situations[round % situations.len()];
                let how = format!("{profile:?}, round {round}, {name}");
                let old = fight.enemies();
                before(&mut fight);
                fight.game.tap(key);
                assert_eq!((fight.encounter().clone(), fight.pilots()), begin, "{how}");
                fight.game.assert_fresh(&fresh, &how);
                assert_eq!(fight.game.entities(), entities, "{how}");
                assert!(
                    fight.enemies().iter().all(|new| !old.contains(new)),
                    "{how}"
                );
                assert!(fight.flying().is_empty() && fight.sounds() == 0, "{how}");
                assert_eq!(fight.health(fight.player), Some(100.0), "{how}");
                let world = fight.game.app.world();
                assert_eq!(*world.resource::<Targeting>(), default(), "{how}");
                let rack = world.get::<Rack>(fight.player).unwrap();
                assert_eq!(*rack, Rack::new(Tuning::default().combat.missiles), "{how}");
                fight.game.release(&[key]);
                fight.game.frames(1);
            }
        }
    }

    #[test]
    fn a_pause_after_the_victory_goes_on_and_does_not_restart() {
        let mut fight = start(Profile::A);
        fight.win();
        let place = fight.game.flight().position;
        for key in [KeyCode::Escape, KeyCode::Enter] {
            fight.game.tap(KeyCode::Escape);
            fight.game.frames(2);
            assert_eq!(fight.game.state(), GameState::Paused);
            assert!(!fight.announced().1, "its keys mean something else here");
            fight.game.tap(key);
            fight.game.frames(2);
            assert!(fight.announced().1);
            assert_eq!(fight.game.state(), GameState::Flying, "{key:?}");
            assert_eq!(fight.stage(), Stage::Won);
        }
        assert!(
            fight.game.flight().position.z < place.z,
            "still the same flight"
        );
    }

    #[test]
    fn the_confirm_key_does_nothing_as_long_as_it_is_not_over() {
        let mut fight = start(Profile::A);
        fight.game.fly(8.0);
        let clock = fight.encounter().clock;
        fight.game.tap(KeyCode::Enter);
        fight.game.frames(1);
        assert!(fight.encounter().clock > clock);
    }

    #[test]
    fn the_instruments_name_goal_count_and_result() {
        let mut fight = start(Profile::B);
        let line = |fight: &mut Fight| fight.announced().0.unwrap();
        assert_eq!(
            line(&mut fight),
            "TEST ENCOUNTER B\nDESTROY 3 ENEMIES\nK / G / RS PRESS   choose target"
        );
        let enemy = fight.enemies()[0];
        fight.request(fight.player, Team::Player, enemy, 500.0);
        fight.game.frames(2);
        assert_eq!(line(&mut fight), "TEST ENCOUNTER B\nENEMIES LEFT  2 OF 3");
        assert!(!fight.announced().1);
        fight.lose();
        fight.game.frames(1);
        assert_eq!(line(&mut fight), "TEST ENCOUNTER B\nLOST");
        assert_eq!(fight.game.screen(), Some("ENCOUNTER LOST".into()));
        assert!(fight.body().contains("1 of 3 enemies destroyed"));
        fight.game.tap(KeyCode::KeyR);
        assert_eq!(fight.game.screen(), None);
        fight.win();
        fight.game.frames(1);
        assert_eq!(
            fight.announced(),
            (Some("TEST ENCOUNTER B\nWON".into()), true)
        );
        assert_eq!(
            fight.game.screen(),
            None,
            "no screen in front of the flight"
        );
        fight.game.tap(KeyCode::KeyR);
        assert!(!fight.announced().1);

        let mut fight = start(Profile::A);
        assert_eq!(
            line(&mut fight),
            "TEST ENCOUNTER A\nDESTROY THE ENEMY\nK / G / RS PRESS   choose target"
        );
    }

    #[test]
    fn a_flight_without_it_has_neither_a_count_nor_an_end() {
        let mut fight = Fight::new();
        assert!(!fight.game.app.world().contains_resource::<Encounter>());
        fight.win();
        fight.game.fly(1.0);
        assert_eq!(fight.announced(), (None, false));
        assert_eq!(fight.game.state(), GameState::Flying);
        let place = fight.game.flight().position;
        fight.game.tap(KeyCode::Enter);
        fight.game.frames(1);
        assert!(fight.game.flight().position.z < place.z, "no restart");
        fight.game.crash();
        assert_eq!(fight.game.screen(), Some("AIRCRAFT LOST".into()));
    }

    #[test]
    fn every_profile_has_a_name_for_the_command_line() {
        assert_eq!(["a", "b"].map(Profile::from_id), PROFILES.map(Some));
        assert_eq!(Profile::from_id("c"), None);
    }
}
