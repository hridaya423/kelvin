// Port of KiCad 10.0.8 libs/kimath/include/geometry/shape_poly_set.h (TRIANGULATED_POLYGON).

use crate::geom::box2::Box2I;
use crate::geom::seg::Seg;
use crate::geom::shape_line_chain_base::LineChainBase;
use crate::geom::vector2d::{V2, V2D};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tri {
    pub a: i32,
    pub b: i32,
    pub c: i32,
}

#[derive(Clone, Debug, Default)]
pub struct TriangulatedPolygon {
    source_outline: i32,
    triangles: Vec<Tri>,
    vertices: Vec<V2>,
}

#[derive(Clone, Copy, Debug)]
pub struct TriRef<'a> {
    pub tri: Tri,
    pub parent: &'a TriangulatedPolygon,
}

impl TriangulatedPolygon {
    pub fn heap_bytes(&self) -> usize {
        self.triangles.capacity() * std::mem::size_of::<Tri>() + self.vertices.capacity() * std::mem::size_of::<V2>()
    }

    pub fn shrink_to_fit(&mut self) {
        self.triangles.shrink_to_fit();
        self.vertices.shrink_to_fit();
    }

    pub fn new(source_outline: i32) -> TriangulatedPolygon {
        TriangulatedPolygon { source_outline, triangles: Vec::new(), vertices: Vec::new() }
    }

    pub fn from_parts(source_outline: i32, triangles: Vec<Tri>, vertices: Vec<V2>) -> TriangulatedPolygon {
        TriangulatedPolygon { source_outline, triangles, vertices }
    }

    pub fn clear(&mut self) {
        self.vertices.clear();
        self.triangles.clear();
    }

    pub fn get_triangle(&self, index: usize) -> (V2, V2, V2) {
        let tri = self.triangles[index];
        (self.vertices[tri.a as usize], self.vertices[tri.b as usize], self.vertices[tri.c as usize])
    }

    pub fn add_triangle(&mut self, a: i32, b: i32, c: i32) {
        self.triangles.push(Tri { a, b, c });
    }

    pub fn add_vertex(&mut self, p: V2) {
        self.vertices.push(p);
    }

    pub fn get_triangle_count(&self) -> usize {
        self.triangles.len()
    }

    pub fn get_source_outline_index(&self) -> i32 {
        self.source_outline
    }

    pub fn set_source_outline_index(&mut self, index: i32) {
        self.source_outline = index;
    }

    pub fn triangles(&self) -> &[Tri] {
        &self.triangles
    }

    pub fn set_triangles(&mut self, triangles: &[Tri]) {
        self.triangles = triangles.to_vec();
    }

    pub fn vertices(&self) -> &[V2] {
        &self.vertices
    }

    pub fn set_vertices(&mut self, vertices: &[V2]) {
        self.vertices = vertices.to_vec();
    }

    pub fn get_vertex_count(&self) -> usize {
        self.vertices.len()
    }

    pub fn move_by(&mut self, vec: V2) {
        for vertex in &mut self.vertices {
            *vertex += vec;
        }
    }

    pub fn tri_refs(&self) -> impl Iterator<Item = TriRef<'_>> {
        self.triangles.iter().map(move |&tri| TriRef { tri, parent: self })
    }
}

impl TriRef<'_> {
    fn vertex(&self, i: i32) -> V2 {
        self.parent.vertices[i as usize]
    }

    pub fn bbox(&self, clearance: i32) -> Box2I {
        let mut bbox = Box2I::from_size(self.vertex(self.tri.a), V2::ZERO);
        bbox.merge_point(self.vertex(self.tri.b));
        bbox.merge_point(self.vertex(self.tri.c));
        if clearance != 0 {
            bbox.inflate_by(clearance);
        }
        bbox
    }

    pub fn area(&self) -> f64 {
        let aa = self.vertex(self.tri.a);
        let bb = self.vertex(self.tri.b);
        let cc = self.vertex(self.tri.c);
        let ba = V2D::from(bb - aa);
        let cb = V2D::from(cc - bb);
        (cb.cross(ba) * 0.5).abs()
    }

    pub fn is_solid(&self) -> bool {
        true
    }
}

impl LineChainBase for TriRef<'_> {
    fn get_point(&self, index: i32) -> V2 {
        match index {
            0 => self.vertex(self.tri.a),
            1 => self.vertex(self.tri.b),
            2 => self.vertex(self.tri.c),
            _ => V2::ZERO,
        }
    }

    fn get_segment(&self, index: i32) -> Seg {
        let (a, b, c) = (self.vertex(self.tri.a), self.vertex(self.tri.b), self.vertex(self.tri.c));
        match index {
            0 => Seg::new(a, b),
            1 => Seg::new(b, c),
            2 => Seg::new(c, a),
            _ => Seg::from_coords(0, 0, 0, 0),
        }
    }

    fn get_point_count(&self) -> usize {
        3
    }

    fn get_segment_count(&self) -> usize {
        3
    }

    fn is_closed_base(&self) -> bool {
        true
    }
}

pub(crate) fn triangulation_heap_bytes(polys: &[TriangulatedPolygon]) -> usize {
    polys.len() * std::mem::size_of::<TriangulatedPolygon>() + polys.iter().map(TriangulatedPolygon::heap_bytes).sum::<usize>()
}

pub(crate) fn shrink_triangulation(polys: &mut Vec<TriangulatedPolygon>) {
    polys.iter_mut().for_each(TriangulatedPolygon::shrink_to_fit);
    polys.shrink_to_fit();
}
