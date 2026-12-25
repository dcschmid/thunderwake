//! Clouds, the thin veil high above them, and the wind. Only for the eye: flight and fight never ask for any of it,
//! and it shares nothing with the smoke of a fight but the shader of soft puffs.
//!
//! All clouds are one square field that the wind carries along and that repeats in every direction. Where a cloud
//! is follows from the clock alone. So nothing is added or removed after the start, a pause holds them, and a
//! restart does not touch them. The same field, seen from the sun, is a texture: the shadows on land and sea are
//! those of the clouds above them.

use bevy::{
    asset::RenderAssetUsages,
    camera::{primitives::Aabb, visibility::NoFrustumCulling},
    image::ImageSampler,
    light::NotShadowCaster,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, Extent3d, RenderPipelineDescriptor, SpecializedMeshPipelineError,
        TextureDimension, TextureFormat,
    },
    shader::ShaderRef,
};

use crate::{
    Random,
    camera::Rig,
    config::Tuning,
    damage::DamageState,
    environment::{PuffMaterial, PuffSettings, SUN_DIRECTION, puff_mesh},
    flight::{Player, Shown},
    terrain::Terrain,
    textures::{self, NoiseTexture},
};

/// Where the wind blows to (x, z), of length 1. `wind.wesl` has the same three values for the shadows and the sea.
const WIND: Vec2 = Vec2::new(0.94, 0.34117);
/// Metres per second.
const SPEED: f32 = 12.0;
/// Edge of the field in metres. The clock of the shaders begins again after an hour. By then the field has passed
/// exactly once, so nothing jumps.
const FIELD: f32 = SPEED * 3600.0;
/// Height of the flat undersides. It is the same for all, so they show how high one flies and where the horizon is.
const BASE: f32 = 1350.0;
/// How far a point of a cloud and its shadow are apart, for each metre of height.
const SLANT: Vec2 = Vec2::new(
    -SUN_DIRECTION.x / SUN_DIRECTION.y,
    -SUN_DIRECTION.z / SUN_DIRECTION.y,
);
/// Metres between the highest land below a cloud and its underside.
const CLEARANCE: f32 = 180.0;
/// Texels along one edge of the texture with the shadows.
const TEXELS: usize = 1024;

/// Share of the light that passes: 1 = no cloud. One tile is `FIELD` wide and turned into the wind.
#[derive(Resource)]
pub struct CloudShadows(pub Handle<Image>);

/// Centre, radius, random 0..1, light 0..1, opacity, as in `puff_mesh`.
type Puff = (Vec3, f32, f32, f32, f32);

/// A size of cloud. Lengths in metres.
struct Kind {
    /// Half the length, along the wind, and half the width.
    reach: Vec2,
    height: f32,
    /// Radius of its puffs.
    puff: f32,
    towers: usize,
    /// Puffs around the flat underside.
    skirt: usize,
    /// Different shapes, and how many clouds of this kind there are.
    shapes: usize,
    count: usize,
}

const KINDS: [Kind; 3] = [
    Kind {
        reach: Vec2::new(820.0, 520.0),
        height: 820.0,
        puff: 270.0,
        towers: 6,
        skirt: 12,
        shapes: 3,
        count: 26,
    },
    Kind {
        reach: Vec2::new(470.0, 300.0),
        height: 400.0,
        puff: 180.0,
        towers: 4,
        skirt: 8,
        shapes: 3,
        count: 56,
    },
    Kind {
        reach: Vec2::new(230.0, 140.0),
        height: 150.0,
        puff: 95.0,
        towers: 3,
        skirt: 5,
        shapes: 2,
        count: 70,
    },
];

#[derive(Component, Clone, Copy)]
pub struct Cloud {
    /// Place in the field: metres along the wind and across it.
    place: Vec2,
    /// Height of its underside over the sea and low land.
    base: f32,
}

/// One cloud before it is spawned.
struct Plan {
    /// Index in `Sky::shapes`.
    shape: usize,
    place: Vec2,
    base: f32,
    size: f32,
}

/// All clouds of the field.
#[derive(Resource)]
pub struct Sky {
    shapes: Vec<Vec<Puff>>,
    clouds: Vec<Plan>,
}

