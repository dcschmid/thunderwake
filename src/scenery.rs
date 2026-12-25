//! What gives each part of the coast an outline of its own: the harbour in the east, the sea arch at the side arm in the
//! west, and the listening station where the green valley opens. All of it stands still and is made here.
//!
//! What is large is also solid: `solids` puts boxes around it, small enough to stay inside what is seen.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::{
    landmarks::{Build, CONCRETE, DARK, Obstacle, SLATE, STEEL, TILES, WHITE},
    terrain::{Terrain, TerrainMaterial, TreeMaterial, noise},
};

// ------------------------------------------------------------------------------------------------
// Harbour. Local +X is east, +Z the open sea.

/// The middle of the quay at sea level.
const HARBOUR: Vec3 = Vec3::new(3760.0, 0.0, 150.0);
/// Half the quay, and its height above the sea.
const QUAY: Vec3 = Vec3::new(160.0, 3.6, 95.0);
const QUAY_MIDDLE: f32 = 5.0;
/// The two breakwaters, each from the shore to its light. Between the lights 150 m are open.
const MOLES: [&[(f32, f32)]; 2] = [
    &[
        (-165.0, -50.0),
        (-186.0, 50.0),
        (-180.0, 190.0),
        (-118.0, 310.0),
        (-10.0, 386.0),
        (110.0, 410.0),
    ],
    &[
        (366.0, 60.0),
        (378.0, 170.0),
        (336.0, 285.0),
        (250.0, 346.0),
    ],
];
const MOLE_HEIGHT: f32 = 4.6;
const MOLE_WIDTH: f32 = 9.0;
const CRANES: [f32; 3] = [-105.0, -35.0, 35.0];
const CRANE_AT: f32 = 84.0;
const SILOS: Vec3 = Vec3::new(112.0, 0.0, -52.0);
const SHIP: Vec3 = Vec3::new(-38.0, 0.0, 114.0);
const SHIP_SIZE: Vec3 = Vec3::new(158.0, 8.0, 24.0);

/// Where the town leaves room for the harbour.
pub fn in_harbour(p: Vec2) -> bool {
    let local = p - HARBOUR.xz() - Vec2::new(0.0, QUAY_MIDDLE);
    local.abs().cmplt(QUAY.xz() + 14.0).all()
}

