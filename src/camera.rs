//! The flight camera: close behind the aircraft, or an orthographic overview from above. Both follow
//! heading changes calmly.

use bevy::{
    camera::{Exposure, Hdr, ScalingMode},
    core_pipeline::tonemapping::Tonemapping,
    light::AtmosphereEnvironmentMapLight,
    pbr::{AtmosphereSettings, DistanceFog},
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
    flight::{Player, Shown, spring, wrap_angle},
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

/// How far a looping aircraft rises in the picture, share of the visible height. The climb before it lifts
/// the aircraft as well. Together it stays below the compass, also with its nose straight up.
const LOOP_LIFT: f32 = 0.27;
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
            // As far as the sea reaches, or it gets dark again behind this.
            aerial_view_lut_max_distance: 75_000.0,
            ..default()
        },
        // The values of these come from `environment::light`.
        AtmosphereEnvironmentMapLight {
            size: UVec2::splat(64),
            ..default()
        },
        Exposure::default(),
        DistanceFog::default(),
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
    aircraft: Single<&Shown, With<Player>>,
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
    // Time stands still in a pause, so the view cannot swing over to the other camera by itself.
    let switched_in_pause = mode.is_changed() && dt == 0.0;
    if cut {
        *rig = Rig {
            yaw: aircraft.heading,
            fast: speed_fraction,
            high: altitude_fraction,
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
    rig.yaw_rate += (wanted - rig.yaw_rate) * ease(8.0);
    rig.yaw = wrap_angle(rig.yaw + rig.yaw_rate * dt);
    let flying = *state.get() != GameState::Crashed;
    if !flying {
        // Slow orbit around the crash site.
        rig.yaw = wrap_angle(rig.yaw + (0.12 - rig.yaw_rate) * dt);
    }

    // Zoom, how far the view leads the aircraft, and how much world is visible around it.
    let (distance, fov, visible, lead, base_elevation, climb_share) = match *mode {
        CameraMode::Perspective => {
            let p = &t.perspective;
            // Aircraft of different size fill a similar part of the picture.
            let size = tuning.flight.view_distance;
            let behind =
                size * (p.distance + p.distance_fast * rig.fast + p.distance_high * rig.high);
            let look_ahead = size * p.look_ahead;
            let fov = (p.fov + p.fov_fast * rig.fast * rig.fast).to_radians();
            (
                behind + look_ahead,
                fov,
                2.0 * behind * (fov * 0.5).tan(),
                look_ahead,
                p.elevation,
                p.climb_share,
            )
        }
        CameraMode::Orthographic => {
            let o = &t.orthographic;
            let visible = o.height + o.height_fast * rig.fast + o.height_high * rig.high;
            (
                ORTHOGRAPHIC_DISTANCE,
                0.0,
                visible,
                visible * o.look_ahead * (0.45 + 0.75 * rig.fast),
                o.elevation,
                o.climb_share,
            )
        }
    };
    let (sin, cos) = aircraft.heading.sin_cos();
    let ahead = Vec3::new(sin, 0.0, -cos) * lead * flying as i8 as f32;
    if cut || switched_in_pause {
        rig.offset = ahead;
    }
    let offset_step = (ahead - rig.offset) * ease(2.2);
    rig.offset += offset_step;
    // The camera climbs less than a looping aircraft, so the loop is seen to rise and come back.
    let lift = Vec3::Y * visible * LOOP_LIFT * aircraft.loop_lift();
    let focus = aircraft.position + rig.offset - lift;

    // Looking slightly across the flight path shows the aircraft from its side.
    let view_yaw = rig.yaw + t.side_angle.to_radians();

    // Climbing opens the view towards the horizon, diving looks further down.
    let mut elevation = base_elevation.to_radians() - aircraft.climb * climb_share;
    if *mode == CameraMode::Perspective {
        elevation = elevation.max(line_of_sight_elevation(&terrain, focus, view_yaw, distance));
    }
    if cut || switched_in_pause {
        rig.elevation = elevation;
        rig.elevation_velocity = 0.0;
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
        blur.shutter_angle = if cut || mode.is_changed() {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{aircraft::Aircraft, flight::FlightState, input::Controls};
    use bevy::ecs::system::RunSystemOnce;
    use std::time::Duration;

    const FRAME: f32 = 1.0 / 60.0;

    /// An aircraft over flat ground and the camera that follows it.
    struct Scene {
        world: World,
        aircraft: FlightState,
    }

    impl Scene {
        fn new(speed: f32, altitude: f32) -> Self {
            Self::with(Aircraft::default(), speed, altitude)
        }

        fn with(aircraft: Aircraft, speed: f32, altitude: f32) -> Self {
            let tuning = Tuning::built_in(aircraft);
            let aircraft = FlightState::at(Vec3::Y * altitude, 0.6, speed, &tuning.flight);
            let mut world = World::new();
            world.insert_resource(tuning);
            world.insert_resource(Time::<()>::default());
            world.insert_resource(Terrain::flat(0.0));
            world.insert_resource(CameraMode::Perspective);
            world.insert_resource(State::new(GameState::Flying));
            world.spawn((Player, Shown::new(&aircraft)));
            world.spawn((
                Rig::default(),
                Transform::default(),
                Projection::Perspective(default()),
                ChromaticAberration::default(),
            ));
            let mut scene = Self { world, aircraft };
            scene.look();
            scene
        }

        fn look(&mut self) {
            let shown = Shown::new(&self.aircraft);
            *self
                .world
                .query::<&mut Shown>()
                .single_mut(&mut self.world)
                .unwrap() = shown;
            self.world
                .resource_mut::<Time>()
                .advance_by(Duration::from_secs_f32(FRAME));
            self.world.run_system_once(follow).unwrap();
        }

        fn fly(&mut self, seconds: f32, input: Controls) -> Vec<Vec2> {
            let flight = self.world.resource::<Tuning>().flight.clone();
            (0..(seconds / FRAME) as u32)
                .map(|_| {
                    for _ in 0..2 {
                        self.aircraft
                            .step_by_hand(input, &flight, FRAME * 0.5, |_, _| false);
                    }
                    self.look();
                    self.on_screen()
                })
                .collect()
        }

        /// The aircraft in the picture: x right, y up, the upper edge at 1. Its distance is checked.
        fn on_screen(&mut self) -> Vec2 {
            let (camera, projection) = self
                .world
                .query::<(&Transform, &Projection)>()
                .single(&self.world)
                .unwrap();
            let Projection::Perspective(lens) = projection else {
                panic!("perspective view expected");
            };
            let seen = camera.rotation.inverse() * (self.aircraft.position - camera.translation);
            assert!(
                (22.0..110.0).contains(&-seen.z),
                "aircraft {} m in front of the camera",
                -seen.z
            );
            seen.xy() / -seen.z / (lens.fov * 0.5).tan()
        }
    }

    /// The narrowest supported picture is 5:4.
    fn assert_framed(path: &[Vec2], what: &str) {
        for p in path {
            assert!(p.x.abs() < 0.8 && p.y > -0.8 && p.y < 0.7, "{what}: {p}");
        }
    }

    #[test]
    fn aircraft_stays_in_the_picture() {
        let full = |turn, climb| Controls {
            turn,
            climb,
            ..default()
        };
        let flights = Aircraft::ALL.into_iter().flat_map(|aircraft| {
            let t = Tuning::built_in(aircraft).flight;
            [t.min_speed, t.start_speed, t.max_speed, t.afterburner_speed]
                .map(|speed| (aircraft, speed, speed > t.max_speed))
        });
        for (aircraft, speed, afterburner) in flights {
            for (name, input) in [
                ("level", full(0.0, 0.0)),
                ("turn", full(1.0, 0.0)),
                ("climbing turn", full(-1.0, 1.0)),
                ("dive", full(0.0, -1.0)),
                ("climb, or a loop", full(0.0, 1.0)),
                (
                    "roll",
                    Controls {
                        roll: true,
                        ..full(1.0, 0.0)
                    },
                ),
            ] {
                let mut scene = Scene::with(aircraft, speed, 1500.0);
                let input = Controls {
                    afterburner,
                    ..input
                };
                // The roll button counts once it has been released after the start.
                scene.fly(
                    1.0,
                    Controls {
                        afterburner,
                        ..default()
                    },
                );
                let there = scene.fly(3.0, input);
                let looping = input.climb > 0.0 && input.turn == 0.0;
                let fast = scene.aircraft.speed > 250.0;
                assert_eq!(
                    scene.aircraft.looping(),
                    looping && fast,
                    "{name} at {speed}"
                );
                let highest = there.iter().map(|p| p.y).fold(f32::MIN, f32::max);
                assert!(highest < 0.58, "the nose is in the compass: {highest}");
                let on = scene.fly(2.0, input);
                assert_framed(&on, &format!("{aircraft:?}: {name} goes on at {speed} m/s"));
                let back = scene.fly(
                    1.5,
                    Controls {
                        turn: -input.turn,
                        climb: -input.climb,
                        roll: false,
                        ..input
                    },
                );
                assert_framed(&there, &format!("{aircraft:?}: {name} at {speed} m/s"));
                assert_framed(
                    &back,
                    &format!("{aircraft:?}: reversed {name} at {speed} m/s"),
                );
            }
        }
    }

    #[test]
    fn view_moves_without_jumps() {
        let mut scene = Scene::new(285.0, 1500.0);
        let mut last = scene.on_screen();
        let mut looped = false;
        for (turn, climb, roll) in [
            (1.0, 0.0, false),
            (-1.0, 0.0, false),
            (0.0, 1.0, false),
            (0.0, -1.0, false),
            (1.0, 0.0, true),
            (0.0, 1.0, false),
            (0.0, 1.0, false),
            (0.0, 0.0, false),
            (0.0, 0.0, false),
        ] {
            for p in scene.fly(
                2.0,
                Controls {
                    turn,
                    climb,
                    roll,
                    afterburner: true,
                    ..default()
                },
            ) {
                assert!(p.distance(last) < 0.05, "{last} to {p} in one frame");
                last = p;
            }
            looped |= scene.aircraft.looping();
        }
        assert!(looped);
    }

    #[test]
    fn restart_begins_with_the_settled_view() {
        let mut scene = Scene::new(190.0, 1500.0);
        let first = scene.on_screen();
        scene.fly(3.0, Controls::default());
        assert!(first.distance(scene.on_screen()) < 0.03);

        scene.fly(
            3.0,
            Controls {
                turn: 1.0,
                climb: 1.0,
                ..default()
            },
        );
        let tuning = scene.world.resource::<Tuning>().flight.clone();
        scene.aircraft = FlightState::at(Vec3::new(4000.0, 1500.0, -900.0), 0.6, 190.0, &tuning);
        scene.world.run_system_once(reset).unwrap();
        scene.look();
        assert!(first.distance(scene.on_screen()) < 0.001);
    }
}
