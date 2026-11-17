use std::ops::Range;

use bytemuck::{Pod, Zeroable};

use crate::camera::{Camera, View};
use crate::encode::{GpuPrim, GpuTri};
use crate::scene::Scene;

const COVERAGE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const PLACEMENT_STRIDE: u64 = 256;
const PLACEMENTS: u32 = 16;
const HIGHLIGHT_LIFT: f32 = 0.55;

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
    prim_pipelines: [wgpu::RenderPipeline; 2],
    tri_pipelines: [wgpu::RenderPipeline; 2],
    composite_shader: wgpu::ShaderModule,
    composite_pipelines: Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    view: wgpu::Buffer,
    emphasis: Grown,
    shared: Option<wgpu::BindGroup>,
    layers: Vec<LayerBuffers>,
    tones: Grown,
    placements: wgpu::Buffer,
    placement_cursor: u32,
    coverage: Option<Coverage>,
    composite_bind: Option<wgpu::BindGroup>,
    visible: u32,
    background: [f32; 3],
}

struct Grown {
    buffer: wgpu::Buffer,
    bytes: u64,
    label: &'static str,
}

struct LayerBuffers {
    prims: Grown,
    tris: Grown,
    bind: wgpu::BindGroup,
    prim_count: u32,
    tri_count: u32,
}

