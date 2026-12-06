use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

use kelvin_render::{PassStamps, Renderer, stamp_span};

const QUERIES: u32 = 1024;
const BYTES: u64 = QUERIES as u64 * 8;
const SLACK: Duration = Duration::from_secs(5);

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

impl Reading {
    pub(crate) fn of(&self, scene: u64) -> Option<(f32, f32)> {
        self.canvases.iter().find(|m| m.scene == scene).and_then(|m| Some((m.gpu_ms?, m.share)))
    }
}

struct Decoder {
    period_ns: f32,
    keeps_floor: bool,
    floor: Option<(u64, Instant)>,
}

impl Decoder {
    fn read(&mut self, ticks: &[u64], canvases: impl Iterator<Item = (u64, f32, Range<u32>)>, ui: Option<u32>, now: Instant) -> Reading {
        let ticks_of = |time: Duration| (time.as_nanos() as f64 / f64::from(self.period_ns)) as u64;
        let longest = ticks_of(SLACK);
        let (after, until) = match self.floor {
            Some((at, read)) => (at, at.saturating_add(ticks_of(now.saturating_duration_since(read) + SLACK))),
            None => (0, u64::MAX),
        };
        let mut latest = None;
        let mut ms = |range: Range<u32>| {
            let (start, end) = stamp_span(ticks.get(range.start as usize..range.end as usize)?, after, until, longest)?;
            latest = latest.max(Some(end));
            Some((end - start) as f32 * self.period_ns / 1e6)
        };
        let canvases = canvases.map(|(scene, share, range)| Measured { scene, share, gpu_ms: ms(range) }).collect();
        let ui = ui.and_then(|at| ms(at..at + 2));
        if let Some(latest) = latest.filter(|_| self.keeps_floor) {
            self.floor = Some((latest, now));
        }
        Reading { canvases, ui }
    }
}

pub(crate) struct Timer {
    stamps: Arc<PassStamps>,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    state: Arc<AtomicU8>,
    decoder: Decoder,
    inside_encoders: bool,
    recording: bool,
    canvases: Vec<(u64, f32, Range<u32>)>,
    ui: Option<u32>,
}

impl Timer {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Timer> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let buffer = |label, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: BYTES, usage, mapped_at_creation: false });
        let inside_encoders = device.features().contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);
        Some(Timer {
            stamps: Arc::new(PassStamps::new(device, QUERIES)),
            resolve: buffer("canvas stamps resolve", wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            read: buffer("canvas stamps read", wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
            state: Arc::new(AtomicU8::new(IDLE)),
            decoder: Decoder { period_ns: queue.get_timestamp_period(), keeps_floor: !inside_encoders, floor: None },
            inside_encoders,
            recording: false,
            canvases: Vec::new(),
            ui: None,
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
                    reading = Some(self.decoder.read(bytemuck::cast_slice(&data), self.canvases.drain(..), self.ui, Instant::now()));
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

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::Decoder;

    fn decoder() -> Decoder {
        Decoder { period_ns: 1_000.0, keeps_floor: true, floor: None }
    }

    #[test]
    fn two_canvases_of_one_frame_each_get_their_own_time_and_share() {
        let ticks = [1_000, 3_000, 4_000, 5_000, 5_500, 9_000];
        let reading = decoder().read(&ticks, [(7, 0.5, 0..2), (9, 1.0, 2..6)].into_iter(), None, Instant::now());
        assert_eq!(reading.of(7), Some((2.0, 0.5)));
        assert_eq!(reading.of(9), Some((5.0, 1.0)));
        assert_eq!(reading.of(8), None);
        assert_eq!(reading.ui, None);
    }

    #[test]
    fn a_very_large_timestamp_is_dropped_and_the_readings_after_it_still_count() {
        let mut decoder = decoder();
        let start = Instant::now();
        let mut read = |ticks: [u64; 2], seconds: u64| decoder.read(&ticks, [(7, 1.0, 0..2)].into_iter(), None, start + Duration::from_secs(seconds)).of(7).map(|m| m.0);
        let huge = 1 << 62;
        assert_eq!(read([1_000, huge], 0), None, "a huge end on the first reading");
        assert_eq!(read([2_000, 3_000], 0), Some(1.0));
        assert_eq!(read([huge, huge + 1_000], 1), None, "a huge pair far ahead of the last reading");
        assert_eq!(read([4_000, huge], 1), None, "a huge end after a floor is set");
        assert_eq!(read([5_000, 7_000], 1), Some(2.0));
        assert_eq!(read([6_000, 6_500], 1), None, "a stale pair from before the last reading");
        assert_eq!(read([90_000_000, 90_001_000], 91), Some(1.0), "a reading after an idle minute and a half");
    }
}
