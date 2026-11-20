// Port of KiCad 10.0.8 pcbnew/exporters/step/step_pcb_model.cpp (MakeShapes, formatBBox).
// Forced by OpenCASCADE: BRepAlgoAPI_Check on a wire reports a self-interference where a contour touches or crosses itself; the chain's own self-intersection test decides it here.

use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::libeval::units::{format_g, EdaDataType, EdaUnits, PCB_IU_SCALE};
use crate::properties::units::string_from_value;

use super::arc_approx::approximate_line_chain_with_arcs;
use super::model::Solid;

fn format_bbox(chain: &ShapeLineChain) -> String {
    let bbox = chain.bbox(0);
    let mm = |value: i32| string_from_value(&PCB_IU_SCALE, EdaUnits::Mm, f64::from(value), false, EdaDataType::Distance);
    format!("x0: {}; y0: {}; x1: {}; y1: {}", mm(bbox.left()), mm(bbox.top()), mm(bbox.right()), mm(bbox.bottom()))
}

fn wire_is_valid(contour: &ShapeLineChain, z: f64, warnings: &mut Vec<String>) -> bool {
    if contour.self_intersecting_with_arcs().is_none() {
        return true;
    }
    warnings.push(format!("Wire self-interference check failed\nz: {}; bounding box: {}", format_g(z, 6), format_bbox(contour)));
    false
}

pub fn make_shapes_checked(shapes: &mut Vec<Solid>, warnings: &mut Vec<String>, polygons: &ShapePolySet, convert_to_arcs: bool, thickness: f64, z: f64) {
    let mut working = polygons.clone();
    working.simplify();
    for polygon in working.cpolygons() {
        if polygon.is_empty() {
            continue;
        }
        let mut contours: Vec<ShapeLineChain> = Vec::new();
        for (index, contour) in polygon.iter().enumerate() {
            let mut valid = false;
            if convert_to_arcs {
                let approximated = approximate_line_chain_with_arcs(contour);
                valid = wire_is_valid(&approximated, z, warnings);
            }
            if !valid {
                valid = wire_is_valid(contour, z, warnings);
            }
            if valid {
                contours.push(contour.clone());
            } else if index == 0 {
                contours.clear();
                break;
            }
        }
        if contours.is_empty() {
            continue;
        }
        shapes.push(Solid { polygons: ShapePolySet::from_polygon(&contours), z, thickness, cuts: Vec::new() });
    }
}
