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

use crate::{clouds::CloudShadows, environment::SUN_DIRECTION, landmarks, textures};

/// Grid spacing in metres: of the map, and of the land around it that is only looked at.
const SPACING: f32 = 12.0;
const SPACING_AROUND: f32 = 24.0;
const CHUNK_QUADS: usize = 128;
const CHUNKS: usize = 16;
const GRID: usize = CHUNKS * CHUNK_QUADS + 1;
/// The detailed map spans -HALF..HALF on both axes, the land around it twice as far.
pub const HALF: f32 = (GRID - 1) as f32 * SPACING * 0.5;
/// Nobody gets farther away from the middle than this: `play_radius`, and the way until the autopilot has turned.
const REACH: f32 = 13_300.0;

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
    #[texture(108)]
    clouds: Handle<Image>,
}

impl MaterialExtension for TerrainExtension {
    fn fragment_shader() -> ShaderRef {
        "shaders/terrain.wesl".into()
    }
}

/// The ground itself, for rocks that stand on it, see `rock_mesh` and `scenery`.
#[derive(Resource)]
pub struct GroundMaterial(pub Handle<TerrainMaterial>);

/// Trees, and everything else on the ground that has to lie in the shade of mountains and clouds.
pub type TreeMaterial = ExtendedMaterial<StandardMaterial, TreeExtension>;

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct TreeExtension {
    #[texture(100)]
    #[sampler(101)]
    pub clouds: Handle<Image>,
}

impl MaterialExtension for TreeExtension {
    fn fragment_shader() -> ShaderRef {
        "shaders/tree.wesl".into()
    }
}

/// `GRID` x `GRID` heights around the middle of the world.
struct Grid {
    spacing: f32,
    heights: Vec<f32>,
}

/// The land, from the map to what is seen from its edge.
#[derive(Resource)]
pub struct Terrain {
    map: Grid,
    around: Grid,
}

/// Depth and mountain shadow for the water shader: R = depth (0..40 m), G = sunlight.
#[derive(Resource, Clone)]
pub struct CoastMap {
    pub map: Handle<Image>,
    pub around: Handle<Image>,
}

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
    // A skerry that carries one foot of the sea arch, see `scenery::ARCH`.
    (-6230.0, 1503.0, 170.0, 12.0),
];

