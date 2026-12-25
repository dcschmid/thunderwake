//! What the aircraft tells its pilot about itself: the list of its systems, the warnings in the middle of the
//! picture and short radio cues. Nothing here changes the flight or the fight, and nothing is made up: all of it
//! follows from the `DamageState`, the `Status` and the flight.
//!
//! The list (`systems`) shows how things are, for as long as they are so. A warning shows what has just become
//! worse, for a moment, and what is dangerous now, until it is over. The most urgent one comes first, see `Alert`.
//! A `RadioCue` is one message for each thing worth saying. So far it can only be read; voices can answer to it.

use bevy::prelude::*;

use crate::{
    GameState,
    combat::ConditionChanged,
    config::{CombatTuning, Tuning},
    damage::{Condition, DamageState, Part, Side},
    flight::{FlightState, Player, Shown},
    handling::{Status, StatusChanged},
    input::{Actions, Controls},
    terrain::Terrain,
};

/// Seconds for which something that has become worse is a warning. After that only the list shows it.
const NEWS: f32 = 4.0;
/// Seconds for which a radio cue can be read.
const SPOKEN: f32 = 3.0;
/// Seconds after a radio cue in which only a more urgent one is said, and none but an emergency interrupts another.
const RADIO_PAUSE: f32 = 8.0;

/// How serious a line is. It is drawn in another colour, but its words say the same.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Calm,
    Caution,
    Warning,
}

/// The most urgent first: what ends the flight, then what has failed, then everything else.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Alert {
    /// Ground or sea on the flight path within the next seconds.
    PullUp,
    /// No thrust any more. Stays until the restart.
    Emergency,
    LowHealth,
    /// Counts down until the fuel is gone.
    FuelLeak,
    Failed(Part),
    Critical(Part),
    /// The autopilot turns back at the edge of the map.
    LeavingArea,
}

impl Alert {
    pub fn level(self) -> Level {
        match self {
            Alert::Critical(_) | Alert::LeavingArea => Level::Caution,
            _ => Level::Warning,
        }
    }

    /// Only what is over soon, one way or the other.
    pub fn blinks(self) -> bool {
        matches!(self, Alert::PullUp | Alert::FuelLeak | Alert::LeavingArea)
    }

    pub fn text(self, damage: &DamageState, t: &CombatTuning) -> String {
        let fuel = damage.fuel_time(t);
        match self {
            Alert::PullUp => "PULL UP".into(),
            Alert::Emergency if fuel == Some(0.0) => "EMERGENCY  NO FUEL".into(),
            Alert::Emergency => "EMERGENCY  NO THRUST".into(),
            Alert::LowHealth => "HEALTH LOW".into(),
            Alert::FuelLeak => format!("FUEL LEAK  {:.0} S", fuel.unwrap_or(0.0).ceil()),
            // Whatever is broken, a part of the control is always left.
            Alert::Failed(Part::ControlSurfaces) | Alert::Critical(Part::ControlSurfaces) => {
                "CONTROL DEGRADED".into()
            }
            Alert::Failed(Part::Avionics) => "AVIONICS OFFLINE".into(),
            Alert::Failed(Part::WeaponSystem) => "WEAPON UNAVAILABLE".into(),
            Alert::Failed(part) => format!("{} FAILED", name(part, damage)),
            Alert::Critical(part) => format!("{} CRITICAL", name(part, damage)),
            Alert::LeavingArea => "LEAVING AREA - TURNING BACK".into(),
        }
    }
}

/// Engines are counted from 1, from left to right, and an only one has no number.
fn name(part: Part, damage: &DamageState) -> String {
    match part {
        Part::Hull => "HEALTH",
        Part::Engine(_) if damage.engines() == 1 => "ENGINE",
        Part::Engine(number) => return format!("ENGINE {}", number + 1),
        Part::Wing(Side::Left) => "LEFT WING",
        Part::Wing(Side::Right) => "RIGHT WING",
        Part::ControlSurfaces => "CONTROLS",
        Part::FuelSystem => "FUEL",
        Part::Avionics => "AVIONICS",
        Part::WeaponSystem => "WEAPONS",
    }
    .into()
}

