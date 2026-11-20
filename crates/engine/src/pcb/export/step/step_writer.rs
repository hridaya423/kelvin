// Port of KiCad 10.0.8 pcbnew/exporters/step/step_pcb_model.cpp (WriteSTEP, CompressSTEP); the AP214 entities are those that STEPCAFControl_Writer writes for an assembly of bodies with colours and names.

use std::collections::HashMap;

use super::mesh::{Point, Triangle};
use super::model::{Body, Material, Solid};
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::V2;
use crate::pcb::export::DateTime;

pub struct StepNames<'a> {
    pub file_name: &'a str,
    pub product_name: &'a str,
}

struct Writer {
    text: String,
    next: usize,
}

impl Writer {
    fn add(&mut self, entity: &str) -> usize {
        let id = self.next;
        self.next += 1;
        self.text.push_str(&format!("#{id}={entity};\n"));
        id
    }
}

fn number(value: f64) -> String {
    let rounded = (value * 1e9).round() / 1e9;
    let text = format!("{rounded}");
    if text.contains('.') || text.contains('e') { text } else { format!("{text}.") }
}

fn quote(text: &str) -> String {
    text.replace('\'', "''")
}

fn linear_to_srgb(value: f32) -> f32 {
    if value <= 0.0031308 { value * 12.92 } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 }
}

fn to_mm(point: V2, origin: V2) -> [f64; 2] {
    [f64::from(point.x.wrapping_sub(origin.x)) / 1e6, -f64::from(point.y.wrapping_sub(origin.y)) / 1e6]
}

fn contour_points(chain: &ShapeLineChain, origin: V2) -> Vec<[f64; 2]> {
    let mut points: Vec<[f64; 2]> = chain.cpoints().iter().map(|point| to_mm(*point, origin)).collect();
    if points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    points
}

fn signed_area(points: &[[f64; 2]]) -> f64 {
    let mut sum = 0.0;
    for (index, a) in points.iter().enumerate() {
        let b = points[(index + 1) % points.len()];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum / 2.0
}

struct Topology<'a> {
    writer: &'a mut Writer,
    directions: HashMap<[i64; 3], usize>,
    vertices: HashMap<[i64; 3], usize>,
    edges: HashMap<(usize, usize), usize>,
}

fn key(point: Point) -> [i64; 3] {
    point.map(|value| (value * 1e6).round() as i64)
}

