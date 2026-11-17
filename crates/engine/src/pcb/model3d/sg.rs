// Port of KiCad 10.0.8 3d-viewer/3d_cache/sg/scenegraph.cpp, sg_shape.cpp, sg_appearance.cpp, sg_faceset.cpp,
// sg_coords.cpp, sg_normals.cpp, sg_index.cpp, sg_node.cpp (node names), sg_base.cpp (SGVECTOR), sg_helpers.cpp
// (FormatFloat, FormatPoint, FormatOrientation, degenerate) and ifsg_api.cpp (WriteVRML, CalcTriNorm).

use std::fmt::Write;

use serde::Serialize;

use crate::plot::fmt::general;

/// A node that a parent owns (`AddChildNode`) or only refers to (`AddRefNode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Link {
    Child(usize),
    Ref(usize),
}

impl Link {
    pub fn index(self) -> usize {
        match self {
            Link::Child(i) | Link::Ref(i) => i,
        }
    }

    fn child(self) -> Option<usize> {
        match self {
            Link::Child(i) => Some(i),
            Link::Ref(_) => None,
        }
    }
}

/// `SCENEGRAPH`: a VRML `Transform` node. Coordinates are in mm.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Transform {
    pub center: [f64; 3],
    pub rotation_axis: [f64; 3],
    pub rotation_angle: f64,
    pub scale: [f64; 3],
    pub scale_axis: [f64; 3],
    pub scale_angle: f64,
    pub translation: [f64; 3],
    pub transforms: Vec<usize>,
    pub shapes: Vec<usize>,
}

impl Default for Transform {
    fn default() -> Self {
        Transform {
            center: [0.0; 3],
            rotation_axis: [0.0, 0.0, 1.0],
            rotation_angle: 0.0,
            scale: [1.0; 3],
            scale_axis: [0.0, 0.0, 1.0],
            scale_angle: 0.0,
            translation: [0.0; 3],
            transforms: Vec::new(),
            shapes: Vec::new(),
        }
    }
}

/// `SGSHAPE`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shape {
    pub appearance: Option<Link>,
    pub face_set: Option<Link>,
}

/// `SGAPPEARANCE`: colours are `SGCOLOR` floats.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Appearance {
    pub ambient: [f32; 3],
    pub diffuse: [f32; 3],
    pub emissive: [f32; 3],
    pub specular: [f32; 3],
    pub shininess: f32,
    pub transparency: f32,
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            ambient: [0.05317, 0.17879, 0.01804],
            diffuse: [0.8, 0.8, 0.8],
            emissive: [0.0; 3],
            specular: [0.0; 3],
            shininess: 0.2,
            transparency: 0.0,
        }
    }
}

/// `SGFACESET`: an indexed triangle set with per-vertex normals.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FaceSet {
    pub coords: Option<Link>,
    pub coord_index: Option<usize>,
    pub normals: Option<Link>,
}

/// The scene graph: every node lives in the list of its type, and `transforms[0]` is the top node.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Scene {
    pub transforms: Vec<Transform>,
    pub shapes: Vec<Shape>,
    pub appearances: Vec<Appearance>,
    pub face_sets: Vec<FaceSet>,
    pub coords: Vec<Vec<[f64; 3]>>,
    pub coord_indices: Vec<Vec<i32>>,
    pub normals: Vec<Vec<[f64; 3]>>,
}

/// `SGVECTOR`: normalised on construction, (0, 0, 1) when too short.
pub fn sg_vector(x: f64, y: f64, z: f64) -> [f64; 3] {
    let (dx, dy, dz) = (x * x, y * y, z * z);
    let dv2 = (dx + dy + dz).sqrt();
    if dx + dy + dz < 1e-8 {
        return [0.0, 0.0, 1.0];
    }
    [x / dv2, y / dv2, z / dv2]
}

