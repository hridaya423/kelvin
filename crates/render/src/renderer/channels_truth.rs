use std::time::Instant;

use kelvin_engine::geom::V2;

use super::*;
use crate::headless::headless_device;
use crate::pcb::{BoardScene, Inputs, ViewOptions};
use crate::scene::{Emphasis, LayerStyle, Shape};

struct Side {
    renderer: Renderer,
    target: wgpu::Texture,
    readback: wgpu::Buffer,
    size: (u32, u32),
    cpu: Vec<f64>,
    remade: u32,
}

impl Side {
    fn new(device: &wgpu::Device, size: (u32, u32), keep_all: bool) -> Side {
        let mut renderer = Renderer::new(device);
        renderer.keep_all = keep_all;
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kelvin channels"),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let row = (size.0 * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let readback = device.create_buffer(&wgpu::BufferDescriptor { label: Some("kelvin channels"), size: u64::from(row) * u64::from(size.1), usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        Side { renderer, target, readback, size, cpu: Vec::new(), remade: 0 }
    }

    fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &Scene, camera: &Camera) -> Vec<u8> {
        let size = self.size;
        let view = self.target.create_view(&wgpu::TextureViewDescriptor::default());
        let held = self.slices();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("kelvin channels") });
        let started = Instant::now();
        self.renderer.render_layers(device, queue, &mut encoder, scene, camera, size);
        self.cpu.push(started.elapsed().as_secs_f64() * 1e3);
        self.remade += u32::from(held != 0 && held != self.slices());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("kelvin channels"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let target = CompositeTarget { format: wgpu::TextureFormat::Rgba8Unorm, linear: false, size: [size.0, size.1] };
            self.renderer.composite(device, queue, &mut pass, target, [0.0, 0.0, size.0 as f32, size.1 as f32]);
        }
        let row = (size.0 * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &self.target, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &self.readback, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
            wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        );
        queue.submit([encoder.finish()]);
        self.readback.slice(..).map_async(wgpu::MapMode::Read, |result| result.expect("map the frame"));
        device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).expect("GPU finishes the frame");
        let mapped = self.readback.slice(..).get_mapped_range().expect("read the frame");
        let mut rgba = Vec::with_capacity((size.0 * size.1 * 4) as usize);
        for y in 0..size.1 as usize {
            rgba.extend_from_slice(&mapped[y * row as usize..y * row as usize + size.0 as usize * 4]);
        }
        drop(mapped);
        self.readback.unmap();
        rgba
    }

    fn slices(&self) -> u32 {
        self.renderer.coverage_slices()
    }

    fn bytes(&self) -> u64 {
        self.renderer.memory().coverage_bytes()
    }
}

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a != b).count()
}

fn panned(from: Camera, x: f64, y: f64) -> Camera {
    Camera { center: [from.center[0] + x / from.pixels_per_nm, from.center[1] + y / from.pixels_per_nm], ..from }
}

const CLUSTERS: i32 = 12;
const APART: i32 = 1_000_000;

fn spread_scene(mirror: bool) -> (Scene, Vec<crate::scene::Handle>) {
    let mut scene = Scene::new([0.1, 0.1, 0.1]);
    scene.mirror = mirror;
    let mut first = Vec::new();
    for k in 0..CLUSTERS {
        let layer = scene.add_layer(LayerStyle { color: [0.3 + 0.05 * k as f32, 0.8, 0.3], opacity: 0.7, visible: true });
        for n in 0..20 {
            let at = V2::new(k * APART + n * 21_000 - 200_000, n * 13_000 % 260_000 - 130_000);
            let handle = scene.insert(layer, &Shape::Segment { a: at, b: V2::new(at.x + 60_000, at.y + 40_000), width: 9_000 });
            if n == 0 {
                first.push(handle);
            }
            if n % 7 == 0 {
                scene.set_emphasis(handle, Emphasis::Highlight);
            }
        }
    }
    (scene, first)
}

