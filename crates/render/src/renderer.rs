use std::ops::Range;

use bytemuck::{Pod, Zeroable};

use kelvin_engine::geom::V2;

use crate::camera::{Camera, View};
use crate::encode::{GpuPrim, GpuTri, KIND_EDGE, KIND_SEGMENT};
use crate::scene::{PlacedImage, Scene};

const COVERAGE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const PAINT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const PLACEMENT_STRIDE: u64 = 256;
const PLACEMENTS: u32 = 16;
const HIGHLIGHT_LIFT: f32 = 0.55;
const TARGET_STEP: u32 = 256;
const CULL_GROUP: u32 = 64;
const PRIM_VERTICES: u32 = 3;
const CULL_WHEN_SEEN_BELOW: f64 = 0.85;
const DRAW_STRIDE: u64 = 256;
const SHRINK_SLACK: u32 = 3 * TARGET_STEP;
const VIEW_STRIDE: u64 = 256;
const VIEW_SLOTS: u64 = 1 + MAX_REGIONS as u64;
const MAX_REGIONS: usize = 4;
const DAMAGE_MARGIN_PX: f64 = 4.0;
const POINTS_PER_VIEW_SCALE: f64 = 3.583e-6;
const CROSS_ARM: f64 = 5.0;
const PAN_REBASE_PX: f64 = 2048.0;
const PART_BUDGET_MS: f32 = 12.0;
const MIN_PART_MS: f32 = 4.0;
const FRAME_MS: f32 = 16.0;
const GUESS_MS_PER_UNIT: f64 = 8.6e-6;
const CLEAR_UNITS: f64 = 15_000.0;
const LAYER_PIXELS_PER_UNIT: f64 = 110.0;
const MEASURED_SHARE: f32 = 0.15;
const REST_FRAMES: u32 = 3;

fn target_capacity(current: Option<(u32, u32)>, size: (u32, u32)) -> (u32, u32) {
    let axis = |have: Option<u32>, need: u32| {
        let fit = need.div_ceil(TARGET_STEP) * TARGET_STEP;
        match have {
            Some(have) if have >= fit && have <= fit + SHRINK_SLACK => have,
            _ => fit + TARGET_STEP,
        }
    };
    (axis(current.map(|c| c.0), size.0), axis(current.map(|c| c.1), size.1))
}

fn pan_shift(base: &Base, camera: &Camera, size: (u32, u32)) -> Option<[i32; 2]> {
    if base.camera.pixels_per_nm != camera.pixels_per_nm || base.view.size != [size.0 as f32, size.1 as f32] {
        return None;
    }
    let mut shift = [0; 2];
    for k in 0..2 {
        let whole = ((base.camera.center[k] - camera.center[k]) * camera.pixels_per_nm).round();
        let anchor = f64::from(base.view.anchor[k]) + whole;
        if whole.abs() > PAN_REBASE_PX || f64::from(anchor as f32) != anchor {
            return None;
        }
        shift[k] = whole as i32;
    }
    Some(shift)
}

fn strips(moved: [i32; 2], size: (u32, u32)) -> Vec<[u32; 4]> {
    let (w, h) = (size.0 as i32, size.1 as i32);
    let span = |d: i32, n: i32| if d > 0 { (0, d) } else { (n + d, n) };
    let mut out = Vec::new();
    let (mut x0, mut x1) = (0, w);
    if moved[0] != 0 {
        let (a, b) = span(moved[0], w);
        out.push([a, 0, b, h]);
        (x0, x1) = if moved[0] > 0 { (b, w) } else { (0, a) };
    }
    if moved[1] != 0 {
        let (a, b) = span(moved[1], h);
        out.push([x0, a, x1, b]);
    }
    out.into_iter().map(|r| r.map(|v| v as u32)).collect()
}

fn lane_masks(lanes: impl Iterator<Item = u32>) -> Vec<u32> {
    let mut masks: Vec<u32> = Vec::new();
    for lane in lanes {
        let slice = (lane / 4) as usize;
        if masks.len() <= slice {
            masks.resize(slice + 1, 0);
        }
        masks[slice] |= 1 << (lane % 4);
    }
    masks
}

fn damage_regions(damage: &[(u32, (V2, V2))], view: &View, size: (u32, u32), visible: &[(usize, bool)], changed: &mut [bool]) -> Vec<[u32; 4]> {
    let mut drawn = vec![false; changed.len()];
    for &(i, _) in visible {
        drawn[i] = true;
    }
    let scale = f64::from(view.scale);
    let point_px = scale / (f64::from(view.lod_scale) * POINTS_PER_VIEW_SCALE);
    let margin = DAMAGE_MARGIN_PX + (CROSS_ARM * point_px + 1.5).min(f64::from(size.0.max(size.1)));
    let px = |v: i32, k: usize| (f64::from(v) - f64::from(view.center[k])) * scale + f64::from(view.anchor[k]);
    let mut rects: Vec<[u32; 4]> = Vec::new();
    for &(layer, (lo, hi)) in damage {
        let layer = layer as usize;
        if !drawn.get(layer).copied().unwrap_or(false) {
            continue;
        }
        changed[layer] = true;
        let clamp = |v: f64, n: u32| v.clamp(0.0, f64::from(n)) as u32;
        let r = [
            clamp((px(lo.x, 0) - margin).floor(), size.0),
            clamp((px(lo.y, 1) - margin).floor(), size.1),
            clamp((px(hi.x, 0) + margin).ceil(), size.0),
            clamp((px(hi.y, 1) + margin).ceil(), size.1),
        ];
        if r[2] > r[0] && r[3] > r[1] {
            rects.push(r);
        }
    }
    merge_regions(rects)
}

fn merge_regions(mut rects: Vec<[u32; 4]>) -> Vec<[u32; 4]> {
    let join = |a: [u32; 4], b: [u32; 4]| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])];
    let area = |r: [u32; 4]| u64::from(r[2] - r[0]) * u64::from(r[3] - r[1]);
    let meet = |a: [u32; 4], b: [u32; 4]| a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3];
    if rects.len() > 64 {
        return rects.into_iter().reduce(join).into_iter().collect();
    }
    loop {
        let mut best: Option<(u64, usize, usize, bool)> = None;
        for a in 0..rects.len() {
            for b in a + 1..rects.len() {
                let touching = meet(rects[a], rects[b]);
                let cost = area(join(rects[a], rects[b])).saturating_sub(area(rects[a]) + area(rects[b]));
                if best.is_none_or(|(c, _, _, t)| (touching && !t) || (touching == t && cost < c)) {
                    best = Some((cost, a, b, touching));
                }
            }
        }
        match best {
            Some((_, a, b, touching)) if touching || rects.len() > MAX_REGIONS => {
                let merged = join(rects[a], rects[b]);
                rects.swap_remove(b);
                rects[a] = merged;
            }
            _ => return rects,
        }
    }
}

fn assign_lit_slots(slots: &mut Vec<Option<usize>>, lit_layers: &[usize]) -> Vec<u32> {
    for slot in slots.iter_mut() {
        if slot.is_some_and(|i| !lit_layers.contains(&i)) {
            *slot = None;
        }
    }
    let mut fresh = Vec::new();
    for &i in lit_layers {
        if slots.contains(&Some(i)) {
            continue;
        }
        let at = slots.iter().position(Option::is_none).unwrap_or_else(|| {
            slots.push(None);
            slots.len() - 1
        });
        slots[at] = Some(i);
        fresh.push(at as u32);
    }
    fresh
}

