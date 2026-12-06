use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub use crate::geom::memo::{Digest, Memo};
use crate::geom::memo::{DEFAULT_BUDGET_BYTES, DEFAULT_MIN_VERTICES};
use crate::geom::shape_poly_set::ShapePolySet;

static ENABLED: AtomicBool = AtomicBool::new(false);
static MIN_VERTICES: AtomicI32 = AtomicI32::new(DEFAULT_MIN_VERTICES);
static OWNER: Mutex<Option<(PathBuf, Arc<Memo>)>> = Mutex::new(None);

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn set_min_vertices(vertices: i32) {
    MIN_VERTICES.store(vertices, Ordering::Relaxed);
}

pub fn for_board(path: &Path) -> Option<Arc<Memo>> {
    if !enabled() {
        return None;
    }
    let mut owner = OWNER.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    match owner.as_ref() {
        Some((owned, memo)) if owned == path => Some(memo.clone()),
        _ => {
            let memo = Arc::new(Memo::new(DEFAULT_BUDGET_BYTES, MIN_VERTICES.load(Ordering::Relaxed)));
            *owner = Some((path.to_path_buf(), memo.clone()));
            Some(memo)
        }
    }
}

pub fn release(path: &Path) {
    let mut owner = OWNER.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if owner.as_ref().is_some_and(|(owned, _)| owned == path) {
        *owner = None;
    }
}

#[derive(Debug)]
pub struct Owner(PathBuf);

impl Owner {
    pub fn new(board: PathBuf) -> Owner {
        Owner(board)
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        release(&self.0);
    }
}

pub fn release_all() {
    *OWNER.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
}

pub fn owned_stats(path: &Path) -> Option<((u64, u64), (usize, usize))> {
    let owner = OWNER.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    owner.as_ref().filter(|(owned, _)| owned == path).map(|(_, memo)| (memo.stats(), memo.size()))
}

pub struct JobResult {
    pub fill: ShapePolySet,
    pub pre_knockout_fill: Option<ShapePolySet>,
    pub same_net_apron: Option<ShapePolySet>,
}

pub struct RefillResult {
    pub fill: ShapePolySet,
}

fn heap(poly: &Option<ShapePolySet>) -> usize {
    poly.as_ref().map_or(0, ShapePolySet::heap_bytes)
}

pub fn get_poly(memo: Option<&Memo>, key: Digest) -> Option<Arc<ShapePolySet>> {
    memo?.get::<ShapePolySet>(key)
}

pub fn put_poly(memo: Option<&Memo>, key: Digest, poly: &ShapePolySet, cost: Duration) {
    if let Some(memo) = memo {
        let stored = poly.clone_drop_triangulation();
        let bytes = stored.heap_bytes();
        memo.put(key, stored, bytes, cost);
    }
}

pub fn get_job(memo: Option<&Memo>, key: Digest) -> Option<Arc<JobResult>> {
    memo?.get::<JobResult>(key)
}

pub fn put_job(memo: Option<&Memo>, key: Digest, result: &JobResult, cost: Duration) {
    let Some(memo) = memo else { return };
    let stored = JobResult {
        fill: result.fill.clone_drop_triangulation(),
        pre_knockout_fill: result.pre_knockout_fill.as_ref().map(ShapePolySet::clone_drop_triangulation),
        same_net_apron: result.same_net_apron.as_ref().map(ShapePolySet::clone_drop_triangulation),
    };
    let bytes = stored.fill.heap_bytes() + heap(&stored.pre_knockout_fill) + heap(&stored.same_net_apron);
    memo.put(key, stored, bytes, cost);
}

pub fn get_refill(memo: Option<&Memo>, key: Digest) -> Option<Arc<RefillResult>> {
    memo?.get::<RefillResult>(key)
}

pub fn put_refill(memo: Option<&Memo>, key: Digest, fill: &ShapePolySet, cost: Duration) {
    if let Some(memo) = memo {
        let stored = fill.clone_drop_triangulation();
        let bytes = stored.heap_bytes();
        memo.put(key, RefillResult { fill: stored }, bytes, cost);
    }
}

pub fn simplify(memo: Option<&Memo>, poly: &mut ShapePolySet) {
    let Some(key) = memo.and_then(|memo| memo.poly_key(1, &[poly], &[])) else {
        poly.simplify();
        return;
    };
    if let Some(done) = get_poly(memo, key) {
        *poly = done.clone_drop_triangulation();
        return;
    }
    let started = Instant::now();
    poly.simplify();
    put_poly(memo, key, poly, started.elapsed());
}

pub fn inflate_round(memo: Option<&Memo>, source: &ShapePolySet, amount: i32, max_error: i32) -> ShapePolySet {
    let key = memo.and_then(|memo| memo.poly_key(4, &[source], &[amount as i64, max_error as i64]));
    if let Some(done) = key.and_then(|key| get_poly(memo, key)) {
        return done.clone_drop_triangulation();
    }
    let started = Instant::now();
    let mut inflated = source.clone();
    inflated.inflate(amount, crate::geom::corner_strategy::CornerStrategy::RoundAllCorners, max_error, false);
    if let Some(key) = key {
        put_poly(memo, key, &inflated, started.elapsed());
    }
    inflated
}

pub fn inflate_with_linked_holes(memo: Option<&Memo>, poly: &mut ShapePolySet, amount: i32, max_error: i32) {
    let key = memo.and_then(|memo| memo.poly_key(6, &[poly], &[amount as i64, max_error as i64]));
    if let Some(done) = key.and_then(|key| get_poly(memo, key)) {
        *poly = done.clone_drop_triangulation();
        return;
    }
    let started = Instant::now();
    poly.inflate_with_linked_holes(amount, crate::geom::corner_strategy::CornerStrategy::RoundAllCorners, max_error);
    if let Some(key) = key {
        put_poly(memo, key, poly, started.elapsed());
    }
}
