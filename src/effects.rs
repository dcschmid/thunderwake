//! Everything on and around the aircraft that trails, glows or explodes.

use std::collections::VecDeque;

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    world_serialization::WorldInstanceReady,
};

use crate::{
    GameState, Random,
    aircraft::{Aircraft, Pose},
    camera::Rig,
    cannon::Shot,
    combat::{Hit, Team},
    config::Tuning,
    damage::DamageState,
    decoy::Decoy,
    enemy::{AimLight, Fallen, Pilot},
    environment::{PuffMaterial, PuffSettings, puff_mesh},
    flight::{Crashed, FlightState, Player, SPEED_OF_SOUND, Shown},
    missile::{Impact, Missile},
    profile::Visual,
    sound::Voice,
    stores::look,
    terrain::noise,
    textures::NoiseTexture,
    wear::Plume,
};

/// The burner light hangs this far behind and above the nozzles.
const BURNER_LIGHT: Vec3 = Vec3::new(0.0, 0.83, 2.15);

#[derive(Component)]
pub struct Strobe;
#[derive(Component)]
pub struct Flame {
    length: f32,
    /// Keeps two engines from flickering alike.
    seed: f32,
    /// Which one it belongs to, counted like `Part::Engine`.
    engine: usize,
}
/// Holds the intensity at full afterburner.
#[derive(Component)]
pub struct BurnerLight(f32);

#[derive(Component, Clone, Copy, PartialEq)]
pub enum Vapour {
    /// Condensation over the wings while pulling hard.
    Wings,
    /// Short-lived cone when passing the sound barrier.
    Cone,
}

#[derive(Resource, Default)]
pub struct EffectAssets {
    puffs: Handle<Mesh>,
    debris: Handle<Mesh>,
    debris_material: Handle<StandardMaterial>,
    noise: Handle<Image>,
    /// Two layers of flame with their lengths.
    flames: Vec<(Handle<Mesh>, f32)>,
    flame: Handle<StandardMaterial>,
    glow: Handle<Mesh>,
    /// One for each engine, because one of them may have failed.
    nozzles: [Handle<StandardMaterial>; 2],
    ribbon: Handle<StandardMaterial>,
    tracer: Handle<Mesh>,
    tracer_material: Handle<StandardMaterial>,
    /// Shots of enemies, and the light that announces them.
    hostile_material: Handle<StandardMaterial>,
    /// In the order of `Visual::MISSILES`.
    missiles: [Handle<Mesh>; Visual::MISSILES.len()],
    pub missile_material: Handle<StandardMaterial>,
    /// What missiles hang on, one metre in every direction.
    pub mount: Handle<Mesh>,
    pub mount_material: Handle<StandardMaterial>,
    flare_material: Handle<StandardMaterial>,
    chaff_material: Handle<StandardMaterial>,
    wings: Handle<PuffMaterial>,
    cone: Handle<PuffMaterial>,
    /// 1 right after passing Mach 1, fades out.
    boom: f32,
    /// How fresh the last hit on the player is, 1 to 0. The instruments show it.
    pub hurt: f32,
    was_supersonic: bool,
}

impl EffectAssets {
    pub fn missile(&self, visual: Visual) -> &Handle<Mesh> {
        let all = Visual::MISSILES.iter();
        let known = all.zip(&self.missiles).find(|(known, _)| **known == visual);
        known.expect("`Profiles::read` refuses others").1
    }

    /// Something that has come off an aircraft with this velocity. It falls behind and is gone soon.
    pub fn piece(
        &self,
        position: Vec3,
        velocity: Vec3,
        size: f32,
        random: &mut Random,
    ) -> impl Bundle + use<> {
        let mut any = || random.range(-1.0..1.0);
        let out = Vec3::new(any(), any() + 0.5, any()) * 13.0;
        let scale = random.range(0.25..0.7) * size;
        (
            Blast {
                age: 0.0,
                life: random.range(0.8..1.6),
                velocity: velocity * random.range(0.72..0.88) + out,
                gravity: 22.0,
                scale: (scale, 0.6 * scale),
                puff: None,
            },
            Mesh3d(self.debris.clone()),
            MeshMaterial3d(self.debris_material.clone()),
            Transform::from_translation(position).with_scale(Vec3::splat(scale)),
            NotShadowCaster,
        )
    }
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut puffs: ResMut<Assets<PuffMaterial>>,
    noise: Res<NoiseTexture>,
    aircraft: Res<Aircraft>,
    jet: Single<Entity, With<Player>>,
) {
    let mut random = Random::new(99);
    let vapour = |opacity: f32| PuffMaterial {
        settings: PuffSettings::new(Vec3::splat(1.0), Vec3::new(0.66, 0.72, 0.80), opacity),
        noise: noise.0.clone(),
    };
    let effects = EffectAssets {
        puffs: meshes.add(puff_mesh(
            &(0..13)
                .map(|_| {
                    let dir = Vec3::new(
                        random.range(-1.0..1.0),
                        random.range(-0.4..1.0),
                        random.range(-1.0..1.0),
                    );
                    (
                        dir * 5.0,
                        random.range(4.0..7.5),
                        random.unit(),
                        random.unit(),
                        1.0,
                    )
                })
                .collect::<Vec<_>>(),
        )),
        debris: meshes.add(Cuboid::new(1.6, 0.25, 0.9)),
        debris_material: materials.add(StandardMaterial {
            base_color: Color::linear_rgb(0.05, 0.05, 0.055),
            ..default()
        }),
        noise: noise.0.clone(),
        // Unlit colours are display-referred here, so values above 1 bloom.
        flames: vec![
            (
                meshes.add(flame_mesh(
                    0.50,
                    Vec3::new(3.4, 1.05, 0.30),
                    Vec3::new(0.9, 0.16, 0.55),
                    0.0,
                )),
                10.5,
            ),
            (
                meshes.add(flame_mesh(
                    0.32,
                    Vec3::new(9.0, 7.6, 7.0),
                    Vec3::new(2.6, 1.0, 1.6),
                    1.0,
                )),
                7.0,
            ),
        ],
        flame: materials.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Add,
            cull_mode: None,
            ..default()
        }),
        glow: meshes.add(Circle::new(0.41)),
        nozzles: [(); 2].map(|_| {
            materials.add(StandardMaterial {
                base_color: Color::BLACK,
                unlit: true,
                ..default()
            })
        }),
        ribbon: materials.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        }),
        // One metre across, `tracer` stretches it.
        tracer: meshes.add(Sphere::new(0.5)),
        tracer_material: materials.add(StandardMaterial {
            // Deep orange: anything paler is lost against the bright sea and sky.
            base_color: Color::linear_rgb(5.0, 1.1, 0.08),
            unlit: true,
            ..default()
        }),
        hostile_material: materials.add(StandardMaterial {
            // Must not be mistaken for the own ones.
            base_color: Color::linear_rgb(5.0, 0.05, 1.6),
            unlit: true,
            ..default()
        }),
        missiles: Visual::MISSILES.map(|visual| meshes.add(look(visual).mesh())),
        // The colours are in the meshes.
        missile_material: materials.add(StandardMaterial {
            perceptual_roughness: 0.6,
            ..default()
        }),
        mount: meshes.add(Cuboid::from_length(1.0)),
        mount_material: materials.add(StandardMaterial {
            base_color: Color::linear_rgb(0.16, 0.17, 0.19),
            perceptual_roughness: 0.7,
            ..default()
        }),
        flare_material: materials.add(StandardMaterial {
            base_color: Color::linear_rgb(14.0, 8.5, 3.6),
            unlit: true,
            ..default()
        }),
        chaff_material: materials.add(StandardMaterial {
            base_color: Color::linear_rgb(1.5, 1.6, 1.75),
            unlit: true,
            ..default()
        }),
        wings: puffs.add(vapour(0.0)),
        cone: puffs.add(vapour(0.0)),
        boom: 0.0,
        hurt: 0.0,
        was_supersonic: false,
    };

    let wing_vapour: Vec<_> = (0..12)
        .map(|i| {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let along = (i / 2) as f32 / 5.0;
            let centre = Vec3::new(side * (1.6 + along * 4.6), 0.9, 0.2 + along * 1.4);
            (centre, 2.3 - along * 0.8, random.unit(), 0.8, 0.75)
        })
        .collect();
    let cone: Vec<_> = (0..22)
        .map(|i| {
            let angle = i as f32 / 11.0 * std::f32::consts::TAU;
            let back = if i < 11 { 0.6 } else { 3.4 };
            let radius = if i < 11 { 3.4 } else { 5.6 };
            (
                Vec3::new(angle.cos() * radius, angle.sin() * radius, back),
                2.7,
                random.unit(),
                0.8,
                0.6,
            )
        })
        .collect();

    // The clouds are made for the F-14; the F-16 has half its span.
    let size = match *aircraft {
        Aircraft::F14 => 1.0,
        Aircraft::F16 => 0.65,
    };
    commands.entity(*jet).with_children(|jet| {
        for (kind, puffs, material) in [
            (Vapour::Wings, &wing_vapour, &effects.wings),
            (Vapour::Cone, &cone, &effects.cone),
        ] {
            jet.spawn((
                kind,
                Mesh3d(meshes.add(puff_mesh(puffs))),
                MeshMaterial3d(material.clone()),
                Transform::from_scale(Vec3::splat(size)),
                Visibility::Hidden,
                NotShadowCaster,
                NoFrustumCulling,
            ));
        }
    });
    commands.spawn((
        Streaks {
            places: vec![Vec3::ZERO; STREAKS],
            random: Random::new(3),
        },
        Mesh3d(meshes.add(empty_ribbon(STREAKS * 2))),
        MeshMaterial3d(effects.ribbon.clone()),
        NotShadowCaster,
        NoFrustumCulling,
    ));
    commands.insert_resource(effects);
}