fn draw_slot(layer: usize, kind: usize) -> u64 {
    (layer as u64 * 2 + kind as u64) * DRAW_STRIDE
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompositeTarget {
    pub format: wgpu::TextureFormat,
    pub linear: bool,
    pub size: [u32; 2],
}

pub struct Renderer {
    shared_layout: wgpu::BindGroupLayout,
    layer_layout: wgpu::BindGroupLayout,
    composite_layout: wgpu::BindGroupLayout,
    image_layout: wgpu::BindGroupLayout,
    image_pipeline: wgpu::RenderPipeline,
    paint: Option<Coverage>,
    painted: Vec<usize>,
    max_binding: u64,
    pub overflow: Option<Overflow>,
    clear_pipeline: wgpu::RenderPipeline,
    clear_masked: Vec<Option<wgpu::RenderPipeline>>,
    clear_layout: wgpu::PipelineLayout,
    coverage_shader: wgpu::ShaderModule,
    listed_pipelines: [wgpu::RenderPipeline; 4],
    listed_tri_pipelines: [wgpu::RenderPipeline; 4],
    lit_pipelines: [[wgpu::RenderPipeline; 4]; 4],
    lean_pipelines: [wgpu::RenderPipeline; 4],
    cull_pipeline: wgpu::ComputePipeline,
    cull_tri_pipeline: wgpu::ComputePipeline,
    list_layout: wgpu::BindGroupLayout,
    cull_layout: wgpu::BindGroupLayout,
    culls: Option<Culls>,
    tri_pipelines: [wgpu::RenderPipeline; 4],
    tint_pipelines: [wgpu::RenderPipeline; 2],
    composite_shader: wgpu::ShaderModule,
    composite_pipelines: Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    view: wgpu::Buffer,
    emphasis: Grown,
    lods: Grown,
    tints: Grown,
    shared: Option<wgpu::BindGroup>,
    layers: Vec<LayerBuffers>,
    tones: Grown,
    placements: wgpu::Buffer,
    placement_cursor: u32,
    coverage: Option<Coverage>,
    lit: Option<Coverage>,
    lit_slots: Vec<Option<usize>>,
    lit_whole: bool,
    composite_bind: Option<wgpu::BindGroup>,
    visible: u32,
    used: (u32, u32),
    background: [f32; 3],
    mirror: bool,
    changed: bool,
    key: Vec<u8>,
    target: Option<(wgpu::TextureFormat, bool)>,
    board: Option<Board>,
    board_layout: wgpu::BindGroupLayout,
    board_shader: wgpu::ShaderModule,
    board_pipelines: Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    spare: Option<Board>,
    base: Option<Base>,
    pending: Option<Pending>,
    camera: Option<Camera>,
    full_ms: Option<f32>,
    ui_ms: [f32; 4],
    ui_at: usize,
    share: f32,
    exact_due: bool,
    still_frames: u32,
    damage: Option<Vec<(u32, (V2, V2))>>,
    slices_key: Option<Vec<u8>>,
    overview: Option<Board>,
    overview_rest: Vec<u8>,
    overview_colours: Vec<u8>,
    overview_outdated: bool,
}

struct Lit {
    layer: usize,
    slot: u32,
    ranges: [Vec<Range<u32>>; 2],
}

struct Pending {
    key: Vec<u8>,
    view: View,
    camera: Camera,
    culled: Vec<bool>,
    damage: Vec<(u32, (V2, V2))>,
    left: f64,
    total: f64,
    bands: u32,
    slices_done: u32,
    bands_done: u32,
}

struct Base {
    camera: Camera,
    view: View,
    shift: [i32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overflow {
    pub layer: usize,
    pub primitives: usize,
    pub room: usize,
}

struct Grown {
    buffer: wgpu::Buffer,
    bytes: u64,
    label: &'static str,
    limit: u64,
}

struct LayerBuffers {
    prims: Grown,
    tris: Grown,
    palette: Grown,
    tinted: bool,
    bind: wgpu::BindGroup,
    prim_count: u32,
    tri_count: u32,
    images: Vec<GpuImage>,
    lod_floor: f32,
    extent: Extent,
    scanned: bool,
    lean: Lists,
}

struct Lists {
    of: Vec<bool>,
    lean: Grown,
    rest: Grown,
    counts: [u32; 2],
    binds: [wgpu::BindGroup; 2],
}

struct GpuImage {
    quad: wgpu::Buffer,
    bind: wgpu::BindGroup,
    min: [f64; 2],
    max: [f64; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Quad {
    rect: [f32; 4],
    target_size: [f32; 2],
    pad: [f32; 2],
}

struct Culls {
    counts: Vec<[u32; 2]>,
    start: wgpu::Buffer,
    draws: wgpu::Buffer,
    binds: Vec<[(wgpu::BindGroup, wgpu::BindGroup); 2]>,
}

struct Board {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    bind: wgpu::BindGroup,
    format: wgpu::TextureFormat,
    linear: bool,
    size: (u32, u32),
    fresh: bool,
    camera: Camera,
    used: (u32, u32),
}

struct Coverage {
    texture: wgpu::Texture,
    sample: wgpu::TextureView,
    slices: Vec<wgpu::TextureView>,
    size: (u32, u32),
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Tone {
    head: [i32; 4],
    run: [i32; 4],
    color: [f32; 4],
    bright: [f32; 4],
    paint: [i32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Placement {
    rect: [f32; 4],
    target_size: [f32; 2],
    linear_out: u32,
    layer_count: u32,
    background: [f32; 4],
    mirror: u32,
    pad: u32,
    used: [u32; 2],
    warp: [f32; 4],
    overview_warp: [f32; 4],
    overview_used: [u32; 2],
    overview: u32,
    pad2: u32,
}

impl Renderer {
    pub fn new(device: &wgpu::Device) -> Renderer {
        let limit = u64::from(device.limits().max_storage_buffer_binding_size).min(device.limits().max_buffer_size);
        Renderer::with_limit(device, limit)
    }

    pub fn with_limit(device: &wgpu::Device, max_binding: u64) -> Renderer {
        let storage = |binding| layout_entry(binding, buffer_type(wgpu::BufferBindingType::Storage { read_only: true }, false));
        let shared_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kelvin shared"),
            entries: &[layout_entry(0, buffer_type(wgpu::BufferBindingType::Uniform, true)), storage(1), storage(2), storage(3)],
        });
        let layer_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kelvin layer"),
            entries: &[storage(0), storage(1), storage(2)],
        });
        let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kelvin composite"),
            entries: &[
                layout_entry(0, buffer_type(wgpu::BufferBindingType::Uniform, true)),
                storage(1),
                layout_entry(2, texture_type(wgpu::TextureViewDimension::D2Array)),
                layout_entry(3, texture_type(wgpu::TextureViewDimension::D2Array)),
                layout_entry(4, texture_type(wgpu::TextureViewDimension::D2Array)),
            ],
        });
        let image_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kelvin image"),
            entries: &[layout_entry(0, buffer_type(wgpu::BufferBindingType::Uniform, false)), layout_entry(1, texture_type(wgpu::TextureViewDimension::D2))],
        });
        let board_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kelvin board"),
            entries: &[
                layout_entry(0, buffer_type(wgpu::BufferBindingType::Uniform, true)),
                layout_entry(1, texture_type(wgpu::TextureViewDimension::D2)),
                layout_entry(2, texture_type(wgpu::TextureViewDimension::D2)),
            ],
        });
        let board_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kelvin board"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/board.wgsl").into()),
        });
        let image_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kelvin image"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/image.wgsl").into()),
        });
        let image_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kelvin image"),
            bind_group_layouts: &[Some(&image_layout)],
            immediate_size: 0,
        });
        let image_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kelvin image"),
            layout: Some(&image_pipeline_layout),
            vertex: wgpu::VertexState { module: &image_shader, entry_point: Some("image_vertex"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &image_shader,
                entry_point: Some("image_fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: PAINT_FORMAT,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let coverage_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kelvin coverage"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/coverage.wgsl").into()),
        });
        let composite_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kelvin composite"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/composite.wgsl").into()),
        });
        let coverage_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kelvin coverage"),
            bind_group_layouts: &[Some(&shared_layout), Some(&layer_layout)],
            immediate_size: 0,
        });
        let list_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("kelvin list"), entries: &[storage(0)] });
        let writable = |binding| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE, ty: buffer_type(wgpu::BufferBindingType::Storage { read_only: false }, false), count: None };
        let cull_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("kelvin cull"), entries: &[writable(1), writable(2)] });
        let listed_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kelvin listed"),
            bind_group_layouts: &[Some(&shared_layout), Some(&layer_layout), Some(&list_layout)],
            immediate_size: 0,
        });
        let cull_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kelvin cull"),
            bind_group_layouts: &[Some(&shared_layout), Some(&layer_layout), Some(&cull_layout)],
            immediate_size: 0,
        });
        let single = [wgpu::ColorWrites::RED, wgpu::ColorWrites::GREEN, wgpu::ColorWrites::BLUE, wgpu::ColorWrites::ALPHA];
        let coverage_pipeline = |layout: &wgpu::PipelineLayout, vertex: &str, fragment: &str, topology, mask| {
            let max = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Max };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(vertex),
                layout: Some(layout),
                vertex: wgpu::VertexState { module: &coverage_shader, entry_point: Some(vertex), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &coverage_shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COVERAGE_FORMAT,
                        blend: Some(wgpu::BlendState { color: max, alpha: max }),
                        write_mask: mask,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let tint_pipeline = |vertex: &str, fragment: &str, topology| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment),
                layout: Some(&coverage_pipeline_layout),
                vertex: wgpu::VertexState { module: &coverage_shader, entry_point: Some(vertex), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &coverage_shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: PAINT_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let list = wgpu::PrimitiveTopology::TriangleList;
        let pipelines = |layout: &wgpu::PipelineLayout, vertex: &str, fragment: &str| single.map(|m| coverage_pipeline(layout, vertex, fragment, list, m));
        let listed_pipelines = pipelines(&listed_pipeline_layout, "prim_listed_vertex", "prim_cover_fragment");
        let tri_pipelines = pipelines(&coverage_pipeline_layout, "tri_vertex", "tri_cover_fragment");
        let listed_tri_pipelines = pipelines(&listed_pipeline_layout, "tri_listed_vertex", "tri_cover_fragment");
        let lit_pipelines = [
            pipelines(&coverage_pipeline_layout, "prim_lit_vertex", "prim_lit_fragment"),
            pipelines(&listed_pipeline_layout, "prim_lit_listed_vertex", "prim_lit_fragment"),
            pipelines(&coverage_pipeline_layout, "tri_lit_vertex", "tri_lit_fragment"),
            pipelines(&listed_pipeline_layout, "tri_lit_listed_vertex", "tri_lit_fragment"),
        ];
        let lean_pipelines = single.map(|m| {
            let max = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Max };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("kelvin lean"),
                layout: Some(&listed_pipeline_layout),
                vertex: wgpu::VertexState { module: &coverage_shader, entry_point: Some("lean_listed_vertex"), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { topology: list, ..Default::default() },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &coverage_shader,
                    entry_point: Some("lean_fragment"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: COVERAGE_FORMAT, blend: Some(wgpu::BlendState { color: max, alpha: max }), write_mask: m })],
                }),
                multiview_mask: None,
                cache: None,
            })
        });
        let clear_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("kelvin clear"), bind_group_layouts: &[], immediate_size: 0 });
        let clear_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kelvin clear"),
            layout: Some(&clear_layout),
            vertex: wgpu::VertexState { module: &coverage_shader, entry_point: Some("clear_vertex"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &coverage_shader,
                entry_point: Some("clear_fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: COVERAGE_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let cull_pipeline_for = |entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&cull_pipeline_layout),
                module: &coverage_shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let cull_pipeline = cull_pipeline_for("cull_prims");
        let cull_tri_pipeline = cull_pipeline_for("cull_tris");
        let tint_pipelines = [tint_pipeline("prim_vertex", "prim_tint_fragment", list), tint_pipeline("tri_vertex", "tri_tint_fragment", list)];
        let view = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kelvin view"),
            size: VIEW_STRIDE * VIEW_SLOTS,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let placements = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kelvin placements"),
            size: PLACEMENT_STRIDE * u64::from(PLACEMENTS),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Renderer {
            max_binding,
            overflow: None,
            emphasis: Grown::new(device, "kelvin emphasis", 4096, max_binding),
            lods: Grown::new(device, "kelvin lods", 4096, max_binding),
            tints: Grown::new(device, "kelvin tints", 4096, max_binding),
            tones: Grown::new(device, "kelvin tones", 64 * std::mem::size_of::<Tone>() as u64, max_binding),
            shared_layout,
            layer_layout,
            composite_layout,
            image_layout,
            image_pipeline,
            paint: None,
            painted: Vec::new(),
            clear_pipeline,
            clear_masked: (0..16).map(|_| None).collect(),
            clear_layout,
            coverage_shader,
            listed_pipelines,
            listed_tri_pipelines,
            lit_pipelines,
            lean_pipelines,
            cull_pipeline,
            cull_tri_pipeline,
            list_layout,
            cull_layout,
            culls: None,
            tri_pipelines,
            tint_pipelines,
            composite_shader,
            composite_pipelines: Vec::new(),
            view,
            shared: None,
            layers: Vec::new(),
            placements,
            placement_cursor: 0,
            coverage: None,
            lit: None,
            lit_slots: Vec::new(),
            lit_whole: false,
            composite_bind: None,
            visible: 0,
            used: (1, 1),
            background: [0.0; 3],
            mirror: false,
            changed: true,
            key: Vec::new(),
            target: None,
            board: None,
            board_layout,
            board_shader,
            board_pipelines: Vec::new(),
            spare: None,
            base: None,
            pending: None,
            camera: None,
            full_ms: None,
            ui_ms: [0.0; 4],
            ui_at: 0,
            share: 0.0,
            exact_due: false,
            still_frames: 0,
            damage: None,
            slices_key: None,
            overview: None,
            overview_rest: Vec::new(),
            overview_colours: Vec::new(),
            overview_outdated: false,
        }
    }

    pub fn sync(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &mut Scene) {
        match (scene.take_damage(), &mut self.damage) {
            (Some(list), Some(mine)) => mine.extend(list),
            _ => self.damage = None,
        }
        let dirty = scene.emphasis.take_dirty();
        self.changed |= !dirty.is_empty();
        if self.emphasis.write(device, queue, &scene.emphasis.items, Some(dirty)) {
            self.shared = None;
        }
        let dirty = scene.lods.take_dirty();
        self.changed |= !dirty.is_empty();
        if self.lods.write(device, queue, &scene.lods.items, Some(dirty)) {
            self.shared = None;
        }
        let dirty = scene.tints.take_dirty();
        self.changed |= !dirty.is_empty();
        if self.tints.write(device, queue, &scene.tints.items, Some(dirty)) {
            self.shared = None;
        }
        let lods = &scene.lods.items;
        for (i, layer) in scene.layers.iter_mut().enumerate() {
            let prims = layer.prims.take_dirty();
            let tris = layer.tris.take_dirty();
            let images = std::mem::take(&mut layer.images_dirty).then_some(&layer.images[..]);
            let palette = std::mem::take(&mut layer.palette_dirty).then_some(&layer.palette[..]);
            if images.is_some() || palette.is_some() {
                self.damage = None;
            }
            self.changed |= !prims.is_empty() || !tris.is_empty() || images.is_some() || palette.is_some();
            self.write_layer(device, queue, i, &layer.prims.items, &layer.tris.items, Some((prims, tris)), images, palette, lods);
        }
    }

    pub(crate) fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &Scene) {
        self.changed = true;
        self.damage = None;
        if self.emphasis.write(device, queue, &scene.emphasis.items, None) {
            self.shared = None;
        }
        if self.lods.write(device, queue, &scene.lods.items, None) {
            self.shared = None;
        }
        if self.tints.write(device, queue, &scene.tints.items, None) {
            self.shared = None;
        }
        for (i, layer) in scene.layers.iter().enumerate() {
            self.write_layer(device, queue, i, &layer.prims.items, &layer.tris.items, None, Some(&layer.images), Some(&layer.palette), &scene.lods.items);
        }
    }

    fn write_layer(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        index: usize,
        prims: &[GpuPrim],
        tris: &[GpuTri],
        dirty: Option<(Vec<Range<u32>>, Vec<Range<u32>>)>,
        images: Option<&[PlacedImage]>,
        palette: Option<&[[f32; 4]]>,
        lods: &[[f32; 2]],
    ) {
        while self.layers.len() <= index {
            let prims = Grown::new(device, "kelvin prims", 64 * std::mem::size_of::<GpuPrim>() as u64, self.max_binding);
            let tris = Grown::new(device, "kelvin tris", 64 * std::mem::size_of::<GpuTri>() as u64, self.max_binding);
            let palette = Grown::new(device, "kelvin palette", 16 * std::mem::size_of::<[f32; 4]>() as u64, self.max_binding);
            let bind = layer_bind(device, &self.layer_layout, &prims, &tris, &palette);
            let lean = Lists::new(device, &self.list_layout, self.max_binding);
            self.layers.push(LayerBuffers { prims, tris, palette, tinted: false, bind, prim_count: 0, tri_count: 0, images: Vec::new(), lod_floor: f32::INFINITY, extent: Extent::EMPTY, scanned: false, lean });
        }
        if let Some(images) = images {
            let uploaded = images.iter().map(|placed| self.upload_image(device, queue, placed)).collect();
            self.layers[index].images = uploaded;
        }
        let layer = &mut self.layers[index];
        let whole = [0..u32::MAX];
        (layer.lod_floor, layer.extent) = match &dirty {
            Some((p, t)) if layer.scanned => {
                let (floor, extent) = scan_layer(prims, tris, p, t, lods);
                (layer.lod_floor.min(floor), layer.extent.join(extent))
            }
            _ => scan_layer(prims, tris, &whole, &whole, lods),
        };
        layer.scanned = true;
        let sorted = match &dirty {
            Some((p, _)) => layer.lean.of.len() == prims.len() && p.iter().all(|r| layer.lean.holds(prims, r)),
            None => false,
        };
        let (prim_dirty, tri_dirty) = match dirty {
            Some((p, t)) => (Some(p), Some(t)),
            None => (None, None),
        };
        let grew_prims = layer.prims.write(device, queue, prims, prim_dirty);
        let grew_tris = layer.tris.write(device, queue, tris, tri_dirty);
        if grew_prims || grew_tris {
            (layer.lod_floor, layer.extent) = scan_layer(prims, tris, &whole, &whole, lods);
        }
        let mut grew_palette = false;
        if let Some(palette) = palette {
            grew_palette = layer.palette.write(device, queue, palette, None);
            layer.tinted = !palette.is_empty();
        }
        if grew_prims || grew_tris || grew_palette {
            layer.bind = layer_bind(device, &self.layer_layout, &layer.prims, &layer.tris, &layer.palette);
        }
        let prim_room = (self.max_binding / std::mem::size_of::<GpuPrim>() as u64) as usize;
        let tri_room = (self.max_binding / std::mem::size_of::<GpuTri>() as u64) as usize;
        layer.prim_count = prims.len().min(prim_room) as u32;
        layer.tri_count = tris.len().min(tri_room) as u32;
        if !sorted || grew_prims {
            layer.lean.sort(device, queue, &self.list_layout, &prims[..layer.prim_count as usize]);
        }
        if prims.len() > prim_room || tris.len() > tri_room {
            let room = if prims.len() > prim_room { prim_room } else { tri_room };
            let primitives = if prims.len() > prim_room { prims.len() } else { tris.len() };
            self.overflow = Some(Overflow { layer: index, primitives, room });
        }
    }

    fn upload_image(&self, device: &wgpu::Device, queue: &wgpu::Queue, placed: &PlacedImage) -> GpuImage {
        let image = &placed.image;
        let size = wgpu::Extent3d { width: image.width, height: image.height, depth_or_array_layers: 1 };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kelvin image"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: PAINT_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &image.rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(image.width * 4), rows_per_image: None },
            size,
        );
        let quad = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kelvin image quad"),
            size: std::mem::size_of::<Quad>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kelvin image"),
            layout: &self.image_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: quad.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
            ],
        });
        let corner = |p: kelvin_engine::geom::V2| [f64::from(p.x), f64::from(p.y)];
        GpuImage { quad, bind, min: corner(placed.min), max: corner(placed.max) }
    }

    pub fn render_layers(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        scene: &Scene,
        camera: &Camera,
        size: (u32, u32),
    ) {
        let size = (size.0.max(1), size.1.max(1));
        let normal = camera.view(size, scene);
        let still = self.camera == Some(*camera) && self.used == size;
        self.still_frames = if still { self.still_frames + 1 } else { 0 };
        let exact = self.exact_due && (self.still_frames >= REST_FRAMES || (still && self.base.is_none()));
        let mut new_targets = false;
        let shift = self.base.as_ref().filter(|_| !exact).and_then(|base| pan_shift(base, camera, size));
        let view = match (&self.base, shift) {
            (Some(base), Some(k)) => View { center: base.view.center, anchor: [base.view.anchor[0] + k[0] as f32, base.view.anchor[1] + k[1] as f32], ..normal },
            _ => normal,
        };
        let order: Vec<usize> = scene
            .draw_order()
            .into_iter()
            .filter(|&i| i < self.layers.len())
            .filter(|&i| {
                let style = scene.layers[i].style;
                let gpu = &self.layers[i];
                style.visible && style.opacity > 0.0 && gpu.prim_count + gpu.tri_count > 0
            })
            .collect();
        let hidden: Vec<bool> = self.layers.iter().map(|l| scene.lod_scale <= l.lod_floor).collect();
        let painted = |i: usize| !self.layers[i].images.is_empty() || self.layers[i].tinted;
        let group = |index: Option<&usize>| index.and_then(|&j| scene.layers[j].knockout).map(|k| k.group);
        let visible: Vec<(usize, bool)> = order
            .iter()
            .enumerate()
            .map(|(k, &i)| {
                let knockout = scene.layers[i].knockout;
                (i, knockout.is_some() && group(order.get(k + 1)) != knockout.map(|k| k.group))
            })
            .filter(|&(i, _)| !(hidden[i] && scene.layers[i].knockout.is_none() && !painted(i)))
            .collect();
        let slices = (visible.len() as u32).div_ceil(4).max(1);
        let lit_layers: Vec<usize> = visible.iter().map(|&(i, _)| i).filter(|&i| !scene.layers[i].highlighted.is_empty()).collect();
        let had_lit = self.lit_slots.iter().any(Option::is_some);
        let fresh = assign_lit_slots(&mut self.lit_slots, &lit_layers);
        let lit_slots: Vec<(usize, u32)> = self.lit_slots.iter().enumerate().filter_map(|(slot, layer)| layer.map(|i| (i, slot as u32))).collect();
        let capacity = target_capacity(self.coverage.as_ref().map(|c| c.size), size);
        self.used = size;
        if self.coverage.as_ref().is_none_or(|c| c.size != capacity || (c.slices.len() as u32) < slices) {
            self.coverage = Some(Coverage::new(device, capacity, slices, COVERAGE_FORMAT, "kelvin coverage"));
            self.composite_bind = None;
            new_targets = true;
        }
        let lit_need = (self.lit_slots.len() as u32).div_ceil(4);
        let lit_size = (!lit_slots.is_empty()).then_some(capacity);
        let remake_lit = match (&self.lit, lit_size) {
            (None, _) => true,
            (Some(l), Some(cap)) => l.size != cap || (l.slices.len() as u32) < lit_need,
            (Some(_), None) => false,
        };
        if remake_lit {
            let made = Coverage::new(device, lit_size.unwrap_or((1, 1)), lit_need.max(1).next_power_of_two(), COVERAGE_FORMAT, "kelvin lit");
            match self.lit.as_ref().filter(|old| had_lit && old.size == made.size) {
                Some(old) => encoder.copy_texture_to_texture(
                    wgpu::TexelCopyTextureInfo { texture: &old.texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                    wgpu::TexelCopyTextureInfo { texture: &made.texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                    wgpu::Extent3d { width: old.size.0, height: old.size.1, depth_or_array_layers: old.slices.len() as u32 },
                ),
                None => self.lit_whole |= had_lit,
            }
            self.lit = Some(made);
            self.composite_bind = None;
        }
        self.painted = visible.iter().map(|&(i, _)| i).filter(|&i| painted(i)).collect();
        let paint_size = if self.painted.is_empty() { (1, 1) } else { capacity };
        let paint_slices = self.painted.len().max(1) as u32;
        if self.paint.as_ref().is_none_or(|p| p.size != paint_size || (p.slices.len() as u32) < paint_slices) {
            self.paint = Some(Coverage::new(device, paint_size, paint_slices, PAINT_FORMAT, "kelvin paint"));
            self.composite_bind = None;
            new_targets = true;
        }
        let mut tones: Vec<Tone> = visible
            .iter()
            .enumerate()
            .map(|(channel, &(i, last))| {
                let channel = channel as u32;
                let slot = lit_slots.iter().find(|l| l.0 == i).map_or(-1, |l| l.1 as i32);
                let style = scene.layers[i].style;
                let lift = |c: f32| c + (1.0 - c) * HIGHLIGHT_LIFT;
                let [r, g, b] = style.color;
                let paint = self.painted.iter().position(|&p| p == i).map_or(-1, |k| k as i32);
                let mode = scene.layers[i].knockout.map_or(0, |k| if k.clear { 2 } else { 1 });
                let (slice, lane) = ((channel / 4) as i32, (channel % 4) as i32);
                Tone {
                    head: [slice, lane, slot, mode],
                    run: [0; 4],
                    color: [r, g, b, style.opacity.clamp(0.0, 1.0)],
                    bright: [lift(r), lift(g), lift(b), 1.0],
                    paint: [paint, i32::from(self.layers[i].tinted), i32::from(last), i32::from(scene.layers[i].diff)],
                }
            })
            .collect();
        let mut first = 0;
        while first < tones.len() {
            let slice = tones[first].head[0];
            let count = tones[first..].iter().take_while(|t| t.head[0] == slice).count();
            let plain = tones[first..first + count].iter().all(|t| t.head[3] == 0);
            tones[first].run = [count as i32, i32::from(plain), 0, 0];
            first += count;
        }
        if self.tones.write(device, queue, &tones, None) {
            self.composite_bind = None;
        }
        self.visible = visible.len() as u32;
        self.background = scene.background;
        self.mirror = scene.mirror;
        self.placement_cursor = 0;
        let mut key = bytemuck::bytes_of(&view).to_vec();
        let unlit: Vec<Tone> = tones.iter().map(|t| Tone { head: [t.head[0], t.head[1], 0, t.head[3]], ..*t }).collect();
        key.extend_from_slice(bytemuck::cast_slice(&unlit));
        key.extend_from_slice(bytemuck::cast_slice(&scene.background));
        key.extend_from_slice(bytemuck::cast_slice(&[u32::from(scene.mirror), size.0, size.1]));
        key.extend(visible.iter().map(|&(i, _)| u8::from(hidden[i])));
        let view_bytes = std::mem::size_of::<View>();
        let same_rest = key.len() == self.key.len() && key[view_bytes..] == self.key[view_bytes..];
        let edited = std::mem::take(&mut self.changed);
        let damage = self.damage.replace(Vec::new());
        let changed = edited || exact || new_targets;
        let unchanged = !changed && key == self.key;
        self.key = key;
        let same_frame = self.pending.as_ref().is_some_and(|p| p.key == self.key);
        let continuing = self.pending.is_some() && !exact && !new_targets && same_rest && shift.is_some() && (!edited || (damage.is_some() && same_frame));
        if !continuing {
            self.pending = None;
        }
        if let (true, Some(pending), Some(damage)) = (edited, self.pending.as_mut(), &damage) {
            pending.damage.extend_from_slice(damage);
        }
        let previous = self.base.as_ref().map(|b| b.shift);
        match (&mut self.base, shift) {
            (Some(_), Some(_)) if continuing => {}
            (Some(base), Some(k)) => base.shift = k,
            _ => self.base = Some(Base { camera: *camera, view: normal, shift: [0, 0] }),
        }
        self.camera = Some(*camera);
        self.share = 0.0;
        let kept = self.board.as_ref().is_some_and(|b| b.fresh && b.size == capacity && self.target == Some((b.format, b.linear)));
        if unchanged && kept && !continuing {
            return;
        }
        let lit: Vec<Lit> = lit_slots.iter().map(|&(layer, slot)| Lit { layer, slot, ranges: scene.highlighted_ranges(layer) }).collect();
        if self.shared.is_none() {
            self.shared = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("kelvin shared"),
                layout: &self.shared_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &self.view, offset: 0, size: wgpu::BufferSize::new(std::mem::size_of::<View>() as u64) }),
                    },
                    wgpu::BindGroupEntry { binding: 1, resource: self.emphasis.buffer.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 2, resource: self.lods.buffer.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 3, resource: self.tints.buffer.as_entire_binding() },
                ],
            }));
        }
        let mut colours = self.key[view_bytes..].to_vec();
        colours.extend_from_slice(bytemuck::cast_slice(&[u32::from(scene.dim_normal), scene.faint_alpha.to_bits(), scene.min_line_px.to_bits()]));
        if colours != self.overview_colours {
            self.overview_outdated = true;
            self.overview_colours = colours;
        }
        let rest = vec![u8::from(scene.mirror)];
        if rest != self.overview_rest {
            self.overview = None;
        }
        self.overview_outdated |= edited;
        let extent = visible.iter().filter(|&&(i, _)| !hidden[i]).fold(Extent::EMPTY, |e, &(i, _)| e.join(self.layers[i].extent));
        let in_place = edited
            && !exact
            && !new_targets
            && kept
            && self.slices_key.as_deref() == Some(&self.key[..])
            && self.board.as_ref().is_some_and(|b| b.camera == *camera && b.used == size);
        if let (true, Some(damage)) = (in_place, &damage) {
            let mut changed = vec![false; self.layers.len()];
            let regions = damage_regions(damage, &view, size, &visible, &mut changed);
            if !regions.is_empty() {
                self.draw_in_place(device, queue, encoder, camera, size, &regions, &changed, &visible, &lit, &fresh, slices, &hidden, capacity);
            }
            self.keep_overview(device, queue, encoder, camera, size, extent, rest);
            return;
        }
        if !changed && !kept && !continuing && self.slices_key.as_deref() == Some(&self.key[..]) && let Some((format, linear)) = self.target {
            self.compose_board(device, queue, encoder, format, linear, capacity, None, false);
            if let Some(board) = &mut self.board {
                board.camera = *camera;
                board.used = size;
            }
            self.keep_overview(device, queue, encoder, camera, size, extent, rest);
            return;
        }
        let moved = shift.zip(previous).map(|(k, p)| [k[0] - p[0], k[1] - p[1]]);
        let reuse = moved.filter(|d| kept && !changed && !continuing && same_rest && *d != [0, 0] && d[0].unsigned_abs() < size.0 && d[1].unsigned_abs() < size.1);
        let mut units: Vec<f64> = vec![CLEAR_UNITS; slices as usize];
        for (channel, &(i, _)) in visible.iter().enumerate() {
            if !hidden[i] {
                units[channel / 4] += f64::from(self.layers[i].prim_count + self.layers[i].tri_count);
            }
        }
        let composite_units = f64::from(size.0) * f64::from(size.1) * visible.len() as f64 / LAYER_PIXELS_PER_UNIT;
        let total = units.iter().sum::<f64>() + composite_units;
        let full_ms = self.full_ms.unwrap_or((total * GUESS_MS_PER_UNIT) as f32);
        let budget_ms = self.part_budget_ms();
        let parts = (full_ms / budget_ms).round().max(1.0) as u32;
        let preview = self.target.is_some() && self.board.as_ref().is_some_and(|b| b.fresh && self.target == Some((b.format, b.linear)));
        let opening = self.board.is_none();
        let split = continuing || (reuse.is_none() && parts > 1 && (preview || opening));
        if split && !continuing && !still && preview {
            self.base = None;
            self.exact_due = true;
            return;
        }
        if !split && let Some(board) = &mut self.board {
            board.fresh = false;
        }
        let groups_limit = device.limits().max_compute_workgroups_per_dimension;
        let half = [f64::from(size.0) / 2.0 / camera.pixels_per_nm, f64::from(size.1) / 2.0 / camera.pixels_per_nm];
        let window = Extent { lo: [camera.center[0] - half[0], camera.center[1] - half[1]], hi: [camera.center[0] + half[0], camera.center[1] + half[1]] };
        let mostly_off_screen = |extent: Extent| {
            let seen = Extent { lo: [extent.lo[0].max(window.lo[0]), extent.lo[1].max(window.lo[1])], hi: [extent.hi[0].min(window.hi[0]), extent.hi[1].min(window.hi[1])] };
            seen.area() < extent.area() * CULL_WHEN_SEEN_BELOW
        };
        let culled: Vec<bool> = self
            .layers
            .iter()
            .map(|layer| {
                let fits = [layer.prim_count, layer.tri_count].iter().all(|n| n.div_ceil(CULL_GROUP) <= groups_limit);
                layer.prim_count + layer.tri_count > 0 && fits && (reuse.is_some() || mostly_off_screen(layer.extent))
            })
            .collect();
        let culling: Vec<usize> = visible.iter().map(|&(i, _)| i).filter(|&i| culled[i] && !hidden[i]).collect();
        if split {
            if self.pending.is_none() {
                self.exact_due = false;
                let budget = total / f64::from(parts);
                let bands = (composite_units / budget).ceil().clamp(1.0, f64::from(size.1)) as u32;
                self.pending = Some(Pending { key: self.key.clone(), view, camera: *camera, culled: culled.clone(), damage: Vec::new(), left: total, total, bands, slices_done: 0, bands_done: 0 });
                self.slices_key = None;
                queue.write_buffer(&self.view, 0, bytemuck::bytes_of(&view));
                if !culling.is_empty() {
                    self.cull(device, encoder, &culling, 0);
                }
                self.draw_lit(encoder, &lit, &hidden, &culled, 0, None, None);
                self.lit_whole = false;
                self.render_paint(queue, encoder, camera, size, 0, None);
            }
            let mut pending = self.pending.take().expect("a split draw has its pending frame");
            queue.write_buffer(&self.view, 0, bytemuck::bytes_of(&pending.view));
            let mut spent = 0.0;
            let parts_left = (pending.left / pending.total * f64::from(full_ms) / f64::from(budget_ms)).round().max(1.0);
            let budget = if parts_left > 1.0 { pending.left / parts_left } else { f64::INFINITY };
            let first = pending.slices_done;
            while pending.slices_done < slices && (spent == 0.0 || spent + units[pending.slices_done as usize] / 2.0 <= budget) {
                spent += units[pending.slices_done as usize];
                pending.slices_done += 1;
            }
            self.draw_coverage(encoder, &visible, first..pending.slices_done, &hidden, &pending.culled, 0, None);
            if pending.slices_done == slices && let Some((format, linear)) = self.target {
                let band = composite_units / f64::from(pending.bands);
                let first = pending.bands_done;
                while pending.bands_done < pending.bands && (spent == 0.0 || spent + band / 2.0 <= budget) {
                    spent += band;
                    pending.bands_done += 1;
                }
                let rows = |k: u32| (u64::from(size.1) * u64::from(k) / u64::from(pending.bands)) as u32;
                let bands: Vec<[u32; 4]> = (first..pending.bands_done).map(|k| [0, rows(k), size.0, rows(k + 1)]).filter(|r| r[3] > r[1]).collect();
                self.compose_board(device, queue, encoder, format, linear, capacity, Some(&bands), true);
            }
            self.share = (spent / pending.total) as f32;
            pending.left -= spent;
            if pending.bands_done < pending.bands {
                self.pending = Some(pending);
                return;
            }
            std::mem::swap(&mut self.board, &mut self.spare);
            if let Some(board) = &mut self.board {
                board.fresh = true;
                board.camera = pending.camera;
                board.used = size;
            }
            self.exact_due = pending.camera != *camera;
            self.slices_key = Some(pending.key);
            if !pending.damage.is_empty() {
                self.damage = Some(pending.damage);
                self.changed = true;
            }
            self.keep_overview(device, queue, encoder, &pending.camera, size, extent, rest);
            return;
        }
        let regions = match reuse {
            Some(d) => strips(d, size),
            None => vec![[0, 0, size.0, size.1]],
        };
        for (k, &region) in regions.iter().enumerate() {
            let slot = k as u64 + u64::from(reuse.is_some());
            let clipped = View { clip: region.map(|v| v as f32), ..view };
            queue.write_buffer(&self.view, slot * VIEW_STRIDE, bytemuck::bytes_of(&clipped));
            let offset = (slot * VIEW_STRIDE) as u32;
            let scissor = reuse.map(|_| region);
            if !culling.is_empty() {
                self.cull(device, encoder, &culling, offset);
            }
            self.draw_coverage(encoder, &visible, 0..slices, &hidden, &culled, offset, scissor);
            self.draw_lit(encoder, &lit, &hidden, &culled, offset, scissor, None);
            self.render_paint(queue, encoder, camera, size, offset, scissor);
        }
        if let Some((format, linear)) = self.target {
            if let Some(d) = reuse {
                self.shift_board(device, encoder, d);
            }
            let screen: Vec<[u32; 4]> = regions.iter().map(|&[x0, y0, x1, y1]| if self.mirror { [size.0 - x1, y0, size.0 - x0, y1] } else { [x0, y0, x1, y1] }).collect();
            self.compose_board(device, queue, encoder, format, linear, capacity, reuse.map(|_| &screen[..]), false);
            if let Some(board) = &mut self.board {
                board.camera = *camera;
                board.used = size;
            }
        }
        self.lit_whole &= reuse.is_some();
        self.share = if reuse.is_some() { 0.0 } else { 1.0 };
        self.exact_due = reuse.is_some();
        self.slices_key = reuse.is_none().then(|| self.key.clone());
        if reuse.is_none() {
            self.keep_overview(device, queue, encoder, camera, size, extent, rest);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_in_place(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        camera: &Camera,
        size: (u32, u32),
        regions: &[[u32; 4]],
        changed: &[bool],
        visible: &[(usize, bool)],
        lit: &[Lit],
        fresh: &[u32],
        slices: u32,
        hidden: &[bool],
        capacity: (u32, u32),
    ) {
        let base = lane_masks(visible.iter().enumerate().filter(|(_, v)| changed[v.0]).map(|(k, _)| k as u32));
        let lit_changed = lane_masks(lit.iter().filter(|l| changed[l.layer]).map(|l| l.slot));
        let lit_fresh = lane_masks(fresh.iter().copied());
        for mask in base.into_iter().chain(lit_changed).chain(lit_fresh.iter().copied()) {
            if mask != 0 && self.clear_masked[mask as usize].is_none() {
                self.clear_masked[mask as usize] = Some(self.masked_clear_pipeline(device, mask));
            }
        }
        let base = *bytemuck::from_bytes::<View>(&self.key[..std::mem::size_of::<View>()]);
        if self.lit_whole {
            queue.write_buffer(&self.view, 0, bytemuck::bytes_of(&base));
            let none = vec![false; self.layers.len()];
            self.draw_lit(encoder, lit, hidden, &none, 0, None, None);
            self.lit_whole = false;
        } else {
            self.clear_lanes(encoder, &lit_fresh);
        }
        let groups_limit = device.limits().max_compute_workgroups_per_dimension;
        let culled: Vec<bool> = self
            .layers
            .iter()
            .enumerate()
            .map(|(i, l)| changed[i] && l.prim_count + l.tri_count > 0 && [l.prim_count, l.tri_count].iter().all(|n| n.div_ceil(CULL_GROUP) <= groups_limit))
            .collect();
        let culling: Vec<usize> = visible.iter().map(|&(i, _)| i).filter(|&i| culled[i] && !hidden[i]).collect();
        let paint = self.painted.iter().any(|&i| changed[i]);
        for (k, &region) in regions.iter().enumerate() {
            let slot = 1 + k as u64;
            let clipped = View { clip: region.map(|v| v as f32), ..base };
            queue.write_buffer(&self.view, slot * VIEW_STRIDE, bytemuck::bytes_of(&clipped));
            let offset = (slot * VIEW_STRIDE) as u32;
            if !culling.is_empty() {
                self.cull(device, encoder, &culling, offset);
            }
            self.draw_coverage_of(encoder, visible, 0..slices, hidden, &culled, offset, Some(region), Some(changed));
            self.draw_lit(encoder, lit, hidden, &culled, offset, Some(region), Some(changed));
            if paint {
                self.render_paint(queue, encoder, camera, size, offset, Some(region));
            }
        }
        let (format, linear) = self.target.expect("a kept board has a target");
        let screen: Vec<[u32; 4]> = regions.iter().map(|&[x0, y0, x1, y1]| if self.mirror { [size.0 - x1, y0, size.0 - x0, y1] } else { [x0, y0, x1, y1] }).collect();
        self.compose_board(device, queue, encoder, format, linear, capacity, Some(&screen), false);
    }

    fn masked_clear_pipeline(&self, device: &wgpu::Device, mask: u32) -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kelvin masked clear"),
            layout: Some(&self.clear_layout),
            vertex: wgpu::VertexState { module: &self.coverage_shader, entry_point: Some("clear_vertex"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.coverage_shader,
                entry_point: Some("clear_fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: COVERAGE_FORMAT, blend: None, write_mask: wgpu::ColorWrites::from_bits_truncate(mask) })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn keep_overview(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, camera: &Camera, size: (u32, u32), extent: Extent, rest: Vec<u8>) {
        let Some(board) = self.board.as_ref().filter(|b| b.fresh && b.camera == *camera && b.used == size) else { return };
        let half = [f64::from(size.0) / 2.0 / camera.pixels_per_nm, f64::from(size.1) / 2.0 / camera.pixels_per_nm];
        let window = Extent { lo: [camera.center[0] - half[0], camera.center[1] - half[1]], hi: [camera.center[0] + half[0], camera.center[1] + half[1]] };
        let inside = extent.area() > 0.0 && (0..2).all(|k| extent.lo[k] >= window.lo[k] && extent.hi[k] <= window.hi[k]);
        let wider = self.overview.as_ref().is_none_or(|o| camera.pixels_per_nm <= o.camera.pixels_per_nm);
        if inside || wider {
            let (format, linear, capacity) = (board.format, board.linear, board.size);
            if self.overview.as_ref().is_none_or(|o| o.format != format || o.linear != linear || o.size != capacity) {
                self.overview = Some(self.make_board(device, format, linear, capacity));
            }
            let board = self.board.as_ref().expect("checked above");
            let overview = self.overview.as_mut().expect("made above");
            encoder.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo { texture: &board.texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                wgpu::TexelCopyTextureInfo { texture: &overview.texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            );
            overview.camera = *camera;
            overview.used = size;
            overview.fresh = true;
            self.overview_rest = rest;
            self.overview_outdated = false;
            return;
        }
        if !self.overview_outdated {
            return;
        }
        self.overview_outdated = false;
        let Some(overview) = self.overview.as_ref().filter(|o| o.format == board.format && o.linear == board.linear) else { return };
        let to_board = warp(board, &overview.camera, overview.used, self.mirror);
        let k = f64::from(to_board[0]);
        let span = |axis: usize, have: u32, room: u32| {
            let t = f64::from(to_board[1 + axis]);
            let (a, b) = ((1.0 - t) / k, (f64::from(have) - 1.0 - t) / k);
            (a.min(b).max(0.0).ceil() as u32, a.max(b).min(f64::from(room)).floor() as u32)
        };
        let (x0, x1) = span(0, board.used.0, overview.used.0);
        let (y0, y1) = span(1, board.used.1, overview.used.1);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let format = overview.format;
        let target = CompositeTarget { format, linear: overview.linear, size: [overview.size.0, overview.size.1] };
        let rect = [0.0, 0.0, overview.size.0 as f32, overview.size.1 as f32];
        let used = board.used;
        if !self.board_pipelines.iter().any(|(f, _)| *f == format) {
            let pipeline = self.board_pipeline(device, format);
            self.board_pipelines.push((format, pipeline));
        }
        let offset = self.place_warped(queue, target, rect, to_board, used, None, 0);
        let board = self.board.as_ref().expect("checked above");
        let overview = self.overview.as_ref().expect("checked above");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("kelvin overview patch"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &overview.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
        pass.set_pipeline(&self.board_pipelines.iter().find(|(f, _)| *f == format).expect("pipeline made above").1);
        pass.set_bind_group(0, &board.bind, &[offset]);
        pass.draw(0..4, 0..1);
    }

    pub fn frame_overhead(&mut self, ui_ms: f32) {
        self.ui_ms[self.ui_at % self.ui_ms.len()] = ui_ms;
        self.ui_at += 1;
    }

    fn part_budget_ms(&self) -> f32 {
        let ui = self.ui_ms.iter().copied().fold(0.0, f32::max);
        (FRAME_MS - ui).clamp(MIN_PART_MS, PART_BUDGET_MS)
    }

    pub fn set_full_draw_ms(&mut self, ms: f32) {
        self.full_ms = Some(ms);
    }

    pub fn share(&self) -> f32 {
        self.share
    }

    pub fn measured(&mut self, gpu_ms: f32, share: f32) {
        if share >= MEASURED_SHARE {
            self.full_ms = Some(gpu_ms / share);
        }
    }

    pub fn pending(&self) -> bool {
        self.pending.is_some() || self.exact_due || self.changed
    }

    pub(crate) fn redraw_all(&mut self) {
        self.changed = true;
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_coverage(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        visible: &[(usize, bool)],
        slices: Range<u32>,
        hidden: &[bool],
        culled: &[bool],
        offset: u32,
        scissor: Option<[u32; 4]>,
    ) {
        self.draw_coverage_of(encoder, visible, slices, hidden, culled, offset, scissor, None);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_coverage_of(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        visible: &[(usize, bool)],
        slices: Range<u32>,
        hidden: &[bool],
        culled: &[bool],
        offset: u32,
        scissor: Option<[u32; 4]>,
        only: Option<&[bool]>,
    ) {
        let coverage = self.coverage.as_ref().expect("coverage target made in render_layers");
        for (slice, view) in coverage.slices.iter().enumerate().take(slices.end as usize).skip(slices.start as usize) {
            let lanes = slice * 4..(slice * 4 + 4).min(visible.len());
            let items: Vec<(usize, usize)> = lanes.map(|k| (visible[k].0, k % 4)).filter(|&(i, _)| only.is_none_or(|only| only[i])).collect();
            let clear = match only {
                Some(_) => match items.iter().fold(0, |m, &(_, lane)| m | 1 << lane) {
                    0 => continue,
                    mask => self.clear_masked[mask as usize].as_ref().expect("masked clear made before the draw"),
                },
                None => &self.clear_pipeline,
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("kelvin coverage"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_viewport(0.0, 0.0, self.used.0 as f32, self.used.1 as f32, 0.0, 1.0);
            if let Some([x0, y0, x1, y1]) = scissor {
                pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
            }
            pass.set_pipeline(clear);
            pass.draw(0..3, 0..1);
            pass.set_bind_group(0, self.shared.as_ref(), &[offset]);
            for (index, pipeline) in items {
                if hidden[index] {
                    continue;
                }
                let layer = &self.layers[index];
                pass.set_bind_group(1, &layer.bind, &[]);
                if let Some(culls) = self.culls.as_ref().filter(|_| culled[index]) {
                    if layer.prim_count > 0 {
                        pass.set_pipeline(&self.listed_pipelines[pipeline]);
                        pass.set_bind_group(2, &culls.binds[index][0].1, &[]);
                        pass.draw_indirect(&culls.draws, draw_slot(index, 0));
                    }
                    if layer.tri_count > 0 {
                        pass.set_pipeline(&self.listed_tri_pipelines[pipeline]);
                        pass.set_bind_group(2, &culls.binds[index][1].1, &[]);
                        pass.draw_indirect(&culls.draws, draw_slot(index, 1));
                    }
                    continue;
                }
                let [lean, rest] = layer.lean.counts;
                if lean > 0 {
                    pass.set_pipeline(&self.lean_pipelines[pipeline]);
                    pass.set_bind_group(2, &layer.lean.binds[0], &[]);
                    pass.draw(0..PRIM_VERTICES, 0..lean);
                }
                if rest > 0 {
                    pass.set_pipeline(&self.listed_pipelines[pipeline]);
                    pass.set_bind_group(2, &layer.lean.binds[1], &[]);
                    pass.draw(0..PRIM_VERTICES, 0..rest);
                }
                if layer.tri_count > 0 {
                    pass.set_pipeline(&self.tri_pipelines[pipeline]);
                    pass.draw(0..layer.tri_count * 3, 0..1);
                }
            }
        }
    }

    fn clear_lanes(&self, encoder: &mut wgpu::CommandEncoder, masks: &[u32]) {
        let Some(target) = self.lit.as_ref() else { return };
        for (view, &mask) in target.slices.iter().zip(masks) {
            if mask == 0 {
                continue;
            }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("kelvin lit clear"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(self.clear_masked[mask as usize].as_ref().expect("masked clear made before the draw"));
            pass.draw(0..3, 0..1);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_lit(&self, encoder: &mut wgpu::CommandEncoder, lit: &[Lit], hidden: &[bool], culled: &[bool], offset: u32, scissor: Option<[u32; 4]>, only: Option<&[bool]>) {
        let Some(target) = self.lit.as_ref() else { return };
        let whole = scissor.is_none() && only.is_none();
        for (slice, view) in target.slices.iter().enumerate() {
            let items: Vec<&Lit> = lit.iter().filter(|l| l.slot as usize / 4 == slice && only.is_none_or(|only| only[l.layer])).collect();
            if items.is_empty() {
                continue;
            }
            let load = if whole { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("kelvin lit"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_viewport(0.0, 0.0, self.used.0 as f32, self.used.1 as f32, 0.0, 1.0);
            if let Some([x0, y0, x1, y1]) = scissor {
                pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
            }
            if !whole {
                let clear = match only {
                    Some(_) => self.clear_masked[items.iter().fold(0, |m, l| m | 1 << (l.slot % 4)) as usize].as_ref().expect("masked clear made before the draw"),
                    None => &self.clear_pipeline,
                };
                pass.set_pipeline(clear);
                pass.draw(0..3, 0..1);
            }
            pass.set_bind_group(0, self.shared.as_ref(), &[offset]);
            for lit in items {
                let (index, lane) = (lit.layer, lit.slot as usize % 4);
                let layer = &self.layers[index];
                if hidden[index] {
                    continue;
                }
                pass.set_bind_group(1, &layer.bind, &[]);
                if let Some(culls) = self.culls.as_ref().filter(|_| culled[index]) {
                    if layer.prim_count > 0 {
                        pass.set_pipeline(&self.lit_pipelines[1][lane]);
                        pass.set_bind_group(2, &culls.binds[index][0].1, &[]);
                        pass.draw_indirect(&culls.draws, draw_slot(index, 0));
                    }
                    if layer.tri_count > 0 {
                        pass.set_pipeline(&self.lit_pipelines[3][lane]);
                        pass.set_bind_group(2, &culls.binds[index][1].1, &[]);
                        pass.draw_indirect(&culls.draws, draw_slot(index, 1));
                    }
                    continue;
                }
                pass.set_pipeline(&self.lit_pipelines[0][lane]);
                for range in &lit.ranges[0] {
                    let end = range.end.min(layer.prim_count);
                    if range.start < end {
                        pass.draw(0..PRIM_VERTICES, range.start..end);
                    }
                }
                pass.set_pipeline(&self.lit_pipelines[2][lane]);
                for range in &lit.ranges[1] {
                    let end = range.end.min(layer.tri_count);
                    if range.start < end {
                        pass.draw(range.start * 3..end * 3, 0..1);
                    }
                }
            }
        }
    }

    fn cull(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, layers: &[usize], offset: u32) {
        let counts: Vec<[u32; 2]> = self.layers.iter().map(|l| [l.prim_count, l.tri_count]).collect();
        if self.culls.as_ref().is_none_or(|c| c.counts != counts) {
            let rooms: Vec<[u64; 2]> = counts.iter().map(|c| c.map(|n| u64::from(n.max(1).div_ceil(CULL_GROUP) * CULL_GROUP) * 4)).collect();
            let list = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("kelvin cull list"),
                size: rooms.iter().flatten().sum::<u64>().max(4),
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            });
            let draws_size = (counts.len().max(1) as u64) * 2 * DRAW_STRIDE;
            let draws = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("kelvin cull draws"),
                size: draws_size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let mut start_words = vec![0u32; (draws_size / 4) as usize];
            for (i, count) in counts.iter().enumerate() {
                for (kind, (&n, vertices)) in count.iter().zip([PRIM_VERTICES, 3]).enumerate() {
                    let at = (draw_slot(i, kind) / 4) as usize;
                    start_words[at] = vertices;
                    start_words[at + 4] = n;
                }
            }
            let start = device.create_buffer(&wgpu::BufferDescriptor { label: Some("kelvin cull start"), size: draws_size, usage: wgpu::BufferUsages::COPY_SRC, mapped_at_creation: true });
            start.slice(..).get_mapped_range_mut().expect("the cull start buffer is mapped at creation").copy_from_slice(bytemuck::cast_slice(&start_words));
            start.unmap();
            let mut at = 0;
            let binds = rooms
                .iter()
                .enumerate()
                .map(|(i, room)| {
                    [0, 1].map(|kind| {
                        let region = wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &list, offset: at, size: wgpu::BufferSize::new(room[kind]) });
                        let draw = wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &draws, offset: draw_slot(i, kind), size: wgpu::BufferSize::new(32) });
                        at += room[kind];
                        let cull = device.create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some("kelvin cull"),
                            layout: &self.cull_layout,
                            entries: &[wgpu::BindGroupEntry { binding: 1, resource: region.clone() }, wgpu::BindGroupEntry { binding: 2, resource: draw }],
                        });
                        let listed = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("kelvin list"), layout: &self.list_layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: region }] });
                        (cull, listed)
                    })
                })
                .collect();
            self.culls = Some(Culls { counts, start, draws, binds });
        }
        let culls = self.culls.as_ref().expect("cull buffers made above");
        encoder.copy_buffer_to_buffer(&culls.start, 0, &culls.draws, 0, culls.draws.size());
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("kelvin cull"), timestamp_writes: None });
        pass.set_bind_group(0, self.shared.as_ref(), &[offset]);
        for &i in layers {
            for (kind, pipeline) in [&self.cull_pipeline, &self.cull_tri_pipeline].into_iter().enumerate() {
                let count = culls.counts[i][kind];
                if count == 0 {
                    continue;
                }
                pass.set_pipeline(pipeline);
                pass.set_bind_group(1, &self.layers[i].bind, &[]);
                pass.set_bind_group(2, &culls.binds[i][kind].0, &[]);
                pass.dispatch_workgroups(count.div_ceil(CULL_GROUP), 1, 1);
            }
        }
    }

    fn make_board(&self, device: &wgpu::Device, format: wgpu::TextureFormat, linear: bool, size: (u32, u32)) -> Board {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kelvin board"),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kelvin board"),
            layout: &self.board_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &self.placements, offset: 0, size: wgpu::BufferSize::new(std::mem::size_of::<Placement>() as u64) }),
                },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&view) },
            ],
        });
        Board { texture, view, bind, format, linear, size, fresh: false, camera: Camera { center: [0.0; 2], pixels_per_nm: 1.0 }, used: (1, 1) }
    }

    fn shift_board(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, moved: [i32; 2]) {
        let old = self.board.take().expect("a pan reuses a kept board");
        let spare = match self.spare.take() {
            Some(b) if b.format == old.format && b.linear == old.linear && b.size == old.size => b,
            _ => self.make_board(device, old.format, old.linear, old.size),
        };
        let shift = [if self.mirror { -moved[0] } else { moved[0] }, moved[1]];
        let origin = |d: [i32; 2]| wgpu::Origin3d { x: d[0].max(0) as u32, y: d[1].max(0) as u32, z: 0 };
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo { texture: &old.texture, mip_level: 0, origin: origin([-shift[0], -shift[1]]), aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyTextureInfo { texture: &spare.texture, mip_level: 0, origin: origin(shift), aspect: wgpu::TextureAspect::All },
            wgpu::Extent3d { width: self.used.0 - shift[0].unsigned_abs(), height: self.used.1 - shift[1].unsigned_abs(), depth_or_array_layers: 1 },
        );
        self.board = Some(spare);
        self.spare = Some(old);
    }

    fn compose_board(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        format: wgpu::TextureFormat,
        linear: bool,
        capacity: (u32, u32),
        regions: Option<&[[u32; 4]]>,
        spare: bool,
    ) {
        let mismatched = |b: &Option<Board>| b.as_ref().is_none_or(|b| b.format != format || b.linear != linear || b.size != capacity);
        if spare && mismatched(&self.spare) {
            self.spare = Some(self.make_board(device, format, linear, capacity));
        }
        if !spare && mismatched(&self.board) {
            self.board = Some(self.make_board(device, format, linear, capacity));
        }
        let view = if spare { &self.spare } else { &self.board }.as_ref().expect("board made above").view.clone();
        let load = if regions.is_some() { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::BLACK) };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("kelvin board"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let target = CompositeTarget { format, linear, size: [capacity.0, capacity.1] };
        let rect = [0.0, 0.0, self.used.0 as f32, self.used.1 as f32];
        match regions {
            Some(regions) => {
                for &[x0, y0, x1, y1] in regions {
                    pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
                    self.draw_composite(device, queue, &mut pass, target, rect, self.visible);
                }
            }
            None => self.draw_composite(device, queue, &mut pass, target, rect, self.visible),
        }
        drop(pass);
        if let Some(board) = self.board.as_mut().filter(|_| !spare) {
            board.fresh = true;
        }
    }

    fn render_paint(&self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, camera: &Camera, size: (u32, u32), offset: u32, scissor: Option<[u32; 4]>) {
        let paint = self.paint.as_ref().expect("paint target made in render_layers");
        let half = [f64::from(size.0) / 2.0, f64::from(size.1) / 2.0];
        let pixel = |world: [f64; 2], k: usize| ((world[k] - camera.center[k]) * camera.pixels_per_nm + half[k]) as f32;
        let load = if scissor.is_some() { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) };
        for (slice, &index) in self.painted.iter().enumerate() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("kelvin paint"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &paint.slices[slice],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_viewport(0.0, 0.0, size.0 as f32, size.1 as f32, 0.0, 1.0);
            if let Some([x0, y0, x1, y1]) = scissor {
                pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
                pass.set_pipeline(&self.clear_pipeline);
                pass.draw(0..3, 0..1);
            }
            let layer = &self.layers[index];
            if layer.tinted {
                pass.set_bind_group(0, self.shared.as_ref(), &[offset]);
                pass.set_bind_group(1, &layer.bind, &[]);
                if layer.prim_count > 0 {
                    pass.set_pipeline(&self.tint_pipelines[0]);
                    pass.draw(0..PRIM_VERTICES, 0..layer.prim_count);
                }
                if layer.tri_count > 0 {
                    pass.set_pipeline(&self.tint_pipelines[1]);
                    pass.draw(0..layer.tri_count * 3, 0..1);
                }
                continue;
            }
            pass.set_pipeline(&self.image_pipeline);
            for image in &layer.images {
                let quad = Quad {
                    rect: [pixel(image.min, 0), pixel(image.min, 1), pixel(image.max, 0), pixel(image.max, 1)],
                    target_size: [size.0 as f32, size.1 as f32],
                    pad: [0.0; 2],
                };
                queue.write_buffer(&image.quad, 0, bytemuck::bytes_of(&quad));
                pass.set_bind_group(0, &image.bind, &[]);
                pass.draw(0..4, 0..1);
            }
        }
    }

    pub fn composite(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pass: &mut wgpu::RenderPass<'_>, target: CompositeTarget, rect: [f32; 4]) {
        self.target = (!target.format.is_srgb()).then_some((target.format, target.linear));
        let fits = rect[2] as u32 == self.used.0 && rect[3] as u32 == self.used.1;
        let ready = self.board.as_ref().is_some_and(|b| fits && b.fresh && b.format == target.format && b.linear == target.linear);
        if !ready {
            let layers = if self.pending.is_some() { 0 } else { self.visible };
            self.draw_composite(device, queue, pass, target, rect, layers);
            return;
        }
        if !self.board_pipelines.iter().any(|(f, _)| *f == target.format) {
            let pipeline = self.board_pipeline(device, target.format);
            self.board_pipelines.push((target.format, pipeline));
        }
        let board = self.board.as_ref().expect("checked above");
        let now = self.camera.filter(|now| *now != board.camera || self.used != board.used);
        let Some(now) = now else {
            let offset = self.place(queue, target, rect, 0);
            let pipeline = &self.board_pipelines.iter().find(|(f, _)| *f == target.format).expect("pipeline made above").1;
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &self.board.as_ref().expect("checked above").bind, &[offset]);
            pass.draw(0..4, 0..1);
            return;
        };
        let to_board = warp(board, &now, self.used, self.mirror);
        let used = board.used;
        let overview = self.overview.as_ref().filter(|o| o.fresh && o.format == board.format && o.linear == board.linear);
        let under = overview.map(|o| (warp(o, &now, self.used, self.mirror), o.used));
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kelvin board preview"),
            layout: &self.board_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &self.placements, offset: 0, size: wgpu::BufferSize::new(std::mem::size_of::<Placement>() as u64) }),
                },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&board.view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&overview.unwrap_or(board).view) },
            ],
        });
        let offset = self.place_warped(queue, target, rect, to_board, used, under, 0);
        let pipeline = &self.board_pipelines.iter().find(|(f, _)| *f == target.format).expect("pipeline made above").1;
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind, &[offset]);
        pass.draw(0..4, 0..1);
    }

    fn place(&mut self, queue: &wgpu::Queue, target: CompositeTarget, rect: [f32; 4], layers: u32) -> u32 {
        self.place_warped(queue, target, rect, [1.0, 0.0, 0.0, 1.0], self.used, None, layers)
    }

    fn place_warped(&mut self, queue: &wgpu::Queue, target: CompositeTarget, rect: [f32; 4], warp: [f32; 4], used: (u32, u32), under: Option<([f32; 4], (u32, u32))>, layers: u32) -> u32 {
        let [r, g, b] = self.background;
        let placement = Placement {
            rect,
            target_size: [target.size[0] as f32, target.size[1] as f32],
            linear_out: u32::from(target.linear),
            layer_count: layers,
            background: [r, g, b, 1.0],
            mirror: u32::from(self.mirror),
            pad: 0,
            used: [used.0, used.1],
            warp,
            overview_warp: under.map_or([0.0; 4], |u| u.0),
            overview_used: under.map_or([0; 2], |u| [u.1.0, u.1.1]),
            overview: u32::from(under.is_some()),
            pad2: 0,
        };
        let offset = u64::from(self.placement_cursor % PLACEMENTS) * PLACEMENT_STRIDE;
        self.placement_cursor += 1;
        queue.write_buffer(&self.placements, offset, bytemuck::bytes_of(&placement));
        offset as u32
    }

    fn draw_composite(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pass: &mut wgpu::RenderPass<'_>, target: CompositeTarget, rect: [f32; 4], layers: u32) {
        if !self.composite_pipelines.iter().any(|(f, _)| *f == target.format) {
            let pipeline = self.composite_pipeline(device, target.format);
            self.composite_pipelines.push((target.format, pipeline));
        }
        let (Some(coverage), Some(paint), Some(lit)) = (&self.coverage, &self.paint, &self.lit) else { return };
        if self.composite_bind.is_none() {
            self.composite_bind = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("kelvin composite"),
                layout: &self.composite_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &self.placements,
                            offset: 0,
                            size: wgpu::BufferSize::new(std::mem::size_of::<Placement>() as u64),
                        }),
                    },
                    wgpu::BindGroupEntry { binding: 1, resource: self.tones.buffer.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&coverage.sample) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&paint.sample) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&lit.sample) },
                ],
            }));
        }
        let offset = u64::from(self.place(queue, target, rect, layers));
        let pipeline = &self.composite_pipelines.iter().find(|(f, _)| *f == target.format).expect("pipeline made above").1;
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, self.composite_bind.as_ref(), &[offset as u32]);
        pass.draw(0..4, 0..1);
    }

    fn board_pipeline(&self, device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kelvin board"),
            bind_group_layouts: &[Some(&self.board_layout)],
            immediate_size: 0,
        });
        target_pipeline(device, &layout, &self.board_shader, "board", format)
    }

    fn composite_pipeline(&self, device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kelvin composite"),
            bind_group_layouts: &[Some(&self.composite_layout)],
            immediate_size: 0,
        });
        target_pipeline(device, &layout, &self.composite_shader, "composite", format)
    }
}