#[test]
fn frames_that_drop_the_channels_with_nothing_in_view_equal_frames_that_keep_every_channel() {
    let (device, queue) = headless_device();
    let size = (160, 96);
    for mirror in [false, true] {
        for split_ms in [0.0, 200.0] {
            let near = Camera { center: [0.0, 0.0], pixels_per_nm: 160.0 / 1_300_000.0 };
            let all = Camera { center: [f64::from(APART * CLUSTERS / 2), 0.0], pixels_per_nm: 160.0 / f64::from(APART * (CLUSTERS + 1)) };
            let mut cameras = vec![near; 4];
            for step in 1..90 {
                cameras.push(panned(near, f64::from(step * 23), f64::from(step % 3)));
            }
            cameras.extend([all; 6]);
            cameras.extend([near; 8]);
            let (mut shed_scene, shed_first) = spread_scene(mirror);
            let (mut kept_scene, kept_first) = spread_scene(mirror);
            let mut shed = Side::new(&device, size, false);
            let mut kept = Side::new(&device, size, true);
            shed.renderer.sync(&device, &queue, &mut shed_scene);
            kept.renderer.sync(&device, &queue, &mut kept_scene);
            let (mut fewest, mut compared, mut second) = (u32::MAX, 0, false);
            for (k, camera) in cameras.iter().enumerate() {
                shed.renderer.set_full_draw_ms(split_ms);
                kept.renderer.set_full_draw_ms(split_ms);
                let a = shed.frame(&device, &queue, &shed_scene, camera);
                let b = kept.frame(&device, &queue, &kept_scene, camera);
                fewest = fewest.min(shed.slices());
                second |= shed.renderer.more_coverage.is_some();
                if split_ms == 0.0 || (!shed.renderer.pending() && !kept.renderer.pending()) {
                    compared += 1;
                    assert_eq!(differing(&a, &b), 0, "frame {k}, mirror {mirror}, split {split_ms}");
                }
            }
            assert!(compared > 4, "{compared} frames compared");
            assert!(second, "a frame took its extra slices from the second array");
            assert!(fewest < kept.slices(), "{fewest} slices against {}", kept.slices());

            for step in 0..14 {
                let far = V2::new(-7 * APART, 0);
                for (scene, first) in [(&mut shed_scene, &shed_first), (&mut kept_scene, &kept_first)] {
                    match step {
                        1 => scene.translate(first[7], far),
                        3 => scene.translate(first[7], V2::new(-far.x, 0)),
                        5..=8 => scene.translate_all(&first[9..10], V2::new(-9 * APART / 4, 0)),
                        9 => scene.settle(),
                        11 => scene.set_emphasis(first[0], Emphasis::Highlight),
                        _ => {}
                    }
                }
                shed.renderer.sync(&device, &queue, &mut shed_scene);
                kept.renderer.sync(&device, &queue, &mut kept_scene);
                shed.renderer.set_full_draw_ms(split_ms);
                kept.renderer.set_full_draw_ms(split_ms);
                let a = shed.frame(&device, &queue, &shed_scene, &near);
                let b = kept.frame(&device, &queue, &kept_scene, &near);
                if split_ms == 0.0 || (!shed.renderer.pending() && !kept.renderer.pending()) {
                    assert_eq!(differing(&a, &b), 0, "edit step {step}, mirror {mirror}, split {split_ms}");
                }
            }
        }
    }
}

const SCREEN: (u32, u32) = (2880, 1744);

fn board(file: &str) -> Option<(BoardScene, Camera)> {
    let root = std::env::var_os("KELVIN_REF")?;
    let source = std::fs::read_to_string(std::path::PathBuf::from(root).join("kicad").join("demos").join(file)).ok()?;
    let mut board = kelvin_engine::pcb::parse_board(&source).expect("the board parses");
    let connectivity = kelvin_engine::pcb::connectivity::build_connectivity(&mut board);
    let inputs = Inputs::from_connectivity(&board, &connectivity);
    let probe = BoardScene::build(&board, &inputs, ViewOptions::default(), 1e-5);
    let (lo, hi) = probe.bounds().expect("the board has bounds");
    let fit = Camera::fit(lo, hi, SCREEN, 48.0);
    Some((BoardScene::build(&board, &inputs, ViewOptions::default(), fit.pixels_per_nm), fit))
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(0.0)
}

