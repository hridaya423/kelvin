//! Shadows and plain rectangles of the window's pass that stay the same from frame to frame,
//! drawn from a texture.
//!
//! The colour of a shadow or a rectangle at a pixel depends on its instance, the globals and the
//! pixel alone, never on what lies under it. When the window's pass has the same ones (byte for
//! byte) in two frames running, each is drawn once with the uber pipeline into a float target of
//! the window's size (the same pixels, the same coordinates), and the 32-bit float colour of each
//! pixel it reaches is kept in a texture. The frame pass then draws a quad that returns those
//! bits at its place: the blend unit gets the same source as from the uber shader, and computes
//! `src + dst * (1 - src.a)` from the same two operands, so the target gets the same bytes. A
//! pixel of the quad that the instance's own quad does not cover holds zero, and a zero source
//! leaves the target as it is.

use super::*;
use wgpu::util::DeviceExt;

const HELD_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;

const WGSL: &str = "
struct Quad { @location(0) rect: vec4<f32>, @location(1) at: vec4<f32> };
struct Out { @builtin(position) pos: vec4<f32>, @location(0) @interpolate(flat) shift: vec2<f32> };
@group(0) @binding(0) var held: texture_2d<f32>;
@group(0) @binding(1) var<uniform> viewport: vec4<f32>;
@vertex fn vs(@builtin(vertex_index) vi: u32, q: Quad) -> Out {
    let corner = vec2<f32>(f32(vi & 1u), f32(vi >> 1u));
    let p = q.rect.xy + corner * q.rect.zw;
    var o: Out;
    o.pos = vec4<f32>(p.x / viewport.x * 2.0 - 1.0, 1.0 - p.y / viewport.y * 2.0, 0.0, 1.0);
    o.shift = q.at.xy - q.rect.xy;
    return o;
}
@fragment fn fs(o: Out) -> @location(0) vec4<f32> {
    return textureLoad(held, vec2<i32>(floor(o.pos.xy + o.shift)), 0);
}
@fragment fn zero(o: Out) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}
";

/// What the kept colours depend on besides the instances: the viewport and sRGB blending.
type Key = ((u32, u32), bool);

/// The side of a cell of the map that finds instances whose quads overlap.
const CELL: i64 = 8;
/// A copy block grows while its rectangle is at most this many times the pixels its members reach.
const BLOCK_SPARSE: i64 = 8;
/// A new layout of more instances than `QUICK_LAYOUT` waits until the candidates stay the same for
/// this many frames, once some are kept.
const STILL_FRAMES: u32 = 8;
const QUICK_LAYOUT: usize = 512;

#[derive(Default)]
pub(super) struct Replay {
    /// This frame: the window-pass instances drawn from the texture, and the slot of each.
    pub(super) at: Vec<(u32, u32)>,
    candidates: Vec<u32>,
    /// The previous frame's candidates, and for how many frames running they have been the same.
    seen: Vec<Instance>,
    still: u32,
    held: Vec<Instance>,
    /// The slot of each held instance, by the hash of its bytes.
    slots: std::collections::HashMap<u64, u32>,
    key: Option<Key>,
    gpu: Option<Gpu>,
    /// Set while the held colours wait for `fill` to draw them.
    pending: std::sync::atomic::AtomicBool,
    /// Kept colours draw faster than the uber shader only on an integrated adapter.
    integrated: bool,
}

struct Gpu {
    format: wgpu::TextureFormat,
    uber: wgpu::RenderPipeline,
    pipeline: wgpu::RenderPipeline,
    fill: wgpu::RenderPipeline,
    /// Writes zero over the pixels of held quads in the scratch target, before a run fills them.
    zero: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    texture: Option<wgpu::Texture>,
    group: Option<wgpu::BindGroup>,
    quads: Option<wgpu::Buffer>,
    scratch: Option<wgpu::Texture>,
    /// Runs of slots whose quads do not overlap, drawn together into the scratch target, and the
    /// blocks of it copied into `texture`: a rectangle of the window and where it goes.
    fills: Vec<(std::ops::Range<u32>, Vec<([u32; 4], [u32; 2])>)>,
}

fn kept_kind(i: &Instance) -> bool {
    i.params[1] == KIND_SHADOW || i.params[1] == KIND_RECT || i.params[1] == KIND_SEGMENT
}

fn reach_px(i: &Instance, target: &[i64; 4]) -> [i64; 4] {
    let r = super::occlusion::reach(i);
    [r[0].max(target[0]), r[1].max(target[1]), r[2].min(target[2]), r[3].min(target[3])]
}

