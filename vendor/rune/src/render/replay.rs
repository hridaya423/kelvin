//! Shadows of the window's pass that stay the same from frame to frame, drawn from a texture.
//!
//! A shadow's colour at a pixel depends on its instance, the globals and the pixel alone, never on
//! what lies under it. When the window's pass has the same shadows (byte for byte) in two frames
//! running, each one is drawn once with the uber pipeline into a float target of the window's
//! size (the same pixels, the same coordinates), and the 32-bit float colour of each pixel it
//! reaches is kept in a texture. The frame pass then draws a quad that returns those bits for
//! each kept shadow at its place: the blend unit gets the same source as from the uber shader,
//! and computes `src + dst * (1 - src.a)` from the same two operands, so the target gets the same
//! bytes. A pixel of the quad that the shadow's own quad does not cover holds zero, and a zero
//! source leaves the target as it is.

use super::*;
use wgpu::util::DeviceExt;

/// Smaller shadows are drawn as they are.
const MIN_PIXELS: i64 = 4096;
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
";

/// What the kept colours depend on besides the instances: the viewport and sRGB blending.
type Key = ((u32, u32), bool);

#[derive(Default)]
pub(super) struct Replay {
    /// This frame: the window-pass instances drawn from the texture, and the slot of each.
    pub(super) at: Vec<(u32, u32)>,
    candidates: Vec<(u32, Instance)>,
    seen: Vec<Instance>,
    held: Vec<Instance>,
    key: Option<Key>,
    gpu: Option<Gpu>,
    /// Set while the held colours wait for `fill` to draw them.
    pending: std::sync::atomic::AtomicBool,
}

struct Gpu {
    format: wgpu::TextureFormat,
    uber: wgpu::RenderPipeline,
    pipeline: wgpu::RenderPipeline,
    fill: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    texture: Option<wgpu::Texture>,
    group: Option<wgpu::BindGroup>,
    quads: Option<wgpu::Buffer>,
    scratch: Option<wgpu::Texture>,
    /// For each slot: the pixels its shadow reaches, and where they lie in `texture`.
    places: Vec<([u32; 4], [u32; 2])>,
}

fn reach_px(i: &Instance, target: &[i64; 4]) -> [i64; 4] {
    let [x, y, w, h] = i.rect;
    let grow = i.params[2] * 3.0 + 1.0;
    let r = [(x - grow).max(i.clip[0] - 0.5).floor() as i64, (y - grow).max(i.clip[1] - 0.5).floor() as i64,
        (x + w + grow).min(i.clip[2] + 0.5).ceil() as i64, (y + h + grow).min(i.clip[3] + 0.5).ceil() as i64];
    [r[0].max(target[0]), r[1].max(target[1]), r[2].min(target[2]), r[3].min(target[3])]
}

impl Replay {
    /// Whether this frame draws kept shadows: some were picked, and their colours are in place.
    pub(super) fn active(&self) -> bool {
        !self.at.is_empty() && !self.pending.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn clear(&mut self) {
        self.at.clear();
        self.seen.clear();
    }
}

impl Renderer {
    /// Picks the window-pass shadows to draw from the kept texture this frame: those of a frame
    /// whose shadows are the ones of the frame before, outside layer scopes and not wholly hidden.
    pub(super) fn find_replay(&mut self, device: &wgpu::Device, instances: &[Instance], scopes: &[(u32, u32)], hidden: &[(u32, u32, u32)], viewport: (u32, u32), plain: bool) {
        let mut r = std::mem::take(&mut self.replay);
        r.at.clear();
        if !r.pending.load(std::sync::atomic::Ordering::Relaxed) {
            if let Some(gpu) = &mut r.gpu { gpu.scratch = None; }
        }
        if !plain || self.lcd_frame || viewport.0 == 0 || viewport.1 == 0 {
            r.clear();
            self.replay = r;
            return;
        }
        let target = [0, 0, i64::from(viewport.0), i64::from(viewport.1)];
        r.candidates.clear();
        for (index, i) in instances.iter().enumerate() {
            if i.params[1] != KIND_SHADOW { continue; }
            let at = index as u32;
            let reach = reach_px(i, &target);
            if (reach[2] - reach[0]).max(0) * (reach[3] - reach[1]).max(0) < MIN_PIXELS { continue; }
            if scopes.iter().take_while(|(begin, _)| *begin <= at).any(|(_, end)| at <= *end) { continue; }
            if hidden.binary_search_by_key(&at, |h| h.0).is_ok_and(|k| hidden[k].1 == hidden[k].2) { continue; }
            r.candidates.push((at, *i));
        }
        let key = (viewport, self.srgb_blend);
        let same = |held: &[Instance], candidates: &[(u32, Instance)]| held.len() == candidates.len()
            && held.iter().zip(candidates).all(|(h, (_, c))| bytemuck::bytes_of(h) == bytemuck::bytes_of(c));
        let uber_changed = r.gpu.as_ref().is_some_and(|g| g.uber != self.pipeline || g.format != self.format);
        if uber_changed { r.gpu = None; }
        let kept = r.key == Some(key) && r.gpu.is_some() && !r.pending.load(std::sync::atomic::Ordering::Relaxed) && same(&r.held, &r.candidates);
        if !kept {
            let steady = same(&r.seen, &r.candidates) && !r.candidates.is_empty();
            r.seen.clear();
            r.seen.extend(r.candidates.iter().map(|(_, i)| *i));
            if !steady {
                r.held.clear();
                self.replay = r;
                return;
            }
            r.held.clear();
            r.held.extend(r.candidates.iter().map(|(_, i)| *i));
            r.key = Some(key);
            self.lay_out_replay(device, &mut r, &target, viewport);
        }
        r.at.extend(r.candidates.iter().enumerate().map(|(slot, (at, _))| (*at, slot as u32)));
        self.replay = r;
    }

