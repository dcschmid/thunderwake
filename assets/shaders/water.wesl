// Sea: moving ripples, gusts of wind, depth colour near the coast, surf and the shadows of the clouds.

import bevy_pbr::render::{
    forward_io::{FragmentOutput, VertexOutput},
    mesh_view_bindings::{globals, lights, view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};
import package::shaders::wind::{below_clouds, into_wind};

struct WaterSettings {
    /// Half the edge length of the area covered by the coast map, metres. The map around it covers twice as much.
    map_half: f32,
    /// How bright the sun in the waves is, see below.
    glitter: f32,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var noise_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var tiling: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var coast_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var clamped: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> settings: WaterSettings;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var coast_around_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var clouds_texture: texture_2d<f32>;

/// How deep the water is, metres. Beyond the maps it is deep.
fn depth_at(uv: vec2<f32>) -> f32 {
    let around_uv = uv * 0.5 + 0.25;
    let coast = mix(textureSampleLevel(coast_around_texture, clamped, around_uv, 0.0).r,
        textureSampleLevel(coast_texture, clamped, uv, 0.0).r, within(uv));
    return mix(40.0, coast * 42.0 - 2.0, within(around_uv));
}

/// 1 within a coast map, 0 beyond it, with a soft edge.
fn within(uv: vec2<f32>) -> f32 {
    return 1.0 - smoothstep(0.485, 0.5, max(abs(uv.x - 0.5), abs(uv.y - 0.5)));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xz;
    let t = globals.time;
    // The clock begins again after an hour. Everything moves a whole number of tiles until then, so nothing jumps.
    let hour = t / 3600.0;
    let distance = length(in.world_position.xyz - view.world_position);

    // Three ripple layers drifting in different directions; far away they fade into roughness.
    let swell = textureSample(noise_texture, tiling, p / 620.0 + vec2(22.0, 14.0) * hour).rg - 0.5;
    let waves = textureSample(noise_texture, tiling, p / 170.0 + vec2(-61.0, 43.0) * hour).rg - 0.5;
    let chop = textureSample(noise_texture, tiling, p / 47.0 + vec2(112.0, 144.0) * hour).rg - 0.5;
    let calm = exp(-distance / 5200.0);
    // Gusts run over the water with the wind, long and narrow. Where they are it is rougher and darker, between them smoother.
    let ahead = into_wind(p);
    let gusts = textureSample(noise_texture, tiling, vec2(ahead.x / 3600.0 - 9.0 * hour, ahead.y / 1500.0)).b;
    let gust = smoothstep(0.42, 0.62, gusts);
    let tilt = (swell * 0.55 + waves * 0.7 + chop * 0.6 * calm) * mix(0.35, 0.62, calm) * mix(0.72, 1.3, gust);
    pbr_input.N = normalize(vec3(tilt.x, 1.0, tilt.y));

    let map_uv = p / (2.0 * settings.map_half) + 0.5;
    var coast = textureSampleLevel(coast_texture, clamped, map_uv, 0.0);
    var on_map = within(map_uv);
    if on_map < 1.0 {
        // Beyond the map the coast goes on.
        let around_uv = map_uv * 0.5 + 0.25;
        coast = mix(textureSampleLevel(coast_around_texture, clamped, around_uv, 0.0), coast, on_map);
        on_map = within(around_uv);
    }
    let depth = mix(40.0, coast.r * 42.0 - 2.0, on_map);
    let sunlight = mix(1.0, coast.g, on_map);

    let deep = mix(vec3(0.007, 0.036, 0.058), vec3(0.003, 0.018, 0.034), gust);
    var color = mix(vec3(0.050, 0.200, 0.185), deep, 1.0 - exp(-max(depth, 0.0) / 6.5));
    color = mix(vec3(0.20, 0.27, 0.20), color, smoothstep(-0.5, 2.6, depth));

    // Surf runs up the beach in slow pulses; whitecaps appear where gusts are strong.
    let lace = textureSample(noise_texture, tiling, p / 38.0 + vec2(36.0, -47.0) * hour).a;
    // It is as wide as on a usual beach where the bottom hardly falls, or there would be a white plain at the end of the fjord.
    var shore = depth;
    if depth < 4.0 {
        let side = 36.0 / (2.0 * settings.map_half);
        let fall = vec2(depth_at(map_uv + vec2(side, 0.0)) - depth_at(map_uv - vec2(side, 0.0)),
            depth_at(map_uv + vec2(0.0, side)) - depth_at(map_uv - vec2(0.0, side))) / 72.0;
        shore = depth * max(1.0, 0.07 / max(length(fall), 0.014));
    }
    let pulse = 0.5 + 0.5 * sin(6.2831853 * 401.0 * hour - shore * 2.1 + gusts * 9.0);
    let surf = smoothstep(2.9, 0.2, shore + lace * 1.6 - pulse * 0.9) * smoothstep(0.30, 0.58, lace + 0.2);
    let streak = textureSample(noise_texture, tiling, vec2(p.x * 0.8 + p.y * 0.6, (p.y * 0.8 - p.x * 0.6) * 3.2) / 210.0
        + vec2(43.0, 29.0) * hour).a;
    let caps = smoothstep(0.60, 0.76, streak * lace * 1.5 + (gusts - 0.5) * 0.5) * 0.07 * calm;
    let foam = clamp(surf * on_map + caps, 0.0, 1.0);
    color = mix(color, vec3(0.62, 0.68, 0.70), foam);

    pbr_input.material.base_color = vec4(color, 1.0);
    pbr_input.material.perceptual_roughness = mix(mix(0.34, 0.20, calm), 0.9, foam);

    let clouds = textureSample(clouds_texture, tiling, below_clouds(vec3(p.x, 0.0, p.y), t)).r;
    pbr_input.directional_shadow_factor = sunlight * clouds;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    // The sun in the waves is many times brighter than white. It would hide the instruments and whatever flies in front of it.
    // The logarithm leaves waves in it, a mere limit would make it one flat patch. Foam is white and stays so.
    // Seen from above all rays are parallel, and towards the sun its path fills the whole picture. There it has to be much
    // darker, or the light grey aircraft is lost in it.
    var limit = 0.25;
    var glitter = settings.glitter;
    var tint = vec3(1.0);
    if pbr_input.is_orthographic {
        let mirrored = reflect(-pbr_input.V, vec3(0.0, 1.0, 0.0));
        let into_sun = smoothstep(0.88, 0.97, dot(mirrored, lights.directional_lights[0].direction_to_light));
        limit = mix(0.25, 0.09, into_sun);
        glitter *= mix(1.0, 0.12, into_sun);
        // Dark and warm would be brown.
        tint = mix(vec3(1.0), vec3(0.50, 0.85, 1.40), into_sun);
    }
    let bright = max(out.color.r, max(out.color.g, out.color.b));
    let over = max(bright - limit, 0.0);
    let calmed = min(bright, limit) + glitter * log(1.0 + over / glitter);
    out.color = vec4(out.color.rgb * mix(calmed / max(bright, 0.001) * tint, vec3(1.0), foam), out.color.a);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
