use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::ShapePolySet;

pub type Digest = u128;

pub const DEFAULT_BUDGET_BYTES: usize = 192 << 20;
pub const DEFAULT_MIN_VERTICES: i32 = 3000;
const ENTRY_OVERHEAD_BYTES: usize = 96;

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

pub struct Memo {
    store: Mutex<Store>,
    budget: usize,
    min_vertices: i32,
    seed: u64,
    hits: AtomicU64,
    misses: AtomicU64,
}

impl Memo {
    pub fn new(budget_bytes: usize, min_vertices: i32) -> Memo {
        let seed = std::hash::BuildHasher::hash_one(&std::collections::hash_map::RandomState::new(), budget_bytes as u64 ^ 0x5EED);
        Memo { store: Mutex::new(Store::default()), budget: budget_bytes, min_vertices, seed, hits: AtomicU64::new(0), misses: AtomicU64::new(0) }
    }

    pub fn hasher(&self, tag: u64) -> Hasher {
        Hasher::new(tag ^ self.seed.rotate_left(29)).seeded(self.seed)
    }

    fn with_store<R>(&self, f: impl FnOnce(&mut Store) -> R) -> R {
        f(&mut self.store.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
    }

    pub fn budget(&self) -> usize {
        self.budget
    }

    pub fn stats(&self) -> (u64, u64) {
        (self.hits.load(Ordering::Relaxed), self.misses.load(Ordering::Relaxed))
    }

    pub fn size(&self) -> (usize, usize) {
        self.with_store(|store| (store.map.len(), store.bytes))
    }

    pub fn clear(&self) {
        self.with_store(|store| *store = Store::default());
    }

    pub fn get<T: Any + Send + Sync>(&self, key: Digest) -> Option<Arc<T>> {
        let found = self.with_store(|store| store.map.get(&key).map(|entry| entry.value.clone())).and_then(|value| value.downcast::<T>().ok());
        if found.is_some() {
            self.hits.fetch_add(1, Ordering::Relaxed);
        } else {
            self.misses.fetch_add(1, Ordering::Relaxed);
        }
        found
    }

    pub fn put<T: Any + Send + Sync>(&self, key: Digest, value: T, heap_bytes: usize, cost: Duration) {
        self.put_arc(key, Arc::new(value), heap_bytes, cost);
    }

    pub fn put_arc<T: Any + Send + Sync>(&self, key: Digest, value: Arc<T>, heap_bytes: usize, cost: Duration) {
        let bytes = heap_bytes + ENTRY_OVERHEAD_BYTES + std::mem::size_of::<T>();
        if bytes > self.budget {
            return;
        }
        self.with_store(|store| {
            if store.map.contains_key(&key) {
                return;
            }
            store.bytes += bytes;
            store.map.insert(key, Entry { value, bytes, nanos: cost.as_nanos() as u64 });
            while store.bytes > self.budget {
                let cheapest = store
                    .map
                    .iter()
                    .min_by(|a, b| (a.1.nanos as u128 * b.1.bytes.max(1) as u128).cmp(&(b.1.nanos as u128 * a.1.bytes.max(1) as u128)).then_with(|| a.0.cmp(b.0)))
                    .map(|(key, _)| *key);
                let Some(cheapest) = cheapest else { break };
                if let Some(entry) = store.map.remove(&cheapest) {
                    store.bytes -= entry.bytes;
                }
            }
        });
    }

    pub fn worth_keeping(&self, vertices: i32) -> bool {
        vertices >= self.min_vertices
    }

    pub fn poly_key(&self, tag: u64, parts: &[&ShapePolySet], scalars: &[i64]) -> Option<Digest> {
        let vertices: i32 = parts.iter().map(|part| part.total_vertices()).sum();
        if !self.worth_keeping(vertices) {
            return None;
        }
        let mut hasher = self.hasher(tag);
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

    fn seeded(mut self, seed: u64) -> Hasher {
        self.word(seed);
        self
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
