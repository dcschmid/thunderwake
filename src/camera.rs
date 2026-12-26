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
    /// How much further back the overview begins than usual, see `overview_retreat`.
    retreat: f32,
    /// Smoothed 0..1 inputs that drive zoom.
    fast: f32,
    high: f32,
    /// Extra shake after an impact, fades out.
    pub trauma: f32,
    /// What was shown last. None before the first picture of a flight.
    view: Option<CameraMode>,
}

/// How far a looping aircraft rises in the picture, share of the visible height. The climb before it lifts
/// the aircraft as well. Together it stays below the compass, also with its nose straight up.
const LOOP_LIFT: f32 = 0.27;
/// Distance of the orthographic camera; only matters for clipping and levels of detail.
const ORTHOGRAPHIC_DISTANCE: f32 = 550.0;
/// Bevy's atmosphere derives its view rays from the near plane, so it must not sit at the camera.
const ORTHOGRAPHIC_NEAR: f32 = 120.0;
/// How far behind the aircraft a mountain can still stand in the way of the overview.
const ORTHOGRAPHIC_REACH: f32 = 2000.0;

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

    let cut = rig.view.is_none();
    // The other view is there at once, also in a pause. Swinging over to it would show the aircraft behind the
    // instruments first, or a mountain from inside.
    let new_view = rig.view != Some(*mode);
    if cut {
        *rig = Rig {
            yaw: aircraft.heading,
            fast: speed_fraction,
            high: altitude_fraction,
            ..default()
        };
    }
    rig.view = Some(*mode);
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
    if new_view {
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
    // No ridge may stand in front of the aircraft. The overview looks at it from much further away.
    let sight = match *mode {
        CameraMode::Perspective => {
            line_of_sight_elevation(&terrain, focus, view_yaw, distance * 1.05, 8, 0.0).min(1.25)
        }
        CameraMode::Orthographic => {
            let from = aircraft.position;
            line_of_sight_elevation(&terrain, from, view_yaw, ORTHOGRAPHIC_REACH, 40, 0.08)
                .min(1.45)
        }
    };
    let ridge = *mode == CameraMode::Orthographic && sight > elevation;
    elevation = elevation.max(sight);
    if new_view {
        rig.elevation = elevation;
        rig.elevation_velocity = 0.0;
    }
    let Rig {
        elevation: current,
        elevation_velocity,
        ..
    } = &mut *rig;
    let response = match elevation > *current {
        // It rises quickly behind an aircraft that has just flown over it.
        true if ridge => 7.0,
        true => 3.4,
        false => 1.5,
    };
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

    // Parallel rays: further back along them the picture stays the same, only what stood in front of it is there too.
    let retreat = match *mode {
        CameraMode::Perspective => 0.0,
        CameraMode::Orthographic => overview_retreat(&terrain, position, rotation, visible),
    };
    rig.retreat = if new_view {
        retreat
    } else {
        // At once where a mountain begins, or it is cut open. Back again in peace.
        retreat.max(rig.retreat - rig.retreat * ease(0.8))
    };

    transform.translation = position + rotation * Vec3::Z * rig.retreat;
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
        blur.shutter_angle = if new_view {
            0.0
        } else {
            0.06 + 0.20 * rig.fast * rig.fast
        };
    }
    aberration.intensity = 0.006 * rig.fast * aircraft.afterburner + 0.03 * rig.trauma;
}

/// Lowest view elevation at which no ridge stands between camera and aircraft, looked for in so many steps. `early` is
/// how much higher than it is a ridge counts for each metre of distance, so that the view begins to rise in time.
fn line_of_sight_elevation(
    terrain: &Terrain,
    from: Vec3,
    yaw: f32,
    reach: f32,
    steps: u32,
    early: f32,
) -> f32 {
    let (sin, cos) = yaw.sin_cos();
    let back = Vec2::new(-sin, cos);
    (1..=steps)
        .map(|i| {
            let run = reach * i as f32 / steps as f32;
            let p = from.xz() + back * run;
            let ridge = terrain.height(p.x, p.y).max(0.0) + 14.0 + run * early;
            ((ridge - from.y) / run).atan()
        })
        .fold(f32::MIN, f32::max)
}

