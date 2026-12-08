use std::fmt::Write as _;
use std::sync::OnceLock;

pub use kelvin_engine::kprobe::{Counting, first_full_frame, start};

static DEVICE: OnceLock<wgpu::Device> = OnceLock::new();

pub fn frame(device: &wgpu::Device) {
    if DEVICE.set(device.clone()).is_ok() {
        kelvin_engine::kprobe::gpu_report(gpu_text);
    }
}

fn gpu_text(out: &mut String) {
    let Some(device) = DEVICE.get() else { return };
    let Some(report) = device.generate_allocator_report() else {
        let _ = writeln!(out, "G\tno allocator report");
        return;
    };
    let _ = writeln!(out, "G\tallocated\t{}\treserved\t{}", report.total_allocated_bytes, report.total_reserved_bytes);
    for allocation in &report.allocations {
        let _ = writeln!(out, "A\t{}\t{}", allocation.name, allocation.size);
    }
    for block in &report.blocks {
        let _ = writeln!(out, "B\t{}\t{}", block.size, block.allocations.len());
    }
}
