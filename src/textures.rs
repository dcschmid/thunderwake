//! Tiling noise texture and mipmaps. JPG and PNG files carry no mipmaps, and without them the
//! ground shimmers badly at flight speed.

use bevy::{
    asset::RenderAssetUsages,
    image::{
        ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler,
        ImageSamplerDescriptor,
    },
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

/// RG = water ripple slope, B = cloud-like noise, A = finer noise. Tiles seamlessly.
#[derive(Resource)]
pub struct NoiseTexture(pub Handle<Image>);

/// Anisotropic filtering is expensive on integrated GPUs, so only detail textures use it.
pub fn tiling_sampler(anisotropy_clamp: u16) -> ImageSamplerDescriptor {
    ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp,
        ..default()
    }
}

pub fn load_tiling(assets: &AssetServer, path: &'static str, srgb: bool) -> Handle<Image> {
    assets
        .load_builder()
        .with_settings(move |settings: &mut ImageLoaderSettings| {
            settings.is_srgb = srgb;
            settings.sampler = ImageSampler::Descriptor(tiling_sampler(4));
        })
        .load(path)
}

pub fn create_noise(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    const SIZE: usize = 512;
    let mut random = crate::Random::new(7);

    // Periodic value noise: lattice sizes divide the texture, so every octave tiles.
    let mut fractal = |first_lattice: usize, octaves: u32| -> Vec<f32> {
        let mut out = vec![0.0f32; SIZE * SIZE];
        let (mut lattice, mut amplitude) = (first_lattice, 0.5);
        for _ in 0..octaves {
            let grid: Vec<f32> = (0..lattice * lattice).map(|_| random.unit()).collect();
            let cell = SIZE / lattice;
            for (index, value) in out.iter_mut().enumerate() {
                let (x, y) = (index % SIZE, index / SIZE);
                let (i, j) = (x / cell, y / cell);
                let ease = |t: f32| t * t * (3.0 - 2.0 * t);
                let u = ease((x % cell) as f32 / cell as f32);
                let v = ease((y % cell) as f32 / cell as f32);
                let at = |i: usize, j: usize| grid[(j % lattice) * lattice + i % lattice];
                let top = at(i, j).lerp(at(i + 1, j), u);
                *value += amplitude * top.lerp(at(i, j + 1).lerp(at(i + 1, j + 1), u), v);
            }
            lattice *= 2;
            amplitude *= 0.5;
        }
        out
    };
    let ripples = fractal(16, 5);
    let clouds = fractal(4, 7);
    let fine = fractal(32, 4);

    let mut data = Vec::with_capacity(SIZE * SIZE * 4);
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let at = |x: usize, y: usize| ripples[(y % SIZE) * SIZE + x % SIZE];
            let dx = at(x + 1, y) - at(x + SIZE - 1, y);
            let dy = at(x, y + 1) - at(x, y + SIZE - 1);
            let i = y * SIZE + x;
            data.extend([
                byte(0.5 + dx * 3.0),
                byte(0.5 + dy * 3.0),
                byte(clouds[i]),
                byte(fine[i]),
            ]);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: SIZE as u32,
            height: SIZE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::Descriptor(tiling_sampler(1));
    add_mipmaps(&mut image);
    commands.insert_resource(NoiseTexture(images.add(image)));
}

/// White with patchy alpha, cut from the noise texture: foam in the carrier's wake.
pub fn foam(images: &mut Assets<Image>, noise: &NoiseTexture) -> Handle<Image> {
    let source = images.get(&noise.0).expect("noise is created first");
    let size = source.texture_descriptor.size;
    let texels = (size.width * size.height * 4) as usize;
    let data = source.data.as_ref().expect("noise keeps its data")[..texels]
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|texel| {
            let patch = ((texel[3] as f32 / 255.0 - 0.36) / 0.22).clamp(0.0, 1.0);
            [255, 255, 255, (patch * 255.0) as u8]
        })
        .collect();
    let mut image = Image::new(
        size,
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(tiling_sampler(4));
    add_mipmaps(&mut image);
    images.add(image)
}

