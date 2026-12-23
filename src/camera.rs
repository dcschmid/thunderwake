//! The 2.5D chase camera: a high, oblique view that follows heading changes calmly.

use bevy::{
    camera::{Exposure, Hdr, ScalingMode},
    core_pipeline::tonemapping::Tonemapping,
    light::AtmosphereEnvironmentMapLight,
    pbr::AtmosphereSettings,
    post_process::{
        bloom::Bloom,
        effect_stack::{ChromaticAberration, Vignette},
        motion_blur::MotionBlur,
    },
    prelude::*,
};

use crate::{
    GameState,
    config::Tuning,
    flight::{Shown, spring, wrap_angle},
    input::Actions,
    terrain::{self, Terrain},
};

#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum CameraMode {
    #[default]
    Perspective,
    Orthographic,
}

#[derive(Component, Default)]
pub struct Rig {
    yaw: f32,
    yaw_rate: f32,
    elevation: f32,
    elevation_velocity: f32,
    offset: Vec3,
    /// Smoothed 0..1 inputs that drive zoom.
    fast: f32,
    high: f32,
    /// Extra shake after an impact, fades out.
    pub trauma: f32,
    settled: bool,
}

/// How far a looping aircraft rises in the picture, share of the visible height. Stays below the
/// compass.
const LOOP_LIFT: f32 = 0.26;
/// Distance of the orthographic camera; only matters for clipping and levels of detail.
const ORTHOGRAPHIC_DISTANCE: f32 = 550.0;
/// Bevy's atmosphere derives its view rays from the near plane, so it must not sit at the camera.
const ORTHOGRAPHIC_NEAR: f32 = 120.0;

pub fn setup(mut commands: Commands, tuning: Res<Tuning>) {
    let mut camera = commands.spawn((
        Rig::default(),
        Camera3d::default(),
        Hdr,
        Transform::from_xyz(0.0, 500.0, 6000.0),
        Projection::Perspective(PerspectiveProjection {
            near: 1.0,
            far: 120_000.0,
            ..default()
        }),
        AtmosphereSettings {
            aerial_view_lut_max_distance: 40_000.0,
            ..default()
        },
        AtmosphereEnvironmentMapLight {
            size: UVec2::splat(64),
            // Valleys in the shade have to stay readable.
            intensity: 1.4,
            ..default()
        },
        Exposure { ev100: 12.5 },
        Tonemapping::AcesFitted,
        Bloom {
            intensity: 0.12,
            ..Bloom::NATURAL
        },
        match tuning.graphics.antialiasing {
            0 | 1 => Msaa::Off,
            2 | 3 => Msaa::Sample2,
            _ => Msaa::Sample4,
        },
        Vignette {
            intensity: 0.18,
            ..default()
        },
        ChromaticAberration {
            intensity: 0.0,
            ..default()
        },
    ));
    if tuning.graphics.motion_blur {
        camera.insert(MotionBlur {
            shutter_angle: 0.0,
            samples: 2,
        });
    }
}

pub fn toggle_mode(actions: Res<Actions>, mut mode: ResMut<CameraMode>) {
    if actions.camera {
        *mode = match *mode {
            CameraMode::Perspective => CameraMode::Orthographic,
            CameraMode::Orthographic => CameraMode::Perspective,
        };
    }
}

/// Snap behind the aircraft instead of sweeping across the map after a restart.
pub fn reset(mut rig: Single<&mut Rig>) {
    **rig = Rig::default();
}

