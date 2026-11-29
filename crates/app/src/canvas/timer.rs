use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

pub(crate) const STAMPS: u32 = 3;

const IDLE: u8 = 0;
const WRITTEN: u8 = 1;
const COPIED: u8 = 2;
const MAPPING: u8 = 3;
const MAPPED: u8 = 4;

pub(crate) struct Timer {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    state: Arc<AtomicU8>,
    period_ns: f32,
    recording: bool,
}

impl Timer {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Timer> {
        let needed = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        if !device.features().contains(needed) {
            return None;
        }
        let bytes = u64::from(STAMPS) * 8;
        let buffer = |label, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: bytes, usage, mapped_at_creation: false });
        Some(Timer {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor { label: Some("canvas stamps"), ty: wgpu::QueryType::Timestamp, count: STAMPS }),
            resolve: buffer("canvas stamps resolve", wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            read: buffer("canvas stamps read", wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
            state: Arc::new(AtomicU8::new(IDLE)),
            period_ns: queue.get_timestamp_period(),
            recording: false,
        })
    }

    pub(crate) fn begin(&mut self, encoder: &mut wgpu::CommandEncoder) -> Option<[f32; STAMPS as usize - 1]> {
        let mut reading = None;
        match self.state.load(Ordering::Acquire) {
            WRITTEN => {
                encoder.resolve_query_set(&self.queries, 0..STAMPS, &self.resolve, 0);
                encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.read, 0, u64::from(STAMPS) * 8);
                self.state.store(COPIED, Ordering::Release);
            }
            COPIED => {
                self.state.store(MAPPING, Ordering::Release);
                let state = self.state.clone();
                self.read.slice(..).map_async(wgpu::MapMode::Read, move |r| state.store(if r.is_ok() { MAPPED } else { IDLE }, Ordering::Release));
            }
            MAPPED => {
                if let Ok(data) = self.read.slice(..).get_mapped_range() {
                    let t: &[u64] = bytemuck::cast_slice(&data);
                    if t.windows(2).all(|w| w[1] >= w[0]) {
                        let ms = |a: u64, b: u64| (b - a) as f32 * self.period_ns / 1e6;
                        reading = Some([ms(t[0], t[1]), ms(t[1], t[2])]);
                    }
                }
                self.read.unmap();
                self.state.store(IDLE, Ordering::Release);
            }
            _ => {}
        }
        self.recording = self.state.load(Ordering::Acquire) == IDLE;
        reading
    }

    pub(crate) fn recording(&self) -> bool {
        self.recording
    }

    pub(crate) fn stamp(&self, encoder: &mut wgpu::CommandEncoder, index: u32) {
        if self.recording {
            encoder.write_timestamp(&self.queries, index);
        }
    }

    pub(crate) fn end(&mut self) {
        if self.recording {
            self.state.store(WRITTEN, Ordering::Release);
        }
    }
}
