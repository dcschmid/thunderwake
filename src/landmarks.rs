//! Airfield, coastal towns, lighthouse and the aircraft carrier, built from simple solids.

use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::{
    Random,
    terrain::Terrain,
    textures::{self, NoiseTexture},
};

/// A box that destroys the aircraft on contact, in local space of its entity.
#[derive(Component)]
pub struct Obstacle {
    pub centre: Vec3,
    pub half: Vec3,
}

impl Obstacle {
    pub fn contains(&self, place: &GlobalTransform, point: Vec3) -> bool {
        let local = place.affine().inverse().transform_point3(point) - self.centre;
        // Two metres of fuselage around the aircraft centre.
        local.abs().cmple(self.half + 2.0).all()
    }
}

// ------------------------------------------------------------------------------------------------
// Layout, shared with the terrain

const AIRFIELD: Vec3 = Vec3::new(1500.0, 21.0, -1000.0);
const AIRFIELD_YAW: f32 = 0.21;
const RUNWAY_LENGTH: f32 = 2400.0;
const RUNWAY_WIDTH: f32 = 52.0;
/// The lane in which a damaged aircraft is brought back, see `ending::recover`: half its length along the runway,
/// its height above it (270 feet on the altimeter) and half its width. The gates at both ends are as wide and as high.
pub const LANE: Vec3 = Vec3::new(RUNWAY_LENGTH * 0.5, 61.3, 45.0);

/// Centre x, centre z, radius, number of houses.
const TOWNS: &[(f32, f32, f32, usize)] = &[
    (4050.0, -120.0, 430.0, 95),
    (-450.0, -420.0, 260.0, 34),
    (2650.0, 4050.0, 230.0, 26),
    (4750.0, -3150.0, 260.0, 30),
    (-4700.0, 4550.0, 240.0, 22),
];

/// Local X runs along the runway, local +Z points towards the sea.
pub fn airfield_transform() -> Transform {
    Transform::from_translation(AIRFIELD).with_rotation(Quat::from_rotation_y(AIRFIELD_YAW))
}

/// The same directions as in `LANE`, from the middle of the runway.
pub fn in_lane(p: Vec3) -> Vec3 {
    airfield_transform().rotation.inverse() * (p - AIRFIELD)
}

/// Past one end of the runway and flying away from it.
pub fn leaving_runway(p: Vec3, course: Vec3) -> bool {
    let place = in_lane(p).x;
    let course = airfield_transform().rotation.inverse() * course;
    place.abs() > LANE.x && place * course.x > 0.0
}

/// 1 for a course along the runway, in either direction, and 0 for one across it.
pub fn along_runway(course: Vec3) -> f32 {
    let course = airfield_transform().rotation.inverse() * course.with_y(0.0);
    course.normalize_or_zero().x.abs()
}

fn airfield_local(p: Vec2) -> Vec2 {
    let local =
        airfield_transform().rotation.inverse() * (Vec3::new(p.x, 0.0, p.y) - AIRFIELD.with_y(0.0));
    local.xz()
}

/// Distance outside the levelled airfield rectangle.
fn airfield_distance(p: Vec2) -> f32 {
    let outside = (airfield_local(p) - Vec2::new(0.0, -140.0)).abs() - Vec2::new(1420.0, 300.0);
    outside.max(Vec2::ZERO).length()
}

/// (0..1 weight, elevation) of the levelled airfield ground.
pub fn airfield_flatness(p: Vec2) -> (f32, f32) {
    let t = (1.0 - airfield_distance(p) / 520.0).clamp(0.0, 1.0);
    (t * t * (3.0 - 2.0 * t), AIRFIELD.y)
}

/// 1 where trees are cleared: airfield and towns.
pub fn cleared_land(p: Vec2) -> f32 {
    let mut cleared = (1.0 - airfield_distance(p) / 60.0).clamp(0.0, 1.0);
    for &(x, z, radius, _) in TOWNS {
        let d = p.distance(Vec2::new(x, z)) / radius;
        cleared = cleared.max(((1.15 - d) * 4.0).clamp(0.0, 1.0));
    }
    cleared
}