/// Attaches flames, lights and trails to the anchors of the loaded model.
pub fn fit_to_model(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    nodes: Query<(&Name, &Transform)>,
    effects: Res<EffectAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let bulb = meshes.add(Sphere::new(0.17));
    let mut lamp = |r: f32, g: f32, b: f32| {
        materials.add(StandardMaterial {
            base_color: Color::linear_rgb(r, g, b),
            unlit: true,
            ..default()
        })
    };
    let (red, green, white) = (
        lamp(9.0, 0.25, 0.15),
        lamp(0.2, 7.5, 1.6),
        lamp(9.0, 9.0, 10.0),
    );
    let light = |material: &Handle<StandardMaterial>, at: Vec3| {
        (
            Mesh3d(bulb.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(at),
            NotShadowCaster,
        )
    };
    let mut trail = |anchor, kind| trail(anchor, kind, &effects, &mut meshes);
    let mut nozzles = Vec::new();
    for entity in children.iter_descendants(ready.entity) {
        let Ok((name, place)) = nodes.get(entity) else {
            continue;
        };
        match name.as_str() {
            "anchor_nozzle" | "anchor_nozzle_l" | "anchor_nozzle_r" => {
                let engine = usize::from(name.ends_with("_r"));
                nozzles.push(place.translation);
                commands.spawn(trail(entity, TrailKind::Engine(engine)));
                commands.entity(entity).with_children(|nozzle| {
                    for (mesh, length) in &effects.flames {
                        nozzle.spawn((
                            Flame {
                                length: *length,
                                seed: length + place.translation.x * 3.0,
                                engine,
                            },
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(effects.flame.clone()),
                            Visibility::Hidden,
                            NotShadowCaster,
                        ));
                    }
                    nozzle.spawn((
                        Mesh3d(effects.glow.clone()),
                        MeshMaterial3d(effects.nozzles[engine].clone()),
                        Transform::from_xyz(0.0, 0.0, -0.6),
                        NotShadowCaster,
                    ));
                });
            }
            "anchor_wingtip_l" | "anchor_wingtip_r" => {
                let color = if name.ends_with("_l") { &red } else { &green };
                commands.spawn(trail(entity, TrailKind::WingTip));
                commands
                    .entity(entity)
                    .with_child(light(color, Vec3::Z * -0.7));
            }
            "anchor_light_fin" | "anchor_light_fin_l" | "anchor_light_fin_r" => {
                commands
                    .entity(entity)
                    .with_child((Strobe, light(&white, Vec3::ZERO)));
            }
            "anchor_light_spine" => {
                commands
                    .entity(entity)
                    .with_child((Strobe, light(&red, Vec3::ZERO)));
            }
            _ => {}
        }
    }
    if !nozzles.is_empty() {
        let centre = nozzles.iter().sum::<Vec3>() / nozzles.len() as f32;
        commands.entity(ready.entity).with_child((
            BurnerLight(1.1e8 * nozzles.len() as f32),
            PointLight {
                color: Color::srgb(1.0, 0.55, 0.25),
                intensity: 0.0,
                range: 160.0,
                radius: 0.6,
                ..default()
            },
            Transform::from_translation(centre + BURNER_LIGHT),
        ));
    }
}

/// Unit-length flame along +Z: narrow at the nozzle, bulging, fading to nothing.
fn flame_mesh(radius: f32, hot: Vec3, cool: Vec3, diamonds: f32) -> Mesh {
    const RINGS: usize = 28;
    const SIDES: usize = 12;
    let (mut positions, mut colors, mut indices) = (vec![], vec![], vec![]);
    for ring in 0..=RINGS {
        let t = ring as f32 / RINGS as f32;
        let r = radius * (0.92 + 0.5 * (t * 7.0).min(1.0) * (1.0 - t)) * (1.0 - t).powf(0.55);
        let shock = 1.0 + diamonds * 0.75 * (t * 34.0).sin() * (1.0 - t);
        let color = cool.lerp(hot, (1.0 - t).powf(1.4)) * (1.0 - t).powf(1.7) * shock * 0.5;
        for side in 0..=SIDES {
            let angle = side as f32 / SIDES as f32 * std::f32::consts::TAU;
            positions.push([angle.cos() * r, angle.sin() * r, t]);
            colors.push(color.extend(1.0).to_array());
            if ring < RINGS && side < SIDES {
                let a = (ring * (SIDES + 1) + side) as u32;
                let b = a + SIDES as u32 + 1;
                indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

/// Afterburner, vapour and blinking lights.
pub fn animate(
    time: Res<Time>,
    tuning: Res<Tuning>,
    aircraft: Single<(&Shown, &DamageState), With<Player>>,
    mut effects: ResMut<EffectAssets>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut puffs: ResMut<Assets<PuffMaterial>>,
    mut parts: ParamSet<(
        Query<(&Flame, &mut Transform, &mut Visibility)>,
        Query<&mut Visibility, With<Strobe>>,
        Query<(&Vapour, &mut Visibility)>,
    )>,
    mut lights: Query<(&BurnerLight, &mut PointLight)>,
) {
    let dt = time.delta_secs();
    let clock = time.elapsed_secs();
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();

    let (aircraft, damage) = *aircraft;
    // A failed engine is dark, and a damaged one burns less.
    let output = [0, 1].map(|engine| damage.engine(engine, &tuning.combat));
    let full_burner = aircraft.afterburner;
    for (flame, mut transform, mut visibility) in &mut parts.p0() {
        let burner = full_burner * output[flame.engine];
        visibility.set_if_neq(if burner > 0.02 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let flicker = 1.0 + 0.10 * noise(Vec2::new(clock * 23.0, flame.seed));
        let width = 0.75 + 0.25 * burner;
        transform.scale = Vec3::new(width, width, (flame.length * burner * flicker).max(0.01));
    }
    let power = damage.power(&tuning.combat);
    for (full, mut light) in &mut lights {
        light.intensity =
            full_burner * power * full.0 * (1.0 + 0.15 * noise(Vec2::new(clock * 19.0, 4.0)));
    }
    for (nozzle, output) in effects.nozzles.iter().zip(output) {
        if let Some(mut nozzle) = materials.get_mut(nozzle) {
            let heat = output * (0.10 + 0.9 * aircraft.throttle.powi(2) + 5.0 * full_burner);
            nozzle.base_color = Color::linear_rgb(heat * 1.3, heat * 0.42, heat * 0.12);
        }
    }

    let supersonic = aircraft.speed > SPEED_OF_SOUND;
    if supersonic && !effects.was_supersonic {
        effects.boom = 1.0;
    }
    effects.was_supersonic = supersonic;
    effects.boom *= 1.0 - ease(2.6);
    let pull = ((aircraft.load() - 0.72) / 0.28).clamp(0.0, 1.0)
        * ((aircraft.speed - 150.0) / 80.0).clamp(0.0, 1.0);
    let shimmer = 0.75 + 0.35 * noise(Vec2::new(clock * 9.0, 8.0));
    let strengths = [
        (Vapour::Wings, pull * 0.5 * shimmer),
        (Vapour::Cone, effects.boom * 0.75),
    ];
    for (kind, mut visibility) in &mut parts.p2() {
        let strength = strengths.iter().find(|(k, _)| k == kind).unwrap().1;
        visibility.set_if_neq(if strength > 0.02 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let handle = if *kind == Vapour::Wings {
            &effects.wings
        } else {
            &effects.cone
        };
        if strength > 0.0
            && let Some(mut material) = puffs.get_mut(handle)
        {
            material.settings.sun.w = strength;
        }
    }

    // Double flash once per second.
    let phase = clock.fract();
    let on = phase < 0.05 || (0.14..0.19).contains(&phase);
    for mut visibility in &mut parts.p1() {
        visibility.set_if_neq(if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

// ------------------------------------------------------------------------------------------------
// Ribbons

const TRAIL_POINTS: usize = 150;
const STREAKS: usize = 46;

#[derive(Clone, Copy)]
enum TrailKind {
    WingTip,
    Engine(usize),
    /// Size and top speed, which are different for each kind.
    Missile {
        smoke: f32,
        speed: f32,
    },
    Flare,
}

struct TrailPoint {
    position: Vec3,
    strength: f32,
    age: f32,
}

#[derive(Component)]
pub struct Trail {
    kind: TrailKind,
    /// The node of the model it comes from, or the missile.
    anchor: Entity,
    points: VecDeque<TrailPoint>,
}

/// Trails are ribbons in world space, rewritten every frame.
fn trail(
    anchor: Entity,
    kind: TrailKind,
    effects: &EffectAssets,
    meshes: &mut Assets<Mesh>,
) -> impl Bundle + use<> {
    (
        Trail {
            kind,
            anchor,
            points: VecDeque::new(),
        },
        Mesh3d(meshes.add(empty_ribbon(TRAIL_POINTS))),
        MeshMaterial3d(effects.ribbon.clone()),
        NotShadowCaster,
        NoFrustumCulling,
    )
}

/// Three vertices across (transparent, opaque, transparent), so edges are soft without a texture.
fn empty_ribbon(sections: usize) -> Mesh {
    let count = sections * 3;
    let mut indices = Vec::with_capacity(sections * 12);
    for i in 0..sections.saturating_sub(1) as u32 {
        let (a, b) = (i * 3, i * 3 + 3);
        indices.extend([
            a,
            a + 1,
            b,
            b,
            a + 1,
            b + 1,
            a + 1,
            a + 2,
            b + 1,
            b + 1,
            a + 2,
            b + 2,
        ]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; count])
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; count])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0f32; 4]; count])
    .with_inserted_indices(Indices::U32(indices))
}

const VAPOUR: Vec3 = Vec3::new(0.93, 0.95, 1.0);
/// The newest part behind a missile. White alone is lost in front of haze and mountains.
const EMBERS: Vec3 = Vec3::new(5.0, 1.3, 0.15);

#[derive(Default)]
struct RibbonWriter {
    positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

impl RibbonWriter {
    fn section(&mut self, centre: Vec3, side: Vec3, color: Vec3, alpha: f32) {
        for (offset, a) in [(-1.0, 0.0), (0.0, alpha), (1.0, 0.0)] {
            self.positions.push((centre + side * offset).to_array());
            self.colors.push(color.extend(a).to_array());
        }
    }

    fn finish(mut self, mesh: &mut Mesh, sections: usize) {
        // Unused sections collapse onto the last one.
        let last = self.positions.last().copied().unwrap_or_default();
        self.positions.resize(sections * 3, last);
        self.colors.resize(sections * 3, [0.0; 4]);
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
    }
}

pub fn update_trails(
    mut commands: Commands,
    time: Res<Time>,
    tuning: Res<Tuning>,
    player: Single<(&Shown, &DamageState), With<Player>>,
    places: TransformHelper,
    camera: Single<&Transform, With<Rig>>,
    flight: Res<State<GameState>>,
    mut trails: Query<(Entity, &mut Trail, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let dt = time.delta_secs();
    let (state, damage) = *player;
    let burner = state.afterburner;
    let high = ((state.position.y - 1300.0) / 500.0).clamp(0.0, 1.0);
    for (entity, mut trail, mesh) in &mut trails {
        // Not the stored global transform, which is one frame old.
        let anchor = places.compute_global_transform(trail.anchor).ok();
        let (source, strength, life, width, speed) = match (trail.kind, anchor) {
            // It hangs in the air for a moment longer than the missile.
            (TrailKind::Missile { smoke, speed }, anchor) => (
                anchor.map(|anchor| anchor.transform_point(Vec3::Z * MISSILE_TAIL)),
                0.85,
                2.2 * smoke,
                (0.45 * smoke, 2.6 * smoke),
                speed,
            ),
            (TrailKind::Flare, anchor) => {
                (anchor.map(|a| a.translation()), 0.6, 1.5, (0.3, 2.2), 260.0)
            }
            (_, None) => continue,
            (TrailKind::WingTip, Some(anchor)) => {
                let load = ((state.load() - 0.45) / 0.4).clamp(0.0, 1.0);
                let climb = (state.climb_velocity.abs() * 1.4 - 0.5).clamp(0.0, 1.0);
                (
                    Some(anchor.translation()),
                    0.62 * load.max(climb) + 0.10 * burner,
                    1.5,
                    (0.13, 0.55),
                    state.speed,
                )
            }
            (TrailKind::Engine(engine), Some(anchor)) => (
                Some(anchor.transform_point(Vec3::Z * (1.0 + 7.0 * burner))),
                (0.5 * high + 0.10 * burner) * damage.engine(engine as u32, &tuning.combat),
                1.3 + 4.5 * high,
                (0.5, 3.2),
                state.speed,
            ),
        };
        for point in &mut trail.points {
            point.age += dt / life;
        }
        while trail.points.back().is_some_and(|p| p.age >= 1.0)
            || trail.points.len() >= TRAIL_POINTS
        {
            trail.points.pop_back();
        }
        if source.is_none() && trail.points.is_empty() {
            commands.entity(entity).despawn();
            continue;
        }
        if let Some(source) = source
            && dt > 0.0
            // The wreck of the player leaves none.
            && *flight.get() != GameState::Crashed
        {
            // Fixed spacing keeps the ribbon smooth at any frame rate; the newest point sticks to the jet.
            let spacing = (speed * life / (TRAIL_POINTS as f32 - 12.0)).max(1.5);
            let point = TrailPoint {
                position: source,
                strength,
                age: 0.0,
            };
            // The newest one becomes fixed once it is far enough away. Any closer, and the limit cuts off the end.
            let far = |a: &TrailPoint, b: &TrailPoint| a.position.distance(b.position) >= spacing;
            match (trail.points.front(), trail.points.get(1)) {
                (Some(newest), Some(previous)) if !far(newest, previous) => trail.points[0] = point,
                _ => trail.points.push_front(point),
            }
        }

        let Some(mut mesh) = meshes.get_mut(mesh) else {
            continue;
        };
        let mut ribbon = RibbonWriter::default();
        for i in 0..trail.points.len() {
            let p = &trail.points[i];
            let newer = &trail.points[i.saturating_sub(1)];
            let older = &trail.points[(i + 1).min(trail.points.len() - 1)];
            let along = newer.position - older.position;
            let to_eye = camera.translation - p.position;
            let side = along.cross(to_eye).normalize_or_zero();
            // The way of a missile must stay readable up to its target.
            let least = to_eye.length() * 0.003;
            let embers = |age: f32| (least, EMBERS.lerp(VAPOUR, (age * 5.0).min(1.0)));
            let (least, color) = match trail.kind {
                // It glows equally long behind each kind, however long the smoke stays.
                TrailKind::Missile { smoke, .. } => embers(p.age * smoke),
                TrailKind::Flare => embers(p.age),
                _ => (0.0, VAPOUR),
            };
            let fade = (1.0 - p.age).powi(2) * (p.age * 30.0 + 0.25).min(1.0);
            ribbon.section(
                p.position,
                side * width.0.lerp(width.1, p.age).max(least),
                color,
                p.strength * fade,
            );
        }
        ribbon.finish(&mut mesh, TRAIL_POINTS);
    }
}

/// Fine dust hanging in the air. It stands still, so it shows speed where the ground is far away.
#[derive(Component)]
pub struct Streaks {
    places: Vec<Vec3>,
    random: Random,
}

pub fn update_streaks(
    aircraft: Single<&Shown, With<Player>>,
    tuning: Res<Tuning>,
    camera: Single<&Transform, With<Rig>>,
    streaks: Single<(&mut Streaks, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    const REACH: f32 = 170.0;
    let (mut streaks, mesh) = streaks.into_inner();
    let Streaks { places, random } = &mut *streaks;
    let fast = aircraft.speed_fraction(&tuning.flight);
    let forward = aircraft.forward();
    let trail = forward * (2.0 + aircraft.speed * 0.045);
    let Some(mut mesh) = meshes.get_mut(mesh) else {
        return;
    };
    let mut ribbon = RibbonWriter::default();
    for place in places {
        let offset = *place - aircraft.position;
        if offset.length() > REACH * 1.25 {
            let scatter = Vec3::new(
                random.range(-1.0..1.0),
                random.range(-0.6..0.6),
                random.range(-1.0..1.0),
            );
            *place = aircraft.position + (scatter + forward * 0.45) * REACH * 0.85;
        }
        let edge = (1.0 - offset.length() / (REACH * 1.25)).clamp(0.0, 1.0);
        let side = forward
            .cross(camera.translation - *place)
            .normalize_or_zero()
            * 0.10;
        let alpha = fast * fast * 0.32 * (edge * 3.0).min(1.0);
        // Transparent joints between separate streaks.
        ribbon.section(*place - trail, side, VAPOUR, 0.0);
        ribbon.section(*place, side, VAPOUR, alpha);
    }
    // Break the strip: every second segment connects two streaks and must stay invisible.
    ribbon.finish_separate(&mut mesh);
}

impl RibbonWriter {
    /// Like `finish`, but for pairs of sections that are not connected to each other.
    fn finish_separate(self, mesh: &mut Mesh) {
        let pairs = (self.positions.len() / 6) as u32;
        let indices = (0..pairs)
            .flat_map(|i| {
                let (a, b) = (i * 6, i * 6 + 3);
                [
                    a,
                    a + 1,
                    b,
                    b,
                    a + 1,
                    b + 1,
                    a + 1,
                    a + 2,
                    b + 1,
                    b + 1,
                    a + 2,
                    b + 2,
                ]
            })
            .collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.insert_indices(Indices::U32(indices));
    }
}

// ------------------------------------------------------------------------------------------------
// Cannon

/// Metres. Short enough to tell the shots apart, long enough to show where they are going.
const TRACER_LENGTH: f32 = 16.0;

/// Gives new shots a body and moves all of them evenly at any frame rate, like `flight::show`.
pub fn draw_shots(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    effects: Res<EffectAssets>,
    camera: Single<&Transform, (With<Rig>, Without<Shot>)>,
    mut shots: Query<(Entity, &Shot, &mut Transform, Has<Mesh3d>)>,
) {
    let late = time.timestep().as_secs_f32() * (1.0 - time.overstep_fraction());
    for (entity, shot, mut transform, drawn) in &mut shots {
        if !drawn {
            let material = match shot.team {
                Team::Player => &effects.tracer_material,
                Team::Enemy => &effects.hostile_material,
            };
            commands.entity(entity).insert((
                Mesh3d(effects.tracer.clone()),
                MeshMaterial3d(material.clone()),
                NotShadowCaster,
            ));
        }
        *transform = tracer(shot, late, camera.translation);
    }
}

/// The streak a shot draws behind itself, as it was `late` seconds before its last tick.
fn tracer(shot: &Shot, late: f32, eye: Vec3) -> Transform {
    let (direction, speed) = shot.velocity.normalize_and_length();
    // It grows out of the nose instead of reaching back through the aircraft.
    let length = (speed * (shot.age - late)).clamp(1.0, TRACER_LENGTH);
    let centre = shot.position - direction * (speed * late + length / 2.0);
    // Never thinner than about four pixels at 1080 lines, or distant shots would be lost.
    let width = (centre.distance(eye) * 0.0042).max(0.45);
    Transform::from_translation(centre)
        .looking_to(direction, Vec3::Y)
        .with_scale(Vec3::new(width, width, length))
}

/// The warning that belongs to an enemy in the picture: a light at its nose that grows while it aims and
/// stays as long as it fires.
pub fn draw_aim_lights(
    mut commands: Commands,
    tuning: Res<Tuning>,
    effects: Res<EffectAssets>,
    camera: Single<&Transform, (With<Rig>, Without<AimLight>)>,
    enemies: Query<(&Pilot, &Transform), Without<AimLight>>,
    mut lights: Query<
        (
            Entity,
            &ChildOf,
            &mut Transform,
            &mut Visibility,
            Has<Mesh3d>,
        ),
        With<AimLight>,
    >,
) {
    for (entity, jet, mut transform, mut visibility, drawn) in &mut lights {
        if !drawn {
            commands.entity(entity).insert((
                Mesh3d(effects.tracer.clone()),
                MeshMaterial3d(effects.hostile_material.clone()),
                NotShadowCaster,
            ));
        }
        let Ok((pilot, place)) = enemies.get(jet.parent()) else {
            continue;
        };
        let share = pilot.warning(&tuning.enemy);
        visibility.set_if_neq(if share > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        // About nine pixels at 1080 lines in the end, however far away it is.
        let distance = place.translation.distance(camera.translation);
        transform.scale = Vec3::splat((0.3 + 0.7 * share) * (0.0095 * distance).max(1.0));
    }
}

// ------------------------------------------------------------------------------------------------
// Missiles and hits

/// The smoke begins this far behind the centre of a missile.
const MISSILE_TAIL: f32 = 2.0;
/// Seconds until a missile that has left its slot is seen where it really is.
const DEPARTURE: f32 = 0.4;
/// Seconds a flash lasts, and its largest radius in metres: where a missile has hit, where a shot has
/// hit, and the same on the aircraft of the player, which is close to the camera.
const FLASH: (f32, f32) = (0.4, 13.0);
const SPARK: (f32, f32) = (0.18, 2.6);
const OWN_SPARK: (f32, f32) = (0.18, 1.3);
/// How much a hit shakes the picture. A crash is 1.
const JOLT: f32 = 0.22;
/// Seconds until the picture has recovered from a hit.
const RECOVERY: f32 = 0.6;

/// Shows where something has hit.
#[derive(Component)]
pub struct Flash {
    age: f32,
    life: f32,
    radius: f32,
    /// It stays with what was hit.
    velocity: Vec3,
}

/// Gives new missiles a body, a flame and a trail, and moves them evenly like `draw_shots`.
pub fn draw_missiles(
    mut commands: Commands,
    time: Res<Time<Fixed>>,
    tuning: Res<Tuning>,
    effects: Res<EffectAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    camera: Single<&Transform, (With<Rig>, Without<Missile>)>,
    mut missiles: Query<(Entity, &Missile, &mut Transform, Has<Mesh3d>)>,
) {
    let late = time.timestep().as_secs_f32() * (1.0 - time.overstep_fraction());
    for (entity, missile, mut transform, drawn) in &mut missiles {
        if !drawn {
            let flame = match missile.team() {
                Team::Player => &effects.tracer_material,
                Team::Enemy => &effects.hostile_material,
            };
            let weapon = tuning.profiles.missile(missile.weapon());
            let (visual, smoke, speed) = (weapon.visual, weapon.smoke, weapon.speed);
            commands
                .entity(entity)
                .insert((
                    Mesh3d(effects.missile(visual).clone()),
                    MeshMaterial3d(effects.missile_material.clone()),
                    NotShadowCaster,
                ))
                .with_child((
                    Mesh3d(effects.tracer.clone()),
                    MeshMaterial3d(flame.clone()),
                    Transform::from_xyz(0.0, 0.0, look(visual).length / 2.0 + 1.2 * smoke)
                        .with_scale(Vec3::new(0.7, 0.7, 3.6) * smoke),
                    NotShadowCaster,
                ));
            let kind = TrailKind::Missile { smoke, speed };
            commands.spawn(trail(entity, kind, &effects, &mut meshes));
        }
        // It leaves its slot on the drawn aircraft and soon is where it belongs.
        let way = 1.0 - ((missile.age() - late) / DEPARTURE).clamp(0.0, 1.0);
        let position = missile.position - missile.direction * missile.speed * late
            + missile.seen_from * way * way;
        // Far away it is drawn larger: like a tracer never thinner than a few pixels.
        let size = (position.distance(camera.translation) / 110.0).max(1.0);
        *transform = Transform::from_translation(position)
            .looking_to(missile.direction, Vec3::Y)
            .with_scale(Vec3::splat(size));
    }
}

/// How many flares and how many strips of chaff a burst shows.
const FLARES: usize = 6;
const CHAFF: usize = 14;

/// A fan of flares with smoke behind them, and strips of chaff that glitter between them. Only for the eye:
/// what a missile flies to is the `Decoy` itself.
pub fn draw_decoys(
    mut commands: Commands,
    effects: Res<EffectAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    camera: Single<&Transform, With<Rig>>,
    decoys: Query<&Decoy, Added<Decoy>>,
) {
    for decoy in &decoys {
        let mut random = Random::new(decoy.position.x.to_bits() as u64);
        let ahead = decoy.velocity.with_y(0.0).normalize_or(Vec3::NEG_Z);
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        // Far away they are drawn larger, like the missiles.
        let size = (decoy.position.distance(camera.translation) / 160.0).max(1.0);
        for i in 0..FLARES {
            // To both sides, the first ones furthest out.
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let out =
                right * side * (46.0 - 14.0 * (i / 2) as f32) + Vec3::Y * random.range(4.0..16.0);
            let flare = commands.spawn((
                Blast {
                    age: 0.0,
                    life: random.range(1.3..1.7),
                    // At first nearly as fast as the aircraft, or they would be gone at once.
                    velocity: decoy.velocity * random.range(1.45..1.65) + out,
                    gravity: 30.0,
                    scale: (1.5 * size, 0.7 * size),
                    puff: None,
                },
                Mesh3d(effects.tracer.clone()),
                MeshMaterial3d(effects.flare_material.clone()),
                Transform::from_translation(decoy.position).with_scale(Vec3::splat(size)),
                Visibility::default(),
                NotShadowCaster,
            ));
            let flare = flare.id();
            commands.spawn(trail(flare, TrailKind::Flare, &effects, &mut meshes));
        }
        for _ in 0..CHAFF {
            let mut any = || random.range(-1.0..1.0);
            let out = Vec3::new(any(), any(), any()) * 17.0;
            commands.spawn((
                Blast {
                    age: 0.0,
                    life: random.range(0.9..1.5),
                    velocity: decoy.velocity * 1.4 + out,
                    gravity: 6.0,
                    scale: (0.28 * size, 0.16 * size),
                    puff: None,
                },
                Mesh3d(effects.debris.clone()),
                MeshMaterial3d(effects.chaff_material.clone()),
                Transform::from_translation(decoy.position),
                NotShadowCaster,
            ));
        }
    }
}

/// One flash for every impact and every hit. A hit on the player also gives the camera a small jolt.
pub fn flash(
    mut commands: Commands,
    time: Res<Time>,
    mut effects: ResMut<EffectAssets>,
    mut impacts: MessageReader<Impact>,
    mut hits: MessageReader<Hit>,
    player: Single<Entity, With<Player>>,
    camera: Single<(&mut Rig, &Transform), Without<Flash>>,
    mut flashes: Query<(Entity, &mut Flash, &mut Transform)>,
) {
    let dt = time.delta_secs();
    effects.hurt = (effects.hurt - dt / RECOVERY).max(0.0);
    for (entity, mut flash, mut transform) in &mut flashes {
        flash.age += dt / flash.life;
        if flash.age >= 1.0 {
            commands.entity(entity).despawn();
        }
        transform.translation += flash.velocity * dt;
        // Opens at once and closes slowly.
        transform.scale = Vec3::splat(2.0 * flash.radius * (1.0 - flash.age).max(0.01));
    }
    let (mesh, material) = (effects.tracer.clone(), effects.tracer_material.clone());
    let mut spawn = |position: Vec3, velocity: Vec3, (life, radius): (f32, f32)| {
        commands.spawn((
            Flash {
                age: 0.0,
                life,
                radius,
                velocity,
            },
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(position).with_scale(Vec3::splat(2.0 * radius)),
            NotShadowCaster,
        ));
    };
    let (mut rig, eye) = camera.into_inner();
    for impact in impacts.read() {
        spawn(impact.position, Vec3::ZERO, FLASH);
    }
    // Whoever is destroyed explodes instead, see `explode`.
    for hit in hits.read().filter(|hit| !hit.destroyed()) {
        let (life, radius) = if hit.target == *player {
            effects.hurt = 1.0;
            rig.trauma = rig.trauma.max(JOLT);
            OWN_SPARK
        } else {
            // Far away never smaller than about ten pixels at 1080 lines.
            let distance = hit.position.distance(eye.translation);
            (SPARK.0, SPARK.1.max(0.0055 * distance))
        };
        spawn(hit.position, hit.velocity, (life, radius));
    }
}

// ------------------------------------------------------------------------------------------------
// Impact

/// Anything that belongs to an explosion and disappears on its own.
#[derive(Component)]
pub struct Blast {
    age: f32,
    life: f32,
    velocity: Vec3,
    gravity: f32,
    scale: (f32, f32),
    puff: Option<(Handle<PuffMaterial>, PuffSettings)>,
}

/// The end of an aircraft. That of the player is always a `Crashed`, whatever has caused it, so its last
/// `Hit` does not count here. An enemy is either shot down or has `Fallen`, never both.
pub fn explode(
    mut commands: Commands,
    mut crashes: MessageReader<Crashed>,
    mut hits: MessageReader<Hit>,
    mut falls: MessageReader<Fallen>,
    effects: Res<EffectAssets>,
    mut puffs: ResMut<Assets<PuffMaterial>>,
    mut rig: Single<&mut Rig>,
    aircraft: Single<(Entity, &mut Visibility), With<Player>>,
) {
    let (player, mut visibility) = aircraft.into_inner();
    let others = hits.read().filter(|hit| hit.target != player);
    for hit in others.filter(|hit| hit.destroyed()) {
        let end = Crashed {
            position: hit.position,
            velocity: hit.velocity,
            on_water: false,
        };
        blow_up(&mut commands, &effects, &mut puffs, &end);
    }
    for Fallen(end) in falls.read() {
        blow_up(&mut commands, &effects, &mut puffs, end);
    }
    if let Some(crash) = crashes.read().last() {
        rig.trauma = 1.0;
        *visibility = Visibility::Hidden;
        blow_up(&mut commands, &effects, &mut puffs, crash);
    }
}

fn blow_up(
    commands: &mut Commands,
    effects: &EffectAssets,
    puffs: &mut Assets<PuffMaterial>,
    crash: &Crashed,
) {
    let mut random = Random::new(crash.position.x.to_bits() as u64);
    let fire = PuffSettings::new(Vec3::new(20.0, 8.5, 2.0), Vec3::new(7.0, 1.6, 0.25), 1.0);
    let smoke = PuffSettings::new(
        Vec3::new(0.34, 0.31, 0.28),
        Vec3::new(0.05, 0.05, 0.056),
        0.95,
    );
    let spray = PuffSettings::new(Vec3::splat(1.05), Vec3::new(0.62, 0.72, 0.80), 0.95);
    let drift = crash.velocity * 0.10;
    // settings, lifetime, start scale, end scale, upward speed
    let clouds = if crash.on_water {
        vec![
            (spray.clone(), 1.9, 0.7, 3.8, 26.0),
            (spray, 3.4, 1.2, 5.6, 7.0),
            (fire, 0.55, 0.5, 1.8, 10.0),
        ]
    } else {
        vec![
            (smoke.clone(), 6.5, 0.9, 5.5, 15.0),
            (smoke, 9.0, 0.6, 4.2, 24.0),
            (fire.clone(), 1.3, 1.0, 3.8, 16.0),
            (fire, 2.1, 0.6, 2.6, 27.0),
        ]
    };
    for (settings, life, from, to, rise) in clouds {
        let material = puffs.add(PuffMaterial {
            settings: settings.clone(),
            noise: effects.noise.clone(),
        });
        commands.spawn((
            Blast {
                age: 0.0,
                life,
                velocity: drift.with_y(rise),
                gravity: 0.0,
                scale: (from, to),
                puff: Some((material.clone(), settings)),
            },
            Mesh3d(effects.puffs.clone()),
            MeshMaterial3d(material),
            Transform::from_translation(crash.position + Vec3::Y * 9.0 * from)
                .with_scale(Vec3::splat(from)),
            NotShadowCaster,
            NoFrustumCulling,
        ));
    }
    for _ in 0..18 {
        let out = Vec3::new(
            random.range(-1.0..1.0),
            random.range(0.4..1.4),
            random.range(-1.0..1.0),
        );
        commands.spawn((
            Blast {
                age: 0.0,
                life: random.range(1.6..3.0),
                velocity: out * random.range(25.0..60.0) + crash.velocity * 0.22,
                gravity: 28.0,
                scale: (random.range(0.5..1.3), 0.2),
                puff: None,
            },
            Mesh3d(effects.debris.clone()),
            MeshMaterial3d(effects.debris_material.clone()),
            Transform::from_translation(crash.position),
        ));
    }
    commands.spawn((
        Blast {
            age: 0.0,
            life: 0.5,
            velocity: Vec3::ZERO,
            gravity: 0.0,
            scale: (1.0, 1.0),
            puff: None,
        },
        PointLight {
            color: Color::srgb(1.0, 0.6, 0.3),
            intensity: 4.0e9,
            range: 500.0,
            ..default()
        },
        Transform::from_translation(crash.position + Vec3::Y * 12.0),
    ));
}

pub fn update_explosions(
    time: Res<Time>,
    mut commands: Commands,
    mut puffs: ResMut<Assets<PuffMaterial>>,
    mut blasts: Query<(Entity, &mut Blast, &mut Transform, Option<&mut PointLight>)>,
) {
    let dt = time.delta_secs();
    for (entity, mut blast, mut transform, light) in &mut blasts {
        blast.age += dt / blast.life;
        if blast.age >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let t = blast.age;
        let gravity = blast.gravity;
        blast.velocity.y -= gravity * dt;
        if gravity == 0.0 {
            blast.velocity *= 1.0 - 0.9 * dt;
        } else {
            transform.rotate_local(Quat::from_euler(
                EulerRot::XYZ,
                7.0 * dt,
                4.0 * dt,
                5.0 * dt,
            ));
        }
        transform.translation += blast.velocity * dt;
        // Fast expansion that settles.
        transform.scale = Vec3::splat(blast.scale.0.lerp(blast.scale.1, 1.0 - (1.0 - t).powi(3)));
        if let Some(mut light) = light {
            light.intensity = 4.0e9 * (1.0 - t).powi(2);
        }
        if let Some((handle, settings)) = &blast.puff
            && let Some(mut material) = puffs.get_mut(handle)
        {
            material.settings.sun.w = settings.sun.w * (1.0 - t * t);
            let cooling = if settings.lit.x > 1.5 {
                (1.0 - t).powi(2) + 0.02
            } else {
                1.0
            };
            material.settings.lit = settings.lit * cooling;
            material.settings.shade = settings.shade * cooling;
        }
    }
}

/// Clears explosions, sounds and old trails for a fresh start.
pub fn reset(
    mut commands: Commands,
    leftovers: Query<Entity, Or<(With<Blast>, With<Flash>, With<Voice>, With<Plume>)>>,
    mut trails: Query<(Entity, &mut Trail)>,
    mut effects: ResMut<EffectAssets>,
    kind: Res<Aircraft>,
    aircraft: Single<(&FlightState, &mut Visibility, &mut Pose), With<Player>>,
) {
    let (state, mut visibility, mut pose) = aircraft.into_inner();
    // Wings and vapour belong to the new flight at once instead of easing over from the old one.
    *pose = Pose::neutral(*kind, state.speed);
    effects.was_supersonic = state.speed > SPEED_OF_SOUND;
    effects.boom = 0.0;
    effects.hurt = 0.0;
    for leftover in &leftovers {
        commands.entity(leftover).despawn();
    }
    for (entity, mut trail) in &mut trails {
        match trail.kind {
            TrailKind::Missile { .. } | TrailKind::Flare => commands.entity(entity).despawn(),
            _ => trail.points.clear(),
        }
    }
    *visibility = Visibility::Inherited;
}

#[cfg(test)]
pub mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::combat::tests::{Fight, PLACE};

    /// How hot each engine of the player looks, and how many of its flames are seen.
    pub fn nozzles(world: &mut World) -> Vec<(f32, usize)> {
        let mut flames = world.query::<(&Flame, &Visibility)>();
        let flames: Vec<_> = flames.iter(world).map(|(f, v)| (f.engine, *v)).collect();
        let effects = world.resource::<EffectAssets>();
        let materials = world.resource::<Assets<StandardMaterial>>();
        let engines = flames.iter().map(|(engine, _)| engine + 1).max().unwrap();
        (0..engines)
            .map(|engine| {
                let nozzle = materials.get(&effects.nozzles[engine]).unwrap();
                let lit = flames
                    .iter()
                    .filter(|(of, visibility)| *of == engine && *visibility != Visibility::Hidden);
                (nozzle.base_color.to_linear().red, lit.count())
            })
            .collect()
    }

    impl Fight {
        pub fn count<C: Component>(&mut self) -> usize {
            let world = self.game.app.world_mut();
            world.query::<&C>().iter(world).count()
        }

        fn trauma(&mut self) -> f32 {
            let world = self.game.app.world_mut();
            world.query::<&Rig>().single(world).unwrap().trauma
        }

        fn hurt_left(&self) -> f32 {
            self.game.app.world().resource::<EffectAssets>().hurt
        }
    }

    #[test]
    fn an_enemy_that_flies_into_the_sea_explodes_once() {
        for fps in [240.0, 60.0, 8.0] {
            let ahead = PLACE - Vec3::Z * 900.0;
            let mut fight = crate::enemy::tests::scramble(&[(ahead, 0.0)]);
            fight.game.fps = fps;
            fight.game.frames(1);
            let enemy = fight.enemies()[0];
            let world = fight.game.app.world_mut();
            world.get_mut::<FlightState>(enemy).unwrap().position.y = -5.0;
            fight.tick();
            fight.game.frames(1);
            assert!(fight.enemies().is_empty(), "at {fps} FPS");
            let world = fight.game.app.world_mut();
            let mut lights = world.query::<(&Blast, &PointLight)>();
            assert_eq!(lights.iter(world).count(), 1, "at {fps} FPS");
            assert_eq!(fight.count::<Flash>(), 0, "nobody has hit it");
            assert_eq!(fight.log().crashes, 0, "it is not the player");
            fight.game.fly(12.0);
            assert_eq!(fight.count::<Blast>(), 0);
        }
    }

    #[test]
    fn a_hit_sparks_once_and_a_destroyed_enemy_explodes_once() {
        for fps in [240.0, 60.0, 8.0] {
            let mut fight = Fight::new();
            fight.game.fps = fps;
            let (player, enemy) = (fight.player, fight.enemy());
            fight.request(player, Team::Player, enemy, 8.0);
            fight.tick();
            assert_eq!((fight.count::<Flash>(), fight.count::<Blast>()), (1, 0));
            assert_eq!(
                (fight.trauma(), fight.hurt_left()),
                (0.0, 0.0),
                "not the player"
            );
            fight.game.fly(0.5);
            assert_eq!(fight.count::<Flash>(), 0);

            // Several in the same tick, and late ones at what is no longer there.
            for _ in 0..5 {
                fight.request(player, Team::Player, enemy, 60.0);
            }
            fight.tick();
            let pieces = fight.count::<Blast>();
            assert_eq!(fight.count::<Flash>(), 1, "of the hit before the last");
            assert!((5..60).contains(&pieces), "{pieces}");
            let world = fight.game.app.world_mut();
            let mut lights = world.query::<(&Blast, &PointLight, &Transform)>();
            let (_, _, place) = lights.single(world).expect("one explosion");
            assert!(place.translation.distance(PLACE) < 20.0);
            fight.request(player, Team::Player, enemy, 60.0);
            fight.game.fly(1.0);
            assert!(fight.count::<Blast>() <= pieces);
            assert_eq!(fight.trauma(), 0.0, "far away");
            let world = fight.game.app.world();
            assert_ne!(world.get::<Visibility>(player), Some(&Visibility::Hidden));
            fight.game.fly(12.0);
            assert_eq!(fight.count::<Blast>(), 0);
        }
    }

    #[test]
    fn a_hit_on_the_player_is_felt_for_a_moment() {
        let mut fight = Fight::new();
        let (player, enemy) = (fight.player, fight.enemy());
        let before = fight.game.flight();
        fight.request(enemy, Team::Enemy, player, 8.0);
        fight.game.frames(1);
        assert_eq!((fight.count::<Flash>(), fight.count::<Blast>()), (1, 0));
        assert_eq!((fight.trauma(), fight.hurt_left()), (JOLT, 1.0));
        // The spark stays on the aircraft.
        let world = fight.game.app.world_mut();
        let spark = world.query_filtered::<&Transform, With<Flash>>();
        let spark = { spark }.single(world).unwrap().translation;
        assert!(spark.distance(before.position) < 5.0);

        // A pause holds it.
        fight.game.tap(KeyCode::Escape);
        let held = fight.hurt_left();
        fight.game.fly(5.0);
        assert_eq!((fight.hurt_left(), fight.count::<Flash>()), (held, 1));
        fight.game.tap(KeyCode::Escape);
        fight.game.fly(0.7);
        assert_eq!((fight.hurt_left(), fight.count::<Flash>()), (0.0, 0));

        // A friend that is hit is not the player.
        let friend = fight.spawn_at(Team::Player, PLACE);
        fight.game.fly(3.0);
        let calm = fight.trauma();
        fight.request(enemy, Team::Enemy, friend, 8.0);
        fight.game.frames(1);
        assert!(fight.trauma() <= calm && fight.hurt_left() == 0.0);

        // Nothing of it is left after a restart.
        fight.request(enemy, Team::Enemy, player, 8.0);
        fight.game.frames(1);
        assert_eq!(fight.hurt_left(), 1.0);
        fight.game.tap(KeyCode::KeyR);
        assert_eq!((fight.hurt_left(), fight.trauma()), (0.0, 0.0));
        assert_eq!(fight.count::<Flash>(), 0);
    }

    #[test]
    fn the_end_of_the_player_is_one_explosion() {
        let mut fight = Fight::new();
        let (player, enemy) = (fight.player, fight.enemy());
        for _ in 0..3 {
            fight.request(enemy, Team::Enemy, player, 60.0);
        }
        fight.game.frames(1);
        let world = fight.game.app.world_mut();
        let lights = world.query_filtered::<(), (With<Blast>, With<PointLight>)>();
        assert_eq!({ lights }.iter(world).count(), 1);
        assert_eq!(world.get::<Visibility>(player), Some(&Visibility::Hidden));
        assert_eq!(fight.trauma(), 1.0);
        fight.game.tap(KeyCode::KeyR);
        assert_eq!((fight.count::<Blast>(), fight.count::<Flash>()), (0, 0));
    }

    #[test]
    fn flares_and_chaff_are_drawn_once_and_are_gone_soon() {
        for fps in [240.0, 60.0, 8.0] {
            let mut fight = Fight::new();
            fight.game.fps = fps;
            fight.game.fly(1.0);
            let (entities, trails) = (fight.game.entities(), fight.count::<Trail>());
            fight.game.tap(KeyCode::KeyM);
            fight.game.frames(1);
            assert_eq!(fight.count::<Blast>(), FLARES + CHAFF, "{fps} FPS");
            assert_eq!(fight.count::<Trail>(), trails + FLARES, "{fps} FPS");
            fight.game.fly(0.5);
            assert_eq!(fight.count::<Trail>(), trails + FLARES, "{fps} FPS");
            fight.game.fly(4.0);
            assert_eq!(fight.count::<Blast>(), 0, "{fps} FPS");
            assert_eq!(fight.game.entities(), entities, "{fps} FPS");

            // Nothing of it is left over in the next flight.
            fight.game.tap(KeyCode::KeyM);
            fight.game.fly(0.5);
            fight.game.tap(KeyCode::KeyR);
            assert_eq!(fight.count::<Blast>(), 0, "{fps} FPS");
            assert_eq!(fight.count::<Trail>(), trails, "{fps} FPS");
        }
    }

    #[test]
    fn a_tracer_grows_out_of_the_nose_and_stays_visible_far_away() {
        const TICK: f32 = 1.0 / 120.0;
        let velocity = Vec3::new(600.0, 300.0, -800.0);
        let (direction, speed) = velocity.normalize_and_length();
        let muzzle = Vec3::new(10.0, 500.0, -20.0);
        let eye = muzzle - direction * 50.0;
        let mut last_front = 0.0;
        // A frame may show any moment between two ticks.
        for step in 0..400 {
            let age = step as f32 * TICK / 4.0;
            let ticks = (age / TICK).floor() + 1.0;
            let since = ticks * TICK;
            let shot = Shot::test(Team::Player, muzzle + velocity * since, velocity, since);
            let drawn = tracer(&shot, ticks * TICK - age, eye);
            let along = |z: f32| (drawn.transform_point(Vec3::Z * z) - muzzle).dot(direction);
            let (front, back) = (along(-0.5), along(0.5));
            assert!((front - speed * age).abs() < 0.02, "{front} m at {age} s");
            assert!(front >= last_front, "never backwards");
            last_front = front;
            assert!(back > -1.01 && front - back < TRACER_LENGTH + 0.01);
            assert!((drawn.rotation * Vec3::NEG_Z).distance(direction) < 1e-4);
            // At 60 degrees and 1080 lines one pixel is about a thousandth of the distance.
            let pixels = drawn.scale.x / (drawn.translation.distance(eye) * 0.00107);
            assert!(pixels > 3.5, "{pixels} pixels");
        }
    }

    /// A world with an aircraft and a camera, and one missile in it.
    fn sky() -> (World, Entity) {
        let mut world = World::new();
        world.init_resource::<Time>();
        world.init_resource::<Time<Fixed>>();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<EffectAssets>();
        world.init_resource::<Tuning>();
        world.init_resource::<Messages<Impact>>();
        world.init_resource::<Messages<Hit>>();
        world.insert_resource(State::new(GameState::Flying));
        let start = FlightState::start(&Tuning::default().flight);
        world.spawn((Player, Shown::new(&start), DamageState::new(2, 100.0)));
        // An enemy: a second aircraft in the picture.
        world.spawn(Shown::new(&start));
        world.spawn((Rig::default(), Transform::from_xyz(0.0, 500.0, 60.0)));
        let velocity = Vec3::NEG_Z * 600.0;
        let missile = Missile::test(Team::Player, Entity::PLACEHOLDER, Vec3::Y * 500.0, velocity);
        let missile = world.spawn((missile, Transform::default())).id();
        (world, missile)
    }

    fn pass(world: &mut World, seconds: f32) {
        let step = std::time::Duration::from_secs_f32(seconds);
        world.resource_mut::<Time>().advance_by(step);
        world.run_system_once(draw_missiles).unwrap();
        world.run_system_once(update_trails).unwrap();
        world.run_system_once(flash).unwrap();
    }

    #[test]
    fn the_trail_of_a_missile_outlives_it_for_a_moment_only() {
        let (mut world, missile) = sky();
        let trails = |world: &mut World| world.query::<&Trail>().iter(world).count();
        for step in 0..60 {
            pass(&mut world, 0.02);
            world.get_mut::<Missile>(missile).unwrap().position += Vec3::NEG_Z * 12.0;
            assert_eq!(trails(&mut world), 1, "one trail, step {step}");
        }
        assert!(world.get::<Mesh3d>(missile).is_some());
        world.entity_mut(missile).despawn();
        for _ in 0..25 {
            pass(&mut world, 0.02);
        }
        assert_eq!(trails(&mut world), 1, "still fading");
        for _ in 0..120 {
            pass(&mut world, 0.02);
        }
        assert_eq!(trails(&mut world), 0);
    }

    #[test]
    fn only_the_end_of_the_player_ends_the_trails() {
        let (mut world, _) = sky();
        let node = world.spawn(Transform::from_xyz(0.0, 500.0, 0.0)).id();
        let trail = Trail {
            kind: TrailKind::Engine(0),
            anchor: node,
            points: default(),
        };
        let mesh = Mesh3d(world.resource_mut::<Assets<Mesh>>().add(empty_ribbon(4)));
        let trail = world.spawn((trail, mesh)).id();
        let newest = |world: &mut World| {
            world.get_mut::<Transform>(node).unwrap().translation.z -= 50.0;
            pass(world, 0.02);
            let points = &world.get::<Trail>(trail).unwrap().points;
            points.front().unwrap().position.z
        };
        assert_eq!(newest(&mut world), -49.0, "a metre behind the node");
        // Somebody else explodes.
        world.spawn(Blast {
            age: 0.0,
            life: 9.0,
            velocity: Vec3::ZERO,
            gravity: 0.0,
            scale: (1.0, 1.0),
            puff: None,
        });
        assert_eq!(newest(&mut world), -99.0);
        world.insert_resource(State::new(GameState::Crashed));
        assert_eq!(newest(&mut world), -99.0, "nothing new behind a wreck");
    }

    #[test]
    fn the_trails_of_an_aircraft_have_a_limit_and_a_pause_holds_them() {
        let (mut world, _) = sky();
        // High, fast and with the burner, where the trails are longest.
        let tuning = Tuning::default().flight;
        let mut high = FlightState::at(Vec3::Y * 3000.0, 0.0, 470.0, &tuning);
        (high.afterburner, high.speed) = (1.0, 470.0);
        let mut players = world.query_filtered::<&mut Shown, With<Player>>();
        *players.single_mut(&mut world).unwrap() = Shown::new(&high);
        let node = world.spawn(Transform::from_xyz(0.0, 3000.0, 0.0)).id();
        let trails = [TrailKind::WingTip, TrailKind::Engine(0)].map(|kind| {
            let mesh = world
                .resource_mut::<Assets<Mesh>>()
                .add(empty_ribbon(TRAIL_POINTS));
            let points = default();
            let trail = Trail {
                kind,
                anchor: node,
                points,
            };
            world.spawn((trail, Mesh3d(mesh))).id()
        });
        let points = |world: &World| {
            trails.map(|trail| {
                let points = &world.get::<Trail>(trail).unwrap().points;
                let of = |p: &TrailPoint| (p.position, p.age);
                points.iter().map(of).collect::<Vec<_>>()
            })
        };
        // Longer than a trail lasts, with few and with many pictures per second.
        for rate in [20, 60, 150] {
            for _ in 0..7 * rate {
                let step = 1.0 / rate as f32;
                world.get_mut::<Transform>(node).unwrap().translation.z -= 470.0 * step;
                pass(&mut world, step);
                for points in points(&world) {
                    assert!(points.len() <= TRAIL_POINTS, "{} points", points.len());
                    assert!(points.iter().all(|(_, age)| *age < 1.0));
                }
            }
            for points in points(&world) {
                let (_, oldest) = points.last().unwrap();
                assert!(
                    *oldest > 0.95,
                    "cut off at {oldest} of its life at {rate} Hz"
                );
            }
        }
        let before = points(&world);
        let entities = world.entities().len();
        for _ in 0..100 {
            pass(&mut world, 0.0);
        }
        assert!(points(&world) == before, "a pause moves nothing");
        assert_eq!(world.entities().len(), entities);
    }

    #[test]
    fn an_impact_flashes_once() {
        let (mut world, _) = sky();
        let flashes = |world: &mut World| world.query::<&Flash>().iter(world).count();
        world.write_message(Impact {
            position: Vec3::ONE,
        });
        pass(&mut world, 0.02);
        assert_eq!(flashes(&mut world), 1);
        world.resource_mut::<Messages<Impact>>().clear();
        for _ in 0..30 {
            pass(&mut world, 0.02);
        }
        assert_eq!(flashes(&mut world), 0);
    }

    #[test]
    fn restart_leaves_nothing_of_the_old_flight_on_the_model() {
        let mut world = World::new();
        world.insert_resource(Aircraft::F14);
        world.insert_resource(EffectAssets {
            boom: 0.8,
            hurt: 0.8,
            was_supersonic: true,
            ..default()
        });
        let start = FlightState::start(&Tuning::default().flight);
        let neutral = Pose::neutral(Aircraft::F14, start.speed);
        let swept = Pose::neutral(Aircraft::F14, 470.0);
        assert_ne!(swept, neutral);
        let jet = world.spawn((Player, start, Visibility::Hidden, swept)).id();
        let point = TrailPoint {
            position: Vec3::ONE,
            strength: 1.0,
            age: 0.5,
        };
        let trail = Trail {
            kind: TrailKind::Engine(0),
            anchor: jet,
            points: [point].into(),
        };
        let trail = world.spawn(trail).id();
        world.spawn(Blast {
            age: 0.0,
            life: 9.0,
            velocity: Vec3::ZERO,
            gravity: 0.0,
            scale: (1.0, 1.0),
            puff: None,
        });
        // The missile itself is already gone.
        let smoke = world.spawn(Trail {
            kind: TrailKind::Missile {
                smoke: 1.0,
                speed: 640.0,
            },
            anchor: Entity::PLACEHOLDER,
            points: default(),
        });
        let smoke = smoke.id();
        world.spawn(Flash {
            age: 0.0,
            life: 1.0,
            radius: 1.0,
            velocity: Vec3::ZERO,
        });
        world.run_system_once(reset).unwrap();

        let effects = world.resource::<EffectAssets>();
        assert!(effects.boom == 0.0 && effects.hurt == 0.0 && !effects.was_supersonic);
        assert_eq!(world.get::<Visibility>(jet), Some(&Visibility::Inherited));
        assert_eq!(world.get::<Pose>(jet), Some(&neutral));
        assert!(world.get::<Trail>(trail).unwrap().points.is_empty());
        assert_eq!(world.query::<&Blast>().iter(&world).count(), 0);
        assert_eq!(world.query::<&Flash>().iter(&world).count(), 0);
        assert!(world.get_entity(smoke).is_err());
    }
}