impl<'a> Topology<'a> {
    fn new(writer: &'a mut Writer) -> Topology<'a> {
        Topology { writer, directions: HashMap::new(), vertices: HashMap::new(), edges: HashMap::new() }
    }

    fn vertex(&mut self, point: Point) -> usize {
        if let Some(&id) = self.vertices.get(&key(point)) {
            return id;
        }
        let cartesian = self.writer.add(&format!("CARTESIAN_POINT('',({},{},{}))", number(point[0]), number(point[1]), number(point[2])));
        let id = self.writer.add(&format!("VERTEX_POINT('',#{cartesian})"));
        self.vertices.insert(key(point), id);
        id
    }

    fn direction(&mut self, vector: Point) -> usize {
        let k = key(vector.map(|value| value * 1e3));
        if let Some(&id) = self.directions.get(&k) {
            return id;
        }
        let id = self.writer.add(&format!("DIRECTION('',({},{},{}))", number(vector[0]), number(vector[1]), number(vector[2])));
        self.directions.insert(k, id);
        id
    }

    fn edge(&mut self, a: Point, b: Point) -> (usize, bool) {
        let (va, vb) = (self.vertex(a), self.vertex(b));
        let (low, high, forward) = if va <= vb { (va, vb, true) } else { (vb, va, false) };
        if let Some(&edge) = self.edges.get(&(low, high)) {
            return (edge, forward);
        }
        let (start, end) = if forward { (a, b) } else { (b, a) };
        let delta = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
        let length = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
        let unit = if length > 0.0 { [delta[0] / length, delta[1] / length, delta[2] / length] } else { [1.0, 0.0, 0.0] };
        let origin = self.writer.add(&format!("CARTESIAN_POINT('',({},{},{}))", number(start[0]), number(start[1]), number(start[2])));
        let direction = self.direction(unit);
        let vector = self.writer.add(&format!("VECTOR('',#{direction},{})", number(length)));
        let line = self.writer.add(&format!("LINE('',#{origin},#{vector})"));
        let (first, second) = (self.vertex(start), self.vertex(end));
        let edge = self.writer.add(&format!("EDGE_CURVE('',#{first},#{second},#{line},.T.)"));
        self.edges.insert((low, high), edge);
        (edge, forward)
    }

    fn loop_of(&mut self, points: &[Point]) -> usize {
        let mut oriented = Vec::with_capacity(points.len());
        for index in 0..points.len() {
            let (edge, forward) = self.edge(points[index], points[(index + 1) % points.len()]);
            let id = self.writer.add(&format!("ORIENTED_EDGE('',*,*,#{edge},{})", if forward { ".T." } else { ".F." }));
            oriented.push(format!("#{id}"));
        }
        self.writer.add(&format!("EDGE_LOOP('',({}))", oriented.join(",")))
    }

    fn plane(&mut self, origin: Point, normal: Point, reference: Point) -> usize {
        let location = self.writer.add(&format!("CARTESIAN_POINT('',({},{},{}))", number(origin[0]), number(origin[1]), number(origin[2])));
        let axis = self.direction(normal);
        let direction = self.direction(reference);
        let placement = self.writer.add(&format!("AXIS2_PLACEMENT_3D('',#{location},#{axis},#{direction})"));
        self.writer.add(&format!("PLANE('',#{placement})"))
    }

    fn face(&mut self, loops: &[Vec<Point>], normal: Point, reference: Point) -> usize {
        let plane = self.plane(loops[0][0], normal, reference);
        let mut bounds = Vec::new();
        for (index, points) in loops.iter().enumerate() {
            let edge_loop = self.loop_of(points);
            let kind = if index == 0 { "FACE_OUTER_BOUND" } else { "FACE_BOUND" };
            bounds.push(format!("#{}", self.writer.add(&format!("{kind}('',#{edge_loop},.T.)"))));
        }
        self.writer.add(&format!("ADVANCED_FACE('',({}),#{plane},.T.)", bounds.join(",")))
    }
}

fn prism_faces(topology: &mut Topology<'_>, solid: &Solid, origin: V2) -> (Vec<usize>, bool) {
    let flat = solid.thickness == 0.0;
    let (low, high) = (solid.z.min(solid.z + solid.thickness), solid.z.max(solid.z + solid.thickness));
    let mut faces = Vec::new();
    for polygon in solid.polygons.cpolygons() {
        let mut traversals: Vec<Vec<[f64; 2]>> = Vec::new();
        for (index, chain) in polygon.iter().enumerate() {
            let mut points = contour_points(chain, origin);
            if points.len() < 3 {
                if index == 0 {
                    break;
                }
                continue;
            }
            if (signed_area(&points) > 0.0) != (index == 0) {
                points.reverse();
            }
            traversals.push(points);
        }
        if traversals.is_empty() {
            continue;
        }
        let ring = |points: &Vec<[f64; 2]>, z: f64| -> Vec<Point> { points.iter().map(|p| [p[0], p[1], z]).collect() };
        let top: Vec<Vec<Point>> = traversals.iter().map(|points| ring(points, high)).collect();
        if flat {
            let up = !solid.thickness.is_sign_negative();
            if up {
                faces.push(topology.face(&top, [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
            } else {
                let reversed: Vec<Vec<Point>> = top.iter().map(|points| points.iter().rev().copied().collect()).collect();
                faces.push(topology.face(&reversed, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]));
            }
            continue;
        }
        faces.push(topology.face(&top, [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]));
        let bottom: Vec<Vec<Point>> = traversals.iter().map(|points| ring(points, low).into_iter().rev().collect()).collect();
        faces.push(topology.face(&bottom, [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]));
        for points in &traversals {
            for index in 0..points.len() {
                let (a, b) = (points[index], points[(index + 1) % points.len()]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let length = (dx * dx + dy * dy).sqrt();
                if length == 0.0 {
                    continue;
                }
                let normal = [dy / length, -dx / length, 0.0];
                let quad = vec![[a[0], a[1], low], [b[0], b[1], low], [b[0], b[1], high], [a[0], a[1], high]];
                faces.push(topology.face(&[quad], normal, [dx / length, dy / length, 0.0]));
            }
        }
    }
    (faces, flat)
}

fn triangle_faces(topology: &mut Topology<'_>, triangles: &[Triangle]) -> Vec<usize> {
    let mut faces = Vec::new();
    for triangle in triangles {
        let [a, b, c] = *triangle;
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let cross = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let length = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        if length < 1e-9 || key(a) == key(b) || key(b) == key(c) || key(a) == key(c) {
            continue;
        }
        let normal = [cross[0] / length, cross[1] / length, cross[2] / length];
        let edge_length = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
        let reference = [u[0] / edge_length, u[1] / edge_length, u[2] / edge_length];
        faces.push(topology.face(&[vec![a, b, c]], normal, reference));
    }
    faces
}

fn style(writer: &mut Writer, material: Material, item: usize) -> usize {
    let [red, green, blue, _] = material.color;
    let colour = writer.add(&format!("COLOUR_RGB('',{},{},{})", number(f64::from(linear_to_srgb(red))), number(f64::from(linear_to_srgb(green))), number(f64::from(linear_to_srgb(blue)))));
    let fill = writer.add(&format!("FILL_AREA_STYLE_COLOUR('',#{colour})"));
    let area = writer.add(&format!("FILL_AREA_STYLE('',(#{fill}))"));
    let surface_fill = writer.add(&format!("SURFACE_STYLE_FILL_AREA(#{area})"));
    let side = writer.add(&format!("SURFACE_SIDE_STYLE('',(#{surface_fill}))"));
    let usage = writer.add(&format!("SURFACE_STYLE_USAGE(.BOTH.,#{side})"));
    let assignment = writer.add(&format!("PRESENTATION_STYLE_ASSIGNMENT((#{usage}))"));
    writer.add(&format!("STYLED_ITEM('',(#{assignment}),#{item})"))
}

pub fn write_step(bodies: &[Body], origin: V2, names: &StepNames<'_>, generator: &str) -> Vec<u8> {
    let mut writer = Writer { text: String::new(), next: 1 };
    let application = writer.add("APPLICATION_CONTEXT('core data for automotive mechanical design processes')");
    writer.add(&format!("APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#{application})"));
    let product_context = writer.add(&format!("PRODUCT_CONTEXT('',#{application},'mechanical')"));
    let definition_context = writer.add(&format!("PRODUCT_DEFINITION_CONTEXT('part definition',#{application},'design')"));
    let length = writer.add("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))");
    let angle = writer.add("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))");
    let solid_angle = writer.add("(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())");
    let uncertainty = writer.add(&format!("UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-07),#{length},'distance_accuracy_value','confusion accuracy')"));
    let context = writer.add(&format!("(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{uncertainty}))GLOBAL_UNIT_ASSIGNED_CONTEXT((#{length},#{angle},#{solid_angle}))REPRESENTATION_CONTEXT('Context3D','3D Context with UNIT and UNCERTAINTY'))"));
    let origin_point = writer.add("CARTESIAN_POINT('',(0.,0.,0.))");
    let z_axis = writer.add("DIRECTION('',(0.,0.,1.))");
    let x_axis = writer.add("DIRECTION('',(1.,0.,0.))");
    let identity = writer.add(&format!("AXIS2_PLACEMENT_3D('',#{origin_point},#{z_axis},#{x_axis})"));

    struct Product {
        definition: usize,
        representation: usize,
    }
    let product = |writer: &mut Writer, name: &str, items: Vec<usize>, surface: bool| -> Product {
        let product = writer.add(&format!("PRODUCT('{0}','{0}','',(#{product_context}))", quote(name)));
        let formation = writer.add(&format!("PRODUCT_DEFINITION_FORMATION('','',#{product})"));
        let definition = writer.add(&format!("PRODUCT_DEFINITION('design','',#{formation},#{definition_context})"));
        let shape = writer.add(&format!("PRODUCT_DEFINITION_SHAPE('','',#{definition})"));
        let mut list = items.iter().map(|item| format!("#{item}")).collect::<Vec<_>>();
        list.push(format!("#{identity}"));
        let kind = if surface { "MANIFOLD_SURFACE_SHAPE_REPRESENTATION" } else { "ADVANCED_BREP_SHAPE_REPRESENTATION" };
        let representation = writer.add(&format!("{kind}('{}',({}),#{context})", quote(name), list.join(",")));
        writer.add(&format!("SHAPE_DEFINITION_REPRESENTATION(#{shape},#{representation})"));
        Product { definition, representation }
    };

    let mut children: Vec<(String, Product, Vec<usize>)> = Vec::new();
    for body in bodies {
        let mut items = Vec::new();
        let mut styled = Vec::new();
        let mut surface = false;
        {
            let mut topology = Topology::new(&mut writer);
            let mut shells: Vec<(Vec<usize>, bool, Material)> = Vec::new();
            for solid in &body.solids {
                let (faces, flat) = prism_faces(&mut topology, solid, origin);
                if !faces.is_empty() {
                    shells.push((faces, flat, body.material));
                }
            }
            for part in &body.parts {
                let faces = triangle_faces(&mut topology, &part.triangles);
                if !faces.is_empty() {
                    shells.push((faces, true, part.material));
                }
            }
            for (faces, open, material) in shells {
                let list = faces.iter().map(|face| format!("#{face}")).collect::<Vec<_>>().join(",");
                let item = if open {
                    let shell = topology.writer.add(&format!("OPEN_SHELL('',({list}))"));
                    topology.writer.add(&format!("SHELL_BASED_SURFACE_MODEL('{}',(#{shell}))", quote(&body.name)))
                } else {
                    let shell = topology.writer.add(&format!("CLOSED_SHELL('',({list}))"));
                    topology.writer.add(&format!("MANIFOLD_SOLID_BREP('{}',#{shell})", quote(&body.name)))
                };
                items.push(item);
                surface |= open;
                styled.push((item, material));
            }
        }
        if items.is_empty() {
            continue;
        }
        let made = product(&mut writer, &body.name, items.clone(), surface);
        let styles: Vec<usize> = styled.into_iter().map(|(item, material)| style(&mut writer, material, item)).collect();
        writer.add(&format!("MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION('',({}),#{context})", styles.iter().map(|s| format!("#{s}")).collect::<Vec<_>>().join(",")));
        children.push((body.name.clone(), made, items));
    }
    let root = product(&mut writer, &format!("{} 1", names.product_name), Vec::new(), false);
    for (index, (name, child, _)) in children.iter().enumerate() {
        let usage = writer.add(&format!("NEXT_ASSEMBLY_USAGE_OCCURRENCE('{0}','{1}','{1}',#{2},#{3},$)", index + 1, quote(name), root.definition, child.definition));
        let shape = writer.add(&format!("PRODUCT_DEFINITION_SHAPE('','',#{usage})"));
        let transformation = writer.add(&format!("ITEM_DEFINED_TRANSFORMATION('','',#{identity},#{identity})"));
        let relation = writer.add(&format!("(REPRESENTATION_RELATIONSHIP('','',#{},#{})REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#{transformation})SHAPE_REPRESENTATION_RELATIONSHIP())", child.representation, root.representation));
        writer.add(&format!("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#{relation},#{shape})"));
    }
    let header = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('KiCad electronic assembly'),'2;1');\nFILE_NAME('{}','{}',('Pcbnew'),('Kicad'),'{}','KiCad to STEP converter','Unknown');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN {{ 1 0 10303 214 1 1 1 1 }}'));\nENDSEC;\nDATA;\n",
        quote(names.file_name),
        DateTime::now().iso8601(),
        quote(generator)
    );
    format!("{header}{}ENDSEC;\nEND-ISO-10303-21;\n", writer.text).into_bytes()
}

pub fn gzip(bytes: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(bytes).expect("a vector accepts bytes");
    encoder.finish().expect("a vector accepts bytes")
}