// ------------------------------------------------------------------------------------------------
// Solid builder: everything of one place ends up in a single vertex-coloured mesh.

#[derive(Default)]
struct Build {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

const ASPHALT: Vec3 = Vec3::new(0.052, 0.054, 0.058);
const CONCRETE: Vec3 = Vec3::new(0.20, 0.195, 0.18);
const PAINT: Vec3 = Vec3::new(0.72, 0.72, 0.70);
const YELLOW: Vec3 = Vec3::new(0.62, 0.42, 0.05);
const STEEL: Vec3 = Vec3::new(0.24, 0.27, 0.27);
const DARK: Vec3 = Vec3::new(0.03, 0.035, 0.045);
const WHITE: Vec3 = Vec3::new(0.62, 0.60, 0.56);
const RED: Vec3 = Vec3::new(0.42, 0.045, 0.03);

impl Build {
    /// Counter-clockwise seen from outside.
    fn quad(&mut self, corners: [Vec3; 4], color: Vec3) {
        let normal = (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .normalize_or(Vec3::Y);
        let start = self.positions.len() as u32;
        for corner in corners {
            self.positions.push(corner.to_array());
            self.normals.push(normal.to_array());
            self.colors.push(color.extend(1.0).to_array());
        }
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| start + i));
    }

    /// Flat rectangle on the ground: centre, size along X and Z.
    fn slab(&mut self, at: Vec3, size: Vec2, color: Vec3) {
        let (x, z) = (size.x * 0.5, size.y * 0.5);
        let corner = |sx: f32, sz: f32| at + Vec3::new(sx * x, 0.0, sz * z);
        self.quad(
            [
                corner(-1.0, 1.0),
                corner(1.0, 1.0),
                corner(1.0, -1.0),
                corner(-1.0, -1.0),
            ],
            color,
        );
    }

    /// Box standing on `at` (centre of its base).
    fn cuboid(&mut self, at: &Transform, size: Vec3, color: Vec3) {
        self.tapered(at, size, 1.0, color);
    }

    fn tapered(&mut self, at: &Transform, size: Vec3, top: f32, color: Vec3) {
        let h = size * 0.5;
        let p = |x: f32, y: f32, z: f32| {
            let s = if y > 0.0 { top } else { 1.0 };
            at.transform_point(Vec3::new(x * h.x * s, y * size.y, z * h.z * s))
        };
        let (l, r) = (-1.0, 1.0);
        self.quad(
            [p(l, 0.0, r), p(r, 0.0, r), p(r, 1.0, r), p(l, 1.0, r)],
            color,
        );
        self.quad(
            [p(r, 0.0, l), p(l, 0.0, l), p(l, 1.0, l), p(r, 1.0, l)],
            color,
        );
        self.quad(
            [p(r, 0.0, r), p(r, 0.0, l), p(r, 1.0, l), p(r, 1.0, r)],
            color,
        );
        self.quad(
            [p(l, 0.0, l), p(l, 0.0, r), p(l, 1.0, r), p(l, 1.0, l)],
            color,
        );
        self.quad(
            [p(l, 1.0, r), p(r, 1.0, r), p(r, 1.0, l), p(l, 1.0, l)],
            color,
        );
    }

    /// Gabled roof, ridge along local X.
    fn gable(&mut self, at: &Transform, size: Vec3, color: Vec3, wall: Vec3) {
        let h = size * 0.5;
        let p =
            |x: f32, y: f32, z: f32| at.transform_point(Vec3::new(x * h.x, y * size.y, z * h.z));
        self.quad(
            [
                p(-1.0, 0.0, 1.0),
                p(1.0, 0.0, 1.0),
                p(1.0, 1.0, 0.0),
                p(-1.0, 1.0, 0.0),
            ],
            color,
        );
        self.quad(
            [
                p(1.0, 0.0, -1.0),
                p(-1.0, 0.0, -1.0),
                p(-1.0, 1.0, 0.0),
                p(1.0, 1.0, 0.0),
            ],
            color,
        );
        self.quad(
            [
                p(1.0, 0.0, 1.0),
                p(1.0, 0.0, -1.0),
                p(1.0, 1.0, 0.0),
                p(1.0, 1.0, 0.0),
            ],
            wall,
        );
        self.quad(
            [
                p(-1.0, 0.0, -1.0),
                p(-1.0, 0.0, 1.0),
                p(-1.0, 1.0, 0.0),
                p(-1.0, 1.0, 0.0),
            ],
            wall,
        );
    }