#[derive(Resource)]
pub struct CloudMaterial(Handle<PuffMaterial>);

/// The highest land around each place, with soft slopes. Clouds rise over the mountains, as real ones do. So no peak is
/// hidden in one, and none is cut by a wall of rock.
#[derive(Resource)]
pub struct Relief(Vec<f32>);

impl Relief {
    /// Metres from one value to the next, and values along one edge. As far as clouds are drawn from the edge of the map.
    const CELL: f32 = 1000.0;
    const CELLS: usize = 70;

    fn new(terrain: &Terrain) -> Self {
        let place = |i: usize| (i as f32 - (Self::CELLS - 1) as f32 / 2.0) * Self::CELL;
        let over =
            |values: &[f32], reach: usize, join: fn(&mut dyn Iterator<Item = f32>) -> f32| {
                let near = |i: usize| i.saturating_sub(reach)..(i + reach + 1).min(Self::CELLS);
                (0..Self::CELLS * Self::CELLS)
                    .map(|i| {
                        let (x, z) = (i % Self::CELLS, i / Self::CELLS);
                        let mut around =
                            near(z).flat_map(|z| near(x).map(move |x| values[z * Self::CELLS + x]));
                        join(&mut around)
                    })
                    .collect::<Vec<f32>>()
            };
        let highest = |values: &mut dyn Iterator<Item = f32>| values.fold(0.0, f32::max);
        let mean = |values: &mut dyn Iterator<Item = f32>| {
            let (sum, count) = values.fold((0.0, 0.0), |(sum, n), v| (sum + v, n + 1.0));
            sum / count
        };
        let tops: Vec<f32> = (0..Self::CELLS * Self::CELLS)
            .map(|i| {
                let (x, z) = (place(i % Self::CELLS), place(i / Self::CELLS));
                // Close enough together that no peak is missed.
                let steps: [f32; 10] =
                    std::array::from_fn(|i| ((i as f32 + 0.5) / 10.0 - 0.5) * Self::CELL);
                let places = steps
                    .iter()
                    .flat_map(|dx| steps.iter().map(move |dz| (dx, dz)));
                highest(&mut places.map(|(dx, dz)| terrain.height(x + dx, z + dz)))
            })
            .collect();
        // Two for the soft slopes and what is between two values, two for the reach of a large cloud.
        Self(over(&over(&tops, 4, highest), 1, mean))
    }

    fn at(&self, p: Vec2) -> f32 {
        let last = (Self::CELLS - 1) as f32;
        let p = (p / Self::CELL + last / 2.0).clamp(Vec2::ZERO, Vec2::splat(last - 0.001));
        let (cell, share) = (p.as_uvec2(), p.fract());
        let value =
            |x: u32, z: u32| self.0[(cell.y + z) as usize * Self::CELLS + (cell.x + x) as usize];
        let north = value(0, 0).lerp(value(1, 0), share.x);
        north.lerp(value(0, 1).lerp(value(1, 1), share.x), share.y)
    }
}

impl Sky {
    /// `level` is `graphics.clouds` in `tuning.ron`.
    fn new(level: u32) -> Self {
        let mut random = Random::new(8);
        let (mut shapes, mut clouds) = (vec![], Vec::<Plan>::new());
        let mut taken: Vec<(Vec2, f32)> = vec![];
        for kind in &KINDS {
            let first = shapes.len();
            shapes.extend((0..kind.shapes).map(|_| shape(kind, &mut random)));
            for number in 0..kind.count {
                let size = random.range(0.8..1.3);
                let room = kind.reach.x * size;
                let place = loop {
                    let place = street(&mut random);
                    let free = |(other, reach): &(Vec2, f32)| {
                        apart(place, *other).length() > 0.75 * (room + reach)
                    };
                    if taken.iter().all(free) {
                        break place;
                    }
                };
                taken.push((place, room));
                let plan = Plan {
                    shape: first + number % kind.shapes,
                    place,
                    base: BASE + random.range(-50.0..50.0),
                    size,
                };
                // The same places at every level, only not all of them.
                if level >= 2 || (level == 1 && number % 2 == 0) {
                    clouds.push(plan);
                }
            }
        }
        Self { shapes, clouds }
    }

