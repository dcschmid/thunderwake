//! The ways out of a flight that are no crash: the pilot brings a damaged aircraft back over the runway, or leaves
//! it. Both are rules of this game with made-up values. Nobody lands here and no seat is simulated.
//!
//! A flight ends exactly once, and `GameState` alone says how: `Crashed`, `Ejected` or `Recovered`, see
//! `GameState::over`. Whoever ends it first looks whether `NextState` is still unchanged, so the first one counts.
//! After `Ejected` and `Recovered` the picture stands still as in a pause: nobody flies, fires or is hit any more.

use bevy::prelude::*;

use crate::{
    GameState,
    config::{CombatTuning, Tuning},
    encounter::{self, Encounter},
    flight::{FEET, FlightState, KNOTS, Player},
    handling::Status,
    hud,
    input::Actions,
    landmarks::{self, Gate, LANE},
    target::Targeting,
};

/// Seconds in which the button for the seat has to be pressed again.
const CONFIRM: f32 = 3.0;
/// Metres around the lane in which the instruments say what is still missing.
const NEAR: Vec3 = Vec3::new(1500.0, 350.0, 250.0);
/// The nose points this close to the direction of the runway, in degrees. Both directions are right.
const IN_LINE: f32 = 25.0;

/// What is still missing on the way to the runway, the first thing first.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Approach {
    /// Beside the lane, or across it.
    Aside,
    High,
    Fast,
    /// Everything is right, the gate is still ahead.
    Ready,
    /// In the lane for this many seconds.
    Holding(f32),
}

impl Approach {
    /// `None` when the runway is far away or lies behind. `held` are the seconds so far.
    fn of(flight: &FlightState, held: f32, t: &CombatTuning) -> Option<Self> {
        let place = landmarks::in_lane(flight.position);
        let beyond = place.abs() - LANE;
        // Below the runway there is only the ground.
        if beyond.cmpgt(NEAR).any() || place.y < 0.0 {
            return None;
        }
        if landmarks::leaving_runway(flight.position, flight.forward()) {
            return None;
        }
        let in_line = landmarks::along_runway(flight.forward()) >= IN_LINE.to_radians().cos();
        let stunt = flight.looping() || flight.rolling().is_some();
        Some(if beyond.z > 0.0 || !in_line || stunt {
            Self::Aside
        } else if beyond.y > 0.0 {
            Self::High
        } else if flight.speed > t.recovery_speed {
            Self::Fast
        } else if beyond.x > 0.0 {
            Self::Ready
        } else {
            Self::Holding(held)
        })
    }

    fn text(self, t: &CombatTuning) -> String {
        match self {
            Self::Aside => "RUNWAY  NOT IN LINE".into(),
            Self::High => {
                // What the altimeter shows, not the height above the runway.
                let highest = landmarks::airfield_transform().translation.y + LANE.y;
                format!("RUNWAY  TOO HIGH, MAX {:.0} FT", highest * FEET)
            }
            Self::Fast => format!("RUNWAY  TOO FAST, MAX {:.0} KT", t.recovery_speed * KNOTS),
            Self::Ready => "RUNWAY  FLY THROUGH THE GATE".into(),
            Self::Holding(held) => {
                format!("RUNWAY  HOLD  {:.1} S", (t.recovery_time - held).max(0.0))
            }
        }
    }
}

/// What the pilot is about to do. Only the instruments read it, the end itself is a `GameState`.
#[derive(Resource, Default, Clone, PartialEq, Debug)]
pub struct WayOut {
    /// Seconds left to press the button for the seat again.
    question: f32,
    /// Only for a damaged aircraft near the runway.
    approach: Option<Approach>,
}

impl WayOut {
    /// The line in the middle: a question that waits for an answer, or the last steps to the runway.
    pub fn prompt(&self, t: &CombatTuning) -> Option<String> {
        if self.question > 0.0 {
            return Some("EJECT?  PRESS AGAIN: BACKSPACE / LS".into());
        }
        self.approach.map(|approach| approach.text(t))
    }
}