    /// Upright cylinder or cone frustum with a cap.
    fn cylinder(&mut self, at: Vec3, bottom: f32, top: f32, height: f32, color: Vec3) {
        const SIDES: usize = 16;
        let rim = |i: usize, radius: f32, y: f32| {
            let angle = i as f32 / SIDES as f32 * std::f32::consts::TAU;
            at + Vec3::new(angle.cos() * radius, y, -angle.sin() * radius)
        };
        for i in 0..SIDES {
            self.quad(
                [
                    rim(i, bottom, 0.0),
                    rim(i + 1, bottom, 0.0),
                    rim(i + 1, top, height),
                    rim(i, top, height),
                ],
                color,
            );
            let centre = at + Vec3::Y * height;
            self.quad(
                [rim(i, top, height), rim(i + 1, top, height), centre, centre],
                color,
            );
        }
    }

    /// Half-round hangar, opening towards local +Z.
    fn hangar(&mut self, at: &Transform, width: f32, height: f32, depth: f32, color: Vec3) {
        const SIDES: usize = 12;
        let arc = |i: usize, z: f32| {
            let angle = i as f32 / SIDES as f32 * std::f32::consts::PI;
            at.transform_point(Vec3::new(
                angle.cos() * width * 0.5,
                angle.sin() * height,
                z,
            ))
        };
        let (front, back) = (depth * 0.5, -depth * 0.5);
        for i in 0..SIDES {
            self.quad(
                [
                    arc(i, front),
                    arc(i, back),
                    arc(i + 1, back),
                    arc(i + 1, front),
                ],
                color,
            );
            let base = |z: f32| at.transform_point(Vec3::new(0.0, 0.0, z));
            self.quad(
                [
                    arc(i, front - 3.0),
                    arc(i + 1, front - 3.0),
                    base(front - 3.0),
                    base(front - 3.0),
                ],
                DARK,
            );
            self.quad(
                [arc(i + 1, back), arc(i, back), base(back), base(back)],
                color * 0.8,
            );
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

// ------------------------------------------------------------------------------------------------

/// The gates at both ends of the runway, for a damaged aircraft on its way back.
#[derive(Component)]
pub struct Gate;

/// Slowly circling ship.
#[derive(Component)]
pub struct Carrier;

const CARRIER_CIRCLE: Vec3 = Vec3::new(-600.0, 0.0, 4100.0);
const CARRIER_RADIUS: f32 = 900.0;
const CARRIER_SPEED: f32 = 9.0;
/// The model's keel sits this far below the surface, its deck this far above the keel.
const CARRIER_DRAFT: f32 = 9.5;
const CARRIER_DECK: f32 = 28.2;

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    noise: Res<NoiseTexture>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    assets: Res<AssetServer>,
    terrain: Res<Terrain>,
) {
    let painted = materials.add(StandardMaterial {
        perceptual_roughness: 0.85,
        reflectance: 0.3,
        ..default()
    });
    let lamp = |color: LinearRgba| StandardMaterial {
        base_color: Color::BLACK,
        emissive: color * 2600.0,
        ..default()
    };
    let warm_lamp = materials.add(lamp(LinearRgba::rgb(1.0, 0.75, 0.35)));
    let green_lamp = materials.add(lamp(LinearRgba::rgb(0.1, 1.0, 0.35)));
    let red_lamp = materials.add(lamp(LinearRgba::rgb(1.0, 0.08, 0.04)));
    // Much larger than a lamp and flown through from close by, so it stays green instead of white.
    let gate_light = materials.add(StandardMaterial {
        emissive: LinearRgba::rgb(0.0, 2.2, 0.35),
        ..lamp(LinearRgba::BLACK)
    });
    let parked: Handle<WorldAsset> =
        assets.load(GltfAssetLabel::Scene(0).from_asset("models/f14_parked.glb"));

    // --- Airfield ---
    let (edge_lamps, green_lamps, red_lamps) = (
        runway_edge_lamps(),
        runway_end_lamps(-1.0),
        runway_end_lamps(1.0),
    );
    commands
        .spawn((
            airfield_transform(),
            Mesh3d(meshes.add(airfield_mesh())),
            MeshMaterial3d(painted.clone()),
        ))
        .with_children(|field| {
            for (mesh, material) in [
                (edge_lamps, &warm_lamp),
                (green_lamps, &green_lamp),
                (red_lamps, &red_lamp),
            ] {
                field.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(material.clone())));
            }
            field.spawn((
                Gate,
                Mesh3d(meshes.add(gates_mesh())),
                MeshMaterial3d(gate_light),
                NotShadowCaster,
                Visibility::Hidden,
            ));
            for i in 0..5 {
                let x = -250.0 + i as f32 * 27.0;
                field.spawn((
                    WorldAssetRoot(parked.clone()),
                    Transform::from_xyz(x, 0.2, -196.0).with_rotation(Quat::from_rotation_y(3.4)),
                ));
            }
            // Tower and hangars.
            field.spawn((
                Transform::default(),
                Obstacle {
                    centre: Vec3::new(150.0, 20.0, -262.0),
                    half: Vec3::new(8.0, 20.0, 8.0),
                },
            ));
            field.spawn((
                Transform::default(),
                Obstacle {
                    centre: Vec3::new(-190.0, 9.0, -300.0),
                    half: Vec3::new(130.0, 9.0, 24.0),
                },
            ));
        });

