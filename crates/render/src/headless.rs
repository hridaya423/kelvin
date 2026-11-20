use crate::camera::Camera;
use crate::renderer::{CompositeTarget, Renderer};
use crate::scene::Scene;

const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub fn render_png(scene: &Scene, camera: &Camera, size: (u32, u32)) -> Vec<u8> {
    let rgba = render_rgba(scene, camera, size);
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, size.0, size.1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut writer = encoder.write_header().expect("PNG header into memory");
    writer.write_image_data(&rgba).expect("PNG data into memory");
    writer.finish().expect("PNG end into memory");
    png
}

pub fn render_rgba(scene: &Scene, camera: &Camera, size: (u32, u32)) -> Vec<u8> {
    let (device, queue) = headless_device();
    let mut renderer = Renderer::new(&device);
    renderer.upload(&device, &queue, scene);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("kelvin png"),
        size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TARGET_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let row = (size.0 * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("kelvin png readback"),
        size: u64::from(row) * u64::from(size.1),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("kelvin png") });
    renderer.render_layers(&device, &queue, &mut encoder, scene, camera, size);
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("kelvin png"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let target = CompositeTarget { format: TARGET_FORMAT, linear: false, size: [size.0, size.1] };
        renderer.composite(&device, &queue, &mut pass, target, [0.0, 0.0, size.0 as f32, size.1 as f32]);
    }
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { texture: &target, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::TexelCopyBufferInfo { buffer: &readback, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
        wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
    );
    queue.submit([encoder.finish()]);
    let slice = readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, |result| result.expect("map the PNG readback"));
    device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).expect("GPU finishes the PNG frame");
    let mapped = slice.get_mapped_range().expect("read the mapped PNG readback");
    let mut rgba = Vec::with_capacity((size.0 * size.1 * 4) as usize);
    for y in 0..size.1 as usize {
        let start = y * row as usize;
        rgba.extend_from_slice(&mapped[start..start + size.0 as usize * 4]);
    }
    rgba
}

fn request_adapter(instance: &wgpu::Instance, power_preference: wgpu::PowerPreference) -> Option<wgpu::Adapter> {
    pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference, force_fallback_adapter: false, compatible_surface: None, apply_limit_buckets: false })).ok()
}

fn adapters(instance: &wgpu::Instance, backends: wgpu::Backends) -> Vec<wgpu::Adapter> {
    if let Some(name) = std::env::var("WGPU_ADAPTER_NAME").ok().map(|n| n.to_lowercase()) {
        let adapter = pollster::block_on(instance.enumerate_adapters(backends)).into_iter().find(|a| a.get_info().name.to_lowercase().contains(&name));
        return vec![adapter.unwrap_or_else(|| panic!("no GPU adapter matches WGPU_ADAPTER_NAME={name}"))];
    }
    let preferred = wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::LowPower);
    let mut found: Vec<wgpu::Adapter> = Vec::new();
    for preference in [preferred, wgpu::PowerPreference::HighPerformance] {
        if let Some(adapter) = request_adapter(instance, preference) {
            if !found.iter().any(|a| a.get_info().name == adapter.get_info().name) {
                found.push(adapter);
            }
        }
    }
    found
}

pub(crate) fn headless_device() -> (wgpu::Device, wgpu::Queue) {
    let backends = if cfg!(target_os = "windows") { wgpu::Backends::DX12 } else { wgpu::Backends::all() };
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends, ..wgpu::InstanceDescriptor::new_without_display_handle() });
    let candidates = adapters(&instance, backends);
    assert!(!candidates.is_empty(), "a GPU adapter for headless rendering");
    let mut failure = String::new();
    for (index, adapter) in candidates.iter().enumerate() {
        let request = wgpu::DeviceDescriptor {
            label: Some("kelvin headless"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
            experimental_features: Default::default(),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            trace: Default::default(),
        };
        match pollster::block_on(adapter.request_device(&request)) {
            Ok(pair) => return pair,
            Err(error) => {
                let name = adapter.get_info().name;
                failure = format!("{name}: {error:?}");
                if let Some(next) = candidates.get(index + 1) {
                    eprintln!("headless GPU: no device on {name} ({error:?}); trying {}", next.get_info().name);
                }
            }
        }
    }
    panic!("a GPU device for headless rendering ({failure})")
}
