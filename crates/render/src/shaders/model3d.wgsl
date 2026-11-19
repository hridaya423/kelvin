struct Frame {
    view: mat4x4<f32>,
    projection: mat4x4<f32>,
    light0: vec4<f32>,
    light1: vec4<f32>,
    light2: vec4<f32>,
    background_top: vec4<f32>,
    background_bottom: vec4<f32>,
};

struct Draw {
    transform: vec4<f32>,
    ambient: vec4<f32>,
    diffuse: vec4<f32>,
    specular: vec4<f32>,
    emissive: vec4<f32>,
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var circle: texture_2d<f32>;
@group(0) @binding(2) var circle_sampler: sampler;
@group(1) @binding(0) var<uniform> draw: Draw;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) front: vec4<f32>,
    @location(1) back: vec4<f32>,
    @location(2) uv: vec2<f32>,
};

fn light(n: vec3<f32>, l: vec3<f32>, ambient: f32, diffuse: f32, specular: f32) -> vec3<f32> {
    let n_dot_l = dot(n, l);
    var color = draw.ambient.rgb * ambient + max(n_dot_l, 0.0) * draw.diffuse.rgb * diffuse;
    if (n_dot_l > 0.0) {
        let h = normalize(l + vec3<f32>(0.0, 0.0, 1.0));
        color += pow(max(dot(n, h), 0.0), draw.params.x) * draw.specular.rgb * specular;
    }
    return color;
}

fn lit(n: vec3<f32>, eye: vec3<f32>) -> vec4<f32> {
    var color = draw.emissive.rgb;
    color += light(n, normalize(frame.light0.xyz - eye), 0.084, 0.3, 0.5);
    color += light(n, normalize(frame.light1.xyz), 0.084, 0.7, 0.7);
    color += light(n, normalize(frame.light2.xyz), 0.084, 0.7, 0.7);
    return vec4<f32>(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)), clamp(draw.diffuse.a, 0.0, 1.0));
}

@vertex
fn vs_main(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>) -> VsOut {
    let z_pos = draw.transform.x;
    let z_scale = draw.transform.y;
    let eye = frame.view * vec4<f32>(position.x, position.y, position.z * z_scale + z_pos, 1.0);
    let n = normalize((frame.view * vec4<f32>(normal.x, normal.y, normal.z / z_scale, 0.0)).xyz);
    var out: VsOut;
    out.clip = frame.projection * eye;
    out.front = lit(n, eye.xyz);
    out.back = lit(-n, eye.xyz);
    out.uv = uv;
    return out;
}

@fragment
fn fs_main(in: VsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    var color = in.front;
    if (draw.params.z > 0.5 && !front_facing) {
        color = in.back;
    }
    if (draw.params.y > 0.5) {
        let a = color.a * textureSample(circle, circle_sampler, in.uv).r;
        if (a <= 0.2) {
            discard;
        }
        color.a = a;
    }
    return color;
}

struct QuadOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_quad(@builtin(vertex_index) vi: u32) -> QuadOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, 1.0), vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0),
        vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
    );
    let corner = corners[vi];
    var out: QuadOut;
    out.clip = vec4<f32>(corner, 0.0, 1.0);
    out.color = select(frame.background_bottom, frame.background_top, corner.y > 0.0);
    return out;
}

@fragment
fn fs_quad(in: QuadOut) -> @location(0) vec4<f32> {
    return in.color;
}