    // --- Towns ---
    let mut random = Random::new(5);
    for &(x, z, radius, houses) in TOWNS {
        let mesh = town_mesh(&terrain, Vec2::new(x, z), radius, houses, &mut random);
        commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(painted.clone())));
    }

    // --- Lighthouse on the island in front of the bay ---
    let (x, z) = (900.0, 3300.0);
    let mut light = Build::default();
    light.cylinder(Vec3::ZERO, 5.2, 4.4, 12.0, WHITE);
    light.cylinder(Vec3::Y * 12.0, 4.4, 3.6, 10.0, RED);
    light.cylinder(Vec3::Y * 22.0, 3.6, 3.0, 9.0, WHITE);
    light.cylinder(Vec3::Y * 31.0, 4.4, 4.4, 0.8, DARK);
    light.cylinder(Vec3::Y * 35.0, 3.0, 0.4, 2.6, RED);
    commands
        .spawn((
            Transform::from_xyz(x, terrain.height(x, z) - 0.5, z),
            Mesh3d(meshes.add(light.mesh())),
            MeshMaterial3d(painted.clone()),
            Obstacle {
                centre: Vec3::Y * 19.0,
                half: Vec3::new(4.0, 19.0, 4.0),
            },
        ))
        .with_child((
            Mesh3d(meshes.add(Cylinder::new(2.0, 3.2))),
            MeshMaterial3d(warm_lamp.clone()),
            Transform::from_xyz(0.0, 33.4, 0.0),
        ));

    // --- Carrier: the model's bow points to +Z, the parent moves towards -Z ---
    let wake = materials.add(StandardMaterial {
        base_color_texture: Some(textures::foam(&mut images, &noise)),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 1.0,
        reflectance: 0.0,
        ..default()
    });
    commands
        .spawn((Carrier, Transform::default(), Visibility::default()))
        .with_children(|ship| {
            ship.spawn((
                WorldAssetRoot(
                    assets.load(GltfAssetLabel::Scene(0).from_asset("models/carrier.glb")),
                ),
                Transform::from_xyz(0.0, -CARRIER_DRAFT, 0.0)
                    .with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
            ));
            ship.spawn((Mesh3d(meshes.add(wake_mesh())), MeshMaterial3d(wake)));
            let deck = CARRIER_DECK - CARRIER_DRAFT;
            for (x, z, yaw) in [
                (24.0, 34.0, 0.75),
                (24.0, 14.0, 0.75),
                (24.0, -6.0, 0.75),
                (24.0, -26.0, 0.75),
                (-26.0, 118.0, -2.3),
                (-27.0, 98.0, -2.3),
                (20.0, 132.0, 2.3),
                (-8.0, -118.0, 0.0),
            ] {
                ship.spawn((
                    WorldAssetRoot(parked.clone()),
                    Transform::from_xyz(x, deck, z).with_rotation(Quat::from_rotation_y(yaw)),
                ));
            }
            ship.spawn((
                Transform::default(),
                Obstacle {
                    centre: Vec3::Y * deck * 0.5,
                    half: Vec3::new(36.0, deck * 0.5, 160.0),
                },
            ));
            ship.spawn((
                Transform::default(),
                Obstacle {
                    centre: Vec3::new(28.0, deck + 18.0, 90.0),
                    half: Vec3::new(5.0, 18.0, 13.0),
                },
            ));
        });
}

