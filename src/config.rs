//! Tuning values, read from `assets/config/tuning.ron` at start and on every restart.

use std::path::PathBuf;

use bevy::prelude::*;
use serde::Deserialize;

const DEFAULTS: &str = include_str!("../assets/config/tuning.ron");

#[derive(Resource, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    pub flight: FlightTuning,
    pub camera: CameraTuning,
    pub graphics: GraphicsTuning,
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
    pub deceleration: f32,
    pub airbrake: f32,
    pub gravity_effect: f32,
    pub turn_drag: f32,
    pub turn_rate_slow: f32,
    pub turn_rate_fast: f32,
    pub max_bank: f32,
    pub roll_response: f32,
    pub max_climb_angle: f32,
    pub max_dive_angle: f32,
    pub pitch_response: f32,
    pub ceiling: f32,
    pub crash_clearance: f32,
    pub play_radius: f32,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct CameraTuning {
    pub yaw_response: f32,
    pub max_yaw_rate: f32,
    pub look_ahead: f32,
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
    pub height: f32,
    pub height_fast: f32,
    pub height_high: f32,
}

impl Default for Tuning {
    fn default() -> Self {
        ron::from_str(DEFAULTS).expect("built-in tuning.ron is valid")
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
    /// Reads the tuning file; a missing or broken file falls back to the built-in values.
    pub fn load() -> Self {
        let path = asset_dir().join("config/tuning.ron");
        let parsed = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| ron::from_str(&text).map_err(|e| e.to_string()));
        parsed.unwrap_or_else(|error| {
            warn!("{}: {error} - using built-in tuning", path.display());
            Self::default()
        })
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