/// A line for every engine, and one for every other part that is not as new. The hull has none, it is the health.
/// Nothing for a wreck.
pub fn systems(damage: &DamageState, t: &CombatTuning) -> Vec<(String, Level)> {
    let dry = damage.fuel_time(t) == Some(0.0);
    let line = |(part, left)| {
        let engine = matches!(part, Part::Engine(_));
        let (word, level) = match (part, Condition::of(left, t)) {
            (Part::Hull, _) => return None,
            (Part::FuelSystem, _) if dry => ("EMPTY", Level::Warning),
            (_, Condition::Failed) => ("FAILED", Level::Warning),
            _ if engine && dry => ("NO FUEL", Level::Warning),
            (_, Condition::Critical) => ("CRITICAL", Level::Warning),
            (_, Condition::Damaged) => ("DAMAGED", Level::Caution),
            (_, Condition::Healthy) if engine => ("OK", Level::Calm),
            (_, Condition::Healthy) => return None,
        };
        Some((format!("{:<12}{word}", name(part, damage)), level))
    };
    let parts = damage.parts().filter(|_| damage.alive());
    parts.filter_map(line).collect()
}

/// Something worth saying, written once when it happens. The most urgent first. Voices of a later package can
/// answer to this message; `id` is their name and will not change.
#[derive(Message, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum RadioCue {
    Emergency,
    HeavyDamage,
    EngineOut,
    LosingFuel,
    ControlDegraded,
    AvionicsOffline,
    WeaponsOffline,
    SystemsDamaged,
}

impl RadioCue {
    pub fn id(self) -> &'static str {
        match self {
            RadioCue::Emergency => "emergency",
            RadioCue::HeavyDamage => "heavy_damage",
            RadioCue::EngineOut => "engine_out",
            RadioCue::LosingFuel => "losing_fuel",
            RadioCue::ControlDegraded => "control_degraded",
            RadioCue::AvionicsOffline => "avionics_offline",
            RadioCue::WeaponsOffline => "weapons_offline",
            RadioCue::SystemsDamaged => "systems_damaged",
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            RadioCue::Emergency => "Emergency. No thrust.",
            RadioCue::HeavyDamage => "Heavy damage.",
            RadioCue::EngineOut => "Engine out.",
            RadioCue::LosingFuel => "Losing fuel.",
            RadioCue::ControlDegraded => "Controls are sluggish.",
            RadioCue::AvionicsOffline => "Avionics offline.",
            RadioCue::WeaponsOffline => "Weapons offline.",
            RadioCue::SystemsDamaged => "Systems damaged.",
        }
    }

    fn of(change: &ConditionChanged, t: &CombatTuning) -> Option<Self> {
        Some(match (change.part, change.to) {
            (Part::Hull, Condition::Critical) => Self::HeavyDamage,
            (Part::Hull, _) => return None,
            (Part::FuelSystem, Condition::Critical | Condition::Failed) if t.leak_time > 0.0 => {
                // It has been leaking since it was critical.
                return (change.from < Condition::Critical).then_some(Self::LosingFuel);
            }
            (Part::Engine(_), Condition::Failed) => Self::EngineOut,
            (Part::Wing(_) | Part::ControlSurfaces, Condition::Failed) => Self::ControlDegraded,
            (Part::Avionics, Condition::Failed) => Self::AvionicsOffline,
            (Part::WeaponSystem, Condition::Failed) => Self::WeaponsOffline,
            _ => Self::SystemsDamaged,
        })
    }
}

/// What the pilot is told in this frame. Emptied by a restart and by the end of a flight.
#[derive(Resource, Default, Debug)]
pub struct Alerts {
    now: Vec<Alert>,
    /// Parts that have just become worse, the last one first, and for how many more seconds that is news.
    news: Vec<(Part, f32)>,
    /// The last radio cue, and the seconds since.
    spoken: Option<(RadioCue, f32)>,
}

impl Alerts {
    /// The most urgent first. Empty while nobody flies.
    pub fn now(&self) -> &[Alert] {
        &self.now
    }