fn harbour_mesh() -> Mesh {
    let mut b = Build::default();
    let on_quay = |x: f32, z: f32| Transform::from_xyz(x, QUAY.y, z);
    b.cuboid(
        &Transform::from_xyz(0.0, QUAY.y - 26.0, QUAY_MIDDLE),
        Vec3::new(2.0 * QUAY.x, 26.0, 2.0 * QUAY.z),
        CONCRETE * 0.75,
    );
    // Halls
    for (i, wall) in [WHITE * 0.75, STEEL, Vec3::new(0.30, 0.17, 0.12)]
        .into_iter()
        .enumerate()
    {
        let at = on_quay(-122.0 + 60.0 * i as f32, -54.0);
        b.cuboid(&at, Vec3::new(50.0, 11.0, 34.0), wall);
        let roof = at.with_translation(at.translation + Vec3::Y * 11.0);
        let cover = if i == 2 { TILES * 0.8 } else { SLATE };
        b.gable(&roof, Vec3::new(52.0, 5.0, 36.0), cover, wall);
    }
    // Silos with the house of the elevator on top
    let silos = SILOS + Vec3::Y * QUAY.y;
    for x in [-24.0, -8.0, 8.0, 24.0] {
        for z in [-8.0, 8.0] {
            b.cylinder(silos + Vec3::new(x, 0.0, z), 8.0, 8.0, 31.0, WHITE);
        }
    }
    b.cuboid(
        &Transform::from_translation(silos + Vec3::Y * 31.0),
        Vec3::new(62.0, 6.0, 10.0),
        WHITE * 0.8,
    );
    b.cuboid(
        &Transform::from_translation(silos + Vec3::X * 37.0),
        Vec3::new(11.0, 43.0, 12.0),
        WHITE * 0.85,
    );
    // Containers in calm colours, some already on board
    let boxes = [
        Vec3::new(0.10, 0.17, 0.22),
        Vec3::new(0.24, 0.13, 0.09),
        Vec3::new(0.38, 0.37, 0.34),
        Vec3::new(0.12, 0.17, 0.12),
        Vec3::new(0.26, 0.21, 0.12),
    ];
    let stack = |b: &mut Build, at: Vec3, number: usize| {
        for level in 0..1 + number * 7 % 3 {
            let at = Transform::from_translation(at + Vec3::Y * 2.6 * level as f32);
            let color = boxes[(number * 3 + level * 2) % boxes.len()];
            b.cuboid(&at, Vec3::new(12.0, 2.5, 7.4), color);
        }
    };
    for number in 0..40 {
        let (column, row) = (number % 10, number / 10);
        // Lanes between the blocks
        let x = -128.0 + 14.5 * column as f32 + 10.0 * (column / 4) as f32;
        let z = -14.0 + 15.0 * row as f32 + 8.0 * (row / 2) as f32;
        if number % 7 != 3 {
            stack(&mut b, Vec3::new(x, QUAY.y, z), number);
        }
    }
    // Ship at the quay, its bridge at the stern
    let ship = Transform::from_translation(SHIP).with_rotation(Quat::from_rotation_y(0.0));
    b.hull(
        &ship,
        SHIP_SIZE,
        Vec3::new(0.055, 0.085, 0.115),
        Vec3::new(0.17, 0.12, 0.09),
    );
    for number in 0..14 {
        let place = Vec3::new(
            -38.0 + 13.6 * (number / 2) as f32,
            SHIP_SIZE.y,
            if number % 2 == 0 { -5.0 } else { 5.0 },
        );
        stack(&mut b, SHIP + place, number + 3);
    }
    let bridge = ship.translation + Vec3::new(-62.0, SHIP_SIZE.y, 0.0);
    b.cuboid(
        &Transform::from_translation(bridge),
        Vec3::new(15.0, 14.0, 20.0),
        WHITE,
    );
    b.cuboid(
        &Transform::from_translation(bridge + Vec3::Y * 14.0),
        Vec3::new(9.0, 3.2, 25.0),
        DARK * 1.5,
    );
    b.cylinder(bridge + Vec3::new(-10.5, 0.0, 0.0), 2.8, 2.4, 20.0, SLATE);
    for x in CRANES {
        crane(&mut b, Vec3::new(x, QUAY.y, CRANE_AT));
    }
    // Jetty with boats
    b.cuboid(
        &Transform::from_xyz(262.0, -14.0, 112.0),
        Vec3::new(5.0, 16.0, 130.0),
        CONCRETE * 0.6,
    );
    for i in 0..8 {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let at = Transform::from_xyz(262.0 + side * 11.0, 0.0, 78.0 + 13.0 * i as f32)
            .with_rotation(Quat::from_rotation_y(if i % 3 == 0 { 0.06 } else { 3.1 }));
        let color = [
            WHITE,
            Vec3::new(0.06, 0.12, 0.18),
            Vec3::new(0.10, 0.16, 0.12),
        ][i % 3];
        b.hull(&at, Vec3::new(15.0, 1.7, 5.0), color, CONCRETE);
        let cabin = at.mul_transform(Transform::from_xyz(-2.0, 1.7, 0.0));
        b.cuboid(&cabin, Vec3::new(4.6, 2.6, 3.2), WHITE);
    }
    // Breakwaters: rubble with a paved way on top
    for mole in MOLES {
        let stone = CONCRETE * 0.55;
        let profile = [
            (-21.0, -12.0, stone),
            (-7.0, 3.4, stone),
            (-MOLE_WIDTH * 0.5, 3.4, CONCRETE * 0.8),
            (-MOLE_WIDTH * 0.5, MOLE_HEIGHT, CONCRETE),
            (MOLE_WIDTH * 0.5, MOLE_HEIGHT, CONCRETE * 0.8),
            (MOLE_WIDTH * 0.5, 3.4, stone),
            (7.0, 3.4, stone),
            (21.0, -12.0, stone),
        ];
        let point = |i: usize, (out, y, _): (f32, f32, Vec3)| {
            let at = |i: usize| Vec2::from(mole[i.min(mole.len() - 1)]);
            let across = (at(i + 1) - at(i.saturating_sub(1))).normalize().perp() * out;
            let p = at(i) + across;
            Vec3::new(p.x, y, p.y)
        };
        for i in 0..mole.len() - 1 {
            for edge in profile.windows(2) {
                let (a, b_) = (edge[0], edge[1]);
                let corners = [point(i, b_), point(i + 1, b_), point(i + 1, a), point(i, a)];
                b.quad(corners, a.2);
            }
        }
        let (x, z) = mole[mole.len() - 1];
        b.cylinder(Vec3::new(x, -12.0, z), 21.0, 7.0, 15.4, stone);
        b.cylinder(Vec3::new(x, 3.4, z), 5.5, 5.5, 1.4, CONCRETE);
        b.cylinder(Vec3::new(x, MOLE_HEIGHT, z), 2.6, 1.8, 11.0, WHITE);
        b.cylinder(Vec3::new(x, MOLE_HEIGHT + 13.0, z), 2.3, 0.3, 1.8, DARK);
    }
    b.mesh()
}

