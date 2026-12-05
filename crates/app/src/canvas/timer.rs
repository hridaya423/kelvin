use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use kelvin_render::{PassStamps, Renderer, stamp_span};

const QUERIES: u32 = 1024;
const BYTES: u64 = QUERIES as u64 * 8;

const IDLE: u8 = 0;
const WRITTEN: u8 = 1;
const COPIED: u8 = 2;
const MAPPING: u8 = 3;
const MAPPED: u8 = 4;

pub(crate) struct Reading {
    pub(crate) canvases: Vec<Measured>,
    pub(crate) ui: Option<f32>,
}

pub(crate) struct Measured {
    pub(crate) scene: u64,
    pub(crate) share: f32,
    pub(crate) gpu_ms: Option<f32>,
}

pub(crate) struct Timer {
    stamps: Arc<PassStamps>,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    state: Arc<AtomicU8>,
    period_ns: f32,
    inside_encoders: bool,
    recording: bool,
    canvases: Vec<(u64, f32, Range<u32>)>,
    ui: Option<u32>,
    floor: u64,
}

impl Timer {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Timer> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let buffer = |label, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: BYTES, usage, mapped_at_creation: false });
        Some(Timer {
            stamps: Arc::new(PassStamps::new(device, QUERIES)),
            resolve: buffer("canvas stamps resolve", wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            read: buffer("canvas stamps read", wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
            state: Arc::new(AtomicU8::new(IDLE)),
            period_ns: queue.get_timestamp_period(),
            inside_encoders: device.features().contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS),
            recording: false,
            canvases: Vec::new(),
            ui: None,
            floor: 0,
        })
    }

    pub(crate) fn begin(&mut self, encoder: &mut wgpu::CommandEncoder) -> Option<Reading> {
        let mut reading = None;
        match self.state.load(Ordering::Acquire) {
            WRITTEN => {
                let used = self.stamps.used().min(QUERIES);
                encoder.resolve_query_set(self.stamps.queries(), 0..used, &self.resolve, 0);
                encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.read, 0, u64::from(used) * 8);
                self.state.store(COPIED, Ordering::Release);
            }
            COPIED => {
                self.state.store(MAPPING, Ordering::Release);
                let state = self.state.clone();
                self.read.slice(..).map_async(wgpu::MapMode::Read, move |r| state.store(if r.is_ok() { MAPPED } else { IDLE }, Ordering::Release));
            }
            MAPPED => {
                if let Ok(data) = self.read.slice(..).get_mapped_range() {
                    let ticks: &[u64] = bytemuck::cast_slice(&data);
                    let mut latest = self.floor;
                    let mut ms = |range: Range<u32>| {
                        let (start, end) = stamp_span(ticks.get(range.start as usize..range.end as usize)?, self.floor)?;
                        latest = latest.max(end);
                        Some((end - start) as f32 * self.period_ns / 1e6)
                    };
                    let canvases = self.canvases.drain(..).map(|(scene, share, range)| Measured { scene, share, gpu_ms: ms(range) }).collect();
                    let ui = self.ui.and_then(|at| ms(at..at + 2));
                    reading = Some(Reading { canvases, ui });
                    if !self.inside_encoders {
                        self.floor = latest;
                    }
                }
                self.read.unmap();
                self.state.store(IDLE, Ordering::Release);
            }
            _ => {}
        }
        self.recording = self.state.load(Ordering::Acquire) == IDLE;
        if self.recording {
            self.stamps.restart();
            self.canvases.clear();
            self.ui = None;
        }
        reading
    }

    pub(crate) fn canvas(&mut self, encoder: &mut wgpu::CommandEncoder, renderer: &mut Renderer, draw: impl FnOnce(&mut Renderer, &mut wgpu::CommandEncoder)) {
        if !self.recording {
            draw(renderer, encoder);
            return;
        }
        let range = if self.inside_encoders {
            let at = self.stamps.pair();
            if let Some(at) = at {
                encoder.write_timestamp(self.stamps.queries(), at);
            }
            draw(renderer, encoder);
            if let Some(at) = at {
                encoder.write_timestamp(self.stamps.queries(), at + 1);
            }
            at.map_or(0..0, |at| at..at + 2)
        } else {
            let from = self.stamps.used();
            renderer.stamp_passes(Some(self.stamps.clone()));
            draw(renderer, encoder);
            renderer.stamp_passes(None);
            from..self.stamps.used()
        };
        self.canvases.push((renderer.scene_id(), renderer.share(), range));
    }

    pub(crate) fn ui_starts(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if self.recording && self.inside_encoders {
            self.ui = self.stamps.pair();
            if let Some(at) = self.ui {
                encoder.write_timestamp(self.stamps.queries(), at);
            }
        }
    }

    pub(crate) fn ui_ends(&self, encoder: &mut wgpu::CommandEncoder) {
        if let (true, Some(at)) = (self.recording, self.ui) {
            encoder.write_timestamp(self.stamps.queries(), at + 1);
        }
    }

    pub(crate) fn end(&mut self) {
        if self.recording && self.stamps.used() > 0 {
            self.state.store(WRITTEN, Ordering::Release);
        }
    }
}