#[test]
#[ignore]
fn the_channels_dropped_per_zoom_are_counted_and_the_frames_equal_those_that_keep_every_channel() {
    let (device, queue) = headless_device();
    for file in ["pic_programmer/pic_programmer.kicad_pcb", "jetson-agx-thor-baseboard/jetson-agx-thor-baseboard.kicad_pcb"] {
        let Some((mut board, fit)) = board(file) else {
            println!("channels: {file} absent");
            continue;
        };
        let mut shed = Side::new(&device, SCREEN, false);
        let mut kept = Side::new(&device, SCREEN, true);
        shed.renderer.upload(&device, &queue, &board.scene);
        kept.renderer.upload(&device, &queue, &board.scene);
        let zoomed = |z: f64, shift: f64| panned(Camera { center: fit.center, pixels_per_nm: fit.pixels_per_nm * z }, shift, shift / 2.0);
        for (name, camera) in [("fit", zoomed(1.0, 0.0)), ("1.5x", zoomed(1.5, 0.0)), ("2x", zoomed(2.0, 0.0)), ("4x", zoomed(4.0, 0.0)), ("8x", zoomed(8.0, 0.0)), ("32x", zoomed(32.0, 0.0)), ("4x aside", zoomed(4.0, 1200.0)), ("fit again", zoomed(1.0, 0.0))] {
            board.set_zoom(camera.pixels_per_nm);
            shed.renderer.sync(&device, &queue, &mut board.scene);
            kept.renderer.upload(&device, &queue, &board.scene);
            let (mut a, mut b) = (Vec::new(), Vec::new());
            for _ in 0..8 {
                shed.renderer.set_full_draw_ms(0.0);
                kept.renderer.set_full_draw_ms(0.0);
                a = shed.frame(&device, &queue, &board.scene, &camera);
                b = kept.frame(&device, &queue, &board.scene, &camera);
            }
            println!(
                "channels: {file} {name}: drawn {} of {}, coverage {:.1} of {:.1} MB, {} px differ",
                shed.renderer.visible,
                kept.renderer.visible,
                shed.bytes() as f64 / 1e6,
                kept.bytes() as f64 / 1e6,
                differing(&a, &b)
            );
        }
        for z in [4.0, 32.0] {
            let start = zoomed(z, 0.0);
            board.set_zoom(start.pixels_per_nm);
            shed.renderer.sync(&device, &queue, &mut board.scene);
            kept.renderer.upload(&device, &queue, &board.scene);
            for _ in 0..6 {
                shed.frame(&device, &queue, &board.scene, &start);
                kept.frame(&device, &queue, &board.scene, &start);
            }
            (shed.cpu, kept.cpu, shed.remade) = (Vec::new(), Vec::new(), 0);
            let (mut differ, mut most) = (0, 0.0f64);
            for step in 1..=120 {
                let camera = panned(start, f64::from(step * 29), f64::from(step * 11));
                let a = shed.frame(&device, &queue, &board.scene, &camera);
                let b = kept.frame(&device, &queue, &board.scene, &camera);
                differ += differing(&a, &b);
                most = most.max(shed.bytes() as f64 / 1e6);
            }
            let worst = |v: &[f64]| v.iter().copied().fold(0.0, f64::max);
            println!(
                "channels: {file} pan at {z}x, 120 frames: {differ} px differ, coverage up to {most:.1} MB, remade {} times, render_layers CPU median {:.2} / {:.2} ms, worst {:.2} / {:.2} ms (dropped / every)",
                shed.remade,
                median(shed.cpu.clone()),
                median(kept.cpu.clone()),
                worst(&shed.cpu),
                worst(&kept.cpu)
            );
        }
    }
}