pub fn follow(
    time: Res<Time>,
    tuning: Res<Tuning>,
    terrain: Res<Terrain>,
    mode: Res<CameraMode>,
    state: Res<State<GameState>>,
    aircraft: Single<&Shown>,
    camera: Single<(
        &mut Rig,
        &mut Transform,
        &mut Projection,
        Option<&mut MotionBlur>,
        &mut ChromaticAberration,
    )>,
) {
    let dt = time.delta_secs().min(0.1);
    let t = &tuning.camera;
    let (mut rig, mut transform, mut projection, mut blur, mut aberration) = camera.into_inner();
    let speed_fraction = aircraft.speed_fraction(&tuning.flight);
    let altitude_fraction = (aircraft.position.y / tuning.flight.ceiling).clamp(0.0, 1.0);

    let cut = !rig.settled;
    if cut {
        *rig = Rig {
            yaw: aircraft.heading,
            fast: speed_fraction,
            high: altitude_fraction,
            elevation: t.perspective.elevation.to_radians(),
            settled: true,
            ..default()
        };
    }
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();
    rig.fast += (speed_fraction - rig.fast) * ease(1.6);
    rig.high += (altitude_fraction - rig.high) * ease(1.2);
    rig.trauma *= 1.0 - ease(1.8);

    // Heading: proportional, rate limited, and the rate itself is smoothed.
    let limit = t.max_yaw_rate.to_radians();
    let wanted = (wrap_angle(aircraft.heading - rig.yaw) * t.yaw_response).clamp(-limit, limit);
    rig.yaw_rate += (wanted - rig.yaw_rate) * ease(5.0);
    rig.yaw = wrap_angle(rig.yaw + rig.yaw_rate * dt);
    let flying = *state.get() != GameState::Crashed;
    if !flying {
        // Slow orbit around the crash site.
        rig.yaw = wrap_angle(rig.yaw + (0.12 - rig.yaw_rate) * dt);
        rig.fast *= 1.0 - ease(0.8);
    }

    // How much world is visible decides zoom and how far the view may lead the aircraft.
    let (distance, fov, visible, base_elevation) = match *mode {
        CameraMode::Perspective => {
            let p = &t.perspective;
            let distance = p.distance + p.distance_fast * rig.fast + p.distance_high * rig.high;
            let fov = (p.fov + p.fov_fast * rig.fast * rig.fast).to_radians();
            (
                distance,
                fov,
                2.0 * distance * (fov * 0.5).tan(),
                p.elevation,
            )
        }
        CameraMode::Orthographic => {
            let o = &t.orthographic;
            let visible = o.height + o.height_fast * rig.fast + o.height_high * rig.high;
            (ORTHOGRAPHIC_DISTANCE, 0.0, visible, o.elevation)
        }
    };
    let (sin, cos) = aircraft.heading.sin_cos();
    let ahead = Vec3::new(sin, 0.0, -cos)
        * visible
        * t.look_ahead
        * (0.45 + 0.75 * rig.fast)
        * flying as i8 as f32;
    let offset_step = (ahead - rig.offset) * ease(2.2);
    rig.offset += offset_step;
    // The camera climbs less than a looping aircraft, so the loop is seen to rise and come back.
    let lift = Vec3::Y * visible * LOOP_LIFT * aircraft.loop_lift();
    let focus = aircraft.position + rig.offset - lift;

    // Looking slightly across the flight path shows the aircraft from its side.
    let view_yaw = rig.yaw + t.side_angle.to_radians();

    // Climbing opens the view towards the horizon, diving looks further down.
    let mut elevation = base_elevation.to_radians() - aircraft.climb * 0.22;
    if *mode == CameraMode::Perspective {
        elevation = elevation.max(line_of_sight_elevation(&terrain, focus, view_yaw, distance));
    }
    let Rig {
        elevation: current,
        elevation_velocity,
        ..
    } = &mut *rig;
    let response = if elevation > *current { 3.4 } else { 1.5 };
    spring(current, elevation_velocity, elevation, response, dt);

    let place = |rig: &Rig| {
        let rotation = Quat::from_rotation_y(-view_yaw) * Quat::from_rotation_x(-rig.elevation);
        (focus - rotation * Vec3::NEG_Z * distance, rotation)
    };
    let (mut position, mut rotation) = place(&rig);
    if *mode == CameraMode::Perspective {
        let floor = terrain.height(position.x, position.z).max(0.0) + 18.0;
        if position.y < floor {
            position.y = floor;
            rotation = Transform::from_translation(position)
                .looking_at(focus, Vec3::Y)
                .rotation;
        }
    }

    // Shake: afterburner, fast low passes and impacts. Two noise tracks, only a few pixels.
    let clearance = aircraft.position.y
        - terrain
            .height(aircraft.position.x, aircraft.position.z)
            .max(0.0);
    let low_pass = rig.fast * (1.0 - clearance / 160.0).clamp(0.0, 1.0);
    let strength = if flying {
        0.55 * aircraft.afterburner + 0.8 * low_pass
    } else {
        0.0
    } + 9.0 * rig.trauma;
    let clock = time.elapsed_secs();
    let shake =
        |seed: f32| terrain::noise(Vec2::new(clock * 11.0, seed)) * strength * t.shake * 0.0016;
    let roll = -aircraft.turn * t.turn_roll.to_radians() * flying as i8 as f32;
    rotation *= Quat::from_euler(EulerRot::XYZ, shake(3.0), shake(47.0), roll + shake(91.0));

    transform.translation = position;
    transform.rotation = rotation;

    match (*mode, &mut *projection) {
        (CameraMode::Perspective, Projection::Perspective(p)) => p.fov = fov,
        (CameraMode::Orthographic, Projection::Orthographic(o)) => {
            o.scaling_mode = ScalingMode::FixedVertical {
                viewport_height: visible,
            };
        }
        (CameraMode::Perspective, p) => {
            *p = Projection::Perspective(PerspectiveProjection {
                fov,
                near: 1.0,
                far: 120_000.0,
                ..default()
            });
        }
        (CameraMode::Orthographic, p) => {
            *p = Projection::Orthographic(OrthographicProjection {
                near: ORTHOGRAPHIC_NEAR,
                far: 9000.0,
                scaling_mode: ScalingMode::FixedVertical {
                    viewport_height: visible,
                },
                ..OrthographicProjection::default_3d()
            });
        }
    }

    // A cut is not motion.
    if let Some(blur) = &mut blur {
        blur.shutter_angle = if cut {
            0.0
        } else {
            0.06 + 0.20 * rig.fast * rig.fast
        };
    }
    aberration.intensity = 0.006 * rig.fast * aircraft.afterburner + 0.03 * rig.trauma;
}

/// Lowest view elevation at which no ridge stands between camera and aircraft.
fn line_of_sight_elevation(terrain: &Terrain, focus: Vec3, yaw: f32, distance: f32) -> f32 {
    let (sin, cos) = yaw.sin_cos();
    let back = Vec2::new(-sin, cos);
    (1..=8)
        .map(|i| {
            let run = distance * 1.05 * i as f32 / 8.0;
            let p = focus.xz() + back * run;
            let ridge = terrain.height(p.x, p.y).max(0.0) + 14.0;
            ((ridge - focus.y) / run).atan()
        })
        .fold(f32::MIN, f32::max)
        .min(1.25)
}
