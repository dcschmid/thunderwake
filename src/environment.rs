//! Sun, sky, sea and clouds.

use bevy::{
    camera::{Exposure, primitives::Aabb, visibility::NoFrustumCulling},
    light::{
        Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder,
        DirectionalLightShadowMap, NotShadowCaster, SunDisk, atmosphere::ScatteringMedium,
        light_consts::lux,
    },
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{
        DistanceFog, ExtendedMaterial, FogFalloff, MaterialExtension, MaterialPipeline,
        MaterialPipelineKey,
    },
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

use crate::{
    Random,
    config::{LightTuning, Tuning},
    flight::{Player, Shown},
    terrain,
    textures::NoiseTexture,
};

/// Direction the sunlight travels: afternoon sun from the south-west.
pub const SUN_DIRECTION: Vec3 = Vec3::new(0.72, -0.56, -0.41);

pub type WaterMaterial = ExtendedMaterial<StandardMaterial, WaterExtension>;

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct WaterExtension {
    #[texture(100)]
    #[sampler(101)]
    noise: Handle<Image>,
    #[texture(102)]
    #[sampler(103)]
    coast: Handle<Image>,
    #[uniform(104)]
    settings: WaterSettings,
    #[texture(105)]
    coast_around: Handle<Image>,
}

#[derive(ShaderType, Clone, Debug)]
struct WaterSettings {
    map_half: f32,
    /// See `LightTuning`.
    glitter: f32,
}

impl MaterialExtension for WaterExtension {
    fn fragment_shader() -> ShaderRef {
        "shaders/water.wesl".into()
    }
}

/// Soft camera-facing puffs, see `puff.wesl`.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct PuffMaterial {
    #[uniform(0)]
    pub settings: PuffSettings,
    #[texture(1)]
    #[sampler(2)]
    pub noise: Handle<Image>,
}

#[derive(ShaderType, Clone, Debug)]
pub struct PuffSettings {
    pub lit: Vec4,
    pub shade: Vec4,
    /// xyz = towards the sun, w = opacity.
    pub sun: Vec4,
    /// xyz = aircraft, w = radius kept clear around the line of sight (0 = off).
    pub focus: Vec4,
}

impl PuffSettings {
    pub fn new(lit: Vec3, shade: Vec3, opacity: f32) -> Self {
        Self {
            lit: lit.extend(1.0),
            shade: shade.extend(1.0),
            sun: (-SUN_DIRECTION.normalize()).extend(opacity),
            focus: Vec4::ZERO,
        }
    }
}

impl Material for PuffMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/puff.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/puff.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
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
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(1),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(2),
        ])?];
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// `puffs`: centre, radius, random 0..1, height within the cloud 0..1, opacity.
pub fn puff_mesh(puffs: &[(Vec3, f32, f32, f32, f32)]) -> Mesh {
    const CORNERS: [[f32; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let (mut positions, mut uvs, mut colors, mut indices) = (vec![], vec![], vec![], vec![]);
    for &(centre, radius, random, height, opacity) in puffs {
        let start = positions.len() as u32;
        for corner in CORNERS {
            positions.push(centre.to_array());
            uvs.push(corner);
            colors.push([radius, random, height, opacity]);
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|i| start + i));
    }
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

#[derive(Component)]
pub struct Cloud;

#[derive(Component)]
pub struct Sea;

#[derive(Resource)]
pub struct CloudMaterial(Handle<PuffMaterial>);

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut water: ResMut<Assets<WaterMaterial>>,
    mut puffs: ResMut<Assets<PuffMaterial>>,
    mut mediums: ResMut<Assets<ScatteringMedium>>,
    noise: Res<NoiseTexture>,
    coast: Res<terrain::CoastMap>,
    tuning: Res<Tuning>,
) {
    let earth = Atmosphere::earth(mediums.add(air(&tuning.light)));
    commands.spawn(Atmosphere {
        // `ScatteringMedium::earth` is made for 60 km of air. Over the 100 km of `Atmosphere::earth` there would be
        // two thirds too much of it: a pale sky, and tables too coarse for the blue at the horizon.
        outer_radius: earth.inner_radius + 60_000.0,
        ..earth
    });

    commands.insert_resource(DirectionalLightShadowMap {
        size: tuning.graphics.shadow_map_size,
    });
    commands.spawn((
        DirectionalLight {
            illuminance: lux::RAW_SUNLIGHT,
            shadow_maps_enabled: tuning.graphics.shadows,
            shadow_depth_bias: 0.04,
            shadow_normal_bias: 1.6,
            ..default()
        },
        SunDisk::EARTH,
        Transform::default().looking_to(SUN_DIRECTION, Vec3::Y),
        // Mountain shadows are baked into the ground, so shadow maps only cover the near field.
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            minimum_distance: 20.0,
            first_cascade_far_bound: 260.0,
            maximum_distance: tuning.graphics.shadow_distance,
            overlap_proportion: 0.15,
        }
        .build(),
    ));

    commands.spawn((
        Sea,
        Mesh3d(
            meshes.add(
                Plane3d::new(Vec3::Y, Vec2::splat(70_000.0))
                    .mesh()
                    .subdivisions(24),
            ),
        ),
        MeshMaterial3d(water.add(ExtendedMaterial {
            base: StandardMaterial {
                perceptual_roughness: 0.2,
                reflectance: 0.45,
                ..default()
            },
            extension: WaterExtension {
                noise: noise.0.clone(),
                coast: coast.map.clone(),
                coast_around: coast.around.clone(),
                settings: WaterSettings {
                    map_half: terrain::HALF,
                    glitter: tuning.light.glitter,
                },
            },
        })),
        NotShadowCaster,
        NoFrustumCulling,
    ));

    spawn_clouds(&mut commands, &mut meshes, &mut puffs, &noise);
}