fn degenerate(pts: &[[f64; 3]; 3]) -> bool {
    let d2 = |a: [f64; 3], b: [f64; 3]| {
        let (dx, dy, dz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
        dx * dx + dy * dy + dz * dz
    };
    d2(pts[0], pts[1]) < 1e-15 || d2(pts[0], pts[2]) < 1e-15 || d2(pts[1], pts[2]) < 1e-15
}

/// `S3D::CalcTriNorm`.
pub fn calc_tri_norm(p1: [f64; 3], p2: [f64; 3], p3: [f64; 3]) -> [f64; 3] {
    let pts = [p1, p2, p3];
    if degenerate(&pts) {
        return sg_vector(0.0, 0.0, 1.0);
    }
    let a = [p2[0] - p1[0], p2[1] - p1[1], p2[2] - p1[2]];
    let b = [p3[0] - p1[0], p3[1] - p1[1], p3[2] - p1[2]];
    sg_vector(a[1] * b[2] - b[1] * a[2], a[2] * b[0] - b[2] * a[0], a[0] * b[1] - b[0] * a[1])
}

/// `S3D::FormatFloat`: eight significant digits, and 0 for a magnitude below 1e-8.
pub fn format_float(value: f64) -> String {
    if value < 1e-8 && value > -1e-8 {
        return "0".to_string();
    }
    let result = general(value, 8);
    if !result.contains('.') {
        return result;
    }
    match result.find(['e', 'E']) {
        None => result.trim_end_matches('0').to_string(),
        Some(p) if result.as_bytes()[p - 1] == b'0' => format!("{}{}", result[..p].trim_end_matches('0'), &result[p..]),
        Some(_) => result,
    }
}

fn format_triplet(v: [f64; 3]) -> String {
    format!("{} {} {}", format_float(v[0]), format_float(v[1]), format_float(v[2]))
}

fn format_orientation(axis: [f64; 3], rotation: f64) -> String {
    format!("{} {}", format_triplet(axis), format_float(rotation))
}

fn to_vrml_units(p: [f64; 3]) -> [f64; 3] {
    [p[0] / 2.54, p[1] / 2.54, p[2] / 2.54]
}

#[derive(Default)]
struct Names {
    transforms: Vec<String>,
    shapes: Vec<String>,
    appearances: Vec<String>,
    face_sets: Vec<String>,
    coords: Vec<String>,
    normals: Vec<String>,
    counts: [usize; 6],
}

impl Names {
    fn next(&mut self, kind: usize, prefix: &str) -> String {
        self.counts[kind] += 1;
        format!("{prefix}_{}", self.counts[kind])
    }
}

struct Writer<'a> {
    scene: &'a Scene,
    names: Names,
    written: [Vec<bool>; 6],
    out: String,
}

const TXFM: usize = 0;
const SHAPE: usize = 1;
const APP: usize = 2;
const FACE: usize = 3;
const COORD: usize = 4;
const NORM: usize = 5;