pub fn sail(time: Res<Time>, mut ship: Single<&mut Transform, With<Carrier>>) {
    let angle = std::f32::consts::PI + time.elapsed_secs() * CARRIER_SPEED / CARRIER_RADIUS;
    let out = Vec3::new(angle.cos(), 0.0, angle.sin());
    let bob = (time.elapsed_secs() * 0.45).sin();
    ship.translation = CARRIER_CIRCLE + out * CARRIER_RADIUS + Vec3::Y * bob * 0.25;
    // Clockwise seen from above: course is the tangent.
    let course = Vec3::new(-angle.sin(), 0.0, angle.cos());
    ship.rotation = Transform::default().looking_to(course, Vec3::Y).rotation
        * Quat::from_rotation_x(bob * 0.004);
}

fn airfield_mesh() -> Mesh {
    let mut b = Build::default();
    let (half, y) = (RUNWAY_LENGTH * 0.5, 0.25);
    // Pavement
    b.slab(
        Vec3::new(0.0, y, 0.0),
        Vec2::new(RUNWAY_LENGTH + 120.0, RUNWAY_WIDTH + 14.0),
        CONCRETE * 0.55,
    );
    b.slab(
        Vec3::new(0.0, y + 0.05, 0.0),
        Vec2::new(RUNWAY_LENGTH, RUNWAY_WIDTH),
        ASPHALT,
    );
    b.slab(
        Vec3::new(0.0, y, -120.0),
        Vec2::new(RUNWAY_LENGTH, 24.0),
        ASPHALT * 1.5,
    );
    for x in [-half + 14.0, -430.0, 430.0, half - 14.0] {
        b.slab(
            Vec3::new(x, y - 0.05, -65.0),
            Vec2::new(26.0, 90.0),
            ASPHALT * 1.5,
        );
    }
    b.slab(
        Vec3::new(-60.0, y - 0.02, -205.0),
        Vec2::new(620.0, 150.0),
        CONCRETE,
    );
    for i in -7..=7 {
        b.slab(
            Vec3::new(-60.0 + i as f32 * 40.0, y + 0.03, -205.0),
            Vec2::new(0.6, 150.0),
            CONCRETE * 0.6,
        );
    }
    // Runway markings
    let paint = y + 0.12;
    let mut x = -half + 190.0;
    while x < half - 170.0 {
        b.slab(Vec3::new(x + 15.0, paint, 0.0), Vec2::new(32.0, 1.1), PAINT);
        x += 56.0;
    }
    for side in [-1.0, 1.0] {
        b.slab(
            Vec3::new(0.0, paint, side * 23.5),
            Vec2::new(RUNWAY_LENGTH - 20.0, 1.1),
            PAINT,
        );
        for i in 0..6 {
            let z = 3.6 + i as f32 * 3.4;
            b.slab(
                Vec3::new(side * (half - 38.0), paint, z),
                Vec2::new(46.0, 1.9),
                PAINT,
            );
            b.slab(
                Vec3::new(side * (half - 38.0), paint, -z),
                Vec2::new(46.0, 1.9),
                PAINT,
            );
        }
        for z in [-9.0, 9.0] {
            b.slab(
                Vec3::new(side * (half - 340.0), paint, z),
                Vec2::new(52.0, 7.0),
                PAINT,
            );
            for (offset, bars) in [(180.0, 3), (500.0, 2), (640.0, 1)] {
                for bar in 0..bars {
                    let z = z + z.signum() * bar as f32 * 3.0;
                    b.slab(
                        Vec3::new(side * (half - offset), paint, z),
                        Vec2::new(24.0, 1.8),
                        PAINT,
                    );
                }
            }
        }
    }
    b.slab(
        Vec3::new(0.0, paint, -120.0),
        Vec2::new(RUNWAY_LENGTH - 30.0, 0.7),
        YELLOW,
    );
    b.slab(
        Vec3::new(-60.0, paint, -160.0),
        Vec2::new(600.0, 0.6),
        YELLOW,
    );

    // Hangars
    for i in 0..4 {
        let at = Transform::from_xyz(-285.0 + i as f32 * 64.0, 0.0, -300.0);
        b.hangar(
            &at,
            54.0,
            17.0,
            46.0,
            STEEL * if i % 2 == 0 { 1.0 } else { 0.85 },
        );
    }
    // Tower with glass cab
    let tower = Vec3::new(150.0, 0.0, -262.0);
    b.cuboid(
        &Transform::from_translation(tower + Vec3::new(-18.0, 0.0, 0.0)),
        Vec3::new(44.0, 9.0, 18.0),
        WHITE,
    );
    b.tapered(
        &Transform::from_translation(tower),
        Vec3::new(11.0, 29.0, 11.0),
        0.8,
        WHITE,
    );
    b.tapered(
        &Transform::from_translation(tower + Vec3::Y * 29.0),
        Vec3::new(11.5, 5.5, 11.5),
        1.22,
        DARK,
    );
    b.cuboid(
        &Transform::from_translation(tower + Vec3::Y * 34.5),
        Vec3::new(15.5, 1.2, 15.5),
        WHITE,
    );
    b.cylinder(tower + Vec3::Y * 35.7, 0.35, 0.15, 9.0, RED);
    // Barracks, fuel farm, radar dome
    for i in 0..5 {
        let at = Transform::from_xyz(250.0 + i as f32 * 34.0, 0.0, -300.0);
        b.cuboid(&at, Vec3::new(24.0, 7.0, 46.0), WHITE * 0.8);
        let roof = Transform::from_xyz(at.translation.x, 7.0, -300.0)
            .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
        b.gable(&roof, Vec3::new(49.0, 5.0, 27.0), RED * 0.55, WHITE * 0.7);
    }
    for i in 0..3 {
        b.cylinder(
            Vec3::new(-420.0 - i as f32 * 34.0, 0.0, -290.0),
            13.0,
            13.0,
            11.0,
            WHITE,
        );
    }
    b.cylinder(Vec3::new(520.0, 0.0, -270.0), 6.0, 5.0, 14.0, WHITE * 0.8);
    for (y, bottom, top, height) in [
        (14.0, 7.0, 10.0, 4.5),
        (18.5, 10.0, 8.6, 5.0),
        (23.5, 8.6, 4.6, 4.0),
        (27.5, 4.6, 0.2, 1.4),
    ] {
        b.cylinder(Vec3::new(520.0, y, -270.0), bottom, top, height, PAINT);
    }
    // Trucks along the apron
    for i in 0..7 {
        let at = Transform::from_xyz(20.0 + i as f32 * 13.0, 0.3, -232.0 + (i % 3) as f32 * 3.0);
        let color = if i % 3 == 0 { YELLOW } else { STEEL * 0.7 };
        b.cuboid(&at, Vec3::new(3.0, 2.6, 7.5), color);
    }
    b.mesh()
}