fn warp(board: &Board, now: &Camera, used: (u32, u32), mirror: bool) -> [f32; 4] {
    let k = board.camera.pixels_per_nm / now.pixels_per_nm;
    let side = if mirror { -1.0 } else { 1.0 };
    let offset = |axis: usize, sign: f64, have: u32, need: u32| {
        f64::from(have) / 2.0 - f64::from(need) / 2.0 * k + sign * (now.center[axis] - board.camera.center[axis]) * board.camera.pixels_per_nm
    };
    let t = [offset(0, side, board.used.0, used.0), offset(1, 1.0, board.used.1, used.1)];
    [k as f32, t[0] as f32, t[1] as f32, if k == 1.0 { 1.0 } else { 0.0 }]
}

fn target_pipeline(device: &wgpu::Device, layout: &wgpu::PipelineLayout, shader: &wgpu::ShaderModule, name: &str, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(name),
        layout: Some(layout),
        vertex: wgpu::VertexState { module: shader, entry_point: Some(&format!("{name}_vertex")), compilation_options: Default::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(&format!("{name}_fragment")),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

impl Grown {
    fn new(device: &wgpu::Device, label: &'static str, bytes: u64, limit: u64) -> Grown {
        Grown { buffer: storage_buffer(device, label, bytes.min(limit)), bytes: bytes.min(limit), label, limit }
    }

    fn write<T: Pod>(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, items: &[T], dirty: Option<Vec<Range<u32>>>) -> bool {
        let item = std::mem::size_of::<T>() as u64;
        let items = &items[..items.len().min((self.limit / item) as usize)];
        let needed = items.len() as u64 * item;
        let grew = needed > self.bytes;
        if grew {
            self.bytes = needed.next_power_of_two().max(self.bytes * 2).min(self.limit);
            self.buffer = storage_buffer(device, self.label, self.bytes);
        }
        match dirty {
            Some(ranges) if !grew => {
                for r in ranges {
                    let end = (r.end as usize).min(items.len());
                    if (r.start as usize) < end {
                        queue.write_buffer(&self.buffer, u64::from(r.start) * item, bytemuck::cast_slice(&items[r.start as usize..end]));
                    }
                }
            }
            _ => {
                if !items.is_empty() {
                    queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(items));
                }
            }
        }
        grew
    }
}

fn is_lean(kind: u32) -> bool {
    matches!(kind & 0xFF, KIND_SEGMENT | KIND_EDGE)
}

impl Lists {
    fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, limit: u64) -> Lists {
        let lean = Grown::new(device, "kelvin lean list", 64 * 4, limit);
        let rest = Grown::new(device, "kelvin rest list", 64 * 4, limit);
        let binds = [list_bind(device, layout, &lean), list_bind(device, layout, &rest)];
        Lists { of: Vec::new(), lean, rest, counts: [0; 2], binds }
    }

    fn holds(&self, prims: &[GpuPrim], range: &Range<u32>) -> bool {
        let end = (range.end as usize).min(prims.len());
        let start = (range.start as usize).min(end);
        prims[start..end].iter().zip(&self.of[start..end]).all(|(p, &lean)| p.kind & 0xFF == 0 || is_lean(p.kind) == lean)
    }

    fn sort(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, layout: &wgpu::BindGroupLayout, prims: &[GpuPrim]) {
        self.of = prims.iter().map(|p| is_lean(p.kind)).collect();
        let (lean, rest): (Vec<u32>, Vec<u32>) = (0..prims.len() as u32).partition(|&k| self.of[k as usize]);
        if self.lean.write(device, queue, &lean, None) {
            self.binds[0] = list_bind(device, layout, &self.lean);
        }
        if self.rest.write(device, queue, &rest, None) {
            self.binds[1] = list_bind(device, layout, &self.rest);
        }
        self.counts = [lean.len() as u32, rest.len() as u32];
    }
}

