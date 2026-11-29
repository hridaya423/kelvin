// Port of KiCad 10.0.8 libs/kimath/src/geometry/shape_poly_set.cpp (outline splitting before Simplify and triangulation).

use std::cell::OnceCell;

use super::ShapePolySet;
use crate::geom::rtree::RTree;
use crate::geom::seg::Seg;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::stl_sort;
use crate::geom::util::rescale;
use crate::geom::vector2d::V2;

fn ring(outline: &ShapeLineChain, start: usize, size: usize) -> ShapeLineChain {
    let count = outline.point_count() as usize;
    let mut chain = ShapeLineChain::new();
    chain.reserve_points(size);
    for i in 0..size {
        chain.append(outline.cpoint(((start + i) % count) as i32), false);
    }
    chain.set_closed(true);
    chain
}

struct RingAreas<'a> {
    outline: &'a ShapeLineChain,
    count: usize,
    prefix: Vec<f64>,
}

impl RingAreas<'_> {
    fn ring_term(&mut self, from: usize, to: usize) -> f64 {
        let count = self.count;
        if self.prefix.is_empty() {
            self.prefix = vec![0.0; count + 1];
            for ii in 0..count {
                let a = self.outline.cpoint(ii as i32);
                let b = self.outline.cpoint(((ii + 1) % count) as i32);
                self.prefix[ii + 1] = self.prefix[ii] + (a.x as f64 + b.x as f64) * (a.y as f64 - b.y as f64);
            }
        }
        let term = if from <= to {
            self.prefix[to] - self.prefix[from]
        } else {
            self.prefix[count] - self.prefix[from] + self.prefix[to]
        };
        let last = self.outline.cpoint(to as i32);
        let first = self.outline.cpoint(from as i32);
        term + (last.x as f64 + first.x as f64) * (last.y as f64 - first.y as f64)
    }

    fn ring_size(&self, from: usize, to: usize) -> usize {
        if from <= to { to - from + 1 } else { self.count - from + to + 1 }
    }

    fn splittable(&mut self, vert_idx: usize, seg_idx: usize) -> bool {
        let start = (seg_idx + 1) % self.count;
        if self.ring_size(start, vert_idx) < 3 || self.ring_size(vert_idx, seg_idx) < 3 {
            return false;
        }
        let sign = self.ring_term(0, self.count - 1) > 0.0;
        let term1 = self.ring_term(start, vert_idx);
        let term2 = self.ring_term(vert_idx, seg_idx);
        term1 != 0.0 && term2 != 0.0 && (term1 > 0.0) == sign && (term2 > 0.0) == sign
    }

    fn is_pinch(&mut self, vert_idx: usize, seg_idx: usize) -> bool {
        let pt = self.outline.cpoint(vert_idx as i32);
        let a = self.outline.cpoint(seg_idx as i32);
        let b = self.outline.cpoint(((seg_idx + 1) % self.count) as i32);
        pt != a && pt != b && Seg::new(a, b).squared_distance(pt) == 0 && self.splittable(vert_idx, seg_idx)
    }
}

fn overlapping_pairs(boxes: &[[i32; 4]], mut visit: impl FnMut(usize, usize) -> bool) -> bool {
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_unstable_by_key(|&i| boxes[i][1]);
    for (at, &i) in order.iter().enumerate() {
        let [min_x, _, max_x, max_y] = boxes[i];
        for &j in &order[at + 1..] {
            let other = boxes[j];
            if other[1] > max_y {
                break;
            }
            if other[2] < min_x || other[0] > max_x {
                continue;
            }
            if visit(i, j) {
                return true;
            }
        }
    }
    false
}

fn segment_box(a: crate::geom::V2, b: crate::geom::V2) -> [i32; 4] {
    [a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y)]
}

const RTREE_THRESHOLD: usize = 32;