/// Middle of a piece of breakwater on the sea, its local Z along it, and its length.
fn mole_leg(leg: &[(f32, f32)]) -> (Transform, f32) {
    let [a, b] = [leg[0], leg[1]].map(|(x, z)| Vec3::new(x, 0.0, z));
    let way = b - a;
    let turn = Quat::from_rotation_y(way.x.atan2(way.z));
    let at = Transform::from_translation((a + b) * 0.5).with_rotation(turn);
    (at, way.length())
}

/// Gantry crane: four legs, a long arm over the ship and the frame that holds it. 45 m high.
fn crane(b: &mut Build, foot: Vec3) {
    let paint = Vec3::new(0.40, 0.45, 0.47);
    let at = |x: f32, y: f32, z: f32| foot + Vec3::new(x, y, z);
    for x in [-8.0, 8.0] {
        for z in [-9.0, 9.0] {
            b.beam(at(x, 0.0, z), at(x, 33.0, z), 1.8, paint);
        }
        b.beam(at(x, 12.0, -9.0), at(x, 12.0, 9.0), 1.4, paint);
        b.beam(at(x, 33.0, -9.0), at(x, 33.0, 9.0), 1.8, paint);
        b.beam(at(x * 0.4, 33.0, 9.0), at(x * 0.2, 45.0, 5.0), 1.3, paint);
        b.beam(at(x * 0.4, 33.0, -9.0), at(x * 0.2, 45.0, 5.0), 1.3, paint);
        b.beam(at(x * 0.2, 45.0, 5.0), at(x * 0.2, 34.5, 48.0), 0.7, paint);
        b.beam(at(x * 0.2, 45.0, 5.0), at(x * 0.2, 34.5, -30.0), 0.7, paint);
    }
    for z in [-9.0, 9.0] {
        b.beam(at(-9.0, 33.0, z), at(9.0, 33.0, z), 1.8, paint);
    }
    b.beam(at(0.0, 34.0, -34.0), at(0.0, 34.0, 54.0), 3.0, paint);
    let house = Transform::from_translation(at(0.0, 35.0, -20.0));
    b.cuboid(&house, Vec3::new(6.0, 4.5, 11.0), WHITE);
}

// ------------------------------------------------------------------------------------------------
// Listening station

/// The middle one of the three dishes, x and z.
pub const STATION: Vec2 = Vec2::new(4280.0, -2080.0);
const DISHES: [f32; 3] = [-78.0, 0.0, 78.0];
/// Radius and depth of a dish, height of its middle, and how far it looks up in radians.
const DISH: (f32, f32, f32, f32) = (23.0, 7.5, 27.0, 0.72);

