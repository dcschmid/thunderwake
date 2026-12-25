//! What is heard. Like the effects it only reads what has happened and never changes the fight.
//!
//! `play` turns outcomes into cues, at most one of each kind per frame, and every cue becomes a `Voice`: an
//! entity with the sound on it. Each voice counts its own time and then disappears, so nothing piles up,
//! not even on a computer without a sound device, where Bevy plays nothing and removes nothing.

use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use bevy::{
    audio::Volume,
    ecs::entity::EntityHashSet,
    log::{
        LogPlugin,
        tracing_subscriber::fmt::{self, writer::MakeWriterExt},
    },
    prelude::*,
};

use crate::{
    GameState,
    cannon::Shot,
    combat::{Hit, Team},
    config::Tuning,
    decoy::Decoy,
    enemy::{Attack, Fallen, Pilot},
    flight::{Crashed, Player, Shown},
    missile::{Impact, Missile},
    target::{Lock, Targeting},
};

/// Everything that can be heard.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cue {
    /// A shot of the player.
    Cannon,
    EnemyCannon,
    Launch,
    /// Somebody releases flares and chaff.
    Flares,
    /// A missile is on its way to the player. Heard again and again until that is over.
    Incoming,
    Locked,
    LockLost,
    /// Somebody else was hit.
    Hit,
    /// The player was hit.
    Damage,
    /// An enemy begins to aim.
    Warning,
    /// A missile hits something.
    Impact,
    /// An aircraft is destroyed.
    Explosion,
}

const CUES: [Cue; 12] = [
    Cue::Cannon,
    Cue::EnemyCannon,
    Cue::Launch,
    Cue::Flares,
    Cue::Incoming,
    Cue::Locked,
    Cue::LockLost,
    Cue::Hit,
    Cue::Damage,
    Cue::Warning,
    Cue::Impact,
    Cue::Explosion,
];
/// So many voices of the same cue at once at most.
const VOICES: usize = 4;
/// Seconds a voice stays after its sound, because the sound device is always a little late.
const LINGER: f32 = 0.3;
/// Metres at which something is half as loud.
const HALF: f32 = 400.0;

impl Cue {
    /// File, length in seconds and loudness. The files are made by `tools/build_sounds.py`.
    fn sound(self) -> (&'static str, f32, f32) {
        match self {
            Cue::Cannon => ("cannon", 0.20, 0.42),
            Cue::EnemyCannon => ("enemy_cannon", 0.26, 0.90),
            Cue::Launch => ("launch", 1.30, 0.55),
            Cue::Flares => ("flares", 0.80, 0.55),
            Cue::Incoming => ("incoming", 0.44, 0.34),
            Cue::Locked => ("locked", 0.22, 0.34),
            Cue::LockLost => ("lock_lost", 0.22, 0.28),
            Cue::Hit => ("hit", 0.14, 0.55),
            Cue::Damage => ("damage", 0.45, 0.80),
            Cue::Warning => ("warning", 0.56, 0.32),
            Cue::Impact => ("impact", 0.90, 0.80),
            Cue::Explosion => ("explosion", 2.20, 1.00),
        }
    }
}

#[derive(Resource, Default)]
pub struct Sounds(Vec<Handle<AudioSource>>);

/// A sound that is being played.
#[derive(Component, Debug)]
pub struct Voice {
    pub cue: Cue,
    /// Seconds until it is removed.
    left: f32,
}

pub fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    let load = |cue: Cue| assets.load(format!("sounds/{}.wav", cue.sound().0));
    commands.insert_resource(Sounds(CUES.map(load).to_vec()));
}

