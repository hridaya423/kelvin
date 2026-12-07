use std::sync::atomic::{AtomicUsize, Ordering};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use rayon::prelude::*;

use super::{Cache, CacheError, Key, Kind};
use crate::geom::shape_poly_set::{ShapePolySet, Tri, TriangulatedPolygon};
use crate::geom::V2;

pub struct FillInput<'a> {
    pub zone: usize,
    pub layer: i32,
    pub rings: Vec<(&'a [V2], bool)>,
}

pub fn key(fills: &[FillInput]) -> Key {
    let hashes: Vec<[u8; 32]> = fills
        .par_iter()
        .map(|fill| {
            let mut hasher = blake3::Hasher::new();
            hasher.update(&(fill.zone as u64).to_le_bytes());
            hasher.update(&fill.layer.to_le_bytes());
            hasher.update(&(fill.rings.len() as u64).to_le_bytes());
            let mut buffer = Vec::new();
            for &(ring, closed) in &fill.rings {
                buffer.clear();
                buffer.reserve(ring.len() * 8);
                for point in ring {
                    buffer.extend_from_slice(&point.x.to_le_bytes());
                    buffer.extend_from_slice(&point.y.to_le_bytes());
                }
                hasher.update(&(ring.len() as u64).to_le_bytes());
                hasher.update(&[u8::from(closed)]);
                hasher.update(&buffer);
            }
            *hasher.finalize().as_bytes()
        })
        .collect();
    let mut builder = Key::builder(Kind::ZoneTriangulation).number(hashes.len() as u64);
    for hash in &hashes {
        builder = builder.bytes(hash);
    }
    builder.finish()
}

fn encode_fill(polygons: &ShapePolySet) -> Vec<u8> {
    let count = polygons.triangulated_poly_count();
    let mut block = Vec::new();
    block.extend_from_slice(&count.to_le_bytes());
    for index in 0..count {
        let polygon = polygons.triangulated_polygon(index as i32);
        block.extend_from_slice(&polygon.get_source_outline_index().to_le_bytes());
        block.extend_from_slice(&(polygon.triangles().len() as u32).to_le_bytes());
        block.extend_from_slice(&(polygon.vertices().len() as u32).to_le_bytes());
        for tri in polygon.triangles() {
            block.extend_from_slice(&tri.a.to_le_bytes());
            block.extend_from_slice(&tri.b.to_le_bytes());
            block.extend_from_slice(&tri.c.to_le_bytes());
        }
        for vertex in polygon.vertices() {
            block.extend_from_slice(&vertex.x.to_le_bytes());
            block.extend_from_slice(&vertex.y.to_le_bytes());
        }
    }
    block
}

pub fn encode(fills: &[Option<Arc<ShapePolySet>>]) -> Vec<u8> {
    let blocks: Vec<Vec<u8>> = fills.iter().map(|fill| fill.as_ref().map_or_else(Vec::new, |polygons| encode_fill(polygons))).collect();
    let mut payload = Vec::with_capacity(8 + blocks.len() * 8 + blocks.iter().map(Vec::len).sum::<usize>());
    payload.extend_from_slice(&(blocks.len() as u32).to_le_bytes());
    payload.extend_from_slice(&0u32.to_le_bytes());
    for block in &blocks {
        payload.extend_from_slice(&(block.len() as u64).to_le_bytes());
    }
    for block in &blocks {
        payload.extend_from_slice(block);
    }
    payload
}

fn word(bytes: &[u8], at: usize) -> Option<[u8; 4]> {
    bytes.get(at..at.checked_add(4)?)?.try_into().ok()
}

fn decode_fill(block: &[u8], ring_count: usize) -> Result<Vec<TriangulatedPolygon>, CacheError> {
    let damaged = CacheError::Damaged("zone triangulation block");
    let polygon_count = u32::from_le_bytes(word(block, 0).ok_or(damaged)?) as usize;
    let mut at = 4usize;
    if polygon_count > block.len() / 12 {
        return Err(CacheError::Damaged("polygon count larger than the block"));
    }
    let mut polygons = Vec::with_capacity(polygon_count);
    for _ in 0..polygon_count {
        let source = i32::from_le_bytes(word(block, at).ok_or(CacheError::Damaged("polygon head"))?);
        let tri_count = u32::from_le_bytes(word(block, at + 4).ok_or(CacheError::Damaged("polygon head"))?) as usize;
        let vertex_count = u32::from_le_bytes(word(block, at + 8).ok_or(CacheError::Damaged("polygon head"))?) as usize;
        at += 12;
        let tri_bytes = tri_count.checked_mul(12).ok_or(CacheError::Damaged("triangle count"))?;
        let vertex_bytes = vertex_count.checked_mul(8).ok_or(CacheError::Damaged("vertex count"))?;
        let end = at.checked_add(tri_bytes).and_then(|end| end.checked_add(vertex_bytes)).ok_or(CacheError::Damaged("polygon size"))?;
        if end > block.len() {
            return Err(CacheError::Damaged("polygon larger than the block"));
        }
        if source < 0 || source as usize >= ring_count {
            return Err(CacheError::Damaged("source outline outside the fill"));
        }
        let number = |bytes: &[u8]| i32::from_le_bytes(bytes.try_into().expect("four bytes"));
        let triangles: Vec<Tri> = block[at..at + tri_bytes].chunks_exact(12).map(|tri| Tri { a: number(&tri[0..4]), b: number(&tri[4..8]), c: number(&tri[8..12]) }).collect();
        let vertices: Vec<V2> = block[at + tri_bytes..end].chunks_exact(8).map(|vertex| V2 { x: number(&vertex[0..4]), y: number(&vertex[4..8]) }).collect();
        if triangles.iter().any(|tri| [tri.a, tri.b, tri.c].iter().any(|&index| index < 0 || index as usize >= vertices.len())) {
            return Err(CacheError::Damaged("triangle outside its vertices"));
        }
        polygons.push(TriangulatedPolygon::from_parts(source, triangles, vertices));
        at = end;
    }
    if at != block.len() {
        return Err(CacheError::Damaged("bytes after the last polygon"));
    }
    Ok(polygons)
}