/// Local -Z is where the dishes look: south-west, over the airfield and the bay.
fn station_transform() -> Transform {
    Transform::from_xyz(STATION.x, 0.0, STATION.y)
        .with_rotation(Quat::from_rotation_y(-215_f32.to_radians()))
}

/// The foot of each dish, in the space of the station.
fn dish_foot(terrain: &Terrain, x: f32) -> Vec3 {
    let p = station_transform().transform_point(Vec3::X * x);
    Vec3::new(x, terrain.height(p.x, p.z) - 1.0, 0.0)
}

fn station_mesh(terrain: &Terrain) -> Mesh {
    const SIDES: usize = 24;
    const RINGS: usize = 4;
    let (radius, depth, height, up) = DISH;
    let mut b = Build::default();
    for x in DISHES {
        let foot = dish_foot(terrain, x);
        b.cylinder(foot, 13.0, 13.0, 4.5, CONCRETE);
        b.cylinder(foot + Vec3::Y * 4.5, 7.0, 4.2, height - 9.0, WHITE);
        // Local +Y looks into the sky, the bottom of the bowl is at 0.
        let bowl = Transform::from_translation(foot + Vec3::Y * (height - 3.0))
            .with_rotation(Quat::from_rotation_x(up - std::f32::consts::FRAC_PI_2));
        let hub = Transform::from_translation(bowl.transform_point(Vec3::Y * -5.0))
            .with_rotation(bowl.rotation);
        b.tapered(&hub, Vec3::new(9.0, 7.0, 9.0), 1.6, STEEL);
        let rim = |ring: usize, side: usize, lift: f32| {
            let out = ring as f32 / RINGS as f32;
            let angle = side as f32 / SIDES as f32 * std::f32::consts::TAU;
            bowl.transform_point(Vec3::new(
                angle.cos() * out * radius,
                out * out * depth + lift,
                -angle.sin() * out * radius,
            ))
        };
        for side in 0..SIDES {
            for ring in 0..RINGS {
                let inside = |r: usize, s: usize| rim(r, s, 0.5);
                b.quad(
                    [
                        inside(ring, side),
                        inside(ring + 1, side),
                        inside(ring + 1, side + 1),
                        inside(ring, side + 1),
                    ],
                    WHITE * if side % 2 == 0 { 0.95 } else { 0.88 },
                );
                let outside = |r: usize, s: usize| rim(r, s, 0.0);
                b.quad(
                    [
                        outside(ring, side + 1),
                        outside(ring + 1, side + 1),
                        outside(ring + 1, side),
                        outside(ring, side),
                    ],
                    WHITE * if side % 2 == 0 { 0.62 } else { 0.5 },
                );
            }
            b.quad(
                [
                    rim(RINGS, side, 0.0),
                    rim(RINGS, side + 1, 0.0),
                    rim(RINGS, side + 1, 0.5),
                    rim(RINGS, side, 0.5),
                ],
                WHITE,
            );
        }
        // Receiver in the focus on three legs
        let focus = bowl.transform_point(Vec3::Y * 16.0);
        for side in [2, 10, 18] {
            b.beam(rim(RINGS - 1, side, 0.4), focus, 0.8, STEEL);
        }
        let receiver = Transform::from_translation(focus).with_rotation(bowl.rotation);
        b.cuboid(&receiver, Vec3::splat(3.2), STEEL);
    }
    // House of the station
    let behind = Vec3::new(38.0, 0.0, 52.0);
    let p = station_transform().transform_point(behind);
    let ground = Transform::from_translation(behind.with_y(terrain.height(p.x, p.z) - 3.0));
    b.cuboid(&ground, Vec3::new(46.0, 11.0, 15.0), WHITE * 0.85);
    let roof = ground.with_translation(ground.translation + Vec3::Y * 11.0);
    b.cuboid(&roof, Vec3::new(48.0, 1.0, 17.0), SLATE);
    b.mesh()
}