/// Finds out what has happened since the last frame and lets it be heard.
pub fn play(
    mut commands: Commands,
    tuning: Res<Tuning>,
    sounds: Res<Sounds>,
    player: Single<(Entity, &Shown), With<Player>>,
    news: (
        Query<&Shot, Added<Shot>>,
        Query<&Missile>,
        Query<&Missile, Added<Missile>>,
        Query<&Decoy, Added<Decoy>>,
        Query<(Entity, &Pilot)>,
    ),
    targeting: Res<Targeting>,
    mut hits: MessageReader<Hit>,
    mut impacts: MessageReader<Impact>,
    (mut crashes, mut falls): (MessageReader<Crashed>, MessageReader<Fallen>),
    voices: Query<&Voice>,
    mut last_lock: Local<Option<(Entity, Lock)>>,
    mut last_aims: Local<EntityHashSet>,
) {
    // How loud each cue is in this frame. Two of the same at the same moment are one.
    let mut heard = [0.0f32; CUES.len()];
    let mut hear = |cue: Cue, loudness: f32| {
        let level = &mut heard[cue as usize];
        *level = level.max(loudness);
    };
    let (player, aircraft) = *player;
    let from = |place: Vec3| HALF / (HALF + place.distance(aircraft.position));
    let (shots, missiles, launched, decoys, pilots) = news;

    for shot in &shots {
        match shot.team {
            Team::Player => hear(Cue::Cannon, 1.0),
            Team::Enemy => hear(Cue::EnemyCannon, from(shot.position).max(0.5)),
        }
    }
    for missile in &launched {
        match missile.team() {
            Team::Player => hear(Cue::Launch, 1.0),
            Team::Enemy => hear(Cue::Launch, from(missile.position).max(0.5)),
        }
    }
    for decoy in &decoys {
        match decoy.team {
            Team::Player => hear(Cue::Flares, 1.0),
            Team::Enemy => hear(Cue::Flares, from(decoy.position)),
        }
    }
    // One after the other, never two at once.
    if missiles.iter().any(|missile| missile.chases(player))
        && !voices.iter().any(|voice| voice.cue == Cue::Incoming)
    {
        hear(Cue::Incoming, 1.0);
    }
    for hit in hits.read() {
        match (hit.target == player, hit.destroyed()) {
            // The end of the player is a `Crashed`, whatever has caused it.
            (true, true) => {}
            (true, false) => hear(Cue::Damage, 1.0),
            (false, true) => hear(Cue::Explosion, from(hit.position).max(0.4)),
            // Far away as loud as close by: it tells the player that the aim is good.
            (false, false) => hear(Cue::Hit, 1.0),
        }
    }
    for impact in impacts.read() {
        hear(Cue::Impact, from(impact.position).max(0.4));
    }
    for Fallen(end) in falls.read() {
        hear(Cue::Explosion, from(end.position).max(0.4));
    }
    if crashes.read().count() > 0 {
        hear(Cue::Explosion, 1.0);
    }

    let lock = targeting.state();
    if let Some((target, now)) = lock {
        // Only of the same target: a new one has not lost anything.
        let before = last_lock.filter(|(last, _)| *last == target);
        let before = before.map(|(_, lock)| lock);
        if now == Lock::Locked && before != Some(Lock::Locked) {
            hear(Cue::Locked, 1.0);
        } else if now == Lock::Lost && before == Some(Lock::Locked) {
            hear(Cue::LockLost, 1.0);
        }
    }
    *last_lock = lock;

    let aims = pilots.iter().filter(|(_, pilot)| pilot.attack().threat());
    let aims: EntityHashSet = aims
        .inspect(|(enemy, pilot)| {
            if matches!(pilot.attack(), Attack::Aim(_)) && !last_aims.contains(enemy) {
                hear(Cue::Warning, 1.0);
            }
        })
        .map(|(enemy, _)| enemy)
        .collect();
    *last_aims = aims;

    for (cue, loudness) in CUES.into_iter().zip(heard) {
        let playing = voices.iter().filter(|voice| voice.cue == cue).count();
        let volume = loudness * cue.sound().2 * tuning.sound.volume;
        if volume <= 0.0 || playing >= VOICES {
            continue;
        }
        commands.spawn((
            Voice {
                cue,
                left: cue.sound().1 + LINGER,
            },
            AudioPlayer::new(sounds.0.get(cue as usize).cloned().unwrap_or_default()),
            PlaybackSettings::ONCE.with_volume(Volume::Linear(volume)),
        ));
    }
}

/// Removes voices that are over, and holds the others while the game is paused. Virtual time stands still
/// then, so they do not run out either.
pub fn update(
    mut commands: Commands,
    time: Res<Time>,
    state: Res<State<GameState>>,
    mut voices: Query<(Entity, &mut Voice, Option<&AudioSink>)>,
) {
    let paused = *state.get() == GameState::Paused;
    for (entity, mut voice, sink) in &mut voices {
        voice.left -= time.delta_secs();
        if voice.left <= 0.0 {
            commands.entity(entity).despawn();
        } else if let Some(sink) = sink
            && sink.is_paused() != paused
        {
            sink.toggle_playback();
        }
    }
}

/// Where the sound library reports what goes wrong, from a thread of its own.
const REPORTER: &str = "rodio::stream";
/// So many of its reports are written, all further ones say the same.
const WRITTEN: u32 = 5;
/// More of them within a second only come from a device that is gone.
const USUAL: u32 = 100;
/// How long its thread then waits before it tries again.
const REST: Duration = Duration::from_millis(100);

