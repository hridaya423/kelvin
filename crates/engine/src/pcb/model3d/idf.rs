// Port of KiCad 10.0.8 plugins/3d/idf/s3d_plugin_idf.cpp: `Load` of a component outline file (`loadIDFOutline`) with
// getColor, addOutline, getOutlineModel, addSegment and vrmlToSG.

use std::path::Path;

use super::idf_outlines::{read_component_outline, CompOutline};
use super::sg::{calc_tri_norm, Appearance, FaceSet, Link, Scene, Shape, Transform};
use crate::pcb::export::idf_common::{IdfOutline, IdfSegment};
use crate::pcb::export::vrml::vrml_layer::VrmlLayer;

const NCOLORS: i32 = 6;

/// The specular and diffuse colours of the palette entries 1 to `NCOLORS`: magenta, red, orange, yellow, blue and
/// violet.
const PALETTE: [([f32; 3], [f32; 3]); NCOLORS as usize] = [
    ([0.8, 0.0, 0.8], [0.6, 0.0, 0.6]),
    ([0.69, 0.14, 0.14], [0.69, 0.14, 0.14]),
    ([1.0, 0.44, 0.0], [1.0, 0.44, 0.0]),
    ([0.93, 0.94, 0.16], [0.93, 0.94, 0.16]),
    ([0.1, 0.11, 0.88], [0.1, 0.11, 0.88]),
    ([0.32, 0.07, 0.64], [0.32, 0.07, 0.64]),
];

/// `getColor( shape, -1 )`: the palette entry of `next`, the plugin's static counter, which then moves on to the next
/// entry.
fn get_color(next: &mut i32) -> Appearance {
    let (specular, diffuse) = PALETTE[(*next - 1) as usize];
    *next += 1;
    if *next > NCOLORS {
        *next = 1;
    }
    Appearance { specular, diffuse, shininess: 0.3, ..Appearance::default() }
}

fn add_segment(model: &mut VrmlLayer, seg: &IdfSegment, icont: usize, iseg: usize) -> bool {
    if seg.angle != 0.0 {
        if seg.is_circle() {
            if iseg != 0 {
                return false;
            }
            model.append_circle(seg.center.x, seg.center.y, seg.radius, icont, false);
            return true;
        }
        model.append_arc(seg.center.x, seg.center.y, seg.radius, seg.offset_angle, seg.angle, icont);
        return true;
    }
    model.add_vertex(icont, seg.start_point.x, seg.start_point.y);
    true
}

fn get_outline_model(model: &mut VrmlLayer, items: &[IdfOutline]) -> bool {
    if items.is_empty() {
        return false;
    }
    for contour in items {
        let nvcont = model.new_contour(false);
        if contour.outline.is_empty() {
            return false;
        }
        for (iseg, seg) in contour.outline.iter().enumerate() {
            if !add_segment(model, seg, nvcont, iseg) {
                return false;
            }
        }
    }
    true
}

/// `vrmlToSG`: one shape for the top and bottom planes with their normals, and one for the walls with a normal per
/// triangle, both with the next palette colour.
fn vrml_to_sg(vpcb: &mut VrmlLayer, next_color: &mut i32, top: f64, bottom: f64) -> Option<Scene> {
    vpcb.tesselate(None, false);
    let (top, bottom) = if top < bottom { (bottom, top) } else { (top, bottom) };
    let triangles = vpcb.get_3d_triangles(None, top, bottom)?;
    if triangles.plane.len() % 3 != 0 || triangles.side.len() % 3 != 0 {
        return None;
    }
    let vlist: Vec<[f64; 3]> = triangles.vertices.chunks_exact(3).map(|v| [v[0], v[1], v[2]]).collect();
    let half = vlist.len() / 2;
    let plane_normals: Vec<[f64; 3]> = std::iter::repeat_n([0.0, 0.0, 1.0], half).chain(std::iter::repeat_n([0.0, 0.0, -1.0], half)).collect();
    let mut side_coords = Vec::with_capacity(triangles.side.len());
    let mut side_normals = Vec::with_capacity(triangles.side.len());
    for triangle in triangles.side.chunks_exact(3) {
        let [p1, p2, p3] = [0, 1, 2].map(|k| vlist[triangle[k] as usize]);
        side_coords.extend([p1, p2, p3]);
        side_normals.extend([calc_tri_norm(p1, p2, p3); 3]);
    }
    let side_index: Vec<i32> = (0..side_coords.len() as i32).collect();
    let appearance = get_color(next_color);
    Some(Scene {
        transforms: vec![Transform { shapes: vec![Link::Child(0), Link::Child(1)], ..Transform::default() }],
        shapes: vec![
            Shape { appearance: Some(Link::Child(0)), face_set: Some(Link::Child(0)) },
            Shape { appearance: Some(Link::Ref(0)), face_set: Some(Link::Child(1)) },
        ],
        appearances: vec![appearance],
        face_sets: vec![
            FaceSet { coords: Some(Link::Child(0)), coord_index: Some(0), normals: Some(Link::Child(0)), colors: None },
            FaceSet { coords: Some(Link::Child(1)), coord_index: Some(1), normals: Some(Link::Child(1)), colors: None },
        ],
        coords: vec![vlist, side_coords],
        coord_indices: vec![triangles.plane, side_index],
        normals: vec![plane_normals, side_normals],
        colors: Vec::new(),
    })
}

/// `addOutline`: the loops extruded from 0 to the outline's height, which may be negative.
fn add_outline(outline: &CompOutline, next_color: &mut i32) -> Option<Scene> {
    let mut vpcb = VrmlLayer::new();
    if !get_outline_model(&mut vpcb, &outline.outlines) {
        return None;
    }
    vpcb.ensure_winding(0, false);
    let (mut top, mut bot) = (outline.thickness, 0.0);
    if top < bot {
        bot = top;
        top = 0.0;
    }
    vrml_to_sg(&mut vpcb, next_color, top, bot)
}

/// `loadIDFOutline`: no model for a file that does not read.
pub fn load_idf_outline(path: &Path, next_color: &mut i32) -> Option<Scene> {
    let bytes = std::fs::read(path).ok()?;
    let outline = read_component_outline(&String::from_utf8_lossy(&bytes)).ok()?;
    add_outline(&outline, next_color)
}
