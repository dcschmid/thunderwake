//! The coast: one height function, sampled into a grid that drives meshes, shading and collision.

use std::ops::Range;

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::VisibilityRange,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    light::NotShadowCaster,
    math::FloatOrd,
    mesh::{Indices, PrimitiveTopology},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat},
    shader::ShaderRef,
};

use crate::{environment::SUN_DIRECTION, landmarks, textures};

/// Grid spacing in metres.
const SPACING: f32 = 12.0;
const CHUNK_QUADS: usize = 128;
const CHUNKS: usize = 16;
const GRID: usize = CHUNKS * CHUNK_QUADS + 1;
/// The detailed map spans -HALF..HALF on both axes.
pub const HALF: f32 = (GRID - 1) as f32 * SPACING * 0.5;

pub type TerrainMaterial = ExtendedMaterial<StandardMaterial, TerrainExtension>;

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct TerrainExtension {
    #[texture(100)]
    #[sampler(101)]
    grass: Handle<Image>,
    #[texture(102)]
    rock: Handle<Image>,
    #[texture(103)]
    rock_normal: Handle<Image>,
    #[texture(104)]
    sand: Handle<Image>,
    #[texture(105)]
    snow: Handle<Image>,
    #[texture(106)]
    #[sampler(107)]
    noise: Handle<Image>,
}

impl MaterialExtension for TerrainExtension {
    fn fragment_shader() -> ShaderRef {
        "shaders/terrain.wesl".into()
    }
}

pub type TreeMaterial = ExtendedMaterial<StandardMaterial, TreeExtension>;

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct TreeExtension {}

impl MaterialExtension for TreeExtension {
    fn fragment_shader() -> ShaderRef {
        "shaders/tree.wesl".into()
    }
}

#[derive(Resource)]
pub struct Terrain {
    heights: Vec<f32>,
}

/// Depth and mountain shadow for the water shader: R = depth (0..40 m), G = sunlight.
#[derive(Resource, Clone)]
pub struct CoastMap(pub Handle<Image>);

// ------------------------------------------------------------------------------------------------
// Shape of the land. x = east, y = south, metres.

/// Winding valleys carved through the mountains: waypoints (x, z, floor height), half width.
/// The fjord connects through a pass to the dry valley behind the airfield, forming a loop.
const FJORD: &[Vec3] = &[
    Vec3::new(-1400.0, 1900.0, -45.0),
    Vec3::new(-1500.0, -900.0, -40.0),
    Vec3::new(-2700.0, -2700.0, -35.0),
    Vec3::new(-1700.0, -4500.0, -30.0),
    Vec3::new(-3000.0, -6300.0, -24.0),
    Vec3::new(-1900.0, -8200.0, -12.0),
    Vec3::new(200.0, -9200.0, 45.0),
    Vec3::new(2400.0, -8500.0, 120.0),
    Vec3::new(3500.0, -6700.0, 95.0),
    Vec3::new(5300.0, -5100.0, 70.0),
    Vec3::new(4500.0, -3100.0, 45.0),
    Vec3::new(5400.0, -1300.0, 26.0),
];
const SIDE_ARM: &[Vec3] = &[
    Vec3::new(-2700.0, -2700.0, -35.0),
    Vec3::new(-4600.0, -3500.0, -30.0),
    Vec3::new(-6000.0, -2300.0, -30.0),
    Vec3::new(-7300.0, -300.0, -35.0),
    Vec3::new(-7600.0, 1900.0, -45.0),
];

/// Centre x, centre z, radius, peak height.
const ISLANDS: &[(f32, f32, f32, f32)] = &[
    (-5000.0, 4300.0, 1250.0, 430.0),
    (-8300.0, 6000.0, 950.0, 270.0),
    (900.0, 3300.0, 420.0, 95.0),
    (2700.0, 4100.0, 760.0, 150.0),
    (5300.0, 5600.0, 1500.0, 540.0),
    (8300.0, 3500.0, 850.0, 220.0),
    (900.0, 7300.0, 560.0, 120.0),
    (-2300.0, 7000.0, 420.0, 80.0),
    (9000.0, 8200.0, 1100.0, 330.0),
    (-5600.0, 8600.0, 700.0, 160.0),
];

