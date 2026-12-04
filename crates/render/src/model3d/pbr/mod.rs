mod bake;
mod canvas;
mod env;
mod instances;
mod presets;
mod renderer;
pub mod scene;
mod util;

pub use presets::Preset;
pub use canvas::StudioCanvas;
pub use instances::{instances, Instances};
pub use renderer::{place_key, Backdrop, ModelArrays, PlaceKey, Studio, View, OUTPUT_FORMAT};
pub use scene::StudioScene;

pub struct StudioHeadless {
    device: wgpu::Device,
    queue: wgpu::Queue,
    studio: Studio,
    size: (u32, u32),
    target: wgpu::Texture,
    bake_seconds: f64,
}

impl StudioHeadless {
    pub fn new(scene: &StudioScene, models: ModelArrays, size: (u32, u32)) -> StudioHeadless {
        let (device, queue) = crate::headless::headless_device();
        let started = std::time::Instant::now();
        let mut studio = Studio::new(&device, &queue);
        studio.load(&device, &queue, scene, models);
        device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).expect("GPU finishes the studio bake");
        let bake_seconds = started.elapsed().as_secs_f64();
        StudioHeadless { bake_seconds, ..StudioHeadless::on(device, queue, studio, size) }
    }

    pub fn on(device: wgpu::Device, queue: wgpu::Queue, studio: Studio, size: (u32, u32)) -> StudioHeadless {
        let target = util::texture(&device, util::TextureSpec {
            label: "studio headless",
            size,
            layers: 1,
            mips: 1,
            samples: 1,
            format: OUTPUT_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        });
        StudioHeadless { device, queue, studio, size, target, bake_seconds: 0.0 }
    }

    pub fn bake_seconds(&self) -> f64 {
        self.bake_seconds
    }

    pub fn draw(&mut self, scene: &StudioScene, view: &View, make: &dyn Fn() -> Instances) {
        let output = self.target.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("studio headless") });
        self.studio.render(&self.device, &self.queue, &mut encoder, scene, view, make, self.size, &output);
        let submitted = self.queue.submit([encoder.finish()]);
        self.device.poll(wgpu::PollType::Wait { submission_index: Some(submitted), timeout: None }).expect("GPU finishes the studio frame");
    }

    pub fn bench(&mut self, scene: &StudioScene, view: &View, make: &dyn Fn() -> Instances, n: u32) -> f64 {
        self.draw(scene, view, make);
        let output = self.target.create_view(&Default::default());
        let started = std::time::Instant::now();
        for _ in 0..n {
            let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("studio bench") });
            self.studio.render(&self.device, &self.queue, &mut encoder, scene, view, make, self.size, &output);
            self.queue.submit([encoder.finish()]);
        }
        self.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).expect("GPU finishes the studio frames");
        started.elapsed().as_secs_f64() * 1000.0 / f64::from(n)
    }

    pub fn rgba(&self) -> Vec<u8> {
        let (width, height) = self.size;
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("studio readback"),
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("studio readback") });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &self.target, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &readback, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        let submitted = self.queue.submit([encoder.finish()]);
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |result| result.expect("map the studio readback"));
        self.device.poll(wgpu::PollType::Wait { submission_index: Some(submitted), timeout: None }).expect("GPU copies the studio frame");
        let mapped = slice.get_mapped_range().expect("read the mapped studio readback");
        (0..height as usize).flat_map(|y| &mapped[y * row as usize..y * row as usize + width as usize * 4]).copied().collect()
    }
}
