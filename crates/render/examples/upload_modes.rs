use std::time::Instant;

use rayon::prelude::*;

const USAGE: &str = "usage: upload_modes <adapter name part> [buffers] [bytes per buffer]";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let name = args.first().expect(USAGE).to_lowercase();
    let buffers: usize = args.get(1).map_or(109, |n| n.parse().expect(USAGE));
    let size: usize = args.get(2).map_or(1_536_000, |n| n.parse().expect(USAGE));
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::DX12 | wgpu::Backends::VULKAN | wgpu::Backends::METAL, ..wgpu::InstanceDescriptor::new_without_display_handle() });
    let adapter = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all())).into_iter().find(|a| a.get_info().name.to_lowercase().contains(&name)).expect("an adapter matches the name");
    let info = adapter.get_info();
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_limits: wgpu::Limits::default().using_resolution(adapter.limits()), ..Default::default() })).expect("a device");
    let source: Vec<u8> = (0..size).map(|n| (n * 31) as u8).collect();
    let wait = || {
        queue.submit([]);
        device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).expect("the GPU is idle");
    };
    let usage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
    let mut results: Vec<(&str, Vec<f64>)> = vec![("write_buffer", vec![]), ("mapped, one thread", vec![]), ("write_buffer, rayon creates + writes", vec![])];
    for _ in 0..6 {
        for (mode, times) in results.iter_mut() {
            let started = Instant::now();
            let made: Vec<wgpu::Buffer> = match *mode {
                "write_buffer" => (0..buffers)
                    .map(|_| {
                        let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: size as u64, usage, mapped_at_creation: false });
                        queue.write_buffer(&buffer, 0, &source);
                        buffer
                    })
                    .collect(),
                "mapped, one thread" => (0..buffers)
                    .map(|_| {
                        let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: size as u64, usage, mapped_at_creation: true });
                        buffer.get_mapped_range_mut(..).expect("the buffer is mapped").copy_from_slice(&source);
                        buffer.unmap();
                        buffer
                    })
                    .collect(),
                _ => {
                    let made: Vec<wgpu::Buffer> = (0..buffers).into_par_iter().map(|_| device.create_buffer(&wgpu::BufferDescriptor { label: None, size: size as u64, usage, mapped_at_creation: false })).collect();
                    made.par_iter().for_each(|buffer| queue.write_buffer(buffer, 0, &source));
                    made
                }
            };
            wait();
            times.push(started.elapsed().as_secs_f64() * 1000.0);
            drop(made);
            wait();
        }
    }
    println!("adapter {} ({:?}, {:?}), {buffers} buffers of {size} bytes ({:.1} MB)", info.name, info.device_type, info.backend, (buffers * size) as f64 / 1e6);
    for (mode, mut times) in results {
        let first = times.remove(0);
        times.sort_by(f64::total_cmp);
        println!("  {mode}: first {first:.1} ms, best {:.1} ms, median {:.1} ms", times[0], times[times.len() / 2]);
    }
}
