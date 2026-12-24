//! Tuning values, read from `assets/config/tuning.ron` at start and on every restart.

use std::{ops::RangeInclusive, path::PathBuf};

use bevy::prelude::*;
use serde::Deserialize;

use crate::{aircraft::Aircraft, enemy};

const DEFAULTS: &str = include_str!("../assets/config/tuning.ron");

#[derive(Resource, Clone, Debug)]
pub struct Tuning {
    aircraft: Aircraft,
    /// The values of the aircraft being flown.
    pub flight: FlightTuning,
    /// The values of the aircraft that all enemies fly.
    pub enemy_flight: FlightTuning,
    pub combat: CombatTuning,
    pub enemy: EnemyTuning,
    pub input: InputTuning,
    pub camera: CameraTuning,
    pub graphics: GraphicsTuning,
    pub sound: SoundTuning,
    /// Why the file could not be used the last time it was read.
    pub problem: Option<String>,
}

/// The file as it is written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TuningFile {
    flight: FlightSets,
    combat: CombatTuning,
    enemy: EnemyTuning,
    input: InputTuning,
    camera: CameraTuning,
    graphics: GraphicsTuning,
    sound: SoundTuning,
}

/// One complete set of flight values per aircraft.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FlightSets {
    f14: FlightTuning,
    f16: FlightTuning,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct FlightTuning {
    pub start_speed: f32,
    pub min_speed: f32,
    pub max_speed: f32,
    pub afterburner_speed: f32,
    pub throttle_rate: f32,
    pub acceleration: f32,
    pub afterburner_acceleration: f32,
    pub afterburner_response: f32,
    pub deceleration: f32,
    pub airbrake: f32,
    pub speed_ease: f32,
    pub gravity_effect: f32,
    pub turn_drag: f32,
    pub turn_rate_slow: f32,
    pub turn_rate_fast: f32,
    pub turn_response: f32,
    pub max_bank: f32,
    pub max_pitch: f32,
    pub view_distance: f32,
    pub start_altitude: f32,
    pub max_climb_angle: f32,
    pub max_dive_angle: f32,
    pub max_vertical_speed: f32,
    pub pitch_response: f32,
    pub ceiling: f32,
    pub roll_duration: f32,
    pub loop_duration: f32,
    pub loop_speed: f32,
    pub crash_clearance: f32,
    pub play_radius: f32,
}

/// Shared by all aircraft.
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct CombatTuning {
    pub player_health: f32,
    pub enemy_health: f32,
    pub hit_radius: f32,
    pub fire_rate: f32,
    pub shot_damage: f32,
    pub shot_speed: f32,
    pub shot_lifetime: f32,
    pub target_range: f32,
    pub lock_range: f32,
    pub lock_angle: f32,
    pub lock_time: f32,
    pub lock_grace: f32,
    pub missiles: u32,
    pub missile_damage: f32,
    pub missile_cooldown: f32,
    pub missile_speed: f32,
    pub missile_acceleration: f32,
    pub missile_turn_rate: f32,
    pub missile_reach: f32,
    pub missile_lifetime: f32,
    pub missile_linger: f32,
    pub missile_blast: f32,
    pub enemy_missiles: u32,
    pub decoys: u32,
    pub enemy_decoys: u32,
    pub decoy_time: f32,
    pub decoy_range: f32,
    pub decoy_cooldown: f32,
}

/// How enemies fly and attack. They have the flight values of their aircraft and the cannon of everybody,
/// this is what they do with them.
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct EnemyTuning {
    pub agility: f32,
    pub cruise_speed: f32,
    pub engage_range: f32,
    pub engage_time: f32,
    pub overtaking: f32,
    pub passing: f32,
    pub station: f32,
    pub reposition_time: f32,
    pub patience: f32,
    pub level: f32,
    pub clearance: f32,
    pub separation: f32,
    pub attackers: u32,
    pub attack_grace: f32,
    pub attack_range: f32,
    pub attack_angle: f32,
    pub reaction_time: f32,
    pub warning_time: f32,
    pub burst_time: f32,
    pub attack_pause: f32,
    pub attack_gap: f32,
    pub aim_error: f32,
    pub launch_warning: f32,
    pub launch_time: f32,
    pub launch_range: f32,
    pub launch_speed: f32,
    pub launch_turn_rate: f32,
    pub launch_damage: f32,
    pub decoy_delay: f32,
}

