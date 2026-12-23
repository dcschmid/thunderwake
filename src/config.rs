//! Tuning values, read from `assets/config/tuning.ron` at start and on every restart.

use std::{ops::RangeInclusive, path::PathBuf};

use bevy::prelude::*;
use serde::Deserialize;

const DEFAULTS: &str = include_str!("../assets/config/tuning.ron");

#[derive(Resource, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    pub flight: FlightTuning,
    pub input: InputTuning,
    pub camera: CameraTuning,
    pub graphics: GraphicsTuning,
    /// Why the file could not be used the last time it was read.
    #[serde(skip)]
    pub problem: Option<String>,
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
    pub start_altitude: f32,
    pub max_climb_angle: f32,
    pub max_dive_angle: f32,
    pub max_vertical_speed: f32,
    pub pitch_response: f32,
    pub ceiling: f32,
    pub roll_duration: f32,
    pub loop_duration: f32,
    pub crash_clearance: f32,
    pub play_radius: f32,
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
        Self::parse(DEFAULTS).expect("built-in tuning.ron is valid")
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

impl Tuning {
    /// The values at start-up: built-in ones, replaced by the tuning file if that is usable.
    pub fn load() -> Self {
        let mut tuning = Self::default();
        tuning.reload();
        tuning
    }

    /// Reads the tuning file again. A missing, broken or unusable file changes nothing.
    pub fn reload(&mut self) {
        let path = asset_dir().join("config/tuning.ron");
        let parsed = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| Self::parse(&text));
        match parsed {
            Ok(tuning) => *self = tuning,
            Err(error) => {
                warn!("{}: {error} - keeping the values in use", path.display());
                self.problem = Some(error);
            }
        }
    }

    fn parse(text: &str) -> Result<Self, String> {
        let tuning: Self = ron::from_str(text).map_err(|e| e.to_string())?;
        for (name, value, allowed) in tuning.limits() {
            // Also false for NaN.
            if !allowed.contains(&value) {
                let (from, to) = allowed.into_inner();
                return Err(format!("{name} is {value}, allowed is {from} to {to}"));
            }
        }
        Ok(tuning)
    }

    /// What the simulation can work with. Wide on purpose: this keeps the flight state sound, it
    /// does not judge the feel.
    fn limits(&self) -> Vec<(&'static str, f32, RangeInclusive<f32>)> {
        let f = &self.flight;
        let i = &self.input;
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
            ("crash_clearance", f.crash_clearance, 0.0..=50.0),
            ("play_radius", f.play_radius, 1000.0..=100_000.0),
            ("deadzone", i.deadzone, 0.0..=0.9),
            (
                "full_deflection",
                i.full_deflection,
                i.deadzone + 0.01..=1.0,
            ),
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

    /// The built-in file with one value replaced.
    fn with(name: &str, value: &str) -> Result<Tuning, String> {
        let start = DEFAULTS.find(&format!(" {name}: ")).expect(name) + name.len() + 3;
        let end = start + DEFAULTS[start..].find(',').unwrap();
        Tuning::parse(&format!(
            "{}{value}{}",
            &DEFAULTS[..start],
            &DEFAULTS[end..]
        ))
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
            ("full_deflection", "0.1"),
        ] {
            let error = with(name, value).expect_err(name);
            assert!(error.contains(name) || name == "min_speed", "{error}");
        }
        assert!(with("ceiling", "oops").is_err());
        assert!(with("ceiling", "2500.0").is_ok());
    }

    /// Every value at both ends of its range, as far as the other values allow it.
    pub fn extremes() -> Vec<(String, Tuning)> {
        Tuning::default()
            .limits()
            .into_iter()
            .flat_map(|(name, _, range)| {
                [*range.start(), *range.end()].map(|v| (format!("{name} {v}"), name, v))
            })
            .filter_map(|(label, name, v)| Some((label, with(name, &format!("{v:?}")).ok()?)))
            .collect()
    }
}