fn list_bind(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, list: &Grown) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("kelvin list"), layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: list.buffer.as_entire_binding() }] })
}

impl Coverage {
    fn new(device: &wgpu::Device, size: (u32, u32), slices: u32, format: wgpu::TextureFormat, label: &'static str) -> Coverage {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: slices },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let sample = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let slices = (0..slices)
            .map(|k| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: k,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        Coverage { texture, sample, slices, size }
    }
}

#[derive(Clone, Copy)]
struct Extent {
    lo: [f64; 2],
    hi: [f64; 2],
}

impl Extent {
    const EMPTY: Extent = Extent { lo: [f64::INFINITY; 2], hi: [f64::NEG_INFINITY; 2] };

    fn join(self, other: Extent) -> Extent {
        Extent { lo: [self.lo[0].min(other.lo[0]), self.lo[1].min(other.lo[1])], hi: [self.hi[0].max(other.hi[0]), self.hi[1].max(other.hi[1])] }
    }

    fn add(self, p: [i32; 2]) -> Extent {
        let p = [f64::from(p[0]), f64::from(p[1])];
        Extent { lo: [self.lo[0].min(p[0]), self.lo[1].min(p[1])], hi: [self.hi[0].max(p[0]), self.hi[1].max(p[1])] }
    }

