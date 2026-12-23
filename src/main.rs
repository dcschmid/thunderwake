//! THUNDERWAKE ACES - Phase 1 flight prototype.

mod camera;
mod capture;
mod config;
mod effects;
mod environment;
mod flight;
mod hud;
mod input;
mod landmarks;
mod loading;
mod terrain;
mod textures;

use bevy::{
    asset::AssetEventSystems,
    diagnostic::FrameTimeDiagnosticsPlugin,
    prelude::*,
    window::{PresentMode, WindowMode},
};

use config::Tuning;
use flight::FlightState;
use input::Actions;

#[derive(States, Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum GameState {
    #[default]
    Loading,
    Flying,
    Paused,
    Crashed,
}

fn main() {
    let options = capture::Options::from_args();
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(AssetPlugin {
                file_path: config::asset_dir().to_string_lossy().into_owned(),
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "THUNDERWAKE ACES — Flight Prototype".into(),
                    resolution: options.resolution.into(),
                    present_mode: if options.vsync {
                        PresentMode::AutoVsync
                    } else {
                        PresentMode::AutoNoVsync
                    },
                    mode: if options.windowed {
                        WindowMode::Windowed
                    } else {
                        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
                    },
                    ..default()
                }),
                ..default()
            }),
    )
    .add_plugins((
        FrameTimeDiagnosticsPlugin::default(),
        MaterialPlugin::<terrain::TerrainMaterial>::default(),
        MaterialPlugin::<terrain::TreeMaterial>::default(),
        MaterialPlugin::<environment::WaterMaterial>::default(),
        MaterialPlugin::<environment::PuffMaterial>::default(),
    ))
    .insert_resource(ClearColor(Color::BLACK))
    .insert_resource(GlobalAmbientLight::NONE)
    .insert_resource(Tuning::load())
    .init_resource::<input::Controls>()
    .init_resource::<Actions>()
    .init_resource::<camera::CameraMode>()
    .add_systems(
        Startup,
        (
            textures::create_noise,
            terrain::setup,
            (
                environment::setup,
                landmarks::setup,
                effects::setup,
                camera::setup,
                hud::setup,
            ),
        )
            .chain(),
    )
    .add_systems(
        PreUpdate,
        input::read_input.after(bevy::input::InputSystems),
    )
    .add_systems(
        Update,
        (
            game_flow,
            camera::toggle_mode.run_if(not(in_state(GameState::Loading))),
            landmarks::sail,
            flight::show,
            environment::animate,
            camera::follow,
            effects::explode,
            effects::animate_aircraft,
            effects::update_trails,
            effects::update_streaks,
            effects::update_explosions,
            hud::update,
        )
            .chain(),
    )
    .add_systems(
        PostUpdate,
        textures::mipmap_loaded_images.after(AssetEventSystems),
    );

    states(&mut app);
    flight::plugin(&mut app);
    loading::plugin(&mut app);
    capture::plugin(&mut app, options);
    app.run();
}

/// Pausing stops virtual time, and with it the simulation ticks.
fn states(app: &mut App) {
    app.init_state::<GameState>()
        .add_systems(
            OnEnter(GameState::Paused),
            |mut time: ResMut<Time<Virtual>>| time.pause(),
        )
        .add_systems(
            OnExit(GameState::Paused),
            |mut time: ResMut<Time<Virtual>>| time.unpause(),
        );
}

/// Pause, resume, restart and quit.
fn game_flow(
    mut commands: Commands,
    actions: Res<Actions>,
    state: Res<State<GameState>>,
    mut next: ResMut<NextState<GameState>>,
    mut tuning: ResMut<Tuning>,
    mut aircraft: Single<&mut FlightState>,
    mut exit: MessageWriter<AppExit>,
) {
    let state = *state.get();
    if actions.quit {
        exit.write(AppExit::Success);
    }
    // A crash in this frame decides what comes next. Pausing over it would crash a second time on
    // resume, restarting over it would show its explosion on the new flight.
    let crashing = matches!(*next, NextState::Pending(GameState::Crashed));
    if state == GameState::Loading || crashing {
        return;
    }
    if actions.pause {
        match state {
            GameState::Flying => next.set(GameState::Paused),
            GameState::Paused => next.set(GameState::Flying),
            GameState::Crashed | GameState::Loading => {}
        }
    }
    if actions.confirm && state == GameState::Paused {
        next.set(GameState::Flying);
    }
    let retry = state == GameState::Crashed && (actions.confirm || actions.pause);
    if actions.restart || retry {
        tuning.reload();
        **aircraft = FlightState::start(&tuning.flight);
        commands.run_system_cached(camera::reset);
        commands.run_system_cached(effects::reset);
        next.set(GameState::Flying);
    }
}

/// Small deterministic generator (SplitMix64) for scenery placement.
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// 0..1
    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, range: std::ops::Range<f32>) -> f32 {
        range.start + (range.end - range.start) * self.unit()
    }
}