/// Clean air, and the dust in it that glows around the sun.
fn air(light: &LightTuning) -> ScatteringMedium {
    let mut medium = ScatteringMedium::earth(256, 256);
    medium.terms[0].scattering *= light.air;
    // Bevy's dust swallows nine tenths of the light and makes the sky dull. Real dust scatters it.
    medium.terms[1].scattering = Vec3::splat(4.0e-6 * light.dust);
    medium.terms[1].absorption = Vec3::splat(0.44e-6 * light.dust);
    medium
}

/// Applies the section `light` of `tuning.ron`, at the start and when a restart has read other values.
pub fn light(
    tuning: Res<Tuning>,
    mut used: Local<Option<LightTuning>>,
    mut commands: Commands,
    atmosphere: Single<&Atmosphere>,
    mut sun: Single<&mut DirectionalLight>,
    mut mediums: ResMut<Assets<ScatteringMedium>>,
    sea: Single<&MeshMaterial3d<WaterMaterial>>,
    mut water: ResMut<Assets<WaterMaterial>>,
    camera: Single<(Entity, &AtmosphereEnvironmentMapLight), With<Camera3d>>,
) {
    let light = &tuning.light;
    if used.as_ref() == Some(light) {
        return;
    }
    if let Some(mut medium) = mediums.get_mut(&atmosphere.medium) {
        *medium = air(light);
    }
    if let Some(mut water) = water.get_mut(&sea.0) {
        water.extension.settings.glitter = light.glitter;
    }
    let color = |(red, green, blue)| Color::linear_rgb(red, green, blue);
    sun.color = color(light.sun_color);
    let (camera, sky) = *camera;
    commands.entity(camera).insert((
        Exposure {
            ev100: light.exposure,
        },
        // Has to be inserted again to have an effect.
        AtmosphereEnvironmentMapLight {
            intensity: light.shade,
            ..sky.clone()
        },
        // The blue of the air hardly separates far mountains. This begins slowly, so that near things stay
        // clear, and then takes over. It belongs to the materials, so no instrument and no mark has it.
        DistanceFog {
            color: color(light.haze_color),
            falloff: FogFalloff::from_visibility_contrast_squared(light.haze_distance, 0.5),
            ..default()
        },
    ));
    *used = Some(light.clone());
}

fn spawn_clouds(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    puffs: &mut Assets<PuffMaterial>,
    noise: &NoiseTexture,
) {
    let mut settings =
        PuffSettings::new(Vec3::new(3.0, 2.75, 2.45), Vec3::new(0.95, 1.12, 1.36), 0.9);
    settings.focus.w = 90.0;
    let material = puffs.add(PuffMaterial {
        settings,
        noise: noise.0.clone(),
    });
    commands.insert_resource(CloudMaterial(material.clone()));

    let mut random = Random::new(21);
    for _ in 0..84 {
        let size = random.range(0.55..1.5);
        let length = random.range(1.0..2.1);
        let mut parts: Vec<_> = (0..random.range(18.0..30.0) as usize)
            .map(|_| {
                let angle = random.range(0.0..std::f32::consts::TAU);
                let spread = random.unit().sqrt();
                let height = random.unit().powf(1.6) * (1.0 - spread * 0.75);
                let radius = random.range(110.0..230.0) * size * (1.0 - 0.5 * spread);
                let centre = Vec3::new(
                    angle.cos() * spread * 420.0 * length,
                    height * 260.0 + radius * 0.3,
                    angle.sin() * spread * 330.0,
                ) * Vec3::new(size, size, size);
                (centre, radius, random.unit(), 0.25 + height, 0.95)
            })
            .collect();
        // Back-to-front for the usual view from above.
        parts.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
        let reach = Vec3::new(1100.0, 650.0, 700.0) * size.max(1.0);
        commands.spawn((
            Cloud,
            Mesh3d(meshes.add(puff_mesh(&parts))),
            MeshMaterial3d(material.clone()),
            Transform::from_xyz(
                random.range(-16_000.0..16_000.0),
                random.range(1050.0..1750.0),
                random.range(-15_000.0..15_000.0),
            )
            .with_rotation(Quat::from_rotation_y(random.range(-0.5..0.5))),
            Aabb::from_min_max(-reach, reach),
            NotShadowCaster,
        ));
    }
}