    /// The field as the sun sees it, down to the height of the sea.
    fn shadows(&self) -> Vec<f32> {
        let mut light = vec![1.0f32; TEXELS * TEXELS];
        let texel = FIELD / TEXELS as f32;
        for cloud in &self.clouds {
            for &(centre, radius, ..) in &self.shapes[cloud.shape] {
                let at = centre * cloud.size;
                let slant = into_field(SLANT * (cloud.base + at.y));
                // Shapes lie with x along the wind and z across it, like the field.
                let middle = (cloud.place + at.xz() + slant) / texel;
                let radius = radius * cloud.size / texel;
                let (low, high) = ((middle - radius).floor(), (middle + radius).ceil());
                for y in low.y as i32..=high.y as i32 {
                    for x in low.x as i32..=high.x as i32 {
                        let way = Vec2::new(x as f32, y as f32) + 0.5 - middle;
                        let thick = 1.0 - (way.length() / radius).min(1.0).powi(2);
                        let wrap = |i: i32| i.rem_euclid(TEXELS as i32) as usize;
                        light[wrap(y) * TEXELS + wrap(x)] *= 1.0 - 0.75 * thick;
                    }
                }
            }
        }
        light
    }
}

/// From world (x, z) to the field: along the wind and across it.
fn into_field(p: Vec2) -> Vec2 {
    Vec2::new(p.dot(WIND), p.dot(WIND.perp()))
}

fn out_of_field(p: Vec2) -> Vec2 {
    WIND * p.x + WIND.perp() * p.y
}

/// The shortest way from `b` to `a` in a field that repeats.
fn apart(a: Vec2, b: Vec2) -> Vec2 {
    (a - b + FIELD / 2.0).rem_euclid(Vec2::splat(FIELD)) - FIELD / 2.0
}

/// Clouds stand in loose rows along the wind, as over a real coast.
fn street(random: &mut Random) -> Vec2 {
    const ROWS: f32 = 9.0;
    let along = random.unit() * FIELD;
    let bend = (along / FIELD * std::f32::consts::TAU * 2.0).sin() * 900.0;
    let aside = (random.unit() - random.unit()) * 1900.0;
    let across = (random.unit() * ROWS).floor() * FIELD / ROWS + bend + aside;
    Vec2::new(along, across.rem_euclid(FIELD))
}

/// Towers of puffs, the highest in the middle, on a broad flat underside at height 0. x is along the wind.
fn shape(kind: &Kind, random: &mut Random) -> Vec<Puff> {
    let mut puffs: Vec<(Vec3, f32)> = vec![];
    for tower in 0..kind.towers {
        let out = match tower {
            0 => 0.12,
            _ => random.range(0.35..0.85),
        };
        let angle = random.range(0.0..std::f32::consts::TAU);
        let at = Vec2::from_angle(angle) * kind.reach * out;
        let top = kind.height * (1.0 - 0.7 * out) * random.range(0.8..1.0);
        let thick = kind.puff * random.range(0.85..1.1);
        let mut height = 0.35 * thick;
        loop {
            // Rounder at the top, and always so close that no puff floats above the others.
            let radius = thick * (1.0 - 0.38 * (height / top).min(1.0));
            let mut aside = || random.range(-0.4..0.4) * radius;
            let centre = Vec3::new(at.x + aside(), height, at.y + aside());
            puffs.push((centre, radius));
            height += 0.6 * radius;
            if height + 0.6 * radius > top {
                break;
            }
        }
    }
    for i in 0..kind.skirt {
        let angle = (i as f32 + random.unit()) / kind.skirt as f32 * std::f32::consts::TAU;
        let at = Vec2::from_angle(angle) * kind.reach * random.range(0.6..0.95);
        let radius = kind.puff * random.range(0.5..0.75);
        puffs.push((Vec3::new(at.x, 0.25 * radius, at.y), radius));
    }
    // Back to front for a view from above.
    puffs.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));

    let sun = -SUN_DIRECTION.normalize();
    let across = into_field(sun.xz());
    let sun = Vec3::new(across.x, sun.y, across.y);
    let light = |centre: Vec3| {
        let shade: f32 = puffs
            .iter()
            .map(|&(other, radius)| {
                let way = other - centre;
                let along = way.dot(sun);
                let beside = (way - sun * along).length();
                (1.0 - beside / radius).max(0.0) * (along / radius).clamp(0.0, 1.0)
            })
            .sum();
        (-0.7 * shade).exp()
    };
    puffs
        .iter()
        .map(|&(centre, radius)| (centre, radius, random.unit(), light(centre), 1.0))
        .collect()
}

