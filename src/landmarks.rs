//! Airfield, coastal towns, roads, lighthouse and the aircraft carrier, built from simple solids. What gives the other
//! parts of the coast their outline is in `scenery.rs`.

use std::sync::LazyLock;

use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    math::FloatOrd,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::{
    Random,
    clouds::CloudShadows,
    scenery,
    terrain::{self, GroundMaterial, Terrain, TreeExtension, TreeMaterial},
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
        // Nearly always it is far away, and every shot asks for every box.
        let reach = self.centre.length() + self.half.length() + 4.0;
        if place.translation().distance_squared(point) > reach * reach {
            return false;
        }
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

/// Centre x, centre z, radius, share of the lots in the middle that have a house.
const TOWNS: &[(f32, f32, f32, f32)] = &[
    (4050.0, -120.0, 430.0, 0.95),
    (-450.0, -420.0, 260.0, 0.75),
    (2650.0, 4050.0, 230.0, 0.7),
    (4750.0, -3150.0, 260.0, 0.65),
    (-4000.0, 4290.0, 210.0, 0.8),
];

/// Land without trees around a landmark, so that it is seen: centre x, centre z, radius.
const CLEARINGS: &[(f32, f32, f32)] = &[
    (LIGHTHOUSE.x, LIGHTHOUSE.y, 105.0),
    (scenery::STATION.x, scenery::STATION.y, 230.0),
    (-6230.0, 1503.0, 260.0),
];

/// Fields around the towns: centre x, centre z, radius.
const FARMLAND: &[(f32, f32, f32)] = &[
    (4450.0, -820.0, 560.0),
    (3380.0, -640.0, 430.0),
    (-620.0, -900.0, 330.0),
    (4440.0, -3560.0, 330.0),
    (4900.0, -2560.0, 300.0),
];

pub const LIGHTHOUSE: Vec2 = Vec2::new(900.0, 3300.0);

/// Roads through these places, x and z: along the coast, into the valley, to the back of the airfield, to the station
/// and to the harbour.
const ROADS: &[&[(f32, f32)]] = &[
    &[
        (-450.0, -420.0),
        (-120.0, -330.0),
        (500.0, -410.0),
        (1250.0, -610.0),
        (2050.0, -760.0),
        (2850.0, -640.0),
        (3500.0, -330.0),
        (3800.0, -170.0),
        (4050.0, -120.0),
    ],
    &[
        (4050.0, -120.0),
        (4210.0, -600.0),
        (4640.0, -1050.0),
        (4900.0, -1550.0),
        (4800.0, -2100.0),
        (4880.0, -2550.0),
        (4640.0, -2900.0),
        (4670.0, -3390.0),
    ],
    &[
        (3500.0, -330.0),
        (3420.0, -900.0),
        (3240.0, -1430.0),
        (2750.0, -1620.0),
        (2250.0, -1530.0),
        (1960.0, -1440.0),
    ],
    &[(4900.0, -1550.0), (4650.0, -1880.0), (4400.0, -2010.0)],
    &[(4050.0, -120.0), (3850.0, -20.0), (3770.0, 70.0)],
];

/// The same roads as smooth curves with a point every 20 m or so.
static ROAD_CURVES: LazyLock<Vec<Vec<Vec2>>> = LazyLock::new(|| {
    let curve = |road: &&[(f32, f32)]| -> Vec<Vec2> {
        let at = |i: isize| Vec2::from(road[i.clamp(0, road.len() as isize - 1) as usize]);
        let mut points = Vec::new();
        for i in 0..road.len() as isize - 1 {
            let [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
            let steps = (b.distance(c) / 20.0).ceil() as usize;
            points.extend((0..steps).map(|step| {
                let t = step as f32 / steps as f32;
                // Catmull-Rom
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t)
            }));
        }
        points.push(at(road.len() as isize - 1));
        points
    };
    ROADS.iter().map(curve).collect()
});

/// Metres to the middle of the next road, and never more than some 100 m if there is none.
fn road_distance(p: Vec2) -> f32 {
    const FAR: f32 = 100.0;
    let mut nearest = FAR;
    if p.cmplt(Vec2::new(-600.0, -3550.0)).any() || p.cmpgt(Vec2::new(5100.0, 250.0)).any() {
        return nearest;
    }
    for road in ROAD_CURVES.iter() {
        for leg in road.windows(2) {
            let way = leg[1] - leg[0];
            if p.distance_squared(leg[0]) < (FAR + 25.0) * (FAR + 25.0) {
                let t = ((p - leg[0]).dot(way) / way.length_squared()).clamp(0.0, 1.0);
                nearest = nearest.min(p.distance(leg[0] + way * t));
            }
        }
    }
    nearest
}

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

/// 1 where trees are cleared: airfield, towns, roads and around landmarks. From there up to 2 the land turns into fields.
pub fn cleared_land(p: Vec2) -> f32 {
    let mut cleared = (1.0 - airfield_distance(p) / 60.0).clamp(0.0, 1.0);
    for &(x, z, radius, _) in TOWNS {
        let d = p.distance(Vec2::new(x, z)) / radius;
        cleared = cleared.max(((1.15 - d) * 4.0).clamp(0.0, 1.0));
    }
    let built = cleared;
    for &(x, z, radius) in CLEARINGS {
        let d = p.distance(Vec2::new(x, z)) / radius;
        cleared = cleared.max(((1.1 - d) * 5.0).clamp(0.0, 1.0));
    }
    cleared = cleared.max((1.7 - road_distance(p) / 12.0).clamp(0.0, 1.0));
    for &(x, z, radius) in FARMLAND {
        // Not a circle, but woods that reach into the fields.
        let d = p.distance(Vec2::new(x, z)) / radius + 0.45 * terrain::noise(p / 210.0 + x);
        let fields = ((1.0 - d) * 6.0).clamp(0.0, 2.0);
        cleared = cleared.max(fields * (1.0 - built));
    }
    cleared
}

// ------------------------------------------------------------------------------------------------
// Solid builder: everything of one place ends up in a single vertex-coloured mesh.

#[derive(Default)]
pub struct Build {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
    /// How much of the sun the mountains take away from what is added next: 0 none, 1 all of it.
    pub shade: f32,
}

const ASPHALT: Vec3 = Vec3::new(0.052, 0.054, 0.058);
pub const CONCRETE: Vec3 = Vec3::new(0.20, 0.195, 0.18);
const PAINT: Vec3 = Vec3::new(0.72, 0.72, 0.70);
const YELLOW: Vec3 = Vec3::new(0.62, 0.42, 0.05);
pub const STEEL: Vec3 = Vec3::new(0.24, 0.27, 0.27);
pub const DARK: Vec3 = Vec3::new(0.03, 0.035, 0.045);
pub const WHITE: Vec3 = Vec3::new(0.62, 0.60, 0.56);
const RED: Vec3 = Vec3::new(0.42, 0.045, 0.03);
/// Roofs: old tiles, slate, sheet metal. Nothing as bright as the marks of the game.
pub const TILES: Vec3 = Vec3::new(0.235, 0.095, 0.055);
pub const SLATE: Vec3 = Vec3::new(0.105, 0.108, 0.115);
const ROAD: Vec3 = Vec3::new(0.125, 0.120, 0.110);

impl Build {
    /// Counter-clockwise seen from outside.
    pub fn quad(&mut self, corners: [Vec3; 4], color: Vec3) {
        let normal = (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .normalize_or(Vec3::Y);
        let start = self.positions.len() as u32;
        for corner in corners {
            self.positions.push(corner.to_array());
            self.normals.push(normal.to_array());
            self.colors.push(color.extend(1.0 - self.shade).to_array());
        }
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| start + i));
    }

    /// Square beam from `a` to `b`.
    pub fn beam(&mut self, a: Vec3, b: Vec3, width: f32, color: Vec3) {
        let turn = Quat::from_rotation_arc(Vec3::Y, (b - a).normalize());
        let at = Transform::from_translation(a).with_rotation(turn);
        self.cuboid(&at, Vec3::new(width, a.distance(b), width), color);
    }

    /// Hull of a ship, bow towards local +X, from the water line at y = 0 up to its deck.
    pub fn hull(&mut self, at: &Transform, size: Vec3, color: Vec3, deck: Vec3) {
        const SIDE: [(f32, f32); 5] = [
            (-0.5, 0.40),
            (-0.43, 0.5),
            (0.27, 0.5),
            (0.42, 0.30),
            (0.5, 0.0),
        ];
        let point = |i: usize, side: f32, y: f32| {
            let (x, z) = SIDE[i];
            // Narrower and shorter at the water.
            let lean = if y > 0.0 { 1.0 } else { 0.93 };
            at.transform_point(Vec3::new(x * lean * size.x, y, side * z * lean * size.z))
        };
        let top = size.y;
        for i in 0..SIDE.len() - 1 {
            let (l, r) = (-1.0, 1.0);
            self.quad(
                [
                    point(i, r, -2.0),
                    point(i + 1, r, -2.0),
                    point(i + 1, r, top),
                    point(i, r, top),
                ],
                color,
            );
            self.quad(
                [
                    point(i + 1, l, -2.0),
                    point(i, l, -2.0),
                    point(i, l, top),
                    point(i + 1, l, top),
                ],
                color,
            );
            self.quad(
                [
                    point(i, r, top),
                    point(i + 1, r, top),
                    point(i + 1, l, top),
                    point(i, l, top),
                ],
                deck,
            );
        }
        self.quad(
            [
                point(0, -1.0, -2.0),
                point(0, 1.0, -2.0),
                point(0, 1.0, top),
                point(0, -1.0, top),
            ],
            color,
        );
    }

    /// Ribbon on the ground, 5 to 8 m long pieces between the points where `wanted`. Lies as close as it can without the ground
    /// showing through, see `ROAD_BIAS` for the rest.
    fn road(
        &mut self,
        terrain: &Terrain,
        origin: Vec3,
        points: &[Vec2],
        width: f32,
        wanted: impl Fn(Vec2) -> bool,
    ) {
        let on_ground = |p: Vec2| Vec3::new(p.x, terrain.height(p.x, p.y) + 0.3, p.y) - origin;
        let across = |i: usize| {
            let way = points[(i + 1).min(points.len() - 1)] - points[i.saturating_sub(1)];
            way.normalize().perp() * width * 0.5
        };
        for i in 0..points.len() - 1 {
            let (a, b) = (points[i], points[i + 1]);
            let (side_a, side_b) = (across(i), across(i + 1));
            let pieces = (a.distance(b) / 8.0).ceil() as usize;
            for piece in 0..pieces {
                let at = |step: usize| {
                    let t = step as f32 / pieces as f32;
                    (a.lerp(b, t), side_a.lerp(side_b, t))
                };
                let ((p, side_p), (q, side_q)) = (at(piece), at(piece + 1));
                let middle = (p + q) * 0.5;
                if !wanted(middle) {
                    continue;
                }
                self.shade = 1.0 - terrain.sunlight(middle, terrain.height(middle.x, middle.y));
                // In two halves, because the ground is not flat across the road either.
                for (left, right) in [(1.0, 0.0), (0.0, -1.0)] {
                    self.quad(
                        [
                            on_ground(p + side_p * left),
                            on_ground(q + side_q * left),
                            on_ground(q + side_q * right),
                            on_ground(p + side_p * right),
                        ],
                        ROAD,
                    );
                }
            }
        }
        self.shade = 0.0;
    }

    /// Round crown on a short trunk, for gardens. Like the broadleaf trees of the woods.
    fn tree(&mut self, at: Vec3, size: f32, color: Vec3) {
        const SIDES: usize = 5;
        let ring = |i: usize, radius: f32, y: f32| {
            let angle = i as f32 / SIDES as f32 * std::f32::consts::TAU + at.x;
            at + Vec3::new(angle.cos() * radius, y, -angle.sin() * radius) * size
        };
        let top = at + Vec3::Y * 9.5 * size;
        for i in 0..SIDES {
            self.quad(
                [
                    ring(i, 2.3, 1.8),
                    ring(i + 1, 2.3, 1.8),
                    ring(i + 1, 3.4, 5.6),
                    ring(i, 3.4, 5.6),
                ],
                color * 0.7,
            );
            self.quad([ring(i, 3.4, 5.6), ring(i + 1, 3.4, 5.6), top, top], color);
        }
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
    pub fn cuboid(&mut self, at: &Transform, size: Vec3, color: Vec3) {
        self.tapered(at, size, 1.0, color);
    }

    pub fn tapered(&mut self, at: &Transform, size: Vec3, top: f32, color: Vec3) {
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
    pub fn gable(&mut self, at: &Transform, size: Vec3, color: Vec3, wall: Vec3) {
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
    pub fn cylinder(&mut self, at: Vec3, bottom: f32, top: f32, height: f32, color: Vec3) {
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

    pub fn mesh(self) -> Mesh {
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

/// Draws roads a little closer than they are: from far away the ground has fewer triangles and would cut through them.
const ROAD_BIAS: f32 = 12_000.0;
const ROAD_DISTANCE: f32 = 3600.0;

/// Everything solid that stands still, with its box. The hull and the island of the carrier are the only others.
/// No box is higher than 52 m above ground or sea, because enemies come down to 60 m, see `enemy::BUILDINGS`.
pub fn solids(terrain: &Terrain) -> Vec<(Transform, Obstacle)> {
    let field = airfield_transform();
    let tower = Obstacle {
        centre: Vec3::new(150.0, 20.0, -262.0),
        half: Vec3::new(9.0, 20.0, 9.0),
    };
    let hangars = Obstacle {
        centre: Vec3::new(-190.0, 9.0, -300.0),
        half: Vec3::new(130.0, 9.0, 24.0),
    };
    let lighthouse = Obstacle {
        centre: Vec3::Y * 24.0,
        half: Vec3::new(5.0, 24.0, 5.0),
    };
    let mut solids = vec![
        (field, tower),
        (field, hangars),
        (lighthouse_transform(terrain), lighthouse),
    ];
    solids.extend(scenery::solids(terrain));
    solids
}

fn lighthouse_transform(terrain: &Terrain) -> Transform {
    let Vec2 { x, y: z } = LIGHTHOUSE;
    Transform::from_xyz(x, terrain.height(x, z) - 0.5, z)
}

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    noise: Res<NoiseTexture>,
    clouds: Res<CloudShadows>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shaded: ResMut<Assets<TreeMaterial>>,
    assets: Res<AssetServer>,
    terrain: Res<Terrain>,
    ground: Res<GroundMaterial>,
) {
    let mut paint = |depth_bias: f32| {
        shaded.add(TreeMaterial {
            base: StandardMaterial {
                perceptual_roughness: 0.85,
                reflectance: 0.3,
                depth_bias,
                ..default()
            },
            extension: TreeExtension {
                clouds: clouds.0.clone(),
            },
        })
    };
    let (painted, road_paint) = (paint(0.0), paint(ROAD_BIAS));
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
    let [f14, f16]: [Handle<WorldAsset>; 2] = ["models/f14_parked.glb", "models/f16_parked.glb"]
        .map(|file| assets.load(GltfAssetLabel::Scene(0).from_asset(file)));

    for solid in solids(&terrain) {
        commands.spawn(solid);
    }
    scenery::setup(
        &mut commands,
        &mut meshes,
        &terrain,
        &painted,
        &ground.0,
        [&red_lamp, &green_lamp],
    );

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
            for i in 0..6 {
                let jet = if i % 3 == 2 { &f14 } else { &f16 };
                let x = -270.0 + i as f32 * 27.0;
                field.spawn((
                    WorldAssetRoot(jet.clone()),
                    Transform::from_xyz(x, 0.25, -196.0).with_rotation(Quat::from_rotation_y(3.4)),
                ));
            }
        });

    // --- Towns and roads ---
    let mut random = Random::new(5);
    let mut spawn_roads = |commands: &mut Commands, roads: Build, origin: Vec3| {
        commands.spawn((
            Transform::from_translation(origin),
            Mesh3d(meshes.add(roads.mesh())),
            MeshMaterial3d(road_paint.clone()),
            NotShadowCaster,
            terrain::seen_up_to(ROAD_DISTANCE),
        ));
    };
    let mut towns = Vec::new();
    for &(x, z, radius, share) in TOWNS {
        let town = town(&terrain, Vec2::new(x, z), radius, share, &mut random);
        spawn_roads(&mut commands, town.streets, town.origin);
        towns.push((town.houses, town.origin));
    }
    for road in ROAD_CURVES.iter() {
        for start in (0..road.len() - 1).step_by(40) {
            // The last point is also the first of the next part.
            let part = &road[start..(start + 41).min(road.len())];
            let middle = part[part.len() / 2];
            let origin = Vec3::new(middle.x, 0.0, middle.y);
            let mut roads = Build::default();
            roads.road(&terrain, origin, part, 8.0, |p| {
                terrain.height(p.x, p.y) > 2.0
            });
            spawn_roads(&mut commands, roads, origin);
        }
    }
    for (houses, origin) in towns {
        commands.spawn((
            Transform::from_translation(origin),
            Mesh3d(meshes.add(houses.mesh())),
            MeshMaterial3d(painted.clone()),
        ));
    }

    // --- Lighthouse on the island in front of the bay ---
    commands
        .spawn((
            lighthouse_transform(&terrain),
            Mesh3d(meshes.add(lighthouse_mesh(&terrain))),
            MeshMaterial3d(painted.clone()),
        ))
        .with_child((
            Mesh3d(meshes.add(Cylinder::new(2.6, 4.0))),
            MeshMaterial3d(warm_lamp.clone()),
            Transform::from_xyz(0.0, 42.6, 0.0),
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
            // Foam without a shadow, or the water below its thin end turns dark.
            ship.spawn((
                Mesh3d(meshes.add(wake_mesh())),
                MeshMaterial3d(wake),
                NotShadowCaster,
            ));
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
                    WorldAssetRoot(f14.clone()),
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
    // Tower: a slim shaft with a wide round cab, all glass
    let tower = Vec3::new(150.0, 0.0, -262.0);
    b.cuboid(
        &Transform::from_translation(tower + Vec3::new(-22.0, 0.0, 0.0)),
        Vec3::new(52.0, 9.0, 18.0),
        WHITE,
    );
    b.cuboid(
        &Transform::from_translation(tower + Vec3::new(-22.0, 9.0, 0.0)),
        Vec3::new(40.0, 1.0, 12.0),
        SLATE,
    );
    for (y, bottom, top, height, color) in [
        (0.0, 5.0, 3.9, 25.0, WHITE),
        (25.0, 3.9, 8.6, 3.0, WHITE),
        (28.0, 8.6, 10.2, 5.2, DARK),
        (33.2, 10.9, 10.9, 1.1, WHITE),
        (34.3, 3.4, 3.0, 2.6, STEEL),
        (36.9, 0.4, 0.15, 9.0, RED),
    ] {
        b.cylinder(tower + Vec3::Y * y, bottom, top, height, color);
    }
    // Barracks, fuel farm, radar dome
    for i in 0..5 {
        let at = Transform::from_xyz(250.0 + i as f32 * 34.0, 0.0, -300.0);
        b.cuboid(&at, Vec3::new(24.0, 7.0, 46.0), WHITE * 0.8);
        let roof = Transform::from_xyz(at.translation.x, 7.0, -300.0)
            .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
        b.gable(&roof, Vec3::new(49.0, 5.0, 27.0), TILES * 0.8, WHITE * 0.7);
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

fn lighthouse_mesh(terrain: &Terrain) -> Mesh {
    let mut b = Build::default();
    for (y, bottom, top, height, color) in [
        (0.0, 6.4, 5.5, 13.0, WHITE),
        (13.0, 5.5, 4.8, 9.0, RED),
        (22.0, 4.8, 4.2, 9.0, WHITE),
        (31.0, 4.2, 3.8, 7.5, RED),
        (38.5, 5.4, 5.4, 1.2, WHITE),
        (39.7, 3.2, 3.2, 1.0, DARK),
        (44.5, 3.9, 0.4, 3.2, DARK),
    ] {
        b.cylinder(Vec3::Y * y, bottom, top, height, color);
    }
    // House of the keeper
    let foot = lighthouse_transform(terrain).translation;
    let place = Vec2::new(16.0, 9.0);
    let ground = terrain.height(foot.x + place.x, foot.z + place.y) - foot.y;
    let house = Transform::from_xyz(place.x, ground - 4.0, place.y)
        .with_rotation(Quat::from_rotation_y(0.5));
    b.cuboid(&house, Vec3::new(18.0, 9.5, 9.0), WHITE);
    let roof = house.with_translation(house.translation + Vec3::Y * 9.5);
    b.gable(&roof, Vec3::new(19.4, 4.2, 10.6), SLATE, WHITE);
    b.mesh()
}

/// Everything around `origin`, the middle of the town at sea level.
struct Town {
    origin: Vec3,
    houses: Build,
    streets: Build,
    /// Where houses stand, on the map.
    #[cfg_attr(not(test), allow(dead_code))]
    places: Vec<Vec2>,
}

/// Streets at right angles with houses and gardens along them, close in the middle and loose at the edge.
fn town(terrain: &Terrain, centre: Vec2, radius: f32, share: f32, random: &mut Random) -> Town {
    const WALLS: [Vec3; 5] = [
        Vec3::new(0.60, 0.57, 0.50),
        Vec3::new(0.52, 0.44, 0.32),
        Vec3::new(0.62, 0.62, 0.60),
        Vec3::new(0.36, 0.21, 0.15),
        Vec3::new(0.42, 0.45, 0.45),
    ];
    /// Metres between the streets and between the ways across, houses between two ways across.
    const ROW: f32 = 54.0;
    const BLOCK: f32 = 96.0;
    const HOUSES: [f32; 4] = [15.5, 37.0, 58.5, 80.0];
    let origin = Vec3::new(centre.x, 0.0, centre.y);
    let (mut b, mut streets) = (Build::default(), Build::default());
    let turn = random.range(-0.5..0.5);
    let on_map = |local: Vec2| centre + Vec2::from_angle(turn).rotate(local);
    let ground_at = |p: Vec2| {
        let around = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y, Vec2::ZERO]
            .map(|d| terrain.height(p.x + d.x * 9.0, p.y + d.y * 9.0));
        let lowest = around.into_iter().fold(f32::MAX, f32::min);
        (lowest, around.into_iter().fold(f32::MIN, f32::max) - lowest)
    };
    let free =
        |p: Vec2| airfield_distance(p) > 80.0 && road_distance(p) > 15.0 && !scenery::in_harbour(p);
    // A church makes each town recognisable from the air. It stands in the middle of the block where most room is left.
    let church = [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)]
        .map(|(x, z)| Vec2::new(x * BLOCK * 0.5, z * ROW * 0.5))
        .into_iter()
        .max_by_key(|place| {
            let p = on_map(*place);
            FloatOrd(road_distance(p).min(40.0) - 4.0 * ground_at(p).1)
        })
        .unwrap();
    let (rows, blocks) = ((radius / ROW) as i32, (radius / BLOCK) as i32 + 1);
    let mut places = Vec::new();
    for row in -rows..=rows {
        for block in -blocks..blocks {
            for along in HOUSES {
                for side in [-1.0, 1.0] {
                    let [place, height, depth, long, color, other, garden] =
                        std::array::from_fn(|_| random.unit());
                    let size = Vec3::new(12.0 + 5.5 * long, 5.0 + 3.5 * height, 8.5 + 3.0 * depth);
                    let local = Vec2::new(
                        block as f32 * BLOCK + along + place * 3.0,
                        row as f32 * ROW + side * (6.5 + size.z * 0.5),
                    );
                    let out = local.length() / radius;
                    let p = on_map(local);
                    let (lowest, rise) = ground_at(p);
                    if out > 1.0
                        || local.distance(church) < 33.0
                        || other > share * (1.0 - 0.7 * out * out)
                        || lowest < 5.0
                        || rise > 7.0
                        || !free(p)
                    {
                        continue;
                    }
                    places.push(p);
                    b.shade = 1.0 - terrain.sunlight(p, lowest);
                    // The middle of a town that is large enough has houses with more floors.
                    let city = ((0.42 - out) * 6.0).clamp(0.0, 1.0)
                        * ((radius - 300.0) / 100.0).clamp(0.0, 1.0);
                    let size = size + Vec3::new(3.0, 5.0 * (0.6 + height), 1.5) * city;
                    let at =
                        Transform::from_translation(Vec3::new(p.x, lowest - 0.5, p.y) - origin)
                            .with_rotation(Quat::from_rotation_y(-turn));
                    let wall = WALLS[(color * 4.99) as usize];
                    let body = size.with_y(size.y + rise);
                    b.cuboid(&at, body, wall);
                    let roof = at.with_translation(at.translation + Vec3::Y * body.y);
                    let cover = TILES.lerp(SLATE, if depth < 0.3 { 1.0 } else { long * 0.5 });
                    b.gable(
                        &roof,
                        Vec3::new(size.x + 1.4, size.z * 0.42, size.z + 1.6),
                        cover,
                        wall,
                    );
                    if garden < 0.5 - 0.4 * city {
                        let behind =
                            local + Vec2::new(place * 12.0 - 6.0, side * (9.0 + 4.0 * depth));
                        let p = on_map(behind);
                        let foot = Vec3::new(p.x, terrain.height(p.x, p.y) - 0.5, p.y) - origin;
                        let green = Vec3::new(0.036, 0.064, 0.016)
                            .lerp(Vec3::new(0.085, 0.100, 0.026), long);
                        b.tree(foot, 0.8 + 0.7 * height, green);
                    }
                }
            }
        }
    }
    // Only where somebody lives.
    let used = |p: Vec2| {
        terrain.height(p.x, p.y) > 5.0
            && airfield_distance(p) > 40.0
            && !scenery::in_harbour(p)
            && places.iter().any(|house| house.distance(p) < 27.0)
    };
    for row in -rows..=rows {
        let z = row as f32 * ROW;
        let ends = [-radius, radius].map(|x| on_map(Vec2::new(x, z)));
        streets.road(terrain, origin, &ends, 6.0, used);
    }
    for block in -blocks..=blocks {
        let x = block as f32 * BLOCK;
        let ends = [-radius, radius].map(|z| on_map(Vec2::new(x, z)));
        streets.road(terrain, origin, &ends, 6.0, used);
    }

    let p = on_map(church);
    let (lowest, rise) = ground_at(p);
    b.shade = 1.0 - terrain.sunlight(p, lowest);
    let at = Transform::from_translation(Vec3::new(p.x, lowest - 1.0, p.y) - origin)
        .with_rotation(Quat::from_rotation_y(-turn));
    b.cuboid(&at, Vec3::new(30.0, 13.0 + rise, 14.0), WHITE);
    b.gable(
        &at.with_translation(at.translation + Vec3::Y * (13.0 + rise)),
        Vec3::new(31.0, 8.0, 15.5),
        TILES,
        WHITE,
    );
    let spire = at.mul_transform(Transform::from_xyz(-19.0, 0.0, 0.0));
    b.cuboid(&spire, Vec3::new(9.0, 25.0 + rise, 9.0), WHITE);
    b.tapered(
        &spire.with_translation(spire.translation + Vec3::Y * (25.0 + rise)),
        Vec3::new(9.6, 17.0, 9.6),
        0.02,
        SLATE,
    );
    Town {
        origin,
        houses: b,
        streets,
        places,
    }
}

/// Foam trail behind the ship and bow waves along the hull. Behind the stern they follow the circle it has come along.
fn wake_mesh() -> Mesh {
    const PIECES: usize = 8;
    const STERN: f32 = 150.0;
    let bent = |x: f32, z: f32| {
        let (sin, cos) = ((z - STERN).max(0.0) / CARRIER_RADIUS).sin_cos();
        let to_middle = CARRIER_RADIUS - x;
        [
            CARRIER_RADIUS - to_middle * cos,
            0.6,
            z.min(STERN) + to_middle * sin,
        ]
    };
    let mut b = Build::default();
    let mut strip = |points: &[(f32, f32, f32, f32)]| {
        let points: Vec<_> = points
            .windows(2)
            .flat_map(|pair| {
                let [a, b] = [pair[0], pair[1]].map(|(x, z, w, a)| Vec4::new(x, z, w, a));
                (0..=PIECES).map(move |i| a.lerp(b, i as f32 / PIECES as f32).into())
            })
            .collect();
        for pair in points.windows(2) {
            let [(x0, z0, w0, a0), (x1, z1, w1, a1)]: [(f32, f32, f32, f32); 2] =
                [pair[0], pair[1]];
            // Soft edges: transparent rim, opaque middle.
            for side in [-1.0f32, 1.0] {
                let start = b.positions.len() as u32;
                for (x, z, w, a) in [(x0, z0, w0, a0), (x1, z1, w1, a1)] {
                    for (offset, alpha) in [(0.0, a), (side * w, 0.0)] {
                        b.positions.push(bent(x + offset, z));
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

    /// Every town has its houses, on dry and gentle ground, not on a road and not in the harbour, and always the same ones.
    #[test]
    fn towns_have_houses_on_good_ground() {
        let terrain = Terrain::generate();
        let build = || -> Vec<Town> {
            let mut random = Random::new(5);
            let mut build = |&(x, z, radius, share): &(f32, f32, f32, f32)| {
                town(&terrain, Vec2::new(x, z), radius, share, &mut random)
            };
            TOWNS.iter().map(&mut build).collect()
        };
        let (towns, again) = (build(), build());
        for (town, same) in towns.iter().zip(&again) {
            let count = town.places.len();
            assert!(count > 25, "{count} houses at {}", town.origin);
            assert_eq!(town.houses.positions, same.houses.positions);
            assert_eq!(town.streets.positions, same.streets.positions);
            for p in &town.places {
                let height = terrain.height(p.x, p.y);
                assert!(height >= 5.0, "{height} at {p}");
                assert!(road_distance(*p) > 15.0 && airfield_distance(*p) > 80.0);
                assert!(!scenery::in_harbour(*p));
            }
            // Every street lies on the ground.
            for corner in &town.streets.positions {
                let p = Vec3::from(*corner) + town.origin;
                let above = p.y - terrain.height(p.x, p.z);
                assert!((0.2..0.4).contains(&above), "{above} at {p}");
            }
        }
        assert!(towns[0].places.len() > 250, "the first one is a real town");
    }

    /// The roads lead over land that a road can take, and past everything solid.
    #[test]
    fn roads_run_over_gentle_dry_land() {
        let terrain = Terrain::generate();
        let solids = solids(&terrain);
        for road in ROAD_CURVES.iter() {
            for leg in road.windows(2) {
                let [a, b] = [leg[0], leg[1]].map(|p| terrain.height(p.x, p.y));
                assert!(a > 2.0, "{a} m above the sea at {}", leg[0]);
                let slope = (a - b).abs() / leg[0].distance(leg[1]);
                assert!(slope < 0.2, "{slope} at {}", leg[0]);
                let p = Vec3::new(leg[0].x, a + 1.0, leg[0].y);
                let free = |(place, solid): &(Transform, Obstacle)| {
                    // The quay is the end of the road to the harbour.
                    solid.half.y < 2.0 || !solid.contains(&GlobalTransform::from(*place), p)
                };
                assert!(solids.iter().all(free), "something solid at {p}");
            }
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
