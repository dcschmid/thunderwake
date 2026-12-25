//! The two aircraft: their model files, their moving parts and what happens when a model cannot be
//! used. Node names, axes and angles are fixed in `docs/aircraft/`.
//!
//! The entity with the `FlightState` is the aircraft for simulation, collision and camera. The model
//! is a child of it and only ever moves its own parts.

use bevy::{
    asset::RecursiveDependencyLoadState, light::NotShadowReceiver, prelude::*,
    world_serialization::WorldInstanceReady,
};

use crate::{
    combat::{Team, combatant},
    config::Tuning,
    damage::{self, Side},
    effects, enemy,
    flight::{FlightState, Player, Shown},
    wear,
};

/// The aircraft being flown, chosen with `--aircraft`. It selects the model and the flight values.
#[derive(Resource, Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Aircraft {
    #[default]
    F14,
    F16,
}

impl Aircraft {
    pub const ALL: [Self; 2] = [Self::F14, Self::F16];

    pub fn id(self) -> &'static str {
        match self {
            Self::F14 => "f14",
            Self::F16 => "f16",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|aircraft| aircraft.id() == id)
    }

    pub fn model(self) -> &'static str {
        match self {
            Self::F14 => "models/f14.glb",
            Self::F16 => "models/f16.glb",
        }
    }

    /// Everything the game looks for in the model.
    fn nodes(self) -> &'static [&'static str] {
        match self {
            Self::F14 => &[
                "body",
                "wing_l",
                "wing_r",
                "spoiler_l",
                "spoiler_r",
                "stab_l",
                "stab_r",
                "rudder_l",
                "rudder_r",
                "anchor_nozzle_l",
                "anchor_nozzle_r",
                "anchor_wingtip_l",
                "anchor_wingtip_r",
                "anchor_light_fin_l",
                "anchor_light_fin_r",
                "anchor_light_spine",
            ],
            Self::F16 => &[
                "body",
                "stab_l",
                "stab_r",
                "flaperon_l",
                "flaperon_r",
                "slat_l",
                "slat_r",
                "rudder",
                "anchor_nozzle",
                "anchor_wingtip_l",
                "anchor_wingtip_r",
                "anchor_light_fin",
                "anchor_light_spine",
            ],
        }
    }

    /// Engines of the model.
    pub fn nozzles(self) -> u32 {
        let nozzles = self
            .nodes()
            .iter()
            .filter(|n| n.starts_with("anchor_nozzle"));
        nozzles.count() as u32
    }

    /// 0 = wings spread, 1 = swept. The real F-14 follows the Mach number; here 180 to 330 m/s.
    fn sweep(self, speed: f32) -> f32 {
        match self {
            Self::F14 => ((speed - 180.0) / 150.0).clamp(0.0, 1.0),
            Self::F16 => 0.0,
        }
    }
}

/// Why the model could not be used, for the instruments.
#[derive(Resource, Default)]
pub struct ModelProblem(pub Option<String>);

/// The visible model below the aircraft entity. Both files already have the game's axes, scale and
/// origin. Should a model ever need a correction, this entity's `Transform` is the place for it.
#[derive(Component)]
pub struct Model;

/// What the moving parts show, eased. -1 to 1, `sweep` 0 to 1. Never read by the simulation.
#[derive(Component, Clone, Copy, Default, PartialEq, Debug)]
pub struct Pose {
    sweep: f32,
    /// Positive raises the nose.
    pitch: f32,
    /// Positive rolls to the right.
    roll: f32,
    /// Positive turns the nose to the right.
    yaw: f32,
}

impl Pose {
    /// Level flight at this speed.
    pub fn neutral(aircraft: Aircraft, speed: f32) -> Self {
        Self {
            sweep: aircraft.sweep(speed),
            ..default()
        }
    }

