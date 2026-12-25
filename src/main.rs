//! THUNDERWAKE - Phase 1 flight prototype.

mod aircraft;
mod alert;
mod camera;
mod cannon;
mod capture;
mod clouds;
mod combat;
mod config;
mod damage;
mod decoy;
mod effects;
mod encounter;
mod ending;
mod enemy;
mod environment;
mod flight;
mod handling;
mod hud;
mod input;
mod landmarks;
mod loading;
mod missile;
mod profile;
mod scenery;
mod sound;
mod stores;
mod target;
mod terrain;
#[cfg(test)]
mod tests;
mod textures;
mod wear;

use bevy::{
    asset::AssetEventSystems,
    diagnostic::FrameTimeDiagnosticsPlugin,
    prelude::*,
    state::state::StateTransition,
    window::{PresentMode, WindowFocused, WindowMode},
};

use aircraft::ModelProblem;
use config::Tuning;
use encounter::{Encounter, Stage};
use flight::{FlightState, Player};
use input::Actions;

#[derive(States, Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum GameState {
    #[default]
    Loading,
    Flying,
    Paused,
    /// The three ways a flight ends, and nothing else says that it is over. Only a restart leads out of them.
    Crashed,
    /// The pilot has left the aircraft, see `ending::eject`.
    Ejected,
    /// The damaged aircraft is back at the airfield, see `ending::recover`.
    Recovered,
}

impl GameState {
    pub fn over(self) -> bool {
        matches!(self, Self::Crashed | Self::Ejected | Self::Recovered)
    }
}

/// Cargo allows three numbers only, so a fourth one stands behind a plus there: 0.0.4+5 is 0.0.4.5.
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").replace('+', ".")
}

fn main() {
    let options = capture::Options::from_args();
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(sound::log())
            .set(AssetPlugin {
                file_path: config::asset_dir().to_string_lossy().into_owned(),
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: format!("THUNDERWAKE v{} — Flight Prototype", version()),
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
        MaterialPlugin::<clouds::VeilMaterial>::default(),
    ))
    .insert_resource(ClearColor(Color::BLACK))
    .insert_resource(GlobalAmbientLight::NONE)
    .insert_resource(options.aircraft)
    .insert_resource(Tuning::load(options.aircraft))
    .init_resource::<ModelProblem>()
    .init_resource::<input::Controls>()
    .init_resource::<Actions>()
    .init_resource::<camera::CameraMode>()
    .add_systems(
        Startup,
        (
            textures::create_noise,
            clouds::plan,
            terrain::setup,
            (
                environment::setup,
                clouds::setup,
                landmarks::setup,
                (aircraft::setup, effects::setup).chain(),
                wear::setup,
                camera::setup,
                hud::setup,
                sound::setup,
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
            camera::toggle_mode.run_if(not(in_state(GameState::Loading))),
            (landmarks::sail, ending::light_gates),
            flight::show,
            environment::light,
            (camera::follow, clouds::drift).chain(),
            effects::explode,
            aircraft::replace_broken_model,
            aircraft::animate,
            (stores::hang, wear::show, wear::smoke, wear::shed).chain(),
            effects::animate,
            effects::draw_missiles,
            effects::draw_decoys,
            effects::update_trails,
            effects::update_streaks,
            effects::draw_shots,
            effects::draw_aim_lights,
            effects::flash,
            effects::update_explosions,
            (
                alert::update,
                hud::fit_window,
                hud::update,
                hud::show_lines,
                hud::mark_target,
                hud::count_missiles,
                hud::count_flares,
                hud::warn_of_attack,
                hud::show_health,
                hud::show_encounter,
            )
                .chain(),
            (sound::update, sound::play).chain(),
        )
            .chain()
            .after(change_state),
    )
    .add_systems(
        PostUpdate,
        textures::mipmap_loaded_images.after(AssetEventSystems),
    );

    states(&mut app);
    flight::plugin(&mut app);
    combat::plugin(&mut app);
    loading::plugin(&mut app);
    if let Some(profile) = options.encounter {
        encounter::plugin(&mut app, profile);
    }
    capture::plugin(&mut app, options);
    app.run();
}

/// Pausing stops virtual time, and with it the simulation ticks.
fn states(app: &mut App) {
    ending::plugin(app);
    app.init_state::<GameState>()
        .init_resource::<input::Carried>()
        .add_message::<WindowFocused>()
        .add_systems(Update, (game_flow, ending::eject, change_state).chain())
        .add_systems(
            OnEnter(GameState::Paused),
            |mut time: ResMut<Time<Virtual>>| time.pause(),
        )
        .add_systems(
            OnExit(GameState::Paused),
            |mut time: ResMut<Time<Virtual>>| time.unpause(),
        );
}

/// Applies a new state in the frame that asked for it, not one frame later. Everything drawn after
/// this agrees with it, and a pause holds exactly the picture on screen.
fn change_state(world: &mut World) {
    world.run_schedule(StateTransition);
}

/// Pause, resume, restart and quit.
fn game_flow(
    mut commands: Commands,
    mut actions: ResMut<Actions>,
    state: Res<State<GameState>>,
    mut next: ResMut<NextState<GameState>>,
    mut tuning: ResMut<Tuning>,
    mut carried: ResMut<input::Carried>,
    encounter: Option<Res<Encounter>>,
    mut aircraft: Single<&mut FlightState, With<Player>>,
    mut focus: MessageReader<WindowFocused>,
    // Whoever leaves the window behind the title finds the game paused.
    mut away: Local<bool>,
    mut exit: MessageWriter<AppExit>,
) {
    let state = *state.get();
    let mut left_window = false;
    for change in focus.read() {
        left_window |= !change.focused;
        *away = !change.focused;
    }
    if actions.quit {
        exit.write(AppExit::Success);
    }
    // The end of the flight in this frame decides what comes next. Pausing over it would crash a second time
    // on resume, restarting over it would show its explosion on the new flight.
    let ending = matches!(*next, NextState::Pending(next) if next.over());
    if state == GameState::Loading || ending {
        return;
    }
    left_window |= std::mem::take(&mut *away);
    if state == GameState::Flying && (actions.pause || left_window) {
        next.set(GameState::Paused);
    }
    if state == GameState::Paused && (actions.pause || actions.confirm) {
        aircraft.ignore_held_roll();
        next.set(GameState::Flying);
    }
    let won = encounter.is_some_and(|encounter| encounter.stage() == Stage::Won);
    let retry = match state {
        _ if state.over() => actions.confirm || actions.pause,
        // The flight goes on after a victory, and so does the pause.
        GameState::Flying => won && actions.confirm,
        _ => false,
    };
    if actions.restart || retry {
        tuning.reload();
        **aircraft = FlightState::start(&tuning.flight);
        carried.restart();
        // Pressed together with the restart, they would count for the new flight.
        actions.flares = false;
        actions.next_weapon = false;
        commands.run_system_cached(camera::reset);
        commands.run_system_cached(effects::reset);
        commands.run_system_cached(combat::reset);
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