impl Writer<'_> {
    /// `ReNameNodes` from the top node, with `ResetNodeIndex` before it.
    fn rename_transform(&mut self, t: usize) {
        self.names.transforms[t] = self.names.next(TXFM, "TXFM");
        let transform = &self.scene.transforms[t];
        for &s in &transform.shapes {
            self.rename_shape(s);
        }
        for &child in &transform.transforms {
            self.rename_transform(child);
        }
    }

    fn rename_shape(&mut self, s: usize) {
        self.names.shapes[s] = self.names.next(SHAPE, "SHAPE");
        let shape = &self.scene.shapes[s];
        if let Some(a) = shape.appearance.and_then(Link::child) {
            self.names.appearances[a] = self.names.next(APP, "APP");
        }
        if let Some(f) = shape.face_set.and_then(Link::child) {
            self.names.face_sets[f] = self.names.next(FACE, "FACE");
            let face_set = &self.scene.face_sets[f];
            if let Some(c) = face_set.coords.and_then(Link::child) {
                self.names.coords[c] = self.names.next(COORD, "COORD");
            }
            if let Some(n) = face_set.normals.and_then(Link::child) {
                self.names.normals[n] = self.names.next(NORM, "NORM");
            }
        }
    }

    /// Returns true when the node is written for the first time.
    fn first_write(&mut self, kind: usize, index: usize) -> bool {
        !std::mem::replace(&mut self.written[kind][index], true)
    }

    fn write_transform(&mut self, t: usize) {
        let transform = &self.scene.transforms[t];
        if transform.transforms.is_empty() && transform.shapes.is_empty() {
            return;
        }
        if !self.first_write(TXFM, t) {
            let _ = writeln!(self.out, "USE {}", self.names.transforms[t]);
            return;
        }
        let _ = writeln!(self.out, "DEF {} Transform {{", self.names.transforms[t]);
        let _ = writeln!(self.out, "  center {}", format_triplet(to_vrml_units(transform.center)));
        let _ = writeln!(self.out, "  rotation {}", format_orientation(transform.rotation_axis, transform.rotation_angle));
        let _ = writeln!(self.out, "  scale {}", format_triplet(transform.scale));
        let _ = writeln!(self.out, "  scaleOrientation {}", format_orientation(transform.scale_axis, transform.scale_angle));
        let _ = writeln!(self.out, "  translation {}", format_triplet(to_vrml_units(transform.translation)));
        self.out.push_str(" children [\n");
        for &child in &transform.transforms {
            self.write_transform(child);
        }
        for &s in &transform.shapes {
            self.write_shape(s);
        }
        self.out.push_str("] }\n");
    }

    fn write_shape(&mut self, s: usize) {
        let shape = &self.scene.shapes[s];
        if shape.appearance.is_none() && shape.face_set.is_none() {
            return;
        }
        if !self.first_write(SHAPE, s) {
            let _ = writeln!(self.out, " USE {}", self.names.shapes[s]);
            return;
        }
        let _ = writeln!(self.out, "DEF {} Shape {{", self.names.shapes[s]);
        if let Some(a) = shape.appearance {
            self.write_appearance(a.index());
        }
        if let Some(f) = shape.face_set {
            self.write_face_set(f.index());
        }
        self.out.push_str("}\n");
    }

    fn write_appearance(&mut self, a: usize) {
        if !self.first_write(APP, a) {
            let _ = writeln!(self.out, " appearance USE {}", self.names.appearances[a]);
            return;
        }
        let _ = writeln!(self.out, " appearance DEF {} Appearance {{", self.names.appearances[a]);
        self.out.push_str("  material Material {\n");
        let app = &self.scene.appearances[a];
        let luminance = |c: [f32; 3]| (0.212671 * f64::from(c[0]) + 0.71516 * f64::from(c[1]) + 0.072169 * f64::from(c[2])) as f32;
        let mut amb = luminance(app.ambient);
        let mut den = luminance(app.diffuse);
        if den < 0.004 {
            den = 0.004;
        }
        amb /= den;
        if amb > 1.0 {
            amb = 1.0;
        }
        let color = |c: [f32; 3]| format_triplet([f64::from(c[0]), f64::from(c[1]), f64::from(c[2])]);
        let _ = writeln!(self.out, "   ambientIntensity {}", format_float(f64::from(amb)));
        let _ = writeln!(self.out, "   diffuseColor {}", color(app.diffuse));
        let _ = writeln!(self.out, "   emissiveColor {}", color(app.emissive));
        let _ = writeln!(self.out, "   shininess {}", format_float(f64::from(app.shininess)));
        let _ = writeln!(self.out, "   specularColor {}", color(app.specular));
        let _ = writeln!(self.out, "   transparency {}", format_float(f64::from(app.transparency)));
        self.out.push_str("} }\n");
    }

    fn write_face_set(&mut self, f: usize) {
        let face_set = &self.scene.face_sets[f];
        let (Some(coords), Some(coord_index)) = (face_set.coords, face_set.coord_index) else {
            return;
        };
        if !self.first_write(FACE, f) {
            let _ = writeln!(self.out, "USE {}", self.names.face_sets[f]);
            return;
        }
        let _ = writeln!(self.out, " geometry DEF {} IndexedFaceSet {{", self.names.face_sets[f]);
        self.write_points(COORD, coords.index(), "  coord", "Coordinate { point");
        self.write_coord_index(coord_index);
        if let Some(normals) = face_set.normals {
            self.out.push_str("  normalPerVertex TRUE\n");
            self.write_points(NORM, normals.index(), "  normal", "Normal { vector");
        }
        self.out.push_str("}\n");
    }

    fn write_points(&mut self, kind: usize, index: usize, field: &str, node: &str) {
        let (points, name, units) = if kind == COORD {
            (&self.scene.coords[index], &self.names.coords[index], true)
        } else {
            (&self.scene.normals[index], &self.names.normals[index], false)
        };
        if points.is_empty() {
            return;
        }
        if self.written[kind][index] {
            let _ = writeln!(self.out, "{field} USE {name}");
            return;
        }
        self.written[kind][index] = true;
        let _ = write!(self.out, "{field} DEF {name} {node} [\n  ");
        let mut nline = false;
        for (i, &p) in points.iter().enumerate() {
            self.out.push_str(&format_triplet(if units { to_vrml_units(p) } else { p }));
            if i + 1 < points.len() {
                self.out.push(',');
                if nline {
                    self.out.push_str("\n  ");
                }
                nline = !nline;
            }
        }
        self.out.push_str("] }\n");
    }

    /// `SGINDEX::writeCoordIndex`.
    fn write_coord_index(&mut self, index: usize) {
        let indices = &self.scene.coord_indices[index];
        if indices.is_empty() {
            return;
        }
        assert!(indices.len() % 3 == 0, "a coordinate index of triangles");
        self.out.push_str(" coordIndex [\n  ");
        let (mut nv0, mut nv1) = (0, 0);
        for (i, value) in indices.iter().enumerate() {
            let _ = write!(self.out, "{value}");
            nv0 += 1;
            if nv0 == 3 {
                self.out.push_str(",-1");
                nv1 += 1;
                nv0 = 0;
            }
            if i + 1 < indices.len() {
                self.out.push(',');
                if nv1 == 8 {
                    nv1 = 0;
                    self.out.push_str("\n  ");
                }
            }
        }
        self.out.push_str("]\n");
    }
}

impl Scene {
    /// `S3D::WriteVRML( file, true, top, true, true )`: the text of the file, with nodes renamed and reused.
    pub fn write_vrml(&self) -> String {
        let blank = |n: usize| vec![String::new(); n];
        let names = Names {
            transforms: blank(self.transforms.len()),
            shapes: blank(self.shapes.len()),
            appearances: blank(self.appearances.len()),
            face_sets: blank(self.face_sets.len()),
            coords: blank(self.coords.len()),
            normals: blank(self.normals.len()),
            counts: [0; 6],
        };
        let flags = |n: usize| vec![false; n];
        let written = [
            flags(self.transforms.len()),
            flags(self.shapes.len()),
            flags(self.appearances.len()),
            flags(self.face_sets.len()),
            flags(self.coords.len()),
            flags(self.normals.len()),
        ];
        let mut writer = Writer { scene: self, names, written, out: String::from("#VRML V2.0 utf8\n") };
        writer.rename_transform(0);
        writer.write_transform(0);
        writer.out
    }
}