fn smooth(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Gradient noise in roughly -1..1.
pub fn noise(p: Vec2) -> f32 {
    let gradient = |ix: i32, iy: i32, d: Vec2| {
        let mut h = (ix as u32).wrapping_mul(0x9E37_79B1) ^ (iy as u32).wrapping_mul(0x85EB_CA77);
        h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
        h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
        h ^= h >> 15;
        const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
        match h & 7 {
            0 => d.x,
            1 => -d.x,
            2 => d.y,
            3 => -d.y,
            4 => (d.x + d.y) * D,
            5 => (d.x - d.y) * D,
            6 => (d.y - d.x) * D,
            _ => -(d.x + d.y) * D,
        }
    };
    let cell = p.floor();
    let f = p - cell;
    let (ix, iy) = (cell.x as i32, cell.y as i32);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let top = gradient(ix, iy, f).lerp(gradient(ix + 1, iy, f - Vec2::X), u.x);
    let bottom =
        gradient(ix, iy + 1, f - Vec2::Y).lerp(gradient(ix + 1, iy + 1, f - Vec2::ONE), u.x);
    top.lerp(bottom, u.y) * 1.5
}

pub fn fbm(mut p: Vec2, octaves: u32) -> f32 {
    let (mut sum, mut amplitude) = (0.0, 0.5);
    for _ in 0..octaves {
        sum += amplitude * noise(p);
        p = Vec2::new(0.8 * p.x - 0.6 * p.y, 0.6 * p.x + 0.8 * p.y) * 2.03 + 17.3;
        amplitude *= 0.5;
    }
    sum
}

/// Sharp mountain ridges, 0..1. Detail concentrates on the ridges, valleys stay smooth.
fn ridged(mut p: Vec2, octaves: u32) -> f32 {
    let (mut sum, mut amplitude, mut weight) = (0.0, 0.55, 1.0);
    for _ in 0..octaves {
        let ridge = (1.0 - noise(p).abs()).max(0.0).powi(2) * weight;
        sum += ridge * amplitude;
        weight = (ridge * 1.6).min(1.0);
        p = Vec2::new(0.8 * p.x - 0.6 * p.y, 0.6 * p.x + 0.8 * p.y) * 2.07 + 31.7;
        amplitude *= 0.48;
    }
    sum
}

/// Distance to a waypoint line and the interpolated floor height there.
fn valley_distance(p: Vec2, line: &[Vec3]) -> (f32, f32) {
    line.windows(2)
        .map(|w| {
            let (a, b) = (w[0].xy(), w[1].xy());
            let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            (p.distance(a.lerp(b, t)), w[0].z.lerp(w[1].z, t))
        })
        .min_by_key(|(distance, _)| FloatOrd(*distance))
        .unwrap()
}

/// Height of the land in metres; negative is sea floor.
pub fn shape(p: Vec2) -> f32 {
    let warp = Vec2::new(noise(p / 2300.0 + 5.2), noise(p / 2300.0 + 91.7));

    // Mainland: beach, coastal plain with low hills, then mountains further inland.
    let coast = -250.0 + 1000.0 * (p.x / 4100.0).sin() + 520.0 * (p.x / 1750.0 + 1.7).sin();
    let inland = coast - p.y + 420.0 * fbm(p / 1300.0, 4);
    let mut h = if inland < 0.0 {
        (inland * 0.085).max(-60.0)
    } else {
        let hills = 0.5 + 0.8 * fbm(p / 1000.0 + 3.0, 4);
        (inland * 0.035).min(16.0) + smooth(150.0, 2200.0, inland) * hills * 85.0
    };
    // Mountains reach the sea in the west and stay back behind the airfield plain.
    let west = 2600.0 * smooth(-1200.0, -5200.0, p.x) + 1200.0 * smooth(7200.0, 9500.0, p.x);
    let mountains = smooth(1700.0, 5200.0, inland + west + 700.0 * noise(p / 2600.0));
    if mountains > 0.0 && inland > -50.0 {
        let ridge = ridged(p / 3300.0 + warp * 0.16, 7);
        let cliffs = smooth(-50.0, 260.0, inland);
        h += mountains * cliffs * (120.0 + 1750.0 * ridge.powf(1.55));
    }

    for &(x, z, radius, peak) in ISLANDS {
        let d = p.distance(Vec2::new(x, z)) / radius;
        if d < 1.7 {
            let t = 1.0 - d - 0.55 * fbm(p / 620.0 + x, 5);
            let island = if t > 0.0 {
                let rock = 0.35 + ridged(p / 900.0 + z, 5);
                (t * radius * 0.05).min(7.0) + peak * smooth(0.05, 0.95, t) * rock
            } else {
                (t * radius * 0.11).max(-60.0)
            };
            h = h.max(island);
        }
    }

    // Valleys, with a wobbling width so the walls never look extruded.
    for (line, half_width, wall) in [(FJORD, 210.0, 620.0), (SIDE_ARM, 170.0, 560.0)] {
        let bent = p + warp * 260.0;
        let (distance, floor) = valley_distance(bent, line);
        let width = half_width * (1.0 + 0.45 * noise(p / 700.0 + 40.0));
        let blend = smooth(width, width + wall, distance + 70.0 * fbm(p / 260.0, 3));
        h = h.min(floor.lerp(h.max(floor), blend));
    }

    // Level ground for the airfield.
    let (flat, elevation) = landmarks::airfield_flatness(p);
    h.lerp(elevation, flat)
}

impl Terrain {
    #[cfg(test)]
    pub fn flat(height: f32) -> Self {
        Self {
            heights: vec![height; GRID * GRID],
        }
    }

    pub fn generate() -> Self {
        let mut heights = vec![0.0; GRID * GRID];
        parallel_rows(&mut heights, GRID, |row, line| {
            for (column, h) in line.iter_mut().enumerate() {
                *h = shape(grid_position(column, row));
            }
        });
        Self { heights }
    }

    /// Bilinear height at a world position. Outside the detailed map the height function is used.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let gx = (x + HALF) / SPACING;
        let gz = (z + HALF) / SPACING;
        if gx < 0.0 || gz < 0.0 || gx >= (GRID - 1) as f32 || gz >= (GRID - 1) as f32 {
            return shape(Vec2::new(x, z));
        }
        let (ix, iz) = (gx as usize, gz as usize);
        let (fx, fz) = (gx - ix as f32, gz - iz as f32);
        let top = self.at(ix, iz).lerp(self.at(ix + 1, iz), fx);
        let bottom = self.at(ix, iz + 1).lerp(self.at(ix + 1, iz + 1), fx);
        top.lerp(bottom, fz)
    }

    fn at(&self, column: usize, row: usize) -> f32 {
        self.heights[row * GRID + column]
    }

    fn at_clamped(&self, column: i32, row: i32) -> f32 {
        let limit = GRID as i32 - 1;
        self.at(
            column.clamp(0, limit) as usize,
            row.clamp(0, limit) as usize,
        )
    }

    fn normal(&self, column: usize, row: usize) -> Vec3 {
        let (c, r) = (column as i32, row as i32);
        let dx = self.at_clamped(c - 1, r) - self.at_clamped(c + 1, r);
        let dz = self.at_clamped(c, r - 1) - self.at_clamped(c, r + 1);
        Vec3::new(dx, 2.0 * SPACING, dz).normalize()
    }

    /// 1 on open ground, lower in gullies and valley floors.
    fn openness(&self, column: usize, row: usize) -> f32 {
        let h = self.at(column, row);
        let mut around = 0.0;
        for (dx, dz) in [
            (0, 1),
            (1, 0),
            (0, -1),
            (-1, 0),
            (1, 1),
            (-1, 1),
            (1, -1),
            (-1, -1),
        ] {
            for step in [4, 14] {
                around += self.at_clamped(column as i32 + dx * step, row as i32 + dz * step);
            }
        }
        (1.0 - (around / 16.0 - h) / 110.0).clamp(0.45, 1.0)
    }

    /// Soft mountain shadow at a point, 1 = full sun. Replaces far shadow maps.
    fn sunlight(&self, column: usize, row: usize, height: f32) -> f32 {
        let sun = -SUN_DIRECTION.normalize();
        let rise = sun.y / sun.xz().length();
        let step = sun.xz().normalize();
        let (mut light, mut distance) = (1.0f32, 2.5f32);
        while distance < 260.0 {
            let c = column as f32 + step.x * distance;
            let r = row as f32 + step.y * distance;
            if c < 0.0 || r < 0.0 || c >= (GRID - 1) as f32 || r >= (GRID - 1) as f32 {
                break;
            }
            let ray = height + 2.0 + rise * distance * SPACING;
            if ray > 2100.0 {
                break;
            }
            let clearance = ray - self.at(c as usize, r as usize);
            light = light.min(0.5 + clearance / (distance * SPACING * 0.05));
            if light <= 0.0 {
                return 0.0;
            }
            distance *= 1.06;
            distance += 0.6;
        }
        light.clamp(0.0, 1.0)
    }
}

