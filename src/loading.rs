//! Title screen shown while assets load and shaders compile. Bevy compiles pipelines on first use
//! and skips the affected objects meanwhile; rendering both camera variants and the afterburner
//! behind the title avoids missing terrain when the player first switches the camera.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use bevy::{
    prelude::*,
    render::{Render, RenderApp, render_resource::PipelineCache},
};

use crate::{
    GameState,
    camera::{self, CameraMode},
    config::Tuning,
    flight::FlightState,
};

/// Views that together show everything with a pipeline of its own: land, water, trees, buildings.
/// The orthographic view shows far less ground, so it needs more stops.
const VIEWS: [(CameraMode, Vec3); 5] = [
    (CameraMode::Perspective, Vec3::new(1300.0, 320.0, 900.0)),
    (CameraMode::Orthographic, Vec3::new(3300.0, 260.0, -100.0)),
    (CameraMode::Orthographic, Vec3::new(1500.0, 200.0, -1150.0)),
    (CameraMode::Orthographic, Vec3::new(-2300.0, 420.0, -3800.0)),
    (CameraMode::Orthographic, Vec3::new(-1500.0, 135.0, 4150.0)),
];
/// Frames without a waiting pipeline before a view counts as ready.
const QUIET_FRAMES: u32 = 12;
/// Never hold the player back longer than this, even if an asset fails to load.
const PATIENCE: f32 = 25.0;

#[derive(Resource, Clone, Default)]
struct WaitingPipelines(Arc<AtomicUsize>);

#[derive(Component)]
struct Title;

pub fn plugin(app: &mut App) {
    let waiting = WaitingPipelines::default();
    app.insert_resource(waiting.clone())
        .add_systems(Startup, show_title)
        .add_systems(
            Update,
            warm_up
                .run_if(in_state(GameState::Loading))
                .before(camera::follow),
        )
        .add_systems(OnExit(GameState::Loading), hide_title);
    app.sub_app_mut(RenderApp)
        .insert_resource(waiting)
        .add_systems(
            Render,
            |cache: Res<PipelineCache>, waiting: Res<WaitingPipelines>| {
                waiting
                    .0
                    .store(cache.waiting_pipelines().count(), Ordering::Relaxed);
            },
        );
}

fn show_title(mut commands: Commands, assets: Res<AssetServer>) {
    let text = |content: &str, font: &'static str, size: f32, alpha: f32| {
        (
            Text::new(content),
            TextFont {
                font: assets.load(font).into(),
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(Color::srgba(0.86, 0.96, 0.90, alpha)),
        )
    };
    commands
        .spawn((
            Title,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(16),
                ..default()
            },
            BackgroundColor(Color::srgb(0.012, 0.028, 0.040)),
            GlobalZIndex(20),
        ))
        .with_children(|screen| {
            screen.spawn(text(
                "THUNDERWAKE ACES",
                "fonts/B612Mono-Bold.ttf",
                64.0,
                1.0,
            ));
            screen.spawn(text(
                "preparing flight",
                "fonts/B612Mono-Regular.ttf",
                17.0,
                0.6,
            ));
        });
}

fn warm_up(
    time: Res<Time<Real>>,
    waiting: Res<WaitingPipelines>,
    tuning: Res<Tuning>,
    mut quiet: Local<u32>,
    mut view: Local<usize>,
    mut mode: ResMut<CameraMode>,
    mut aircraft: Single<(&mut FlightState, &mut Transform)>,
    scenes: Query<(), (With<WorldAssetRoot>, Without<Children>)>,
    mut next: ResMut<NextState<GameState>>,
) {
    let (view_mode, position) = VIEWS[*view];
    *mode = view_mode;
    let (state, transform) = &mut *aircraft;
    **state = FlightState::at(position, 0.0, 330.0, &tuning.flight);
    state.afterburner = 1.0;
    state.load = 1.0;
    transform.translation = state.position;
    transform.rotation = state.rotation();

    let busy = waiting.0.load(Ordering::Relaxed) > 0 || !scenes.is_empty();
    *quiet = if busy { 0 } else { *quiet + 1 };
    if *quiet > QUIET_FRAMES || time.elapsed_secs() > PATIENCE {
        *quiet = 0;
        *view += 1;
        if *view == VIEWS.len() {
            *view = 0;
            *mode = CameraMode::Perspective;
            next.set(GameState::Flying);
        }
    }
}

fn hide_title(
    mut commands: Commands,
    title: Single<Entity, With<Title>>,
    tuning: Res<Tuning>,
    mut aircraft: Single<&mut FlightState>,
    time: Res<Time<Real>>,
) {
    **aircraft = FlightState::start(&tuning.flight);
    commands.run_system_cached(camera::reset);
    commands.run_system_cached(crate::effects::reset);
    commands.entity(*title).despawn();
    info!("ready to fly after {:.1} s", time.elapsed_secs());
}
