// Port of KiCad 10.0.8 plugins/3d/oce/loadmodel.cpp (LoadModel, processSolidOrShell, processFace and DATA::GetColor), with
// truck-stepio and truck-meshalgo in place of OpenCASCADE.

mod assembly;
mod colours;

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

use truck_meshalgo::prelude::*;
use truck_stepio::r#in::alias::{Curve3D, Surface};
use truck_stepio::r#in::ruststep::{
    self,
    ast::{EntityInstance, Name, Parameter},
    tables::PlaceHolder,
};
use truck_stepio::r#in::{ShellHolder, Table};
use truck_topology::compress::CompressedShell;

use super::sg::{calc_triangle_normals, Appearance, FaceSet, Link, Scene, Shape, Transform};
use assembly::{apply, Placements};
use colours::{Colours, Rgb};

/// Why a STEP file gives no model. A file that ends in one of these is reported as a model that is missing.
#[derive(Debug, PartialEq, Eq)]
pub enum StepError {
    Unreadable,
    Syntax,
    /// An edge or a vertex has a coordinate that is not a finite number. truck-meshalgo divides such an edge without end:
    /// `parameter_division` tests `dist2 < tol * tol`, which is false for NaN, and recurses into both halves to depth 100.
    NonFinite,
    /// truck panicked on the file.
    Geometry,
    NoGeometry,
}

/// The tessellation tolerance of a shell as a fraction of the diameter of its bounding box, and its smallest value in mm.
const TOLERANCE_PER_DIAMETER: f64 = 0.001;
const MINIMUM_TOLERANCE: f64 = 1e-4;

/// `S3D_PLUGIN_OCC::Load` for a STEP file: one shape per colour under the top transform, in mm.
pub fn load_step(path: &Path) -> Result<Scene, StepError> {
    let bytes = std::fs::read(path).map_err(|_| StepError::Unreadable)?;
    load_text(&String::from_utf8_lossy(&bytes))
}

fn load_text(text: &str) -> Result<Scene, StepError> {
    catch_unwind(AssertUnwindSafe(|| build(text))).unwrap_or(Err(StepError::Geometry))
}

fn build(text: &str) -> Result<Scene, StepError> {
    let exchange = ruststep::parser::parse(text).map_err(|_| StepError::Syntax)?;
    let section = exchange.data.first().ok_or(StepError::Syntax)?;
    let table = Table::from_data_section(section);
    let colours = Colours::read(&section.entities);
    let placements = Placements::read(&section.entities);
    let scale = length_unit_scale(&section.entities);
    let mut shells: Vec<(&u64, &ShellHolder)> = table.shell.iter().collect();
    shells.sort_by_key(|(id, _)| **id);
    let mut meshes = Meshes::default();
    for (id, shell) in shells {
        add_shell(&table, &colours, &placements, *id, shell, scale, &mut meshes)?;
    }
    meshes.into_scene()
}

/// The factor from the file's length unit to mm. KiCad's reader converts to mm; the units that occur are SI with a
/// prefix, and the inch. A conversion-based unit is the file's unit and the SI unit that it refers to is its base, so the
/// conversion comes first.
fn length_unit_scale(entities: &[EntityInstance]) -> f64 {
    let mut si = None;
    for instance in entities {
        let EntityInstance::Complex { subsuper, .. } = instance else { continue };
        if !subsuper.0.iter().any(|record| record.name == "LENGTH_UNIT") {
            continue;
        }
        for record in &subsuper.0 {
            let Parameter::List(arguments) = &record.parameter else { continue };
            match (record.name.as_str(), arguments.as_slice()) {
                ("CONVERSION_BASED_UNIT", [Parameter::String(name), ..]) if name.eq_ignore_ascii_case("inch") => return 25.4,
                ("SI_UNIT", [prefix, _]) if si.is_none() => {
                    si = Some(match prefix {
                        Parameter::Enumeration(prefix) => match prefix.as_str() {
                            "CENTI" => 10.0,
                            "DECI" => 100.0,
                            "MICRO" => 1e-3,
                            "KILO" => 1e6,
                            _ => 1.0,
                        },
                        _ => 1000.0,
                    });
                }
                _ => {}
            }
        }
    }
    si.unwrap_or(1.0)
}

#[derive(Default)]
struct Meshes {
    by_colour: BTreeMap<Option<[u32; 3]>, Mesh>,
}

struct Mesh {
    colour: Option<[f32; 3]>,
    coords: Vec<[f64; 3]>,
    index: Vec<i32>,
}

impl Meshes {
    fn mesh(&mut self, colour: Option<Rgb>) -> &mut Mesh {
        let colour = colour.map(|rgb| rgb.map(|channel| channel as f32));
        self.by_colour.entry(colour.map(|rgb| rgb.map(f32::to_bits))).or_insert_with(|| Mesh { colour, coords: Vec::new(), index: Vec::new() })
    }