struct Coverage {
    sample: wgpu::TextureView,
    slices: Vec<wgpu::TextureView>,
    size: (u32, u32),
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Tone {
    color: [f32; 4],
    bright: [f32; 4],
    slot: u32,
    pad: [u32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Placement {
    rect: [f32; 4],
    target_size: [f32; 2],
    linear_out: u32,
    layer_count: u32,
    background: [f32; 4],
}

impl Renderer {
    pub fn new(device: &wgpu::Device) -> Renderer {
        let storage = |binding| layout_entry(binding, buffer_type(wgpu::BufferBindingType::Storage { read_only: true }, false));
        let shared_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kelvin shared"),
            entries: &[layout_entry(0, buffer_type(wgpu::BufferBindingType::Uniform, false)), storage(1)],
        });
        let layer_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kelvin layer"),
            entries: &[storage(0), storage(1)],
        });
        let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kelvin composite"),
            entries: &[
                layout_entry(0, buffer_type(wgpu::BufferBindingType::Uniform, true)),
                storage(1),
                layout_entry(
                    2,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
            ],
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
        let masks = [wgpu::ColorWrites::RED | wgpu::ColorWrites::GREEN, wgpu::ColorWrites::BLUE | wgpu::ColorWrites::ALPHA];
        let coverage_pipeline = |vertex: &str, fragment: &str, topology, mask| {
            let max = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Max };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(vertex),
                layout: Some(&coverage_pipeline_layout),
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
        let strip = wgpu::PrimitiveTopology::TriangleStrip;
        let list = wgpu::PrimitiveTopology::TriangleList;
        let prim_pipelines = masks.map(|m| coverage_pipeline("prim_vertex", "prim_fragment", strip, m));
        let tri_pipelines = masks.map(|m| coverage_pipeline("tri_vertex", "tri_fragment", list, m));
        let view = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kelvin view"),
            size: std::mem::size_of::<View>() as u64,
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
            emphasis: Grown::new(device, "kelvin emphasis", 4096),
            tones: Grown::new(device, "kelvin tones", 64 * std::mem::size_of::<Tone>() as u64),
            shared_layout,
            layer_layout,
            composite_layout,
            prim_pipelines,
            tri_pipelines,
            composite_shader,
            composite_pipelines: Vec::new(),
            view,
            shared: None,
            layers: Vec::new(),
            placements,
            placement_cursor: 0,
            coverage: None,
            composite_bind: None,
            visible: 0,
            background: [0.0; 3],
        }
    }

    pub fn sync(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &mut Scene) {
        let dirty = scene.emphasis.take_dirty();
        if self.emphasis.write(device, queue, &scene.emphasis.items, Some(dirty)) {
            self.shared = None;
        }
        for (i, layer) in scene.layers.iter_mut().enumerate() {
            let prims = layer.prims.take_dirty();
            let tris = layer.tris.take_dirty();
            self.write_layer(device, queue, i, &layer.prims.items, &layer.tris.items, Some((prims, tris)));
        }
    }

    pub(crate) fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &Scene) {
        if self.emphasis.write(device, queue, &scene.emphasis.items, None) {
            self.shared = None;
        }
        for (i, layer) in scene.layers.iter().enumerate() {
            self.write_layer(device, queue, i, &layer.prims.items, &layer.tris.items, None);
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
    ) {
        while self.layers.len() <= index {
            let prims = Grown::new(device, "kelvin prims", 64 * std::mem::size_of::<GpuPrim>() as u64);
            let tris = Grown::new(device, "kelvin tris", 64 * std::mem::size_of::<GpuTri>() as u64);
            let bind = layer_bind(device, &self.layer_layout, &prims, &tris);
            self.layers.push(LayerBuffers { prims, tris, bind, prim_count: 0, tri_count: 0 });
        }
        let (prim_dirty, tri_dirty) = match dirty {
            Some((p, t)) => (Some(p), Some(t)),
            None => (None, None),
        };
        let layer = &mut self.layers[index];
        let grew_prims = layer.prims.write(device, queue, prims, prim_dirty);
        let grew_tris = layer.tris.write(device, queue, tris, tri_dirty);
        if grew_prims || grew_tris {
            layer.bind = layer_bind(device, &self.layer_layout, &layer.prims, &layer.tris);
        }
        layer.prim_count = prims.len() as u32;
        layer.tri_count = tris.len() as u32;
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
        queue.write_buffer(&self.view, 0, bytemuck::bytes_of(&camera.view(size, scene.dim_normal)));
        let visible: Vec<usize> = (0..scene.layers.len().min(self.layers.len()))
            .filter(|&i| {
                let style = scene.layers[i].style;
                let gpu = &self.layers[i];
                style.visible && style.opacity > 0.0 && gpu.prim_count + gpu.tri_count > 0
            })
            .collect();
        let slices = visible.len().div_ceil(2).max(1) as u32;
        if self.coverage.as_ref().is_none_or(|c| c.size != size || (c.slices.len() as u32) < slices) {
            self.coverage = Some(Coverage::new(device, size, slices));
            self.composite_bind = None;
        }
        let tones: Vec<Tone> = visible
            .iter()
            .enumerate()
            .map(|(slot, &i)| {
                let style = scene.layers[i].style;
                let lift = |c: f32| c + (1.0 - c) * HIGHLIGHT_LIFT;
                let [r, g, b] = style.color;
                Tone { color: [r, g, b, style.opacity.clamp(0.0, 1.0)], bright: [lift(r), lift(g), lift(b), 1.0], slot: slot as u32, pad: [0; 3] }
            })
            .collect();
        if self.tones.write(device, queue, &tones, None) {
            self.composite_bind = None;
        }
        self.visible = visible.len() as u32;
        self.background = scene.background;
        self.placement_cursor = 0;
        if self.shared.is_none() {
            self.shared = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("kelvin shared"),
                layout: &self.shared_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.view.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: self.emphasis.buffer.as_entire_binding() },
                ],
            }));
        }
        let coverage = self.coverage.as_ref().expect("coverage target made above");
        for (slice, view) in coverage.slices.iter().enumerate().take(slices as usize) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("kelvin coverage"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, self.shared.as_ref(), &[]);
            for half in 0..2 {
                let Some(&index) = visible.get(slice * 2 + half) else { continue };
                let layer = &self.layers[index];
                pass.set_bind_group(1, &layer.bind, &[]);
                if layer.prim_count > 0 {
                    pass.set_pipeline(&self.prim_pipelines[half]);
                    pass.draw(0..4, 0..layer.prim_count);
                }
                if layer.tri_count > 0 {
                    pass.set_pipeline(&self.tri_pipelines[half]);
                    pass.draw(0..layer.tri_count * 3, 0..1);
                }
            }
        }
    }

    pub fn composite(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pass: &mut wgpu::RenderPass<'_>, target: CompositeTarget, rect: [f32; 4]) {
        if !self.composite_pipelines.iter().any(|(f, _)| *f == target.format) {
            let pipeline = self.composite_pipeline(device, target.format);
            self.composite_pipelines.push((target.format, pipeline));
        }
        let Some(coverage) = &self.coverage else { return };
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
                ],
            }));
        }
        let [r, g, b] = self.background;
        let placement = Placement {
            rect,
            target_size: [target.size[0] as f32, target.size[1] as f32],
            linear_out: u32::from(target.linear),
            layer_count: self.visible,
            background: [r, g, b, 1.0],
        };
        let offset = u64::from(self.placement_cursor % PLACEMENTS) * PLACEMENT_STRIDE;
        self.placement_cursor += 1;
        queue.write_buffer(&self.placements, offset, bytemuck::bytes_of(&placement));
        let pipeline = &self.composite_pipelines.iter().find(|(f, _)| *f == target.format).expect("pipeline made above").1;
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, self.composite_bind.as_ref(), &[offset as u32]);
        pass.draw(0..4, 0..1);
    }

    fn composite_pipeline(&self, device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kelvin composite"),
            bind_group_layouts: &[Some(&self.composite_layout)],
            immediate_size: 0,
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kelvin composite"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &self.composite_shader,
                entry_point: Some("composite_vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.composite_shader,
                entry_point: Some("composite_fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

impl Grown {
    fn new(device: &wgpu::Device, label: &'static str, bytes: u64) -> Grown {
        Grown { buffer: storage_buffer(device, label, bytes), bytes, label }
    }

    fn write<T: Pod>(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, items: &[T], dirty: Option<Vec<Range<u32>>>) -> bool {
        let item = std::mem::size_of::<T>() as u64;
        let needed = items.len() as u64 * item;
        let grew = needed > self.bytes;
        if grew {
            self.bytes = needed.next_power_of_two().max(self.bytes * 2);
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

impl Coverage {
    fn new(device: &wgpu::Device, size: (u32, u32), slices: u32) -> Coverage {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kelvin coverage"),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: slices },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COVERAGE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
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
        Coverage { sample, slices, size }
    }
}

fn storage_buffer(device: &wgpu::Device, label: &'static str, bytes: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes.max(16),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn layer_bind(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, prims: &Grown, tris: &Grown) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("kelvin layer"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: prims.buffer.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: tris.buffer.as_entire_binding() },
        ],
    })
}

fn buffer_type(ty: wgpu::BufferBindingType, has_dynamic_offset: bool) -> wgpu::BindingType {
    wgpu::BindingType::Buffer { ty, has_dynamic_offset, min_binding_size: None }
}

fn layout_entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT, ty, count: None }
}
