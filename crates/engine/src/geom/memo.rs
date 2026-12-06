use std::any::Any;
use std::collections::HashMap;
use std::time::Duration;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::ShapePolySet;

pub type Digest = u128;

const BUDGET_BYTES: usize = 192 << 20;
const MIN_VERTICES: i32 = 3000;

static MIN_KEPT: AtomicI32 = AtomicI32::new(MIN_VERTICES);

static ENABLED: AtomicBool = AtomicBool::new(false);
static HITS: AtomicU64 = AtomicU64::new(0);
static MISSES: AtomicU64 = AtomicU64::new(0);

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
    if !on {
        clear();
    }
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn stats() -> (u64, u64) {
    (HITS.load(Ordering::Relaxed), MISSES.load(Ordering::Relaxed))
}

struct Entry {
    value: Arc<dyn Any + Send + Sync>,
    bytes: usize,
    nanos: u64,
}

#[derive(Default)]
struct Store {
    map: HashMap<Digest, Entry>,
    bytes: usize,
}

pub fn size() -> (usize, usize) {
    with_store(|store| (store.map.len(), store.bytes))
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

fn with_store<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    let mut guard = STORE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    f(guard.get_or_insert_with(Store::default))
}

pub fn clear() {
    *STORE.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
}

pub fn get<T: Any + Send + Sync>(key: Digest) -> Option<Arc<T>> {
    let found = with_store(|store| store.map.get(&key).map(|entry| entry.value.clone())).and_then(|value| value.downcast::<T>().ok());
    if found.is_some() {
        HITS.fetch_add(1, Ordering::Relaxed);
    } else {
        MISSES.fetch_add(1, Ordering::Relaxed);
    }
    found
}

pub fn put<T: Any + Send + Sync>(key: Digest, value: T, bytes: usize, cost: Duration) {
    put_arc(key, Arc::new(value), bytes, cost);
}

pub fn put_arc<T: Any + Send + Sync>(key: Digest, value: Arc<T>, bytes: usize, cost: Duration) {
    with_store(|store| {
        if store.map.contains_key(&key) {
            return;
        }
        store.bytes += bytes;
        store.map.insert(key, Entry { value, bytes, nanos: cost.as_nanos() as u64 });
        while store.bytes > BUDGET_BYTES {
            let cheapest = store.map.iter().min_by(|a, b| (a.1.nanos as u128 * b.1.bytes.max(1) as u128).cmp(&(b.1.nanos as u128 * a.1.bytes.max(1) as u128)).then_with(|| a.0.cmp(b.0))).map(|(key, _)| *key);
            let Some(cheapest) = cheapest else { break };
            if let Some(entry) = store.map.remove(&cheapest) {
                store.bytes -= entry.bytes;
            }
        }
    });
}

pub struct Hasher {
    a: u64,
    b: u64,
}

fn mix(value: u64, constant: u64) -> u64 {
    let product = value as u128 * constant as u128;
    (product as u64) ^ ((product >> 64) as u64)
}

impl Hasher {
    pub fn new(tag: u64) -> Hasher {
        Hasher { a: mix(tag ^ 0x9E37_79B9_7F4A_7C15, 0xA076_1D64_78BD_642F), b: mix(tag ^ 0x5851_F42D_4C95_7F2D, 0xE703_7ED1_A0B4_28DB) }
    }

    pub fn word(&mut self, word: u64) -> &mut Hasher {
        self.a = mix(self.a ^ word, 0xA076_1D64_78BD_642F) ^ self.b.rotate_left(17);
        self.b = mix(self.b ^ word.rotate_left(32), 0xE703_7ED1_A0B4_28DB).wrapping_add(self.a);
        self
    }

    pub fn int(&mut self, value: i64) -> &mut Hasher {
        self.word(value as u64)
    }

    pub fn flag(&mut self, value: bool) -> &mut Hasher {
        self.word(value as u64)
    }

    pub fn poly(&mut self, poly: &ShapePolySet) -> bool {
        self.word(poly.outline_count() as u64);
        for polygon in poly.cpolygons() {
            self.word(polygon.len() as u64);
            for chain in polygon {
                if !self.chain(chain) {
                    return false;
                }
            }
        }
        true
    }

    pub fn chain(&mut self, chain: &ShapeLineChain) -> bool {
        if chain.arc_count() > 0 {
            return false;
        }
        let points = chain.cpoints();
        self.word(points.len() as u64).flag(chain.is_closed()).int(chain.width() as i64);
        for point in points {
            self.word((point.x as u32 as u64) | ((point.y as u32 as u64) << 32));
        }
        true
    }

    pub fn finish(&self) -> Digest {
        let a = mix(self.a ^ 0x1234_5678_9ABC_DEF1, 0xA076_1D64_78BD_642F);
        let b = mix(self.b ^ self.a, 0xE703_7ED1_A0B4_28DB);
        (a as u128) | ((b as u128) << 64)
    }
}

pub fn worth_keeping(vertices: i32) -> bool {
    enabled() && vertices >= MIN_KEPT.load(Ordering::Relaxed)
}

#[cfg(test)]
pub fn set_min_vertices(vertices: i32) {
    MIN_KEPT.store(vertices, Ordering::Relaxed);
}

pub fn poly_key(tag: u64, parts: &[&ShapePolySet], scalars: &[i64]) -> Option<Digest> {
    let vertices: i32 = parts.iter().map(|part| part.total_vertices()).sum();
    if !worth_keeping(vertices) {
        return None;
    }
    let mut hasher = Hasher::new(tag);
    for &scalar in scalars {
        hasher.int(scalar);
    }
    for part in parts {
        if !hasher.poly(part) {
            return None;
        }
    }
    Some(hasher.finish())
}