/// The pixels the uber vertex stage's quad of a kept kind can cover, its clip aside.
fn quad_px(i: &Instance, target: &[i64; 4]) -> [i64; 4] {
    let grow = if i.params[1] == KIND_SHADOW { i.params[2] * 3.0 + 1.0 } else if i.params[1] == KIND_SEGMENT { 1.0 } else { 1.0 + i.params[2] * 2.0 }.max(0.0);
    let [x, y, w, h] = i.rect;
    [((x - grow).floor() as i64 - 1).max(target[0]), ((y - grow).floor() as i64 - 1).max(target[1]),
        ((x + w + grow).ceil() as i64 + 1).min(target[2]), ((y + h + grow).ceil() as i64 + 1).min(target[3])]
}

fn hash(i: &Instance) -> u64 {
    bytemuck::cast_ref::<Instance, [u32; 32]>(i).iter().fold(0xcbf2_9ce4_8422_2325u64, |h, w| (h ^ u64::from(*w)).wrapping_mul(0x0000_0100_0000_01b3))
}

fn empty(r: &[i64; 4]) -> bool {
    r[2] <= r[0] || r[3] <= r[1]
}

fn area(r: &[i64; 4]) -> i64 {
    (r[2] - r[0]).max(0) * (r[3] - r[1]).max(0)
}

impl Replay {
    pub(super) fn new(device: &wgpu::Device) -> Replay {
        Replay { integrated: device.adapter_info().device_type == wgpu::DeviceType::IntegratedGpu, ..Default::default() }
    }

    /// Whether this frame draws kept instances: some were picked, and their colours are in place.
    pub(super) fn active(&self) -> bool {
        !self.at.is_empty() && !self.pending.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn clear(&mut self) {
        self.at.clear();
        self.seen.clear();
    }
}

impl Renderer {
    /// Picks the window-pass shadows, rectangles and segments to draw from the kept texture this
    /// frame: outside layer scopes, not wholly hidden, and the same as in the frame before (the
    /// common start and end of the two frames' lists). The kept texture is laid out again when
    /// they are not, in their order, among the instances it holds.
    pub(super) fn find_replay(&mut self, device: &wgpu::Device, instances: &[Instance], scopes: &[(u32, u32)], hidden: &[(u32, u32, u32)], viewport: (u32, u32), plain: bool) {
        let mut r = std::mem::take(&mut self.replay);
        r.at.clear();
        if !r.pending.load(std::sync::atomic::Ordering::Relaxed) {
            if let Some(gpu) = &mut r.gpu { gpu.scratch = None; }
        }
        if !plain || !r.integrated || self.lcd_frame || viewport.0 == 0 || viewport.1 == 0 {
            r.clear();
            self.replay = r;
            return;
        }
        let target = [0, 0, i64::from(viewport.0), i64::from(viewport.1)];
        r.candidates.clear();
        for (index, i) in instances.iter().enumerate() {
            if !kept_kind(i) { continue; }
            let at = index as u32;
            if empty(&reach_px(i, &target)) { continue; }
            if scopes.iter().take_while(|(begin, _)| *begin <= at).any(|(_, end)| at <= *end) { continue; }
            if hidden.binary_search_by_key(&at, |h| h.0).is_ok_and(|k| hidden[k].1 == hidden[k].2) { continue; }
            r.candidates.push(at);
        }
        let same = |a: &Instance, b: &Instance| bytemuck::bytes_of(a) == bytemuck::bytes_of(b);
        let now = |k: usize| &instances[r.candidates[k] as usize];
        let n = r.candidates.len();
        let prefix = (0..n.min(r.seen.len())).take_while(|&k| same(now(k), &r.seen[k])).count();
        let suffix = (1..=(n.min(r.seen.len()) - prefix)).take_while(|&k| same(now(n - k), &r.seen[r.seen.len() - k])).count();
        let steady = |k: usize| k < prefix || k >= n - suffix;
        r.still = if prefix == n && n == r.seen.len() { r.still.saturating_add(1) } else { 0 };
        r.seen.clear();
        r.seen.extend(r.candidates.iter().map(|&at| instances[at as usize]));
        let key = (viewport, self.srgb_blend);
        if r.gpu.as_ref().is_some_and(|g| g.uber != self.pipeline || g.format != self.format) { r.gpu = None; }
        let usable = r.key == Some(key) && r.gpu.is_some() && !r.pending.load(std::sync::atomic::Ordering::Relaxed);
        let mut wanted = 0usize;
        if usable {
            for k in (0..n).filter(|&k| steady(k)) {
                wanted += 1;
                let slot = r.slots.get(&hash(now(k))).copied().filter(|&slot| same(&r.held[slot as usize], now(k)));
                if let Some(slot) = slot { r.at.push((r.candidates[k], slot)); }
            }
        } else {
            wanted = (0..n).filter(|&k| steady(k)).count();
        }
        let missing = wanted - r.at.len();
        let lay_out = !usable || r.held.is_empty() || (missing > 0 && (wanted <= QUICK_LAYOUT || r.still >= STILL_FRAMES));
        if lay_out && wanted > 0 {
            r.at.clear();
            r.held.clear();
            r.held.extend((0..n).filter(|&k| steady(k)).map(|k| *now(k)));
            r.slots.clear();
            for (slot, i) in r.held.iter().enumerate() { r.slots.entry(hash(i)).or_insert(slot as u32); }
            r.key = Some(key);
            self.lay_out_replay(device, &mut r, &target, viewport);
            r.at.extend((0..n).filter(|&k| steady(k)).enumerate().map(|(slot, k)| (r.candidates[k], slot as u32)));
        }
        self.replay = r;
    }