fn grid_position(column: usize, row: usize) -> Vec2 {
    Vec2::new(column as f32 * SPACING - HALF, row as f32 * SPACING - HALF)
}

/// 0 = bare, 1 = dense forest.
pub fn forest_density(p: Vec2, height: f32, slope: f32) -> f32 {
    let patches = smooth(-0.12, 0.2, fbm(p / 850.0 + 60.0, 4) + 0.06);
    let altitude =
        smooth(9.0, 24.0, height) * (1.0 - smooth(520.0, 760.0, height + 160.0 * noise(p / 300.0)));
    let steep = 1.0 - smooth(0.62, 0.95, slope);
    let cleared = landmarks::cleared_land(p);
    patches * altitude * steep * (1.0 - cleared)
}

fn parallel_rows<T: Send>(data: &mut [T], width: usize, work: impl Fn(usize, &mut [T]) + Sync) {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let rows = data.len() / width;
    let block = rows.div_ceil(threads);
    std::thread::scope(|scope| {
        for (index, part) in data.chunks_mut(block * width).enumerate() {
            let work = &work;
            scope.spawn(move || {
                for (offset, line) in part.chunks_mut(width).enumerate() {
                    work(index * block + offset, line);
                }
            });
        }
    });
}

// ------------------------------------------------------------------------------------------------
// Meshes