    pub fn radio(&self) -> Option<RadioCue> {
        let (cue, age) = self.spoken?;
        (age < SPOKEN).then_some(cue)
    }

    fn tell(&mut self, part: Part) {
        self.news.retain(|(other, _)| *other != part);
        self.news.insert(0, (part, NEWS));
    }
}

/// Once per frame, before the instruments.
pub fn update(
    time: Res<Time>,
    state: Res<State<GameState>>,
    tuning: Res<Tuning>,
    terrain: Res<Terrain>,
    controls: Res<Controls>,
    actions: Res<Actions>,
    player: Single<(Entity, &Shown, &DamageState, &Status), With<Player>>,
    mut changes: MessageReader<ConditionChanged>,
    mut statuses: MessageReader<StatusChanged>,
    mut alerts: ResMut<Alerts>,
    mut radio: MessageWriter<RadioCue>,
) {
    let (player, aircraft, damage, &status) = *player;
    let (t, dt) = (&tuning.combat, time.delta_secs());
    let changes: Vec<_> = changes.read().filter(|c| c.target == player).collect();
    let mut statuses = statuses.read().filter(|news| news.target == player);
    let emergency = statuses.any(|news| news.to == Status::Emergency);
    let state = *state.get();
    // The screen at the end of a flight says it all.
    if state.over() || !damage.alive() {
        *alerts = default();
        return;
    }

    for (_, left) in &mut alerts.news {
        *left -= dt;
    }
    alerts.news.retain(|(_, left)| *left > 0.0);
    // A leak has a warning of its own, and nothing else follows from damaged fuel lines.
    for change in &changes {
        if change.to >= Condition::Critical && change.part != Part::FuelSystem {
            alerts.tell(change.part);
        }
    }

    if let Some((_, age)) = &mut alerts.spoken {
        *age += dt;
    }
    // Without thrust it does not matter any more that fuel is leaking.
    let thrust = damage.power(t) > 0.0;
    let cues = changes.iter().filter_map(|change| RadioCue::of(change, t));
    let cues = cues.filter(|cue| *cue != RadioCue::LosingFuel || thrust);
    let cue = cues.chain(emergency.then_some(RadioCue::Emergency)).min();
    let free = |cue| {
        alerts.spoken.is_none_or(|(last, age)| {
            age >= RADIO_PAUSE || cue < last && (age >= SPOKEN || cue == RadioCue::Emergency)
        })
    };
    if let Some(cue) = cue.filter(|cue| free(*cue)) {
        alerts.spoken = Some((cue, 0.0));
        radio.write(cue);
    }

    alerts.now.clear();
    if state != GameState::Flying {
        return;
    }
    // Whoever tries it in vain is told why, again and as long as the trigger is held.
    let failed = |part| damage.output(part, t) <= 0.0;
    if actions.launch && failed(Part::Avionics) {
        alerts.tell(Part::Avionics);
    }
    if (actions.launch || controls.fire) && failed(Part::WeaponSystem) {
        alerts.tell(Part::WeaponSystem);
    }

    let news = |wanted: Condition| {
        let parts = alerts.news.iter().map(|(part, _)| *part);
        let parts = parts.filter(move |part| damage.condition(*part, t) == Some(wanted));
        parts.filter(|part| *part != Part::Hull)
    };
    let one = |there: bool, alert| there.then_some(alert);
    let stranded = status == Status::Emergency;
    let low = alerts.news.iter().any(|(part, _)| *part == Part::Hull);
    let now: Vec<_> = one(ground_ahead(aircraft, &terrain), Alert::PullUp)
        .into_iter()
        .chain(one(stranded, Alert::Emergency))
        .chain(one(low, Alert::LowHealth))
        // Without any engine it does not matter how much is left.
        .chain(one(damage.leaks(t) && !stranded, Alert::FuelLeak))
        .chain(news(Condition::Failed).map(Alert::Failed))
        .chain(news(Condition::Critical).map(Alert::Critical))
        .chain(one(aircraft.leaving_area, Alert::LeavingArea))
        .collect();
    alerts.now = now;
}

