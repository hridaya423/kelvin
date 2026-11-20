// Port of KiCad 10.0.8 pcbnew/exporters/step/step_pcb_model.cpp (WriteBREP, WriteXAO); the text is the format of OpenCASCADE BRepTools::Write.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

use super::mesh::{to_mm, Point};
use super::model::{Body, PadPoint};
use super::prism::{prism_faces, triangle_specs};
use crate::geom::V2;
use crate::plot::fmt::general;

#[derive(Clone, Copy, Default, PartialEq)]
enum Kind {
    #[default]
    Vertex,
    Edge,
    Wire,
    Face,
    Shell,
    Solid,
    Compound,
}

#[derive(Default)]
struct Node {
    kind: Kind,
    point: Point,
    range: [f64; 2],
    curve: usize,
    surface: usize,
    closed: bool,
    root: bool,
    children: Vec<(usize, bool)>,
}

#[derive(Default)]
struct Shapes {
    nodes: Vec<Node>,
    vertices: HashMap<[i64; 3], usize>,
    edges: HashMap<(usize, usize), usize>,
    curves: Vec<[f64; 6]>,
    surfaces: Vec<[f64; 12]>,
}

fn cross(a: Point, b: Point) -> Point {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

impl Shapes {
    fn push(&mut self, node: Node) -> usize {
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    fn vertex(&mut self, point: Point) -> usize {
        let key = point.map(|value| (value * 1e6).round() as i64);
        if let Some(&id) = self.vertices.get(&key) {
            return id;
        }
        let id = self.push(Node { kind: Kind::Vertex, point, ..Node::default() });
        self.vertices.insert(key, id);
        id
    }

    fn edge(&mut self, a: Point, b: Point) -> (usize, bool) {
        let (va, vb) = (self.vertex(a), self.vertex(b));
        let key = (va.min(vb), va.max(vb));
        if let Some(&edge) = self.edges.get(&key) {
            return (edge, self.nodes[edge].children[0].0 == va);
        }
        let delta = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let length = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
        let unit = if length > 0.0 { delta.map(|value| value / length) } else { [1.0, 0.0, 0.0] };
        self.curves.push([a[0], a[1], a[2], unit[0], unit[1], unit[2]]);
        let edge = self.push(Node { kind: Kind::Edge, range: [0.0, length], curve: self.curves.len(), children: vec![(va, true), (vb, false)], ..Node::default() });
        self.edges.insert(key, edge);
        (edge, true)
    }

    fn wire(&mut self, points: &[Point]) -> usize {
        let children = (0..points.len()).map(|index| self.edge(points[index], points[(index + 1) % points.len()])).collect();
        self.push(Node { kind: Kind::Wire, closed: true, children, ..Node::default() })
    }

    fn face(&mut self, loops: &[Vec<Point>], normal: Point, reference: Point) -> usize {
        let origin = loops[0][0];
        let y = cross(normal, reference);
        self.surfaces.push([origin[0], origin[1], origin[2], normal[0], normal[1], normal[2], reference[0], reference[1], reference[2], y[0], y[1], y[2]]);
        let surface = self.surfaces.len();
        let children = loops.iter().map(|points| (self.wire(points), true)).collect();
        self.push(Node { kind: Kind::Face, surface, children, ..Node::default() })
    }

    fn container(&mut self, kind: Kind, children: Vec<usize>, closed: bool) -> usize {
        self.push(Node { kind, closed, children: children.into_iter().map(|child| (child, true)).collect(), ..Node::default() })
    }

    fn postorder(&self, id: usize, seen: &mut [bool], out: &mut Vec<usize>) {
        if std::mem::replace(&mut seen[id], true) {
            return;
        }
        for &(child, _) in &self.nodes[id].children {
            self.postorder(child, seen, out);
        }
        out.push(id);
    }

    fn preorder(&self, id: usize, seen: &mut [bool], out: &mut Vec<usize>) {
        if std::mem::replace(&mut seen[id], true) {
            return;
        }
        out.push(id);
        for &(child, _) in &self.nodes[id].children {
            self.preorder(child, seen, out);
        }
    }
}

fn build(bodies: &[Body], origin: V2) -> (Shapes, usize) {
    let mut shapes = Shapes::default();
    let mut top = Vec::new();
    for body in bodies {
        for solid in &body.solids {
            let (specs, flat) = prism_faces(solid, origin);
            if specs.is_empty() {
                continue;
            }
            let faces: Vec<usize> = specs.iter().map(|spec| shapes.face(&spec.loops, spec.normal, spec.reference)).collect();
            if flat {
                top.extend(faces);
            } else {
                let shell = shapes.container(Kind::Shell, faces, true);
                top.push(shapes.container(Kind::Solid, vec![shell], false));
            }
        }
        for part in &body.parts {
            let specs = triangle_specs(&part.triangles);
            if specs.is_empty() {
                continue;
            }
            let faces = specs.iter().map(|spec| shapes.face(&spec.loops, spec.normal, spec.reference)).collect();
            top.push(shapes.container(Kind::Shell, faces, false));
        }
    }
    let root = shapes.container(Kind::Compound, top, false);
    shapes.nodes[root].root = true;
    (shapes, root)
}

fn flags(node: &Node) -> &'static str {
    match node.kind {
        Kind::Vertex => "0101101",
        Kind::Edge | Kind::Face => "0101000",
        Kind::Wire => "0101100",
        Kind::Shell if node.closed => "0101100",
        Kind::Shell => "0101000",
        Kind::Solid => "0100000",
        Kind::Compound if node.root => "1100000",
        Kind::Compound => "0100000",
    }
}

fn brep_text(shapes: &Shapes, root: usize) -> String {
    let mut seen = vec![false; shapes.nodes.len()];
    let mut order = Vec::new();
    shapes.postorder(root, &mut seen, &mut order);
    let total = order.len();
    let mut reference = vec![0; shapes.nodes.len()];
    for (index, &id) in order.iter().enumerate() {
        reference[id] = total - index;
    }
    let mut text = String::from("\nCASCADE Topology V1, (c) Matra-Datavision\nLocations 0\nCurve2ds 0\n");
    let _ = writeln!(text, "Curves {}", shapes.curves.len());
    for curve in &shapes.curves {
        let _ = writeln!(text, "1 {} ", curve.iter().map(|value| general(*value, 17)).collect::<Vec<_>>().join(" "));
    }
    text.push_str("Polygon3D 0\nPolygonOnTriangulations 0\n");
    let _ = writeln!(text, "Surfaces {}", shapes.surfaces.len());
    for surface in &shapes.surfaces {
        let _ = writeln!(text, "1 {}", surface.iter().map(|value| general(*value, 17)).collect::<Vec<_>>().join(" "));
    }
    let _ = write!(text, "Triangulations 0\n\nTShapes {total}\n");
    for &id in &order {
        let node = &shapes.nodes[id];
        match node.kind {
            Kind::Vertex => {
                let [x, y, z] = node.point.map(|value| general(value, 15));
                let _ = write!(text, "Ve\n1e-07\n{x} {y} {z}\n0 0\n\n");
            }
            Kind::Edge => {
                let _ = write!(text, "Ed\n 1e-07 1 1 0\n1  {} 0 {} {}\n0\n\n", node.curve, general(node.range[0], 15), general(node.range[1], 15));
            }
            Kind::Wire => text.push_str("Wi\n\n"),
            Kind::Face => {
                let _ = write!(text, "Fa\n0  1e-07 {} 0\n\n", node.surface);
            }
            Kind::Shell => text.push_str("Sh\n\n"),
            Kind::Solid => text.push_str("So\n\n"),
            Kind::Compound => text.push_str("Co\n\n"),
        }
        text.push_str(flags(node));
        text.push('\n');
        for (index, &(child, forward)) in node.children.iter().enumerate() {
            let _ = write!(text, "{}{} 0 ", if forward { '+' } else { '-' }, reference[child]);
            if (index + 1) % 10 == 0 && index + 1 < node.children.len() {
                text.push('\n');
            }
        }
        text.push_str("*\n");
    }
    let _ = write!(text, "\n+{} 0 ", reference[root]);
    text
}

pub fn write_brep(bodies: &[Body], origin: V2) -> Vec<u8> {
    let (shapes, root) = build(bodies, origin);
    brep_text(&shapes, root).into_bytes()
}

pub fn write_xao(bodies: &[Body], pad_points: &[PadPoint], origin: V2, name: &str) -> Vec<u8> {
    let (shapes, root) = build(bodies, origin);
    let mut seen = vec![false; shapes.nodes.len()];
    let mut order = Vec::new();
    shapes.preorder(root, &mut seen, &mut order);
    let mut text = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<XAO version=\"1.0\" author=\"KiCad\">\n  <geometry name=\"{name}\">\n    <shape format=\"BREP\"><![CDATA[");
    text.push_str(&brep_text(&shapes, root));
    text.push_str("]]></shape>\n    <topology>\n");
    for (plural, singular, kind) in [("vertices", "vertex", Kind::Vertex), ("edges", "edge", Kind::Edge), ("faces", "face", Kind::Face), ("solids", "solid", Kind::Solid)] {
        let members: Vec<usize> = order.iter().enumerate().filter(|(_, id)| shapes.nodes[**id].kind == kind).map(|(position, _)| position + 1).collect();
        let _ = writeln!(text, "      <{plural} count=\"{}\">", members.len());
        for (index, reference) in members.iter().enumerate() {
            let _ = writeln!(text, "        <{singular} index=\"{index}\" name=\"\" reference=\"{reference}\"/>");
        }
        let _ = writeln!(text, "      </{plural}>");
    }
    text.push_str("    </topology>\n  </geometry>\n");
    let groups = pad_groups(&shapes, &order, pad_points, origin);
    let _ = writeln!(text, "  <groups count=\"{}\">", groups.len());
    for (group, faces) in &groups {
        let _ = writeln!(text, "    <group name=\"{group}\" dimension=\"face\" count=\"{}\">", faces.len());
        for face in faces {
            let _ = writeln!(text, "      <element index=\"{face}\"/>");
        }
        text.push_str("    </group>\n");
    }
    text.push_str("  </groups>\n  <fields count=\"0\"/>\n</XAO>\n");
    text.into_bytes()
}