/// Per vertex shading inputs: forest cover, openness, sunlight, cleared land.
fn vertex_data(terrain: &Terrain) -> Vec<[f32; 4]> {
    let mut data = vec![[0.0; 4]; GRID * GRID];
    parallel_rows(&mut data, GRID, |row, line| {
        for (column, out) in line.iter_mut().enumerate() {
            let height = terrain.at(column, row);
            if height < -8.0 {
                *out = [0.0, 1.0, 1.0, 0.0];
                continue;
            }
            let p = grid_position(column, row);
            let normal = terrain.normal(column, row);
            let slope = normal.xz().length() / normal.y;
            *out = [
                forest_density(p, height, slope),
                terrain.openness(column, row),
                terrain.sunlight(column, row, height),
                landmarks::cleared_land(p),
            ];
        }
    });
    data
}

/// One chunk at `step` grid cells per quad, relative to the chunk centre, with a skirt that hides
/// the cracks between neighbouring levels of detail.
fn chunk_mesh(terrain: &Terrain, data: &[[f32; 4]], cx: usize, cz: usize, step: usize) -> Mesh {
    let side = CHUNK_QUADS / step + 1;
    let centre = chunk_centre(cx, cz);
    let (mut positions, mut normals, mut colors) = (vec![], vec![], vec![]);
    let mut push = |i: usize, j: usize, drop: f32| {
        let (column, row) = (cx * CHUNK_QUADS + i * step, cz * CHUNK_QUADS + j * step);
        let p = grid_position(column, row) - centre.xz();
        positions.push([p.x, terrain.at(column, row) - drop, p.y]);
        normals.push(terrain.normal(column, row).to_array());
        colors.push(data[row * GRID + column]);
    };
    for j in 0..side {
        for i in 0..side {
            push(i, j, 0.0);
        }
    }
    let mut indices: Vec<u32> = Vec::with_capacity((side - 1) * (side - 1) * 6 + side * 24);
    for j in 0..side - 1 {
        for i in 0..side - 1 {
            let a = (j * side + i) as u32;
            let (b, c, d) = (a + 1, a + side as u32, a + side as u32 + 1);
            indices.extend([a, c, b, b, c, d]);
        }
    }
    let last = side - 1;
    let skirt = 6.0 * step as f32;
    let edges: [(&dyn Fn(usize) -> (usize, usize), bool); 4] = [
        (&|k| (k, 0), true),
        (&|k| (k, last), false),
        (&|k| (0, k), false),
        (&|k| (last, k), true),
    ];
    let mut base = (side * side) as u32;
    for (edge, flip) in edges {
        for k in 0..side {
            let (i, j) = edge(k);
            push(i, j, skirt);
        }
        for k in 0..last {
            let at = |k: usize| {
                let (i, j) = edge(k);
                (j * side + i) as u32
            };
            let (a, b, c, d) = (at(k), at(k + 1), base + k as u32, base + k as u32 + 1);
            indices.extend(if flip {
                [a, b, c, b, d, c]
            } else {
                [a, c, b, b, c, d]
            });
        }
        base += side as u32;
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

fn chunk_centre(cx: usize, cz: usize) -> Vec3 {
    let half = CHUNK_QUADS / 2;
    let p = grid_position(cx * CHUNK_QUADS + half, cz * CHUNK_QUADS + half);
    Vec3::new(p.x, 0.0, p.y)
}

/// Coarse land beyond the playable map, so mountains and coast continue to the horizon.
fn backdrop_mesh() -> Mesh {
    const CELL: f32 = 384.0;
    const SIDE: usize = 181;
    let origin = -(SIDE as f32 - 1.0) * 0.5 * CELL;
    let place = |i: usize| origin + i as f32 * CELL;
    let mut heights = vec![0.0; SIDE * SIDE];
    parallel_rows(&mut heights, SIDE, |j, line| {
        for (i, h) in line.iter_mut().enumerate() {
            *h = shape(Vec2::new(place(i), place(j)));
        }
    });
    let at = |i: usize, j: usize| heights[j.min(SIDE - 1) * SIDE + i.min(SIDE - 1)];
    let (mut positions, mut normals, mut colors, mut indices) = (vec![], vec![], vec![], vec![]);
    for j in 0..SIDE {
        for i in 0..SIDE {
            let (x, z, h) = (place(i), place(j), at(i, j));
            // Tuck the inner rim under the detailed map.
            let inside = x.abs().max(z.abs()) < HALF + 1.0;
            positions.push([x, if inside { h - 25.0 } else { h }, z]);
            let dx = at(i.saturating_sub(1), j) - at(i + 1, j);
            let dz = at(i, j.saturating_sub(1)) - at(i, j + 1);
            let normal = Vec3::new(dx, 2.0 * CELL, dz).normalize();
            normals.push(normal.to_array());
            let slope = normal.xz().length() / normal.y;
            colors.push([forest_density(Vec2::new(x, z), h, slope), 0.9, 1.0, 0.0]);
            if i + 1 < SIDE && j + 1 < SIDE {
                let covered =
                    place(i).min(place(j)) >= -HALF && place(i + 1).max(place(j + 1)) <= HALF;
                let a = (j * SIDE + i) as u32;
                let (b, c, d) = (a + 1, a + SIDE as u32, a + SIDE as u32 + 1);
                if !covered
                    && at(i, j)
                        .max(at(i + 1, j))
                        .max(at(i, j + 1))
                        .max(at(i + 1, j + 1))
                        > -30.0
                {
                    indices.extend([a, c, b, b, c, d]);
                }
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

/// All trees of one chunk in a single mesh: two stacked five-sided cones per conifer.
fn forest_mesh(terrain: &Terrain, data: &[[f32; 4]], cx: usize, cz: usize) -> Option<Mesh> {
    const SIDES: usize = 5;
    const CELL: f32 = 21.0;
    let size = CHUNK_QUADS as f32 * SPACING;
    let centre = chunk_centre(cx, cz);
    let cells = (size / CELL) as usize;
    let mut random = crate::Random::new((cx * 97 + cz * 7919 + 13) as u64);
    let (mut positions, mut normals, mut colors, mut indices) = (vec![], vec![], vec![], vec![]);

    for j in 0..cells {
        for i in 0..cells {
            let local =
                Vec2::new(i as f32 + random.unit(), j as f32 + random.unit()) * CELL - size * 0.5;
            let (keep, scale, tint) = (random.unit(), random.range(0.7..1.35), random.unit());
            let p = local + centre.xz();
            let h = terrain.height(p.x, p.y);
            if h < 8.0 {
                continue;
            }
            let dx = terrain.height(p.x + 8.0, p.y) - terrain.height(p.x - 8.0, p.y);
            let dz = terrain.height(p.x, p.y + 8.0) - terrain.height(p.x, p.y - 8.0);
            let slope = Vec2::new(dx, dz).length() / 16.0;
            if keep > forest_density(p, h, slope) * 0.95 {
                continue;
            }
            let base = Vec3::new(local.x, h - 1.0, local.y);
            let cell = ((p + HALF) / SPACING).round().as_uvec2();
            let sunlight = data[cell.y as usize * GRID + cell.x as usize][2];
            let dark = Vec3::new(0.020, 0.043, 0.017).lerp(Vec3::new(0.052, 0.078, 0.024), tint);
            for (bottom, top, radius, light) in [(1.5, 13.0, 5.2, 0.75), (8.0, 21.0, 3.6, 1.15)] {
                let start = positions.len() as u32;
                for side in 0..SIDES {
                    let angle = (side as f32 / SIDES as f32 + tint) * std::f32::consts::TAU;
                    let out = Vec3::new(angle.cos(), 0.0, angle.sin());
                    positions.push((base + (out * radius + Vec3::Y * bottom) * scale).to_array());
                    normals.push((out + Vec3::Y * 0.55).normalize().to_array());
                    colors.push((dark * light * 0.7).extend(sunlight).to_array());
                    let next = (side + 1) % SIDES;
                    indices.extend([
                        start + side as u32,
                        start + SIDES as u32,
                        start + next as u32,
                    ]);
                }
                positions.push((base + Vec3::Y * top * scale).to_array());
                normals.push([0.0, 1.0, 0.0]);
                colors.push((dark * light * 1.5).extend(sunlight).to_array());
            }
        }
    }
    (!positions.is_empty()).then(|| {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
    })
}

fn coast_map(terrain: &Terrain) -> Image {
    const SIZE: usize = GRID - 1;
    let mut pixels = vec![[0u8; 2]; SIZE * SIZE];
    parallel_rows(&mut pixels, SIZE, |row, line| {
        for (column, out) in line.iter_mut().enumerate() {
            let depth = -terrain.at(column, row);
            let light = if depth > -4.0 {
                terrain.sunlight(column, row, 0.0)
            } else {
                1.0
            };
            *out = [
                ((depth + 2.0) / 42.0 * 255.0).clamp(0.0, 255.0) as u8,
                (light * 255.0) as u8,
            ];
        }
    });
    let mut image = Image::new(
        Extent3d {
            width: SIZE as u32,
            height: SIZE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels.into_flattened(),
        TextureFormat::Rg8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

// ------------------------------------------------------------------------------------------------

fn abrupt(range: Range<f32>) -> VisibilityRange {
    VisibilityRange {
        start_margin: range.start..range.start,
        end_margin: range.end..range.end,
        use_aabb: false,
    }
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
    mut tree_materials: ResMut<Assets<TreeMaterial>>,
    noise: Res<textures::NoiseTexture>,
    assets: Res<AssetServer>,
) {
    let started = std::time::Instant::now();
    let terrain = Terrain::generate();
    let data = vertex_data(&terrain);
    commands.insert_resource(CoastMap(images.add(coast_map(&terrain))));

    let material = materials.add(ExtendedMaterial {
        base: StandardMaterial {
            perceptual_roughness: 0.95,
            reflectance: 0.25,
            ..default()
        },
        extension: TerrainExtension {
            grass: textures::load_tiling(&assets, "textures/grass.jpg", true),
            rock: textures::load_tiling(&assets, "textures/rock.jpg", true),
            rock_normal: textures::load_tiling(&assets, "textures/rock_normal.jpg", false),
            sand: textures::load_tiling(&assets, "textures/sand.jpg", true),
            snow: textures::load_tiling(&assets, "textures/snow.jpg", true),
            noise: noise.0.clone(),
        },
    });
    let tree_material = tree_materials.add(ExtendedMaterial {
        base: StandardMaterial {
            perceptual_roughness: 0.95,
            reflectance: 0.15,
            ..default()
        },
        extension: TreeExtension {},
    });

    // Build chunk meshes on all cores: (chunk, ground levels of detail, trees).
    type Chunk = Option<(Vec3, Vec<Mesh>, Option<Mesh>)>;
    let mut chunks: Vec<Chunk> = (0..CHUNKS * CHUNKS).map(|_| None).collect();
    parallel_rows(&mut chunks, 1, |index, slot| {
        let (cx, cz) = (index % CHUNKS, index / CHUNKS);
        let above_water = (cz * CHUNK_QUADS..=(cz + 1) * CHUNK_QUADS).any(|row| {
            let start = row * GRID + cx * CHUNK_QUADS;
            terrain.heights[start..=start + CHUNK_QUADS]
                .iter()
                .any(|h| *h > -4.0)
        });
        if above_water {
            let levels = [1, 2, 4, 8].map(|step| chunk_mesh(&terrain, &data, cx, cz, step));
            slot[0] = Some((
                chunk_centre(cx, cz),
                levels.into(),
                forest_mesh(&terrain, &data, cx, cz),
            ));
        }
    });

    const LEVELS: [Range<f32>; 4] = [0.0..2100.0, 2100.0..4200.0, 4200.0..8500.0, 8500.0..1.0e6];
    const TREE_DISTANCE: f32 = 4300.0;
    for (centre, levels, trees) in chunks.into_iter().flatten() {
        for (mesh, range) in levels.into_iter().zip(LEVELS) {
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(centre),
                abrupt(range),
            ));
        }
        if let Some(mesh) = trees {
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(tree_material.clone()),
                Transform::from_translation(centre),
                VisibilityRange {
                    start_margin: 0.0..0.0,
                    end_margin: TREE_DISTANCE - 700.0..TREE_DISTANCE,
                    use_aabb: false,
                },
            ));
        }
    }
    commands.spawn((
        Mesh3d(meshes.add(backdrop_mesh())),
        MeshMaterial3d(material),
        NotShadowCaster,
    ));

    info!("terrain ready in {:.2} s", started.elapsed().as_secs_f32());
    commands.insert_resource(terrain);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        aircraft::Aircraft,
        config::{FlightTuning, Tuning},
        flight::{FlightState, first_contact, keep_in_area, max_turn_rate},
        input::Controls,
    };

    #[test]
    fn map_has_sea_fjord_mountains_islands_and_a_flat_airfield() {
        assert!(
            shape(Vec2::new(-1385.0, 5700.0)) < -5.0,
            "start is over water"
        );
        for waypoint in &FJORD[1..5] {
            assert!(
                shape(waypoint.xy()) < 0.0,
                "fjord is navigable at {waypoint}"
            );
        }
        for &(x, z, _, peak) in ISLANDS {
            let top = (-6..=6)
                .flat_map(|i| {
                    (-6..=6).map(move |j| Vec2::new(x + i as f32 * 50.0, z + j as f32 * 50.0))
                })
                .map(shape)
                .fold(f32::MIN, f32::max);
            assert!(top > peak * 0.25, "island at {x},{z} only reaches {top}");
        }
        let highest = (0..60)
            .flat_map(|i| {
                (0..40)
                    .map(move |j| Vec2::new(i as f32 * 300.0 - 9000.0, -3000.0 - j as f32 * 200.0))
            })
            .map(shape)
            .fold(f32::MIN, f32::max);
        assert!(
            (1000.0..2100.0).contains(&highest),
            "highest peak {highest}"
        );
        for (x, z) in [(-1200.0, 0.0), (0.0, 0.0), (1200.0, 0.0), (0.0, 150.0)] {
            let p = landmarks::airfield_transform().transform_point(Vec3::new(x, 0.0, z));
            assert!(
                (shape(p.xz()) - p.y).abs() < 0.5,
                "runway is level at {x},{z}"
            );
        }
    }

    /// How far it is free to both sides of the best way through a valley, for every 200 m or so of `line`.
    fn free_widths(terrain: &Terrain, line: &[Vec3], above_floor: f32) -> Vec<(f32, Vec2)> {
        let mut widths = Vec::new();
        for leg in line.windows(2) {
            let across = (leg[1].xy() - leg[0].xy()).normalize().perp();
            for step in 0..10 {
                let place = leg[0].lerp(leg[1], step as f32 / 10.0);
                let level = place.z.max(0.0) + above_floor;
                let free = |p: Vec2| terrain.height(p.x, p.y) < level - 20.0;
                let reach = |from: Vec2, way: Vec2| {
                    (0..300)
                        .map(|i| i as f32 * 10.0)
                        .find(|d| !free(from + way * *d))
                        .unwrap_or(3000.0)
                };
                let width = (-20..=20)
                    .map(|i| place.xy() + across * i as f32 * 20.0)
                    .filter(|p| free(*p))
                    .map(|p| reach(p, across) + reach(p, -across))
                    .fold(0.0, f32::max);
                widths.push((width, place.xy()));
            }
        }
        widths
    }

    fn both() -> [FlightTuning; 2] {
        Aircraft::ALL.map(|aircraft| Tuning::built_in(aircraft).flight)
    }

    /// The way in from the sea, the pass and the valley behind the airfield: at the speed of the start both
    /// aircraft can turn around anywhere, 200 m above the floor.
    #[test]
    fn the_valleys_are_open_and_wide_enough_to_turn_around() {
        let terrain = Terrain::generate();
        for t in both() {
            let needed = 2.0 * t.start_speed / max_turn_rate(t.start_speed, &t);
            for line in [FJORD, SIDE_ARM] {
                for (width, place) in free_widths(&terrain, line, 200.0) {
                    assert!(
                        width > needed,
                        "{width:.0} m at {place}, a turn needs {needed:.0} m"
                    );
                }
            }
        }
    }

    /// No land stands in the way of the start, and none comes near the ceiling, also where the autopilot turns.
    #[test]
    fn the_start_is_free_and_the_mountains_stay_below_the_ceiling() {
        let terrain = Terrain::generate();
        for t in both() {
            let start = FlightState::start(&t);
            let ahead = start.velocity() * 10.0;
            for i in 0..=20 {
                for side in [-400.0, -200.0, 0.0, 200.0, 400.0] {
                    let p = start.position + ahead * (i as f32 / 20.0) + Vec3::X * side;
                    assert!(terrain.height(p.x, p.z) < 0.0, "land at {p}");
                }
            }
            for (index, height) in terrain.heights.iter().enumerate() {
                let p = grid_position(index % GRID, index / GRID);
                assert!(
                    p.length() > t.play_radius + 1300.0 || *height < t.ceiling - 1000.0,
                    "{height:.0} m at {p}"
                );
            }
        }
    }

    /// Draws the map with its ways and limits, see `tools/draw_map.sh`, and prints what the environment document says.
    #[test]
    #[ignore = "draws screenshots/map.png and prints sizes, after changes of the land"]
    fn look_at_the_map() {
        let terrain = Terrain::generate();
        let data = vertex_data(&terrain);
        const STEP: usize = 2;
        const SIZE: usize = (GRID - 1) / STEP;
        let mut pixels = vec![[0u8; 4]; SIZE * SIZE];
        for (index, pixel) in pixels.iter_mut().enumerate() {
            let (column, row) = (index % SIZE * STEP, index / SIZE * STEP);
            let height = terrain.at(column, row);
            let normal = terrain.normal(column, row);
            let [forest, _, _, cleared] = data[row * GRID + column];
            let color = if height < 0.0 {
                Vec3::new(0.60, 0.76, 0.80)
                    .lerp(Vec3::new(0.22, 0.42, 0.56), (height / -40.0).min(1.0))
            } else {
                let rock = smooth(0.5, 0.9, normal.xz().length() / normal.y);
                let land = Vec3::new(0.66, 0.72, 0.50).lerp(Vec3::new(0.35, 0.48, 0.30), forest);
                let land = land.lerp(Vec3::new(0.60, 0.57, 0.53), rock);
                let land = land.lerp(Vec3::new(0.86, 0.80, 0.62), 1.0 - smooth(3.0, 7.0, height));
                let land = land.lerp(Vec3::new(0.80, 0.77, 0.70), cleared);
                let land = land.lerp(Vec3::splat(0.95), smooth(900.0, 1300.0, height));
                land * (0.62 + 0.5 * normal.dot(Vec3::new(-0.6, 0.6, -0.5).normalize()).max(0.0))
            };
            let [r, g, b] = (color.clamp(Vec3::ZERO, Vec3::ONE) * 255.0)
                .to_array()
                .map(|c| c as u8);
            *pixel = [r, g, b, 255];
        }
        let picture = Image::new(
            Extent3d {
                width: SIZE as u32,
                height: SIZE as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            pixels.into_flattened(),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD,
        );
        std::fs::create_dir_all("screenshots").unwrap();
        let picture = picture.try_into_dynamic().unwrap();
        picture.save("screenshots/map.png").unwrap();

        let radius = both()[0].play_radius;
        let highest = (0..GRID * GRID)
            .map(|i| (terrain.heights[i], grid_position(i % GRID, i / GRID)))
            .filter(|(_, p)| p.length() < radius)
            .max_by_key(|(height, _)| FloatOrd(*height))
            .unwrap();
        println!("highest land {highest:?}");
        let above_sea = |p: Vec2| terrain.height(p.x, p.y) > 0.0;
        let inside: Vec<_> = (0..GRID * GRID)
            .map(|i| grid_position(i % GRID, i / GRID))
            .filter(|p| p.length() < radius)
            .collect();
        let land = inside.iter().filter(|p| above_sea(**p)).count();
        println!("land {} %", land * 100 / inside.len());
        for (name, line) in [("fjord and valley", FJORD), ("side arm", SIDE_ARM)] {
            let points: Vec<_> = line.iter().map(|p| p.xy()).collect();
            let length: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
            println!("{name}: {length:.0} m long");
            for above in [120.0, 200.0, 400.0] {
                let widths = free_widths(&terrain, line, above);
                let least = widths.iter().min_by_key(|w| FloatOrd(w.0)).unwrap();
                println!(
                    "  {above:.0} m above the floor: at least {:.0} m wide, at {}",
                    least.0, least.1
                );
            }
        }
        for t in both() {
            let across = |speed: f32| 2.0 * speed / max_turn_rate(speed, &t);
            println!(
                "a full turn is {:.0} m wide at the start, {:.0} m at full throttle, {:.0} m with afterburner",
                across(t.start_speed),
                across(t.max_speed),
                across(t.afterburner_speed)
            );
        }

        // Out over the edge at full throttle, in every direction. Without the autopilot for as long as it needs.
        let t = &both()[0];
        let ground = |p: Vec3| terrain.height(p.x, p.z).max(0.0);
        for above in [100.0, 300.0, 600.0] {
            for (pilot, autopilot, climb) in [
                ("straight on without the autopilot", false, 0.0),
                ("autopilot", true, 0.0),
                ("autopilot and stick back", true, 1.0),
            ] {
                let (mut lost, mut at_once) = (0, 0);
                for i in 0..1800 {
                    let angle = (i / 5) as f32 * 1_f32.to_radians();
                    let place = Vec3::new(angle.sin(), 0.0, -angle.cos()) * (t.play_radius - 10.0);
                    let place = place.with_y(ground(place) + above);
                    let heading = angle + (i % 5) as f32 * 0.3 - 0.6;
                    let mut s = FlightState::at(place, heading, t.max_speed, t);
                    for tick in 0..6 * 120 {
                        let mut input = Controls::default();
                        if autopilot {
                            keep_in_area(&mut s, &mut input, t.play_radius);
                        }
                        if s.leaving_area {
                            input.climb = climb;
                        }
                        let from = s.position;
                        s.step(input, t, 1.0 / 120.0);
                        let touches = |p: Vec3| p.y - t.crash_clearance < ground(p);
                        if first_contact(from, s.position, touches).is_some() {
                            lost += 1;
                            at_once += (tick < 240) as u32;
                            break;
                        }
                    }
                }
                println!(
                    "over the edge {above:.0} m above ground, {pilot}: {lost} of 1800 lost in 6 s, {at_once} in the first 2 s"
                );
            }
        }
    }

    #[test]
    fn sampled_height_matches_the_grid() {
        let mut terrain = Terrain {
            heights: vec![0.0; GRID * GRID],
        };
        terrain.heights[5 * GRID + 7] = 100.0;
        let p = grid_position(7, 5);
        assert!((terrain.height(p.x, p.y) - 100.0).abs() < 0.01);
        assert!((terrain.height(p.x + SPACING * 0.5, p.y) - 50.0).abs() < 0.01);
        assert_eq!(terrain.height(p.x + SPACING * 1.5, p.y), 0.0);
    }
}
