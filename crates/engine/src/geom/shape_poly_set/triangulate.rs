// Port of KiCad 10.0.8 libs/kimath/src/geometry/shape_poly_set.cpp (cacheTriangulation, partitionPolyIntoRegularCellGrid).

use std::sync::atomic::{AtomicUsize, Ordering};

use rayon::prelude::*;

use super::{ShapePolySet, TriangulatedPolygon};
use crate::geom::polygon_triangulation::{PolygonTriangulation, TRIANGULATESIMPLIFICATIONLEVEL};
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::vector2d::V2;

const PARALLEL_PARTITION_POINTS: i32 = 4096;

fn partition_poly_into_regular_cell_grid(poly: &ShapePolySet, size: i32) -> ShapePolySet {
    let bb = poly.bbox(0);
    let w = bb.width() as f64;
    let h = bb.height() as f64;
    if w == 0.0 || h == 0.0 {
        return poly.clone();
    }
    let (n_cells_x, n_cells_y) = if w > h {
        let n_cells_x = (w / size as f64) as i32;
        (n_cells_x, ((h / w * n_cells_x as f64).floor() + 1.0) as i32)
    } else {
        let n_cells_y = (h / size as f64) as i32;
        (((w / h * n_cells_y as f64).floor() + 1.0) as i32, n_cells_y)
    };
    let mut mask_set_odd = ShapePolySet::new();
    let mut mask_set_even = ShapePolySet::new();
    let cell_x = |xx: i32| (bb.x() as f64 + w * xx as f64 / n_cells_x as f64) as i32;
    let cell_y = |yy: i32| (bb.y() as f64 + h * yy as f64 / n_cells_y as f64) as i32;
    for yy in 0..n_cells_y {
        for xx in 0..n_cells_x {
            let p = V2::new(cell_x(xx), cell_y(yy));
            let p2 = V2::new(cell_x(xx + 1), cell_y(yy + 1));
            let mut mask = ShapeLineChain::new();
            mask.append(V2::new(p.x, p.y), false);
            mask.append(V2::new(p2.x, p.y), false);
            mask.append(V2::new(p2.x, p2.y), false);
            mask.append(V2::new(p.x, p2.y), false);
            mask.set_closed(true);
            if (xx ^ yy) & 1 != 0 {
                mask_set_odd.add_outline(&mask);
            } else {
                mask_set_even.add_outline(&mask);
            }
        }
    }
    let cells = |masks: &ShapePolySet| {
        let mut part = poly.clone();
        part.boolean_intersection(masks);
        part.fracture(true);
        part
    };
    let (mut ps1, ps2) = if poly.full_point_count() >= PARALLEL_PARTITION_POINTS {
        std::thread::scope(|scope| {
            let odd = scope.spawn(|| cells(&mask_set_odd));
            let even = cells(&mask_set_even);
            (odd.join().expect("a partition thread finishes"), even)
        })
    } else {
        (cells(&mask_set_odd), cells(&mask_set_even))
    };
    for i in 0..ps2.outline_count() {
        ps1.add_outline(ps2.coutline(i));
    }
    if ps1.outline_count() > 0 { ps1 } else { poly.clone() }
}

fn triangulate(poly_set: &mut ShapePolySet, for_outline: i32, dest: &mut Vec<TriangulatedPolygon>) -> bool {
    let mut triangulation_valid = false;
    let mut pass = 0;
    while poly_set.outline_count() > 0 {
        if dest.last().is_some_and(|t| t.get_triangle_count() == 0) {
            dest.pop();
        }
        dest.push(TriangulatedPolygon::new(for_outline));
        let mut tess = PolygonTriangulation::new(dest.last_mut().unwrap());
        if !tess.tesselate_polygon(&poly_set.polys[0][0], None) {
            pass += 1;
            if pass == 1 {
                poly_set.simplify_outlines(TRIANGULATESIMPLIFICATIONLEVEL);
            } else {
                break;
            }
            triangulation_valid = false;
            continue;
        }
        poly_set.delete_polygon(0);
        triangulation_valid = true;
    }
    triangulation_valid
}

