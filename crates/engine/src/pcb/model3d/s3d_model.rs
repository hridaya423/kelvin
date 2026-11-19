// Port of KiCad 10.0.8 3d-viewer/3d_cache/sg/ifsg_api.cpp (S3D::GetModel, formatMaterial), scenegraph.cpp
// (SCENEGRAPH::Prepare), sg_shape.cpp (SGSHAPE::Prepare), sg_faceset.cpp (SGFACESET::validate) and sg_node.cpp
// (S3D::GetMatIndex), with the glm functions that they call.

use std::collections::HashMap;

use super::sg::{owned_then_referenced, Appearance, Link, Scene};

/// `SMATERIAL`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SMaterial {
    pub ambient: [f32; 3],
    pub diffuse: [f32; 3],
    pub emissive: [f32; 3],
    pub specular: [f32; 3],
    pub shininess: f32,
    pub transparency: f32,
}

/// `SMESH`: the vertices that the faces use, in model units (mm) after the transforms of the scene graph.
#[derive(Debug, Clone, PartialEq)]
pub struct SMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Option<Vec<[f32; 3]>>,
    pub face_idx: Vec<u32>,
    pub material_idx: u32,
}

/// `S3DMODEL`: material 0 is the default material of the meshes without an appearance.
#[derive(Debug, Clone, PartialEq)]
pub struct S3dModel {
    pub materials: Vec<SMaterial>,
    pub meshes: Vec<SMesh>,
}

/// A `glm::dmat4`: four columns.
type DMat4 = [[f64; 4]; 4];

const IDENTITY: DMat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

fn mul(a: &DMat4, b: &DMat4) -> DMat4 {
    let mut out = [[0.0; 4]; 4];
    for (column, b) in out.iter_mut().zip(b) {
        for (row, value) in column.iter_mut().enumerate() {
            *value = a[0][row] * b[0] + a[1][row] * b[1] + a[2][row] * b[2] + a[3][row] * b[3];
        }
    }
    out
}

fn mul_vec4(m: &DMat4, v: [f64; 4]) -> [f64; 4] {
    std::array::from_fn(|row| (m[0][row] * v[0] + m[1][row] * v[1]) + (m[2][row] * v[2] + m[3][row] * v[3]))
}

fn translate(v: [f64; 3]) -> DMat4 {
    let mut m = IDENTITY;
    m[3] = [v[0], v[1], v[2], 1.0];
    m
}

fn scale(v: [f64; 3]) -> DMat4 {
    let mut m = IDENTITY;
    for (axis, factor) in v.into_iter().enumerate() {
        m[axis][axis] = factor;
    }
    m
}

