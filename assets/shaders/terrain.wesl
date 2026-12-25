// Ground shading: grass, forest floor, rock, sand and snow blended by height, slope and noise.
// Vertex colour carries data, not colour: x = forest (-1: bare rock), y = openness, z = sunlight, w = cleared land (1 to 2: fields).

import bevy_pbr::render::{
    forward_io::{FragmentOutput, VertexOutput},
    mesh_view_bindings::{globals, view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};
import package::shaders::wind::below_clouds;

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var grass_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var detailed: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var rock_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var rock_normal_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var sand_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var snow_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var noise_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var smooth_noise: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var clouds_texture: texture_2d<f32>;

/// Texture contrast around 1.0, so the palette below controls the actual colour.
fn detail(color: vec3<f32>, mean: vec3<f32>, strength: f32) -> vec3<f32> {
    return mix(vec3(1.0), min(color / mean, vec3(3.0)), strength);
}

/// Fields of about 130 x 75 m with hedges between them: meadow, young green, corn and stubble.
fn field(p: vec2<f32>, pixel: f32) -> vec3<f32> {
    let turned = vec2(p.x * 0.906 + p.y * 0.423, p.y * 0.906 - p.x * 0.423);
    let row = floor(turned.y / 75.0);
    let across = vec2(turned.x / 130.0 + fract(row * 0.37), turned.y / 75.0);
    let cell = floor(across);
    let pick = fract(sin(dot(cell, vec2(12.9898, 78.233))) * 43758.5453);
    var color = vec3(0.100, 0.125, 0.040);
    if pick > 0.72 {
        color = vec3(0.215, 0.180, 0.085);
    } else if pick > 0.45 {
        color = vec3(0.070, 0.105, 0.030);
    } else if pick > 0.25 {
        color = vec3(0.150, 0.125, 0.075);
    }
    let border = min(fract(across), 1.0 - fract(across)) * vec2(130.0, 75.0);
    let edge = min(border.x, border.y);
    let blur = max(pixel, 0.6);
    return mix(vec3(0.040, 0.062, 0.022), color, smoothstep(2.5 - blur, 2.5 + blur, edge));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xyz;
    let n = normalize(in.world_normal);
    let slope = 1.0 - n.y;
    // Explicit gradients allow sampling inside branches: every pixel only pays for the
    // materials it shows, which matters a lot on integrated GPUs.
    let dx = dpdx(p);
    let dy = dpdy(p);

    // At the edge of a triangle seen from the side, multisampling asks for values far outside of its corners. Without the
    // limits such pixels get negative light, and the far coast has dark blue dots.
    let data = clamp(in.color, vec4(-1.0, 0.0, 0.0, 0.0), vec4(1.0, 1.0, 1.0, 2.0));
    let forest = max(data.x, 0.0);
    let bare = max(-data.x, 0.0);
    let openness = data.y;
    let cleared = min(data.w, 1.0);
    let farmed = data.w - 1.0;
    // Tiled texture detail fades out before its repetition becomes visible.
    let near = exp(-length(p - view.world_position) / 1900.0);

    let broad = textureSample(noise_texture, smooth_noise, p.xz / 2900.0).b;
    let medium = textureSample(noise_texture, smooth_noise, p.xz / 410.0).b;
    let fine = textureSample(noise_texture, smooth_noise, p.xz / 63.0).a;

    let rockiness = max(bare, (1.0 - cleared) * smoothstep(0.14, 0.30, slope + (medium - 0.5) * 0.16 + (fine - 0.5) * 0.08
        + smoothstep(700.0, 1300.0, p.y) * 0.08));
    let beach = (1.0 - smoothstep(3.5, 8.5, p.y + (medium - 0.5) * 7.0)) * (1.0 - smoothstep(0.18, 0.4, slope)) * (1.0 - bare);
    let wet = 1.0 - smoothstep(0.2, 1.8, p.y + (fine - 0.5));
    let snow_line = 860.0 + (medium - 0.5) * 420.0 + (broad - 0.5) * 260.0;
    let snow = smoothstep(snow_line, snow_line + 170.0, p.y + (fine - 0.5) * 90.0)
        * (1.0 - smoothstep(0.24, 0.44, slope + (fine - 0.5) * 0.14));

    // Side projection for walls.
    let side = abs(n.x) > abs(n.z);
    let wall_uv = select(vec2(p.x, -p.y), vec2(p.z, -p.y), side) / 74.0;
    let wall_dx = select(vec2(dx.x, -dx.y), vec2(dx.z, -dx.y), side) / 74.0;
    let wall_dy = select(vec2(dy.x, -dy.y), vec2(dy.z, -dy.y), side) / 74.0;
    let walls = smoothstep(0.28, 0.42, slope);

    var albedo = vec3(0.0);

    // --- Flat ground ---
    if rockiness < 0.99 {
        var ground = mix(vec3(0.060, 0.092, 0.024), vec3(0.150, 0.135, 0.050),
            smoothstep(0.38, 0.62, broad * 0.6 + medium * 0.4));
        // Alpine meadows get paler with height.
        ground = mix(ground, vec3(0.135, 0.125, 0.065), smoothstep(350.0, 900.0, p.y));
        ground = mix(ground, vec3(0.026, 0.044, 0.016), forest * 0.88);
        ground = mix(ground, vec3(0.088, 0.112, 0.038), cleared);
        if farmed > 0.0 {
            ground = mix(ground, field(p.xz, length(dx.xz) + length(dy.xz)), smoothstep(0.35, 0.6, farmed + (fine - 0.5) * 0.3));
        }
        let mean = vec3(0.082, 0.078, 0.013);
        let grass_far = textureSampleGrad(grass_texture, detailed, p.xz / 171.0, dx.xz / 171.0, dy.xz / 171.0).rgb;
        ground *= detail(grass_far, mean, 0.45 * mix(0.35, 1.0, near));
        if near > 0.15 {
            let grass_near = textureSampleGrad(grass_texture, detailed, p.xz / 34.0, dx.xz / 34.0, dy.xz / 34.0).rgb;
            ground *= detail(grass_near, mean, 0.65 * (near - 0.15));
        }
        albedo = ground;
    }

    // --- Rock ---
    if rockiness > 0.01 {
        let steep = slope > 0.35;
        let uv = select(p.xz / 74.0, wall_uv, steep);
        let uv_dx = select(dx.xz / 74.0, wall_dx, steep);
        let uv_dy = select(dy.xz / 74.0, wall_dy, steep);
        // Close up the fine layer dominates. With distance two large ones take over. They are stretched
        // along the fall of the wall and pushed about by noise, or they look like a pavement of huge stones.
        let grey = vec3(0.3, 0.6, 0.1);
        let fall = select(vec2(1.0, 1.0), vec2(1.0, 0.42), steep);
        let push = vec2(medium - 0.5, broad - 0.5) * 1.3;
        let turn_huge = mat2x2(0.071, -0.043, 0.043, 0.071);
        var coarse = textureSampleGrad(rock_texture, detailed, turn_huge * (uv * fall - push), turn_huge * (uv_dx * fall), turn_huge * (uv_dy * fall)).rgb;
        let share = 0.55 * smoothstep(0.08, 0.22, near);
        if share > 0.0 {
            let turn = mat2x2(0.187, 0.140, -0.140, 0.187);
            let large = textureSampleGrad(rock_texture, detailed, turn * (uv * fall + push), turn * (uv_dx * fall), turn * (uv_dy * fall)).rgb;
            coarse = mix(coarse, large, share);
        }
        let close = near * near * near * smoothstep(0.25, 0.75, medium * 0.4 + fine * 0.8);
        var rock_sample = mix(vec3(dot(coarse, grey)), coarse, 0.25) / vec3(0.118, 0.112, 0.090);
        rock_sample = mix(vec3(1.0), rock_sample, mix(0.6, 0.8, near));
        if close > 0.02 {
            let detail_sample = textureSampleGrad(rock_texture, detailed, uv, uv_dx, uv_dy).rgb;
            let sharp = mix(vec3(dot(detail_sample, grey)), detail_sample, 0.25) / vec3(0.118, 0.112, 0.090);
            rock_sample *= mix(vec3(1.0), sharp, close);
        }
        // Broad bands and stains keep distant walls interesting.
        let bands = vec2(p.y / 420.0 + medium * 0.3, (p.x + p.z) / 2300.0);
        let stains = vec2((p.x - p.z) / 520.0, p.y / 1700.0);
        let strata = 0.62 + 0.55 * textureSampleLevel(noise_texture, smooth_noise, bands, 0.0).b
            + 0.24 * textureSampleLevel(noise_texture, smooth_noise, stains, 0.0).a;
        let rock = mix(vec3(0.165, 0.150, 0.132), vec3(0.115, 0.112, 0.112), broad) * min(rock_sample, vec3(3.0)) * strata;
        albedo = mix(albedo, rock, rockiness);
    }

    if beach > 0.01 {
        let sand = textureSampleGrad(sand_texture, detailed, p.xz / 23.0, dx.xz / 23.0, dy.xz / 23.0).rgb;
        let sand_detail = detail(sand, vec3(0.28, 0.235, 0.195), 0.8);
        albedo = mix(albedo, vec3(0.42, 0.335, 0.215) * sand_detail * mix(1.0, 0.5, wet), beach);
    }

    if snow > 0.01 {
        let snow_sample = textureSampleGrad(snow_texture, detailed, p.xz / 140.0, dx.xz / 140.0, dy.xz / 140.0).rgb;
        albedo = mix(albedo, vec3(0.70, 0.74, 0.80) * detail(snow_sample, vec3(0.40, 0.42, 0.48), 0.25), snow);
    }

    // --- Surface relief ---
    let strength = mix(0.22, 0.75, rockiness) * (1.0 - snow * 0.7) * (1.0 - beach * 0.8) * mix(0.15, 1.0, near);
    var bump = vec3(0.0);
    if walls < 0.99 && strength > 0.06 {
        let relief = textureSampleGrad(rock_normal_texture, detailed, p.xz / 74.0, dx.xz / 74.0, dy.xz / 74.0).xy * 2.0 - 1.0;
        bump += vec3(relief.x, 0.0, relief.y) * (1.0 - walls);
    }
    if walls > 0.01 && strength > 0.06 {
        let relief = textureSampleGrad(rock_normal_texture, detailed, wall_uv, wall_dx, wall_dy).xy * 2.0 - 1.0;
        bump += select(vec3(relief.x, relief.y, 0.0), vec3(0.0, relief.y, relief.x), side) * walls;
    }
    pbr_input.N = normalize(n + bump * strength);

    pbr_input.material.base_color = vec4(albedo, 1.0);
    pbr_input.material.perceptual_roughness = mix(0.96, 0.55, max(wet * beach, snow * 0.4));
    pbr_input.diffuse_occlusion = pbr_input.diffuse_occlusion * openness;

    // Baked mountain shadows plus those of the clouds above.
    let clouds = textureSample(clouds_texture, smooth_noise, below_clouds(p, globals.time)).r;
    pbr_input.directional_shadow_factor = data.z * clouds;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
