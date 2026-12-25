//! Tuning values, read from `assets/config/tuning.ron` at start and on every restart.

use std::{ops::RangeInclusive, path::PathBuf};

use bevy::prelude::*;
use serde::Deserialize;

use crate::{
    aircraft::Aircraft,
    enemy,
    handling::Handling,
    profile::{AircraftProfile, GunProfile, Profiles, ProfilesFile},
};

const DEFAULTS: &str = include_str!("../assets/config/tuning.ron");

#[derive(Resource, Clone, Debug)]
pub struct Tuning {
    aircraft: Aircraft,
    /// The values of the aircraft being flown.
    pub flight: FlightTuning,
    /// The values of the aircraft that all enemies fly.
    pub enemy_flight: FlightTuning,
    /// Weapons, and what each aircraft is and carries.
    pub profiles: Profiles,
    pub combat: CombatTuning,
    pub enemy: EnemyTuning,
    pub input: InputTuning,
    pub camera: CameraTuning,
    pub light: LightTuning,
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
    profiles: ProfilesFile,
    combat: CombatTuning,
    enemy: EnemyTuning,
    input: InputTuning,
    camera: CameraTuning,
    light: LightTuning,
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
    /// Not in the file: what damage has left of the values above, see `FlightTuning::with`.
    #[serde(skip)]
    pub handling: Handling,
}

/// Shared by all aircraft and all weapons. What belongs to one weapon is in its profile.
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct CombatTuning {
    pub player_health: f32,
    pub enemy_health: f32,
    pub part_damage: f32,
    pub player_part_damage: f32,
    pub damaged_at: f32,
    pub critical_at: f32,
    pub damaged_output: f32,
    pub critical_output: f32,
    pub least_control: f32,
    pub least_climb: f32,
    pub leak_time: f32,
    pub missile_drag: f32,
    pub hit_radius: f32,
    pub target_range: f32,
    pub lock_grace: f32,
    pub missile_linger: f32,
    pub missile_blast: f32,
    pub enemy_missiles: u32,
    pub enemy_decoys: u32,
    pub decoy_time: f32,
    pub decoy_range: f32,
    pub decoy_cooldown: f32,
    pub recovery_speed: f32,
    pub recovery_time: f32,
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
    pub launch_speed: f32,
    pub launch_turn_rate: f32,
    pub launch_damage: f32,
    pub decoy_delay: f32,
    pub gives_up: f32,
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

/// Sky, sun and air, see `environment::light`. The direction of the sun is `environment::SUN_DIRECTION`, because
/// the shadows of the mountains are calculated from it.
#[derive(Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct LightTuning {
    pub sun_color: (f32, f32, f32),
    pub exposure: f32,
    pub shade: f32,
    pub air: f32,
    pub dust: f32,
    pub haze_distance: f32,
    pub haze_color: (f32, f32, f32),
    pub glitter: f32,
}

/// Read once at start-up.
#[derive(Deserialize, Clone, Debug)]
pub struct GraphicsTuning {
    pub antialiasing: u32,
    pub shadows: bool,
    pub shadow_map_size: usize,
    pub shadow_distance: f32,
    pub motion_blur: bool,
    /// How much smoke, fire and pieces damage may show, see `wear::Budget`.
    pub damage_effects: u32,
    /// How many clouds there are, see `clouds::Sky`.
    pub clouds: u32,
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
    pub fn parse(text: &str, aircraft: Aircraft) -> Result<Self, String> {
        let file: TuningFile = ron::from_str(text).map_err(|e| e.to_string())?;
        let sets = [
            ("f14: ", file.flight.f14.limits()),
            ("f16: ", file.flight.f16.limits()),
            ("", file.combat.limits()),
            ("enemy: ", file.enemy.limits()),
            ("", file.input.limits()),
            ("light: ", file.light.limits()),
            ("", file.graphics.limits()),
            ("", file.sound.limits()),
        ];
        for (set, limits) in sets {
            check(set, limits)?;
        }
        let profiles = Profiles::read(file.profiles, file.combat.target_range)?;
        for profile in profiles.all() {
            let id = &profile.id;
            let aircraft = Aircraft::from_id(id).ok_or(format!("there is no aircraft \"{id}\""))?;
            let (engines, nozzles) = (profile.engine_count, aircraft.nozzles());
            if engines != nozzles {
                return Err(format!(
                    "{id}: engine_count is {engines}, its model has {nozzles}"
                ));
            }
        }
        if let Some(missing) = Aircraft::ALL
            .into_iter()
            .find(|aircraft| profiles.aircraft(aircraft.id()).is_none())
        {
            return Err(format!("{} has no profile", missing.id()));
        }
        // Enemies have some of the missiles and flares of their aircraft, never more.
        let theirs = profiles.aircraft(enemy::AIRCRAFT.id());
        let (missiles, decoys) = theirs.map_or((0, 0), |own| (own.missiles(), own.decoys));
        for (name, wanted, most) in [
            ("enemy_missiles", file.combat.enemy_missiles, missiles),
            ("enemy_decoys", file.combat.enemy_decoys, decoys),
        ] {
            if wanted > most {
                return Err(format!(
                    "{name} is {wanted}, their aircraft starts with {most}"
                ));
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
            profiles,
            combat: file.combat,
            enemy: file.enemy,
            input: file.input,
            camera: file.camera,
            light: file.light,
            graphics: file.graphics,
            sound: file.sound,
            problem: None,
        })
    }