/// Clouds drift with the wind and wrap around the map; they stay clear of the line of sight.
pub fn animate(
    time: Res<Time>,
    aircraft: Single<&Shown, With<Player>>,
    material: Res<CloudMaterial>,
    mut puffs: ResMut<Assets<PuffMaterial>>,
    mut clouds: Query<&mut Transform, With<Cloud>>,
) {
    for mut transform in &mut clouds {
        transform.translation += Vec3::new(11.0, 0.0, 4.0) * time.delta_secs();
        for axis in [0, 2] {
            if transform.translation[axis] > 16_000.0 {
                transform.translation[axis] -= 32_000.0;
            }
        }
    }
    if let Some(mut material) = puffs.get_mut(&material.0) {
        let clear = material.settings.focus.w;
        material.settings.focus = aircraft.position.extend(clear);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aircraft::Aircraft;

    /// What `light` has set: exposure, light in the shade, share of haze at 6 km, glitter, scattering of the dust.
    fn look(world: &mut World) -> [f32; 5] {
        let mut camera = world.query::<(&Exposure, &AtmosphereEnvironmentMapLight, &DistanceFog)>();
        let (exposure, shade, fog) = camera.single(world).unwrap();
        let FogFalloff::ExponentialSquared { density } = fog.falloff else {
            panic!("another kind of haze");
        };
        let haze = 1.0 - (-(6000.0 * density).powi(2)).exp();
        let (exposure, shade) = (exposure.ev100, shade.intensity);
        let (_, water) = world
            .resource::<Assets<WaterMaterial>>()
            .iter()
            .next()
            .unwrap();
        let glitter = water.extension.settings.glitter;
        let mediums = world.resource::<Assets<ScatteringMedium>>();
        let dust = mediums.iter().next().unwrap().1.terms[1].scattering.x;
        [exposure, shade, haze, glitter, dust]
    }

    #[test]
    fn a_restart_applies_other_light_and_the_same_light_changes_nothing() {
        let mut world = World::new();
        world.insert_resource(Tuning::built_in(Aircraft::F14));
        world.init_resource::<Assets<ScatteringMedium>>();
        world.init_resource::<Assets<WaterMaterial>>();
        let mut mediums = world.resource_mut::<Assets<ScatteringMedium>>();
        let medium = mediums.add(ScatteringMedium::default());
        world.spawn(Atmosphere::earth(medium));
        world.spawn(DirectionalLight::default());
        let water = world
            .resource_mut::<Assets<WaterMaterial>>()
            .add(WaterMaterial {
                base: default(),
                extension: WaterExtension {
                    noise: default(),
                    coast: default(),
                    coast_around: default(),
                    settings: WaterSettings {
                        map_half: 1.0,
                        glitter: 0.0,
                    },
                },
            });
        world.spawn((Sea, MeshMaterial3d(water)));
        world.spawn((
            Camera3d::default(),
            AtmosphereEnvironmentMapLight::default(),
        ));

        let mut schedule = Schedule::default();
        schedule.add_systems(light);
        schedule.run(&mut world);
        let first = look(&mut world);
        let wanted = world.resource::<Tuning>().light.clone();
        assert_eq!(first[..2], [wanted.exposure, wanted.shade]);
        assert_eq!(first[3], wanted.glitter);
        // Targets can be chosen up to 6 km away. The haze leaves them alone.
        assert!(first[2] < 0.05, "{} of a target is hidden", first[2]);

        // A restart reads the file again. Nothing is written, or the sky would be calculated anew each time.
        world.resource_mut::<Tuning>().set_changed();
        world.clear_trackers();
        schedule.run(&mut world);
        let mut camera = world.query::<Ref<DistanceFog>>();
        assert!(!camera.single(&world).unwrap().is_changed());

        let mut tuning = world.resource_mut::<Tuning>();
        tuning.light.exposure += 1.0;
        tuning.light.haze_distance *= 0.5;
        tuning.light.glitter *= 2.0;
        tuning.light.dust *= 2.0;
        schedule.run(&mut world);
        let second = look(&mut world);
        assert_eq!(second[0], first[0] + 1.0);
        assert!(second[2] > first[2] * 3.0);
        assert_eq!(second[3], first[3] * 2.0);
        assert!((second[4] / first[4] - 2.0).abs() < 0.001);
    }
}