#[derive(Debug)]
struct Reports {
    all: u32,
    second: Option<Instant>,
    within: u32,
}

impl Reports {
    const NONE: Self = Self {
        all: 0,
        second: None,
        within: 0,
    };

    /// Whether one more is written, and how long its thread has to wait.
    fn next(&mut self, now: Instant) -> (bool, Duration) {
        if self
            .second
            .is_none_or(|s| now - s >= Duration::from_secs(1))
        {
            (self.second, self.within) = (Some(now), 0);
        }
        self.all = self.all.saturating_add(1);
        self.within += 1;
        let gone = self.within > USUAL;
        (self.all <= WRITTEN, if gone { REST } else { default() })
    }
}

/// The usual log of Bevy without a flood. When the sound device goes away during the game, because the sound
/// server ends for example, the library tries again at once and for ever: it kept a whole processor core busy
/// and wrote 40 megabytes a second. The game goes on silently.
pub fn log() -> LogPlugin {
    static REPORTS: Mutex<Reports> = Mutex::new(Reports::NONE);
    LogPlugin {
        fmt_layer: |_| {
            let writer = std::io::stderr.with_filter(|event| {
                if event.target() != REPORTER {
                    return true;
                }
                let next = REPORTS.lock().map(|mut all| all.next(Instant::now()));
                let (written, rest) = next.unwrap_or_default();
                std::thread::sleep(rest);
                written
            });
            Some(Box::new(fmt::Layer::default().with_writer(writer)))
        },
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        combat::tests::{Fight, PLACE},
        enemy::Squadron,
    };

    /// Every cue that began, in order.
    #[derive(Resource, Default)]
    struct Heard(Vec<Cue>);

    fn listen() -> Fight {
        let mut fight = Fight::new();
        fight.game.app.init_resource::<Heard>().add_systems(
            Last,
            |new: Query<&Voice, Added<Voice>>, mut heard: ResMut<Heard>| {
                heard.0.extend(new.iter().map(|voice| voice.cue));
            },
        );
        fight.game.frames(1);
        fight.heard();
        fight
    }

    impl Fight {
        /// What has been heard since the last call.
        fn heard(&mut self) -> Vec<Cue> {
            let mut heard = self.game.app.world_mut().resource_mut::<Heard>();
            std::mem::take(&mut heard.0)
        }

        fn voices(&mut self) -> usize {
            let world = self.game.app.world_mut();
            world.query::<&Voice>().iter(world).count()
        }

        fn hurt(&mut self, amount: f32) {
            let (player, enemy) = (self.player, self.enemy());
            self.request(enemy, Team::Enemy, player, amount);
            self.tick();
        }

        fn hit(&mut self, amount: f32) {
            let (player, enemy) = (self.player, self.enemy());
            self.request(player, Team::Player, enemy, amount);
            self.tick();
        }
    }

    #[test]
    fn every_cue_has_its_own_file_of_the_stated_length() {
        let mut names = std::collections::BTreeSet::new();
        for (index, cue) in CUES.into_iter().enumerate() {
            assert_eq!(index, cue as usize, "the order of the list counts");
            let (name, seconds, loudness) = cue.sound();
            assert!(names.insert(name) && (0.0..=1.0).contains(&loudness));
            let path = crate::config::asset_dir().join(format!("sounds/{name}.wav"));
            let file = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert_eq!((&file[..4], &file[8..12]), (&b"RIFF"[..], &b"WAVE"[..]));
            // One channel, 44100 Hz, 16 bit, and nothing but samples after the 44 bytes of the header.
            assert_eq!(file[22..24], [1, 0]);
            assert_eq!(file[24..28], 44_100u32.to_le_bytes());
            let long = (file.len() - 44) as f32 / 2.0 / 44_100.0;
            assert!((long - seconds).abs() < 0.001, "{name}: {long} s");
            let samples = file[44..].chunks(2);
            let samples = samples.map(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs());
            let loudest = samples.max().unwrap();
            assert!((20_000..30_000).contains(&loudest), "{name}: {loudest}");
        }
    }

    #[test]
    fn every_outcome_is_heard_once() {
        for fps in [240.0, 60.0, 20.0] {
            let mut fight = listen();
            fight.game.fps = fps;
            fight.hit(8.0);
            fight.game.fly(1.0);
            assert_eq!(fight.heard(), [Cue::Hit], "{fps}");
            fight.hurt(8.0);
            fight.game.fly(1.0);
            assert_eq!(fight.heard(), [Cue::Damage], "{fps}");
            // The last hit is an explosion and no hit.
            fight.hit(500.0);
            fight.game.fly(1.0);
            assert_eq!(fight.heard(), [Cue::Explosion], "{fps}");

            let mut fight = listen();
            fight.game.fps = fps;
            fight.hurt(500.0);
            assert_eq!(fight.game.state(), GameState::Crashed);
            fight.game.fly(1.0);
            assert_eq!(fight.heard(), [Cue::Explosion], "{fps}");
        }
    }

    #[test]
    fn each_shot_is_heard_and_nothing_piles_up() {
        let mut fight = listen();
        fight.game.hold(&[KeyCode::KeyJ]);
        fight.game.fly(2.0);
        fight.game.release(&[KeyCode::KeyJ]);
        fight.game.frames(1);
        let heard = fight.heard();
        assert!(heard.iter().all(|cue| *cue == Cue::Cannon), "{heard:?}");
        assert!((14..=15).contains(&heard.len()), "{}", heard.len());

        // As fast as the tuning allows, for a long time.
        fight.gun().fire_rate = 60.0;
        fight.game.hold(&[KeyCode::KeyJ]);
        for _ in 0..300 {
            fight.game.frames(1);
            assert!(fight.voices() <= VOICES);
        }
        fight.game.release(&[KeyCode::KeyJ]);
        fight.game.fly(3.0);
        assert_eq!(fight.voices(), 0, "without a sound device as well");
    }

    #[test]
    fn many_outcomes_in_one_frame_are_one_voice_each() {
        let mut fight = listen();
        fight.game.fps = 8.0;
        let (player, enemy) = (fight.player, fight.enemy());
        for _ in 0..6 {
            fight.request(player, Team::Player, enemy, 10.0);
            fight.request(enemy, Team::Enemy, player, 10.0);
            // Nobody there.
            fight.request(player, Team::Player, Entity::PLACEHOLDER, 10.0);
        }
        fight.game.frames(1);
        assert_eq!(fight.heard(), [Cue::Hit, Cue::Damage]);
        assert_eq!(fight.log().hits.len(), 12);
    }

    #[test]
    fn a_friend_that_is_hit_is_not_the_player() {
        let mut fight = listen();
        let (enemy, friend) = (fight.enemy(), fight.spawn_at(Team::Player, PLACE));
        fight.request(enemy, Team::Enemy, friend, 10.0);
        fight.game.frames(1);
        assert_eq!(fight.heard(), [Cue::Hit]);
        fight.request(enemy, Team::Enemy, friend, 500.0);
        fight.game.frames(1);
        assert_eq!(fight.heard(), [Cue::Explosion]);
    }

    #[test]
    fn lock_and_missile_are_heard_once_each() {
        let mut fight = listen();
        fight.game.place(PLACE + Vec3::Z * 1500.0, 0.0, 190.0);
        fight.game.tap(KeyCode::KeyK);
        fight.game.fly(0.5);
        assert_eq!(fight.heard(), [], "choosing and locking are silent");
        fight.game.fly(1.0);
        assert_eq!(fight.heard(), [Cue::Locked]);
        // Too far away to hit before the lock goes.
        fight.game.tap(KeyCode::KeyL);
        fight.game.frames(1);
        assert_eq!(fight.heard(), [Cue::Launch]);
        fight.game.fly(3.0);
        assert_eq!(fight.heard(), [Cue::Hit, Cue::Impact]);

        // Suddenly behind the player.
        let enemy = fight.enemy();
        let place = fight.game.flight().position + Vec3::Z * 900.0;
        fight.put(enemy, place);
        fight.game.fly(1.0);
        assert_eq!(fight.heard(), [Cue::LockLost]);

        // A target that is gone is no lost lock, and a new one is not either.
        let place = fight.game.flight().position + Vec3::NEG_Z * 900.0;
        fight.put(enemy, place);
        fight.game.fly(1.0);
        assert_eq!(fight.heard(), [Cue::Locked]);
        fight.game.app.world_mut().despawn(enemy);
        fight.game.fly(1.0);
        assert_eq!(fight.heard(), []);
    }

    #[test]
    fn every_attack_is_announced_once_and_before_its_first_shot() {
        let mut fight = listen();
        fight.game.app.world_mut().resource_mut::<Squadron>().0 =
            vec![(Vec3::new(-1385.0, 450.0, 2200.0), std::f32::consts::PI)];
        fight
            .game
            .app
            .insert_resource(crate::combat::TestTargets::default());
        fight.tuning().combat.player_health = 100_000.0;
        fight.game.tap(KeyCode::KeyR);
        // A damaged aircraft would fly differently.
        fight.tuning().combat.player_part_damage = 0.0;
        fight.heard();
        let (mut aims, mut aimed, mut heard) = (0, false, Vec::new());
        for _ in 0..60 * 60 {
            fight.game.frames(1);
            heard.extend(fight.heard());
            let world = fight.game.app.world_mut();
            let mut pilots = world.query::<&Pilot>();
            let aims_now = matches!(pilots.single(world).unwrap().attack(), Attack::Aim(_));
            aims += (aims_now && !aimed) as usize;
            aimed = aims_now;
        }
        assert!(aims >= 3, "{aims}");
        let warnings = heard.iter().filter(|cue| **cue == Cue::Warning).count();
        assert_eq!(warnings, aims);
        let first = |cue| heard.iter().position(|heard| *heard == cue).unwrap();
        assert!(first(Cue::Warning) < first(Cue::EnemyCannon));
    }

    #[test]
    fn a_missile_on_its_way_is_heard_until_it_is_fooled() {
        for fps in [240.0, 60.0, 20.0] {
            let mut fight = listen();
            fight.game.fps = fps;
            fight.chased_from(1500.0);
            let mut heard = Vec::new();
            for _ in 0..(3.0 * fps) as usize {
                fight.game.frames(1);
                heard.extend(fight.heard());
                let world = fight.game.app.world_mut();
                let mut voices = world.query::<&Voice>();
                let voices = voices.iter(world);
                let beeps = voices.filter(|voice| voice.cue == Cue::Incoming).count();
                assert!(beeps <= 1, "one after the other");
            }
            // Nothing else, and never silent for long.
            assert_eq!(heard.remove(0), Cue::Launch, "{fps}");
            assert!(heard.iter().all(|cue| *cue == Cue::Incoming), "{heard:?}");
            assert!((3..=5).contains(&heard.len()), "{fps}: {}", heard.len());

            fight.game.tap(KeyCode::KeyM);
            fight.game.fly(4.0);
            let heard = fight.heard();
            assert_eq!(heard.iter().filter(|cue| **cue == Cue::Flares).count(), 1);
            assert_eq!(heard.last(), Some(&Cue::Impact), "{fps}: {heard:?}");
            assert_eq!(fight.voices(), 0);
            fight.game.fly(2.0);
            assert!(fight.heard().is_empty());
        }
    }

    #[test]
    fn a_pause_holds_every_voice_and_a_restart_ends_them() {
        let mut fight = listen();
        fight.hit(8.0);
        fight.hurt(8.0);
        assert_eq!(fight.voices(), 2);
        fight.game.tap(KeyCode::Escape);
        assert_eq!(fight.game.state(), GameState::Paused);
        fight.game.fly(10.0);
        assert_eq!(fight.voices(), 2, "held, not over");
        fight.heard();
        fight.game.tap(KeyCode::Escape);
        fight.game.fly(0.1);
        assert_eq!((fight.voices(), fight.heard()), (2, vec![]));

        fight.game.tap(KeyCode::KeyR);
        assert_eq!(fight.voices(), 0);
        fight.game.fly(1.0);
        assert_eq!(fight.heard(), [], "nothing of the last flight");
        // Also after the end of a flight.
        fight.hurt(500.0);
        assert_eq!(fight.voices(), 1);
        fight.game.tap(KeyCode::KeyR);
        assert_eq!(fight.voices(), 0);
    }

    #[test]
    fn a_lost_sound_device_neither_floods_the_log_nor_keeps_a_core_busy() {
        let start = Instant::now();
        let mut reports = Reports::NONE;
        // It reports without a pause, except for the one it is given.
        let (mut now, mut written, mut all) = (start, 0, 0);
        while now - start < Duration::from_secs(60) {
            let (write, rest) = reports.next(now);
            written += write as u32;
            all += 1;
            now += rest + Duration::from_micros(4);
        }
        assert_eq!(written, WRITTEN);
        assert!(all < 60 * (USUAL + 12), "{all} in a minute");
        // A hiccup now and then does not slow it down.
        let mut reports = Reports::NONE;
        for second in 0..50 {
            let (_, rest) = reports.next(start + Duration::from_millis(second * 200));
            assert_eq!(rest, Duration::ZERO);
        }
    }

    #[test]
    fn volume_zero_is_silent() {
        let mut fight = listen();
        fight.tuning().sound.volume = 0.0;
        fight.hit(8.0);
        fight.hurt(500.0);
        fight.game.fly(0.5);
        assert_eq!((fight.voices(), fight.heard()), (0, vec![]));
    }
}