/// Terrain on the flight path within the next seconds, or very close below.
fn ground_ahead(aircraft: &FlightState, terrain: &Terrain) -> bool {
    let ground = |p: Vec3| terrain.height(p.x, p.z).max(0.0);
    // A loop comes back up by itself.
    let ahead = !aircraft.looping()
        && (1..=6).any(|i| {
            let p = aircraft.position + aircraft.velocity() * (i as f32 * 0.4);
            p.y < ground(p) + 6.0
        });
    ahead || aircraft.position.y - ground(aircraft.position) < 12.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Random,
        aircraft::Aircraft,
        combat::tests::{Fight, PLACE},
        damage::Spot,
        hud::Line,
        target::tests::range,
    };
    use KeyCode::*;
    use Part::*;

    const LEFT: Part = Wing(Side::Left);
    const RIGHT: Part = Wing(Side::Right);
    const FRAME_RATES: [f64; 4] = [8.0, 30.0, 60.0, 240.0];

    /// Every radio cue in the order in which it came.
    #[derive(Resource, Default)]
    struct Said(Vec<RadioCue>);

    /// High above the sea in this aircraft, so that nothing but damage is worth a warning.
    fn flying(aircraft: Aircraft) -> Fight {
        let mut fight = Fight::new();
        fight
            .game
            .app
            .insert_resource(aircraft)
            .init_resource::<Said>()
            .add_systems(
                Last,
                |mut cues: MessageReader<RadioCue>, mut said: ResMut<Said>| {
                    said.0.extend(cues.read());
                },
            );
        fight.game.tap(KeyR);
        fight.game.place(PLACE + Vec3::Y * 1000.0, 0.0, 190.0);
        fight.game.frames(1);
        fight
    }

    impl Fight {
        /// A hit on this part of the player, and what is shown right after it.
        fn hurt_part(&mut self, part: Part, amount: f32) {
            self.strike(self.player, part, amount);
            self.tick();
        }

        fn systems(&mut self) -> Vec<String> {
            self.game.lines(|line| matches!(line, Line::System(_)))
        }

        fn radio(&mut self) -> Vec<String> {
            self.game.lines(|line| *line == Line::Radio)
        }

        /// What was said since the last call.
        fn said(&mut self) -> Vec<RadioCue> {
            let mut said = self.game.app.world_mut().resource_mut::<Said>();
            std::mem::take(&mut said.0)
        }
    }

    fn worn(engines: u32, parts: &[(Part, f32)]) -> DamageState {
        let mut damage = DamageState::new(engines, 100.0);
        for &(part, lost) in parts {
            assert!(damage.take(Spot::Only(part), |p| p, lost, 1.0).is_some());
        }
        damage
    }

    fn lines(damage: &DamageState) -> Vec<String> {
        let lines = systems(damage, &Tuning::default().combat).into_iter();
        lines.map(|(line, _)| line).collect()
    }

    #[test]
    fn every_aircraft_shows_the_engines_it_has() {
        let twin = ["ENGINE 1    OK", "ENGINE 2    OK"];
        for (aircraft, engines) in [
            (Aircraft::F14, twin.as_slice()),
            (Aircraft::F16, &["ENGINE      OK"]),
        ] {
            let mut fight = flying(aircraft);
            assert_eq!(fight.systems(), engines);
            // Whatever is hit: an engine that is not there is never named, neither here nor as a warning.
            for part in [Engine(0), Engine(1), LEFT, RIGHT, ControlSurfaces] {
                for amount in [40.0, 30.0, 40.0] {
                    fight.hurt_part(part, amount);
                    let named = [fight.systems(), fight.game.warnings()].concat();
                    let second = named.iter().any(|line| line.contains("ENGINE 2"));
                    let numbers = named.iter().any(|line| line.contains("ENGINE 1"));
                    assert_eq!((second, numbers), (engines.len() == 2, engines.len() == 2));
                }
            }
        }
        // Each of them has a line of its own.
        let mut fight = flying(Aircraft::F14);
        fight.hurt_part(Engine(1), 100.0);
        assert_eq!(fight.systems(), ["ENGINE 1    OK", "ENGINE 2    FAILED"]);
        assert_eq!(fight.game.warnings(), ["ENGINE 2 FAILED"]);
        fight.hurt_part(Engine(0), 40.0);
        assert_eq!(
            fight.systems(),
            ["ENGINE 1    DAMAGED", "ENGINE 2    FAILED"]
        );
    }

    #[test]
    fn the_list_says_what_the_damage_state_says() {
        let t = &Tuning::default().combat;
        let names = [
            (Engine(0), "ENGINE"),
            (LEFT, "LEFT WING"),
            (RIGHT, "RIGHT WING"),
            (ControlSurfaces, "CONTROLS"),
            (FuelSystem, "FUEL"),
            (Avionics, "AVIONICS"),
            (WeaponSystem, "WEAPONS"),
        ];
        for (part, name) in names {
            for (lost, word, level) in [
                (40.0, "DAMAGED", Level::Caution),
                (70.0, "CRITICAL", Level::Warning),
                (100.0, "FAILED", Level::Warning),
            ] {
                let all = systems(&worn(1, &[(part, lost)]), t);
                let found = all.iter().find(|(line, _)| line.starts_with(name));
                let (line, shown) = found.unwrap();
                assert!(line.ends_with(word) && *shown == level, "{line}");
                // Everything else is as new, and only an engine says so.
                assert_eq!(all.len(), if part == Engine(0) { 1 } else { 2 });
            }
        }
        // The hull is the health and has no line here. All others at once fit into the instruments.
        assert_eq!(lines(&worn(1, &[(Hull, 80.0)])), ["ENGINE      OK"]);
        let mut fight = flying(Aircraft::F14);
        let parts: Vec<_> = fight.damage(fight.player).parts().skip(1).collect();
        for &(part, _) in &parts {
            fight.hurt_part(part, 40.0);
        }
        assert_eq!((fight.systems().len(), parts.len()), (8, 8));
        assert_eq!(fight.systems(), lines(&fight.damage(fight.player)));
        assert!(fight.game.warnings().is_empty(), "damaged is no warning");

        // Without fuel no engine works, and the one that had failed before still has.
        let mut damage = worn(2, &[(Engine(1), 100.0), (FuelSystem, 80.0)]);
        damage.leak(1000.0);
        let dry = [
            "ENGINE 1    NO FUEL",
            "ENGINE 2    FAILED",
            "FUEL        EMPTY",
        ];
        assert_eq!(lines(&damage), dry);
        damage.destroy();
        assert!(lines(&damage).is_empty(), "a wreck");
    }

    #[test]
    fn the_most_urgent_warning_comes_first() {
        let mut fight = flying(Aircraft::F14);
        fight.tuning().combat.leak_time = 6.0;
        fight.hurt_part(LEFT, 70.0);
        assert_eq!(fight.game.warnings(), ["LEFT WING CRITICAL"]);
        // What has failed counts more than what is critical, and then what came last.
        fight.hurt_part(Avionics, 100.0);
        assert_eq!(
            fight.game.warnings(),
            ["AVIONICS OFFLINE", "LEFT WING CRITICAL"]
        );
        fight.hurt_part(WeaponSystem, 100.0);
        assert_eq!(
            fight.game.warnings(),
            ["WEAPON UNAVAILABLE", "AVIONICS OFFLINE"]
        );
        fight.hurt_part(FuelSystem, 70.0);
        assert_eq!(
            fight.game.warnings(),
            ["FUEL LEAK  6 S", "WEAPON UNAVAILABLE"]
        );
        fight.hurt_part(Hull, 70.0);
        assert_eq!(fight.game.warnings(), ["HEALTH LOW", "FUEL LEAK  6 S"]);
        // Without any engine the fuel does not matter any more.
        fight.hurt_part(Engine(0), 100.0);
        fight.hurt_part(Engine(1), 100.0);
        assert_eq!(
            fight.game.warnings(),
            ["EMERGENCY  NO THRUST", "HEALTH LOW"]
        );
        // The ground comes before everything.
        fight.game.place(Vec3::new(500.0, 10.0, 900.0), 0.0, 190.0);
        fight.game.frames(1);
        assert_eq!(fight.game.warnings(), ["PULL UP", "EMERGENCY  NO THRUST"]);
        // And after the end there is nothing more to say.
        fight.hurt_part(Hull, 100.0);
        assert_eq!(fight.game.state(), GameState::Crashed);
        for _ in 0..3 {
            assert!(fight.game.lines(|_| true).is_empty());
            fight.game.fly(1.0);
        }

        // The edge of the map is no danger, but it is still told beside one.
        let mut fight = flying(Aircraft::F14);
        let out = Vec3::new(0.0, 900.0, 11_400.0);
        fight.game.place(out, std::f32::consts::PI, 190.0);
        fight.hurt_part(FuelSystem, 70.0);
        assert_eq!(
            fight.game.warnings(),
            ["FUEL LEAK  60 S", "LEAVING AREA - TURNING BACK"]
        );
    }

    #[test]
    fn a_warning_is_news_for_a_moment_and_the_list_keeps_it() {
        for fps in FRAME_RATES {
            let mut fight = flying(Aircraft::F14);
            fight.game.fps = fps;
            fight.hurt_part(Avionics, 70.0);
            assert_eq!(fight.game.warnings(), ["AVIONICS CRITICAL"]);
            // Hit again without another condition: nothing new. A pause holds it.
            fight.game.fly(2.0);
            fight.hurt_part(Avionics, 5.0);
            fight.game.tap(Escape);
            assert!(fight.game.warnings().is_empty(), "behind the pause screen");
            assert_eq!(fight.systems().len(), 3);
            fight.game.fly(20.0);
            fight.game.tap(Escape);
            assert_eq!(fight.game.warnings(), ["AVIONICS CRITICAL"], "{fps}");
            fight.game.fly(2.5);
            assert!(fight.game.warnings().is_empty(), "{fps}");
            assert_eq!(fight.systems()[2], "AVIONICS    CRITICAL");
            // It has become worse, so it is news again, in its new words.
            fight.hurt_part(Avionics, 50.0);
            assert_eq!(fight.game.warnings(), ["AVIONICS OFFLINE"]);
            fight.game.fly(4.5);
            assert!(fight.game.warnings().is_empty());
            fight.game.fly(30.0);
            assert_eq!(fight.systems()[2], "AVIONICS    FAILED");
        }
    }

    #[test]
    fn an_emergency_stays_until_the_restart_and_nothing_after_it() {
        for aircraft in Aircraft::ALL {
            let mut fight = flying(aircraft);
            let engines = fight.damage(fight.player).engines();
            let new = fight.game.lines(|_| true);
            for engine in 0..engines {
                assert_ne!(
                    fight.game.warnings().first().map(String::as_str),
                    Some("EMERGENCY  NO THRUST")
                );
                fight.hurt_part(Engine(engine), 100.0);
            }
            for _ in 0..40 {
                assert_eq!(fight.game.warnings()[0], "EMERGENCY  NO THRUST");
                fight.game.fly(1.0);
            }
            assert_eq!(fight.game.warnings().len(), 1);
            fight.game.tap(KeyR);
            for _ in 0..5 {
                assert_eq!(fight.game.lines(|_| true), new, "{aircraft:?}");
                fight.game.fly(1.0);
            }
        }
        // Fresh warnings and the radio end with a restart as well, also out of a pause.
        for pause in [false, true] {
            let mut fight = flying(Aircraft::F14);
            fight.hurt_part(LEFT, 100.0);
            assert_eq!((fight.game.warnings().len(), fight.radio().len()), (1, 1));
            if pause {
                fight.game.tap(Escape);
            }
            fight.game.tap(KeyR);
            assert_eq!(fight.game.lines(|_| true).len(), 2, "two engines");
            // The next flight may say the same again at once.
            fight.said();
            fight.hurt_part(LEFT, 100.0);
            assert_eq!(fight.said(), [RadioCue::ControlDegraded]);
        }
    }

    #[test]
    fn whoever_tries_a_weapon_that_has_failed_is_told_why() {
        let mut fight = range();
        fight.game.tap(KeyK);
        fight.game.fly(1.0);
        let quiet = |fight: &mut Fight| {
            fight.game.fly(5.0);
            assert!(fight.game.warnings().is_empty());
        };
        // Weapons that work are no reason for a warning, whatever else is missing.
        for key in [KeyJ, KeyL] {
            fight.game.tap(key);
            fight.game.frames(1);
            assert!(fight.game.warnings().is_empty(), "{key:?}");
        }
        fight.hurt_part(WeaponSystem, 100.0);
        quiet(&mut fight);
        for key in [KeyL, KeyJ] {
            fight.game.tap(key);
            assert_eq!(fight.game.warnings(), ["WEAPON UNAVAILABLE"], "{key:?}");
            quiet(&mut fight);
        }
        // As long as the trigger is held, and it is one steady line.
        fight.game.hold(&[KeyJ]);
        for _ in 0..600 {
            fight.game.frames(1);
            assert_eq!(fight.game.warnings(), ["WEAPON UNAVAILABLE"]);
        }
        fight.game.release(&[KeyJ]);
        quiet(&mut fight);

        // The cannon needs no avionics, a missile does.
        let mut fight = range();
        fight.hurt_part(Avionics, 100.0);
        quiet(&mut fight);
        fight.game.tap(KeyJ);
        assert!(fight.game.warnings().is_empty());
        fight.game.tap(KeyL);
        assert_eq!(fight.game.warnings(), ["AVIONICS OFFLINE"]);
    }

    #[test]
    fn the_radio_says_each_thing_once_and_the_most_urgent_first() {
        use RadioCue::*;
        for fps in FRAME_RATES {
            let mut fight = flying(Aircraft::F14);
            fight.game.fps = fps;
            fight.hurt_part(LEFT, 40.0);
            assert_eq!(fight.said(), [SystemsDamaged], "{fps}");
            assert_eq!(fight.radio(), ["RADIO  Systems damaged."]);
            // Nothing interrupts it, and then only something worse is said before the pause is over.
            fight.hurt_part(ControlSurfaces, 100.0);
            assert_eq!(fight.said(), []);
            fight.game.fly(3.3);
            fight.hurt_part(RIGHT, 40.0);
            assert_eq!(fight.said(), []);
            fight.hurt_part(Engine(0), 100.0);
            assert_eq!(fight.said(), [EngineOut]);
            assert_eq!(fight.radio(), ["RADIO  Engine out."]);
            // Two at the same moment are one, and an emergency does not wait.
            fight.strike(fight.player, Avionics, 100.0);
            fight.hurt_part(Engine(1), 100.0);
            assert_eq!(fight.said(), [Emergency]);
            fight.game.fly(3.3);
            assert!(fight.radio().is_empty());
            fight.game.fly(60.0);
            assert_eq!(fight.said(), [], "it does not nag");
            fight.hurt_part(WeaponSystem, 100.0);
            assert_eq!(fight.said(), [WeaponsOffline], "after a pause everything");
        }
        // The only engine is an emergency at once.
        let mut fight = flying(Aircraft::F16);
        fight.hurt_part(Engine(0), 100.0);
        assert_eq!(fight.said(), [Emergency]);
        // The leak is said once, although the part becomes worse, and so is its end.
        let mut fight = flying(Aircraft::F16);
        fight.hurt_part(FuelSystem, 70.0);
        fight.game.fly(20.0);
        fight.hurt_part(FuelSystem, 70.0);
        assert_eq!(fight.said(), [LosingFuel]);
        fight.game.fly(60.0);
        assert_eq!(fight.said(), [Emergency]);
        // Without any thrust the fuel does not matter any more.
        for aircraft in Aircraft::ALL {
            let mut fight = flying(aircraft);
            for engine in 0..fight.damage(fight.player).engines() {
                fight.strike(fight.player, Engine(engine), 100.0);
            }
            fight.tick();
            fight.game.fly(20.0);
            assert_eq!(fight.said(), [Emergency]);
            fight.hurt_part(FuelSystem, 100.0);
            fight.game.fly(1.0);
            assert_eq!(fight.said(), [], "{aircraft:?}");
        }
        // Nobody says anything about an aircraft that is lost.
        let mut fight = flying(Aircraft::F16);
        fight.strike(fight.player, Avionics, 100.0);
        fight.hurt_part(Hull, 100.0);
        fight.game.fly(1.0);
        assert_eq!((fight.said(), fight.radio()), (vec![], vec![]));
    }

    #[test]
    fn radio_cues_have_their_own_name_and_are_short() {
        use RadioCue::*;
        let all = [
            Emergency,
            HeavyDamage,
            EngineOut,
            LosingFuel,
            ControlDegraded,
            AvionicsOffline,
            WeaponsOffline,
            SystemsDamaged,
        ];
        let ids: std::collections::BTreeSet<_> = all.iter().map(|cue| cue.id()).collect();
        assert_eq!(ids.len(), all.len());
        for cue in all {
            let named = cue.id().chars().all(|c| c.is_ascii_lowercase() || c == '_');
            let text = cue.text();
            assert!(named && text.is_ascii() && text.ends_with('.') && text.len() < 30);
        }
    }

    #[test]
    fn damage_of_others_is_not_our_problem() {
        let mut fight = flying(Aircraft::F14);
        let new = fight.game.lines(|_| true);
        let enemy = fight.enemy();
        for part in [Engine(0), LEFT, Avionics, FuelSystem, Hull] {
            fight.strike(enemy, part, 90.0);
            fight.game.frames(2);
            assert_eq!(fight.game.lines(|_| true), new);
        }
        assert_eq!(fight.said(), []);
    }

    /// A long flight in which one thing after the other breaks at any moment.
    #[test]
    fn whatever_happens_the_warnings_are_true_and_do_not_flicker() {
        let mut random = Random::new(457);
        for round in 0..6 {
            let aircraft = Aircraft::ALL[round % 2];
            let mut fight = flying(aircraft);
            let parts: Vec<_> = fight.damage(fight.player).parts().skip(1).collect();
            let (mut last, mut switches) = (Vec::new(), 0);
            let (mut hits, mut said) = (0, Vec::new());
            for frame in 0..60 * 30 {
                if random.unit() < 0.01 {
                    let (part, _) = parts[random.range(0.0..parts.len() as f32) as usize];
                    fight.strike(fight.player, part, random.range(5.0..60.0));
                    hits += 1;
                }
                fight.game.frames(1);
                said.extend(fight.said().into_iter().map(|cue| (frame, cue)));
                let damage = fight.damage(fight.player);
                assert_eq!(fight.systems(), lines(&damage));
                let warnings = fight.game.warnings();
                let t = Tuning::default().combat;
                for warning in &warnings {
                    // Whatever is named is at least critical now.
                    let bad = systems(&damage, &t);
                    let mut bad = bad.iter().filter(|(_, level)| *level == Level::Warning);
                    let word = warning.split(' ').next().unwrap();
                    let known = match word {
                        "EMERGENCY" => damage.power(&t) <= 0.0,
                        _ => bad.any(|(line, _)| line.starts_with(word)),
                    };
                    assert!(known, "{warning} with {:?}", fight.systems());
                }
                // The seconds of the leak count down, that is no other warning.
                let kinds = |line: &String| line.split("  ").next().unwrap().to_string();
                let now: Vec<_> = warnings.iter().map(kinds).collect();
                switches += (now != last) as usize;
                last = now;
            }
            // Each hit can bring one warning and later take it away again.
            assert!(switches <= 2 * hits + 2, "{switches} of {hits} hits");
            for pair in said.windows(2) {
                let ((before, first), (after, second)) = (pair[0], pair[1]);
                let apart = (after - before) as f32 / 60.0;
                let urgent = second < first && apart >= SPOKEN - 0.1;
                let urgent = urgent || second == RadioCue::Emergency;
                assert!(urgent || apart >= RADIO_PAUSE - 0.1, "{pair:?}");
            }
        }
    }
}