/// Only a damaged aircraft can be brought back. An intact one flies over the runway as low as it likes.
fn open(status: Status) -> bool {
    status >= Status::Severe
}

/// What can still be done with a damaged aircraft, for the corner of the instruments.
pub fn ways(status: Status, flight: &FlightState) -> Vec<String> {
    if !open(status) {
        return Vec::new();
    }
    let way = landmarks::airfield_transform().translation - flight.position;
    vec![
        format!("RUNWAY  {}", hud::distance_and_side(way, flight.heading)),
        "EJECT   BACKSPACE / LS x2".into(),
    ]
}

pub fn plugin(app: &mut App) {
    app.init_resource::<WayOut>();
    for end in [GameState::Ejected, GameState::Recovered] {
        app.add_systems(
            OnEnter(end),
            (
                |mut time: ResMut<Time<Virtual>>| time.pause(),
                |mut targeting: ResMut<Targeting>| *targeting = default(),
                encounter::judge.run_if(resource_exists::<Encounter>),
            ),
        )
        .add_systems(OnExit(end), |mut time: ResMut<Time<Virtual>>| {
            time.unpause()
        });
    }
}

/// The seat, in the frame of the second press. A crash, a pause or a restart in the same frame comes first.
pub fn eject(
    time: Res<Time>,
    actions: Res<Actions>,
    state: Res<State<GameState>>,
    mut next: ResMut<NextState<GameState>>,
    mut way: ResMut<WayOut>,
) {
    if *state.get() != GameState::Flying || !matches!(*next, NextState::Unchanged) {
        return;
    }
    let asked = way.question > 0.0;
    way.question = (way.question - time.delta_secs()).max(0.0);
    if !actions.eject {
        return;
    }
    if asked {
        way.question = 0.0;
        next.set(GameState::Ejected);
    } else {
        way.question = CONFIRM;
    }
}

/// Once per tick, after all damage. Whoever keeps a damaged aircraft low, slow and in line above the runway for
/// a moment has brought it back, right where it is.
pub fn recover(
    time: Res<Time>,
    tuning: Res<Tuning>,
    player: Single<(&FlightState, &Status), With<Player>>,
    mut next: ResMut<NextState<GameState>>,
    mut way: ResMut<WayOut>,
) {
    // A frame may hold several ticks, and the flight may have ended in an earlier one or in this one.
    if !matches!(*next, NextState::Unchanged) {
        return;
    }
    let (flight, &status) = *player;
    let t = &tuning.combat;
    let held = match way.approach {
        Some(Approach::Holding(held)) => held + time.delta_secs(),
        _ => 0.0,
    };
    way.approach = Approach::of(flight, held, t).filter(|_| open(status));
    if let Some(Approach::Holding(held)) = way.approach
        && held >= t.recovery_time
    {
        next.set(GameState::Recovered);
    }
}

