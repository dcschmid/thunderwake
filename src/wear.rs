//! What damage looks like: soot on the aircraft, smoke, fire and sparks where something is hurt, a flap that
//! is gone, and pieces that fly off when something breaks. Only for the eye: all of it follows from the
//! `DamageState`, and nothing here is ever asked for it.
//!
//! The steps are those of `Condition`: a damaged part has soot, a critical one smokes, a failed one burns or
//! sparks. `show` and `smoke` compare in every frame what the state says with what is there, like
//! `stores::hang`. So a repair, a restart and an aircraft that is gone need no code of their own. Only the
//! pieces answer to a message, one time for each `ConditionChanged`.
//!
//! There is a limit for each aircraft and one for all together, and everything ends by itself.

use std::collections::{HashMap, VecDeque};

use bevy::{
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    world_serialization::WorldInstanceReady,
};

use crate::{
    GameState, Random,
    aircraft::{self, Aircraft},
    camera::Rig,
    combat::ConditionChanged,
    config::{CombatTuning, Tuning},
    damage::{Condition, DamageState, Part, Side},
    effects::EffectAssets,
    environment::{PuffMaterial, PuffSettings, puff_mesh},
    flight::{Player, Shown},
    terrain::noise,
    textures::{self, NoiseTexture},
};

// ------------------------------------------------------------------------------------------------
// Limits

/// How much may be seen at once.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Budget {
    /// Plumes of one aircraft, and of all together.
    each: usize,
    all: usize,
    /// Puffs in a plume, and how long they live, as a share of `Look::life`.
    puffs: usize,
    life: f32,
    /// Pieces in the air.
    pieces: usize,
}

impl Budget {
    /// `level` is `graphics.damage_effects` in `tuning.ron`.
    pub fn of(level: u32) -> Self {
        let (each, all, puffs, life, pieces) = match level {
            0 | 1 => (2, 6, 14, 0.6, 10),
            _ => (4, 12, 32, 1.0, 28),
        };
        Self {
            each,
            all,
            puffs,
            life,
            pieces,
        }
    }
}

/// How much of what is behind it a plume may hide at most, also when we look along it.
const COVER: f32 = 0.8;

// ------------------------------------------------------------------------------------------------
// Places on the models

/// Where the condition of a part is seen. Made up for the picture, like the parts themselves.
struct Place {
    part: Part,
    /// The node of the model that carries it, so that it moves along with a wing or a tail.
    node: &'static str,
    /// Metres to the right and back from the origin of the model. The height follows from its surface.
    at: Vec2,
    /// Of the soot.
    radius: f32,
    /// How large smoke and fire are, 0 = none here.
    size: f32,
}

fn places(aircraft: Aircraft) -> Vec<Place> {
    let place = |part, node, right, back, radius, size| Place {
        part,
        node,
        at: Vec2::new(right, back),
        radius,
        size,
    };
    let (left, right) = (Part::Wing(Side::Left), Part::Wing(Side::Right));
    match aircraft {
        Aircraft::F14 => vec![
            place(Part::Hull, "body", 0.0, 2.2, 2.2, 0.8),
            place(Part::Engine(0), "body", -1.4, 5.6, 1.9, 1.0),
            place(Part::Engine(1), "body", 1.4, 5.6, 1.9, 1.0),
            place(left, "wing_l", -5.6, 1.3, 2.0, 0.7),
            place(right, "wing_r", 5.6, 1.3, 2.0, 0.7),
            place(Part::ControlSurfaces, "stab_l", -3.4, 6.2, 1.6, 0.5),
            place(Part::ControlSurfaces, "stab_r", 3.4, 6.2, 1.6, 0.0),
            place(Part::FuelSystem, "body", 1.3, -0.6, 1.5, 0.8),
            place(Part::Avionics, "body", 0.0, -8.9, 1.0, 0.35),
            place(Part::WeaponSystem, "body", -0.7, -5.4, 0.9, 0.35),
        ],
        Aircraft::F16 => vec![
            place(Part::Hull, "body", 0.0, 1.0, 1.5, 0.7),
            // Beside the fin, which stands on the engine.
            place(Part::Engine(0), "body", 0.2, 4.9, 1.4, 0.9),
            place(left, "body", -2.9, 0.6, 1.4, 0.6),
            place(right, "body", 2.9, 0.6, 1.4, 0.6),
            place(Part::ControlSurfaces, "stab_l", -2.0, 4.9, 1.1, 0.45),
            place(Part::ControlSurfaces, "stab_r", 2.0, 4.9, 1.1, 0.0),
            place(Part::FuelSystem, "body", 0.6, -0.9, 1.0, 0.7),
            place(Part::Avionics, "body", 0.0, -6.8, 0.8, 0.3),
            place(Part::WeaponSystem, "body", -0.6, -3.3, 0.7, 0.3),
        ],
    }
}

/// The soot of one part on one aircraft, hidden as long as the part is as new, and where its smoke begins. It
/// belongs to the model and is there from the beginning, so damage neither adds nor removes any entity here.
#[derive(Component)]
pub struct Mark {
    jet: Entity,
    part: Part,
    /// On top of the surface, seen from the node that carries the mark.
    at: Vec3,
    size: f32,
}

/// Shared by all aircraft. No material is ever changed for one of them.
#[derive(Resource, Default)]
pub struct WearAssets {
    /// Soot of a damaged part, and of a critical or failed one.
    soot: [Handle<StandardMaterial>; 2],
    smoke: Handle<PuffMaterial>,
    black_smoke: Handle<PuffMaterial>,
    mist: Handle<PuffMaterial>,
    fire: Handle<PuffMaterial>,
    /// The shape of the soot at each place of a model, and where its surface is. Made once for each model.
    shapes: HashMap<(&'static str, usize), (Handle<Mesh>, Vec3)>,
}

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut puffs: ResMut<Assets<PuffMaterial>>,
    noise: Res<NoiseTexture>,
) {
    let mut soot = |burnt: bool| {
        materials.add(StandardMaterial {
            base_color_texture: Some(textures::soot(&mut images, burnt)),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            // It lies on the surface, and has to win against it far away as well.
            depth_bias: 60.0,
            ..default()
        })
    };
    let mut puff = |lit: Vec3, shade: Vec3| {
        puffs.add(PuffMaterial {
            settings: PuffSettings::new(lit, shade, 1.0),
            noise: noise.0.clone(),
        })
    };
    commands.insert_resource(WearAssets {
        soot: [soot(false), soot(true)],
        smoke: puff(Vec3::new(0.86, 0.85, 0.84), Vec3::new(0.34, 0.35, 0.37)),
        black_smoke: puff(Vec3::new(0.24, 0.22, 0.20), Vec3::new(0.035, 0.035, 0.04)),
        mist: puff(Vec3::splat(1.05), Vec3::new(0.62, 0.72, 0.80)),
        fire: puff(Vec3::new(20.0, 8.5, 2.0), Vec3::new(7.0, 1.6, 0.25)),
        shapes: default(),
    });
}

