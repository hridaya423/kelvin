use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::ShapePolySet;

pub type Digest = u128;

const BUDGET_BYTES: usize = 160 << 20;
const MIN_VERTICES: i32 = 3000;
const BYTES_PER_VERTEX: usize = 12;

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

pub struct JobResult {
    pub fill: ShapePolySet,
    pub pre_knockout_fill: Option<ShapePolySet>,
    pub same_net_apron: Option<ShapePolySet>,
}

pub struct RefillResult {
    pub fill: ShapePolySet,
}

enum Value {
    Poly(Arc<ShapePolySet>),
    Job(Arc<JobResult>),
    Refill(Arc<RefillResult>),
}

#[derive(Default)]
struct Store {
    map: HashMap<Digest, (Value, usize)>,
    order: VecDeque<Digest>,
    bytes: usize,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

fn with_store<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    let mut guard = STORE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    f(guard.get_or_insert_with(Store::default))
}

pub fn clear() {
    *STORE.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
}

fn insert(key: Digest, value: Value, bytes: usize) {
    with_store(|store| {
        if store.map.contains_key(&key) {
            return;
        }
        store.bytes += bytes;
        store.map.insert(key, (value, bytes));
        store.order.push_back(key);
        while store.bytes > BUDGET_BYTES {
            let Some(oldest) = store.order.pop_front() else { break };
            if let Some((_, size)) = store.map.remove(&oldest) {
                store.bytes -= size;
            }
        }
    });
}

fn lookup<R>(key: Digest, f: impl FnOnce(&Value) -> Option<R>) -> Option<R> {
    let found = with_store(|store| store.map.get(&key).and_then(|(value, _)| f(value)));
    if found.is_some() {
        HITS.fetch_add(1, Ordering::Relaxed);
    } else {
        MISSES.fetch_add(1, Ordering::Relaxed);
    }
    found
}

pub fn get_poly(key: Digest) -> Option<Arc<ShapePolySet>> {
    lookup(key, |value| match value {
        Value::Poly(poly) => Some(poly.clone()),
        _ => None,
    })
}

pub fn put_poly(key: Digest, poly: &ShapePolySet) {
    let bytes = poly.total_vertices() as usize * BYTES_PER_VERTEX;
    insert(key, Value::Poly(Arc::new(poly.clone_drop_triangulation())), bytes);
}

pub fn get_job(key: Digest) -> Option<Arc<JobResult>> {
    lookup(key, |value| match value {
        Value::Job(job) => Some(job.clone()),
        _ => None,
    })
}

pub fn put_job(key: Digest, result: &JobResult) {
    let vertices = |poly: &Option<ShapePolySet>| poly.as_ref().map_or(0, |poly| poly.total_vertices() as usize);
    let bytes = (result.fill.total_vertices() as usize + vertices(&result.pre_knockout_fill) + vertices(&result.same_net_apron)) * BYTES_PER_VERTEX;
    let stored = JobResult {
        fill: result.fill.clone_drop_triangulation(),
        pre_knockout_fill: result.pre_knockout_fill.as_ref().map(ShapePolySet::clone_drop_triangulation),
        same_net_apron: result.same_net_apron.as_ref().map(ShapePolySet::clone_drop_triangulation),
    };
    insert(key, Value::Job(Arc::new(stored)), bytes);
}

pub fn get_refill(key: Digest) -> Option<Arc<RefillResult>> {
    lookup(key, |value| match value {
        Value::Refill(refill) => Some(refill.clone()),
        _ => None,
    })
}

pub fn put_refill(key: Digest, fill: &ShapePolySet) {
    let bytes = fill.total_vertices() as usize * BYTES_PER_VERTEX;
    insert(key, Value::Refill(Arc::new(RefillResult { fill: fill.clone_drop_triangulation() })), bytes);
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
    enabled() && vertices >= MIN_VERTICES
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

pub fn simplify(poly: &mut ShapePolySet) {
    let Some(key) = poly_key(1, &[poly], &[]) else {
        poly.simplify();
        return;
    };
    if let Some(done) = get_poly(key) {
        *poly = done.clone_drop_triangulation();
        return;
    }
    poly.simplify();
    put_poly(key, poly);
}

pub fn inflate_round(source: &ShapePolySet, amount: i32, max_error: i32) -> ShapePolySet {
    let key = poly_key(4, &[source], &[amount as i64, max_error as i64]);
    if let Some(done) = key.and_then(get_poly) {
        return done.clone_drop_triangulation();
    }
    let mut inflated = source.clone();
    inflated.inflate(amount, crate::geom::corner_strategy::CornerStrategy::RoundAllCorners, max_error, false);
    if let Some(key) = key {
        put_poly(key, &inflated);
    }
    inflated
}

pub fn inflate_with_linked_holes(poly: &mut ShapePolySet, amount: i32, max_error: i32) {
    let key = poly_key(6, &[poly], &[amount as i64, max_error as i64]);
    if let Some(done) = key.and_then(get_poly) {
        *poly = done.clone_drop_triangulation();
        return;
    }
    poly.inflate_with_linked_holes(amount, crate::geom::corner_strategy::CornerStrategy::RoundAllCorners, max_error);
    if let Some(key) = key {
        put_poly(key, poly);
    }
}
