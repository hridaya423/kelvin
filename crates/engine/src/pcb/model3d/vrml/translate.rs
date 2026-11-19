// Port of KiCad 10.0.8 the TranslateToSG methods of plugins/3d/vrml/v2 (vrml2_base.cpp, vrml2_transform.cpp,
// vrml2_switch.cpp, vrml2_shape.cpp, vrml2_appearance.cpp, vrml2_material.cpp, vrml2_faceset.cpp, vrml2_box.cpp,
// vrml2_inline.cpp), WRL2BASE::GetInlineData, and the scene graph links that they make (3d-viewer/3d_cache/sg:
// SCENEGRAPH::addNode, SGSHAPE::addNode).

use std::collections::HashMap;
use std::path::Path;

use super::facet::{Facet, calc_shape};
use super::v2::{Data, FaceSetNode, NodeType, Wrl2};
use crate::pcb::model3d::sg::{Appearance, FaceSet, Link, Scene, Shape, Transform, sg_vector};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum SgNode {
    Transform(usize),
    Shape(usize),
    Appearance(usize),
    FaceSet(usize),
}

struct Translator<'a> {
    wrl: &'a Wrl2,
    dir: &'a Path,
    scene: Scene,
    parent: HashMap<SgNode, usize>,
    sg_node: Vec<Option<SgNode>>,
    inline_models: HashMap<String, Option<usize>>,
}

fn color_in_range(c: [f32; 3]) -> bool {
    c.iter().all(|v| (0.0..=1.0).contains(v))
}