/// The gates of the runway are only lit for a damaged aircraft.
pub fn light_gates(
    status: Single<&Status, With<Player>>,
    mut gates: Query<&mut Visibility, With<Gate>>,
) {
    let lit = if open(**status) {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut gate in &mut gates {
        gate.set_if_neq(lit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        aircraft::Aircraft,
        combat::{Team, tests::Fight},
        damage::{DamageState, Part},
        handling::Handling,
        hud::Line,
        input::Controls,
        missile::Rack,
        terrain::Terrain,
        tests::fresh,
    };
    use GameState::*;
    use KeyCode::*;

    const FRAME_RATES: [f64; 4] = [8.0, 30.0, 60.0, 240.0];
    const JETS: [Aircraft; 2] = [Aircraft::F14, Aircraft::F16];

    /// A place in the lane: along the runway, above it and across.
    fn lane(x: f32, y: f32, z: f32) -> Vec3 {
        landmarks::airfield_transform().transform_point(Vec3::new(x, y, z))
    }

    /// The heading along the runway, from its western end.
    fn eastwards() -> f32 {
        let way = lane(1.0, 0.0, 0.0) - lane(0.0, 0.0, 0.0);
        way.x.atan2(-way.z)
    }

    fn flying(aircraft: Aircraft, fps: f64) -> Fight {
        let mut fight = Fight::new();
        fight.game.app.insert_resource(aircraft);
        fight.game.app.insert_resource(Tuning::load(aircraft));
        fight.game.tap(KeyR);
        fight.game.fps = fps;
        fight.game.release(&[KeyR]);
        fight.game.frames(1);
        fight
    }

    impl Fight {
        /// Without any engine, however many it has.
        fn fail_engines(&mut self) {
            for engine in 0..self.damage(self.player).engines() {
                self.strike(self.player, Part::Engine(engine), 100.0);
            }
            self.tick();
            assert_eq!(self.shape(), Status::Emergency);
        }

        fn shape(&self) -> Status {
            *self.game.app.world().get::<Status>(self.player).unwrap()
        }

        fn prompt(&mut self) -> Option<String> {
            self.game.lines(|line| *line == Line::Prompt).pop()
        }

        fn ways(&mut self) -> Vec<String> {
            self.game.lines(|line| matches!(line, Line::Way(_)))
        }

        /// Puts the aircraft on its way through the western gate.
        fn approach(&mut self) {
            let place = lane(-LANE.x - 60.0, 35.0, 0.0);
            self.game.place(place, eastwards(), 130.0);
            self.game.frames(1);
        }

        /// Whatever is pressed and whoever hits: nothing moves, nothing leaves, nobody is hurt.
        fn assert_over(&mut self, end: GameState, how: &str) {
            assert_eq!(self.game.state(), end, "{how}");
            assert_eq!(*self.game.app.world().resource::<Targeting>(), default());
            let before = (self.game.flight(), self.log().hits.len(), self.enemies());
            let damage = self.damage(self.player);
            let rack = self.on_board(self.player);
            let keys = [
                KeyA, KeyS, KeyE, ShiftLeft, KeyJ, KeyL, KeyM, KeyK, KeyN, Backspace,
            ];
            for _ in 0..3 {
                self.game.hold(&keys);
                self.strike(self.player, Part::Hull, 500.0);
                for enemy in self.enemies() {
                    self.strike(enemy, Part::Hull, 500.0);
                }
                self.game.fly(0.5);
                self.game.release(&keys);
                self.game.frames(1);
            }
            assert_eq!(self.game.state(), end, "{how}: it ends once");
            let after = (self.game.flight(), self.log().hits.len(), self.enemies());
            assert_eq!(after, before, "{how}");
            assert_eq!(self.damage(self.player), damage, "{how}");
            assert_eq!(self.on_board(self.player), rack, "{how}");
            assert!(self.flying().is_empty(), "{how}: shots");
            assert!(self.prompt().is_none() && self.ways().is_empty());
            assert!(self.game.warnings().is_empty(), "{how}");
        }

        fn on_board(&self, of: Entity) -> u32 {
            self.game.app.world().get::<Rack>(of).unwrap().left()
        }
    }

    #[test]
    fn without_an_engine_both_jets_reach_the_runway_over_the_real_terrain() {
        let terrain = Terrain::generate();
        for aircraft in JETS {
            let tuning = Tuning::built_in(aircraft);
            let profile = tuning.profile(aircraft);
            let mut damage = DamageState::new(profile.engine_count, 100.0);
            for engine in 0..profile.engine_count {
                let engine = crate::damage::Spot::Only(Part::Engine(engine));
                damage.take(engine, |p| p, 100.0, 1.0);
            }
            let rack = Rack::new(&profile.slots, u32::MAX);
            let handling = Handling::of(&damage, &rack, &tuning.combat);
            assert_eq!(handling.thrust, 0.0);
            let t = tuning.flight.with(handling);
            // From the start of every flight, and from the far end of the fjord.
            for from in [
                Vec3::new(-1385.0, 135.0, 5700.0),
                Vec3::new(7000.0, 700.0, 3000.0),
            ] {
                let mut flight = FlightState::at(from, 0.0, 190.0, &t);
                let (mut held, mut seconds, mut lined_up) = (0.0, 0.0, false);
                // Out over the coast first, then along the runway from the nearer end.
                let end = LANE.x.copysign(landmarks::in_lane(from).x);
                while held < tuning.combat.recovery_time {
                    let place = landmarks::in_lane(flight.position);
                    let outside = lane(1.8 * end, 90.0, 0.0);
                    lined_up |= flight.position.xz().distance(outside.xz()) < 250.0;
                    let goal = if lined_up {
                        // Always a little ahead on the middle line.
                        lane(place.x - 500.0 * end.signum(), 35.0, 0.0)
                    } else {
                        outside
                    };
                    let way = goal - flight.position;
                    let turn = crate::flight::wrap_angle(way.x.atan2(-way.z) - flight.heading);
                    let ground = (0..6)
                        .map(|i| flight.position + flight.forward() * (i as f32 * 80.0))
                        .map(|p| terrain.height(p.x, p.z).max(0.0))
                        .fold(0.0, f32::max);
                    // There are hills in the east, but the runway is long enough to go down above it.
                    let above_it = lined_up && place.x.abs() < LANE.x - 100.0;
                    let lowest = if above_it { 0.0 } else { ground + 60.0 };
                    let height = goal.y.max(lowest) - flight.position.y;
                    let stick = Controls {
                        turn: (turn * 2.0).clamp(-1.0, 1.0),
                        climb: (height / 60.0).clamp(-1.0, 1.0),
                        ..default()
                    };
                    flight.step(stick, &t, 1.0 / 120.0);
                    seconds += 1.0 / 120.0;
                    let p = flight.position;
                    let above = p.y - terrain.height(p.x, p.z).max(0.0);
                    assert!(
                        above > t.crash_clearance,
                        "{aircraft:?} from {from}: at {p}"
                    );
                    assert!(seconds < 240.0, "{aircraft:?} from {from}: lost at {p}");
                    held = match Approach::of(&flight, held, &tuning.combat) {
                        Some(Approach::Holding(held)) => held + 1.0 / 120.0,
                        _ => 0.0,
                    };
                }
                println!("{aircraft:?} from {from}: {seconds:.0} s");
            }
        }
    }

    #[test]
    fn a_damaged_aircraft_is_brought_back_once_and_stays_where_it_is() {
        for aircraft in JETS {
            for fps in FRAME_RATES {
                let how = format!("{aircraft:?} at {fps} FPS");
                let mut fight = flying(aircraft, fps);
                fight.fail_engines();
                fight.approach();
                assert_eq!(fight.prompt().unwrap(), "RUNWAY  FLY THROUGH THE GATE");
                let (mut last, mut held) = (fight.game.flight(), 0.0);
                while fight.game.state() == Flying {
                    if fight.prompt().unwrap().contains("HOLD") {
                        held += 1.0 / fps;
                    }
                    assert!(held < 3.0, "{how}");
                    fight.game.frames(1);
                    let now = fight.game.flight();
                    let way = now.position.distance(last.position);
                    assert!(
                        way <= last.speed.max(now.speed) / fps as f32 + 1.3,
                        "{how}: {way} m"
                    );
                    last = now;
                }
                assert!((1.2..1.9).contains(&held), "{how}: {held} s");
                fight.assert_over(Recovered, &how);
                assert_eq!(fight.game.screen(), Some("RECOVERED".into()));
                assert_eq!(fight.log().crashes, 0, "{how}");
                assert!(fight.damage(fight.player).alive());
            }
        }
    }

    #[test]
    fn an_intact_aircraft_flies_over_the_runway_as_it_likes() {
        let mut fight = flying(Aircraft::F14, 60.0);
        for (part, amount, open) in [
            (None, 0.0, false),
            // Damaged is not bad enough.
            (Some(Part::Avionics), 12.0, false),
            // A way home for one that flies well but cannot fight any more.
            (Some(Part::WeaponSystem), 100.0, true),
        ] {
            if let Some(part) = part {
                fight.strike(fight.player, part, amount);
                fight.tick();
            }
            fight.approach();
            assert_eq!(fight.ways().len(), if open { 2 } else { 0 }, "{part:?}");
            fight.game.fly(3.0);
            assert_eq!(fight.game.state(), if open { Recovered } else { Flying });
            assert!(open || fight.prompt().is_none());
        }
    }

    #[test]
    fn what_is_missing_at_the_runway_is_named_one_after_the_other() {
        let t = Tuning::default();
        let c = &t.combat;
        let at = |place: Vec3, heading: f32, speed: f32| {
            Approach::of(&FlightState::at(place, heading, speed, &t.flight), 0.4, c)
        };
        let east = eastwards();
        let west = east + std::f32::consts::PI;
        for along in [east, west, east + 0.4, west - 0.4] {
            assert_eq!(
                at(lane(0.0, 40.0, 0.0), along, 120.0),
                Some(Approach::Holding(0.4))
            );
        }
        let middle = lane(-300.0, 40.0, 10.0);
        for (place, heading, speed, wanted) in [
            (middle, east + 0.6, 120.0, Some(Approach::Aside)),
            (middle, east + 1.57, 120.0, Some(Approach::Aside)),
            (lane(0.0, 40.0, 60.0), east, 120.0, Some(Approach::Aside)),
            (lane(0.0, 75.0, 0.0), east, 120.0, Some(Approach::High)),
            // First of all in line, then lower, then slower.
            (lane(0.0, 75.0, 60.0), east, 250.0, Some(Approach::Aside)),
            (lane(0.0, 75.0, 0.0), east, 250.0, Some(Approach::High)),
            (middle, east, 161.0, Some(Approach::Fast)),
            (lane(-1300.0, 40.0, 0.0), east, 120.0, Some(Approach::Ready)),
            (lane(1300.0, 40.0, 0.0), west, 120.0, Some(Approach::Ready)),
            // Past the end and on the way out there is no gate ahead.
            (lane(1300.0, 40.0, 0.0), east, 120.0, None),
            (lane(-1300.0, 40.0, 0.0), west, 120.0, None),
            (lane(1300.0, 75.0, 0.0), east, 250.0, None),
            (lane(-2800.0, 40.0, 0.0), east, 120.0, None),
            (lane(0.0, 500.0, 0.0), east, 120.0, None),
            (lane(0.0, 40.0, 400.0), east, 120.0, None),
            (lane(0.0, -5.0, 0.0), east, 120.0, None),
        ] {
            assert_eq!(at(place, heading, speed), wanted);
        }
        let mut rolling = FlightState::at(middle, east, 120.0, &t.flight);
        for roll in [false, true] {
            let stick = Controls {
                turn: 1.0,
                roll,
                ..default()
            };
            rolling.step(stick, &t.flight, 1.0 / 120.0);
        }
        assert_eq!(Approach::of(&rolling, 0.0, c), Some(Approach::Aside));
        // Every line is short, and says a limit that is true.
        assert_eq!(Approach::High.text(c), "RUNWAY  TOO HIGH, MAX 270 FT");
        assert_eq!(Approach::Fast.text(c), "RUNWAY  TOO FAST, MAX 311 KT");
        assert_eq!(Approach::Holding(0.4).text(c), "RUNWAY  HOLD  1.1 S");
        for aircraft in JETS {
            assert!(Tuning::built_in(aircraft).flight.min_speed < c.recovery_speed - 20.0);
        }
    }

    #[test]
    fn the_time_in_the_lane_begins_anew_after_every_mistake() {
        let mut fight = flying(Aircraft::F14, 60.0);
        fight.fail_engines();
        for _ in 0..4 {
            fight
                .game
                .place(lane(-600.0, 35.0, 0.0), eastwards(), 120.0);
            fight.game.fly(1.2);
            assert!(fight.prompt().unwrap().contains("HOLD"));
            fight.game.place(lane(0.0, 90.0, 0.0), eastwards(), 120.0);
            fight.game.fly(0.1);
            assert!(fight.prompt().unwrap().contains("TOO HIGH"));
        }
        assert_eq!(fight.game.state(), Flying);
    }

    #[test]
    fn the_seat_asks_before_it_does_anything() {
        for fps in FRAME_RATES {
            let mut fight = flying(Aircraft::F16, fps);
            let press = |fight: &mut Fight| {
                fight.game.tap(Backspace);
                fight.game.frames(1);
            };
            // Once, and holding it, only asks.
            fight.game.hold(&[Backspace]);
            fight.game.frames(2);
            assert_eq!(
                fight.prompt().unwrap(),
                "EJECT?  PRESS AGAIN: BACKSPACE / LS"
            );
            fight.game.fly(CONFIRM as f64 + 0.2);
            assert_eq!((fight.game.state(), fight.prompt()), (Flying, None));
            fight.game.release(&[Backspace]);
            fight.game.frames(1);
            // Too late is a new question. A pause does not answer it.
            press(&mut fight);
            assert!(fight.prompt().is_some());
            fight.game.tap(Escape);
            fight.game.frames(1);
            press(&mut fight);
            fight.game.fly(5.0);
            assert_eq!((fight.game.state(), fight.prompt()), (Paused, None));
            fight.game.tap(Escape);
            fight.game.frames(1);
            assert!(fight.game.state() == Flying && fight.prompt().is_some());
            press(&mut fight);
            fight.assert_over(Ejected, "twice");
            assert_eq!(fight.game.screen(), Some("EJECTED".into()));
            assert_eq!(fight.log().crashes, 0);
        }
    }

    #[test]
    fn a_flight_ends_in_one_way_only() {
        type Also = fn(&mut Fight);
        let shot_down: Also = |f| f.strike(f.player, Part::Hull, 500.0);
        let into_the_sea: Also = |f| f.game.place(Vec3::new(0.0, 1.0, 5000.0), 0.0, 190.0);
        let pause: Also = |f| f.game.hold(&[Escape]);
        let restart: Also = |f| f.game.hold(&[KeyR]);
        for fps in [8.0, 60.0] {
            for (name, also, end) in [
                // What has happened in the ticks of this frame comes before its keys.
                ("shot down", shot_down, Crashed),
                ("into the sea", into_the_sea, Crashed),
                ("paused", pause, Paused),
                ("restarted", restart, Flying),
            ] {
                let mut fight = flying(Aircraft::F14, fps);
                fight.game.tap(Backspace);
                fight.game.frames(1);
                also(&mut fight);
                fight.game.tap(Backspace);
                assert_eq!(fight.game.state(), end, "{name} at {fps} FPS");
                let crashes = (end == Crashed) as usize;
                fight.game.release(&[Escape, KeyR]);
                fight.game.fly(1.0);
                assert_eq!(fight.log().crashes, crashes, "{name}");
                assert_eq!(fight.game.state(), end, "{name} at {fps} FPS");
            }
            // Shot down in the very moment in which it would have been recovered.
            let mut fight = flying(Aircraft::F16, fps);
            fight.fail_engines();
            fight.approach();
            while fight.prompt().is_none_or(|line| !line.ends_with("0.1 S")) && fps > 10.0 {
                fight.game.frames(1);
            }
            for _ in 0..12 {
                if fight.game.state() == Flying {
                    fight.strike(fight.player, Part::Hull, 500.0);
                    fight.game.frames(1);
                }
            }
            assert_eq!((fight.game.state(), fight.log().crashes), (Crashed, 1));
        }
    }

    #[test]
    fn after_every_end_a_restart_is_a_fresh_flight() {
        let new = fresh();
        let mut fight = Fight::new();
        let entities = fight.game.entities();
        for round in 0..6 {
            for end in [Ejected, Recovered, Crashed] {
                for key in [KeyR, Enter, Escape] {
                    let how = format!("round {round}, {end:?}, {key:?}");
                    fight.game.hold(&[KeyD, KeyJ]);
                    fight.fail_engines();
                    match end {
                        Ejected => {
                            fight.game.fly(0.3);
                            for _ in 0..2 {
                                fight.game.tap(Backspace);
                                fight.game.frames(1);
                            }
                        }
                        Recovered => {
                            fight.game.release(&[KeyD]);
                            fight.approach();
                            fight.game.fly(3.0);
                        }
                        _ => fight.strike(fight.player, Part::Hull, 500.0),
                    }
                    fight.game.frames(2);
                    assert_eq!(fight.game.state(), end, "{how}");
                    // The other camera, and back. It works at the end of a flight as well.
                    for _ in 0..2 {
                        fight.game.tap(KeyC);
                        fight.game.frames(1);
                    }
                    assert_eq!(fight.game.state(), end, "{how}");
                    fight.game.tap(key);
                    fight.game.assert_fresh(&new, &how);
                    assert_eq!(fight.game.entities(), entities, "{how}");
                    assert_eq!(fight.shape(), Status::Normal, "{how}");
                    let way = fight.game.app.world().resource::<WayOut>();
                    assert_eq!(*way, default(), "{how}");
                    // Time goes on again.
                    fight.game.release(&[KeyD, KeyJ, key]);
                    let place = fight.game.flight().position;
                    fight.game.fly(0.5);
                    assert!(fight.game.flight().position.distance(place) > 80.0, "{how}");
                    fight.game.tap(KeyR);
                    fight.game.release(&[KeyR]);
                    fight.game.frames(1);
                }
            }
        }
    }

    #[test]
    fn the_corner_shows_the_ways_out_only_while_they_are_needed() {
        let mut fight = flying(Aircraft::F16, 60.0);
        assert!(fight.ways().is_empty());
        fight.fail_engines();
        fight
            .game
            .place(lane(0.0, 300.0, 3000.0), eastwards(), 120.0);
        fight.game.frames(2);
        assert_eq!(
            fight.ways(),
            ["RUNWAY  1.6 NM  LEFT", "EJECT   BACKSPACE / LS x2"]
        );
        assert!(fight.game.warnings()[0].starts_with("EMERGENCY"));
        fight.game.tap(Escape);
        fight.game.frames(1);
        assert!(fight.ways().is_empty(), "nothing in front of the pause");
        fight.game.tap(KeyR);
        fight.game.frames(1);
        assert!(fight.ways().is_empty());
    }

    #[test]
    fn the_gates_are_lit_for_a_damaged_aircraft_only() {
        let mut fight = flying(Aircraft::F14, 60.0);
        fight.game.app.add_systems(PostUpdate, light_gates);
        let gate = fight.game.app.world_mut();
        let gate = gate.spawn((Gate, Visibility::Hidden)).id();
        let lit = |fight: &mut Fight| {
            fight.game.frames(1);
            *fight.game.app.world().get::<Visibility>(gate).unwrap() != Visibility::Hidden
        };
        assert!(!lit(&mut fight));
        fight.strike(fight.player, Part::Engine(0), 100.0);
        fight.tick();
        assert!(lit(&mut fight));
        fight.game.tap(KeyR);
        assert!(!lit(&mut fight));
    }

    #[test]
    fn others_never_end_the_flight_of_the_player() {
        let mut fight = flying(Aircraft::F14, 60.0);
        let enemy = fight.enemy();
        fight.put(enemy, lane(0.0, 40.0, 0.0));
        fight.strike(enemy, Part::Engine(0), 100.0);
        fight.game.fly(3.0);
        assert_eq!(fight.game.state(), Flying);
        assert!(fight.ways().is_empty() && fight.prompt().is_none());
        let team = fight.game.app.world().get::<Team>(enemy);
        assert_eq!(team, Some(&Team::Enemy));
    }
}