/// How far the overview has to go back so that no land stands in its front plane, which would cut it open and show the
/// sky inside of the mountain.
fn overview_retreat(terrain: &Terrain, camera: Vec3, rotation: Quat, visible: f32) -> f32 {
    const STEP: f32 = 50.0;
    // As wide as an ultra-wide picture. Narrow ridges between two points are caught by the margins.
    let half = Vec2::new(visible * 1.2, visible * 0.5) + 40.0;
    let columns = (half.x / STEP).ceil() as i32;
    let side = (rotation * Vec3::X).xz().normalize_or_zero() * STEP;
    let back = (rotation * Vec3::Z).xz().normalize_or_zero() * STEP;
    let into_view = rotation.inverse();
    let mut retreat = 0.0f32;
    // Up to where the highest mountain is below the picture of an aircraft above the sea.
    for row in -8..=36 {
        for column in -columns..=columns {
            let p = camera.xz() + side * column as f32 + back * row as f32;
            let ground = Vec3::new(p.x, terrain.height(p.x, p.y), p.y);
            let seen = into_view * (ground - camera);
            if seen.xy().abs().cmple(half).all() {
                retreat = retreat.max(seen.z + ORTHOGRAPHIC_NEAR + 60.0);
            }
        }
    }
    retreat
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
                    match *self.world.resource::<CameraMode>() {
                        CameraMode::Perspective => self.on_screen(),
                        CameraMode::Orthographic => Vec2::ZERO,
                    }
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

    type Solids = Vec<(GlobalTransform, crate::landmarks::Obstacle)>;

    /// What is wrong with one picture.
    struct View {
        /// Land or a building between camera and aircraft.
        hidden: bool,
        behind_building: bool,
        /// Land in the front plane of the camera, which cuts it open.
        cut_open: bool,
        in_building: bool,
        /// The aircraft behind the panel at the lower edge, or outside of the picture.
        too_low: bool,
    }

    impl Scene {
        /// Over the real land, with everything solid that stands on it.
        fn over_land(aircraft: Aircraft, mode: CameraMode) -> (Self, Solids) {
            let mut scene = Self::with(aircraft, 200.0, 500.0);
            let terrain = Terrain::generate();
            let solids = crate::landmarks::solids(&terrain)
                .into_iter()
                .map(|(place, solid)| (GlobalTransform::from(place), solid))
                .collect();
            scene.world.insert_resource(terrain);
            scene.world.insert_resource(mode);
            (scene, solids)
        }

        fn begin_at(&mut self, place: Vec3, heading: f32, speed: f32) {
            let tuning = self.world.resource::<Tuning>().flight.clone();
            self.aircraft = FlightState::at(place, heading, speed, &tuning);
            self.world.run_system_once(reset).unwrap();
        }

        fn land(&self, p: Vec3) -> f32 {
            self.world.resource::<Terrain>().height(p.x, p.z).max(0.0)
        }

        fn judge(&mut self, solids: &Solids) -> View {
            let p = self.aircraft.position;
            let mut camera = self.world.query::<(&Transform, &Projection)>();
            let (camera, lens) = camera.single(&self.world).unwrap();
            let terrain = self.world.resource::<Terrain>();
            let in_land = |p: Vec3| terrain.height(p.x, p.z) > p.y;
            let seen = camera.rotation.inverse() * (p - camera.translation);
            // The front plane, half its height, where the aircraft is in the picture, and where its line of sight begins.
            let (near, half, low, from) = match lens {
                Projection::Perspective(lens) => {
                    let half = (lens.fov * 0.5).tan();
                    (1.0, half, seen.y / -seen.z / half, camera.translation)
                }
                Projection::Orthographic(lens) => {
                    let ScalingMode::FixedVertical { viewport_height } = lens.scaling_mode else {
                        panic!("fixed height expected");
                    };
                    let half = viewport_height * 0.5;
                    let from = p + camera.back() * (-seen.z - ORTHOGRAPHIC_NEAR);
                    (ORTHOGRAPHIC_NEAR, half, seen.y / half, from)
                }
                _ => panic!("another view"),
            };
            let steps = (from.distance(p) / 4.0) as u32;
            let mut way =
                (0..steps.saturating_sub(1)).map(|i| from.lerp(p, i as f32 / steps as f32));
            let within = |p: Vec3| solids.iter().any(|(at, solid)| solid.contains(at, p));
            let behind_building = way.clone().any(within);
            View {
                hidden: behind_building || way.any(in_land),
                behind_building,
                cut_open: (0..63).any(|i| {
                    let x = (i % 9) as f32 / 4.0 - 1.0;
                    let y = (i / 9) as f32 / 3.0 - 1.0;
                    let point = Vec3::new(x * half * 16.0 / 9.0, y * half, -near);
                    in_land(camera.transform_point(point))
                }),
                in_building: near == 1.0 && within(camera.translation),
                too_low: low < -0.6,
            }
        }
    }

    /// Beside steep walls the overview was cut open and showed the sky inside of mountains, or the aircraft was behind them.
    #[test]
    fn mountains_neither_hide_the_aircraft_nor_are_cut_open_in_the_overview() {
        let (mut scene, solids) = Scene::over_land(Aircraft::F14, CameraMode::Orthographic);
        for (x, y, z, heading) in [
            (-3792.0, 674.0, -3778.0, 174.0),
            (-3781.0, 681.0, -3712.0, 165.0),
            (2300.0, 822.0, -9728.0, 163.0),
            (2831.0, 723.0, -5622.0, 299.0),
            (-4545.0, 748.0, -3805.0, 240.0),
            (-875.0, 433.0, -8985.0, 206.0),
        ] {
            let place = Vec3::new(x, y, z);
            scene.begin_at(place, f32::to_radians(heading), 110.0);
            for frame in 0..30 {
                scene.fly(FRAME * 1.5, Controls::default());
                let view = scene.judge(&solids);
                assert!(!view.hidden, "hidden at {place}, picture {frame}");
                assert!(!view.cut_open, "cut open at {place}, picture {frame}");
            }
        }
    }

    /// Where no mountain is near the overview is as it always was.
    #[test]
    fn the_overview_only_goes_back_for_mountains() {
        let (mut scene, _) = Scene::over_land(Aircraft::F14, CameraMode::Orthographic);
        for place in [
            Vec3::new(-1385.0, 135.0, 5700.0),
            Vec3::new(1500.0, 200.0, -700.0),
            Vec3::new(0.0, 2600.0, -6000.0),
        ] {
            scene.begin_at(place, 0.3, 190.0);
            scene.fly(0.5, Controls::default());
            let mut rig = scene.world.query::<&Rig>();
            let rig = rig.single(&scene.world).unwrap();
            assert_eq!(rig.retreat, 0.0, "{place}");
            assert!((rig.elevation.to_degrees() - 46.0).abs() < 0.01, "{place}");
        }
    }

    /// Faults of many pictures, in frames.
    #[derive(Default)]
    struct Faults {
        frames: u32,
        hidden: u32,
        /// The longest time without a break.
        longest: u32,
        behind_building: u32,
        cut_open: u32,
        in_building: u32,
        too_low: u32,
    }

    /// Restless flights over the whole world, many of them low and towards buildings, by somebody who pulls up in time.
    /// `switching`: how often the view changes, in seconds.
    fn restless(
        aircraft: Aircraft,
        mode: CameraMode,
        switching: Option<f32>,
        flights: u64,
    ) -> Faults {
        let tuning = Tuning::built_in(aircraft).flight;
        let (mut scene, solids) = Scene::over_land(aircraft, mode);
        let mut faults = Faults::default();
        for seed in 0..flights {
            let mut random = crate::Random::new(seed);
            let heading = random.range(0.0..std::f32::consts::TAU);
            let mut place = if seed % 3 == 0 {
                // Towards something that was built.
                let (at, solid) = &solids[(random.unit() * solids.len() as f32) as usize];
                let way = Vec3::new(heading.sin(), 0.0, -heading.cos());
                at.transform_point(solid.centre) - way * 700.0
            } else {
                Vec3::new(random.range(-9e3..9e3), 0.0, random.range(-9e3..9e3))
            };
            place.y = scene.land(place) + random.range(35.0..350.0);
            let speed = random.range(tuning.min_speed..tuning.afterburner_speed);
            scene.begin_at(place, heading, speed);
            let (mut input, mut until, mut hidden) = (Controls::default(), 0.0, 0);
            let mut next_switch = switching;
            for frame in 0..(15.0 / FRAME) as u32 {
                let now = frame as f32 * FRAME;
                if now >= until {
                    until = now + random.range(0.4..2.5);
                    let mut stick = || (random.range(-1.6..1.6)).clamp(-1.0, 1.0);
                    input = Controls {
                        turn: stick(),
                        climb: stick() * 0.6,
                        throttle: stick(),
                        ..default()
                    };
                    input.afterburner = random.unit() < 0.3;
                }
                let (p, v) = (scene.aircraft.position, scene.aircraft.velocity());
                let danger = (1..=8).any(|i| {
                    let ahead = p + v * (i as f32 * 0.4);
                    scene.land(ahead) + 25.0 > ahead.y
                });
                let input = Controls {
                    climb: if danger { 1.0 } else { input.climb },
                    ..input
                };
                if next_switch.is_some_and(|at| now >= at) {
                    next_switch = switching.map(|every| now + every);
                    let mut mode = scene.world.resource_mut::<CameraMode>();
                    *mode = match *mode {
                        CameraMode::Perspective => CameraMode::Orthographic,
                        CameraMode::Orthographic => CameraMode::Perspective,
                    };
                }
                for _ in 0..2 {
                    let step = FRAME * 0.5;
                    scene
                        .aircraft
                        .step_by_hand(input, &tuning, step, |_, _| false);
                }
                scene.look();
                let p = scene.aircraft.position;
                if scene.land(p) + tuning.crash_clearance > p.y
                    || solids.iter().any(|(at, solid)| solid.contains(at, p))
                {
                    break;
                }
                let view = scene.judge(&solids);
                faults.frames += 1;
                hidden = if view.hidden { hidden + 1 } else { 0 };
                faults.longest = faults.longest.max(hidden);
                faults.hidden += view.hidden as u32;
                faults.behind_building += view.behind_building as u32;
                faults.cut_open += view.cut_open as u32;
                faults.in_building += view.in_building as u32;
                faults.too_low += view.too_low as u32;
            }
        }
        faults
    }

    /// How often land, buildings and instruments are in the way of the view, after changes of the camera or the world.
    #[test]
    #[ignore = "prints how often something hides the aircraft"]
    fn look_at_the_view() {
        use CameraMode::*;
        std::thread::scope(|scope| {
            for aircraft in Aircraft::ALL {
                for (mode, switching) in [
                    (Perspective, None),
                    (Orthographic, None),
                    (Perspective, Some(2.5)),
                ] {
                    scope.spawn(move || {
                        let faults = restless(aircraft, mode, switching, 300);
                        let share = |n: u32| n as f32 * 100.0 / faults.frames as f32;
                        println!(
                            "{aircraft:?} {mode:?} switching {switching:?}: {:.0} s, hidden {:.2} % (longest {:.2} s), \
                             by a building {:.2} %, land cut open {:.2} %, camera in a building {:.3} %, too low {:.2} %",
                            faults.frames as f32 * FRAME,
                            share(faults.hidden),
                            faults.longest as f32 * FRAME,
                            share(faults.behind_building),
                            share(faults.cut_open),
                            share(faults.in_building),
                            share(faults.too_low),
                        );
                    });
                }
            }
        });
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