fn triangulate_partitions(partitions: &mut ShapePolySet, for_outline: i32, dest: &mut Vec<TriangulatedPolygon>) -> bool {
    let count = partitions.outline_count() as usize;
    if count < 2 || partitions.full_point_count() < PARALLEL_PARTITION_POINTS {
        return triangulate(partitions, for_outline, dest);
    }
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8).min(count);
    let polys = &partitions.polys;
    let worker = || {
        let mut done = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(poly) = polys.get(index) else { return done };
            let mut tri = TriangulatedPolygon::new(for_outline);
            let tesselated = PolygonTriangulation::new(&mut tri).tesselate_polygon(&poly[0], None);
            done.push((index, tesselated.then_some(tri)));
        }
    };
    let mut done: Vec<(usize, Option<TriangulatedPolygon>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads).map(|_| scope.spawn(worker)).collect();
        workers.into_iter().flat_map(|w| w.join().expect("a triangulation thread finishes")).collect()
    });
    done.sort_by_key(|(index, _)| *index);
    let Some(tris) = done.into_iter().map(|(_, tri)| tri).collect::<Option<Vec<_>>>() else {
        return triangulate(partitions, for_outline, dest);
    };
    for tri in tris {
        if dest.last().is_some_and(|t| t.get_triangle_count() == 0) {
            dest.pop();
        }
        dest.push(tri);
    }
    true
}

fn triangulate_each_outline(poly_set: &ShapePolySet, for_outline: i32) -> Option<Vec<TriangulatedPolygon>> {
    let tessellated: Vec<Option<TriangulatedPolygon>> = poly_set
        .polys
        .par_iter()
        .map(|polygon| {
            let mut result = TriangulatedPolygon::new(for_outline);
            PolygonTriangulation::new(&mut result).tesselate_polygon(&polygon[0], None).then_some(result)
        })
        .collect();
    let mut dest: Vec<TriangulatedPolygon> = Vec::with_capacity(tessellated.len());
    for result in tessellated {
        if dest.last().is_some_and(|t| t.get_triangle_count() == 0) {
            dest.pop();
        }
        dest.push(result?);
    }
    Some(dest)
}

impl ShapePolySet {
    pub fn cache_triangulation(&mut self, partition: bool, simplify: bool) {
        if self.triangulation_valid && self.hash_valid && self.hash == self.checksum() {
            return;
        }
        if self.failed_hash_valid && self.failed_hash == self.checksum() {
            return;
        }
        self.triangulation_valid = false;
        self.hash_valid = false;
        self.failed_hash_valid = false;
        let mut triangulated_polys = Vec::new();
        if partition {
            for ii in 0..self.outline_count() {
                let mut flattened = ShapePolySet::from_outline(self.coutline(ii));
                for jj in 0..self.hole_count(ii) {
                    flattened.add_hole(self.chole(ii, jj), -1);
                }
                flattened.clear_arcs();
                if flattened.has_holes() || flattened.is_self_intersecting() {
                    flattened.fracture(true);
                    flattened.split_self_touching_outlines();
                } else if simplify {
                    flattened.simplify();
                }
                let mut partitions = partition_poly_into_regular_cell_grid(&flattened, 10_000_000);
                if triangulate_partitions(&mut partitions, ii, &mut triangulated_polys) {
                    self.triangulation_valid = true;
                }
            }
        } else {
            let mut tmp_set = self.clone();
            tmp_set.clear_arcs();
            tmp_set.fracture(true);
            tmp_set.split_self_touching_outlines();
            match triangulate_each_outline(&tmp_set, -1) {
                Some(each) => {
                    self.triangulation_valid = !each.is_empty();
                    triangulated_polys = each;
                }
                None => {
                    if triangulate(&mut tmp_set, -1, &mut triangulated_polys) {
                        self.triangulation_valid = true;
                    }
                }
            }
        }
        self.triangulated_polys = triangulated_polys;
        if self.triangulation_valid {
            self.hash = self.checksum();
            self.hash_valid = true;
        } else {
            self.failed_hash = self.checksum();
            self.failed_hash_valid = true;
        }
    }
}
