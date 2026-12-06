use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::geom::memo;
pub use crate::geom::memo::{enabled, poly_key, set_enabled, stats, worth_keeping, Digest, Hasher};
use crate::geom::shape_poly_set::ShapePolySet;

const BYTES_PER_VERTEX: usize = 12;

pub struct JobResult {
    pub fill: ShapePolySet,
    pub pre_knockout_fill: Option<ShapePolySet>,
    pub same_net_apron: Option<ShapePolySet>,
}

pub struct RefillResult {
    pub fill: ShapePolySet,
}

pub fn get_poly(key: Digest) -> Option<Arc<ShapePolySet>> {
    memo::get::<ShapePolySet>(key)
}

pub fn put_poly(key: Digest, poly: &ShapePolySet, cost: Duration) {
    memo::put(key, poly.clone_drop_triangulation(), poly.total_vertices() as usize * BYTES_PER_VERTEX, cost);
}

pub fn get_job(key: Digest) -> Option<Arc<JobResult>> {
    memo::get::<JobResult>(key)
}

pub fn put_job(key: Digest, result: &JobResult, cost: Duration) {
    let vertices = |poly: &Option<ShapePolySet>| poly.as_ref().map_or(0, |poly| poly.total_vertices() as usize);
    let bytes = (result.fill.total_vertices() as usize + vertices(&result.pre_knockout_fill) + vertices(&result.same_net_apron)) * BYTES_PER_VERTEX;
    let stored = JobResult {
        fill: result.fill.clone_drop_triangulation(),
        pre_knockout_fill: result.pre_knockout_fill.as_ref().map(ShapePolySet::clone_drop_triangulation),
        same_net_apron: result.same_net_apron.as_ref().map(ShapePolySet::clone_drop_triangulation),
    };
    memo::put(key, stored, bytes, cost);
}

pub fn get_refill(key: Digest) -> Option<Arc<RefillResult>> {
    memo::get::<RefillResult>(key)
}

pub fn put_refill(key: Digest, fill: &ShapePolySet, cost: Duration) {
    memo::put(key, RefillResult { fill: fill.clone_drop_triangulation() }, fill.total_vertices() as usize * BYTES_PER_VERTEX, cost);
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
    let started = Instant::now();
    poly.simplify();
    put_poly(key, poly, started.elapsed());
}

pub fn inflate_round(source: &ShapePolySet, amount: i32, max_error: i32) -> ShapePolySet {
    let key = poly_key(4, &[source], &[amount as i64, max_error as i64]);
    if let Some(done) = key.and_then(get_poly) {
        return done.clone_drop_triangulation();
    }
    let started = Instant::now();
    let mut inflated = source.clone();
    inflated.inflate(amount, crate::geom::corner_strategy::CornerStrategy::RoundAllCorners, max_error, false);
    if let Some(key) = key {
        put_poly(key, &inflated, started.elapsed());
    }
    inflated
}

pub fn inflate_with_linked_holes(poly: &mut ShapePolySet, amount: i32, max_error: i32) {
    let key = poly_key(6, &[poly], &[amount as i64, max_error as i64]);
    if let Some(done) = key.and_then(get_poly) {
        *poly = done.clone_drop_triangulation();
        return;
    }
    let started = Instant::now();
    poly.inflate_with_linked_holes(amount, crate::geom::corner_strategy::CornerStrategy::RoundAllCorners, max_error);
    if let Some(key) = key {
        put_poly(key, poly, started.elapsed());
    }
}
