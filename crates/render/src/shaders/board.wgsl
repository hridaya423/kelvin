struct Placement {
    rect: vec4<f32>,
    target_size: vec2<f32>,
    linear_out: u32,
    layer_count: u32,
    background: vec4<f32>,
    mirror: u32,
    used: vec2<u32>,
};

@group(0) @binding(0) var<uniform> place: Placement;
@group(0) @binding(1) var board: texture_2d<f32>;

@vertex
fn board_vertex(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32(vi & 1u), f32(vi >> 1u));
    let p = (place.rect.xy + corner * place.rect.zw) / place.target_size;
    return vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}

@fragment
fn board_fragment(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let px = clamp(vec2<i32>(floor(pos.xy - place.rect.xy)), vec2<i32>(0), vec2<i32>(place.used) - 1);
    return textureLoad(board, px, 0);
}