/// Response of gamepad sticks and triggers, in shares of their travel.
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct InputTuning {
    pub deadzone: f32,
    pub full_deflection: f32,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct CameraTuning {
    pub yaw_response: f32,
    pub max_yaw_rate: f32,
    pub shake: f32,
    pub side_angle: f32,
    pub turn_roll: f32,
    pub perspective: PerspectiveTuning,
    pub orthographic: OrthographicTuning,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct PerspectiveTuning {
    pub elevation: f32,
    pub climb_share: f32,
    pub look_ahead: f32,
    pub distance: f32,
    pub distance_fast: f32,
    pub distance_high: f32,
    pub fov: f32,
    pub fov_fast: f32,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct OrthographicTuning {
    pub elevation: f32,
    pub climb_share: f32,
    pub look_ahead: f32,
    pub height: f32,
    pub height_fast: f32,
    pub height_high: f32,
}

impl Default for Tuning {
    fn default() -> Self {
        Self::built_in(Aircraft::default())
    }
}

/// Read once at start-up.
#[derive(Deserialize, Clone, Debug)]
pub struct GraphicsTuning {
    pub antialiasing: u32,
    pub shadows: bool,
    pub shadow_map_size: usize,
    pub motion_blur: bool,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct SoundTuning {
    pub volume: f32,
}

impl Tuning {
    pub fn built_in(aircraft: Aircraft) -> Self {
        Self::parse(DEFAULTS, aircraft).expect("built-in tuning.ron is valid")
    }

    /// The values at start-up: built-in ones, replaced by the tuning file if that is usable.
    pub fn load(aircraft: Aircraft) -> Self {
        let mut tuning = Self::built_in(aircraft);
        tuning.reload();
        tuning
    }

    /// Reads the tuning file again. A missing, broken or unusable file changes nothing.
    pub fn reload(&mut self) {
        let path = asset_dir().join("config/tuning.ron");
        let parsed = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| Self::parse(&text, self.aircraft));
        match parsed {
            Ok(tuning) => *self = tuning,
            Err(error) => {
                warn!("{}: {error} - keeping the values in use", path.display());
                self.problem = Some(error);
            }
        }
    }

    /// Checks the values of both aircraft, whichever is flown.
    fn parse(text: &str, aircraft: Aircraft) -> Result<Self, String> {
        let file: TuningFile = ron::from_str(text).map_err(|e| e.to_string())?;
        let sets = [
            ("f14: ", file.flight.f14.limits()),
            ("f16: ", file.flight.f16.limits()),
            ("", file.combat.limits()),
            ("enemy: ", file.enemy.limits()),
            ("", file.input.limits()),
            ("", file.sound.limits()),
        ];
        for (set, limits) in sets {
            for (name, value, allowed) in limits {
                // Also false for NaN.
                if !allowed.contains(&value) {
                    let (from, to) = allowed.into_inner();
                    return Err(format!("{set}{name} is {value}, allowed is {from} to {to}"));
                }
            }
        }
        let set = |aircraft| match aircraft {
            Aircraft::F14 => &file.flight.f14,
            Aircraft::F16 => &file.flight.f16,
        };
        Ok(Self {
            aircraft,
            flight: set(aircraft).clone(),
            enemy_flight: set(enemy::AIRCRAFT).clone(),
            combat: file.combat,
            enemy: file.enemy,
            input: file.input,
            camera: file.camera,
            graphics: file.graphics,
            sound: file.sound,
            problem: None,
        })
    }
}

type Limits = Vec<(&'static str, f32, RangeInclusive<f32>)>;

impl CombatTuning {
    fn limits(&self) -> Limits {
        vec![
            ("player_health", self.player_health, 1.0..=100_000.0),
            ("enemy_health", self.enemy_health, 1.0..=100_000.0),
            ("hit_radius", self.hit_radius, 1.0..=100.0),
            // At most one shot per tick. Together with the lifetime this also limits their number.
            ("fire_rate", self.fire_rate, 0.1..=60.0),
            ("shot_damage", self.shot_damage, 0.1..=100_000.0),
            ("shot_speed", self.shot_speed, 100.0..=5000.0),
            ("shot_lifetime", self.shot_lifetime, 0.1..=5.0),
            ("target_range", self.target_range, 100.0..=30_000.0),
            ("lock_range", self.lock_range, 100.0..=self.target_range),
            ("lock_angle", self.lock_angle, 1.0..=90.0),
            ("lock_time", self.lock_time, 0.01..=10.0),
            ("lock_grace", self.lock_grace, 0.0..=5.0),
            ("missiles", self.missiles as f32, 0.0..=99.0),
            ("missile_damage", self.missile_damage, 0.1..=100_000.0),
            ("missile_cooldown", self.missile_cooldown, 0.0..=60.0),
            ("missile_speed", self.missile_speed, 100.0..=5000.0),
            (
                "missile_acceleration",
                self.missile_acceleration,
                1.0..=100_000.0,
            ),
            ("missile_turn_rate", self.missile_turn_rate, 1.0..=720.0),
            ("missile_reach", self.missile_reach, 0.0..=500.0),
            ("missile_lifetime", self.missile_lifetime, 0.1..=30.0),
            ("missile_linger", self.missile_linger, 0.0..=5.0),
            ("missile_blast", self.missile_blast, 1.0..=1000.0),
            ("enemy_missiles", self.enemy_missiles as f32, 0.0..=99.0),
            ("decoys", self.decoys as f32, 0.0..=99.0),
            ("enemy_decoys", self.enemy_decoys as f32, 0.0..=99.0),
            ("decoy_time", self.decoy_time, 0.1..=10.0),
            ("decoy_range", self.decoy_range, 50.0..=10_000.0),
            // Never several in the same moment.
            ("decoy_cooldown", self.decoy_cooldown, 0.2..=60.0),
        ]
    }
}

impl EnemyTuning {
    fn limits(&self) -> Limits {
        vec![
            ("agility", self.agility, 0.1..=1.0),
            ("cruise_speed", self.cruise_speed, 10.0..=2000.0),
            ("engage_range", self.engage_range, 200.0..=10_000.0),
            ("engage_time", self.engage_time, 2.0..=60.0),
            ("overtaking", self.overtaking, 0.0..=300.0),
            ("passing", self.passing, 0.0..=2000.0),
            ("station", self.station, 200.0..=5000.0),
            ("reposition_time", self.reposition_time, 2.0..=60.0),
            ("patience", self.patience, 1.0..=60.0),
            ("level", self.level, 0.0..=500.0),
            ("clearance", self.clearance, 60.0..=1000.0),
            ("separation", self.separation, 20.0..=1000.0),
            ("attackers", self.attackers as f32, 0.0..=99.0),
            ("attack_grace", self.attack_grace, 0.0..=600.0),
            ("attack_range", self.attack_range, 100.0..=10_000.0),
            ("attack_angle", self.attack_angle, 5.0..=90.0),
            ("reaction_time", self.reaction_time, 0.0..=10.0),
            // Never without a warning, never without a pause.
            ("warning_time", self.warning_time, 0.5..=10.0),
            ("burst_time", self.burst_time, 0.1..=5.0),
            ("attack_pause", self.attack_pause, 1.0..=600.0),
            ("attack_gap", self.attack_gap, 0.0..=60.0),
            ("aim_error", self.aim_error, 0.0..=500.0),
            ("launch_warning", self.launch_warning, 0.5..=10.0),
            // Never so close that there is no time left for an answer.
            ("launch_time", self.launch_time, 1.0..=10.0),
            ("launch_range", self.launch_range, 100.0..=10_000.0),
            ("launch_speed", self.launch_speed, 100.0..=5000.0),
            ("launch_turn_rate", self.launch_turn_rate, 1.0..=720.0),
            ("launch_damage", self.launch_damage, 0.1..=100_000.0),
            ("decoy_delay", self.decoy_delay, 0.0..=30.0),
        ]
    }
}

impl SoundTuning {
    fn limits(&self) -> Limits {
        vec![("volume", self.volume, 0.0..=1.0)]
    }
}

impl InputTuning {
    fn limits(&self) -> Limits {
        vec![
            ("deadzone", self.deadzone, 0.0..=0.9),
            (
                "full_deflection",
                self.full_deflection,
                self.deadzone + 0.01..=1.0,
            ),
        ]
    }
}

impl FlightTuning {
    /// What the simulation can work with. Wide on purpose: this keeps the flight state sound, it
    /// does not judge the feel.
    fn limits(&self) -> Limits {
        let f = self;
        vec![
            ("min_speed", f.min_speed, 10.0..=1000.0),
            ("max_speed", f.max_speed, f.min_speed + 1.0..=1500.0),
            ("start_speed", f.start_speed, f.min_speed..=f.max_speed),
            (
                "afterburner_speed",
                f.afterburner_speed,
                f.max_speed..=2000.0,
            ),
            ("throttle_rate", f.throttle_rate, 0.01..=100.0),
            ("acceleration", f.acceleration, 1.0..=500.0),
            (
                "afterburner_acceleration",
                f.afterburner_acceleration,
                1.0..=500.0,
            ),
            ("afterburner_response", f.afterburner_response, 0.1..=60.0),
            ("deceleration", f.deceleration, 1.0..=500.0),
            ("airbrake", f.airbrake, 0.0..=500.0),
            ("speed_ease", f.speed_ease, 10.0..=500.0),
            ("gravity_effect", f.gravity_effect, 0.0..=5.0),
            ("turn_drag", f.turn_drag, 0.0..=500.0),
            ("turn_rate_slow", f.turn_rate_slow, 1.0..=360.0),
            ("turn_rate_fast", f.turn_rate_fast, 1.0..=f.turn_rate_slow),
            ("turn_response", f.turn_response, 0.1..=60.0),
            ("max_bank", f.max_bank, 0.0..=90.0),
            ("max_pitch", f.max_pitch, 0.0..=80.0),
            ("view_distance", f.view_distance, 0.3..=3.0),
            (
                "start_altitude",
                f.start_altitude,
                f.crash_clearance + 10.0..=20_000.0,
            ),
            ("max_climb_angle", f.max_climb_angle, 1.0..=80.0),
            ("max_dive_angle", f.max_dive_angle, 1.0..=80.0),
            ("max_vertical_speed", f.max_vertical_speed, 1.0..=2000.0),
            ("pitch_response", f.pitch_response, 0.1..=60.0),
            ("ceiling", f.ceiling, f.start_altitude..=20_000.0),
            ("roll_duration", f.roll_duration, 0.3..=10.0),
            ("loop_duration", f.loop_duration, 1.0..=20.0),
            (
                "loop_speed",
                f.loop_speed,
                f.min_speed..=f.afterburner_speed,
            ),
            ("crash_clearance", f.crash_clearance, 0.0..=50.0),
            ("play_radius", f.play_radius, 1000.0..=100_000.0),
        ]
    }
}

/// Finds `assets/` next to the executable (shipped build), in the working directory, or in the
/// source tree (`cargo run`, or the binary started straight from `target/`).
pub fn asset_dir() -> PathBuf {
    let exe = std::env::current_exe().ok();
    [
        exe.and_then(|p| p.parent().map(|dir| dir.join("assets"))),
        std::env::current_dir().ok().map(|dir| dir.join("assets")),
    ]
    .into_iter()
    .flatten()
    .find(|dir| dir.join("config/tuning.ron").is_file())
    .unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/assets")))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// The built-in file with one value replaced, flight values in the set of this aircraft.
    fn with(aircraft: Aircraft, name: &str, value: &str) -> Result<Tuning, String> {
        let set = DEFAULTS.find(&format!(" {}: (", aircraft.id())).unwrap();
        let start = set + DEFAULTS[set..].find(&format!(" {name}: ")).expect(name) + name.len() + 3;
        let end = start + DEFAULTS[start..].find(',').unwrap();
        let text = format!("{}{value}{}", &DEFAULTS[..start], &DEFAULTS[end..]);
        Tuning::parse(&text, aircraft)
    }

    #[test]
    fn unusable_values_are_refused_by_name() {
        for (name, value) in [
            ("max_speed", "80.0"),
            ("afterburner_speed", "200.0"),
            ("start_speed", "0.0"),
            ("min_speed", "-105.0"),
            ("speed_ease", "0.0"),
            ("turn_rate_fast", "0.0"),
            ("ceiling", "100.0"),
            ("start_altitude", "0.0"),
            ("pitch_response", "NaN"),
            ("max_climb_angle", "inf"),
            // Slower than the aircraft can fly.
            ("loop_speed", "50.0"),
            ("full_deflection", "0.1"),
            ("player_health", "0.0"),
            ("enemy_health", "NaN"),
            ("hit_radius", "-8.0"),
            ("fire_rate", "0.0"),
            ("shot_damage", "-8.0"),
            ("shot_speed", "inf"),
            ("shot_lifetime", "60.0"),
            ("target_range", "inf"),
            // Further than an enemy can be chosen.
            ("lock_range", "7000.0"),
            ("lock_angle", "0.0"),
            ("lock_time", "0.0"),
            ("lock_grace", "-1.0"),
            ("missiles", "1000"),
            ("missile_damage", "0.0"),
            ("missile_cooldown", "NaN"),
            ("missile_speed", "0.0"),
            ("missile_acceleration", "0.0"),
            ("missile_turn_rate", "-90.0"),
            ("missile_reach", "-1.0"),
            ("missile_lifetime", "inf"),
            ("missile_linger", "-0.5"),
            ("missile_blast", "0.0"),
            ("enemy_missiles", "1000"),
            ("decoys", "1000"),
            ("enemy_decoys", "1000"),
            ("decoy_time", "0.0"),
            ("decoy_range", "inf"),
            ("decoy_cooldown", "0.0"),
            // More than the full stick.
            ("agility", "1.5"),
            ("cruise_speed", "NaN"),
            ("engage_range", "0.0"),
            ("engage_time", "0.0"),
            ("overtaking", "-1.0"),
            ("passing", "-110.0"),
            ("station", "inf"),
            ("reposition_time", "0.0"),
            ("patience", "0.0"),
            ("level", "-25.0"),
            // Lower than the buildings.
            ("clearance", "30.0"),
            ("separation", "0.0"),
            ("attackers", "1000"),
            ("attack_grace", "-1.0"),
            ("attack_range", "inf"),
            ("attack_angle", "0.0"),
            ("reaction_time", "NaN"),
            // Fire without a warning, without an end and without a pause.
            ("warning_time", "0.0"),
            ("burst_time", "60.0"),
            ("attack_pause", "0.0"),
            ("attack_gap", "-1.0"),
            ("aim_error", "-1.0"),
            ("launch_warning", "0.0"),
            ("launch_time", "0.0"),
            ("launch_range", "0.0"),
            ("launch_speed", "NaN"),
            ("launch_turn_rate", "0.0"),
            ("launch_damage", "-30.0"),
            ("decoy_delay", "-1.0"),
            ("volume", "11.0"),
        ] {
            let error = with(Aircraft::F14, name, value).expect_err(name);
            assert!(error.contains(name) || name == "min_speed", "{error}");
        }
        assert!(with(Aircraft::F14, "ceiling", "oops").is_err());
        assert!(with(Aircraft::F14, "ceiling", "2500.0").is_ok());
    }

    #[test]
    fn each_aircraft_reads_its_own_values() {
        for aircraft in Aircraft::ALL {
            let other = Aircraft::ALL.into_iter().find(|a| *a != aircraft).unwrap();
            let changed = with(aircraft, "ceiling", "2500.0").unwrap();
            assert_eq!(changed.flight.ceiling, 2500.0);
            assert_eq!(Tuning::built_in(other).flight.ceiling, 3200.0);
            // A mistake in the set that is not flown is reported as well, with its name.
            let error = with(aircraft, "max_speed", "80.0").unwrap_err();
            assert!(error.starts_with(aircraft.id()), "{error}");
        }
    }

    /// Every value at both ends of its range, as far as the other values allow it.
    pub fn extremes() -> Vec<(String, Tuning)> {
        let mut all = Vec::new();
        for aircraft in Aircraft::ALL {
            let tuning = Tuning::built_in(aircraft);
            let limits = [
                tuning.flight.limits(),
                tuning.combat.limits(),
                tuning.enemy.limits(),
                tuning.input.limits(),
            ]
            .concat();
            for (name, _, range) in limits {
                for value in [*range.start(), *range.end()] {
                    if let Ok(tuning) = with(aircraft, name, &format!("{value:?}")) {
                        all.push((format!("{} {name} {value}", aircraft.id()), tuning));
                    }
                }
            }
        }
        all
    }
}