fn lamps(places: impl Iterator<Item = Vec3>) -> Mesh {
    let mut b = Build::default();
    for place in places {
        b.cuboid(
            &Transform::from_translation(place),
            Vec3::splat(1.0),
            Vec3::ONE,
        );
    }
    b.mesh()
}

fn runway_edge_lamps() -> Mesh {
    lamps((0..=40).flat_map(|i| {
        let x = -RUNWAY_LENGTH * 0.5 + i as f32 * RUNWAY_LENGTH / 40.0;
        [-1.0, 1.0].map(|side| Vec3::new(x, 0.3, side * (RUNWAY_WIDTH * 0.5 + 3.0)))
    }))
}

/// Two posts and a beam at each end of the lane. Only light, nobody can fly into it.
fn gates_mesh() -> Mesh {
    const BAR: f32 = 2.5;
    let mut b = Build::default();
    for end in [-LANE.x, LANE.x] {
        for side in [-LANE.z, LANE.z] {
            let post = Transform::from_xyz(end, 0.0, side);
            b.cuboid(&post, Vec3::new(BAR, LANE.y, BAR), Vec3::ONE);
        }
        let beam = Transform::from_xyz(end, LANE.y, 0.0);
        b.cuboid(&beam, Vec3::new(BAR, BAR, 2.0 * LANE.z + BAR), Vec3::ONE);
    }
    b.mesh()
}