pub fn smooth(edge0: f32, edge1: f32, x: f32) -> f32 {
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

/// No mountain is higher.
const HIGHEST: f32 = 2100.0;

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
        // High groups, as around the fjord and the pass, and lower, greener land between them.
        let group = 0.5 + 0.55 * smooth(-0.35, 0.3, noise(p / 6200.0 + 3.1));
        h += mountains * cliffs * (120.0 + 1750.0 * group * ridge.powf(1.55));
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

impl Grid {
    fn new(spacing: f32, height: impl Fn(Vec2) -> f32 + Sync) -> Self {
        let mut grid = Self {
            spacing,
            heights: vec![0.0; GRID * GRID],
        };
        let half = grid.half();
        parallel_rows(&mut grid.heights, GRID, |row, line| {
            for (column, h) in line.iter_mut().enumerate() {
                *h = height(Vec2::new(column as f32, row as f32) * spacing - half);
            }
        });
        grid
    }

    fn half(&self) -> f32 {
        (GRID - 1) as f32 * self.spacing * 0.5
    }

    fn place(&self, column: usize, row: usize) -> Vec2 {
        Vec2::new(column as f32, row as f32) * self.spacing - self.half()
    }

    fn at(&self, column: usize, row: usize) -> f32 {
        self.heights[row * GRID + column]
    }

    /// Height on the two triangles that are drawn for this cell close up, so what is seen is what is hit.
    fn height(&self, p: Vec2) -> Option<f32> {
        let cell = (p + self.half()) / self.spacing;
        if cell.min_element() < 0.0 || cell.max_element() >= (GRID - 1) as f32 {
            return None;
        }
        let (column, row) = (cell.x as usize, cell.y as usize);
        let (x, z) = (cell.x.fract(), cell.y.fract());
        let (right, below) = (self.at(column + 1, row), self.at(column, row + 1));
        Some(if x + z < 1.0 {
            let corner = self.at(column, row);
            corner + (right - corner) * x + (below - corner) * z
        } else {
            let corner = self.at(column + 1, row + 1);
            corner + (below - corner) * (1.0 - x) + (right - corner) * (1.0 - z)
        })
    }
}

impl Terrain {
    #[cfg(test)]
    pub fn flat(height: f32) -> Self {
        let flat = |spacing| Grid {
            spacing,
            heights: vec![height; GRID * GRID],
        };
        Self {
            map: flat(SPACING),
            around: flat(SPACING_AROUND),
        }
    }

    pub fn generate() -> Self {
        let map = Grid::new(SPACING, shape);
        // Below the map it only has to agree with it.
        let around = Grid::new(SPACING_AROUND, |p| {
            map.height(p).unwrap_or_else(|| shape(p))
        });
        Self { map, around }
    }

    /// Height of the ground at a world position, exactly as it is drawn close up.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let p = Vec2::new(x, z);
        self.map
            .height(p)
            .or_else(|| self.around.height(p))
            .unwrap_or_else(|| shape(p))
    }

    /// Height of the nearest point, for everything that looks at many of them. None beyond the land around the map.
    fn nearest(&self, p: Vec2) -> Option<f32> {
        for grid in [&self.map, &self.around] {
            let cell = ((p + grid.half()) / grid.spacing).round();
            if cell.min_element() >= 0.0 && cell.max_element() < GRID as f32 {
                return Some(grid.at(cell.x as usize, cell.y as usize));
            }
        }
        None
    }

    /// `reach`: how far to both sides the slope is measured.
    fn normal(&self, p: Vec2, reach: f32) -> Vec3 {
        let at = |p: Vec2| self.nearest(p).unwrap_or_else(|| shape(p));
        let slope = |way: Vec2| at(p - way * reach) - at(p + way * reach);
        Vec3::new(slope(Vec2::X), 2.0 * reach, slope(Vec2::Y)).normalize()
    }

    /// 1 on open ground, lower in gullies and valley floors.
    fn openness(&self, p: Vec2, height: f32) -> f32 {
        let mut around = 0.0;
        for (dx, dz) in [
            (0.0, 1.0),
            (1.0, 0.0),
            (0.0, -1.0),
            (-1.0, 0.0),
            (1.0, 1.0),
            (-1.0, 1.0),
            (1.0, -1.0),
            (-1.0, -1.0),
        ] {
            for step in [48.0, 168.0] {
                around += self.nearest(p + Vec2::new(dx, dz) * step).unwrap_or(height);
            }
        }
        (1.0 - (around / 16.0 - height) / 110.0).clamp(0.45, 1.0)
    }

    /// Soft mountain shadow at a point, 1 = full sun. Replaces far shadow maps.
    pub fn sunlight(&self, p: Vec2, height: f32) -> f32 {
        let sun = -SUN_DIRECTION.normalize();
        let rise = sun.y / sun.xz().length();
        let step = sun.xz().normalize();
        let (mut light, mut distance) = (1.0f32, 30.0f32);
        while distance < 3100.0 {
            let ray = height + 2.0 + rise * distance;
            if ray > HIGHEST {
                break;
            }
            let Some(ground) = self.nearest(p + step * distance) else {
                break;
            };
            let clearance = ray - ground;
            light = light.min(0.5 + clearance / (distance * 0.05));
            if light <= 0.0 {
                return 0.0;
            }
            distance = distance * 1.06 + 7.2;
        }
        light.clamp(0.0, 1.0)
    }
}