/// Traces of damage, seen from above with the nose at the top: a few holes with soot that the wind has drawn
/// out behind them, or `burnt` a large black patch. Clear at the border, so that nothing is seen beyond it.
pub fn soot(images: &mut Assets<Image>, burnt: bool) -> Handle<Image> {
    const SIZE: usize = 128;
    let mut random = crate::Random::new(5);
    let (count, holes) = if burnt {
        (9, 0.03..0.10)
    } else {
        (8, 0.05..0.12)
    };
    let traces: Vec<(Vec2, f32, f32)> = (0..count)
        .map(|_| {
            let at = Vec2::from_angle(random.range(0.0..std::f32::consts::TAU));
            let at = at * random.range(0.1..0.62) - Vec2::Y * 0.2;
            (at, random.range(holes.clone()), random.range(0.45..1.1))
        })
        .collect();
    let mut data = Vec::with_capacity(SIZE * SIZE * 4);
    for i in 0..SIZE * SIZE {
        let texel = Vec2::new((i % SIZE) as f32, (i / SIZE) as f32);
        let at = (texel + 0.5) / SIZE as f32 * 2.0 - 1.0;
        let frayed = (0..4).fold(0.0, |sum, octave| {
            let scale = 2f32.powi(octave);
            sum + crate::terrain::noise(at * 3.1 * scale + octave as f32 * 17.3) / scale
        });
        let mut dark = 0.0f32;
        for &(hole, size, length) in &traces {
            let way = at - hole;
            dark = dark.max(((size - way.length()) / size * 3.0).clamp(0.0, 1.0));
            let along = way.y / length;
            if (0.0..1.0).contains(&along) {
                let aside = way.x.abs() / (size * (0.7 + 0.9 * along));
                let trace = (1.0 - aside * aside).max(0.0) * (1.0 - along);
                dark = dark.max(trace * (0.75 + 0.5 * frayed));
            }
        }
        if burnt {
            let core = (0.62 - (at * Vec2::new(1.0, 0.8)).length() + 0.42 * frayed) / 0.3;
            dark = dark.max(core.clamp(0.0, 1.0));
        }
        let border = ((1.0 - at.abs().max_element()) * 7.0).clamp(0.0, 1.0);
        // Black in the middle, brown where it ends.
        let brown = 1.0 - dark;
        let color = Vec3::new(9.0 + 34.0 * brown, 8.0 + 25.0 * brown, 8.0 + 17.0 * brown);
        let alpha = dark.clamp(0.0, 1.0) * border;
        data.extend(color.extend(alpha * 255.0).to_array().map(|v| v as u8));
    }
    let mut image = Image::new(
        Extent3d {
            width: SIZE as u32,
            height: SIZE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    add_mipmaps(&mut image);
    images.add(image)
}

/// Adds mipmaps to every plain 8-bit texture as soon as it is loaded. Has to run between the asset
/// event and the upload to the GPU: a material keeps the first texture it was bound to, so later
/// changes would never show.
pub fn mipmap_loaded_images(
    mut events: MessageReader<AssetEvent<Image>>,
    mut images: ResMut<Assets<Image>>,
) {
    for event in events.read() {
        let AssetEvent::Added { id } = event else {
            continue;
        };
        if images.get(*id).is_some_and(wants_mipmaps)
            && let Some(image) = images.get_mut_untracked(*id)
        {
            add_mipmaps(image);
        }
    }
}

fn wants_mipmaps(image: &Image) -> bool {
    let d = &image.texture_descriptor;
    matches!(d.format, TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb)
        && d.mip_level_count == 1
        && d.size.depth_or_array_layers == 1
        && d.size.width >= 64
        && d.size.height >= 64
        // Render targets and font atlases have extra usages or change at runtime.
        && matches!(&image.sampler, ImageSampler::Descriptor(s) if s.address_mode_u == ImageAddressMode::Repeat)
        && image.data.is_some()
}

pub fn add_mipmaps(image: &mut Image) {
    let srgb = image.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb;
    let (mut width, mut height) = (image.width() as usize, image.height() as usize);
    let Some(data) = image.data.as_mut() else {
        return;
    };
    // Average sRGB in (approximately) linear light, otherwise distant ground turns too dark.
    let to_linear: [f32; 256] = std::array::from_fn(|i| {
        let v = i as f32 / 255.0;
        if srgb { v * v } else { v }
    });
    let from_linear = |v: f32| ((if srgb { v.sqrt() } else { v }) * 255.0 + 0.5) as u8;

    let (mut level_start, mut levels) = (0, 1);
    while width > 1 || height > 1 {
        let (w, h) = ((width / 2).max(1), (height / 2).max(1));
        let next_start = data.len();
        for y in 0..h {
            for x in 0..w {
                for channel in 0..4 {
                    let at = |dx: usize, dy: usize| {
                        let (x, y) = ((x * 2 + dx).min(width - 1), (y * 2 + dy).min(height - 1));
                        data[level_start + (y * width + x) * 4 + channel]
                    };
                    let texels = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
                    let value = if channel == 3 {
                        (texels.iter().map(|t| *t as u32).sum::<u32>() / 4) as u8
                    } else {
                        from_linear(
                            texels.iter().map(|t| to_linear[*t as usize]).sum::<f32>() / 4.0,
                        )
                    };
                    data.push(value);
                }
            }
        }
        (level_start, width, height) = (next_start, w, h);
        levels += 1;
    }
    image.texture_descriptor.mip_level_count = levels;
    if let ImageSampler::Descriptor(sampler) = &mut image.sampler {
        sampler.mipmap_filter = ImageFilterMode::Linear;
        sampler.min_filter = ImageFilterMode::Linear;
        sampler.mag_filter = ImageFilterMode::Linear;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mipmaps_fill_the_whole_chain() {
        let mut image = Image::new(
            Extent3d {
                width: 8,
                height: 4,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            vec![200; 8 * 4 * 4],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        add_mipmaps(&mut image);
        // 8x4, 4x2, 2x1, 1x1
        assert_eq!(image.texture_descriptor.mip_level_count, 4);
        let data = image.data.unwrap();
        assert_eq!(data.len(), (32 + 8 + 2 + 1) * 4);
        assert!(data.iter().all(|v| v.abs_diff(200) <= 1));
    }
}
