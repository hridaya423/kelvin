struct Placement {
    rect: vec4<f32>,
    target_size: vec2<f32>,
    linear_out: u32,
    layer_count: u32,
    background: vec4<f32>,
};

struct Tone {
    color: vec4<f32>,
    bright: vec4<f32>,
    paint: vec4<i32>,
};

@group(0) @binding(0) var<uniform> place: Placement;
@group(0) @binding(1) var<storage, read> tones: array<Tone>;
@group(0) @binding(2) var coverage: texture_2d_array<f32>;
@group(0) @binding(3) var paint: texture_2d_array<f32>;

@vertex
fn composite_vertex(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32(vi & 1u), f32(vi >> 1u));
    let p = (place.rect.xy + corner * place.rect.zw) / place.target_size;
    return vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn over(under: vec3<f32>, tone: Tone, cover: vec2<f32>, px: vec2<i32>) -> vec3<f32> {
    if cover.x <= 0.0 {
        return under;
    }
    if tone.paint.x >= 0 {
        let p = textureLoad(paint, px, tone.paint.x, 0);
        let k = min(cover.x, 1.0) * tone.color.a;
        return under * (1.0 - p.a * k) + p.rgb * k;
    }
    let lit = min(cover.y / cover.x, 1.0);
    return mix(under, mix(tone.color.rgb, tone.bright.rgb, lit), cover.x * tone.color.a);
}

@fragment
fn composite_fragment(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(coverage));
    let px = clamp(vec2<i32>(floor(pos.xy - place.rect.xy)), vec2<i32>(0), size - 1);
    var out = place.background.rgb;
    for (var i = 0u; i < place.layer_count; i += 2u) {
        let texel = textureLoad(coverage, px, i32(i >> 1u), 0);
        out = over(out, tones[i], texel.xy, px);
        if i + 1u < place.layer_count {
            out = over(out, tones[i + 1u], texel.zw, px);
        }
    }
    if place.linear_out != 0u {
        out = to_linear(out);
    }
    return vec4<f32>(out, 1.0);
}