/// 0 = bare, 1 = dense forest.
pub fn forest_density(p: Vec2, height: f32, slope: f32) -> f32 {
    let patches = smooth(-0.12, 0.2, fbm(p / 850.0 + 60.0, 4) + 0.06);
    let altitude =
        smooth(9.0, 24.0, height) * (1.0 - smooth(520.0, 760.0, height + 160.0 * noise(p / 300.0)));
    let steep = 1.0 - smooth(0.62, 0.95, slope);
    let cleared = landmarks::cleared_land(p).min(1.0);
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

/// Per vertex shading inputs: forest cover (-1 is bare rock), openness, sunlight, cleared land (from 1 to 2 it turns into fields).
fn vertex_data(terrain: &Terrain, grid: &Grid) -> Vec<[f32; 4]> {
    let mut data = vec![[0.0; 4]; GRID * GRID];
    parallel_rows(&mut data, GRID, |row, line| {
        for (column, out) in line.iter_mut().enumerate() {
            let p = grid.place(column, row);
            if grid.spacing > SPACING && p.abs().max_element() < HALF {
                // Below the map.
                continue;
            }
            let height = grid.at(column, row);
            if height < -8.0 {
                *out = [0.0, 1.0, 1.0, 0.0];
                continue;
            }
            let normal = terrain.normal(p, grid.spacing);
            let slope = normal.xz().length() / normal.y;
            let mut cleared = landmarks::cleared_land(p);
            if cleared > 1.0 {
                // Nobody ploughs a slope.
                cleared *= 1.0 - smooth(0.16, 0.34, slope);
            }
            *out = [
                forest_density(p, height, slope),
                terrain.openness(p, height),
                terrain.sunlight(p, height),
                cleared,
            ];
        }
    });
    data
}

/// One chunk at `step` grid cells per quad, relative to the chunk centre, with a skirt that hides
/// the cracks between neighbouring levels of detail and at the edge of the map.
fn chunk_mesh(
    terrain: &Terrain,
    grid: &Grid,
    data: &[[f32; 4]],
    (cx, cz): (usize, usize),
    step: usize,
) -> Mesh {
    let side = CHUNK_QUADS / step + 1;
    let centre = chunk_centre(grid, cx, cz);
    let (mut positions, mut normals, mut colors) = (vec![], vec![], vec![]);
    let mut push = |i: usize, j: usize, drop: f32| {
        let (column, row) = (cx * CHUNK_QUADS + i * step, cz * CHUNK_QUADS + j * step);
        let place = grid.place(column, row);
        let p = place - centre.xz();
        positions.push([p.x, grid.at(column, row) - drop, p.y]);
        normals.push(terrain.normal(place, grid.spacing).to_array());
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
    let skirt = skirt(grid, step);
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

/// How deep the skirt of a chunk hangs down, deeper than any crack beside it.
fn skirt(grid: &Grid, step: usize) -> f32 {
    40.0 + 0.5 * step as f32 * grid.spacing
}

fn chunk_centre(grid: &Grid, cx: usize, cz: usize) -> Vec3 {
    let half = CHUNK_QUADS / 2;
    let p = grid.place(cx * CHUNK_QUADS + half, cz * CHUNK_QUADS + half);
    Vec3::new(p.x, 0.0, p.y)
}

/// Up to which distance of its centre a chunk of the map is drawn with 1, 2, 4 and 8 cells per quad. Chunks of the land
/// around are twice as large, and so are their distances.
const LEVELS: [(usize, f32); 4] = [(1, 2100.0), (2, 4200.0), (4, 8500.0), (8, 1.0e6)];

/// The levels of a chunk that can ever be seen, with their distances. Nobody comes close to the corners of the map
/// and the far land, so there the fine ones are left out.
fn levels(grid: &Grid, centre: Vec3) -> Vec<(usize, Range<f32>)> {
    let nearest = centre.length() - REACH;
    let mut start = 0.0;
    LEVELS
        .into_iter()
        .map(|(step, end)| (step, end * grid.spacing / SPACING))
        .filter(|(_, end)| *end > nearest)
        .map(|(step, end)| (step, std::mem::replace(&mut start, end)..end))
        .collect()
}

/// Whether a chunk of the land around lies below the map.
fn below_the_map(grid: &Grid, centre: Vec3) -> bool {
    grid.spacing > SPACING && centre.abs().max_element() < HALF
}

/// Coarse land beyond everything else, so mountains and coast continue to the horizon.
fn backdrop_mesh(inner: f32) -> Mesh {
    const CELL: f32 = 384.0;
    const SIDE: usize = 181;
    let origin = -(SIDE as f32 - 1.0) * 0.5 * CELL;
    let place = |i: usize| origin + i as f32 * CELL;
    let mut points = vec![(0.0, Vec3::Y); SIDE * SIDE];
    parallel_rows(&mut points, SIDE, |j, line| {
        for (i, point) in line.iter_mut().enumerate() {
            let p = Vec2::new(place(i), place(j));
            // The slope of the land itself. That of the wide cells would turn every rock into a gentle hill with snow.
            let slope =
                |way: Vec2| shape(p - way * SPACING_AROUND) - shape(p + way * SPACING_AROUND);
            let normal = Vec3::new(slope(Vec2::X), 2.0 * SPACING_AROUND, slope(Vec2::Y));
            *point = (shape(p), normal.normalize());
        }
    });
    let at = |i: usize, j: usize| points[j * SIDE + i].0;
    let (mut positions, mut normals, mut colors, mut indices) = (vec![], vec![], vec![], vec![]);
    for j in 0..SIDE {
        for i in 0..SIDE {
            let (x, z, h) = (place(i), place(j), at(i, j));
            // Tuck the inner rim under the finer land.
            let inside = x.abs().max(z.abs()) < inner + 1.0;
            positions.push([x, if inside { h - 25.0 } else { h }, z]);
            let normal = points[j * SIDE + i].1;
            normals.push(normal.to_array());
            let slope = normal.xz().length() / normal.y;
            colors.push([forest_density(Vec2::new(x, z), h, slope), 0.9, 1.0, 0.0]);
            if i + 1 < SIDE && j + 1 < SIDE {
                let covered =
                    place(i).min(place(j)) >= -inner && place(i + 1).max(place(j + 1)) <= inner;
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

/// Rings of a tree from the bottom to the top: height, radius, brightness. The last one is its tip. A conifer is two
/// stacked cones, a broadleaf tree one round crown.
type Crown = &'static [(f32, f32, f32)];
const CONIFER: &[Crown] = &[
    &[(1.5, 5.2, 0.52), (13.0, 0.0, 1.1)],
    &[(8.0, 3.6, 0.8), (21.0, 0.0, 1.7)],
];
const BROADLEAF: &[Crown] = &[&[
    (2.4, 3.1, 0.42),
    (6.6, 5.3, 0.70),
    (11.6, 4.5, 1.0),
    (15.6, 0.0, 1.25),
]];

/// All trees of one square as large as a chunk of the map in a single mesh, five-sided. `cx` and `cz` count like the chunks
/// of the map and go on beyond it.
fn forest_mesh(terrain: &Terrain, cx: i32, cz: i32) -> Option<Mesh> {
    const SIDES: usize = 5;
    const CELL: f32 = 21.0;
    let size = FOREST;
    let centre = forest_centre(cx, cz);
    let cells = (size / CELL) as usize;
    let mut random = crate::Random::new((cx * 97 + cz * 7919 + 13) as i64 as u64);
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
            // Groves with gaps between them instead of the same trees everywhere.
            let grove = smooth(-0.5, 0.05, noise(p / 95.0 + 7.0));
            if keep > (forest_density(p, h, slope) * 1.2 * grove).min(0.95) {
                continue;
            }
            // Broadleaf woods in the low land, conifers above and between them.
            let leaves =
                smooth(260.0, 90.0, h) * smooth(-0.1, 0.22, noise(p / 460.0 + 21.0) + 0.05);
            let (crowns, dark) = if random.unit() < leaves * 0.75 {
                let (dull, fresh) = (
                    Vec3::new(0.028, 0.055, 0.016),
                    Vec3::new(0.066, 0.090, 0.025),
                );
                (BROADLEAF, dull.lerp(fresh, tint))
            } else {
                let (dull, fresh) = (
                    Vec3::new(0.020, 0.043, 0.017),
                    Vec3::new(0.052, 0.078, 0.024),
                );
                (CONIFER, dull.lerp(fresh, tint))
            };
            let base = Vec3::new(local.x, h - 1.0, local.y);
            let sunlight = terrain.sunlight(p, h);
            for crown in crowns {
                for (ring, &(height, radius, light)) in crown.iter().enumerate() {
                    let start = positions.len() as u32;
                    let color = (dark * light).extend(sunlight).to_array();
                    if ring + 1 == crown.len() {
                        positions.push((base + Vec3::Y * height * scale).to_array());
                        normals.push([0.0, 1.0, 0.0]);
                        colors.push(color);
                        continue;
                    }
                    let tip = ring + 2 == crown.len();
                    let up = 0.55 * ring as f32 + if tip { 0.55 } else { -0.3 };
                    for side in 0..SIDES as u32 {
                        let angle = (side as f32 / SIDES as f32 + tint) * std::f32::consts::TAU;
                        let out = Vec3::new(angle.cos(), 0.0, angle.sin());
                        positions
                            .push((base + (out * radius + Vec3::Y * height) * scale).to_array());
                        normals.push((out + Vec3::Y * up).normalize().to_array());
                        colors.push(color);
                        let next = (side + 1) % SIDES as u32;
                        let above = start + SIDES as u32;
                        if tip {
                            indices.extend([start + side, above, start + next]);
                        } else {
                            indices.extend([start + side, above + side, start + next]);
                            indices.extend([start + next, above + side, above + next]);
                        }
                    }
                }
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

/// Fallen rocks of one square: at the foot of steep walls, along some shores and here and there in the open. They are too
/// small to be solid.
fn rock_mesh(terrain: &Terrain, cx: i32, cz: i32) -> Option<Mesh> {
    const CELL: f32 = 32.0;
    let centre = forest_centre(cx, cz);
    let cells = (FOREST / CELL) as usize;
    let mut random = crate::Random::new((cx * 131 + cz * 5407 + 77) as i64 as u64);
    let (mut positions, mut normals, mut colors) = (vec![], vec![], vec![]);
    for index in 0..cells * cells {
        let cell = Vec2::new((index % cells) as f32, (index / cells) as f32);
        let local = (cell + Vec2::new(random.unit(), random.unit())) * CELL - FOREST * 0.5;
        let chance = random.unit();
        let p = centre.xz() + local;
        let h = terrain.height(p.x, p.y);
        if !(-1.5..1400.0).contains(&h) || landmarks::cleared_land(p) > 0.1 {
            continue;
        }
        let steepness = |p: Vec2| {
            let normal = terrain.normal(p, SPACING);
            normal.xz().length() / normal.y
        };
        let shore = h < 5.0 && noise(p / 320.0 + 9.0) > 0.12;
        let below_a_wall = || {
            steepness(p) < 0.75
                && [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y]
                    .iter()
                    .any(|way| steepness(p + way * 48.0) > 1.15)
        };
        let wanted = if shore {
            0.22
        } else if chance < 0.25 && below_a_wall() {
            0.25
        } else {
            0.006
        };
        if chance > wanted {
            continue;
        }
        for number in 0..random.range(1.0..4.5) as usize {
            let size = random.range(2.2..7.5) / (1.0 + 0.5 * number as f32);
            let beside = Vec2::from_angle(random.range(0.0..std::f32::consts::TAU));
            let at = p + beside * 9.0 * number.min(1) as f32 * random.range(0.6..1.5);
            let ground = terrain.height(at.x, at.y);
            let middle = Vec3::new(at.x, ground + size * 0.12, at.y) - centre;
            let light = terrain.sunlight(at, ground);
            let shape = Vec3::new(random.range(0.8..1.35), random.range(0.6..1.0), 1.0) * size;
            let turn = Quat::from_rotation_y(random.range(0.0..std::f32::consts::TAU));
            for corners in boulder(&mut random) {
                let [a, b, c] = corners.map(|corner| middle + turn * (corner * shape));
                let normal = (b - a).cross(c - a).normalize_or(Vec3::Y).to_array();
                positions.extend([a, b, c].map(|p| p.to_array()));
                normals.extend([normal; 3]);
                colors.extend([[-1.0, 0.9, light, 0.0]; 3]);
            }
        }
    }
    let count = positions.len() as u32;
    (count > 0).then(|| {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32((0..count).collect()))
    })
}

/// A rough lump of rock of about radius 1: six sides, two uneven rings and a top. Nobody sees it from below.
fn boulder(random: &mut crate::Random) -> Vec<[Vec3; 3]> {
    const SIDES: usize = 6;
    let mut ring = |height: f32, radius: f32| -> [Vec3; SIDES] {
        std::array::from_fn(|i| {
            let angle = (i as f32 + random.range(-0.3..0.3)) / SIDES as f32 * std::f32::consts::TAU;
            let out = radius * random.range(0.75..1.2);
            let up = height + random.range(-0.15..0.15);
            Vec3::new(angle.cos() * out, up, -angle.sin() * out)
        })
    };
    let (low, high) = (ring(-0.55, 1.0), ring(0.45, 0.72));
    let top = high.iter().sum::<Vec3>() / SIDES as f32 + Vec3::Y * 0.25;
    (0..SIDES)
        .flat_map(|i| {
            let next = (i + 1) % SIDES;
            [
                [low[i], low[next], high[next]],
                [low[i], high[next], high[i]],
                [high[i], high[next], top],
            ]
        })
        .collect()
}

const FOREST: f32 = CHUNK_QUADS as f32 * SPACING;

fn forest_centre(cx: i32, cz: i32) -> Vec3 {
    let at = |c: i32| (c as f32 + 0.5) * FOREST - HALF;
    Vec3::new(at(cx), 0.0, at(cz))
}

fn coast_map(terrain: &Terrain, grid: &Grid) -> Image {
    const SIZE: usize = GRID - 1;
    let mut pixels = vec![[0u8; 2]; SIZE * SIZE];
    parallel_rows(&mut pixels, SIZE, |row, line| {
        for (column, out) in line.iter_mut().enumerate() {
            // The middle of the texel, between four points.
            let p = grid.place(column, row) + grid.spacing * 0.5;
            if grid.spacing > SPACING && p.abs().max_element() < HALF * 0.95 {
                // The shader never looks below the map, only at its rim.
                continue;
            }
            let corners = [(0, 0), (1, 0), (0, 1), (1, 1)];
            let sum: f32 = corners
                .map(|(x, z)| grid.at(column + x, row + z))
                .iter()
                .sum();
            let depth = sum * -0.25;
            let light = if depth > -4.0 {
                terrain.sunlight(p, 0.0)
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

/// Dissolves on the last 700 m before this distance. Only for the material of the trees.
pub fn seen_up_to(distance: f32) -> VisibilityRange {
    VisibilityRange {
        start_margin: 0.0..0.0,
        end_margin: distance - 700.0..distance,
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
    clouds: Res<CloudShadows>,
    assets: Res<AssetServer>,
) {
    let started = std::time::Instant::now();
    let terrain = Terrain::generate();
    commands.insert_resource(CoastMap {
        map: images.add(coast_map(&terrain, &terrain.map)),
        around: images.add(coast_map(&terrain, &terrain.around)),
    });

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
            clouds: clouds.0.clone(),
        },
    });
    let tree_material = tree_materials.add(ExtendedMaterial {
        base: StandardMaterial {
            perceptual_roughness: 0.95,
            reflectance: 0.15,
            ..default()
        },
        extension: TreeExtension {
            clouds: clouds.0.clone(),
        },
    });

    // Build all meshes on all cores: chunks of the ground with their levels of detail, then the trees.
    for grid in [&terrain.map, &terrain.around] {
        let data = vertex_data(&terrain, grid);
        let mut chunks: Vec<Vec<(Mesh, Range<f32>)>> = Vec::new();
        chunks.resize_with(CHUNKS * CHUNKS, Vec::new);
        parallel_rows(&mut chunks, 1, |index, slot| {
            let (cx, cz) = (index % CHUNKS, index / CHUNKS);
            let centre = chunk_centre(grid, cx, cz);
            let above_water = || {
                (cz * CHUNK_QUADS..=(cz + 1) * CHUNK_QUADS).any(|row| {
                    let start = row * GRID + cx * CHUNK_QUADS;
                    grid.heights[start..=start + CHUNK_QUADS]
                        .iter()
                        .any(|h| *h > -4.0)
                })
            };
            if !below_the_map(grid, centre) && above_water() {
                slot[0] = levels(grid, centre)
                    .into_iter()
                    .map(|(step, range)| (chunk_mesh(&terrain, grid, &data, (cx, cz), step), range))
                    .collect();
            }
        });
        for (index, levels) in chunks.into_iter().enumerate() {
            let centre = chunk_centre(grid, index % CHUNKS, index / CHUNKS);
            for (mesh, range) in levels {
                commands.spawn((
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(material.clone()),
                    Transform::from_translation(centre),
                    abrupt(range),
                ));
            }
        }
    }

    commands.insert_resource(GroundMaterial(material.clone()));

    const TREE_DISTANCE: f32 = 4300.0;
    const ROCK_DISTANCE: f32 = 2900.0;
    // As many squares beyond the map on each side.
    const BEYOND: i32 = 4;
    const SIDE: i32 = CHUNKS as i32 + 2 * BEYOND;
    let square = |index: usize| {
        let index = index as i32;
        (index % SIDE - BEYOND, index / SIDE - BEYOND)
    };
    let mut squares: Vec<(Option<Mesh>, Option<Mesh>)> = Vec::new();
    squares.resize_with((SIDE * SIDE) as usize, default);
    parallel_rows(&mut squares, 1, |index, slot| {
        let (cx, cz) = square(index);
        let nearest = forest_centre(cx, cz).length() - REACH;
        if nearest < TREE_DISTANCE {
            slot[0].0 = forest_mesh(&terrain, cx, cz);
        }
        if nearest < ROCK_DISTANCE {
            slot[0].1 = rock_mesh(&terrain, cx, cz);
        }
    });
    for (index, (trees, rocks)) in squares.into_iter().enumerate() {
        let (cx, cz) = square(index);
        let place = Transform::from_translation(forest_centre(cx, cz));
        if let Some(mesh) = trees {
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(tree_material.clone()),
                place,
                seen_up_to(TREE_DISTANCE),
            ));
        }
        if let Some(mesh) = rocks {
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material.clone()),
                place,
                abrupt(0.0..ROCK_DISTANCE),
            ));
        }
    }
    commands.spawn((
        Mesh3d(meshes.add(backdrop_mesh(terrain.around.half()))),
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
            // Or shadows end too early.
            let mut all = terrain.map.heights.iter().chain(&terrain.around.heights);
            assert!(all.all(|height| *height < HIGHEST));
            for (index, height) in terrain.map.heights.iter().enumerate() {
                let p = terrain.map.place(index % GRID, index / GRID);
                assert!(
                    p.length() > t.play_radius + 1300.0 || *height < t.ceiling - 1000.0,
                    "{height:.0} m at {p}"
                );
            }
        }
    }

    /// Everything solid stays out of the ways, of the bay in front of the start, of the place where the enemies begin and of
    /// the way to the runway, and is so low that no enemy touches it.
    #[test]
    fn nothing_solid_stands_in_the_way() {
        let terrain = Terrain::generate();
        let solids = landmarks::solids(&terrain);
        assert!(solids.len() > 25);
        for (place, solid) in &solids {
            let corner = |i: u32| {
                let sign = |bit: u32| if i >> bit & 1 == 0 { -1.0 } else { 1.0 };
                let half = solid.half * Vec3::new(sign(0), sign(1), sign(2));
                place.transform_point(solid.centre + half)
            };
            for p in (0..8).map(corner) {
                for (line, free) in [(FJORD, 400.0), (SIDE_ARM, 400.0)] {
                    let (distance, _) = valley_distance(p.xz(), line);
                    assert!(distance > free, "{distance:.0} m from a way at {p}");
                }
                assert!(p.x > -400.0 || p.x < -2400.0 || p.z > 6000.0, "bay {p}");
                let lane = landmarks::in_lane(p);
                let beside = lane.z.abs() > 200.0;
                assert!(beside || lane.x.abs() > 4000.0, "before the runway: {p}");
                let above = p.y - terrain.height(p.x, p.z).max(0.0);
                assert!(above < crate::enemy::BUILDINGS - 6.0, "{above:.0} m at {p}");
            }
        }
    }

    /// Draws the map with its ways and limits, see `tools/draw_map.sh`, and prints what the environment document says.
    #[test]
    #[ignore = "draws screenshots/map.png and prints sizes, after changes of the land"]
    fn look_at_the_map() {
        let terrain = Terrain::generate();
        let map = &terrain.map;
        let data = vertex_data(&terrain, map);
        const STEP: usize = 2;
        const SIZE: usize = (GRID - 1) / STEP;
        let mut pixels = vec![[0u8; 4]; SIZE * SIZE];
        for (index, pixel) in pixels.iter_mut().enumerate() {
            let (column, row) = (index % SIZE * STEP, index / SIZE * STEP);
            let height = map.at(column, row);
            let normal = terrain.normal(map.place(column, row), SPACING);
            let [forest, _, _, cleared] = data[row * GRID + column];
            let color = if height < 0.0 {
                Vec3::new(0.60, 0.76, 0.80)
                    .lerp(Vec3::new(0.22, 0.42, 0.56), (height / -40.0).min(1.0))
            } else {
                let rock = smooth(0.5, 0.9, normal.xz().length() / normal.y);
                let land = Vec3::new(0.66, 0.72, 0.50).lerp(Vec3::new(0.35, 0.48, 0.30), forest);
                let land = land.lerp(Vec3::new(0.60, 0.57, 0.53), rock);
                let land = land.lerp(Vec3::new(0.86, 0.80, 0.62), 1.0 - smooth(3.0, 7.0, height));
                let land = land.lerp(Vec3::new(0.80, 0.77, 0.70), cleared.min(1.0));
                let land = land.lerp(Vec3::new(0.78, 0.74, 0.45), (cleared - 1.0).max(0.0));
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
            .map(|i| (map.heights[i], map.place(i % GRID, i / GRID)))
            .filter(|(_, p)| p.length() < radius)
            .max_by_key(|(height, _)| FloatOrd(*height))
            .unwrap();
        println!("highest land {highest:?}");
        let above_sea = |p: Vec2| terrain.height(p.x, p.y) > 0.0;
        let inside: Vec<_> = (0..GRID * GRID)
            .map(|i| map.place(i % GRID, i / GRID))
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
        let mut terrain = Terrain::flat(0.0);
        terrain.map.heights[5 * GRID + 7] = 100.0;
        let p = terrain.map.place(7, 5);
        assert!((terrain.height(p.x, p.y) - 100.0).abs() < 0.01);
        assert!((terrain.height(p.x + SPACING * 0.5, p.y) - 50.0).abs() < 0.01);
        assert_eq!(terrain.height(p.x + SPACING * 1.5, p.y), 0.0);
    }

    fn chunks() -> impl Iterator<Item = (usize, usize)> {
        (0..CHUNKS * CHUNKS).map(|i| (i % CHUNKS, i / CHUNKS))
    }

    /// Every triangle that is drawn close up is also the ground that is hit, on the map and beyond its edge.
    #[test]
    fn what_is_seen_is_what_is_hit() {
        let terrain = Terrain::generate();
        let data = vec![[0.0; 4]; GRID * GRID];
        let mut looked_at = 0;
        for grid in [&terrain.map, &terrain.around] {
            for (cx, cz) in chunks().step_by(7) {
                let centre = chunk_centre(grid, cx, cz);
                if below_the_map(grid, centre) || levels(grid, centre)[0].0 != 1 {
                    continue;
                }
                let mesh = chunk_mesh(&terrain, grid, &data, (cx, cz), 1);
                let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
                let positions = positions.as_float3().unwrap();
                let indices: Vec<_> = mesh.indices().unwrap().iter().collect();
                let ground = CHUNK_QUADS * CHUNK_QUADS * 6;
                for corners in indices[..ground].chunks(3).step_by(5) {
                    let [a, b, c] = [0, 1, 2].map(|i| centre + Vec3::from(positions[corners[i]]));
                    let middle = (a + b + c) / 3.0;
                    let solid = terrain.height(middle.x, middle.z);
                    assert!((solid - middle.y).abs() < 0.05, "{middle} is {solid}");
                    looked_at += 1;
                }
            }
        }
        assert!(looked_at > 100_000, "{looked_at}");
    }

    /// From one side of the edge of the map to the other there is no step that the skirts do not hide, and the light falls
    /// alike on both.
    #[test]
    fn the_land_goes_on_beyond_the_edge_of_the_map() {
        let terrain = Terrain::generate();
        let (mut alike, mut places) = (0.0, 0.0);
        for i in 0..4 * GRID {
            let along = (i % GRID) as f32 * SPACING - HALF;
            let (edge, out) = match i / GRID {
                0 => (Vec2::new(along, -HALF), -Vec2::Y),
                1 => (Vec2::new(along, HALF), Vec2::Y),
                2 => (Vec2::new(-HALF, along), -Vec2::X),
                _ => (Vec2::new(HALF, along), Vec2::X),
            };
            let inside = terrain.map.height(edge - out * 0.01);
            let beyond = terrain.around.height(edge + out * 0.01);
            // Not at the corners.
            let Some((inside, beyond)) = inside.zip(beyond) else {
                continue;
            };
            let hidden = skirt(&terrain.map, 1).min(skirt(&terrain.around, 1));
            assert!(
                (inside - beyond).abs() < hidden,
                "{inside} {beyond} at {edge}"
            );
            let [map, around] = [SPACING, SPACING_AROUND].map(|reach| terrain.normal(edge, reach));
            alike += map.dot(around);
            places += 1.0;
        }
        assert!(places > 8000.0 && alike / places > 0.98, "{places} {alike}");
    }

    /// Wherever somebody flies, each place on the ground is drawn by one chunk in one level of detail.
    #[test]
    fn no_ground_is_missing_and_none_is_drawn_twice() {
        let terrain = Terrain::generate();
        for grid in [&terrain.map, &terrain.around] {
            for (cx, cz) in chunks() {
                let centre = chunk_centre(grid, cx, cz);
                let levels = levels(grid, centre);
                assert_eq!(levels[0].1.start, 0.0);
                assert!(levels.windows(2).all(|w| w[0].1.end == w[1].1.start));
                assert!(levels.last().unwrap().1.end > 100_000.0);
                // What is left out cannot be seen.
                let nearest = centre.length() - REACH;
                let finest = LEVELS.iter().position(|l| l.0 == levels[0].0).unwrap();
                assert!(finest == 0 || LEVELS[finest - 1].1 * grid.spacing / SPACING <= nearest);
            }
        }
        // The land around leaves out exactly the square of the map.
        let around = &terrain.around;
        let below = chunks().filter(|&(x, z)| below_the_map(around, chunk_centre(around, x, z)));
        let size = CHUNK_QUADS as f32 * SPACING_AROUND;
        assert_eq!(below.count(), (2.0 * HALF / size).powi(2) as usize);
        for t in both() {
            // The F-14 with afterburner needs 1210 m to turn.
            assert!(t.play_radius + 1210.0 < REACH, "{}", t.play_radius);
        }
    }

    /// Straight into the mountains and the sea from everywhere, as fast as it goes: nobody comes out below.
    #[test]
    fn nobody_gets_through_the_ground() {
        let terrain = Terrain::generate();
        let ground = |p: Vec3| terrain.height(p.x, p.z).max(0.0);
        let mut random = crate::Random::new(9);
        for t in both() {
            let (mut walls, mut water) = (0, 0);
            for _ in 0..3000 {
                let place = Vec2::from_angle(random.range(0.0..std::f32::consts::TAU))
                    * random.range(0.0..12_000.0);
                let place = Vec3::new(place.x, 0.0, place.y);
                let place = place.with_y(ground(place) + random.range(20.0..400.0));
                let heading = random.range(-3.1..3.1);
                let mut s = FlightState::at(place, heading, t.afterburner_speed, &t);
                let down = random.range(-1.0..0.3);
                for _ in 0..12 * 120 {
                    let input = Controls {
                        climb: down,
                        afterburner: true,
                        ..default()
                    };
                    let from = s.position;
                    s.step(input, &t, 1.0 / 120.0);
                    let touches = |p: Vec3| p.y - t.crash_clearance < ground(p);
                    if let Some(point) = first_contact(from, s.position, touches) {
                        // The wreck lies where it is seen to hit: on the surface, not in it.
                        let depth = ground(point) - point.y;
                        assert!(depth < 4.0, "{depth} m deep at {point}");
                        if ground(point) > 0.0 {
                            walls += 1;
                        } else {
                            water += 1;
                        }
                        break;
                    }
                    assert!(s.position.y > ground(s.position), "below at {}", s.position);
                }
            }
            assert!(walls > 800 && water > 300, "{walls} and {water}");
        }
    }
}