fn find_pinch(outline: &ShapeLineChain) -> Option<(usize, usize)> {
    let count = outline.point_count() as usize;
    let mut areas = RingAreas { outline, count, prefix: Vec::new() };
    if count < RTREE_THRESHOLD {
        for vert_idx in 0..count {
            let prev_seg = (vert_idx + count - 1) % count;
            for seg_idx in 0..count {
                if seg_idx == prev_seg || seg_idx == vert_idx {
                    continue;
                }
                if areas.is_pinch(vert_idx, seg_idx) {
                    return Some((seg_idx, vert_idx));
                }
            }
        }
        return None;
    }
    let mut boxes: Vec<[i32; 4]> = (0..count).map(|i| segment_box(outline.cpoint(i as i32), outline.cpoint(((i + 1) % count) as i32))).collect();
    boxes.extend((0..count).map(|i| {
        let pt = outline.cpoint(i as i32);
        [pt.x, pt.y, pt.x, pt.y]
    }));
    let any_pinch = overlapping_pairs(&boxes, |i, j| {
        let (seg_idx, vert_idx) = match (i < count, j < count) {
            (true, false) => (i, j - count),
            (false, true) => (j, i - count),
            _ => return false,
        };
        seg_idx != (vert_idx + count - 1) % count && seg_idx != vert_idx && areas.is_pinch(vert_idx, seg_idx)
    });
    if !any_pinch {
        return None;
    }
    let mut rtree: RTree<usize, i32> = RTree::new();
    for i in 0..count {
        let a = outline.cpoint(i as i32);
        let b = outline.cpoint(((i + 1) % count) as i32);
        rtree.insert([a.x.min(b.x), a.y.min(b.y)], [a.x.max(b.x), a.y.max(b.y)], i);
    }
    for vert_idx in 0..count {
        let pt = outline.cpoint(vert_idx as i32);
        let prev_seg = (vert_idx + count - 1) % count;
        let mut found = None;
        rtree.search([pt.x, pt.y], [pt.x, pt.y], |seg_idx| {
            if seg_idx == prev_seg || seg_idx == vert_idx {
                return true;
            }
            if areas.is_pinch(vert_idx, seg_idx) {
                found = Some((seg_idx, vert_idx));
                return false;
            }
            true
        });
        if found.is_some() {
            return found;
        }
    }
    None
}

struct OutlineIndex {
    edges: Vec<(V2, V2, u32)>,
    tree: RTree<usize, i32>,
}

impl OutlineIndex {
    fn new(polys: &[super::Polygon]) -> OutlineIndex {
        let mut index = OutlineIndex { edges: Vec::new(), tree: RTree::new() };
        for (outline_idx, poly) in polys.iter().enumerate() {
            let outline = &poly[0];
            let count = outline.point_count();
            if !outline.is_closed() || count < 3 {
                continue;
            }
            for j in 0..count {
                let p1 = outline.cpoint(j);
                let p2 = outline.cpoint(if j + 1 == count { 0 } else { j + 1 });
                index.tree.insert([p1.x.min(p2.x), p1.y.min(p2.y)], [p1.x.max(p2.x), p1.y.max(p2.y)], index.edges.len());
                index.edges.push((p1, p2, outline_idx as u32));
            }
        }
        index
    }

    fn any_outline_contains(&self, pt: V2) -> bool {
        let mut toggled: Vec<u32> = Vec::new();
        self.tree.search([pt.x, pt.y], [i32::MAX, pt.y], |idx| {
            let (p1, p2, outline_idx) = self.edges[idx];
            if (p1.y >= pt.y) == (p2.y >= pt.y) {
                return true;
            }
            let diff = p2 - p1;
            let d = rescale(diff.x, pt.y.wrapping_sub(p1.y), diff.y);
            if pt.x.wrapping_sub(p1.x) < d {
                toggled.push(outline_idx);
            }
            true
        });
        toggled.sort_unstable();
        toggled.chunk_by(|a, b| a == b).any(|run| run.len() % 2 == 1)
    }
}

impl ShapePolySet {
    fn is_exterior_waist(&self, index: &OnceCell<OutlineIndex>, seg_a: &Seg, seg_b: &Seg) -> bool {
        let da = seg_a.b - seg_a.a;
        let axis = if da.x.wrapping_abs() >= da.y.wrapping_abs() { 0 } else { 1 };
        let mut pts = [seg_a.a, seg_a.b, seg_b.a, seg_b.b];
        stl_sort::sort_by(&mut pts, |p, q| {
            if axis == 0 { p.x < q.x || (p.x == q.x && p.y < q.y) } else { p.y < q.y || (p.y == q.y && p.x < q.x) }
        });
        let s = pts[1];
        let e = pts[2];
        let midpoint = (s + e) / 2.0;
        let seg_dir = e - s;
        if seg_dir.euclidean_norm() > 25 {
            let perp = seg_dir.perpendicular().resize(10);
            let index = index.get_or_init(|| OutlineIndex::new(&self.polys));
            let side1 = index.any_outline_contains(midpoint + perp);
            let side2 = index.any_outline_contains(midpoint - perp);
            if !side1 && !side2 {
                return true;
            }
        }
        false
    }