    /// The control movements that fit the flight.
    fn wanted(aircraft: Aircraft, flight: &FlightState) -> Self {
        let pull = flight.climb_velocity * 1.4 + flight.turn.abs() * 0.64;
        let roll = flight.turn_velocity * 0.32;
        Self {
            pitch: if flight.looping() { 1.0 } else { pull }.clamp(-1.0, 1.0),
            roll: flight.rolling().unwrap_or(roll).clamp(-1.0, 1.0),
            yaw: (flight.turn * 0.3).clamp(-1.0, 1.0),
            ..Self::neutral(aircraft, flight.speed)
        }
    }

    fn ease(&mut self, wanted: Self, dt: f32) {
        let ease = |value: &mut f32, wanted: f32, rate: f32| {
            *value += (wanted - *value) * (1.0 - (-rate * dt).exp());
        };
        ease(&mut self.sweep, wanted.sweep, 2.2);
        ease(&mut self.pitch, wanted.pitch, 10.0);
        ease(&mut self.roll, wanted.roll, 10.0);
        ease(&mut self.yaw, wanted.yaw, 10.0);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Surface {
    Wing,
    Stabilator,
    Rudder,
    Flaperon,
    /// Flap on top of the F-14's wing, brakes the wing that goes down in a roll.
    Spoiler,
    /// Leading edge of the F-16's wing, sinks when the nose is pulled up.
    Slat,
}

/// A moving part of the model.
#[derive(Component, Clone, Copy)]
pub struct Part {
    /// The aircraft it belongs to.
    jet: Entity,
    surface: Surface,
    /// -1 = left, 1 = right.
    side: f32,
    /// Rotation in the file. Always the starting point, so nothing can drift.
    rest: Quat,
}

impl Part {
    fn new(jet: Entity, node: &str, rest: Quat) -> Option<Self> {
        let (surface, side) = match node {
            "wing_l" => (Surface::Wing, -1.0),
            "wing_r" => (Surface::Wing, 1.0),
            "stab_l" => (Surface::Stabilator, -1.0),
            "stab_r" => (Surface::Stabilator, 1.0),
            "rudder" | "rudder_l" | "rudder_r" => (Surface::Rudder, 1.0),
            "flaperon_l" => (Surface::Flaperon, -1.0),
            "flaperon_r" => (Surface::Flaperon, 1.0),
            "spoiler_l" => (Surface::Spoiler, -1.0),
            "spoiler_r" => (Surface::Spoiler, 1.0),
            "slat_l" => (Surface::Slat, -1.0),
            "slat_r" => (Surface::Slat, 1.0),
            _ => return None,
        };
        Some(Self {
            jet,
            surface,
            side,
            rest,
        })
    }

    pub fn jet(&self) -> Entity {
        self.jet
    }

    /// The part of the `DamageState` with which this one breaks off. Only what leaves a closed model behind.
    pub fn lost_with(&self) -> Option<damage::Part> {
        let side = if self.side < 0.0 {
            Side::Left
        } else {
            Side::Right
        };
        match self.surface {
            Surface::Flaperon | Surface::Spoiler => Some(damage::Part::Wing(side)),
            _ => None,
        }
    }

    /// The formulas of `docs/aircraft/animation-contract.md`.
    fn rotation(&self, pose: &Pose) -> Quat {
        let Pose {
            sweep,
            pitch,
            roll,
            yaw,
        } = *pose;
        self.rest
            * match self.surface {
                Surface::Wing => Quat::from_rotation_y(-self.side * 48f32.to_radians() * sweep),
                // Less travel with swept wings: they end just in front of the stabilators.
                Surface::Stabilator => Quat::from_rotation_x(
                    -(0.25 * pitch + self.side * 0.15 * roll) * (1.0 - 0.5 * sweep),
                ),
                Surface::Rudder => Quat::from_rotation_y(0.35 * yaw),
                Surface::Flaperon => Quat::from_rotation_x(-self.side * 0.35 * roll),
                Surface::Spoiler => {
                    Quat::from_rotation_x(-0.8 * (self.side * roll).max(0.0) * (1.0 - sweep))
                }
                Surface::Slat => Quat::from_rotation_x(-0.44 * pitch.max(0.0)),
            }
    }
}

pub fn setup(
    mut commands: Commands,
    tuning: Res<Tuning>,
    aircraft: Res<Aircraft>,
    assets: Res<AssetServer>,
) {
    let start = FlightState::start(&tuning.flight);
    let profile = tuning.profile(*aircraft);
    info!("flying {}", tuning.profiles.describe(profile));
    commands
        .spawn((
            Player,
            Shown::new(&start),
            Pose::neutral(*aircraft, start.speed),
            start,
            combatant(Team::Player, profile, &tuning.combat),
            Transform::default(),
            Visibility::default(),
        ))
        .with_children(|jet| {
            let scene = GltfAssetLabel::Scene(0).from_asset(aircraft.model());
            jet.spawn((Model, WorldAssetRoot(assets.load(scene))))
                .observe(rig)
                .observe(effects::fit_to_model)
                .observe(wear::fit);
        });
}

/// Finds the moving parts of the loaded model by name.
pub fn rig(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    flown: Res<Aircraft>,
    models: Query<&ChildOf>,
    player: Query<(), With<Player>>,
    children: Query<&Children>,
    nodes: Query<(&Name, &Transform)>,
    mut problem: ResMut<ModelProblem>,
) {
    let Ok(jet) = models.get(ready.entity).map(ChildOf::parent) else {
        return;
    };
    let aircraft = kind(player.contains(jet), *flown);
    let mut missing = aircraft.nodes().to_vec();
    for entity in children.iter_descendants(ready.entity) {
        // Always sunlit: in a mountain's shadow the jet would vanish against dark rock.
        commands.entity(entity).insert(NotShadowReceiver);
        let Ok((name, transform)) = nodes.get(entity) else {
            continue;
        };
        missing.retain(|node| *node != name.as_str());
        if let Some(part) = Part::new(jet, name, transform.rotation) {
            commands.entity(entity).insert(part);
        }
    }
    let file = aircraft.model();
    if missing.is_empty() {
        info!("{file} is ready");
    } else {
        let missing = missing.join(", ");
        error!("{file} is incomplete, these nodes are missing: {missing}");
        problem.0 = Some(format!("{file} is incomplete, see the log"));
    }
}

/// `Aircraft` as a resource is the choice of the player. All others fly the same type.
pub fn kind(player: bool, flown: Aircraft) -> Aircraft {
    if player { flown } else { enemy::AIRCRAFT }
}

/// Replaces a model that cannot be loaded by a plain dart, once. The flight goes on without it.
pub fn replace_broken_model(
    mut commands: Commands,
    assets: Res<AssetServer>,
    flown: Res<Aircraft>,
    models: Query<(Entity, &WorldAssetRoot, &ChildOf), (With<Model>, Without<Children>)>,
    player: Query<(), With<Player>>,
    mut problem: ResMut<ModelProblem>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (entity, root, jet) in &models {
        let state = assets.recursive_dependency_load_state(root.0.id());
        let RecursiveDependencyLoadState::Failed(error) = state else {
            continue;
        };
        let file = kind(player.contains(jet.parent()), *flown).model();
        error!("{file} cannot be used, flying a placeholder: {error}");
        problem.0 = Some(format!("{file} cannot be used, see the log"));
        commands.entity(entity).despawn();
        commands.spawn((
            Model,
            ChildOf(jet.parent()),
            Mesh3d(meshes.add(Tetrahedron::new(
                Vec3::new(0.0, 0.0, -9.0),
                Vec3::new(-5.0, 0.0, 6.0),
                Vec3::new(5.0, 0.0, 6.0),
                Vec3::new(0.0, 2.0, 6.0),
            ))),
            MeshMaterial3d(materials.add(Color::srgb(1.0, 0.0, 1.0))),
        ));
    }
}

/// Moves wings and control surfaces with the flight.
pub fn animate(
    time: Res<Time>,
    flown: Res<Aircraft>,
    mut jets: Query<(&Shown, &mut Pose, Has<Player>)>,
    mut parts: Query<(&Part, &mut Transform)>,
) {
    for (flight, mut pose, player) in &mut jets {
        let wanted = Pose::wanted(kind(player, *flown), flight);
        pose.ease(wanted, time.delta_secs());
    }
    for (part, mut transform) in &mut parts {
        if let Ok((_, pose, _)) = jets.get(part.jet) {
            transform.rotation = part.rotation(pose);
        }
    }
}

#[cfg(test)]
pub mod tests {
    use std::{path::PathBuf, time::Duration};

    use bevy::{
        ecs::system::RunSystemOnce, gltf::GltfPlugin, image::ImagePlugin, mesh::MeshPlugin,
        time::TimeUpdateStrategy, world_serialization::WorldSerializationPlugin,
    };

    use super::*;
    use crate::{
        GameState,
        config::asset_dir,
        damage::{DamageState, Spot},
        environment::PuffMaterial,
        stores,
        stores::Store,
        textures::NoiseTexture,
    };

    /// The real start-up and the real files, without window and GPU.
    pub fn game(aircraft: Aircraft, assets: PathBuf) -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin {
                file_path: assets.to_string_lossy().into_owned(),
                ..default()
            },
            TransformPlugin,
            ImagePlugin::default(),
            MeshPlugin,
            WorldSerializationPlugin,
            GltfPlugin::default(),
        ))
        .init_asset::<StandardMaterial>()
        .init_asset::<PuffMaterial>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            10,
        )))
        .insert_resource(aircraft)
        .insert_resource(Tuning::built_in(aircraft))
        .init_resource::<ModelProblem>()
        .insert_resource(NoiseTexture(Handle::default()))
        .insert_resource(State::new(GameState::Flying))
        .add_systems(Startup, (setup, effects::setup, wear::setup).chain())
        .add_systems(
            Update,
            (
                replace_broken_model,
                animate,
                stores::hang,
                wear::show,
                effects::animate,
            )
                .chain(),
        );
        app.finish();
        app.cleanup();
        // Files load on other threads.
        for _ in 0..2000 {
            app.update();
            let world = app.world_mut();
            let ready = world.query_filtered::<(), With<Part>>().iter(world).count() > 0;
            if ready || world.resource::<ModelProblem>().0.is_some() {
                app.update();
                return app;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("{} never finishes loading", aircraft.model());
    }

    fn count<T: Component>(app: &mut App) -> usize {
        let world = app.world_mut();
        world.query::<&T>().iter(world).count()
    }

    fn rotation(app: &mut App, node: &str) -> Quat {
        let world = app.world_mut();
        let mut nodes = world.query::<(&Name, &Transform)>();
        let found = nodes.iter(world).find(|(name, _)| name.as_str() == node);
        found.expect(node).1.rotation
    }

    pub fn fly(app: &mut App, change: impl Fn(&mut FlightState), frames: usize) {
        let world = app.world_mut();
        let mut state = world.query::<&FlightState>().single(world).unwrap().clone();
        change(&mut state);
        let mut shown = world.query::<&mut Shown>().single_mut(world).unwrap();
        *shown = Shown::new(&state);
        (0..frames).for_each(|_| app.update());
    }

    #[test]
    fn the_shipped_models_are_the_finished_ones() {
        for aircraft in Aircraft::ALL {
            let id = aircraft.id();
            let art = concat!(env!("CARGO_MANIFEST_DIR"), "/art/aircraft");
            let finished = std::fs::read(format!("{art}/{id}/{id}.glb")).unwrap();
            let shipped = std::fs::read(asset_dir().join(aircraft.model())).unwrap();
            assert!(finished == shipped, "{id}: copy the new export to assets/");
        }
    }

    #[test]
    fn both_models_load_complete_and_only_once() {
        for (aircraft, parts, engines) in [(Aircraft::F14, 8, 2), (Aircraft::F16, 7, 1)] {
            let mut app = game(aircraft, asset_dir());
            assert_eq!(app.world().resource::<ModelProblem>().0, None);
            assert_eq!(count::<Part>(&mut app), parts);
            assert_eq!(count::<effects::BurnerLight>(&mut app), 1);
            assert_eq!(count::<effects::Flame>(&mut app), 2 * engines);
            assert_eq!(count::<effects::Trail>(&mut app), 2 + engines);
            let entities = |app: &mut App| {
                let world = app.world_mut();
                world.query::<()>().iter(world).count()
            };
            let before = entities(&mut app);
            for _ in 0..20 {
                fly(&mut app, |s| s.turn = 1.0, 3);
                app.world_mut().run_system_once(effects::reset).unwrap();
                app.update();
            }
            assert_eq!(entities(&mut app), before, "restarts leave nothing behind");
            assert_eq!(count::<Model>(&mut app), 1);
        }
    }

    #[test]
    fn a_failed_engine_is_dark_and_the_other_one_burns_on() {
        for (aircraft, engines) in [(Aircraft::F14, 2), (Aircraft::F16, 1)] {
            for failed in 0..engines {
                let mut app = game(aircraft, asset_dir());
                let world = app.world_mut();
                let mut jets = world.query::<&mut DamageState>();
                let mut damage = jets.single_mut(world).unwrap();
                damage.take(Spot::Only(damage::Part::Engine(failed)), |p| p, 1e6, 1.0);
                fly(&mut app, |s| s.afterburner = 1.0, 2);
                let seen: Vec<_> = effects::tests::nozzles(app.world_mut());
                assert_eq!(seen.len(), engines as usize);
                for (engine, (heat, flames)) in seen.into_iter().enumerate() {
                    let works = engine as u32 != failed;
                    assert_eq!((heat > 1.0, flames), (works, if works { 2 } else { 0 }));
                    assert!(works || heat == 0.0);
                }
                // As new again, both of them burn.
                let world = app.world_mut();
                let mut jets = world.query::<&mut DamageState>();
                *jets.single_mut(world).unwrap() = DamageState::new(engines, 100.0);
                app.update();
                let seen = effects::tests::nozzles(app.world_mut());
                assert!(
                    seen.iter()
                        .all(|(heat, flames)| *heat > 1.0 && *flames == 2)
                );
            }
        }
    }

    #[test]
    fn an_enemy_moves_its_own_surfaces() {
        for aircraft in Aircraft::ALL {
            let mut app = game(aircraft, asset_dir());
            let own = count::<Part>(&mut app);
            app.insert_resource(enemy::Squadron(vec![(Vec3::Y * 500.0, 0.0)]));
            app.world_mut().run_system_once(enemy::spawn).unwrap();
            for _ in 0..2000 {
                app.update();
                if count::<Part>(&mut app) == own + 7 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(app.world().resource::<ModelProblem>().0, None);

            // It turns hard while the player flies straight on.
            let world = app.world_mut();
            let mut all = world.query::<(Entity, &FlightState, &mut Shown, Has<Player>)>();
            let mut other = Entity::PLACEHOLDER;
            for (entity, state, mut shown, player) in all.iter_mut(world) {
                if !player {
                    let mut state = state.clone();
                    state.turn = 1.0;
                    *shown = Shown::new(&state);
                    other = entity;
                }
            }
            (0..30).for_each(|_| app.update());
            let world = app.world_mut();
            let mut parts = world.query::<(&Part, &Transform)>();
            let mut moved = [0, 0];
            for (part, transform) in parts.iter(world) {
                if part.surface == Surface::Stabilator {
                    let angle = transform.rotation.angle_between(part.rest);
                    moved[(part.jet == other) as usize] += (angle > 0.05) as usize;
                }
            }
            assert_eq!(moved, [0, 2], "player and enemy");
        }
    }

    #[test]
    fn the_model_never_moves_the_aircraft() {
        for aircraft in Aircraft::ALL {
            let mut app = game(aircraft, asset_dir());
            fly(&mut app, |s| (s.turn, s.turn_velocity) = (1.0, 3.0), 50);
            let world = app.world_mut();
            let mut fixed =
                world.query_filtered::<&Transform, Or<(With<FlightState>, With<Model>)>>();
            assert!(fixed.iter(world).all(|t| *t == Transform::IDENTITY));
            assert_eq!(rotation(&mut app, "body"), Quat::IDENTITY);
        }
    }

    /// The rear edge of a surface behind its hinge.
    fn rear(app: &mut App, node: &str) -> Vec3 {
        rotation(app, node) * Vec3::Z
    }

    #[test]
    fn control_surfaces_move_the_way_the_aircraft_does() {
        for aircraft in Aircraft::ALL {
            let mut app = game(aircraft, asset_dir());
            let rudder = if aircraft == Aircraft::F14 {
                "rudder_l"
            } else {
                "rudder"
            };
            let rest = rear(&mut app, rudder).x;
            let wing_part = if aircraft == Aircraft::F14 {
                "spoiler_r"
            } else {
                "slat_r"
            };
            let closed = rear(&mut app, wing_part).y;
            // Rolling into a right turn: right edges up, left ones down, rudder to the right.
            fly(&mut app, |s| (s.turn, s.turn_velocity) = (0.1, 3.0), 60);
            assert!(rear(&mut app, "stab_r").y > rear(&mut app, "stab_l").y + 0.1);
            if aircraft == Aircraft::F16 {
                assert!(rear(&mut app, "flaperon_r").y > rear(&mut app, "flaperon_l").y + 0.3);
            } else {
                // Only the spoiler on the wing that goes down opens.
                assert!(rear(&mut app, "spoiler_r").y > closed + 0.3);
                assert!((rear(&mut app, "spoiler_l").y - closed).abs() < 0.01);
            }
            fly(&mut app, |s| s.turn = 1.0, 60);
            assert!(rear(&mut app, rudder).x > rest + 0.03);
            // Pulling up: both edges up.
            fly(&mut app, |s| s.climb_velocity = 0.8, 60);
            assert!(rear(&mut app, "stab_l").y > 0.1 && rear(&mut app, "stab_r").y > 0.1);
            if aircraft == Aircraft::F16 {
                // The leading edge sinks: seen from the hinge, the rear side rises.
                assert!(rear(&mut app, "slat_l").y > closed + 0.2);
                assert!(rear(&mut app, "slat_r").y > closed + 0.2);
            }
        }
    }

    #[test]
    fn surfaces_ease_and_come_back_to_rest_exactly() {
        for aircraft in Aircraft::ALL {
            let mut app = game(aircraft, asset_dir());
            let nodes: Vec<_> = aircraft
                .nodes()
                .iter()
                .filter(|n| !n.starts_with("anchor"))
                .collect();
            let neutral: Vec<_> = nodes.iter().map(|n| rotation(&mut app, n)).collect();
            let wild = |s: &mut FlightState| {
                (s.speed, s.turn, s.turn_velocity, s.climb_velocity) = (470.0, 1.0, 50.0, -50.0);
            };
            for _ in 0..100 {
                let before: Vec<_> = nodes.iter().map(|n| rotation(&mut app, n)).collect();
                fly(&mut app, wild, 1);
                for (node, before) in nodes.iter().zip(before) {
                    let step = rotation(&mut app, node).angle_between(before).to_degrees();
                    assert!(step < 5.0, "{node} jumps {step} degrees");
                }
            }
            // Never beyond the angles that were checked for clearance.
            for (node, neutral) in nodes.iter().zip(&neutral) {
                let limit = match node.split('_').next() {
                    Some("wing") => 48.0,
                    Some("spoiler") => 0.8f32.to_degrees(),
                    Some("slat") => 0.44f32.to_degrees(),
                    _ => 0.4f32.to_degrees(),
                };
                let angle = rotation(&mut app, node)
                    .angle_between(*neutral)
                    .to_degrees();
                assert!(angle < limit + 0.1, "{node}: {angle} degrees");
            }
            // A restart is neutral in the same frame, without easing.
            fly(&mut app, |_| (), 0);
            app.world_mut().run_system_once(effects::reset).unwrap();
            app.update();
            for (node, neutral) in nodes.iter().zip(&neutral) {
                assert!(
                    rotation(&mut app, node).angle_between(*neutral) < 1e-3,
                    "{node}"
                );
            }
        }
    }

    #[test]
    fn wings_sweep_with_speed_on_the_f14_only() {
        assert_eq!(Pose::neutral(Aircraft::F14, 120.0).sweep, 0.0);
        assert_eq!(Pose::neutral(Aircraft::F14, 255.0).sweep, 0.5);
        assert_eq!(Pose::neutral(Aircraft::F14, 470.0).sweep, 1.0);
        assert_eq!(Pose::neutral(Aircraft::F16, 410.0), Pose::default());
        // Swept wings point backwards on both sides.
        let swept = Pose::neutral(Aircraft::F14, 470.0);
        for (node, side) in [("wing_l", -1.0), ("wing_r", 1.0)] {
            let tip = Part::new(Entity::PLACEHOLDER, node, Quat::IDENTITY)
                .unwrap()
                .rotation(&swept)
                * Vec3::X
                * side;
            assert!(tip.z > 0.7 && tip.x * side > 0.6, "{node} {tip}");
        }
    }

    /// An asset folder of its own with this content as the aircraft model.
    fn folder(name: &str, model: Option<&[u8]>) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("thunderwake-{}-{name}", std::process::id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        if let Some(bytes) = model {
            std::fs::write(dir.join(Aircraft::F16.model()), bytes).unwrap();
        }
        dir
    }

    #[test]
    fn a_missing_or_broken_model_is_reported_and_replaced_once() {
        let whole = std::fs::read(asset_dir().join(Aircraft::F16.model())).unwrap();
        for (name, model) in [
            ("missing", None),
            ("empty", Some(&[][..])),
            ("text", Some(&b"not a model"[..])),
            ("cut", Some(&whole[..whole.len() / 2])),
        ] {
            let dir = folder(name, model);
            let mut app = game(Aircraft::F16, dir.clone());
            (0..50).for_each(|_| app.update());
            let problem = app.world().resource::<ModelProblem>().0.clone();
            assert!(
                problem.is_some_and(|p| p.contains("models/f16.glb")),
                "{name}"
            );
            assert_eq!(count::<Model>(&mut app), 1, "{name}");
            assert_eq!(count::<Store>(&mut app), 0, "{name}: nothing in the air");
            let world = app.world_mut();
            let mut dart = world.query_filtered::<&ChildOf, (With<Model>, With<Mesh3d>)>();
            let jet = dart.single(world).expect(name).parent();
            assert!(world.get::<FlightState>(jet).is_some(), "{name}");
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn a_model_of_the_other_aircraft_is_reported_as_incomplete() {
        let f14 = std::fs::read(asset_dir().join(Aircraft::F14.model())).unwrap();
        let dir = folder("other", Some(&f14));
        let mut app = game(Aircraft::F16, dir.clone());
        let problem = app.world().resource::<ModelProblem>().0.clone();
        assert!(problem.is_some_and(|p| p.contains("incomplete")));
        app.update();
        std::fs::remove_dir_all(dir).unwrap();
    }
}