    fn area(self) -> f64 {
        (self.hi[0] - self.lo[0]).max(0.0) * (self.hi[1] - self.lo[1]).max(0.0)
    }
}

fn scan_layer(prims: &[GpuPrim], tris: &[GpuTri], prim_ranges: &[Range<u32>], tri_ranges: &[Range<u32>], lods: &[[f32; 2]]) -> (f32, Extent) {
    let shape_lod = |shape: u32| lods.get(shape as usize).map_or(f32::NEG_INFINITY, |l| l[0]);
    let clip = |len: usize, r: &Range<u32>| (r.start as usize).min(len)..(r.end as usize).min(len);
    let live_prims = prim_ranges.iter().flat_map(|r| &prims[clip(prims.len(), r)]).filter(|p| p.kind & 0xFF != 0).map(|p| (shape_lod(p.shape), p.p0));
    let all_tris = tri_ranges.iter().flat_map(|r| &tris[clip(tris.len(), r)]).map(|t| (shape_lod(t.shape), t.v[0]));
    live_prims.chain(all_tris).fold((f32::INFINITY, Extent::EMPTY), |(floor, extent), (lod, at)| (floor.min(lod), extent.add(at)))
}

fn storage_buffer(device: &wgpu::Device, label: &'static str, bytes: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes.max(16),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn layer_bind(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, prims: &Grown, tris: &Grown, palette: &Grown) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("kelvin layer"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: prims.buffer.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: tris.buffer.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: palette.buffer.as_entire_binding() },
        ],
    })
}