pub fn decode(payload: &[u8], ring_counts: &[usize]) -> Result<Vec<Option<Vec<TriangulatedPolygon>>>, CacheError> {
    let count = u32::from_le_bytes(word(payload, 0).ok_or(CacheError::Damaged("fill count"))?) as usize;
    if count != ring_counts.len() || word(payload, 4) != Some([0; 4]) {
        return Err(CacheError::Damaged("fill count of another board"));
    }
    let table_end = count.checked_mul(8).and_then(|bytes| bytes.checked_add(8)).filter(|&end| end <= payload.len()).ok_or(CacheError::Damaged("fill table"))?;
    let mut blocks = Vec::with_capacity(count);
    let mut at = table_end;
    for k in 0..count {
        let length = u64::from_le_bytes(payload[8 + k * 8..16 + k * 8].try_into().expect("eight bytes"));
        let end = usize::try_from(length).ok().and_then(|length| at.checked_add(length)).filter(|&end| end <= payload.len()).ok_or(CacheError::Damaged("fill block length"))?;
        blocks.push(&payload[at..end]);
        at = end;
    }
    if at != payload.len() {
        return Err(CacheError::Damaged("bytes after the last fill"));
    }
    blocks.par_iter().zip(ring_counts).map(|(block, &rings)| if block.is_empty() { Ok(None) } else { decode_fill(block, rings).map(Some) }).collect()
}

static HITS: AtomicUsize = AtomicUsize::new(0);
static MISSES: AtomicUsize = AtomicUsize::new(0);
static WRITES: AtomicUsize = AtomicUsize::new(0);

pub fn counters() -> (usize, usize, usize) {
    (HITS.load(Ordering::Relaxed), MISSES.load(Ordering::Relaxed), WRITES.load(Ordering::Relaxed))
}

pub fn load(cache: &Cache, key: &Key, ring_counts: &[usize]) -> Result<Vec<Option<Vec<TriangulatedPolygon>>>, CacheError> {
    let loaded = cache.get(Kind::ZoneTriangulation, key).and_then(|entry| {
        decode(entry.payload(), ring_counts).inspect_err(|_| {
            cache.remove(Kind::ZoneTriangulation, key);
        })
    });
    #[cfg(test)]
    LOADS.set(LOADS.get() + usize::from(loaded.is_ok()));
    match &loaded {
        Ok(_) => HITS.fetch_add(1, Ordering::Relaxed),
        Err(_) => MISSES.fetch_add(1, Ordering::Relaxed),
    };
    loaded
}

#[cfg(test)]
thread_local!(static LOADS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

#[cfg(test)]
pub fn loads_on_this_thread() -> usize {
    LOADS.get()
}

fn write(pending: Pending) {
    pending.cache.put(Kind::ZoneTriangulation, &pending.key, &encode(&pending.fills));
    WRITES.fetch_add(1, Ordering::Relaxed);
    pending.cache.sweep(super::BOUND_BYTES);
}

struct Pending {
    cache: Cache,
    key: Key,
    fills: Vec<Option<Arc<ShapePolySet>>>,
}

struct State {
    held: bool,
    running: bool,
    waiting: VecDeque<Pending>,
}

pub(super) struct Writer {
    state: Mutex<State>,
    idle: Condvar,
}

impl Writer {
    pub(super) const fn new() -> Writer {
        Writer { state: Mutex::new(State { held: false, running: false, waiting: VecDeque::new() }), idle: Condvar::new() }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn store(&'static self, cache: Cache, key: Key, fills: Vec<Option<Arc<ShapePolySet>>>) {
        let mut state = self.state();
        state.waiting.push_back(Pending { cache, key, fills });
        self.start(&mut state);
    }

    pub(super) fn hold(&self) {
        self.state().held = true;
    }

    pub(super) fn release(&'static self) {
        let mut state = self.state();
        state.held = false;
        self.start(&mut state);
    }

    pub(super) fn finish(&'static self) {
        self.release();
        let mut state = self.state();
        while state.running {
            state = self.idle.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
        let left = std::mem::take(&mut state.waiting);
        drop(state);
        left.into_iter().for_each(write);
    }

    #[cfg(test)]
    pub(super) fn waiting(&self) -> usize {
        self.state().waiting.len()
    }

    fn start(&'static self, state: &mut State) {
        if !state.held && !state.running && !state.waiting.is_empty() {
            state.running = std::thread::Builder::new().name("cache write".into()).spawn(|| self.drain()).is_ok();
        }
    }

    fn drain(&self) {
        loop {
            let mut state = self.state();
            let held = state.held;
            let Some(pending) = state.waiting.pop_front_if(|_| !held) else {
                state.running = false;
                self.idle.notify_all();
                return;
            };
            drop(state);
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| write(pending)));
        }
    }
}

static WRITER: Writer = Writer::new();

pub fn store(cache: Cache, key: Key, fills: Vec<Option<Arc<ShapePolySet>>>) {
    WRITER.store(cache, key, fills);
}

pub fn hold_writes() {
    WRITER.hold();
}

pub fn release_writes() {
    WRITER.release();
}

pub fn finish_writes() {
    WRITER.finish();
}