    /// Places the held instances in a new kept texture: runs of instances whose quads do not
    /// overlap fill together, and blocks of neighbours copy together.
    fn lay_out_replay(&self, device: &wgpu::Device, r: &mut Replay, target: &[i64; 4], viewport: (u32, u32)) {
        let gpu = r.gpu.get_or_insert_with(|| self.replay_gpu(device));
        gpu.fills.clear();
        let width = viewport.0;
        let (columns, rows) = ((target[2] + CELL - 1) / CELL, (target[3] + CELL - 1) / CELL);
        let mut used = vec![false; (columns * rows) as usize];
        let mut touched: Vec<usize> = Vec::new();
        let mut block_pixels = 0i64;
        let cells = |q: &[i64; 4]| {
            let (x0, y0, x1, y1) = (q[0] / CELL, q[1] / CELL, (q[2] - 1) / CELL, (q[3] - 1) / CELL);
            (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| (y * columns + x) as usize))
        };
        let mut blocks: Vec<([i64; 4], std::ops::Range<usize>)> = Vec::new();
        let mut run_start = 0usize;
        let mut run_blocks = 0usize;
        for (slot, i) in r.held.iter().enumerate() {
            let quad = quad_px(i, target);
            let overlaps = !empty(&quad) && cells(&quad).any(|c| used[c]);
            if overlaps {
                gpu.fills.push((run_start as u32..slot as u32, Vec::new()));
                touched.drain(..).for_each(|c| used[c] = false);
                run_start = slot;
                run_blocks = blocks.len();
            }
            if !empty(&quad) {
                for c in cells(&quad) {
                    if !used[c] { touched.push(c); }
                    used[c] = true;
                }
            }
            let reach = reach_px(i, target);
            let in_run = blocks.len() > run_blocks;
            match blocks.last_mut() {
                Some((b, members)) if in_run => {
                    let joined = [b[0].min(reach[0]), b[1].min(reach[1]), b[2].max(reach[2]), b[3].max(reach[3])];
                    if area(&joined) <= (block_pixels + area(&reach)) * BLOCK_SPARSE {
                        *b = joined;
                        members.end = slot + 1;
                        block_pixels += area(&reach);
                    } else {
                        blocks.push((reach, slot..slot + 1));
                        block_pixels = area(&reach);
                    }
                }
                _ => {
                    blocks.push((reach, slot..slot + 1));
                    block_pixels = area(&reach);
                }
            }
        }
        gpu.fills.push((run_start as u32..r.held.len() as u32, Vec::new()));
        let (mut x, mut y, mut row) = (0u32, 0u32, 0u32);
        let mut quads: Vec<[f32; 8]> = vec![[0.0; 8]; r.held.len()];
        let mut fill = 0usize;
        for (b, members) in &blocks {
            let (w, h) = ((b[2] - b[0]) as u32, (b[3] - b[1]) as u32);
            if x + w > width { (x, y, row) = (0, y + row, 0); }
            for slot in members.clone() {
                let p = reach_px(&r.held[slot], target);
                quads[slot] = [p[0] as f32, p[1] as f32, (p[2] - p[0]) as f32, (p[3] - p[1]) as f32,
                    (x as i64 + p[0] - b[0]) as f32, (y as i64 + p[1] - b[1]) as f32, 0.0, 0.0];
            }
            while gpu.fills[fill].0.end as usize <= members.start { fill += 1; }
            gpu.fills[fill].1.push(([b[0] as u32, b[1] as u32, w, h], [x, y]));
            x += w;
            row = row.max(h);
        }
        let height = (y + row).max(1);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kept instances"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HELD_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let scratch = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kept instance fill"),
            size: wgpu::Extent3d { width: viewport.0, height: viewport.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HELD_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let size = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("kept instances viewport"),
            contents: bytemuck::cast_slice(&[viewport.0 as f32, viewport.1 as f32, 0.0, 0.0]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let view = texture.create_view(&Default::default());
        gpu.group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kept instances"),
            layout: &gpu.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: size.as_entire_binding() },
            ],
        }));
        gpu.quads = Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("kept instance quads"),
            contents: bytemuck::cast_slice(&quads),
            usage: wgpu::BufferUsages::VERTEX,
        }));
        gpu.texture = Some(texture);
        gpu.scratch = Some(scratch);
        r.pending.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    fn replay_gpu(&self, device: &wgpu::Device) -> Gpu {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("kept instances"), source: wgpu::ShaderSource::Wgsl(WGSL.into()) });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kept instances"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, count: None,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false } },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::VERTEX, count: None,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None } },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("kept instances"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let quad_pipeline = |fragment: &str, format: wgpu::TextureFormat, blend: Option<wgpu::BlendState>| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kept instances"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 32,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
                })],
            },
            primitive: metallib::uber_primitive(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(fragment),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let pipeline = quad_pipeline("fs", self.format, Some(Blend::SourceOver.state()));
        let zero = quad_pipeline("zero", HELD_FORMAT, None);
        let fill = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kept instance fill"),
            layout: Some(&self.layout),
            vertex: wgpu::VertexState {
                module: &self.shader.vertex,
                entry_point: Some(self.vertex_entry),
                compilation_options: Default::default(),
                buffers: &[Some(metallib::uber_vertex_layout())],
            },
            primitive: metallib::uber_primitive(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.shader.fragment,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: HELD_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Gpu { format: self.format, uber: self.pipeline.clone(), pipeline, fill, zero, layout, texture: None, group: None, quads: None, scratch: None, fills: Vec::new() }
    }

    /// Draws each run of held instances into the scratch target, over zeros, and copies its blocks into
    /// the kept texture, once after `find_replay` laid them out.
    pub(super) fn fill_replay(&self, encoder: &mut wgpu::CommandEncoder) {
        let r = &self.replay;
        if !r.pending.swap(false, std::sync::atomic::Ordering::Relaxed) { return; }
        let Some(gpu) = &r.gpu else { return };
        let (Some(texture), Some(scratch), Some(group), Some(quads)) = (&gpu.texture, &gpu.scratch, &gpu.group, &gpu.quads) else { return };
        let view = scratch.create_view(&Default::default());
        for (slots, copies) in &gpu.fills {
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("kept instance fill"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&gpu.zero);
                pass.set_bind_group(0, group, &[]);
                pass.set_vertex_buffer(0, quads.slice(..));
                pass.draw(0..4, slots.clone());
                pass.set_pipeline(&gpu.fill);
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                let members = &r.at[slots.start as usize..slots.end as usize];
                let mut k = 0;
                while k < members.len() {
                    let start = members[k].0;
                    let mut end = start + 1;
                    k += 1;
                    while k < members.len() && members[k].0 == end { end += 1; k += 1; }
                    pass.draw(0..4, start..end);
                }
            }
            for &(rect, at) in copies {
                encoder.copy_texture_to_texture(
                    wgpu::TexelCopyTextureInfo { texture: scratch, mip_level: 0, origin: wgpu::Origin3d { x: rect[0], y: rect[1], z: 0 }, aspect: wgpu::TextureAspect::All },
                    wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d { x: at[0], y: at[1], z: 0 }, aspect: wgpu::TextureAspect::All },
                    wgpu::Extent3d { width: rect[2], height: rect[3], depth_or_array_layers: 1 },
                );
            }
        }
    }

    /// Draws held instances `slots` from the kept texture.
    pub(super) fn draw_replayed(&self, pass: &mut wgpu::RenderPass<'_>, slots: std::ops::Range<u32>) {
        let Some(gpu) = &self.replay.gpu else { return };
        let (Some(group), Some(quads)) = (&gpu.group, &gpu.quads) else { return };
        pass.set_pipeline(&gpu.pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.set_vertex_buffer(0, quads.slice(..));
        pass.draw(0..4, slots);
    }
}