/// Has to run before everything that lies in the shadow of clouds.
pub fn plan(mut commands: Commands, mut images: ResMut<Assets<Image>>, tuning: Res<Tuning>) {
    let sky = Sky::new(tuning.graphics.clouds);
    // Never darker than this, so that targets below a cloud can be seen.
    const DARKEST: f32 = 0.42;
    let data = sky
        .shadows()
        .into_iter()
        .flat_map(|light| [(255.0 * (DARKEST + (1.0 - DARKEST) * light)) as u8; 4])
        .collect();
    let mut image = Image::new(
        Extent3d {
            width: TEXELS as u32,
            height: TEXELS as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(textures::tiling_sampler(4));
    textures::add_mipmaps(&mut image);
    commands.insert_resource(CloudShadows(images.add(image)));
    commands.insert_resource(sky);
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut puffs: ResMut<Assets<PuffMaterial>>,
    mut veils: ResMut<Assets<VeilMaterial>>,
    noise: Res<NoiseTexture>,
    sky: Res<Sky>,
    terrain: Res<Terrain>,
    tuning: Res<Tuning>,
) {
    commands.insert_resource(Relief::new(&terrain));
    let mut settings =
        PuffSettings::new(Vec3::new(2.6, 2.4, 2.14), Vec3::new(0.52, 0.64, 0.84), 1.0);
    settings.lit.w = 0.55;
    settings.shade.w = 1.0;
    let material = puffs.add(PuffMaterial {
        settings,
        noise: noise.0.clone(),
    });
    let shapes: Vec<_> = sky
        .shapes
        .iter()
        .map(|puffs| {
            let reach = |(centre, radius, ..): &Puff| (centre.abs() + *radius).max(Vec3::ONE);
            let reach = puffs.iter().map(reach).fold(Vec3::ZERO, Vec3::max);
            (
                meshes.add(puff_mesh(puffs)),
                Aabb::from_min_max(-reach, reach),
            )
        })
        .collect();
    for cloud in &sky.clouds {
        let (mesh, bounds) = &shapes[cloud.shape];
        commands.spawn((
            Cloud {
                place: cloud.place,
                base: cloud.base,
            },
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_rotation(Quat::from_rotation_y(-WIND.to_angle()))
                .with_scale(Vec3::splat(cloud.size)),
            *bounds,
            NotShadowCaster,
        ));
    }
    commands.insert_resource(CloudMaterial(material));

    if tuning.graphics.clouds > 0 {
        commands.spawn((
            Mesh3d(meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(1.0)))),
            MeshMaterial3d(veils.add(VeilMaterial {
                noise: noise.0.clone(),
            })),
            NotShadowCaster,
            NoFrustumCulling,
        ));
    }
}

/// Moves the clouds with the wind. The field repeats, and what is seen of it is the part around the player. A cloud
/// changes sides half a field away, where `puff.wesl` does not draw it any more.
pub fn drift(
    time: Res<Time>,
    player: Single<&Shown, With<Player>>,
    camera: Single<&Transform, (With<Rig>, Without<Cloud>)>,
    others: Query<
        &Transform,
        (
            With<DamageState>,
            Without<Player>,
            Without<Cloud>,
            Without<Rig>,
        ),
    >,
    relief: Res<Relief>,
    material: Res<CloudMaterial>,
    mut puffs: ResMut<Assets<PuffMaterial>>,
    mut clouds: Query<(&Cloud, &mut Transform), Without<Rig>>,
) {
    let middle = player.position.xz();
    let wind = Vec2::X * SPEED * time.elapsed_secs_wrapped();
    for (cloud, mut transform) in &mut clouds {
        let place = middle + out_of_field(apart(cloud.place + wind, into_field(middle)));
        let height = cloud.base.max(relief.at(place) + CLEARANCE);
        transform.translation = Vec3::new(place.x, height, place.y);
    }
    // Nobody hides behind a cloud: it opens in front of the player and gets thin in front of the nearest others.
    let mut others: Vec<Vec3> = others.iter().map(|other| other.translation).collect();
    others.sort_by_key(|other| bevy::math::FloatOrd(other.distance_squared(camera.translation)));
    if let Some(mut material) = puffs.get_mut(&material.0) {
        let focus = &mut material.settings.focus;
        *focus = [Vec4::ZERO; 4];
        focus[0] = player.position.extend(90.0);
        for (focus, other) in focus[1..].iter_mut().zip(others) {
            *focus = other.extend(260.0);
        }
    }
}

