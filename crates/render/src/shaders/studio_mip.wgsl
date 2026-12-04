@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_downsample(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(source));
    let uv = pos.xy * 2.0 / size;
    return textureSampleLevel(source, linear_sampler, uv, 0.0);
}

struct Blur {
    direction: vec2<i32>,
    sigma: vec2<f32>,
};

@group(0) @binding(2) var<uniform> blur: Blur;

@fragment
fn fs_blur(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(source));
    let at = vec2<i32>(pos.xy);
    let reach = i32(ceil(3.0 * max(blur.sigma.x, blur.sigma.y)));
    var sum = vec2<f32>(0.0);
    var weight = vec2<f32>(0.0);
    for (var i = -reach; i <= reach; i++) {
        let p = clamp(at + blur.direction * i, vec2<i32>(0), size - 1);
        let v = textureLoad(source, p, 0).rg;
        let x = f32(i * i);
        let w = exp(-x / (2.0 * blur.sigma * blur.sigma));
        sum += v * w;
        weight += w;
    }
    return vec4<f32>(sum / weight, 0.0, 1.0);
}