fn runway_end_lamps(end: f32) -> Mesh {
    lamps((-6..=6).map(move |i| Vec3::new(end * (RUNWAY_LENGTH * 0.5 + 8.0), 0.3, i as f32 * 4.0)))
}

/// Houses on a loose street grid, following the ground.
fn town_mesh(
    terrain: &Terrain,
    centre: Vec2,
    radius: f32,
    houses: usize,
    random: &mut Random,
) -> Mesh {
    const WALLS: [Vec3; 4] = [
        Vec3::new(0.60, 0.56, 0.48),
        Vec3::new(0.55, 0.43, 0.29),
        Vec3::new(0.62, 0.62, 0.60),
        Vec3::new(0.40, 0.20, 0.13),
    ];
    let mut b = Build::default();
    let turn = random.range(-0.6..0.6);
    let (mut placed, mut taken) = (0, Vec::<Vec2>::new());
    for _ in 0..houses * 30 {
        if placed == houses {
            break;
        }
        let spread = random.unit().powf(0.7) * radius;
        let angle = random.range(0.0..std::f32::consts::TAU);
        let local = Vec2::from_angle(angle) * spread;
        let snapped = (local / Vec2::new(31.0, 25.0)).round() * Vec2::new(31.0, 25.0);
        let p = centre + Vec2::from_angle(turn).rotate(snapped);
        let ground = terrain.height(p.x, p.y);
        let around = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
            .map(|d| terrain.height(p.x + d.x * 12.0, p.y + d.y * 12.0));
        let lowest = around.into_iter().fold(ground, f32::min);
        let highest = around.into_iter().fold(ground, f32::max);
        let blocked = airfield_distance(p) < 80.0 || taken.iter().any(|t| t.distance(p) < 20.0);
        if lowest < 2.5 || highest - lowest > 9.0 || blocked {
            continue;
        }
        taken.push(p);
        placed += 1;
        let size = Vec3::new(
            random.range(12.0..19.0),
            random.range(5.0..10.0),
            random.range(9.0..13.0),
        );
        let quarter = if random.unit() < 0.5 {
            0.0
        } else {
            std::f32::consts::FRAC_PI_2
        };
        let at = Transform::from_xyz(p.x, lowest - 0.5, p.y).with_rotation(Quat::from_rotation_y(
            -turn + quarter + random.range(-0.06..0.06),
        ));
        let wall = WALLS[(random.unit() * 3.99) as usize];
        let body = size.with_y(size.y + highest - lowest);
        b.cuboid(&at, body, wall);
        let roof = at.with_translation(at.translation + Vec3::Y * body.y);
        let tiles = Vec3::new(0.30, 0.085, 0.045).lerp(Vec3::new(0.13, 0.11, 0.10), random.unit());
        b.gable(
            &roof,
            Vec3::new(size.x + 1.4, size.z * 0.42, size.z + 1.6),
            tiles,
            wall,
        );
    }
    // A church makes each town recognisable from the air.
    let ground = terrain.height(centre.x, centre.y);
    if ground > 2.5 {
        let at = Transform::from_xyz(centre.x, ground - 1.5, centre.y)
            .with_rotation(Quat::from_rotation_y(-turn));
        b.cuboid(&at, Vec3::new(30.0, 13.0, 14.0), WHITE);
        b.gable(
            &at.with_translation(at.translation + Vec3::Y * 13.0),
            Vec3::new(31.0, 8.0, 15.5),
            RED * 0.5,
            WHITE,
        );
        let spire = at.mul_transform(Transform::from_xyz(-19.0, 0.0, 0.0));
        b.cuboid(&spire, Vec3::new(9.0, 25.0, 9.0), WHITE);
        b.tapered(
            &spire.with_translation(spire.translation + Vec3::Y * 25.0),
            Vec3::new(9.6, 17.0, 9.6),
            0.02,
            DARK * 2.0,
        );
    }
    b.mesh()
}

