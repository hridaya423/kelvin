// Port of KiCad 10.0.8 libs/kimath/src/geometry/shape_poly_set.cpp (operations that need Clipper2).
// The Clipper2 port lives in geom/clipper on another stream; these bodies wait for it.

use super::ShapePolySet;

const NEEDS_CLIPPER: &str = "SHAPE_POLY_SET operation needs the Clipper2 port in geom/clipper";

impl ShapePolySet {
    pub fn simplify(&mut self) {
        todo!("{NEEDS_CLIPPER}: Simplify")
    }

    pub fn boolean_intersection(&mut self, _b: &ShapePolySet) {
        todo!("{NEEDS_CLIPPER}: BooleanIntersection")
    }

    pub fn cache_triangulation(&mut self, _partition: bool, _simplify: bool) {
        todo!("{NEEDS_CLIPPER}: CacheTriangulation")
    }
}