/// `glm::rotate( glm::dmat4( 1.0 ), angle, v )`.
fn rotate(angle: f64, v: [f64; 3]) -> DMat4 {
    let (c, s) = (angle.cos(), angle.sin());
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let axis = v.map(|x| x / length);
    let temp = axis.map(|x| (1.0 - c) * x);
    [
        [c + temp[0] * axis[0], temp[0] * axis[1] + s * axis[2], temp[0] * axis[2] - s * axis[1], 0.0],
        [temp[1] * axis[0] - s * axis[2], c + temp[1] * axis[1], temp[1] * axis[2] + s * axis[0], 0.0],
        [temp[2] * axis[0] + s * axis[1], temp[2] * axis[1] - s * axis[0], c + temp[2] * axis[2], 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// `S3D::MATLIST`: the appearances in the order of their first use, after the default material.
struct MatList {
    order: Vec<Option<usize>>,
    map: HashMap<usize, u32>,
}

impl MatList {
    /// `S3D::GetMatIndex`.
    fn get_mat_index(&mut self, appearance: usize) -> u32 {
        *self.map.entry(appearance).or_insert_with(|| {
            self.order.push(Some(appearance));
            self.order.len() as u32 - 1
        })
    }
}

/// `formatMaterial`: the ambient colour is multiplied by the diffuse colour.
fn format_material(app: &Appearance) -> SMaterial {
    SMaterial {
        ambient: std::array::from_fn(|i| app.ambient[i] * app.diffuse[i]),
        diffuse: app.diffuse,
        emissive: app.emissive,
        specular: app.specular,
        shininess: app.shininess,
        transparency: app.transparency,
    }
}

/// The default material of `S3D::GetModel`: a median grey, so that a model without colours shows its faults.
const DEFAULT_APPEARANCE: Appearance = Appearance {
    ambient: [0.6; 3],
    diffuse: [0.6; 3],
    emissive: [0.0; 3],
    specular: [0.6; 3],
    shininess: 0.05,
    transparency: 0.0,
};

struct Preparer<'a> {
    scene: &'a Scene,
    materials: MatList,
    meshes: Vec<SMesh>,
}

impl Preparer<'_> {
    /// `SCENEGRAPH::Prepare`: P' = T x C x R x SR x S x -SR x -C x P, then the shapes and the child transforms.
    fn transform(&mut self, t: usize, parent: Option<&DMat4>) {
        let node = &self.scene.transforms[t];
        let rm = rotate(node.rotation_angle, node.rotation_axis);
        let tm = translate(node.translation);
        let cm = translate(node.center);
        let ncm = translate(node.center.map(|x| -x));
        let sm = scale(node.scale);
        let srm = rotate(node.scale_angle, node.scale_axis);
        let nsrm = rotate(-node.scale_angle, node.scale_axis);
        let mut tx0 = match parent {
            Some(parent) => mul(parent, &tm),
            None => tm,
        };
        for m in [&cm, &rm, &srm, &sm, &nsrm, &ncm] {
            tx0 = mul(&tx0, m);
        }
        for s in owned_then_referenced(&node.shapes) {
            self.shape(s, &tx0);
        }
        for child in owned_then_referenced(&node.transforms) {
            self.transform(child, Some(&tx0));
        }
    }

    /// `SGSHAPE::Prepare`: a shape without a valid face set gives no mesh.
    fn shape(&mut self, s: usize, transform: &DMat4) {
        let scene = self.scene;
        let shape = &scene.shapes[s];
        let Some(f) = shape.face_set.map(Link::index) else { return };
        if !validate(scene, f) {
            return;
        }
        let material_idx = shape.appearance.map_or(0, |a| self.materials.get_mat_index(a.index()));
        let face_set = &scene.face_sets[f];
        let coords = &scene.coords[face_set.coords.expect("a validated face set has coordinates").index()];
        let normals = &scene.normals[face_set.normals.expect("a validated face set has normals").index()];
        let indices = &scene.coord_indices[face_set.coord_index.expect("a validated face set has indices")];
        let colors = face_set.colors.map(|c| &scene.colors[c.index()]);
        if colors.is_some_and(|colors| colors.len() < coords.len()) {
            return;
        }
        let mut vertices: Vec<usize> = Vec::new();
        let mut index_map: HashMap<i32, u32> = HashMap::new();
        for &index in indices {
            index_map.entry(index).or_insert_with(|| {
                vertices.push(index as usize);
                vertices.len() as u32 - 1
            });
        }
        if vertices.len() < 3 {
            return;
        }
        let position = |p: [f64; 3]| {
            let pt = mul_vec4(transform, [p[0], p[1], p[2], 1.0]);
            [pt[0] as f32, pt[1] as f32, pt[2] as f32]
        };
        let normal = |n: [f64; 3]| {
            let pt = mul_vec4(transform, [n[0], n[1], n[2], 0.0]);
            [pt[0] as f32, pt[1] as f32, pt[2] as f32]
        };
        self.meshes.push(SMesh {
            positions: vertices.iter().map(|&v| position(coords[v])).collect(),
            normals: vertices.iter().map(|&v| normal(normals[v])).collect(),
            colors: colors.map(|colors| vertices.iter().map(|&v| colors[v]).collect()),
            face_idx: indices.iter().map(|index| index_map[index]).collect(),
            material_idx,
        });
    }
}

/// `SGFACESET::validate`: coordinates, normals and indices, at least 3 coordinates, whole triangles, indices in range,
/// one normal per coordinate.
fn validate(scene: &Scene, f: usize) -> bool {
    let face_set = &scene.face_sets[f];
    let (Some(coords), Some(normals), Some(indices)) = (face_set.coords, face_set.normals, face_set.coord_index) else {
        return false;
    };
    let coords = scene.coords[coords.index()].len();
    let indices = &scene.coord_indices[indices];
    if coords < 3 || indices.len() < 3 || indices.len() % 3 > 0 {
        return false;
    }
    if indices.iter().any(|&index| index < 0 || index as usize >= coords) {
        return false;
    }
    scene.normals[normals.index()].len() == coords
}

impl Scene {
    /// `S3D::GetModel`: the meshes of every shape under the top transform, with their materials. `None` when no shape
    /// gives a mesh.
    pub fn get_model(&self) -> Option<S3dModel> {
        if self.transforms.is_empty() {
            return None;
        }
        let mut preparer = Preparer { scene: self, materials: MatList { order: vec![None], map: HashMap::new() }, meshes: Vec::new() };
        preparer.transform(0, None);
        if preparer.meshes.is_empty() {
            return None;
        }
        let materials = preparer.materials.order.iter().map(|a| format_material(a.map_or(&DEFAULT_APPEARANCE, |a| &self.appearances[a]))).collect();
        Some(S3dModel { materials, meshes: preparer.meshes })
    }
}
