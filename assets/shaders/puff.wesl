// Camera-facing soft puffs for clouds, smoke and explosions. One mesh holds many puffs:
// position = puff centre, uv = corner, colour = (radius, random, light, opacity).

@if(DISTANCE_FOG)
import bevy_pbr::render::mesh_view_bindings::fog;
import bevy_pbr::render::{
    mesh_functions::{get_world_from_local, mesh_position_local_to_world},
    mesh_view_bindings::{globals, view},
    view_transformations::position_world_to_clip,
};

struct PuffSettings {
    /// Lit colour in display-referred units; values above 1 glow. w = how ragged the edge is.
    lit: vec4<f32>,
    /// Colour of the side facing away from the sun. w = 1 for clouds: flat and dark below, and gone in the distance.
    shade: vec4<f32>,
    /// Direction towards the sun, w = overall opacity.
    sun: vec4<f32>,
    /// Aircraft that must be seen, w = how softly it gets clear around the line of sight, 0 = nobody. First the player.
    focus: array<vec4<f32>, 4>,
};

/// Clouds are drawn up to here. They change sides 21,600 m from the player, see `clouds::drift`.
const CLOUDS_END: vec2<f32> = vec2(16500.0, 21000.0);
/// What is left of a cloud in front of others than the player.
const THIN: f32 = 0.22;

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
    /// Height above the underside of the cloud.
    @location(4) above: f32,
};

/// The camera of the overview looks everywhere in the same direction.
fn overview() -> bool {
    return view.clip_from_view[3].w == 1.0;
}

/// 0 on the line of sight from the camera to `focus`, 1 beside it and well behind it. In between it changes slowly, or a
/// puff that comes closer would be gone from one picture to the next.
fn beside_sight(centre: vec3<f32>, radius: f32, depth: f32, forward: vec3<f32>, focus: vec4<f32>) -> f32 {
    let focus_depth = dot(focus.xyz - view.world_position, forward);
    if focus.w <= 0.0 || focus_depth <= 0.0 {
        return 1.0;
    }
    let share = select(clamp(depth / focus_depth, 0.0, 1.0), 1.0, overview());
    let on_axis = view.world_position + forward * depth + (focus.xyz - view.world_position - forward * focus_depth) * share;
    let behind = smoothstep(focus_depth + radius, focus_depth + 2.0 * radius + 200.0, depth);
    return max(behind, smoothstep(0.0, focus.w, length(centre - on_axis) - radius));
}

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
    var fade = beside_sight(centre, radius, depth, forward, settings.focus[0]);
    for (var i = 1; i < 4; i++) {
        fade *= mix(THIN, 1.0, beside_sight(centre, radius, depth, forward, settings.focus[i]));
    }
    fade *= mix(1.0, smoothstep(CLOUDS_END.y, CLOUDS_END.x, length(centre - view.world_position)), settings.shade.w);
    if !overview() {
        fade *= smoothstep(radius * 0.4, radius * 1.4 + 40.0, depth);
    } else if settings.focus[0].w > 0.0 {
        // The overview looks down through the clouds: only those below the player are seen.
        let below = depth - dot(settings.focus[0].xyz - view.world_position, forward);
        fade *= smoothstep(0.0, radius, below);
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
    out.above = world.y - world_from_local[3].y;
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
    let wisps = textureSample(noise_texture, tiling, in.corner * 0.62 + seed.yx + globals.time / 240.0).b;
    let body = (1.0 - r) * 1.15 + ((shape - 0.5) * 2.6 + (wisps - 0.5) * 1.5) * settings.lit.w - 0.22;
    let underside = mix(1.0, smoothstep(-20.0, 50.0, in.above + (wisps - 0.5) * 90.0), settings.shade.w);
    let alpha = smoothstep(0.0, 0.8, body) * smoothstep(1.0, 0.55, r) * in.data.w * settings.sun.w * in.fade * underside;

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
    let below = 0.38 * settings.shade.w * smoothstep(320.0, 0.0, in.above);
    var light = clamp(dot(normal, settings.sun.xyz) * 0.45 + 0.42 + (in.data.z - 0.5) * 0.65 - below, 0.0, 1.0);
    // More contrast within a cloud, or it is one white patch.
    light = mix(light, smoothstep(0.08, 1.0, light), settings.shade.w);
    var color = mix(settings.shade.rgb, settings.lit.rgb, light);

    // The sky is drawn before the clouds, so they need the air in front of them here. The haze is that of the land.
    @if(DISTANCE_FOG) {
        let distance = length(screen);
        let haze = distance * fog.be.x;
        color = mix(fog.base_color.rgb, color, exp(-distance / 17000.0 - haze * haze));
    }
    return vec4(color, alpha);
}