fn texture_type(view_dimension: wgpu::TextureViewDimension) -> wgpu::BindingType {
    wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension, multisampled: false }
}

fn buffer_type(ty: wgpu::BufferBindingType, has_dynamic_offset: bool) -> wgpu::BindingType {
    wgpu::BindingType::Buffer { ty, has_dynamic_offset, min_binding_size: None }
}

fn layout_entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE, ty, count: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reallocations(path: impl Iterator<Item = (u32, u32)>) -> usize {
        let mut current = None;
        let mut count = 0;
        for size in path {
            let capacity = target_capacity(current, size);
            assert!(capacity.0 >= size.0 && capacity.1 >= size.1, "the texture holds the used size: {capacity:?} for {size:?}");
            if current != Some(capacity) {
                count += 1;
                current = Some(capacity);
            }
        }
        count
    }

    #[test]
    fn a_layer_over_the_binding_limit_draws_what_fits_and_reports_the_rest() {
        use crate::scene::{LayerStyle, Shape};
        use kelvin_engine::geom::V2;
        let (device, queue) = crate::headless::headless_device();
        let mut scene = Scene::new([0.0; 3]);
        let layer = scene.add_layer(LayerStyle { color: [1.0; 3], opacity: 1.0, visible: true });
        for k in 0..1500 {
            scene.insert(layer, &Shape::Circle { center: V2::new(k * 1000, 0), radius: 400 });
        }
        assert_eq!(scene.primitive_count(), 1500);
        let mut renderer = Renderer::with_limit(&device, 1000 * std::mem::size_of::<GpuPrim>() as u64);
        renderer.upload(&device, &queue, &scene);
        assert_eq!(renderer.overflow, Some(Overflow { layer: 0, primitives: 1500, room: 1000 }));
        let camera = Camera::fit(V2::new(0, -1000), V2::new(1_500_000, 1000), (400, 100), 4.0);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("limit test") });
        renderer.render_layers(&device, &queue, &mut encoder, &scene, &camera, (400, 100));
        queue.submit([encoder.finish()]);
        device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).expect("the frame finishes without a validation error");
    }

    #[test]
    fn a_resize_drag_makes_the_textures_once_in_two_steps_and_a_shrink_keeps_them() {
        let grow = reallocations((1000..=1700).map(|w| (w, 800)));
        assert_eq!(grow, 2, "growing by 700 points makes the textures twice, once for 512 points");
        let shrink = reallocations((1000..=1700).rev().map(|w| (w, 800)));
        assert_eq!(shrink, 2, "the same drag backwards makes them as often");
        let wiggle = reallocations((0..400).map(|k| (1400 + (k * 37) % 300, 900 + (k * 11) % 200)));
        assert!(wiggle <= 3, "a size that moves inside 300 points keeps one texture: {wiggle}");
    }
}
