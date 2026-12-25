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
    GameState,
    combat::{self, Hit},
    config::Tuning,
    damage::DamageState,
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
            Self::A => vec![(Vec3::new(-1385.0, 450.0, -100.0), PI)],
            Self::B => vec![
                (Vec3::new(-1385.0, 450.0, -100.0), PI),
                (Vec3::new(-300.0, 500.0, -100.0), 200_f32.to_radians()),
                (Vec3::new(-2500.0, 550.0, 0.0), 160_f32.to_radians()),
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
    /// The player has left before it was decided, by the seat or back to the airfield. Neither won nor lost.
    Aborted,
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
        matches!(self.stage, Stage::Won | Stage::Lost | Stage::Aborted)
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

/// Last in every tick, and once more when a flight ends between two ticks.
pub fn judge(
    time: Res<Time>,
    state: Res<State<GameState>>,
    next: Res<NextState<GameState>>,
    tuning: Res<Tuning>,
    mut encounter: ResMut<Encounter>,
    mut hits: MessageReader<Hit>,
    player: Single<&DamageState, With<Player>>,
    enemies: Query<(), With<Pilot>>,
) {
    let hit = hits.read().count() > 0;
    if encounter.over() {
        return;
    }
    let state = match *next {
        NextState::Pending(next) => next,
        _ => *state.get(),
    };
    let left = matches!(state, GameState::Ejected | GameState::Recovered);
    encounter.clock += time.delta_secs();
    encounter.left = enemies.iter().count();
    if !player.alive() {
        encounter.stage = Stage::Lost;
    } else if encounter.left == 0 {
        encounter.stage = Stage::Won;
    } else if left {
        encounter.stage = Stage::Aborted;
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
        cannon::Shot,
        combat::{DamageRequest, Source, Team, TestTargets, tests::Fight},
        damage::{Condition, Part, Spot},
        decoy::{Decoy, Dispenser},
        flight::{self, FlightState},
        hud,
        missile::{Missile, Rack},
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
                        source: Source::Script,
                        spot: Spot::Only(Part::Hull),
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
    fn leaving_the_aircraft_aborts_the_encounter_once() {
        for profile in PROFILES {
            for (won, stage, title) in [
                (false, Stage::Aborted, "EJECTED"),
                (true, Stage::Won, "EJECTED"),
            ] {
                let mut fight = start(profile);
                let all = fight.enemies();
                fight.strike(all[0], Part::Hull, 100.0);
                if won {
                    for &enemy in &all {
                        fight.strike(enemy, Part::Hull, 100.0);
                    }
                    fight.game.frames(2);
                    assert_eq!(fight.stage(), Stage::Won);
                } else if profile == Profile::A {
                    // It is decided already.
                    continue;
                }
                for _ in 0..2 {
                    fight.game.tap(KeyCode::Backspace);
                    fight.game.frames(1);
                }
                assert_eq!(fight.game.state(), GameState::Ejected);
                assert_eq!(fight.stage(), stage);
                // Whoever is hit or falls now changes nothing any more.
                let left = fight.enemies().len();
                for enemy in fight.enemies() {
                    fight.strike(enemy, Part::Hull, 100.0);
                }
                fight.game.fly(3.0);
                assert_eq!((fight.stage(), fight.enemies().len()), (stage, left));
                assert_eq!(fight.game.screen(), Some(title.into()));
                let ends = fight.game.app.world().resource::<Stages>().0.clone();
                let ends = ends
                    .iter()
                    .filter(|s| matches!(s, Stage::Won | Stage::Lost));
                assert_eq!(ends.count(), won as usize);
                fight.game.tap(KeyCode::Enter);
                fight.game.frames(1);
                assert_eq!(fight.stage(), Stage::Ready);
                assert_eq!(fight.enemies().len(), all.len());
            }
        }
    }

    #[test]
    fn an_enemy_without_an_engine_gives_up_and_counts_once() {
        let mut fight = start(Profile::A);
        fight.game.fly(1.0);
        let enemy = fight.enemies()[0];
        fight.strike(enemy, Part::Engine(0), 100.0);
        let mut seconds = 0.0;
        while !fight.encounter().over() {
            fight.game.fly(0.25);
            seconds += 0.25;
            assert!(seconds < 45.0, "an endless enemy");
        }
        assert!(seconds > 8.0, "after {seconds} s");
        assert_eq!((fight.stage(), fight.encounter().left), (Stage::Won, 0));
        assert_eq!(fight.log().hits.len(), 1, "nobody has shot it down");
        fight.game.fly(5.0);
        let stages = &fight.game.app.world().resource::<Stages>().0;
        assert_eq!(stages.iter().filter(|s| **s == Stage::Won).count(), 1);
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
    fn after_the_victory_the_last_missile_lets_go() {
        for (won, health) in [(false, 70.0), (true, 100.0)] {
            let mut fight = start(Profile::A);
            fight.game.fly(1.0);
            fight.chased_from(800.0);
            fight.game.fly(1.0);
            if won {
                fight.win();
                assert_eq!(fight.stage(), Stage::Won);
            }
            fight.game.fly(3.0);
            assert_eq!(fight.missiles_flying(), 0);
            assert_eq!(fight.health(fight.player), Some(health));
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
                    f.chased_from(900.0);
                    f.game.tap(KeyCode::KeyM);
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
                let tuning = Tuning::default();
                let slots = &tuning.profile(Aircraft::F14).slots;
                assert_eq!(*rack, Rack::new(slots, u32::MAX), "{how}");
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

    /// Counts what happened, so that a long test cannot pass because nothing did.
    #[derive(Default, Debug)]
    struct Tally {
        flights: usize,
        won: usize,
        lost: usize,
        aborted: usize,
        pauses: usize,
        launches: usize,
        flares: usize,
        hits: usize,
        loops: usize,
    }

    /// Somebody presses everything at random for a long time: flies wildly or hunts, fires, launches, pauses,
    /// restarts, leaves the window, at changing frame rates. After every frame all rules have to hold.
    fn anything_goes(profile: Profile, seed: u64, seconds: f32) -> Tally {
        use KeyCode::*;
        let mut random = crate::Random::new(seed);
        let mut fight = start(profile);
        fight.game.frames(1);
        let fresh = fight.game.entities();
        let t = Tuning::default();
        let own = Aircraft::F14;
        let (enemies, full) = (profile.enemies().len(), t.profile(own).missiles());
        let most_shots = (t.gun(own).fire_rate * t.gun(own).lifetime).ceil() as usize + 1;
        let mut tally = Tally {
            flights: 1,
            ..default()
        };
        let (mut clock, mut flight, mut hunting) = (0.0, 0.0, true);
        let (mut rack, mut stage, mut looping) = (full, Stage::Ready, false);
        let mut flares = t.profile(own).decoys;
        while clock < seconds {
            if random.unit() < 0.01 {
                fight.game.fps =
                    [8.0, 24.0, 60.0, 60.0, 144.0, 240.0][(random.unit() * 6.0) as usize];
            }
            let frame = 1.0 / fight.game.fps as f32;
            let now_and_then =
                |random: &mut crate::Random, every: f32| random.unit() < frame / every;
            if now_and_then(&mut random, 8.0) {
                hunting = !hunting;
            }

            // Before the frame, to compare with.
            let before = (
                fight.game.state(),
                fight.game.flight(),
                fight.log().hits.len(),
            );
            let target = fight.game.app.world().resource::<Targeting>().state();
            let mut restarted = false;
            if now_and_then(&mut random, 40.0) {
                fight.game.tap(KeyR);
                restarted = true;
            } else if before.0.over() && now_and_then(&mut random, 1.5) {
                fight
                    .game
                    .tap(if random.unit() < 0.5 { Enter } else { Escape });
                restarted = true;
            } else if stage == Stage::Won && now_and_then(&mut random, 4.0) {
                restarted = before.0 != GameState::Paused;
                fight.game.tap(Enter);
            } else if now_and_then(
                &mut random,
                if before.0 == GameState::Paused {
                    1.0
                } else {
                    15.0
                },
            ) {
                fight.game.tap(Escape);
                restarted = before.0.over();
            } else if now_and_then(&mut random, 60.0) {
                // The seat, if nothing comes between the two presses.
                fight.game.tap(Backspace);
                fight.game.frames(1);
                fight.game.tap(Backspace);
            } else if let Some((target, _)) = target
                && hunting
                && fight.health(target).is_some()
            {
                fight.game.hold(&[KeyJ]);
                for key in [KeyL, KeyM] {
                    if now_and_then(&mut random, 1.0) {
                        fight.game.hold(&[key]);
                    } else {
                        fight.game.release(&[key]);
                    }
                }
                fight.chase(target);
            } else {
                for key in [
                    KeyA, KeyD, KeyS, KeyW, KeyE, KeyQ, ShiftLeft, Space, KeyJ, KeyL, KeyM, KeyN,
                    KeyC, KeyH,
                ] {
                    if now_and_then(&mut random, 1.5) {
                        if random.unit() < 0.5 {
                            fight.game.hold(&[key]);
                        } else {
                            fight.game.release(&[key]);
                        }
                    }
                }
                if now_and_then(&mut random, 1.0) {
                    fight.game.tap(KeyK);
                }
                fight.game.frames(1);
            }
            clock += frame;

            let state = fight.game.state();
            // Whose flight ends in the very frame of the press sees that first, see `game_flow`.
            restarted &= before.0.over() || !state.over();
            if restarted {
                assert_eq!(state, GameState::Flying);
                // Everything as new, and nothing more or less than in the first flight.
                assert_eq!(fight.stage(), Stage::Ready);
                assert_eq!(fight.enemies().len(), enemies);
                assert_eq!(fight.health(fight.player), Some(100.0));
                assert!(
                    !fight
                        .game
                        .app
                        .world()
                        .resource::<Targeting>()
                        .state()
                        .is_some()
                );
                fight.game.frames(1);
                // The trails begin when something moves fast enough, so there may be a few less.
                assert!(
                    fight.game.entities() <= fresh + 1,
                    "{} of {fresh}",
                    fight.game.entities()
                );
                fight
                    .game
                    .app
                    .insert_resource(crate::combat::tests::Log::default());
                fight.game.app.insert_resource(Stages::default());
                tally.flights += 1;
                (flight, rack, stage) = (0.0, full, Stage::Ready);
                flares = t.profile(own).decoys;
                continue;
            }
            tally.pauses += (state == GameState::Paused && before.0 != state) as usize;
            if state == GameState::Paused && before.0 == GameState::Paused {
                assert_eq!(fight.game.flight().position, before.1.position);
                assert_eq!(fight.log().hits.len(), before.2, "nobody is hit in a pause");
            } else {
                flight += frame;
            }

            // Everybody is somewhere, and healthy or gone.
            let world = fight.game.app.world_mut();
            let mut all = world.query::<(&FlightState, &DamageState, Option<&Pilot>)>();
            for (flight, state, pilot) in all.iter(world) {
                assert!(flight.position.is_finite() && flight.velocity().is_finite());
                assert!((0.0..=100.0).contains(&state.health()));
                assert!(pilot.is_none() || state.alive(), "a wreck flies on");
            }
            let mut shots = world.query::<&Shot>();
            let sides = shots.iter(world).map(|shot| shot.team);
            let (ours, theirs): (Vec<_>, Vec<_>) = sides.partition(|team| *team == Team::Player);
            assert!(ours.len() <= most_shots, "{} shots", ours.len());
            assert!(theirs.len() <= 2 * most_shots, "{} shots", theirs.len());
            assert!(
                theirs.is_empty() || flight >= t.enemy.attack_grace - 0.2,
                "at {flight} s"
            );
            let mut missiles = world.query::<&Missile>();
            let sides = missiles.iter(world).map(|missile| missile.team());
            let (ours, theirs): (Vec<_>, Vec<_>) = sides.partition(|team| *team == Team::Player);
            assert!(ours.len() <= full as usize);
            // Their missile counts as an attack until it is over, so nobody launches a second one meanwhile.
            let mut chasing = world.query::<&Missile>();
            let chasing = chasing.iter(world).filter(|m| m.chases(fight.player));
            assert!(chasing.count() <= t.enemy.attackers as usize);
            assert!(theirs.len() <= enemies * t.combat.enemy_missiles as usize);
            assert!(
                theirs.is_empty() || flight >= t.enemy.attack_grace - 0.2,
                "at {flight} s"
            );
            let bursts = world.query::<&Decoy>().iter(world).count();
            assert!(bursts <= 1 + enemies, "{bursts} bursts");
            let left = world.get::<Rack>(fight.player).unwrap().left();
            assert!(
                left <= rack && rack - left <= 1,
                "{rack} to {left} missiles"
            );
            tally.launches += (rack - left) as usize;
            rack = left;
            assert!(fight.sounds() <= 4 * 12, "sounds pile up");
            let bursts = fight.game.app.world().get::<Dispenser>(fight.player);
            let bursts = bursts.unwrap().left();
            assert!(bursts <= flares && flares - bursts <= 1);
            tally.flares += (flares - bursts) as usize;
            flares = bursts;

            // One result, which nothing changes.
            let next = fight.stage();
            if stage != next {
                assert!(
                    !matches!(stage, Stage::Won | Stage::Lost | Stage::Aborted),
                    "{stage:?} to {next:?}"
                );
                tally.won += (next == Stage::Won) as usize;
                tally.lost += (next == Stage::Lost) as usize;
                tally.aborted += (next == Stage::Aborted) as usize;
                stage = next;
            } else if fight.encounter().over() {
                assert_eq!(fight.log().hits.len(), before.2, "a hit after the end");
            }
            assert!(!state.over() || fight.encounter().over());
            if before.0.over() {
                assert_eq!(state, before.0, "a flight ends once");
                assert_eq!(fight.log().hits.len(), before.2, "a hit after the end");
            }
            assert_eq!(fight.enemies().is_empty(), fight.encounter().left == 0);
            tally.hits += fight.log().hits.len() - before.2;
            let loops = fight.game.flight().looping();
            tally.loops += (loops && !looping) as usize;
            looping = loops;

            // Every hit belongs to somebody of the other side, and nobody is destroyed twice.
            let hits = &fight.log().hits;
            for (i, hit) in hits.iter().enumerate().skip(before.2) {
                assert_ne!(hit.target, hit.attacker);
                assert_eq!(hit.team == Team::Player, hit.target == fight.player);
                let mut earlier = hits[..i].iter().rev();
                let last = earlier.find(|other| other.target == hit.target);
                let health = last.map_or(100.0, |last| last.health_left);
                // What a shot takes, or a missile, which takes less beside flares. Or all that was left.
                let most = if hit.target == fight.player {
                    t.missile(crate::enemy::AIRCRAFT).damage * t.enemy.launch_damage
                } else {
                    let kinds = crate::profile::count(&t.profile(own).slots).into_iter();
                    let costs = kinds.map(|(kind, _)| t.profiles.missile(kind).damage);
                    costs.fold(0.0, f32::max)
                };
                let (left, cost) = (hit.health_left, health - hit.health_left);
                assert!(
                    health > 0.0 && cost.fract() == 0.0 && (1.0..=most).contains(&cost),
                    "{health} to {left}"
                );
            }
            assert!(fight.log().crashes <= 1);
        }
        tally
    }

    fn anything_goes_for(seconds: f32, seeds: std::ops::Range<u64>) {
        std::thread::scope(|scope| {
            let runs: Vec<_> = seeds
                .map(|seed| {
                    let profile = PROFILES[seed as usize % 2];
                    scope.spawn(move || (profile, seed, anything_goes(profile, seed, seconds)))
                })
                .collect();
            let mut all = Vec::new();
            for run in runs {
                let (profile, seed, tally) = run.join().unwrap();
                println!("{profile:?} {seed}: {tally:?}");
                all.push(tally);
            }
            // Everything came up at least once.
            let sum = |of: fn(&Tally) -> usize| all.iter().map(of).sum::<usize>();
            assert!(sum(|t| t.flights) > all.len() && sum(|t| t.pauses) > 0);
            assert!(sum(|t| t.won) > 0 && sum(|t| t.lost) > 0);
            assert!(sum(|t| t.launches) > 0 && sum(|t| t.hits) > 0 && sum(|t| t.loops) > 0);
            assert!(sum(|t| t.flares) > 0 && sum(|t| t.aborted) > 0);
        });
    }

    #[test]
    fn the_rules_hold_whatever_the_player_does() {
        anything_goes_for(120.0, 0..4);
    }

    #[test]
    #[ignore = "the same for three hours"]
    fn the_rules_hold_for_hours() {
        anything_goes_for(900.0, 100..112);
    }

    /// How well somebody plays. A person sees everything late, does not aim exactly and only has keys.
    #[derive(Clone, Copy)]
    struct Person {
        name: &'static str,
        /// Seconds from the picture to the finger.
        late: f32,
        /// Radians off the aim that do not disturb this person yet, and how far the hand wanders.
        sloppy: f32,
        /// Seconds from the lock to the launch.
        launch: f32,
        /// Turns away from an attack that was seen.
        dodges: bool,
        /// How often it thinks of the flares, and from how far away it launches.
        flares: f32,
        near: f32,
    }

    const PERSONS: [Person; 3] = [
        Person {
            name: "beginner",
            late: 0.45,
            sloppy: 0.12,
            launch: 1.0,
            dodges: false,
            flares: 0.6,
            near: 3000.0,
        },
        Person {
            name: "average",
            late: 0.3,
            sloppy: 0.06,
            launch: 0.5,
            dodges: true,
            flares: 0.85,
            near: 1500.0,
        },
        Person {
            name: "practised",
            late: 0.2,
            sloppy: 0.03,
            launch: 0.3,
            dodges: true,
            flares: 1.0,
            near: 900.0,
        },
    ];

    #[derive(Debug, Default)]
    struct Outcome {
        won: bool,
        lost: bool,
        seconds: f32,
        health: f32,
        shot_down: usize,
        launched: u32,
        hits_taken: usize,
        loops: usize,
        locks: usize,
        /// Missiles of enemies, how many of them hit, and the bursts released by both sides.
        chased: usize,
        struck: usize,
        bursts: (u32, usize),
        /// What was struck, of which side, and the condition of the parts of the player at the end.
        parts: Vec<(Team, Part)>,
        worn: Vec<Condition>,
    }

    /// One encounter from the start to its end, at most five minutes.
    fn whole_fight(aircraft: Aircraft, profile: Profile, person: Person, seed: u64) -> Outcome {
        use KeyCode::*;
        const FPS: f32 = 60.0;
        let mut fight = start(profile);
        fight.game.app.insert_resource(aircraft);
        *fight.tuning() = Tuning::built_in(aircraft);
        fight.game.tap(KeyR);
        fight.game.frames(1);
        let mut random = crate::Random::new(seed);
        let phases = [random.range(0.0..6.0), random.range(0.0..6.0)];
        // What was to be seen in the last moments: way to the target, whether it is locked, whether somebody attacks.
        let mut seen = std::collections::VecDeque::new();
        let mut outcome = Outcome::default();
        let (mut locked_for, mut looping, mut was_locked, mut dodge) = (0.0, false, false, None);
        let (mut was_chased, mut answers, mut burning) = (false, false, false);
        while !fight.encounter().over() && outcome.seconds < 300.0 {
            outcome.seconds += 1.0 / FPS;
            let me = fight.game.flight();
            let targeting = fight.game.app.world().resource::<Targeting>().clone();
            let target = targeting.state().and_then(|(target, _)| {
                let state = fight.game.app.world().get::<FlightState>(target)?;
                Some(state.position + state.velocity() * 0.4)
            });
            let threat = {
                let world = fight.game.app.world_mut();
                let mut pilots = world.query::<&Pilot>();
                pilots.iter(world).any(|pilot| pilot.attack().threat())
            };
            let chased = {
                let world = fight.game.app.world_mut();
                let mut missiles = world.query::<&Missile>();
                missiles.iter(world).any(|m| m.chases(fight.player))
            };
            let theirs = {
                let world = fight.game.app.world_mut();
                let mut decoys = world.query::<&Decoy>();
                decoys.iter(world).any(|d| d.team == Team::Enemy)
            };
            outcome.bursts.1 += (theirs && !burning) as usize;
            burning = theirs;
            if chased && !was_chased {
                outcome.chased += 1;
                answers = random.unit() < person.flares;
            }
            was_chased = chased;
            outcome.locks += (targeting.locked().is_some() && !was_locked) as usize;
            was_locked = targeting.locked().is_some();
            outcome.loops += (me.looping() && !looping) as usize;
            looping = me.looping();
            seen.push_back((target, was_locked, threat || chased, chased));
            if seen.len() <= (person.late * FPS) as usize {
                fight.game.frames(1);
                continue;
            }
            let (target, locked, threat, chased) = seen.pop_front().unwrap();
            if chased && answers {
                fight.game.hold(&[KeyM]);
            } else {
                fight.game.release(&[KeyM]);
            }
            let Some(target) = target else {
                fight.game.release(&[KeyJ, KeyL]);
                fight.game.tap(KeyK);
                // Looks for it on the screen first.
                seen.clear();
                continue;
            };
            let wander = |i: usize| person.sloppy * (outcome.seconds * 1.3 + phases[i]).sin();
            let way = target - me.position;
            let off = flight::wrap_angle(way.x.atan2(-way.z) - me.heading) + wander(0);
            let up = way.y.atan2(way.xz().length()) - me.climb + wander(1);
            // Two of three attacks are dodged, to the side on which the enemy is not.
            dodge = match dodge {
                _ if !person.dodges || !threat => None,
                None => Some((random.unit() < 0.67).then_some(-off.signum())),
                going => going,
            };
            let (turn, climb) = match dodge.flatten() {
                Some(side) => (side, 1.0),
                None => (off, up),
            };
            locked_for = if locked { locked_for + 1.0 / FPS } else { 0.0 };
            let low = me.position.y < 120.0;
            for (key, wanted) in [
                (KeyA, turn < -person.sloppy),
                (KeyD, turn > person.sloppy),
                (KeyS, climb > person.sloppy || low),
                (KeyW, climb < -person.sloppy && !low),
                (KeyE, off.abs() < 0.4),
                (KeyQ, off.abs() > 1.0 && me.speed > 180.0),
                (
                    KeyJ,
                    off.abs().max(up.abs()) < 0.15 && way.length() < 1300.0,
                ),
                (
                    KeyL,
                    locked_for > person.launch
                        && locked_for % 2.0 < 1.0
                        && way.length() < person.near,
                ),
            ] {
                if wanted {
                    fight.game.hold(&[key]);
                } else {
                    fight.game.release(&[key]);
                }
            }
            fight.game.frames(1);
        }
        let rack = fight.game.app.world().get::<Rack>(fight.player).unwrap();
        let full = Tuning::default().profile(aircraft).missiles();
        outcome.launched = full - rack.left();
        let dispenser = fight.game.app.world().get::<Dispenser>(fight.player);
        outcome.bursts.0 = Tuning::default().profile(aircraft).decoys - dispenser.unwrap().left();
        outcome.won = fight.stage() == Stage::Won;
        outcome.lost = fight.stage() == Stage::Lost;
        outcome.health = fight.health(fight.player).unwrap();
        let state = fight.damage(fight.player);
        let combat = &Tuning::default().combat;
        let worn = state.parts().map(|(_, left)| Condition::of(left, combat));
        outcome.worn = worn.skip(1).collect();
        let hits = fight.log().hits.iter();
        outcome.parts = hits.map(|hit| (hit.team, hit.part)).collect();
        outcome.shot_down = profile.enemies().len() - fight.encounter().left;
        let taken = fight
            .log()
            .hits
            .iter()
            .filter(|hit| hit.team == Team::Player);
        outcome.hits_taken = taken.count();
        let mut health = 100.0;
        for hit in fight
            .log()
            .hits
            .iter()
            .filter(|hit| hit.team == Team::Player)
        {
            outcome.struck += (health - hit.health_left > 20.0) as usize;
            health = hit.health_left;
        }
        outcome
    }

    #[test]
    #[ignore = "prints how whole fights end, for tuning"]
    fn look_at_whole_fights() {
        const RUNS: u64 = 6;
        // How often each part was struck in all of them, and how the parts of the player were at the end.
        let parts = std::sync::Mutex::new(std::collections::BTreeMap::<String, usize>::new());
        std::thread::scope(|scope| {
            let parts = &parts;
            let mut lines = Vec::new();
            for profile in PROFILES {
                for person in PERSONS {
                    for aircraft in Aircraft::ALL {
                        let line = scope.spawn(move || {
                            let all: Vec<_> = (0..RUNS)
                                .map(|seed| whole_fight(aircraft, profile, person, seed))
                                .collect();
                            let mut parts = parts.lock().unwrap();
                            for outcome in &all {
                                for &(team, part) in &outcome.parts {
                                    let own = if team == Team::Player { aircraft.id() } else { "enemy" };
                                    *parts.entry(format!("{own} {part}")).or_default() += 1;
                                }
                                for condition in &outcome.worn {
                                    *parts.entry(format!("{} parts {condition:?}", aircraft.id())).or_default() += 1;
                                }
                            }
                            let count = |of: fn(&Outcome) -> bool| all.iter().filter(|o| of(o)).count();
                            let mean = |of: fn(&Outcome) -> f32| {
                                all.iter().map(of).sum::<f32>() / all.len() as f32
                            };
                            let mut times: Vec<_> = all.iter().map(|o| o.seconds).collect();
                            times.sort_by(f32::total_cmp);
                            format!(
                                "{profile:?} {:9} {}: won {} lost {} of {RUNS}, {:.0} / {:.0} / {:.0} s, health {:.0}, shot down {:.1}, missiles {:.1}, hits taken {:.1}, chased {:.1}, struck {:.1}, flares {:.1} against {:.1}, locks {:.1}, loops {:.1}",
                                person.name,
                                aircraft.id(),
                                count(|o| o.won),
                                count(|o| o.lost),
                                times[0],
                                times[times.len() / 2],
                                times[times.len() - 1],
                                mean(|o| o.health),
                                mean(|o| o.shot_down as f32),
                                mean(|o| o.launched as f32),
                                mean(|o| o.hits_taken as f32),
                                mean(|o| o.chased as f32),
                                mean(|o| o.struck as f32),
                                mean(|o| o.bursts.0 as f32),
                                mean(|o| o.bursts.1 as f32),
                                mean(|o| o.locks as f32),
                                mean(|o| o.loops as f32),
                            )
                        });
                        lines.push(line);
                    }
                }
            }
            for line in lines {
                println!("{}", line.join().unwrap());
            }
        });
        println!("parts: {:?}", parts.into_inner().unwrap());
    }
}