fn pad_groups(shapes: &Shapes, order: &[usize], pad_points: &[PadPoint], origin: V2) -> BTreeMap<String, Vec<usize>> {
    const TOLERANCE: f64 = 1e-7;
    let mut points: BTreeMap<&str, Vec<([f64; 2], f64, f64)>> = BTreeMap::new();
    for pad in pad_points {
        points.entry(&pad.name).or_default().push((to_mm(pad.position, origin), pad.z, pad.test_z));
    }
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let faces = order.iter().filter(|&&id| shapes.nodes[id].kind == Kind::Face);
    for (face_index, &face) in faces.enumerate() {
        let mut corners = shapes.nodes[face].children.iter().flat_map(|&(wire, _)| shapes.nodes[wire].children.iter()).map(|&(edge, _)| shapes.nodes[shapes.nodes[edge].children[0].0].point);
        let Some(first) = corners.next() else { continue };
        let (mut low, mut high, mut flat) = (first, first, true);
        for corner in corners {
            for axis in 0..3 {
                low[axis] = low[axis].min(corner[axis]);
                high[axis] = high[axis].max(corner[axis]);
            }
            flat &= (corner[2] - first[2]).abs() < TOLERANCE;
        }
        if !flat {
            continue;
        }
        for (key, pairs) in &points {
            for &([x, y], z, test_z) in pairs {
                let inside = x >= low[0] - TOLERANCE && x <= high[0] + TOLERANCE && y >= low[1] - TOLERANCE && y <= high[1] + TOLERANCE;
                if inside && (first[2] - z).abs() < TOLERANCE && (first[2] - test_z).abs() < TOLERANCE {
                    groups.entry((*key).to_string()).or_default().push(face_index);
                }
            }
        }
    }
    groups
}