    /// `GetColor`: a face without a colour gets the default material; a coloured one gets the colour as diffuse.
    fn into_scene(self) -> Result<Scene, StepError> {
        let mut scene = Scene { transforms: vec![Transform::default()], ..Scene::default() };
        for mesh in self.by_colour.into_values() {
            let Some(normals) = calc_triangle_normals(&mesh.coords, &mesh.index) else { continue };
            let n = scene.shapes.len();
            let appearance = match mesh.colour {
                None => Appearance { shininess: 0.05, specular: [0.04; 3], ambient: [0.1; 3], diffuse: [0.6; 3], ..Appearance::default() },
                Some(diffuse) => Appearance { shininess: 0.1, specular: [0.12; 3], ambient: [0.1; 3], diffuse, transparency: 0.0, ..Appearance::default() },
            };
            scene.appearances.push(appearance);
            scene.coords.push(mesh.coords);
            scene.coord_indices.push(mesh.index);
            scene.normals.push(normals);
            scene.face_sets.push(FaceSet { coords: Some(Link::Child(n)), coord_index: Some(n), normals: Some(Link::Child(n)), colors: None });
            scene.shapes.push(Shape { appearance: Some(Link::Child(n)), face_set: Some(Link::Child(n)) });
            scene.transforms[0].shapes.push(Link::Child(n));
        }
        if scene.shapes.is_empty() {
            return Err(StepError::NoGeometry);
        }
        Ok(scene)
    }
}

type Compressed = CompressedShell<Point3, Curve3D, Surface>;

fn finite(point: Point3) -> bool {
    point.x.is_finite() && point.y.is_finite() && point.z.is_finite()
}

/// A shell whose vertices and edges have finite coordinates at both ends and in the middle of each edge.
fn check_finite(shell: &Compressed) -> Result<(), StepError> {
    if !shell.vertices.iter().all(|vertex| finite(*vertex)) {
        return Err(StepError::NonFinite);
    }
    for edge in &shell.edges {
        let (start, end) = edge.curve.range_tuple();
        if ![start, end, (start + end) / 2.0].into_iter().all(|t| finite(edge.curve.subs(t))) {
            return Err(StepError::NonFinite);
        }
    }
    Ok(())
}

fn tolerance(shell: &Compressed) -> f64 {
    let mut low = [f64::MAX; 3];
    let mut high = [f64::MIN; 3];
    for vertex in &shell.vertices {
        for (axis, value) in [vertex.x, vertex.y, vertex.z].into_iter().enumerate() {
            low[axis] = low[axis].min(value);
            high[axis] = high[axis].max(value);
        }
    }
    let diameter = (0..3).map(|axis| (high[axis] - low[axis]).powi(2)).sum::<f64>().sqrt();
    (diameter * TOLERANCE_PER_DIAMETER).max(MINIMUM_TOLERANCE)
}

/// The entity of the ADVANCED_FACE that a face entry of a shell stands for.
fn face_entity(table: &Table, entry: &PlaceHolder<truck_stepio::r#in::FaceAnyHolder>) -> Option<u64> {
    let PlaceHolder::Ref(Name::Entity(id)) = entry else { return None };
    match table.oriented_face.get(id) {
        Some(oriented) => match &oriented.face_element {
            PlaceHolder::Ref(Name::Entity(face)) => Some(*face),
            _ => None,
        },
        None => Some(*id),
    }
}

/// `processFace` for each face of a shell. Each face is converted and tessellated by itself, so that a face that truck
/// cannot convert drops out alone and each triangle keeps its face's colour; the edges that two faces share are
/// tessellated by both with the same tolerance, so their points agree.
fn add_shell(table: &Table, colours: &Colours, placements: &Placements, shell_id: u64, shell: &ShellHolder, scale: f64, meshes: &mut Meshes) -> Result<(), StepError> {
    let Ok(whole) = table.to_compressed_shell(shell) else { return Ok(()) };
    check_finite(&whole)?;
    let tolerance = tolerance(&whole);
    let both_sides = !colours.is_solid(shell_id);
    let matrices = placements.of_shell(shell_id);
    for entry in &shell.cfs_faces {
        let one = ShellHolder { label: shell.label.clone(), cfs_faces: vec![entry.clone()] };
        let Ok(piece) = table.to_compressed_shell(&one) else { continue };
        if piece.faces.len() != 1 {
            continue;
        }
        let polygon = piece.robust_triangulation(tolerance).to_polygon();
        let colour = face_entity(table, entry).and_then(|face| colours.of_face(face, shell_id));
        let mesh = meshes.mesh(colour);
        let triangles: Vec<[usize; 3]> = polygon.faces().triangle_iter().map(|triangle| triangle.map(|vertex| vertex.pos)).collect();
        for matrix in &matrices {
            let positions: Vec<[f64; 3]> = polygon.positions().iter().map(|p| apply(matrix, [p.x, p.y, p.z]).map(|c| c * scale)).collect();
            let first = mesh.coords.len() as i32;
            mesh.coords.extend(&positions);
            for [a, b, c] in &triangles {
                mesh.index.extend([first + *a as i32, first + *b as i32, first + *c as i32]);
            }
            if both_sides {
                let second = mesh.coords.len() as i32;
                mesh.coords.extend(&positions);
                for [a, b, c] in &triangles {
                    mesh.index.extend([second + *b as i32, second + *a as i32, second + *c as i32]);
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