impl Translator<'_> {
    /// `addNode` of the parent: a transform for a transform or a shape, a shape for an appearance or a face set.
    fn add_node(&mut self, parent: usize, node: SgNode, is_child: bool) -> bool {
        let link = |i: usize| if is_child { Link::Child(i) } else { Link::Ref(i) };
        match node {
            SgNode::Transform(i) | SgNode::Shape(i) => {
                let list = match node {
                    SgNode::Transform(_) => &mut self.scene.transforms[parent].transforms,
                    _ => &mut self.scene.transforms[parent].shapes,
                };
                if list.iter().any(|l| l.index() == i) {
                    return true;
                }
                if is_child {
                    if self.parent.get(&node).is_some_and(|&p| p != parent) {
                        return false;
                    }
                    self.parent.insert(node, parent);
                }
                let list = match node {
                    SgNode::Transform(_) => &mut self.scene.transforms[parent].transforms,
                    _ => &mut self.scene.transforms[parent].shapes,
                };
                list.push(link(i));
                true
            }
            SgNode::Appearance(i) | SgNode::FaceSet(i) => {
                let shape = &mut self.scene.shapes[parent];
                let slot = if matches!(node, SgNode::Appearance(_)) { &mut shape.appearance } else { &mut shape.face_set };
                if let Some(existing) = slot {
                    return existing.index() == i;
                }
                *slot = Some(link(i));
                if is_child {
                    self.parent.insert(node, parent);
                }
                true
            }
        }
    }

    /// The reuse of a node that an earlier `TranslateToSG` made: a child of its first parent, a reference elsewhere.
    fn reuse(&mut self, node: SgNode, parent: usize) -> Option<SgNode> {
        match self.parent.get(&node).copied() {
            None => {
                if !self.add_node(parent, node, true) {
                    return None;
                }
            }
            Some(p) if p != parent => {
                if !self.add_node(parent, node, false) {
                    return None;
                }
            }
            Some(_) => {}
        }
        Some(node)
    }

    fn new_transform(&mut self, parent: Option<usize>) -> usize {
        self.scene.transforms.push(Transform::default());
        let t = self.scene.transforms.len() - 1;
        if let Some(parent) = parent {
            self.add_node(parent, SgNode::Transform(t), true);
        }
        t
    }

    fn new_shape(&mut self, parent: usize) -> usize {
        self.scene.shapes.push(Shape { appearance: None, face_set: None });
        let s = self.scene.shapes.len() - 1;
        self.add_node(parent, SgNode::Shape(s), true);
        s
    }

    /// `Destroy` of a node: its parent lets it go. The node stays in its list, unreachable.
    fn destroy(&mut self, node: SgNode) {
        let Some(parent) = self.parent.remove(&node) else {
            return;
        };
        match node {
            SgNode::Transform(i) => self.scene.transforms[parent].transforms.retain(|&l| l != Link::Child(i)),
            SgNode::Shape(i) => self.scene.transforms[parent].shapes.retain(|&l| l != Link::Child(i)),
            SgNode::Appearance(_) => self.scene.shapes[parent].appearance = None,
            SgNode::FaceSet(_) => self.scene.shapes[parent].face_set = None,
        }
    }

    /// A face set with its coordinates, coordinate index, normals and colours as children (`IFSG_FACESET` and the
    /// node wrappers that `SHAPE::CalcShape` and `WRL2BOX::TranslateToSG` fill).
    fn new_face_set(&mut self, shape: usize, coords: Vec<[f64; 3]>, index: Vec<i32>, normals: Vec<[f64; 3]>, colors: Vec<[f32; 3]>) -> SgNode {
        self.scene.coords.push(coords);
        self.scene.coord_indices.push(index);
        self.scene.normals.push(normals);
        let colors = (!colors.is_empty()).then(|| {
            self.scene.colors.push(colors);
            Link::Child(self.scene.colors.len() - 1)
        });
        self.scene.face_sets.push(FaceSet {
            coords: Some(Link::Child(self.scene.coords.len() - 1)),
            coord_index: Some(self.scene.coord_indices.len() - 1),
            normals: Some(Link::Child(self.scene.normals.len() - 1)),
            colors,
        });
        let node = SgNode::FaceSet(self.scene.face_sets.len() - 1);
        self.add_node(shape, node, true);
        node
    }

    fn translate(&mut self, node: usize, parent: usize) -> Option<SgNode> {
        match self.wrl.node_type(node) {
            NodeType::Transform => self.translate_transform(node, parent),
            NodeType::Switch => self.translate_switch(node, parent),
            NodeType::Shape => self.translate_shape(node, parent),
            NodeType::Appearance => self.translate_appearance(node, parent),
            NodeType::Material => self.translate_material(node, parent),
            NodeType::IndexedFaceSet => self.translate_face_set(node, parent),
            NodeType::Box => self.translate_box(node, parent),
            NodeType::Inline => self.translate_inline(node, parent),
            _ => None,
        }
    }

    /// `WRL2INLINE::TranslateToSG`: the scene graph of the first url, a child at its first use and a reference after.
    fn translate_inline(&mut self, node: usize, parent: usize) -> Option<SgNode> {
        let Data::Inline(url) = &self.wrl.nodes[node].data else { unreachable!("an inline node") };
        let top = SgNode::Transform(self.inline_data(url.first()?)?);
        let is_child = !self.parent.contains_key(&top);
        self.add_node(parent, top, is_child).then_some(top)
    }

    /// `WRL2BASE::GetInlineData`: each url is loaded once, without its own `Inline` nodes and with the unit conversion
    /// of this file. Environment variables in the url are not expanded.
    fn inline_data(&mut self, name: &str) -> Option<usize> {
        if name.is_empty() {
            return None;
        }
        if let Some(&top) = self.inline_models.get(name) {
            return top;
        }
        let file = match name.strip_prefix("file://") {
            Some("") => return None,
            Some(rest) => rest,
            None => name,
        };
        let path = if Path::new(file).is_relative() { self.dir.join(file) } else { Path::new(file).to_path_buf() };
        let top = super::load(&path, false, self.wrl.apply_unit_conversion).map(|scene| self.scene.graft(scene));
        self.inline_models.insert(name.to_owned(), top);
        top
    }

    fn translate_transform(&mut self, node: usize, parent: usize) -> Option<SgNode> {
        let wrl_node = &self.wrl.nodes[node];
        if wrl_node.children.is_empty() && wrl_node.refs.is_empty() {
            return None;
        }
        if let Some(sg) = self.sg_node[node] {
            return self.reuse(sg, parent);
        }
        let tx = self.new_transform(Some(parent));
        let mut test = false;
        for &child in wrl_node.children.iter().chain(&wrl_node.refs) {
            if matches!(self.wrl.node_type(child), NodeType::Shape | NodeType::Switch | NodeType::Inline | NodeType::Transform)
                && self.translate(child, tx).is_some()
            {
                test = true;
            }
        }
        if !test {
            self.destroy(SgNode::Transform(tx));
            return None;
        }
        let Data::Transform(t) = &wrl_node.data else { unreachable!("a transform node") };
        let rotation = |r: [f32; 4]| (sg_vector(f64::from(r[0]), f64::from(r[1]), f64::from(r[2])), f64::from(r[3]));
        let point = |p: [f32; 3]| [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])];
        let transform = &mut self.scene.transforms[tx];
        transform.scale = point(t.scale);
        transform.center = point(t.center);
        transform.translation = point(t.translation);
        (transform.scale_axis, transform.scale_angle) = rotation(t.scale_orientation);
        (transform.rotation_axis, transform.rotation_angle) = rotation(t.rotation);
        self.sg_node[node] = Some(SgNode::Transform(tx));
        self.sg_node[node]
    }

    fn translate_switch(&mut self, node: usize, parent: usize) -> Option<SgNode> {
        let Data::Switch { which_choice, choices } = &self.wrl.nodes[node].data else { unreachable!("a switch node") };
        if choices.is_empty() || *which_choice < 0 || *which_choice as usize >= choices.len() {
            return None;
        }
        let choice = choices[*which_choice as usize];
        match self.wrl.node_type(choice) {
            NodeType::Shape | NodeType::Switch | NodeType::Inline | NodeType::Transform => self.translate(choice, parent),
            _ => None,
        }
    }

    fn has_colors(&self, face_set: &FaceSetNode) -> bool {
        face_set.color.is_some_and(|c| matches!(&self.wrl.nodes[c].data, Data::Color(colors) if !colors.is_empty()))
    }

    fn translate_shape(&mut self, node: usize, parent: usize) -> Option<SgNode> {
        let Data::Shape { appearance, geometry } = self.wrl.nodes[node].data else { unreachable!("a shape node") };
        let geometry = geometry?;
        let vcolors = match &self.wrl.nodes[geometry].data {
            Data::LineSet { .. } | Data::PointSet { .. } => return None,
            Data::FaceSet(face_set) => self.has_colors(face_set),
            _ => false,
        };
        if appearance.is_none() && (self.wrl.node_type(geometry) != NodeType::IndexedFaceSet || !vcolors) {
            return None;
        }
        if let Some(sg) = self.sg_node[node] {
            return self.reuse(sg, parent);
        }
        let shape = self.new_shape(parent);
        let Some(geom) = self.translate(geometry, shape) else {
            self.destroy(SgNode::Shape(shape));
            return None;
        };
        if let Some(appearance) = appearance {
            if self.translate(appearance, shape).is_none() {
                self.destroy(geom);
                self.destroy(SgNode::Shape(shape));
                return None;
            }
        }
        self.sg_node[node] = Some(SgNode::Shape(shape));
        self.sg_node[node]
    }

    fn translate_appearance(&mut self, node: usize, parent: usize) -> Option<SgNode> {
        let Data::Appearance { material } = self.wrl.nodes[node].data else { unreachable!("an appearance node") };
        let material = material?;
        if let Some(sg) = self.sg_node[node] {
            return self.reuse(sg, parent);
        }
        self.sg_node[node] = self.translate(material, parent);
        self.sg_node[node]
    }

    fn translate_material(&mut self, node: usize, parent: usize) -> Option<SgNode> {
        if let Some(sg) = self.sg_node[node] {
            return self.reuse(sg, parent);
        }
        let Data::Material(m) = &self.wrl.nodes[node].data else { unreachable!("a material node") };
        let mut appearance = Appearance::default();
        let set = |field: &mut [f32; 3], value: [f32; 3]| {
            if color_in_range(value) {
                *field = value;
            }
        };
        set(&mut appearance.emissive, m.emissive_color);
        set(&mut appearance.specular, m.specular_color);
        set(&mut appearance.diffuse, m.diffuse_color);
        set(&mut appearance.ambient, m.diffuse_color.map(|c| m.ambient_intensity * c));
        if (0.0..=1.0).contains(&m.shininess) {
            appearance.shininess = m.shininess;
        }
        if (0.0..=1.0).contains(&m.transparency) {
            appearance.transparency = m.transparency;
        }
        self.scene.appearances.push(appearance);
        let sg = SgNode::Appearance(self.scene.appearances.len() - 1);
        self.add_node(parent, sg, true);
        self.sg_node[node] = Some(sg);
        Some(sg)
    }

    fn translate_face_set(&mut self, node: usize, parent: usize) -> Option<SgNode> {
        let Data::FaceSet(face_set) = &self.wrl.nodes[node].data else { unreachable!("a face set node") };
        let coords = match face_set.coord.map(|c| &self.wrl.nodes[c].data) {
            Some(Data::Coords(points)) if face_set.coord_index.len() >= 3 && points.len() >= 3 => points,
            _ => return None,
        };
        if face_set.coord_index.iter().any(|&i| i >= 0 && i as usize >= coords.len()) {
            return None;
        }
        let colors = match face_set.color.map(|c| &self.wrl.nodes[c].data) {
            Some(Data::Color(colors)) => Some(colors),
            _ => None,
        };
        let get_color = |colors: &[[f32; 3]], index: i64| {
            if index < 0 || index >= colors.len() as i64 { [0.8; 3] } else { colors[index as usize] }
        };
        let mut facets: Vec<Facet> = Vec::new();
        let mut open: Option<usize> = None;
        let mut cidx = 0usize;
        let mut pc1 = [0.0_f32; 3];
        for (i_coord, &idx) in face_set.coord_index.iter().enumerate() {
            if idx < 0 {
                if let Some(f) = open {
                    if facets[f].has_min_points() {
                        open = None;
                    } else {
                        facets[f].init();
                    }
                }
                if colors.is_some() && !face_set.color_per_vertex {
                    cidx += 1;
                }
                continue;
            }
            let f = *open.get_or_insert_with(|| {
                facets.push(Facet::default());
                facets.len() - 1
            });
            facets[f].add_vertex(coords[idx as usize], idx);
            let Some(colors) = colors else { continue };
            let (position, index_list) = if face_set.color_per_vertex { (i_coord, idx as i64) } else { (cidx, cidx as i64) };
            let tc = if face_set.color_index.is_empty() {
                get_color(colors, index_list)
            } else if position < face_set.color_index.len() {
                get_color(colors, i64::from(face_set.color_index[position]))
            } else {
                get_color(colors, i64::from(*face_set.color_index.last().expect("a colour index")))
            };
            if color_in_range(tc) {
                pc1 = tc;
            }
            facets[f].add_color(pc1);
        }
        let data = calc_shape(&mut facets, face_set.ccw, face_set.crease_limit)?;
        let point = |p: [f32; 3]| [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])];
        let coords: Vec<[f64; 3]> = data.vertices.iter().map(|&p| point(p)).collect();
        let normals = data.normals.iter().map(|n| sg_vector(f64::from(n[0]), f64::from(n[1]), f64::from(n[2]))).collect();
        let index = (0..coords.len() as i32).collect();
        Some(self.new_face_set(parent, coords, index, normals, data.colors))
    }

    fn translate_box(&mut self, node: usize, parent: usize) -> Option<SgNode> {
        let Data::Box(size) = self.wrl.nodes[node].data else { unreachable!("a box node") };
        if size.iter().any(|&s| f64::from(s) < 1e-6) {
            return None;
        }
        if let Some(sg) = self.sg_node[node] {
            return self.reuse(sg, parent);
        }
        let [x, y, z] = size.map(|s| f64::from(s / 2.0));
        let faces: [([[f64; 3]; 4], [f64; 3], bool); 6] = [
            ([[-x, -y, z], [x, -y, z], [x, y, z], [-x, y, z]], [0.0, 0.0, 1.0], true),
            ([[-x, -y, -z], [x, -y, -z], [x, y, -z], [-x, y, -z]], [0.0, 0.0, -1.0], false),
            ([[-x, -y, z], [-x, -y, -z], [x, -y, -z], [x, -y, z]], [0.0, -1.0, 0.0], true),
            ([[-x, y, z], [-x, y, -z], [x, y, -z], [x, y, z]], [0.0, 1.0, 0.0], false),
            ([[-x, -y, -z], [-x, -y, z], [-x, y, z], [-x, y, -z]], [-1.0, 0.0, 0.0], true),
            ([[x, -y, -z], [x, -y, z], [x, y, z], [x, y, -z]], [1.0, 0.0, 0.0], false),
        ];
        let (mut coords, mut normals, mut index) = (Vec::new(), Vec::new(), Vec::new());
        for (base, (corners, normal, forward)) in faces.into_iter().enumerate() {
            let base = 4 * base as i32;
            coords.extend(corners);
            normals.extend([sg_vector(normal[0], normal[1], normal[2]); 4]);
            if forward {
                index.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
            } else {
                index.extend([base, base + 2, base + 1, base, base + 3, base + 2]);
            }
        }
        let sg = self.new_face_set(parent, coords, index, normals, Vec::new());
        self.sg_node[node] = Some(sg);
        Some(sg)
    }
}

/// `WRL2BASE::TranslateToSG( nullptr )`: the model's scene graph with its top transform at `transforms[0]`, or `None`
/// when no node gives geometry. `dir` is the directory of the file, where relative `Inline` urls start.
pub fn translate(wrl: &Wrl2, dir: &Path) -> Option<Scene> {
    let base = &wrl.nodes[0];
    if base.children.is_empty() {
        return None;
    }
    let mut t = Translator {
        wrl,
        dir,
        scene: Scene::default(),
        parent: HashMap::new(),
        sg_node: vec![None; wrl.nodes.len()],
        inline_models: HashMap::new(),
    };
    let top = t.new_transform(None);
    let mut test = false;
    for &child in &base.children {
        match wrl.node_type(child) {
            NodeType::Shape => {
                let wrapper = t.new_transform(Some(top));
                if t.translate(child, wrapper).is_some() {
                    test = true;
                } else {
                    t.destroy(SgNode::Transform(wrapper));
                }
            }
            NodeType::Transform | NodeType::Switch | NodeType::Inline => {
                if t.translate(child, top).is_some() {
                    test = true;
                }
            }
            _ => {}
        }
    }
    test.then_some(t.scene)
}