    fn lay_out_replay(&self, device: &wgpu::Device, r: &mut Replay, target: &[i64; 4], viewport: (u32, u32)) {
        let gpu = r.gpu.get_or_insert_with(|| self.replay_gpu(device));
        gpu.places.clear();
        let width = viewport.0;
        let (mut x, mut y, mut row) = (0u32, 0u32, 0u32);
        let mut quads: Vec<[f32; 8]> = Vec::with_capacity(r.held.len());
        for i in &r.held {
            let p = reach_px(i, target);
            let (w, h) = ((p[2] - p[0]) as u32, (p[3] - p[1]) as u32);
            if x + w > width { (x, y, row) = (0, y + row, 0); }
            gpu.places.push(([p[0] as u32, p[1] as u32, w, h], [x, y]));
            quads.push([p[0] as f32, p[1] as f32, w as f32, h as f32, x as f32, y as f32, 0.0, 0.0]);
            x += w;
            row = row.max(h);
        }
        let height = (y + row).max(1);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kept shadows"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HELD_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let scratch = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow fill"),
            size: wgpu::Extent3d { width: viewport.0, height: viewport.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HELD_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let size = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("kept shadows viewport"),
            contents: bytemuck::cast_slice(&[viewport.0 as f32, viewport.1 as f32, 0.0, 0.0]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let view = texture.create_view(&Default::default());
        gpu.group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kept shadows"),
            layout: &gpu.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: size.as_entire_binding() },
            ],
        }));
        gpu.quads = Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("kept shadow quads"),
            contents: bytemuck::cast_slice(&quads),
            usage: wgpu::BufferUsages::VERTEX,
        }));
        gpu.texture = Some(texture);
        gpu.scratch = Some(scratch);
        r.pending.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    fn replay_gpu(&self, device: &wgpu::Device) -> Gpu {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("kept shadows"), source: wgpu::ShaderSource::Wgsl(WGSL.into()) });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kept shadows"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, count: None,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false } },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::VERTEX, count: None,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None } },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("kept shadows"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kept shadows"),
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
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: self.format, blend: Some(Blend::SourceOver.state()), write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let fill = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow fill"),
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
        Gpu { format: self.format, uber: self.pipeline.clone(), pipeline, fill, layout, texture: None, group: None, quads: None, scratch: None, places: Vec::new() }
    }

    /// Draws each held shadow alone into the scratch target and copies the pixels it reaches into
    /// the kept texture, once after `find_replay` laid them out.
    pub(super) fn fill_replay(&self, encoder: &mut wgpu::CommandEncoder) {
        let r = &self.replay;
        if !r.pending.swap(false, std::sync::atomic::Ordering::Relaxed) { return; }
        let Some(gpu) = &r.gpu else { return };
        let (Some(texture), Some(scratch)) = (&gpu.texture, &gpu.scratch) else { return };
        let view = scratch.create_view(&Default::default());
        for (&(index, _), &(reach, at)) in r.at.iter().zip(&gpu.places) {
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("shadow fill"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&gpu.fill);
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                pass.set_scissor_rect(reach[0], reach[1], reach[2], reach[3]);
                pass.draw(0..4, index..index + 1);
            }
            encoder.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo { texture: scratch, mip_level: 0, origin: wgpu::Origin3d { x: reach[0], y: reach[1], z: 0 }, aspect: wgpu::TextureAspect::All },
                wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d { x: at[0], y: at[1], z: 0 }, aspect: wgpu::TextureAspect::All },
                wgpu::Extent3d { width: reach[2], height: reach[3], depth_or_array_layers: 1 },
            );
        }
    }

    /// Draws held shadow `slot` from the kept texture.
    pub(super) fn draw_replayed(&self, pass: &mut wgpu::RenderPass<'_>, slot: u32) {
        let Some(gpu) = &self.replay.gpu else { return };
        let (Some(group), Some(quads)) = (&gpu.group, &gpu.quads) else { return };
        pass.set_pipeline(&gpu.pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.set_vertex_buffer(0, quads.slice(..));
        pass.draw(0..4, slot..slot + 1);
    }
}