// ------------------------------------------------------------------------------------------------
// Sea arch

/// The middle of the arch on the sea. One foot stands on a skerry, see `terrain::ISLANDS`.
const ARCH: Vec3 = Vec3::new(-6350.0, 0.0, 1650.0);
/// Local +X runs from foot to foot, so that the opening is seen from the bay.
fn arch_transform() -> Transform {
    Transform::from_translation(ARCH).with_rotation(Quat::from_rotation_y(0.775_f32.atan2(0.632)))
}
/// Rock needles beside it: along and across the arch, radius, height above the sea.
const NEEDLES: [(f32, f32, f32, f32); 6] = [
    (-128.0, 26.0, 17.0, 44.0),
    (-176.0, -12.0, 12.0, 27.0),
    (-226.0, 34.0, 8.0, 14.0),
    (142.0, -62.0, 15.0, 36.0),
    (196.0, 38.0, 19.0, 30.0),
    (92.0, 104.0, 9.0, 19.0),
];
/// How far apart the feet are, from the middle, and the height of the middle of the span.
const SPAN: (f32, f32) = (58.0, 37.0);

/// Rock around a line of points with a radius each, uneven by noise, open at both ends if they lie below the sea.
fn rock(path: &[(Vec3, f32)], seed: f32, positions: &mut Vec<[f32; 3]>, indices: &mut Vec<u32>) {
    const SIDES: usize = 16;
    let start = positions.len() as u32;
    let last = path.len() - 1;
    for (i, &(middle, radius)) in path.iter().enumerate() {
        let way = (path[(i + 1).min(last)].0 - path[i.saturating_sub(1)].0).normalize();
        // The arch lies in the plane across local Z, so this never turns over.
        let aside = way.cross(Vec3::Z).normalize_or(Vec3::X);
        let front = aside.cross(way);
        for side in 0..SIDES {
            let (sin, cos) = (side as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
            let out = aside * cos + front * sin;
            let at = middle + out * radius;
            // Layers of rock lie flat: more change with the height than around.
            let rough = noise(Vec2::new(cos * 1.3 + seed, sin * 1.3 + at.y / 26.0))
                + 0.55
                    * noise(Vec2::new(
                        cos * 2.9 - at.y / 9.0,
                        sin * 2.9 + seed + at.x / 21.0,
                    ));
            positions.push((middle + out * radius * (1.0 + 0.34 * rough)).to_array());
        }
    }
    for i in 0..last as u32 {
        for side in 0..SIDES as u32 {
            let next = (side + 1) % SIDES as u32;
            let [a, b] = [side, next].map(|s| start + i * SIDES as u32 + s);
            let [c, d] = [a, b].map(|v| v + SIDES as u32);
            indices.extend([a, c, b, b, c, d]);
        }
    }
}

fn arch_mesh() -> Mesh {
    let (mut positions, mut indices) = (Vec::new(), Vec::new());
    let (reach, top) = SPAN;
    let path: Vec<_> = (0..=26)
        .map(|i| {
            let along = i as f32 / 26.0 * std::f32::consts::PI;
            // Just below 0 at the far end, which has no power.
            let up = along.sin().max(0.0);
            // A foot is wider than the span, and one more than the other.
            let foot = (1.0 - up).powf(1.6);
            let radius = 10.0 + foot * if i < 13 { 13.0 } else { 9.0 };
            let y = -24.0 + (top + 24.0) * up.powf(0.62);
            (Vec3::new(-reach * along.cos(), y, 0.0), radius)
        })
        .collect();
    rock(&path, 3.0, &mut positions, &mut indices);
    for (number, (x, z, radius, height)) in NEEDLES.into_iter().enumerate() {
        const RINGS: usize = 9;
        let lean = Vec3::new(noise(Vec2::splat(x)), 0.0, noise(Vec2::splat(z))) * radius;
        let path: Vec<_> = (0..=RINGS)
            .map(|i| {
                let t = i as f32 / RINGS as f32;
                let round = (1.0 - t.powi(5)).max(0.0) * (1.25 - 0.55 * t);
                let y = -14.0 + (height + 14.0) * t.powf(0.85);
                (Vec3::new(x, y, z) + lean * t, radius * round.max(0.02))
            })
            .collect();
        rock(
            &path,
            11.0 + 7.0 * number as f32,
            &mut positions,
            &mut indices,
        );
    }
    // The shader of the ground paints it: walls are rock, flat tops get some grass.
    let colors = vec![[0.0f32, 1.0, 1.0, 0.0]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
    .with_computed_smooth_normals()
}

// ------------------------------------------------------------------------------------------------

/// The boxes of all this. Nothing here is higher than 54 m, see `nothing_solid_stands_in_the_way`.
pub fn solids(terrain: &Terrain) -> Vec<(Transform, Obstacle)> {
    let harbour = Transform::from_translation(HARBOUR);
    let mut solids = Vec::new();
    let mut add = |place: Transform, from: Vec3, to: Vec3| {
        let (centre, half) = ((from + to) * 0.5, (to - from) * 0.5);
        solids.push((place, Obstacle { centre, half }));
    };
    let quay = QUAY.with_y(0.0);
    let middle = Vec3::Z * QUAY_MIDDLE;
    add(harbour, middle - quay, middle + QUAY);
    add(
        harbour,
        Vec3::new(-146.0, 0.0, -70.0),
        Vec3::new(22.0, 17.0, -38.0),
    );
    add(
        harbour,
        SILOS + Vec3::new(-31.0, 0.0, -14.0),
        SILOS + Vec3::new(42.0, 40.0, 14.0),
    );
    for x in CRANES {
        let foot = Vec3::new(x, QUAY.y, CRANE_AT);
        add(
            harbour,
            foot + Vec3::new(-7.0, 0.0, -8.0),
            foot + Vec3::new(7.0, 42.0, 8.0),
        );
        add(
            harbour,
            foot + Vec3::new(-1.0, 33.0, -32.0),
            foot + Vec3::new(1.0, 35.0, 52.0),
        );
    }
    let ship = SHIP_SIZE * Vec3::new(0.46, 0.0, 0.42);
    add(harbour, SHIP - ship, SHIP + ship + Vec3::Y * 13.0);
    add(
        harbour,
        SHIP + Vec3::new(-69.0, 0.0, -9.0),
        SHIP + Vec3::new(-55.0, 24.0, 9.0),
    );
    for mole in MOLES {
        for leg in mole.windows(2) {
            let (at, length) = mole_leg(leg);
            let half = Vec3::new(MOLE_WIDTH * 0.5, 0.0, length * 0.5);
            add(harbour * at, -half, half + Vec3::Y * MOLE_HEIGHT);
        }
    }

    let (radius, _, height, _) = DISH;
    for x in DISHES {
        let foot = dish_foot(terrain, x);
        let half = Vec3::new(radius * 0.72, 0.0, 7.0);
        add(
            station_transform(),
            foot + Vec3::new(-5.0, 0.0, -5.0),
            foot + Vec3::new(5.0, height - 6.0, 5.0),
        );
        add(
            station_transform(),
            foot + Vec3::Y * (height - 13.0) - half,
            foot + Vec3::Y * (height + 14.0) + half,
        );
    }

    let arch = arch_transform();
    let (reach, top) = SPAN;
    for side in [-1.0, 1.0] {
        let foot = Vec3::X * side * (reach - 3.0);
        add(
            arch,
            foot - Vec3::new(11.0, 0.0, 11.0),
            foot + Vec3::new(11.0, top - 8.0, 11.0),
        );
    }
    add(
        arch,
        Vec3::new(12.0 - reach, top - 9.0, -8.0),
        Vec3::new(reach - 12.0, top + 7.0, 8.0),
    );
    for (x, z, radius, height) in NEEDLES {
        let half = Vec3::new(radius * 0.7, 0.0, radius * 0.7);
        let foot = Vec3::new(x, 0.0, z);
        add(arch, foot - half, foot + half + Vec3::Y * height * 0.85);
    }
    solids
}

pub fn setup(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    terrain: &Terrain,
    painted: &Handle<TreeMaterial>,
    ground: &Handle<TerrainMaterial>,
    lamps: [&Handle<StandardMaterial>; 2],
) {
    commands
        .spawn((
            Transform::from_translation(HARBOUR),
            Mesh3d(meshes.add(harbour_mesh())),
            MeshMaterial3d(painted.clone()),
        ))
        .with_children(|harbour| {
            let lamp = meshes.add(Cylinder::new(1.4, 2.0));
            for (mole, light) in MOLES.iter().zip(lamps) {
                let (x, z) = mole[mole.len() - 1];
                harbour.spawn((
                    Mesh3d(lamp.clone()),
                    MeshMaterial3d(light.clone()),
                    Transform::from_xyz(x, MOLE_HEIGHT + 12.0, z),
                ));
            }
        });
    commands.spawn((
        station_transform(),
        Mesh3d(meshes.add(station_mesh(terrain))),
        MeshMaterial3d(painted.clone()),
    ));
    commands.spawn((
        arch_transform(),
        Mesh3d(meshes.add(arch_mesh())),
        MeshMaterial3d(ground.clone()),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything drawn here, as points in the world.
    fn drawn(terrain: &Terrain) -> Vec<Vec3> {
        [
            (Transform::from_translation(HARBOUR), harbour_mesh()),
            (station_transform(), station_mesh(terrain)),
            (arch_transform(), arch_mesh()),
        ]
        .into_iter()
        .flat_map(|(place, mesh)| {
            let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
            let positions = positions.as_float3().unwrap().to_vec();
            positions
                .into_iter()
                .map(move |p| place.transform_point(Vec3::from(p)))
        })
        .collect()
    }

    /// No invisible walls: each solid box is where something is seen, and does not reach beyond it.
    #[test]
    fn what_is_solid_is_also_seen() {
        let terrain = Terrain::generate();
        let points = drawn(&terrain);
        assert!(points.iter().all(|p| p.is_finite()));
        for (place, solid) in solids(&terrain) {
            let local = place.to_matrix().inverse();
            let (from, to) = (solid.centre - solid.half, solid.centre + solid.half);
            let near = |slack: f32| {
                points
                    .iter()
                    .map(|p| local.transform_point3(*p))
                    .filter(move |p| p.cmpge(from - slack).all() && p.cmple(to + slack).all())
            };
            let at = place.transform_point(solid.centre);
            assert!(near(1.0).count() >= 4, "nothing is seen at {at}");
            // To every side there is something to be seen within a few metres of the end of the box.
            for axis in 0..3 {
                let least = near(9.0).map(|p| p[axis]).fold(f32::MAX, f32::min);
                let most = near(9.0).map(|p| p[axis]).fold(f32::MIN, f32::max);
                assert!(most > to[axis] - 4.0, "{axis} at {at}: {most} {}", to[axis]);
                // The ground hides the lower end.
                assert!(axis == 1 || least < from[axis] + 4.0, "{axis} at {at}");
            }
        }
    }

    /// Whoever dares can fly through the arch, and hits it when missing the opening.
    #[test]
    fn the_arch_is_open() {
        let terrain = Terrain::generate();
        let solids = solids(&terrain);
        let hit = |x: f32, y: f32| {
            (-200..=200).any(|step| {
                let p = arch_transform().transform_point(Vec3::new(x, y, step as f32));
                let solid = solids
                    .iter()
                    .any(|(place, solid)| solid.contains(&GlobalTransform::from(*place), p));
                solid || p.y - 2.6 < terrain.height(p.x, p.z).max(0.0)
            })
        };
        assert!(!hit(0.0, 14.0) && !hit(-18.0, 12.0) && !hit(12.0, 16.0));
        assert!(hit(SPAN.0, 14.0) && hit(-SPAN.0, 14.0) && hit(0.0, SPAN.1));
        assert!(!hit(0.0, 60.0));
    }
}