/// Puts the marks on a model that has just been loaded: that of the player, of an enemy or of a target.
pub fn fit(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    flown: Res<Aircraft>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    nodes: Query<(&Name, Option<&Children>)>,
    transforms: Query<&Transform>,
    bodies: Query<&Mesh3d>,
    aircraft: Query<Has<Player>, With<DamageState>>,
    mut assets: ResMut<WearAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    // A motionless target is its own model.
    let above = parents.get(ready.entity).map(ChildOf::parent);
    let jets = [Ok(ready.entity), above].into_iter().flatten();
    let Some((jet, player)) = jets
        .filter_map(|jet| Some((jet, aircraft.get(jet).ok()?)))
        .next()
    else {
        return;
    };
    // The place in the model as it is in the file, before anything has moved.
    let in_model = |entity: Entity| {
        let (mut all, mut at) = (Mat4::IDENTITY, entity);
        while at != ready.entity {
            all = transforms.get(at).map_or(Mat4::IDENTITY, |t| t.to_matrix()) * all;
            match parents.get(at) {
                Ok(parent) => at = parent.parent(),
                Err(_) => break,
            }
        }
        all
    };
    let kind = aircraft::kind(player, *flown);
    for (i, place) in places(kind).into_iter().enumerate() {
        let mut found = children.iter_descendants(ready.entity);
        let Some(node) = found.find(|node| {
            let name = nodes.get(*node).map(|(name, _)| name.as_str());
            name == Ok(place.node)
        }) else {
            // `aircraft::rig` has already reported it.
            continue;
        };
        let mirror = if i % 2 == 0 { 1.0 } else { -1.0 };
        let known = assets.shapes.get(&(kind.id(), i)).cloned();
        let Some((shape, at)) = known.or_else(|| {
            let surfaces: Vec<_> = nodes
                .get(node)
                .ok()?
                .1?
                .iter()
                .filter_map(|surface| {
                    let mesh = meshes.get(bodies.get(surface).ok()?)?;
                    Some((mesh, in_model(surface)))
                })
                .collect();
            let (shape, at) = soot(&surfaces, in_model(node).inverse(), &place, mirror)?;
            let shape = (meshes.add(shape), at);
            assets.shapes.insert((kind.id(), i), shape.clone());
            Some(shape)
        }) else {
            warn!(
                "{}: no surface for the soot of {}",
                kind.model(),
                place.part
            );
            continue;
        };
        commands.entity(node).with_child((
            Mark {
                jet,
                part: place.part,
                at,
                size: place.size,
            },
            Mesh3d(shape),
            MeshMaterial3d(assets.soot[0].clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

/// Soot follows the real surface: the triangles around the place, a little above themselves, with the picture
/// projected from above. The point is the top of the surface at the place itself.
fn soot(
    surfaces: &[(&Mesh, Mat4)],
    to_node: Mat4,
    place: &Place,
    mirror: f32,
) -> Option<(Mesh, Vec3)> {
    /// Metres above the paint.
    const ABOVE: f32 = 0.02;
    let (mut positions, mut uvs, mut colors) = (vec![], vec![], vec![]);
    let mut top: Option<f32> = None;
    for (mesh, to_model) in surfaces {
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
        let normals = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)?.as_float3()?;
        let corners: Vec<usize> = mesh.indices()?.iter().collect();
        for corners in corners.as_chunks::<3>().0 {
            let at = corners.map(|i| to_model.transform_point3(Vec3::from_array(points[i])));
            let flat = at.map(|p| p.xz() - place.at);
            let (low, high) = (
                flat[0].min(flat[1]).min(flat[2]),
                flat[0].max(flat[1]).max(flat[2]),
            );
            if low.max_element() > place.radius
                || high.min_element() < -place.radius
                || low.cmpgt(Vec2::splat(place.radius)).any()
                || high.cmplt(Vec2::splat(-place.radius)).any()
            {
                continue;
            }
            if let Some(height) = height_at_origin(flat, at.map(|p| p.y)) {
                top = Some(top.map_or(height, |top: f32| top.max(height)));
            }
            for (i, (at, flat)) in corners.iter().zip(at.into_iter().zip(flat)) {
                let normal = to_model.transform_vector3(Vec3::from_array(normals[*i]));
                let normal = normal.normalize_or(Vec3::Y);
                let place_of = to_node.transform_point3(at + normal * ABOVE);
                positions.push(place_of.to_array());
                // Every second place shows the picture the other way round.
                let uv = flat * Vec2::new(mirror, 1.0) / place.radius;
                uvs.push((uv * 0.5 + 0.5).to_array());
                // Seen from above it would be drawn out into stripes on steep sides.
                let steep = ((normal.y.abs() - 0.12) / 0.4).clamp(0.0, 1.0);
                colors.push([1.0, 1.0, 1.0, steep]);
            }
        }
    }
    let top = Vec3::new(place.at.x, top?, place.at.y);
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    let indices = (0..positions.len() as u32).collect();
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices));
    Some((mesh, to_node.transform_point3(top)))
}

/// The height of a triangle above the origin, `None` if it does not lie there.
fn height_at_origin(flat: [Vec2; 3], heights: [f32; 3]) -> Option<f32> {
    let [a, b, c] = flat;
    let area = (b - a).perp_dot(c - a);
    let shares = [b.perp_dot(c), c.perp_dot(a), a.perp_dot(b)].map(|share| share / area);
    let inside = area.abs() > 1e-9 && shares.iter().all(|share| *share >= 0.0);
    inside.then(|| shares.iter().zip(heights).map(|(s, h)| s * h).sum())
}

/// Soot appears and grows darker with the condition of its part, and a flap of a failed wing is gone.
pub fn show(
    state: Res<State<GameState>>,
    tuning: Res<Tuning>,
    assets: Res<WearAssets>,
    jets: Query<&DamageState>,
    mut marks: Query<(
        &Mark,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
    mut surfaces: Query<(&aircraft::Part, &mut Visibility), Without<Mark>>,
) {
    let condition = |jet: Entity, part: Part| {
        let damage = jets.get(jet).ok()?;
        damage.condition(part, &tuning.combat)
    };
    let seen = |seen: bool| match seen {
        true => Visibility::Inherited,
        false => Visibility::Hidden,
    };
    // Drawn once behind the title, so that the graphics card is ready for it at the first hit.
    let loading = *state.get() == GameState::Loading;
    for (mark, mut visibility, mut material) in &mut marks {
        let condition = condition(mark.jet, mark.part).unwrap_or(Condition::Healthy);
        visibility.set_if_neq(seen(loading || condition >= Condition::Damaged));
        let soot = &assets.soot[usize::from(condition >= Condition::Critical)];
        if material.0 != *soot {
            material.0 = soot.clone();
        }
    }
    for (surface, mut visibility) in &mut surfaces {
        if let Some(part) = surface.lost_with() {
            let lost = condition(surface.jet(), part) == Some(Condition::Failed);
            visibility.set_if_neq(seen(!lost));
        }
    }
}

// ------------------------------------------------------------------------------------------------
// Smoke, fire, sparks

/// In the order of their importance.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Fire,
    BlackSmoke,
    /// Leaking fuel. Pale, so that it is not mistaken for smoke.
    Mist,
    Sparks,
    Smoke,
}

/// How the puffs of a plume live. Lengths in metres, for a `Mark::size` of 1.
struct Look {
    life: f32,
    /// At the beginning and at the end.
    radius: (f32, f32),
    opacity: f32,
    /// How quickly a puff falls behind the aircraft, share per second.
    drag: f32,
    /// Metres per second: upwards in the end, and to all sides at the beginning.
    rise: f32,
    spread: f32,
    /// Smallest radius as a share of the distance, so that it is seen from far away.
    least: f32,
}

impl Kind {
    fn look(self) -> Look {
        let look = |life, radius, opacity, drag, rise, spread, least| Look {
            life,
            radius,
            opacity,
            drag,
            rise,
            spread,
            least,
        };
        match self {
            Kind::Fire => look(0.26, (0.75, 0.30), 1.0, 0.8, 2.0, 1.5, 0.0022),
            Kind::BlackSmoke => look(1.4, (0.8, 4.2), 0.9, 1.5, 4.0, 1.5, 0.0032),
            Kind::Mist => look(0.8, (0.5, 2.0), 0.6, 1.5, -2.0, 0.5, 0.0016),
            Kind::Sparks => look(0.40, (0.24, 0.10), 1.0, 1.2, -6.0, 14.0, 0.0018),
            Kind::Smoke => look(1.1, (0.6, 3.0), 0.75, 1.5, 3.0, 1.2, 0.0026),
        }
    }

    /// Whether something else could be lost behind it. Fire and sparks stay close to their aircraft.
    fn hides(self) -> bool {
        !matches!(self, Kind::Fire | Kind::Sparks)
    }
}

/// What an aircraft in this state gives off, the most important first.
fn signs(damage: &DamageState, t: &CombatTuning) -> Vec<(Part, Kind)> {
    let mut all = Vec::new();
    // An aircraft that is lost explodes instead.
    for (part, left) in damage.parts().filter(|_| damage.alive()) {
        let condition = Condition::of(left, t);
        let burns = matches!(part, Part::Engine(_) | Part::Wing(_));
        if part == Part::FuelSystem && t.leak_time > 0.0 {
            // Nothing leaks from an empty tank.
            let leaking = damage.fuel_time(t).is_some_and(|left| left > 0.0);
            all.extend(leaking.then_some((part, Kind::Mist)));
        } else if condition == Condition::Failed && burns {
            all.extend([(part, Kind::Fire), (part, Kind::BlackSmoke)]);
        } else if condition == Condition::Failed {
            all.extend([(part, Kind::Sparks), (part, Kind::Smoke)]);
        } else if condition == Condition::Critical {
            all.push((part, Kind::Smoke));
        }
    }
    all.sort_by_key(|(_, kind)| *kind as u8);
    all
}

/// First the most important of every aircraft, then the second one of each, up to the limits. Only changes
/// if the damage does, so nothing flickers between two aircraft.
fn choose<T: Copy>(aircraft: &[Vec<T>], budget: Budget) -> Vec<T> {
    let ranks = 0..budget.each;
    let all = ranks.flat_map(|rank| aircraft.iter().filter_map(move |signs| signs.get(rank)));
    all.copied().take(budget.all).collect()
}

struct Puff {
    position: Vec3,
    velocity: Vec3,
    /// 0 to 1.
    age: f32,
    /// Its own look.
    random: f32,
}

/// Smoke, fire or sparks of one part, one mesh in world space. It ends by itself soon after its reason.
#[derive(Component)]
pub struct Plume {
    jet: Entity,
    mark: Entity,
    kind: Kind,
    size: f32,
    /// The newest first.
    puffs: VecDeque<Puff>,
    /// Seconds since it has begun, and since the last puff.
    time: f32,
    waited: f32,
    /// Where the last frame has left off.
    last: Option<Vec3>,
    random: Random,
}

impl Plume {
    pub fn puffs(&self) -> usize {
        self.puffs.len()
    }

    /// `source` is where it comes from and how fast that moves, `None` when it has ended. The puffs are spread
    /// evenly over the way since the last frame, so the frame rate does not matter.
    fn advance(&mut self, dt: f32, source: Option<(Vec3, Vec3)>, budget: Budget) {
        let (look, most) = (self.kind.look(), budget.puffs);
        let life = look.life * budget.life;
        for puff in &mut self.puffs {
            puff.age += dt / life;
            puff.travel(&look, dt);
        }
        while self.puffs.back().is_some_and(|puff| puff.age >= 1.0) {
            self.puffs.pop_back();
        }
        let Some((position, velocity)) = source else {
            self.last = None;
            return;
        };
        // Nobody flies that far in a frame: it has been put somewhere else.
        let near = |last: &Vec3| last.distance(position) < 2.0 * velocity.length() * dt + 30.0;
        let last = self.last.filter(near).unwrap_or(position);
        self.last = Some(position);
        // Nothing new in a pause.
        if dt <= 0.0 {
            return;
        }
        let pause = life / most as f32;
        self.time += dt;
        self.waited = (self.waited + dt).min(dt + pause);
        let seed = (self.mark.to_bits() % 97) as f32;
        while self.waited >= pause {
            self.waited -= pause;
            let ago = self.waited;
            let mut any = || self.random.range(-1.0..1.0);
            let aside = Vec3::new(any(), any(), any()) * look.spread;
            let random = self.random.unit();
            // Sparks come in bursts.
            if self.kind == Kind::Sparks && noise(Vec2::new(self.time * 4.0, seed)) < 0.0 {
                continue;
            }
            let mut puff = Puff {
                position: position.lerp(last, (ago / dt).min(1.0)),
                velocity: velocity + aside,
                age: ago / life,
                random,
            };
            puff.travel(&look, ago);
            if self.puffs.len() == most {
                self.puffs.pop_back();
            }
            self.puffs.push_front(puff);
        }
    }

    /// Position, radius and opacity of every puff, seen from `eye`.
    fn drawn(&self, eye: Vec3) -> Vec<(Vec3, f32, f32)> {
        let look = self.kind.look();
        let radius = |puff: &Puff| {
            // Opens quickly at first.
            let grown = 1.0 - (1.0 - puff.age).powi(2);
            let own = look.radius.0.lerp(look.radius.1, grown) * self.size.max(0.5);
            own.max(look.least * puff.position.distance(eye))
        };
        let all: Vec<_> = self.puffs.iter().map(|p| (p.position, radius(p))).collect();
        let drawn = self
            .puffs
            .iter()
            .zip(&all)
            .map(|(puff, &(position, radius))| {
                let fade = (1.0 - puff.age).powf(1.3) * (puff.age * 14.0 + 0.3).min(1.0);
                let mut opacity = look.opacity * fade;
                if self.kind.hides() {
                    let most = 1.0 - (1.0 - COVER).powf(1.0 / behind(position, radius, eye, &all));
                    opacity = opacity.min(most);
                }
                (position, radius, opacity)
            });
        drawn.collect()
    }
}

/// How many of these puffs can cover the same point as this one, itself included. Many thin puffs behind each
/// other are as thick as a wall, and along the plume they all are. So the more there are, the thinner each one
/// is, and all together never hide more than `COVER`.
fn behind(position: Vec3, radius: f32, eye: Vec3, all: &[(Vec3, f32)]) -> f32 {
    let (sight, distance) = (position - eye).normalize_and_length();
    let touching = all.iter().filter(|&&(at, other)| {
        let depth = (at - eye).dot(sight);
        // What a puff can hide grows with the distance.
        let reach = other + radius * depth / distance.max(1.0);
        depth > 0.0 && (at - eye).cross(sight).length() < reach
    });
    touching.count().max(1) as f32
}

impl Puff {
    /// Exact for any time step.
    fn travel(&mut self, look: &Look, dt: f32) {
        let left = (-look.drag * dt).exp();
        let end = Vec3::Y * look.rise;
        self.position += end * dt + (self.velocity - end) * (1.0 - left) / look.drag;
        self.velocity = end + (self.velocity - end) * left;
    }
}

/// Lets every aircraft smoke and burn as its state says, within the limits.
pub fn smoke(
    mut commands: Commands,
    time: Res<Time>,
    tuning: Res<Tuning>,
    assets: Res<WearAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    camera: Single<Entity, With<Rig>>,
    jets: Query<(Entity, &DamageState, Option<&Shown>, Has<Player>)>,
    marks: Query<(Entity, &Mark)>,
    mut plumes: Query<(Entity, &mut Plume, &Mesh3d)>,
    mut transforms: ParamSet<(TransformHelper, Query<&mut Transform>)>,
) {
    let budget = Budget::of(tuning.graphics.damage_effects);
    // The player first, and always in the same order.
    let mut order: Vec<_> = jets.iter().collect();
    order.sort_by_key(|(jet, .., player)| (!player, *jet));
    let wanted: Vec<Vec<_>> = order
        .iter()
        .map(|(jet, damage, ..)| {
            let signs = signs(damage, &tuning.combat).into_iter();
            let signs = signs.filter_map(|(part, kind)| {
                let mut marks = marks.iter();
                let found = marks
                    .find(|(_, mark)| mark.jet == *jet && mark.part == part && mark.size > 0.0);
                Some((found?.0, kind))
            });
            signs.collect()
        })
        .collect();
    let mut missing = choose(&wanted, budget);

    let eye = transforms
        .p1()
        .get(*camera)
        .map_or(Vec3::ZERO, |t| t.translation);
    let mut there: Vec<Entity> = Vec::new();
    for (entity, mut plume, mesh) in &mut plumes {
        let reason = missing
            .iter()
            .position(|sign| *sign == (plume.mark, plume.kind));
        let source = reason.and_then(|i| {
            missing.swap_remove(i);
            let (_, mark) = marks.get(plume.mark).ok()?;
            // Not the stored global transform, which is one frame old.
            let place = transforms.p0().compute_global_transform(plume.mark).ok()?;
            let (_, _, flight, _) = jets.get(plume.jet).ok()?;
            let velocity = flight.map_or(Vec3::ZERO, |flight| flight.velocity());
            Some((place.transform_point(mark.at), velocity))
        });
        plume.advance(time.delta_secs(), source, budget);
        if source.is_none() && plume.puffs.is_empty() {
            commands.entity(entity).despawn();
            continue;
        }
        there.push(plume.jet);
        // The entity goes along, so that it is sorted correctly among everything transparent. Between two bursts
        // of sparks there is nothing, and that has to be drawn as well.
        let newest = plume.puffs.front().map(|puff| puff.position);
        let origin = newest.or(plume.last).unwrap_or_default();
        if let Ok(mut place) = transforms.p1().get_mut(entity) {
            place.translation = origin;
        }
        if let Some(mut mesh) = meshes.get_mut(mesh) {
            write(&mut mesh, &plume, origin, eye);
        }
    }

    // What is just fading away counts as well, so the limits hold at any time.
    for (mark, kind) in missing {
        let Ok((_, &Mark { jet, size, .. })) = marks.get(mark) else {
            continue;
        };
        let own = there.iter().filter(|other| **other == jet).count();
        if there.len() >= budget.all || own >= budget.each {
            continue;
        }
        there.push(jet);
        let material = match kind {
            Kind::Fire | Kind::Sparks => &assets.fire,
            Kind::BlackSmoke => &assets.black_smoke,
            Kind::Mist => &assets.mist,
            Kind::Smoke => &assets.smoke,
        };
        commands.spawn((
            Plume {
                jet,
                mark,
                kind,
                size,
                puffs: VecDeque::new(),
                time: 0.0,
                waited: 0.0,
                last: None,
                random: Random::new(mark.to_bits() ^ kind as u64),
            },
            Mesh3d(meshes.add(puff_mesh(&vec![
                (Vec3::ZERO, 0.0, 0.0, 0.0, 0.0);
                budget.puffs
            ]))),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            NotShadowCaster,
            NoFrustumCulling,
        ));
    }
}

/// The format is that of `puff_mesh`. Puffs that are not there have no size and are not drawn.
fn write(mesh: &mut Mesh, plume: &Plume, origin: Vec3, eye: Vec3) {
    let count = mesh.count_vertices();
    let (mut positions, mut colors) = (Vec::with_capacity(count), Vec::with_capacity(count));
    for (puff, (position, radius, opacity)) in plume.puffs.iter().zip(plume.drawn(eye)) {
        positions.extend([(position - origin).to_array(); 4]);
        colors.extend([[radius, puff.random, 0.5, opacity]; 4]);
    }
    positions.resize(count, [0.0; 3]);
    colors.resize(count, [0.0; 4]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
}

// ------------------------------------------------------------------------------------------------
// Pieces

/// Something that has come off. It is a `Blast` of the effects, which moves and removes it.
#[derive(Component)]
pub struct Piece;

/// A few pieces fly off when a part becomes critical, more when it fails.
pub fn shed(
    mut commands: Commands,
    tuning: Res<Tuning>,
    effects: Res<EffectAssets>,
    mut changes: MessageReader<ConditionChanged>,
    places: TransformHelper,
    camera: Single<Entity, With<Rig>>,
    jets: Query<Option<&Shown>, With<DamageState>>,
    marks: Query<(Entity, &Mark)>,
    pieces: Query<(), With<Piece>>,
) {
    let budget = Budget::of(tuning.graphics.damage_effects);
    let mut room = budget.pieces.saturating_sub(pieces.iter().count());
    let place = |entity| places.compute_global_transform(entity).ok();
    for change in changes.read().filter(|change| change.to > change.from) {
        let count = match change.to {
            Condition::Failed => 7,
            Condition::Critical => 3,
            _ => 0,
        };
        // Whoever is gone by now has exploded.
        let (Ok(flight), Some(jet)) = (jets.get(change.target), place(change.target)) else {
            continue;
        };
        let mut marks = marks.iter();
        let mark = marks.find(|(_, m)| m.jet == change.target && m.part == change.part);
        let position = mark
            .and_then(|(entity, mark)| Some(place(entity)?.transform_point(mark.at)))
            .unwrap_or(jet.translation());
        let velocity = flight.map_or(Vec3::ZERO, |flight| flight.velocity());
        // Far away they are drawn larger, like flares.
        let eye = place(*camera).map_or(position, |eye| eye.translation());
        let size = (position.distance(eye) / 160.0).max(1.0);
        let mut random = Random::new(u64::from(position.x.to_bits()) ^ change.target.to_bits());
        for _ in 0..count.min(room) {
            commands.spawn((Piece, effects.piece(position, velocity, size, &mut random)));
        }
        room -= count.min(room);
    }
}

#[cfg(test)]
mod tests {
    use bevy::{ecs::system::RunSystemOnce, mesh::VertexAttributeValues};

    use super::*;
    use crate::{
        aircraft::tests::game,
        cannon::Shot,
        combat::tests::{Fight, PLACE},
        config::asset_dir,
        damage::Spot,
        decoy::Decoy,
        encounter::{Encounter, Profile},
        enemy::{self, Squadron},
        flight::FlightState,
        landmarks,
        missile::Missile,
        sound::Voice,
    };
    use Condition::*;

    const FULL: u32 = 2;

    fn damaged(engines: u32, all: &[(Part, f32)]) -> DamageState {
        let mut damage = DamageState::new(engines, 100.0);
        for &(part, amount) in all {
            damage.take(Spot::Only(part), |p| p, amount, 1.0);
        }
        damage
    }

    // --------------------------------------------------------------------------------------------
    // What is shown

    #[test]
    fn every_condition_has_its_own_sign() {
        let t = Tuning::default().combat;
        let show = |all: &[(Part, f32)]| signs(&damaged(2, all), &t);
        assert_eq!(show(&[]), []);
        let every: Vec<_> = damaged(2, &[]).parts().map(|(part, _)| part).collect();
        for part in every {
            assert_eq!(show(&[(part, 40.0)]), [], "{part}: only soot");
            let critical = show(&[(part, 70.0)]);
            let failed = show(&[(part, 100.0)]);
            let (one, more) = match part {
                Part::Hull => (Kind::Smoke, vec![]),
                Part::FuelSystem => (Kind::Mist, vec![Kind::Mist]),
                Part::Engine(_) | Part::Wing(_) => {
                    (Kind::Smoke, vec![Kind::Fire, Kind::BlackSmoke])
                }
                _ => (Kind::Smoke, vec![Kind::Sparks, Kind::Smoke]),
            };
            assert_eq!(critical, [(part, one)]);
            assert_eq!(
                failed,
                more.into_iter().map(|k| (part, k)).collect::<Vec<_>>()
            );
        }
        // The fires first, whatever else there is, and nothing from an aircraft that is lost.
        let all = [
            (Part::Avionics, 100.0),
            (Part::FuelSystem, 100.0),
            (Part::Engine(1), 100.0),
        ];
        let kinds: Vec<_> = show(&all).into_iter().map(|(_, kind)| kind).collect();
        assert_eq!(
            kinds,
            [
                Kind::Fire,
                Kind::BlackSmoke,
                Kind::Mist,
                Kind::Sparks,
                Kind::Smoke
            ]
        );
        assert_eq!(show(&[&all[..], &[(Part::Hull, 100.0)]].concat()), []);
    }

    #[test]
    fn an_empty_tank_does_not_leak_and_without_a_leak_it_only_smokes() {
        let mut t = Tuning::default().combat;
        let mut damage = damaged(1, &[(Part::FuelSystem, 70.0)]);
        assert_eq!(signs(&damage, &t), [(Part::FuelSystem, Kind::Mist)]);
        damage.leak(t.leak_time + 1.0);
        assert_eq!(signs(&damage, &t), []);
        t.leak_time = 0.0;
        assert_eq!(signs(&damage, &t), [(Part::FuelSystem, Kind::Smoke)]);
    }

    #[test]
    fn the_limits_are_shared_out_fairly() {
        for level in [1, FULL] {
            let budget = Budget::of(level);
            let jets: Vec<Vec<_>> = (0..9)
                .map(|jet| (0..7).map(|i| (jet, i)).collect())
                .collect();
            for count in 0..=jets.len() {
                let chosen = choose(&jets[..count], budget);
                assert_eq!(chosen.len(), budget.all.min(count * budget.each));
                // Everybody gets the first one before anybody gets the second one.
                let ranks: Vec<_> = chosen.iter().map(|(_, rank)| *rank).collect();
                assert!(ranks.is_sorted() && ranks.iter().all(|rank| *rank < budget.each));
            }
        }
        let (low, full) = (Budget::of(1), Budget::of(FULL));
        assert!(low.each < full.each && low.all < full.all);
        assert!(low.puffs < full.puffs && low.pieces < full.pieces && low.life < full.life);
    }

    // --------------------------------------------------------------------------------------------
    // Plumes

    fn plume(kind: Kind) -> Plume {
        Plume {
            jet: Entity::PLACEHOLDER,
            mark: Entity::PLACEHOLDER,
            kind,
            size: 1.0,
            puffs: VecDeque::new(),
            time: 0.0,
            waited: 0.0,
            last: None,
            random: Random::new(1),
        }
    }

    const KINDS: [Kind; 5] = [
        Kind::Fire,
        Kind::BlackSmoke,
        Kind::Mist,
        Kind::Sparks,
        Kind::Smoke,
    ];

    /// Behind an aircraft that flies north from the origin, after some seconds.
    fn flown(kind: Kind, speed: f32, fps: f32, seconds: f32, budget: Budget) -> (Plume, Vec3) {
        let (mut plume, velocity) = (plume(kind), Vec3::NEG_Z * speed);
        let mut place = Vec3::ZERO;
        plume.advance(0.0, Some((place, velocity)), budget);
        for _ in 0..(seconds * fps).round() as usize {
            place += velocity / fps;
            plume.advance(1.0 / fps, Some((place, velocity)), budget);
            assert!(plume.puffs.len() <= budget.puffs);
        }
        (plume, place)
    }

    #[test]
    fn a_plume_looks_the_same_at_any_frame_rate_and_ends_by_itself() {
        for (kind, budget) in KINDS
            .iter()
            .flat_map(|k| [1, 2].map(|l| (*k, Budget::of(l))))
        {
            let look = kind.look();
            let reach = |fps: f32| {
                let (plume, place) = flown(kind, 190.0, fps, 5.0, budget);
                let far = plume.puffs.iter().map(|puff| puff.position.distance(place));
                (plume.puffs.len(), far.fold(0.0, f32::max))
            };
            let (count, far) = reach(60.0);
            for fps in [8.0, 30.0, 240.0] {
                let (other, distance) = reach(fps);
                // Sparks come in bursts, which are not the same ones.
                if kind != Kind::Sparks {
                    assert!(
                        count.abs_diff(other) <= 2,
                        "{kind:?} {fps}: {count} {other}"
                    );
                    assert!((distance / far - 1.0).abs() < 0.15, "{kind:?} {fps}");
                }
            }
            assert!(
                far < 190.0 * look.life * budget.life + 10.0,
                "{kind:?}: {far}"
            );

            let (mut plume, _) = flown(kind, 190.0, 60.0, 5.0, budget);
            let frames = (look.life * budget.life * 60.0) as usize + 2;
            (0..frames).for_each(|_| plume.advance(1.0 / 60.0, None, budget));
            assert_eq!(plume.puffs(), 0, "{kind:?}");
        }
    }

    #[test]
    fn a_pause_adds_nothing_and_a_jump_leaves_no_line() {
        let budget = Budget::of(FULL);
        let (mut plume, place) = flown(Kind::Smoke, 190.0, 60.0, 3.0, budget);
        let before: Vec<_> = plume.puffs.iter().map(|p| (p.position, p.age)).collect();
        for _ in 0..100 {
            plume.advance(0.0, Some((place, Vec3::NEG_Z * 190.0)), budget);
        }
        let after: Vec<_> = plume.puffs.iter().map(|p| (p.position, p.age)).collect();
        assert_eq!(before, after);

        let there = place + Vec3::X * 4000.0;
        plume.advance(1.0 / 8.0, Some((there, Vec3::NEG_Z * 190.0)), budget);
        let lost = plume.puffs.iter().filter(|puff| {
            puff.position.distance(place) > 400.0 && puff.position.distance(there) > 60.0
        });
        assert_eq!(lost.count(), 0, "nothing in between");
    }

    #[test]
    fn nobody_is_hidden_behind_smoke() {
        for (kind, level) in [Kind::Smoke, Kind::BlackSmoke, Kind::Mist]
            .into_iter()
            .flat_map(|kind| [(kind, 1), (kind, FULL)])
        {
            for speed in [0.0, 115.0, 190.0, 400.0] {
                let (plume, place) = flown(kind, speed, 60.0, 4.0, Budget::of(level));
                // From behind, from the side, from above, from ahead, near and far, and nearly along it.
                for from in [
                    Vec3::Z,
                    Vec3::new(0.02, 0.01, 1.0),
                    Vec3::new(0.0, 0.3, 1.0),
                    Vec3::new(0.1, 0.05, 1.0),
                    Vec3::X,
                    Vec3::Y,
                    Vec3::NEG_Z,
                ] {
                    for distance in [250.0, 900.0, 3000.0] {
                        let eye = place + from.normalize() * distance;
                        let puffs = plume.drawn(eye);
                        // Lines of sight to the aircraft and to many points around it.
                        for aim in (0..60).map(|i| {
                            let out = Vec2::from_angle(i as f32) * (i as f32 * 0.6);
                            place + out.extend(i as f32 * 2.0)
                        }) {
                            let line = (aim - eye).normalize();
                            let clear: f32 = puffs
                                .iter()
                                .filter(|(at, radius, _)| {
                                    let way = *at - eye;
                                    way.dot(line) > 0.0 && way.cross(line).length() < *radius
                                })
                                .map(|(.., opacity)| 1.0 - opacity)
                                .product();
                            assert!(
                                clear > 0.98 * (1.0 - COVER),
                                "{kind:?} {speed} m/s from {from}, {distance} m: {clear}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn smoke_of_a_distant_aircraft_is_still_seen() {
        let (plume, place) = flown(Kind::BlackSmoke, 190.0, 60.0, 4.0, Budget::of(FULL));
        for distance in [100.0, 2000.0, 5000.0] {
            let eye = place + Vec3::X * distance;
            let widest = plume.drawn(eye).iter().map(|p| p.1).fold(0.0, f32::max);
            // At 1080 lines and 45 degrees a metre has 1300 pixels at a distance of one metre.
            assert!(2.0 * widest / distance * 1300.0 > 6.0, "{distance}");
        }
    }

    // --------------------------------------------------------------------------------------------
    // The whole game

    /// The game with marks on all aircraft, as if their models had been loaded at once. They lie at the
    /// origin of each aircraft.
    fn marked(mut fight: Fight) -> Fight {
        fn mark(commands: &mut Commands, jet: Entity, aircraft: Aircraft) {
            for place in places(aircraft) {
                commands.entity(jet).with_child((
                    Mark {
                        jet,
                        part: place.part,
                        at: Vec3::ZERO,
                        size: place.size,
                    },
                    MeshMaterial3d::<StandardMaterial>::default(),
                    Transform::default(),
                    Visibility::Hidden,
                ));
            }
        }
        let app = &mut fight.game.app;
        app.add_observer(
            |new: On<Add<WorldAssetRoot>>, parents: Query<&ChildOf>, mut commands: Commands| {
                let jet = parents.get(new.entity).map_or(new.entity, ChildOf::parent);
                mark(&mut commands, jet, enemy::AIRCRAFT);
            },
        );
        let (player, own) = (fight.player, *app.world().resource::<Aircraft>());
        let add = move |mut commands: Commands| mark(&mut commands, player, own);
        app.world_mut().run_system_once(add).unwrap();
        fight.game.tap(KeyCode::KeyR);
        fight.game.frames(2);
        fight
    }

    impl Fight {
        fn plumes_of(&mut self, jet: Entity) -> Vec<Kind> {
            let world = self.game.app.world_mut();
            let mut plumes = world.query::<&Plume>();
            let own = plumes.iter(world).filter(|plume| plume.jet == jet);
            let mut kinds: Vec<_> = own.map(|plume| plume.kind).collect();
            kinds.sort_by_key(|kind| *kind as u8);
            kinds
        }

        /// Everything within the limits, whoever it belongs to.
        fn assert_within(&mut self, budget: Budget) {
            let pieces = self.count::<Piece>();
            assert!(pieces <= budget.pieces, "{pieces} pieces");
            let world = self.game.app.world_mut();
            let mut each: HashMap<Entity, usize> = HashMap::new();
            let mut plumes = world.query::<(&Plume, &Mesh3d)>();
            for (plume, mesh) in plumes.iter(world) {
                *each.entry(plume.jet).or_default() += 1;
                assert!(plume.puffs() <= budget.puffs);
                // Exactly these are drawn, and nothing is left of the frame before.
                let mesh = world.resource::<Assets<Mesh>>().get(mesh).unwrap();
                let Some(VertexAttributeValues::Float32x4(data)) =
                    mesh.attribute(Mesh::ATTRIBUTE_COLOR)
                else {
                    panic!("no puffs");
                };
                assert_eq!(data.len(), 4 * budget.puffs);
                let drawn = data.iter().filter(|puff| puff[0] > 0.0).count();
                assert_eq!(drawn, 4 * plume.puffs(), "{:?}", plume.kind);
            }
            let all: usize = each.values().sum();
            assert!(all <= budget.all, "{all} plumes");
            assert!(each.values().all(|own| *own <= budget.each), "{each:?}");
        }
    }

    const PARTS: [Part; 8] = [
        Part::Engine(0),
        Part::Engine(1),
        Part::Wing(Side::Left),
        Part::Wing(Side::Right),
        Part::ControlSurfaces,
        Part::FuelSystem,
        Part::Avionics,
        Part::WeaponSystem,
    ];

    #[test]
    fn each_step_of_an_engine_is_seen_and_a_restart_clears_it() {
        for fps in [8.0, 60.0, 240.0] {
            let mut fight = marked(Fight::new());
            fight.game.fps = fps;
            let (player, enemy) = (fight.player, fight.enemy());
            let entities = fight.game.entities();
            fight.strike(player, Part::Engine(1), 40.0);
            fight.game.fly(0.5);
            assert_eq!(fight.plumes_of(player), []);
            assert_eq!(fight.count::<Piece>(), 0, "nothing breaks off yet");
            fight.strike(player, Part::Engine(1), 30.0);
            fight.game.fly(0.5);
            assert_eq!(fight.plumes_of(player), [Kind::Smoke]);
            assert_eq!(fight.count::<Piece>(), 3);
            fight.strike(player, Part::Engine(1), 100.0);
            fight.game.fly(3.0);
            assert_eq!(fight.plumes_of(player), [Kind::Fire, Kind::BlackSmoke]);
            assert_eq!(fight.count::<Piece>(), 0, "they are gone soon");
            assert_eq!(fight.plumes_of(enemy), [], "nobody else smokes");

            // A pause holds it, and nothing piles up.
            fight.game.tap(KeyCode::Escape);
            let held = (fight.game.entities(), fight.plumes_of(player));
            fight.game.fly(3.0);
            assert_eq!((fight.game.entities(), fight.plumes_of(player)), held);
            fight.game.tap(KeyCode::Escape);

            fight.game.tap(KeyCode::KeyR);
            assert_eq!((fight.count::<Plume>(), fight.count::<Piece>()), (0, 0));
            fight.game.fly(1.0);
            assert_eq!(fight.count::<Plume>(), 0, "{fps} FPS");
            assert_eq!(fight.game.entities(), entities, "{fps} FPS");
        }
    }

    /// Combat, damage and smoke on all sides, then every way in which a flight can end or be left.
    #[test]
    fn whole_flights_with_every_end_leave_nothing_behind() {
        use KeyCode::*;
        #[derive(Clone, Copy, PartialEq, Debug)]
        enum End {
            Restart,
            Pause,
            Won,
            Is(GameState),
        }
        let ends = [
            End::Restart,
            End::Is(GameState::Crashed),
            End::Pause,
            End::Is(GameState::Ejected),
            End::Won,
            End::Is(GameState::Recovered),
        ];
        for aircraft in Aircraft::ALL {
            let mut fight = Fight::new();
            fight
                .game
                .app
                .insert_resource(aircraft)
                .insert_resource(crate::combat::TestTargets::default())
                .insert_resource(Squadron(Profile::B.enemies()))
                .insert_resource(Encounter::new(Profile::B));
            *fight.tuning() = Tuning::load(aircraft);
            let mut fight = marked(fight);
            let entities = fight.game.entities();
            for round in 0..2 * ends.len() {
                let end = ends[round % ends.len()];
                let how = format!("{aircraft:?}, round {round}, {end:?}");
                let player = fight.player;
                for jet in fight.enemies().into_iter().chain([player]) {
                    fight.strike(jet, Part::Engine(0), 100.0);
                    fight.strike(jet, Part::Wing(Side::Left), 100.0);
                }
                fight.chased_from(900.0);
                fight.game.hold(&[KeyJ, KeyD]);
                fight.game.tap(KeyM);
                fight.game.fly(0.6);
                let busy = [
                    fight.count::<Plume>(),
                    fight.count::<Piece>(),
                    fight.count::<Shot>(),
                    fight.count::<Decoy>(),
                    fight.count::<Voice>(),
                ];
                assert!(busy.iter().all(|count| *count > 0), "{how}: {busy:?}");
                fight.assert_within(Budget::of(FULL));
                fight.game.release(&[KeyJ, KeyD, KeyM]);
                match end {
                    End::Restart => {}
                    End::Pause => fight.game.tap(Escape),
                    End::Won => {
                        for enemy in fight.enemies() {
                            fight.strike(enemy, Part::Hull, 100.0);
                        }
                    }
                    End::Is(GameState::Crashed) => fight.strike(player, Part::Hull, 100.0),
                    End::Is(GameState::Ejected) => {
                        for _ in 0..2 {
                            fight.game.tap(Backspace);
                            fight.game.frames(1);
                        }
                    }
                    End::Is(_) => {
                        let runway = landmarks::airfield_transform();
                        let gate = Vec3::new(-landmarks::LANE.x - 60.0, 35.0, 0.0);
                        let along = runway.rotation * Vec3::X;
                        let heading = along.x.atan2(-along.z);
                        let place = runway.transform_point(gate);
                        fight.game.place(place, heading, 130.0);
                        fight.game.fly(3.0);
                    }
                }
                fight.game.fly(1.0);
                let state = fight.game.state();
                match end {
                    End::Is(wanted) => assert_eq!(state, wanted, "{how}"),
                    End::Pause => assert_eq!(state, GameState::Paused, "{how}"),
                    _ => assert_eq!(state, GameState::Flying, "{how}"),
                }
                fight.game.tap(KeyR);
                fight.game.release(&[KeyR]);
                for moment in ["at once", "a second later"] {
                    let left = [
                        fight.count::<Plume>(),
                        fight.count::<Piece>(),
                        fight.count::<Shot>(),
                        fight.count::<Missile>(),
                        fight.count::<Decoy>(),
                        fight.count::<Voice>(),
                    ];
                    assert_eq!(left, [0; 6], "{how}, {moment}");
                    assert_eq!(fight.game.entities(), entities, "{how}, {moment}");
                    let damage = fight.damage(player);
                    assert!(damage.parts().all(|(_, left)| left == 1.0), "{how}");
                    fight.game.fly(1.0);
                }
                assert_eq!(fight.game.state(), GameState::Flying, "{how}");
            }
        }
    }

    #[test]
    fn whoever_is_gone_leaves_no_smoke_behind() {
        let mut fight = marked(Fight::new());
        let (player, enemy) = (fight.player, fight.enemy());
        for part in [Part::Engine(0), Part::Wing(Side::Left)] {
            fight.strike(enemy, part, 100.0);
        }
        fight.game.fly(1.0);
        assert_eq!(fight.plumes_of(enemy).len(), 4);
        fight.request(player, crate::combat::Team::Player, enemy, 1000.0);
        fight.game.fly(2.0);
        assert_eq!(fight.count::<Plume>(), 0, "of the enemy");

        // The same for the player, who lies in the sea.
        fight.strike(player, Part::Engine(0), 100.0);
        fight.game.fly(1.0);
        assert_eq!(fight.plumes_of(player).len(), 2);
        fight.game.crash();
        fight.game.fly(2.0);
        assert_eq!(fight.count::<Plume>(), 0, "of the player");
    }

    #[test]
    fn the_worst_that_can_happen_stays_within_the_limits() {
        for (level, fps) in [(FULL, 60.0), (FULL, 8.0), (1, 60.0)] {
            let mut fight = marked(Fight::new());
            fight.game.fps = fps;
            let around = |i: usize| PLACE + Vec3::new(i as f32 * 300.0 - 900.0, 200.0, 0.0);
            let squadron = Squadron((0..6).map(|i| (around(i), 0.0)).collect());
            fight.game.app.insert_resource(squadron);
            fight.game.tap(KeyCode::KeyR);
            fight.game.frames(2);
            let entities = fight.game.entities();
            let budget = Budget::of(level);
            // Every part of everybody fails, one time after the other.
            for round in 0..3 {
                fight.tuning().graphics.damage_effects = level;
                let jets = [fight.enemies(), vec![fight.player]].concat();
                assert_eq!(jets.len(), 8, "one target, six enemies and the player");
                let mut most = 0;
                for part in PARTS {
                    for &jet in &jets {
                        fight.strike(jet, part, 100.0);
                    }
                    for _ in 0..(fps / 4.0) as usize {
                        fight.game.frames(1);
                        fight.assert_within(budget);
                        most = most.max(fight.count::<Plume>());
                    }
                }
                assert_eq!(most, budget.all, "{level}: the limit is reached");
                for _ in 0..10 {
                    fight.game.fly(1.0);
                    fight.assert_within(budget);
                }
                fight.game.tap(KeyCode::KeyR);
                fight.game.frames(2);
                assert_eq!(fight.count::<Plume>(), 0);
                assert_eq!(fight.game.entities(), entities, "round {round}");
            }
        }
    }

    #[test]
    fn fewer_effects_change_nothing_but_the_picture() {
        let fly = |level: u32| {
            let mut fight = marked(Fight::new());
            fight.tuning().graphics.damage_effects = level;
            let (player, enemy) = (fight.player, fight.enemy());
            for (part, amount) in [(Part::Engine(0), 100.0), (Part::Wing(Side::Left), 70.0)] {
                fight.strike(player, part, amount);
                fight.strike(enemy, part, amount);
            }
            fight.game.hold(&[KeyCode::KeyD, KeyCode::KeyE]);
            fight.game.fly(5.0);
            let state = (
                fight.game.flight(),
                fight.damage(player),
                fight.damage(enemy),
            );
            (state, fight.count::<Plume>())
        };
        let ((low, few), (full, many)) = (fly(1), fly(FULL));
        assert_eq!(low, full);
        assert!(few < many, "{few} {many}");
    }

    #[test]
    fn pieces_only_come_from_what_has_just_broken() {
        let mut fight = marked(Fight::new());
        let (player, enemy) = (fight.player, fight.enemy());
        fight.strike(enemy, Part::Avionics, 100.0);
        fight.game.frames(2);
        assert_eq!(fight.count::<Piece>(), 7);
        fight.game.fly(3.0);
        assert_eq!(fight.count::<Piece>(), 0);
        // It cannot break again, and whoever explodes needs no pieces.
        fight.strike(enemy, Part::Avionics, 100.0);
        fight.game.frames(2);
        assert_eq!(fight.count::<Piece>(), 0);
        fight.request(player, crate::combat::Team::Player, enemy, 1000.0);
        fight.game.frames(2);
        assert_eq!(fight.count::<Piece>(), 0);
    }

    // --------------------------------------------------------------------------------------------
    // The real models

    /// All marks of an aircraft: part, place in the world, whether seen, and how dark.
    fn marks(app: &mut App, jet: Entity) -> Vec<(Part, Vec3, bool, bool)> {
        let world = app.world_mut();
        let dark = world.resource::<WearAssets>().soot[1].clone();
        let mut marks = world.query::<(
            &Mark,
            &GlobalTransform,
            &Visibility,
            &MeshMaterial3d<StandardMaterial>,
        )>();
        let own = marks.iter(world).filter(|(mark, ..)| mark.jet == jet);
        own.map(|(mark, place, visibility, material)| {
            let seen = *visibility != Visibility::Hidden;
            (
                mark.part,
                place.transform_point(mark.at),
                seen,
                material.0 == dark,
            )
        })
        .collect()
    }

    fn player(app: &mut App) -> Entity {
        let world = app.world_mut();
        let mut player = world.query_filtered::<Entity, With<Player>>();
        player.single(world).unwrap()
    }

    #[test]
    fn every_part_of_both_models_has_a_place_on_its_surface() {
        for aircraft in Aircraft::ALL {
            let mut app = game(aircraft, asset_dir());
            let jet = player(&mut app);
            app.update();
            let found = marks(&mut app, jet);
            assert_eq!(found.len(), places(aircraft).len());
            let world = app.world();
            let origin = world.get::<GlobalTransform>(jet).unwrap().translation();
            for (part, _) in world.get::<DamageState>(jet).unwrap().parts() {
                let own: Vec<_> = found.iter().filter(|mark| mark.0 == part).collect();
                assert!(!own.is_empty(), "{part}");
                for (_, at, seen, _) in own {
                    let at = *at - origin;
                    assert!(!seen, "{part} is as new");
                    assert!(
                        (-0.6..1.4).contains(&at.y),
                        "{} {part}: {at}",
                        aircraft.id()
                    );
                    match part {
                        Part::Wing(Side::Left) => assert!(at.x < -2.0),
                        Part::Wing(Side::Right) => assert!(at.x > 2.0),
                        Part::Engine(_) => assert!(at.z > 4.0),
                        Part::Avionics => assert!(at.z < -6.0),
                        _ => {}
                    }
                }
            }
            if aircraft == Aircraft::F14 {
                let x = |engine| {
                    let mut marks = found.iter();
                    marks
                        .find(|mark| mark.0 == Part::Engine(engine))
                        .unwrap()
                        .1
                        .x
                };
                assert!(x(0) - origin.x < -1.0 && x(1) - origin.x > 1.0);
            }
            // The soot is made of the surface around the place, and no larger than it has to be.
            let meshes = world.resource::<Assets<Mesh>>();
            for (shape, _) in world.resource::<WearAssets>().shapes.values() {
                let mesh = meshes.get(shape).unwrap();
                let triangles = mesh.indices().unwrap().len() / 3;
                assert!((8..6000).contains(&triangles), "{triangles} triangles");
            }
        }
    }

    #[test]
    fn soot_follows_the_condition_and_a_flap_is_lost_with_its_wing() {
        for aircraft in Aircraft::ALL {
            let mut app = game(aircraft, asset_dir());
            let jet = player(&mut app);
            let left = Part::Wing(Side::Left);
            for (amount, condition) in [
                (0.0, Healthy),
                (40.0, Damaged),
                (30.0, Critical),
                (60.0, Failed),
            ] {
                let world = app.world_mut();
                let mut damage = world.get_mut::<DamageState>(jet).unwrap();
                damage.take(Spot::Only(left), |p| p, amount, 1.0);
                app.update();
                for (part, _, seen, dark) in marks(&mut app, jet) {
                    let own = part == left;
                    assert_eq!(seen, own && condition >= Damaged, "{part} {condition:?}");
                    assert_eq!(dark, own && condition >= Critical, "{part} {condition:?}");
                }
                let world = app.world_mut();
                let mut flaps = world.query::<(&aircraft::Part, &Visibility)>();
                let flaps = flaps.iter(world);
                for (flap, visibility) in flaps.filter(|(flap, _)| flap.lost_with().is_some()) {
                    let lost = flap.lost_with() == Some(left) && condition == Failed;
                    assert_eq!(*visibility == Visibility::Hidden, lost);
                }
            }
            // As new again.
            let world = app.world_mut();
            *world.get_mut::<DamageState>(jet).unwrap() = DamageState::new(2, 100.0);
            app.update();
            assert!(
                marks(&mut app, jet)
                    .iter()
                    .all(|(.., seen, dark)| !seen && !dark)
            );
            let world = app.world_mut();
            let mut flaps = world.query_filtered::<&Visibility, With<aircraft::Part>>();
            assert!(flaps.iter(world).all(|flap| *flap != Visibility::Hidden));
        }
    }

    #[test]
    fn damage_of_one_aircraft_is_not_seen_on_another_of_the_same_type() {
        let mut app = game(Aircraft::F16, asset_dir());
        let jet = player(&mut app);
        let two = [Vec3::Y * 500.0, Vec3::Y * 700.0].map(|place| (place, 0.0));
        app.insert_resource(Squadron(two.to_vec()));
        app.world_mut().run_system_once(enemy::spawn).unwrap();
        let all = 3 * places(Aircraft::F16).len();
        for _ in 0..2000 {
            app.update();
            let world = app.world_mut();
            if world.query::<&Mark>().iter(world).count() == all {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let world = app.world_mut();
        let mut enemies = world.query_filtered::<Entity, (With<FlightState>, Without<Player>)>();
        let enemies: Vec<_> = enemies.iter(world).collect();
        assert_eq!(enemies.len(), 2);
        let colors = |app: &App| {
            let materials = app.world().resource::<Assets<StandardMaterial>>();
            let soot = &app.world().resource::<WearAssets>().soot;
            let look = soot
                .iter()
                .map(|soot| materials.get(soot).unwrap().base_color);
            (materials.len(), look.collect::<Vec<_>>())
        };
        // The enemies are painted, and their soot is still that of everybody.
        app.update();
        let before = colors(&app);
        let shapes = app.world().resource::<WearAssets>().shapes.len();
        assert_eq!(shapes, places(Aircraft::F16).len(), "made once");
        for part in PARTS {
            let mut damage = app.world_mut().get_mut::<DamageState>(enemies[0]).unwrap();
            damage.take(Spot::Only(part), |p| p, 100.0, 1.0);
        }
        app.update();
        assert!(
            marks(&mut app, enemies[0])
                .iter()
                .filter(|mark| mark.2)
                .count()
                >= 7
        );
        for other in [jet, enemies[1]] {
            assert!(
                marks(&mut app, other)
                    .iter()
                    .all(|(.., seen, dark)| !seen && !dark)
            );
        }
        assert_eq!(colors(&app), before, "no material is changed or copied");
    }
}
