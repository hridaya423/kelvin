// Port of KiCad 10.0.8 3d-viewer/3d_rendering/raytracing/accelerators/bvh_pbrt.cpp for the split method MIDDLE, the one
// that RENDER_3D_RAYTRACE_BASE::Reload uses (the other split methods and the ray packet traversal have no caller).
// std::partition and std::nth_element of the C++ do not fix the order of equal elements; the tree can differ from
// KiCad's in that order, the nearest hit does not.

use super::bbox_3d::BoundingBox3d;
use super::container_3d::Container3d;
use super::hit_info::HitInfo;
use super::object_3d::Object3d;
use super::ray::Ray;

const MAX_TODOS: usize = 64;

struct PrimitiveInfo {
    primitive_number: usize,
    bounds: BoundingBox3d,
    centroid: [f32; 3],
}

struct BuildNode {
    bounds: BoundingBox3d,
    children: Option<Box<[BuildNode; 2]>>,
    split_axis: usize,
    first_prim_offset: usize,
    n_primitives: usize,
}

struct LinearNode {
    bounds: BoundingBox3d,
    offset: usize,
    n_primitives: usize,
    axis: usize,
}

pub struct BvhPbrt {
    primitives: Vec<usize>,
    nodes: Vec<LinearNode>,
}

fn leaf(bounds: BoundingBox3d, first_prim_offset: usize, n_primitives: usize) -> BuildNode {
    BuildNode { bounds, children: None, split_axis: 0, first_prim_offset, n_primitives }
}

fn recursive_build(primitive_info: &mut [PrimitiveInfo], start: usize, end: usize, ordered_prims: &mut Vec<usize>) -> BuildNode {
    let mut bounds = BoundingBox3d::reset();
    for info in &primitive_info[start..end] {
        bounds.union(&info.bounds);
    }
    let n_primitives = end - start;
    let push_leaf = |primitive_info: &[PrimitiveInfo], ordered_prims: &mut Vec<usize>| {
        let first_prim_offset = ordered_prims.len();
        ordered_prims.extend(primitive_info[start..end].iter().map(|info| info.primitive_number));
        leaf(bounds, first_prim_offset, n_primitives)
    };
    if n_primitives == 1 {
        return push_leaf(primitive_info, ordered_prims);
    }
    let mut centroid_bounds = BoundingBox3d::reset();
    for info in &primitive_info[start..end] {
        centroid_bounds.union_point(info.centroid);
    }
    let dim = centroid_bounds.max_dimension();
    if (centroid_bounds.max[dim] - centroid_bounds.min[dim]).abs() < (f32::EPSILON + f32::EPSILON) {
        return push_leaf(primitive_info, ordered_prims);
    }
    let pmid = centroid_bounds.center_axis(dim);
    let slice = &mut primitive_info[start..end];
    let mut split = 0;
    for position in 0..slice.len() {
        if slice[position].centroid[dim] < pmid {
            slice.swap(split, position);
            split += 1;
        }
    }
    let mut mid = start + split;
    if mid == start || mid == end {
        mid = (start + end) / 2;
        primitive_info[start..end].select_nth_unstable_by(mid - start, |a, b| a.centroid[dim].partial_cmp(&b.centroid[dim]).unwrap_or(std::cmp::Ordering::Equal));
    }
    let left = recursive_build(primitive_info, start, mid, ordered_prims);
    let right = recursive_build(primitive_info, mid, end, ordered_prims);
    let mut node_bounds = left.bounds;
    node_bounds.union(&right.bounds);
    BuildNode { bounds: node_bounds, children: Some(Box::new([left, right])), split_axis: dim, first_prim_offset: 0, n_primitives: 0 }
}

fn flatten_bvh_tree(node: &BuildNode, nodes: &mut Vec<LinearNode>) -> usize {
    let my_offset = nodes.len();
    nodes.push(LinearNode { bounds: node.bounds, offset: 0, n_primitives: 0, axis: 0 });
    match &node.children {
        None => {
            nodes[my_offset].offset = node.first_prim_offset;
            nodes[my_offset].n_primitives = node.n_primitives;
        }
        Some(children) => {
            nodes[my_offset].axis = node.split_axis;
            flatten_bvh_tree(&children[0], nodes);
            let second = flatten_bvh_tree(&children[1], nodes);
            nodes[my_offset].offset = second;
        }
    }
    my_offset
}

impl BvhPbrt {
    pub fn new(container: &Container3d) -> BvhPbrt {
        if container.objects.is_empty() {
            return BvhPbrt { primitives: Vec::new(), nodes: Vec::new() };
        }
        let mut primitive_info: Vec<PrimitiveInfo> = container
            .objects
            .iter()
            .enumerate()
            .map(|(index, object)| PrimitiveInfo {
                primitive_number: index,
                bounds: object.bbox,
                centroid: std::array::from_fn(|axis| 0.5 * object.bbox.min[axis] + 0.5 * object.bbox.max[axis]),
            })
            .collect();
        let mut ordered_prims = Vec::with_capacity(primitive_info.len());
        let count = primitive_info.len();
        let root = recursive_build(&mut primitive_info, 0, count, &mut ordered_prims);
        let mut nodes = Vec::new();
        flatten_bvh_tree(&root, &mut nodes);
        BvhPbrt { primitives: ordered_prims, nodes }
    }

