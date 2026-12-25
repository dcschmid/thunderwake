// Camera-facing soft puffs for clouds, smoke and explosions. One mesh holds many puffs:
// position = puff centre, uv = corner, colour = (radius, random, height in cloud, opacity).

@if(DISTANCE_FOG)
import bevy_pbr::render::mesh_view_bindings::fog;
import bevy_pbr::render::{
    mesh_functions::{get_world_from_local, mesh_position_local_to_world},
    mesh_view_bindings::{globals, view},
    view_transformations::position_world_to_clip,
};

struct PuffSettings {
    /// Lit colour in display-referred units; values above 1 glow.
    lit: vec4<f32>,
    /// Colour of the side facing away from the sun.
    shade: vec4<f32>,
    /// Direction towards the sun, w = overall opacity.
    sun: vec4<f32>,
    /// Aircraft position, w = radius of the clear bubble around the line of sight.
    focus: vec4<f32>,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> settings: PuffSettings;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var tiling: sampler;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) centre: vec3<f32>,
    @location(1) corner: vec2<f32>,
    @location(2) data: vec4<f32>,
};

struct Interpolated {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) corner: vec2<f32>,
    @location(1) data: vec4<f32>,
    @location(2) world_position: vec3<f32>,
    @location(3) fade: f32,
};

@vertex
fn vertex(in: Vertex) -> Interpolated {
    let world_from_local = get_world_from_local(in.instance_index);
    let scale = length(world_from_local[0].xyz);
    let centre = mesh_position_local_to_world(world_from_local, vec4(in.centre, 1.0)).xyz;
    let angle = in.data.y * 6.283;
    let turned = vec2(
        in.corner.x * cos(angle) - in.corner.y * sin(angle),
        in.corner.x * sin(angle) + in.corner.y * cos(angle));
    let right = view.world_from_view[0].xyz;
    let up = view.world_from_view[1].xyz;
    let forward = -view.world_from_view[2].xyz;
    let radius = in.data.x * scale;
    let world = centre + (right * in.corner.x + up * in.corner.y) * radius;

    // Clear the line of sight between camera and aircraft, and everything right at the lens.
    let depth = dot(centre - view.world_position, forward);
    let focus_depth = dot(settings.focus.xyz - view.world_position, forward);
    let on_axis = view.world_position + forward * depth
        + (settings.focus.xyz - view.world_position - forward * focus_depth) * clamp(depth / focus_depth, 0.0, 1.0);
    let beside = length(centre - on_axis) - radius;
    var fade = 1.0;
    if settings.focus.w > 0.0 && depth < focus_depth + radius {
        fade = smoothstep(0.0, settings.focus.w, beside);
    }
    if view.clip_from_view[3].w != 1.0 {
        fade *= smoothstep(radius * 0.4, radius * 1.4 + 40.0, depth);
    }

    var out: Interpolated;
    out.clip_position = position_world_to_clip(world);
    // Fully faded puffs collapse to nothing and cost no fill rate.
    if fade <= 0.001 {
        out.clip_position = vec4(0.0, 0.0, 0.0, 1.0);
    }
    out.corner = turned;
    out.data = in.data;
    out.world_position = world;
    out.fade = fade;
    return out;
}

@fragment
fn fragment(in: Interpolated) -> @location(0) vec4<f32> {
    let r = length(in.corner);
    if r >= 1.0 {
        discard;
    }
    let seed = vec2(in.data.y * 7.1, in.data.y * 3.7);
    let shape = textureSample(noise_texture, tiling, in.corner * 0.19 + seed).b;
    let wisps = textureSample(noise_texture, tiling, in.corner * 0.62 + seed.yx + globals.time * 0.004).b;
    let body = (1.0 - r) * 1.15 + (shape - 0.5) * 2.6 + (wisps - 0.5) * 1.5 - 0.22;
    let alpha = smoothstep(0.0, 0.8, body) * smoothstep(1.0, 0.55, r) * in.data.w * settings.sun.w * in.fade;

    // Shade each puff like a rough sphere, and the cloud darker towards its base.
    let right = view.world_from_view[0].xyz;
    let up = view.world_from_view[1].xyz;
    let back = view.world_from_view[2].xyz;
    let screen = (in.world_position - view.world_position);
    let local = in.corner * r;
    let angle = -in.data.y * 6.283;
    let flat_corner = vec2(
        local.x * cos(angle) - local.y * sin(angle),
        local.x * sin(angle) + local.y * cos(angle));
    let normal = normalize(right * flat_corner.x + up * flat_corner.y + back * (1.0 - r * 0.8)
        + vec3(shape - 0.5, wisps - 0.5, 0.5 - shape) * 1.1);
    let light = clamp(dot(normal, settings.sun.xyz) * 0.45 + 0.42 + (in.data.z - 0.5) * 0.65, 0.0, 1.0);
    var color = mix(settings.shade.rgb, settings.lit.rgb, light);

    // The sky is drawn before the clouds, so they need the air in front of them here. The haze is that of the land.
    @if(DISTANCE_FOG) {
        let distance = length(screen);
        let haze = distance * fog.be.x;
        color = mix(fog.base_color.rgb, color, exp(-distance / 17000.0 - haze * haze));
    }
    return vec4(color, alpha);
}
