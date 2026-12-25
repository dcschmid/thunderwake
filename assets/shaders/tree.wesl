// Trees, buildings and roads: standard shading plus the shadows of mountains, stored in the vertex colour's alpha, and of clouds.

import bevy_pbr::render::{
    forward_io::{FragmentOutput, VertexOutput},
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing, visibility_range_dither},
};
import package::shaders::wind::below_clouds;

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var clouds_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var tiling: sampler;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Dissolve in the distance instead of popping.
    @if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);

    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let clouds = textureSampleLevel(clouds_texture, tiling, below_clouds(in.world_position.xyz, globals.time), 0.0).r;
    pbr_input.directional_shadow_factor = saturate(in.color.a) * clouds;
    pbr_input.material.base_color.a = 1.0;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
