use kelvin_render::{Camera, CompositeTarget, Renderer};

type Done = Box<dyn FnOnce([u32; 2], [u32; 2], Vec<u8>) + Send>;

pub struct Capture {
    pub settled: bool,
    pub camera: Option<Camera>,
    pub presses: Option<u64>,
    pub held: Option<([u32; 2], [u32; 2])>,
    done: Done,
}

impl Capture {
    pub fn new(done: impl FnOnce([u32; 2], [u32; 2], Vec<u8>) + Send + 'static) -> Capture {
        Capture { settled: false, camera: None, presses: None, held: None, done: Box::new(done) }
    }

    pub(super) fn take(self, device: &wgpu::Device, queue: &wgpu::Queue, renderer: &mut Renderer, (format, linear): (wgpu::TextureFormat, bool), size: (u32, u32), scale: f64) {
        let swap = match format {
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => true,
            wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => false,
            _ => return,
        };
        let (width, height) = size;
        let points = [(f64::from(width) / scale).round() as u32, (f64::from(height) / scale).round() as u32];
        if self.held == Some(([width, height], points)) {
            return;
        }
        let extent = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kelvin first picture"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: Some("kelvin first picture readback"), size: u64::from(row) * u64::from(height), usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("kelvin first picture"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        renderer.composite(device, queue, &mut pass, CompositeTarget { format, linear, size: [width, height] }, [0.0, 0.0, width as f32, height as f32]);
        drop(pass);
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
            extent,
        );
        queue.submit([encoder.finish()]);
        let (device, done) = (device.clone(), self.done);
        let _ = std::thread::Builder::new().name("kelvin-first-picture".into()).spawn(move || {
            let slice = buffer.slice(..);
            slice.map_async(wgpu::MapMode::Read, |_| {});
            if device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).is_err() {
                return;
            }
            let Ok(mapped) = slice.get_mapped_range() else { return };
            let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
            for y in 0..height as usize {
                let start = y * row as usize;
                rgba.extend_from_slice(&mapped[start..start + width as usize * 4]);
            }
            if swap {
                for pixel in rgba.chunks_exact_mut(4) {
                    pixel.swap(0, 2);
                }
            }
            done([width, height], points, rgba);
        });
    }
}