/// Foam trail behind the ship and bow waves along the hull.
fn wake_mesh() -> Mesh {
    let mut b = Build::default();
    let mut strip = |points: &[(f32, f32, f32, f32)]| {
        for pair in points.windows(2) {
            let [(x0, z0, w0, a0), (x1, z1, w1, a1)] = [pair[0], pair[1]];
            // Soft edges: transparent rim, opaque middle.
            for side in [-1.0f32, 1.0] {
                let start = b.positions.len() as u32;
                for (x, z, w, a) in [(x0, z0, w0, a0), (x1, z1, w1, a1)] {
                    for (offset, alpha) in [(0.0, a), (side * w, 0.0)] {
                        b.positions.push([x + offset, 0.6, z]);
                        b.normals.push([0.0, 1.0, 0.0]);
                        b.colors.push([0.75, 0.80, 0.82, alpha]);
                    }
                }
                let order = if side > 0.0 {
                    [0, 2, 1, 1, 2, 3]
                } else {
                    [0, 1, 2, 1, 3, 2]
                };
                b.indices.extend(order.map(|i| start + i));
            }
        }
    };
    strip(&[
        (0.0, 120.0, 16.0, 0.0),
        (0.0, 172.0, 24.0, 0.85),
        (0.0, 420.0, 34.0, 0.42),
        (0.0, 1100.0, 52.0, 0.0),
    ]);
    for side in [-1.0, 1.0] {
        strip(&[
            (0.0, -168.0, 3.0, 0.5),
            (side * 24.0, -110.0, 8.0, 0.6),
            (side * 38.0, 0.0, 12.0, 0.42),
            (side * 76.0, 230.0, 20.0, 0.20),
            (side * 150.0, 640.0, 16.0, 0.0),
        ]);
    }
    let uvs: Vec<_> = b
        .positions
        .iter()
        .map(|p| [p[0] / 70.0, p[2] / 190.0])
        .collect();
    b.mesh().with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn towns_stand_on_buildable_land() {
        for &(x, z, radius, _) in TOWNS {
            let dry = (0..200)
                .map(|i| {
                    Vec2::from_angle(i as f32 * 2.4) * radius * (i as f32 / 200.0).sqrt()
                        + Vec2::new(x, z)
                })
                .filter(|p| crate::terrain::shape(*p) > 3.0)
                .count();
            assert!(
                dry > 90,
                "town at {x},{z}: only {dry} of 200 samples are on land"
            );
        }
    }

    #[test]
    fn obstacle_test_respects_rotation() {
        let obstacle = Obstacle {
            centre: Vec3::ZERO,
            half: Vec3::new(50.0, 5.0, 5.0),
        };
        let turned = GlobalTransform::from(
            Transform::from_xyz(100.0, 0.0, 0.0)
                .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
        );
        assert!(obstacle.contains(&turned, Vec3::new(100.0, 0.0, 45.0)));
        assert!(!obstacle.contains(&turned, Vec3::new(145.0, 0.0, 0.0)));
    }
}