    pub fn intersect(&self, objects: &[Object3d], ray: &Ray, hit_info: &mut HitInfo) -> bool {
        self.traverse(objects, ray, hit_info, 0, true)
    }

    pub fn intersect_from_node(&self, objects: &[Object3d], ray: &Ray, hit_info: &mut HitInfo, acc_node_info: u32) -> bool {
        self.traverse(objects, ray, hit_info, acc_node_info as usize, false)
    }

    fn traverse(&self, objects: &[Object3d], ray: &Ray, hit_info: &mut HitInfo, start_node: usize, record_node: bool) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let mut hit = false;
        let mut todo = [0usize; MAX_TODOS];
        let mut todo_offset = 0;
        let mut node_num = start_node;
        loop {
            let node = &self.nodes[node_num];
            let hit_box = node.bounds.intersect(ray);
            if hit_box.is_some_and(|distance| distance < hit_info.t_hit) {
                if node.n_primitives > 0 {
                    for i in 0..node.n_primitives {
                        let index = self.primitives[node.offset + i];
                        if objects[index].intersect(index, ray, hit_info) {
                            if record_node {
                                hit_info.acc_node_info = node_num as u32;
                            }
                            hit = true;
                        }
                    }
                } else {
                    if ray.dir_is_neg[node.axis] {
                        todo[todo_offset] = node_num + 1;
                        node_num = node.offset;
                    } else {
                        todo[todo_offset] = node.offset;
                        node_num += 1;
                    }
                    todo_offset += 1;
                    continue;
                }
            }
            if todo_offset == 0 {
                break;
            }
            todo_offset -= 1;
            node_num = todo[todo_offset];
        }
        hit
    }

    pub fn intersect_p(&self, objects: &[Object3d], ray: &Ray, max_distance: f32) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let mut todo = [0usize; MAX_TODOS];
        let mut todo_offset = 0;
        let mut node_num = 0;
        loop {
            let node = &self.nodes[node_num];
            let hit_box = node.bounds.intersect(ray);
            if hit_box.is_some_and(|distance| distance < max_distance) {
                if node.n_primitives > 0 {
                    for i in 0..node.n_primitives {
                        let object = &objects[self.primitives[node.offset + i]];
                        if object.material.cast_shadows && object.intersect_p(ray, max_distance) {
                            return true;
                        }
                    }
                } else {
                    if ray.dir_is_neg[node.axis] {
                        todo[todo_offset] = node_num + 1;
                        node_num = node.offset;
                    } else {
                        todo[todo_offset] = node.offset;
                        node_num += 1;
                    }
                    todo_offset += 1;
                    continue;
                }
            }
            if todo_offset == 0 {
                break;
            }
            todo_offset -= 1;
            node_num = todo[todo_offset];
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model3d::raytracing::shapes_3d::triangle::Triangle;

    fn scene() -> Container3d {
        let mut container = Container3d::new();
        let mut seed = 12345u32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / 16_777_216.0
        };
        for _ in 0..200 {
            let base = [next() * 20.0, next() * 20.0, next() * 20.0];
            let corner = |scale: f32, next: &mut dyn FnMut() -> f32| [base[0] + next() * scale, base[1] + next() * scale, base[2] + next() * scale];
            let (a, b, c) = (corner(2.0, &mut next), corner(2.0, &mut next), corner(2.0, &mut next));
            container.add(Triangle::object(a, b, c));
        }
        container
    }

    #[test]
    fn the_bvh_finds_the_same_nearest_hit_as_the_list_for_many_rays() {
        let container = scene();
        let bvh = BvhPbrt::new(&container);
        let mut hits = 0;
        for ix in 0..12 {
            for iy in 0..12 {
                let origin = [ix as f32 * 1.7 + 0.3, iy as f32 * 1.7 + 0.2, -5.0];
                let ray = Ray::init(origin, [0.05, 0.02, 1.0]);
                let mut list_hit = HitInfo { t_hit: f32::MAX, ..HitInfo::default() };
                let list_found = container.intersect(&ray, &mut list_hit);
                let mut bvh_hit = HitInfo { t_hit: f32::MAX, ..HitInfo::default() };
                let bvh_found = bvh.intersect(&container.objects, &ray, &mut bvh_hit);
                assert_eq!(list_found, bvh_found);
                if list_found {
                    hits += 1;
                    assert_eq!(list_hit.t_hit, bvh_hit.t_hit);
                    assert_eq!(list_hit.hit_object, bvh_hit.hit_object);
                }
                assert_eq!(container.intersect_p(&ray, 12.0), bvh.intersect_p(&container.objects, &ray, 12.0));
            }
        }
        assert!(hits > 10);
    }

    #[test]
    fn an_empty_container_gives_an_empty_tree_that_hits_nothing() {
        let container = Container3d::new();
        let bvh = BvhPbrt::new(&container);
        let ray = Ray::init([0.0; 3], [0.0, 0.0, 1.0]);
        assert!(!bvh.intersect(&container.objects, &ray, &mut HitInfo::default()));
    }
}
