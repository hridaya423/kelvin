// Port of KiCad 10.0.8 libs/kimath/include/geometry/shape_index.h.

use super::box2::Box2I;
use super::rtree::RTree;
use super::shape::ShapeRef;

pub struct ShapeIndex<T: Copy + PartialEq> {
    tree: RTree<T, i32>,
}

impl<T: Copy + PartialEq> Default for ShapeIndex<T> {
    fn default() -> ShapeIndex<T> {
        ShapeIndex { tree: RTree::new() }
    }
}

fn corners(bbox: &Box2I) -> ([i32; 2], [i32; 2]) {
    ([bbox.x(), bbox.y()], [bbox.right(), bbox.bottom()])
}

impl<T: Copy + PartialEq> ShapeIndex<T> {
    pub fn add(&mut self, shape: T, bbox: &Box2I) {
        let (min, max) = corners(bbox);
        self.tree.insert(min, max, shape);
    }

    pub fn remove(&mut self, shape: T, bbox: &Box2I) {
        let (min, max) = corners(bbox);
        self.tree.remove(min, max, shape);
    }

    pub fn remove_all(&mut self) {
        self.tree.remove_all();
    }

    pub fn query(&self, shape: &ShapeRef<'_>, min_distance: i32, visitor: impl FnMut(T) -> bool) -> i32 {
        let mut bbox = shape.bbox(0);
        bbox.inflate_by(min_distance);
        let (min, max) = corners(&bbox);
        self.tree.search(min, max, visitor)
    }
}
