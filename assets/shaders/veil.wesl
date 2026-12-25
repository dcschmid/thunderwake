// Thin ice clouds on a plane far above everybody. They are behind everything else and never thick.

@if(DISTANCE_FOG)
import bevy_pbr::render::mesh_view_bindings::fog;
import bevy_pbr::render::{
    mesh_view_bindings::{globals, view},
    view_transformations::position_world_to_clip,
};
import package::shaders::wind::into_wind;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var noise_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var tiling: sampler;

/// Metres above the sea, and half the edge of the plane.
const HEIGHT: f32 = 7500.0;
const REACH: f32 = 90000.0;

struct Interpolated {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
};

@vertex
fn vertex(@location(0) corner: vec3<f32>) -> Interpolated {
    var out: Interpolated;
    out.world_position = vec3(view.world_position.x + corner.x * REACH, HEIGHT, view.world_position.z + corner.z * REACH);
    out.clip_position = position_world_to_clip(out.world_position);
    return out;
}

@fragment
fn fragment(in: Interpolated) -> @location(0) vec4<f32> {
    let way = in.world_position - view.world_position;
    let distance = length(way);
    let rise = way.y / distance;
    let p = into_wind(in.world_position.xz);
    // Whole numbers of tiles in an hour, because then the clock begins again.
    let t = globals.time / 3600.0;
    // Fibres are drawn out along the wind up there, which blows a little across the one below.
    let turned = vec2(p.x * 0.94 - p.y * 0.34, p.x * 0.34 + p.y * 0.94);
    let banks = textureSample(noise_texture, tiling, turned / vec2(61000.0, 34000.0) - vec2(2.0, 0.0) * t).b;
    let bend = textureSample(noise_texture, tiling, turned / 23000.0 - vec2(4.0, 1.0) * t).b - 0.5;
    let fibres = textureSample(noise_texture, tiling, turned / vec2(38000.0, 7000.0) + vec2(0.0, bend * 0.9) - vec2(3.0, 0.0) * t).b;
    let body = smoothstep(0.44, 0.66, banks) * smoothstep(0.36, 0.74, fibres);
    // Nothing right at the horizon, where the plane is seen edge-on, and nothing at the end of the plane.
    let alpha = body * 0.55 * smoothstep(0.075, 0.24, rise);

    var color = vec3(1.55, 1.58, 1.62);
    @if(DISTANCE_FOG) {
        color = mix(fog.base_color.rgb, color, exp(-distance / 60000.0));
    }
    return vec4(color, alpha);
}