/// Thin ice clouds far above the ceiling, on one square that follows the camera, see `veil.wesl`.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct VeilMaterial {
    #[texture(0)]
    #[sampler(1)]
    noise: Handle<Image>,
}

impl Material for VeilMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/veil.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/veil.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    /// Drawn before everything else that is transparent, because it is behind it.
    fn depth_bias(&self) -> f32 {
        -1.0e6
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![
            layout
                .0
                .get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0)])?,
        ];
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::{aircraft::Aircraft, flight::FlightState};

    /// The number behind `name` in a shader, or the two of a vector.
    fn constant(shader: &str, name: &str) -> Vec<f32> {
        let line = shader.lines().find(|line| {
            let rest = line
                .strip_prefix("const ")
                .and_then(|l| l.strip_prefix(name));
            rest.is_some_and(|rest| rest.starts_with(':'))
        });
        let value = line.expect(name).split('=').nth(1).unwrap().trim();
        let value = value
            .trim_start_matches("vec2(")
            .trim_end_matches([';', ')']);
        value
            .split(',')
            .map(|v| v.trim().parse().unwrap())
            .collect()
    }

    /// All clouds over this land, the player and the camera, `seconds` after the start.
    fn world(terrain: Terrain, seconds: f32) -> World {
        let mut world = World::new();
        world.insert_resource(Relief::new(&terrain));
        let mut puffs = Assets::<PuffMaterial>::default();
        let settings = PuffSettings::new(Vec3::ONE, Vec3::ONE, 1.0);
        let noise = Handle::default();
        world.insert_resource(CloudMaterial(puffs.add(PuffMaterial { settings, noise })));
        world.insert_resource(puffs);
        for cloud in Sky::new(2).clouds {
            let Plan { place, base, .. } = cloud;
            world.spawn((Cloud { place, base }, Transform::default()));
        }
        let start = FlightState::start(&Tuning::built_in(Aircraft::F14).flight);
        world.spawn((Player, Shown::new(&start), DamageState::new(2, 100.0)));
        world.spawn((Rig::default(), Transform::default()));
        world.insert_resource(Time::<()>::default());
        at(&mut world, seconds);
        world
    }

    fn at(world: &mut World, seconds: f32) -> Vec<Vec3> {
        let mut time = Time::<()>::default();
        time.advance_to(Duration::from_secs_f32(seconds));
        world.insert_resource(time);
        world.run_system_once(drift).unwrap();
        let mut clouds = world.query_filtered::<&Transform, With<Cloud>>();
        clouds.iter(world).map(|cloud| cloud.translation).collect()
    }

    fn fly_to(world: &mut World, place: Vec3) {
        let mut player = world.query_filtered::<&mut Shown, With<Player>>();
        let tuning = Tuning::built_in(Aircraft::F14).flight;
        let state = FlightState::at(place, 0.0, 200.0, &tuning);
        *player.single_mut(world).unwrap() = Shown::new(&state);
    }

    #[test]
    fn the_shaders_know_the_same_wind() {
        let wind = include_str!("../assets/shaders/wind.wesl");
        assert_eq!(constant(wind, "WIND"), WIND.to_array());
        assert_eq!(constant(wind, "SPEED"), [SPEED]);
        assert_eq!(constant(wind, "FIELD"), [FIELD]);
        let slant = Vec2::from_slice(&constant(wind, "SLANT"));
        assert!(slant.distance(SLANT) < 1e-5, "{slant} is not {SLANT}");
        assert!((WIND.length() - 1.0).abs() < 1e-5);
        // A cloud changes sides where it is not drawn. The camera is at most 100 m behind the player.
        let puff = include_str!("../assets/shaders/puff.wesl");
        assert!(constant(puff, "CLOUDS_END")[1] < FIELD / 2.0 - 100.0);
    }

    #[test]
    fn the_wind_carries_the_clouds_and_nothing_jumps() {
        let mut world = world(Terrain::flat(0.0), 100.0);
        let entities = world.entities().len();
        let first = at(&mut world, 100.0);
        assert_eq!(at(&mut world, 100.0), first, "a pause holds them");
        let far = constant(include_str!("../assets/shaders/puff.wesl"), "CLOUDS_END")[1];
        // Also when the clock of the shaders begins again after an hour, and with the player anywhere.
        for (from, to) in [(100.0, 110.0), (3595.0, 3605.0), (9000.0, 9010.0)] {
            fly_to(&mut world, Vec3::new(-1385.0, 135.0, 5700.0));
            let before = at(&mut world, from);
            let player = Vec3::new(9000.0, 900.0, -6000.0);
            fly_to(&mut world, player);
            let after = at(&mut world, to);
            let mut seen = 0;
            for (before, after) in before.into_iter().zip(after) {
                let way = (after - before).xz();
                // Those near neither of the two places may have changed sides.
                let start = Vec2::new(-1385.0, 5700.0);
                if before.xz().distance(start) < far
                    && after.xz().distance(player.xz()) < far
                    && way.length() < FIELD / 4.0
                {
                    assert!(way.distance(WIND * SPEED * 10.0) < 0.5, "{way} in 10 s");
                    seen += 1;
                }
            }
            assert!(seen > 20, "{seen} clouds");
        }
        assert_eq!(
            world.entities().len(),
            entities,
            "nothing is added or removed"
        );
    }

    #[test]
    fn no_cloud_touches_the_mountains() {
        let terrain = Terrain::generate();
        let shapes = Sky::new(2);
        let reach = |cloud: &Plan| {
            let puffs = shapes.shapes[cloud.shape].iter();
            let widest = puffs.map(|(at, radius, ..)| at.xz().length() + radius);
            widest.fold(0.0, f32::max) * cloud.size
        };
        let reaches: Vec<f32> = shapes.clouds.iter().map(reach).collect();
        let relief = Relief::new(&terrain);
        let mut lifted = 0;
        for minute in 0..60 {
            let wind = Vec2::X * SPEED * 60.0 * minute as f32;
            for (cloud, reach) in shapes.clouds.iter().zip(&reaches) {
                let place = out_of_field(apart(cloud.place + wind, Vec2::ZERO));
                if place.abs().max_element() > 30_000.0 {
                    continue;
                }
                let below = cloud.base.max(relief.at(place) + CLEARANCE);
                lifted += (below > cloud.base) as u32;
                for i in 0..48 {
                    let out = [0.0, 0.35, 0.7, 1.0][i % 4] * reach;
                    let p = place + Vec2::from_angle(i as f32 * 0.55) * out;
                    let land = terrain.height(p.x, p.y);
                    assert!(
                        land < below,
                        "land of {land} m in a cloud from {below} m at {p}"
                    );
                }
            }
        }
        assert!(lifted > 100, "{lifted} times a cloud was over mountains");
    }

    #[test]
    fn every_cloud_has_its_shadow_and_the_land_stays_bright() {
        let sky = Sky::new(2);
        let light = sky.shadows();
        let texel = FIELD / TEXELS as f32;
        for cloud in &sky.clouds {
            let highest = |(at, radius, ..): &&Puff| at.y + radius;
            let puffs = sky.shapes[cloud.shape].iter();
            let (at, ..) = puffs
                .max_by(|a, b| highest(a).total_cmp(&highest(b)))
                .unwrap();
            let at = *at * cloud.size;
            let (x, z) = (out_of_field(cloud.place + at.xz()), cloud.base + at.y);
            // Where the sunlight through this puff meets the sea.
            let ground = into_field(x + SLANT * z).rem_euclid(Vec2::splat(FIELD)) / texel;
            let shade = light[ground.y as usize % TEXELS * TEXELS + ground.x as usize % TEXELS];
            assert!(shade < 0.45, "{shade} of the light below a cloud");
        }
        let mean = light.iter().sum::<f32>() / light.len() as f32;
        assert!((0.9..0.99).contains(&mean), "{mean} of the light arrives");
    }

    /// Where to find clouds for a test flight: `cargo test look_at_the_clouds -- --ignored --nocapture`.
    #[test]
    #[ignore = "prints, checks nothing"]
    fn look_at_the_clouds() {
        let sky = Sky::new(2);
        let light = sky.shadows();
        let shaded = light.iter().filter(|light| **light < 0.7).count();
        let puffs: usize = sky.clouds.iter().map(|c| sky.shapes[c.shape].len()).sum();
        println!(
            "{} clouds, {puffs} puffs, {:.1} % of the land in their shadow",
            sky.clouds.len(),
            100.0 * shaded as f32 / light.len() as f32
        );
        let top = |cloud: &Plan| {
            let tops = sky.shapes[cloud.shape].iter().map(|(at, r, ..)| at.y + r);
            cloud.base + tops.fold(0.0, f32::max) * cloud.size
        };
        let highest = sky.clouds.iter().map(top).fold(0.0, f32::max);
        println!("the highest reaches {highest:.0} m over the sea and low land");
        println!("those near the start after 10 s: place, radius, shadow");
        let start = Vec2::new(-1385.0, 5700.0);
        for cloud in &sky.clouds {
            let wind = Vec2::X * SPEED * 10.0;
            let place = start + out_of_field(apart(cloud.place + wind, into_field(start)));
            let reach = KINDS[cloud.shape / 3].reach.x * cloud.size;
            if place.distance(start) < 9000.0 && reach > 400.0 {
                let shadow = place + SLANT * cloud.base;
                println!(
                    "{place:.0} from {:.0} m, {reach:.0}, {shadow:.0}",
                    cloud.base
                );
            }
        }
    }

    #[test]
    fn fewer_clouds_are_some_of_all_and_none_is_a_clear_sky() {
        let (all, some) = (Sky::new(2), Sky::new(1));
        assert_eq!(
            all.clouds.len(),
            KINDS.iter().map(|kind| kind.count).sum::<usize>()
        );
        assert_eq!(some.clouds.len() * 2, all.clouds.len());
        let known = |a: &Plan| {
            all.clouds
                .iter()
                .any(|b| a.place == b.place && a.shape == b.shape)
        };
        assert!(some.clouds.iter().all(known));
        let none = Sky::new(0);
        assert!(none.clouds.is_empty() && none.shadows().iter().all(|light| *light == 1.0));
    }

    #[test]
    fn clouds_open_in_front_of_the_player_and_the_nearest_others() {
        let mut world = world(Terrain::flat(0.0), 0.0);
        let focus = |world: &mut World| {
            at(world, 0.0);
            let puffs = world.resource::<Assets<PuffMaterial>>();
            let material = puffs.get(&world.resource::<CloudMaterial>().0).unwrap();
            material.settings.focus
        };
        let alone = focus(&mut world);
        assert!(alone[0].w > 0.0 && alone[1..].iter().all(|other| *other == Vec4::ZERO));
        let others: Vec<Entity> = [5000.0, 1000.0, 4000.0, 2000.0]
            .map(|z| {
                let place = Transform::from_xyz(0.0, 0.0, z);
                world.spawn((DamageState::new(1, 60.0), place)).id()
            })
            .into();
        let near = focus(&mut world);
        assert_eq!(near[0], alone[0]);
        assert_eq!(
            near[1..].iter().map(|at| at.z).collect::<Vec<_>>(),
            [1000.0, 2000.0, 4000.0]
        );
        for other in others {
            world.despawn(other);
        }
        assert_eq!(
            focus(&mut world),
            alone,
            "nothing is left of those who are gone"
        );
    }
}
