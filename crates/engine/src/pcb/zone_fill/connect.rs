// Port of KiCad 10.0.8 pcbnew/zone_filler.cpp: RESULTS, VERTEX_CONNECTOR and ZONE_FILLER::connect_nearby_polys.

use std::collections::{BTreeMap, BTreeSet};

use crate::geom::box2::Box2I;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::vertex_set::VertexSet;
use crate::geom::V2;

/// `ADVANCED_CFG::m_TriangulateSimplificationLevel`.
const TRIANGULATE_SIMPLIFICATION_LEVEL: i32 = 50;

/// `RESULTS`: outline 1, outline 2, vertex 1, vertex 2, in the order of `RESULTS::operator<`.
type Connection = (i32, i32, i32, i32);

/// `VERTEX_CONNECTOR`: every outline in one vertex list, each vertex tagged with its outline.
struct VertexConnector {
    set: VertexSet,
    results: BTreeSet<Connection>,
    outline_distances: Vec<Vec<f64>>,
    dist: i32,
}

impl VertexConnector {
    fn new(bbox: Box2I, polys: &ShapePolySet, dist: i32) -> VertexConnector {
        let mut set = VertexSet::new(TRIANGULATE_SIMPLIFICATION_LEVEL);
        set.bbox = bbox;
        let mut outline_distances = Vec::new();
        let mut tail = None;
        for i in 0..polys.outline_count() {
            let outline = polys.coutline(i);
            let mut distances = Vec::with_capacity(outline.point_count() as usize + 1);
            distances.push(0.0);
            for j in 0..outline.point_count() {
                let last = *distances.last().expect("the distances start with zero");
                distances.push(last + (outline.cpoint(j + 1) - outline.cpoint(j)).euclidean_norm() as f64);
            }
            outline_distances.push(distances);
            tail = set.create_list_after(outline, tail, i as usize);
        }
        if let Some(tail) = tail {
            set.update_list(tail);
        }
        VertexConnector { set, results: BTreeSet::new(), outline_distances, dist }
    }

    /// `VERTEX_CONNECTOR::getPoint`: the nearest convex vertex closer than the distance that is not a near neighbour
    /// along its own contour.
    fn get_point(&self, pt: usize) -> Option<usize> {
        let set = &self.set;
        let a = set.v(pt);
        let dist = self.dist as f64;
        let max_z = set.z_order(a.x + dist, a.y + dist);
        let min_z = set.z_order(a.x - dist, a.y - dist);
        let limit2 = self.dist as i64 * self.dist as i64;
        let mut min_dist = i64::MAX;
        let mut retval = None;
        let mut check_pt = |p: usize| {
            let v = set.v(p);
            if v.user_data == a.user_data {
                let distances = &self.outline_distances[v.user_data];
                let direct_distance = (distances[v.i as usize] - distances[a.i as usize]).abs();
                let contour_distance = direct_distance.min(distances.last().expect("an outline has distances") - direct_distance);
                if contour_distance < dist {
                    return;
                }
            }
            let (dx, dy) = (v.x - a.x, v.y - a.y);
            let dist2 = (dx * dx + dy * dy) as i64;
            if dist2 > 0 && dist2 < limit2 && dist2 < min_dist && set.is_ear_matching(p, true) {
                min_dist = dist2;
                retval = Some(p);
            }
        };
        let mut p = a.next_z;
        while let Some(q) = p {
            if set.v(q).z > max_z {
                break;
            }
            check_pt(q);
            p = set.v(q).next_z;
        }
        p = a.prev_z;
        while let Some(q) = p {
            if set.v(q).z < min_z {
                break;
            }
            check_pt(q);
            p = set.v(q).prev_z;
        }
        retval
    }

    /// `VERTEX_CONNECTOR::FindResults`.
    fn find_results(&mut self) {
        if self.set.vertices.is_empty() {
            return;
        }
        let front = 0;
        let mut visited = vec![false; self.set.vertices.len()];
        let mut p = self.set.next(front);
        while p != front {
            if !self.set.is_ear(p) {
                p = self.set.next(p);
                continue;
            }
            if !visited[p] {
                if let Some(q) = self.get_point(p) {
                    visited[p] = true;
                    let (vp, vq) = (self.set.v(p), self.set.v(q));
                    let connection = (vp.user_data as i32, vq.user_data as i32, vp.i, vq.i);
                    if !visited[q] && self.results.insert(connection) {
                        for r in [p, q] {
                            let prev = self.set.prev(r);
                            let next = self.set.next(r);
                            visited[prev] = true;
                            visited[self.set.prev(prev)] = true;
                            visited[next] = true;
                            visited[self.set.next(next)] = true;
                        }
                        visited[q] = true;
                    }
                }
            }
            p = self.set.next(p);
        }
    }
}

/// `ZONE_FILLER::connect_nearby_polys`: outlines that come closer than `distance` get a zero-width link, so that
/// the re-inflation joins them.
pub(super) fn connect_nearby_polys(polys: &mut ShapePolySet, distance: i32) {
    if polys.outline_count() < 1 {
        return;
    }
    let mut connector = VertexConnector::new(polys.bbox_from_caches(), polys, distance);
    connector.find_results();
    let mut insertion_points: BTreeMap<i32, Vec<(i32, V2)>> = BTreeMap::new();
    for &(outline1, outline2, vertex1, vertex2) in &connector.results {
        let pt1 = polys.coutline(outline1).cpoint(vertex1);
        let pt2 = polys.coutline(outline2).cpoint(vertex2);
        let points = insertion_points.entry(outline1).or_default();
        points.push((vertex1, pt1));
        points.push((vertex1, pt2));
    }
    for (outline, mut vertices) in insertion_points {
        vertices.sort_by(|a, b| b.0.cmp(&a.0));
        let line = polys.outline_mut(outline);
        for (vertex, pt) in vertices {
            line.insert((vertex + 1) as usize, pt);
        }
    }
}
