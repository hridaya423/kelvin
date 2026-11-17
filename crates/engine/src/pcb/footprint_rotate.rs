// Port of KiCad 10.0.8 pcbnew/footprint.cpp (SetOrientation) with the Rotate methods of pcbnew/pcb_shape.cpp,
// pcbnew/pcb_text.cpp, pcbnew/pad.cpp, pcbnew/zone.cpp and pcbnew/pcb_point.h.

use super::footprint::Footprint;
use super::item::Drawing;
use super::trigo::{rotate_point_about, EdaAngle};

/// `FOOTPRINT::SetOrientation`. `false`, with the footprint unchanged, when the orientation changes and the footprint
/// has a graphic whose rotation is not ported: a text box, target, image, table or barcode.
pub fn set_footprint_orientation(footprint: &mut Footprint, angle: EdaAngle) -> bool {
    let change = angle - footprint.orient;
    if change.degrees() != 0.0 && footprint.drawings.iter().any(|d| !matches!(d, Drawing::Shape(_) | Drawing::Text(_) | Drawing::Dimension(_))) {
        return false;
    }
    footprint.orient = angle;
    footprint.orient.normalize180();
    let centre = footprint.pos;
    for field in &mut footprint.fields {
        field.text.rotate(centre, change);
    }
    for pad in &mut footprint.pads {
        pad.rotate(centre, change);
    }
    for zone in &mut footprint.zones {
        for chain in &mut zone.outline {
            chain.rotate(change, centre);
        }
        for fill in zone.fills.values_mut() {
            for chain in &mut fill.outlines {
                chain.rotate(change, centre);
            }
        }
    }
    for drawing in &mut footprint.drawings {
        match drawing {
            Drawing::Shape(shape) => shape.base.rotate(centre, change),
            Drawing::Text(text) => text.rotate(centre, change),
            Drawing::Dimension(dimension) => dimension.rotate(centre, change),
            _ => {}
        }
    }
    for point in &mut footprint.points {
        point.pos = rotate_point_about(point.pos, centre, change);
    }
    true
}