    /// What this aircraft is and carries.
    pub fn profile(&self, aircraft: Aircraft) -> &AircraftProfile {
        let profile = self.profiles.aircraft(aircraft.id());
        profile.expect("`parse` refuses a file without it")
    }

    /// The gun this aircraft starts with.
    pub fn gun(&self, aircraft: Aircraft) -> &GunProfile {
        self.profiles.gun(self.profile(aircraft).gun)
    }
}

pub type Limits = Vec<(&'static str, f32, RangeInclusive<f32>)>;

/// Refuses the first value outside of its limits, by its name and that of its set.
pub fn check(set: &str, limits: Limits) -> Result<(), String> {
    for (name, value, allowed) in limits {
        // Also false for NaN.
        if !allowed.contains(&value) {
            let (from, to) = allowed.into_inner();
            return Err(format!("{set}{name} is {value}, allowed is {from} to {to}"));
        }
    }
    Ok(())
}

impl CombatTuning {
    fn limits(&self) -> Limits {
        vec![
            ("player_health", self.player_health, 1.0..=100_000.0),
            ("enemy_health", self.enemy_health, 1.0..=100_000.0),
            ("part_damage", self.part_damage, 0.0..=10.0),
            ("player_part_damage", self.player_part_damage, 0.0..=10.0),
            ("damaged_at", self.damaged_at, 0.02..=0.99),
            // Always worse than damaged.
            (
                "critical_at",
                self.critical_at,
                0.01..=self.damaged_at - 0.01,
            ),
            // Never better when it is worse, and something is left until it has failed.
            ("damaged_output", self.damaged_output, 0.05..=1.0),
            (
                "critical_output",
                self.critical_output,
                0.05..=self.damaged_output,
            ),
            // However bad it is, it can be steered.
            ("least_control", self.least_control, 0.25..=1.0),
            ("least_climb", self.least_climb, 0.0..=1.0),
            ("leak_time", self.leak_time, 0.0..=600.0),
            ("missile_drag", self.missile_drag, 0.0..=0.1),
            ("hit_radius", self.hit_radius, 1.0..=100.0),
            ("target_range", self.target_range, 100.0..=30_000.0),
            ("lock_grace", self.lock_grace, 0.0..=5.0),
            ("missile_linger", self.missile_linger, 0.0..=5.0),
            ("missile_blast", self.missile_blast, 1.0..=1000.0),
            ("enemy_missiles", self.enemy_missiles as f32, 0.0..=99.0),
            ("enemy_decoys", self.enemy_decoys as f32, 0.0..=99.0),
            ("decoy_time", self.decoy_time, 0.1..=10.0),
            ("decoy_range", self.decoy_range, 50.0..=10_000.0),
            // Never several in the same moment.
            ("decoy_cooldown", self.decoy_cooldown, 0.2..=60.0),
            // Never slower than every aircraft can fly, and never in passing.
            ("recovery_speed", self.recovery_speed, 130.0..=2000.0),
            ("recovery_time", self.recovery_time, 0.5..=5.0),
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
            // Shares of the values of its missile. The same one is never better in the hands of an enemy.
            ("launch_speed", self.launch_speed, 0.1..=1.0),
            ("launch_turn_rate", self.launch_turn_rate, 0.01..=1.0),
            ("launch_damage", self.launch_damage, 0.01..=1.0),
            ("decoy_delay", self.decoy_delay, 0.0..=30.0),
            ("gives_up", self.gives_up, 0.0..=600.0),
        ]
    }
}

impl SoundTuning {
    fn limits(&self) -> Limits {
        vec![("volume", self.volume, 0.0..=1.0)]
    }
}

impl LightTuning {
    fn limits(&self) -> Limits {
        let (sun, haze) = (self.sun_color, self.haze_color);
        vec![
            ("sun_color", sun.0, 0.0..=1.0),
            ("sun_color", sun.1, 0.0..=1.0),
            ("sun_color", sun.2, 0.0..=1.0),
            ("exposure", self.exposure, 8.0..=16.0),
            ("shade", self.shade, 0.0..=5.0),
            // With more air the tables of the sky run out of numbers, and a line shows at the horizon.
            ("air", self.air, 0.2..=1.5),
            ("dust", self.dust, 0.0..=10.0),
            // Targets can be chosen up to 6 km away and have to be seen there.
            ("haze_distance", self.haze_distance, 15_000.0..=200_000.0),
            ("haze_color", haze.0, 0.0..=10.0),
            ("haze_color", haze.1, 0.0..=10.0),
            ("haze_color", haze.2, 0.0..=10.0),
            ("glitter", self.glitter, 0.01..=10.0),
        ]
    }
}

impl GraphicsTuning {
    /// The others have no wrong values.
    fn limits(&self) -> Limits {
        vec![
            // The nearest of the three parts already covers 260 m.
            ("shadow_distance", self.shadow_distance, 500.0..=5000.0),
            ("damage_effects", self.damage_effects as f32, 1.0..=2.0),
            ("clouds", self.clouds as f32, 0.0..=2.0),
        ]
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
    use crate::profile::MissileProfile;

    /// The built-in file with one value replaced, flight values in the set of this aircraft.
    fn with(aircraft: Aircraft, name: &str, value: &str) -> Result<Tuning, String> {
        let text = replaced(&format!(" {}: (", aircraft.id()), name, value);
        Tuning::parse(&text, aircraft)
    }

    /// The text of the built-in file with another value for the first `name` after `place`.
    pub fn replaced(place: &str, name: &str, value: &str) -> String {
        let set = DEFAULTS.find(place).expect(place);
        let start = set + DEFAULTS[set..].find(&format!(" {name}: ")).expect(name) + name.len() + 3;
        let end = start + DEFAULTS[start..].find(',').unwrap();
        format!("{}{value}{}", &DEFAULTS[..start], &DEFAULTS[end..])
    }

    pub fn parse(text: &str) -> Result<Tuning, String> {
        Tuning::parse(text, Aircraft::F14)
    }

    /// For tests that need a weapon with other values.
    impl Tuning {
        pub fn gun_mut(&mut self, aircraft: Aircraft) -> &mut GunProfile {
            let id = self.profile(aircraft).gun;
            self.profiles.gun_mut(id)
        }

        /// The one that leaves first.
        pub fn missile(&self, aircraft: Aircraft) -> &MissileProfile {
            let first = self.profile(aircraft).slots[0].missile;
            self.profiles.missile(first.unwrap())
        }

        pub fn missile_mut(&mut self, aircraft: Aircraft) -> &mut MissileProfile {
            let first = self.profile(aircraft).slots[0].missile;
            self.profiles.missile_mut(first.unwrap())
        }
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
            ("part_damage", "-1.0"),
            ("damaged_at", "1.0"),
            ("critical_at", "0.8"),
            ("player_part_damage", "11.0"),
            ("damaged_output", "1.1"),
            ("critical_output", "0.9"),
            ("least_control", "0.1"),
            ("least_climb", "-0.1"),
            ("leak_time", "-1.0"),
            ("missile_drag", "0.2"),
            ("hit_radius", "-8.0"),
            ("target_range", "inf"),
            ("lock_grace", "-1.0"),
            ("missile_linger", "-0.5"),
            ("missile_blast", "0.0"),
            ("enemy_missiles", "1000"),
            ("enemy_decoys", "1000"),
            ("decoy_time", "0.0"),
            ("decoy_range", "inf"),
            ("decoy_cooldown", "0.0"),
            // Slower than the aircraft can fly.
            ("recovery_speed", "100.0"),
            ("recovery_time", "0.0"),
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
            ("launch_speed", "NaN"),
            ("launch_turn_rate", "0.0"),
            // More than the weapon of the player does.
            ("launch_damage", "1.1"),
            ("decoy_delay", "-1.0"),
            ("gives_up", "inf"),
            ("volume", "11.0"),
            ("sun_color", "(2.0"),
            ("exposure", "NaN"),
            ("shade", "-1.0"),
            ("air", "2.5"),
            ("dust", "-1.0"),
            // Would hide targets.
            ("haze_distance", "6000.0"),
            ("haze_color", "(-1.0"),
            ("glitter", "0.0"),
            ("shadow_distance", "100.0"),
            ("damage_effects", "0"),
            ("damage_effects", "3"),
            ("clouds", "3"),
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
            // The weapons it starts with.
            let (gun, missile) = (tuning.gun(aircraft), tuning.missile(aircraft));
            let locks = missile.limits(tuning.combat.target_range);
            for (id, limits) in [(&gun.id, gun.limits()), (&missile.id, locks)] {
                for (name, _, range) in limits {
                    for value in [*range.start(), *range.end()] {
                        let text = replaced(&format!("id: \"{id}\""), name, &format!("{value:?}"));
                        let tuning = Tuning::parse(&text, aircraft).unwrap();
                        all.push((format!("{} {id} {name} {value}", aircraft.id()), tuning));
                    }
                }
            }
        }
        all
    }
}