    fn find_exterior_waist(&self, index: &OnceCell<OutlineIndex>, outline: &ShapeLineChain) -> Option<(usize, usize)> {
        let count = outline.point_count() as usize;
        let seg_at = |i: usize| (outline.cpoint(i as i32), outline.cpoint(((i + 1) % count) as i32));
        let is_waist = |i: usize, j: usize| {
            if j == i || j == (i + 1) % count || j == (i + count - 1) % count {
                return false;
            }
            let ((a, b), (oa, ob)) = (seg_at(i), seg_at(j));
            if (oa == a && ob == b) || (oa == b && ob == a) {
                return false;
            }
            let (seg, other) = (Seg::new(a, b), Seg::new(oa, ob));
            seg.approx_collinear(&other, 10) && self.is_exterior_waist(index, &seg, &other)
        };
        let boxes: Vec<[i32; 4]> = (0..count).map(|i| segment_box(seg_at(i).0, seg_at(i).1)).collect();
        if !overlapping_pairs(&boxes, |i, j| is_waist(i, j) || is_waist(j, i)) {
            return None;
        }
        let mut rtree: RTree<usize, i64> = RTree::new();
        for i in 0..count {
            let (a, b) = seg_at(i);
            rtree.insert([a.x.min(b.x) as i64, a.y.min(b.y) as i64], [a.x.max(b.x) as i64, a.y.max(b.y) as i64], i);
        }
        for i in 0..count {
            let (a, b) = seg_at(i);
            let mut found = None;
            rtree.search([a.x.min(b.x) as i64, a.y.min(b.y) as i64], [a.x.max(b.x) as i64, a.y.max(b.y) as i64], |j| {
                if is_waist(i, j) {
                    found = Some((i, j));
                    return false;
                }
                true
            });
            if found.is_some() {
                return found;
            }
        }
        None
    }

    pub(super) fn split_collinear_outlines(&mut self) {
        let mut index = OnceCell::new();
        let mut poly_idx = 0;
        while poly_idx < self.polys.len() {
            loop {
                let outline = &self.polys[poly_idx][0];
                let Some((seg_a, seg_b)) = self.find_exterior_waist(&index, outline) else {
                    break;
                };
                let count = outline.point_count() as usize;
                let a0 = seg_a;
                let a1 = (seg_a + 1) % count;
                let b0 = seg_b;
                let b1 = (seg_b + 1) % count;
                let size1 = if a1 <= b0 { b0 - a1 + 1 } else { count - a1 + b0 + 1 };
                let size2 = if b1 <= a0 { a0 - b1 + 1 } else { count - b1 + a0 + 1 };
                let lc1 = ring(outline, a1, size1);
                let lc2 = ring(outline, b1, size2);
                index = OnceCell::new();
                self.polys[poly_idx][0] = lc1;
                self.polys.push(vec![lc2]);
            }
            poly_idx += 1;
        }
    }

    pub(super) fn split_self_touching_outlines(&mut self) {
        let mut poly_idx = 0;
        while poly_idx < self.polys.len() {
            loop {
                let outline = &self.polys[poly_idx][0];
                let count = outline.point_count() as usize;
                if count < 4 {
                    break;
                }
                let Some((insert_seg_idx, insert_vert_idx)) = find_pinch(outline) else {
                    break;
                };
                let areas = RingAreas { outline, count, prefix: Vec::new() };
                let split_start1 = (insert_seg_idx + 1) % count;
                let size1 = areas.ring_size(split_start1, insert_vert_idx);
                let size2 = areas.ring_size(insert_vert_idx, insert_seg_idx);
                let poly1 = ring(outline, split_start1, size1);
                let poly2 = ring(outline, insert_vert_idx, size2);
                self.polys[poly_idx][0] = poly1;
                self.polys.push(vec![poly2]);
            }
            poly_idx += 1;
        }
    }
}
