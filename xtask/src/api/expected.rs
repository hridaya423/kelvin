// Port of KiCad 10.0.8 the protobuf Deserialize methods of pcbnew (zone.cpp, footprint.cpp, pcb_shape.cpp,
// pcb_textbox.cpp, padstack.cpp) and common/api/api_utils.cpp, as the board that they give back: the expected side of
// `api-compare`.

use kelvin_engine::geom::V2;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::footprint::Footprint;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::layer::F_CU;
use kelvin_engine::pcb::padstack::{CopperLayerProps, PadShape};
use kelvin_engine::pcb::polyline::{LineChain, ShapeArc};
use kelvin_engine::pcb::shape::{poly_set_vertices, EdaShape, ShapeType};
use kelvin_engine::pcb::textbox::TextBox;
use kelvin_engine::pcb::zone::Zone;

/// The board as KiCad's unpack of each item gives it back:
/// - `UnpackPolyLine` builds each chain again: `Append` drops a point that repeats the one before, an arc is
///   approximated again from its start, mid and end, and `SetClosed` merges a last point that repeats the first.
/// - `SetArcGeometry` takes the arc centre from the start, `GetArcMid` and the end, so the centre that a footprint's
///   rotation rounded is computed again.
/// - A shape's or a zone's orphaned net (-1) packs as the name "", which `FindNet` gives as the unconnected net 0
///   (`PCB_SHAPE::operator==` does not compare nets).
/// - `PCB_TEXTBOX::Serialize` does not pack the stroke, so a text box and a table cell keep the stroke of a new one.
///   It packs a polygon as its first corner and its end, and `Deserialize` makes a rectangle of them.
/// - `ZONE::Deserialize` does not read the lock, and reads the copper settings only for a copper zone, so a rule area
///   keeps those of a new zone. A zone that a footprint holds starts as a rule area (`ZONE::ZONE`). The islands of
///   the fill and the hatch smoothing level are not packed, and a zone that is not filled is unfilled (`UnFill`).
/// - `FOOTPRINT::Serialize` splits each net tie group at commas and white space, and `Deserialize` joins the pad
///   numbers with ", ". `FOOTPRINT::Deserialize` does not read the component classes, the groups or the file format
///   version at load, and `PackEmbeddedFiles` leaves out a file without data.
/// - `PADSTACK::Serialize` packs the shape and the custom shapes of each copper layer, the zone settings of the
///   default layer only, and the trapezoid delta of a trapezoid only. `PCB_SHAPE::Serialize` does not pack the proxy
///   flag of a custom shape.
///
/// One difference is Kelvin's: prost does not encode a double that equals 0.0, so a -0.0 of a 3D model comes back
/// as 0.0, where KiCad's protobuf keeps the sign.
pub fn deserialized(board: &Board) -> Board {
    let mut board = board.clone();
    board.drawings.iter_mut().for_each(deserialized_drawing);
    board.zones.iter_mut().for_each(|zone| deserialized_zone(zone, false));
    for footprint in &mut board.footprints {
        footprint.drawings.iter_mut().for_each(deserialized_drawing);
        footprint.zones.iter_mut().for_each(|zone| deserialized_zone(zone, true));
        for group in &mut footprint.net_tie_pad_groups {
            *group = group.split([',', ' ', '\t', '\r', '\n']).filter(|pad| !pad.is_empty()).collect::<Vec<_>>().join(", ");
        }
        footprint.component_classes.clear();
        footprint.groups.clear();
        footprint.file_format_version_at_load = 0;
        footprint.embedded_files.retain(|_, file| !file.compressed_encoded_data.is_empty());
        for (layer, props) in footprint.pads.iter_mut().flat_map(|pad| pad.padstack.copper_props.iter_mut()) {
            if *layer != F_CU {
                *props = CopperLayerProps { shape: props.shape.clone(), custom_shapes: std::mem::take(&mut props.custom_shapes), ..CopperLayerProps::default() };
            }
            if props.shape.shape != PadShape::Trapezoid {
                props.shape.trapezoid_delta_size = V2::default();
            }
            for primitive in &mut props.custom_shapes {
                primitive.proxy = false;
                primitive.shape.net = primitive.shape.net.max(0);
                deserialized_shape(&mut primitive.shape.base);
            }
        }
        for value in footprint.models.iter_mut().flat_map(|model| model.offset.iter_mut().chain(&mut model.rotation).chain(&mut model.scale)) {
            if *value == 0.0 {
                *value = 0.0;
            }
        }
    }
    board
}

fn deserialized_drawing(drawing: &mut Drawing) {
    match drawing {
        Drawing::Shape(shape) => {
            shape.net = shape.net.max(0);
            deserialized_shape(&mut shape.base);
        }
        Drawing::TextBox(textbox) => deserialized_text_box(textbox),
        Drawing::Table(table) => table.cells.iter_mut().for_each(|cell| deserialized_text_box(&mut cell.textbox)),
        _ => {}
    }
}

fn deserialized_text_box(textbox: &mut TextBox) {
    let shape = &mut textbox.shape;
    shape.stroke = TextBox::default().shape.stroke;
    if shape.shape == ShapeType::Poly {
        shape.start = poly_set_vertices(&shape.poly).next().unwrap_or_default();
        shape.shape = ShapeType::Rectangle;
        shape.poly.clear();
    }
}

fn deserialized_shape(shape: &mut EdaShape) {
    shape.poly.iter_mut().flatten().for_each(deserialized_chain);
    if shape.shape == ShapeType::Arc {
        shape.set_arc_geometry(shape.start, shape.arc_mid(), shape.end);
    }
}

fn deserialized_zone(zone: &mut Zone, in_footprint: bool) {
    zone.locked = false;
    zone.net = zone.net.max(0);
    zone.is_rule_area |= in_footprint;
    zone.hatch_smoothing_level = Zone::new().hatch_smoothing_level;
    zone.outline.iter_mut().for_each(deserialized_chain);
    if !zone.is_filled {
        zone.fills.clear();
    }
    for fill in zone.fills.values_mut() {
        fill.outlines.iter_mut().for_each(deserialized_chain);
        fill.islands.clear();
    }
    if zone.is_rule_area {
        let new = Zone::new();
        *zone = Zone {
            pad_connection: new.pad_connection,
            thermal_spoke_width: new.thermal_spoke_width,
            thermal_gap: new.thermal_gap,
            clearance: new.clearance,
            min_thickness: new.min_thickness,
            island_removal_mode: new.island_removal_mode,
            min_island_area: new.min_island_area,
            fill_mode: new.fill_mode,
            corner_smoothing: new.corner_smoothing,
            corner_radius: new.corner_radius,
            hatch_thickness: new.hatch_thickness,
            hatch_gap: new.hatch_gap,
            hatch_orientation: new.hatch_orientation,
            hatch_smoothing_value: new.hatch_smoothing_value,
            hatch_hole_min_area: new.hatch_hole_min_area,
            hatch_border_algorithm: new.hatch_border_algorithm,
            teardrop_type: new.teardrop_type,
            layer_properties: new.layer_properties,
            ..zone.clone()
        };
    }
}

fn deserialized_chain(chain: &mut LineChain) {
    let mut new = LineChain::default();
    for vertex in 0..chain.point_count() {
        if chain.is_arc_start(vertex) {
            let arc = &chain.arcs[chain.arc_index(vertex) as usize];
            new.append_arc(ShapeArc::new(arc.start, arc.mid, arc.end));
        } else if !chain.is_arc_segment(vertex) {
            new.append(chain.points[vertex]);
        }
    }
    new.set_closed(chain.closed);
    *chain = new;
}

/// The text render caches, which no message packs, cleared.
pub fn without_render_caches(drawing: &Drawing) -> Drawing {
    let mut drawing = drawing.clone();
    match &mut drawing {
        Drawing::Text(text) => text.base.render_cache = None,
        Drawing::Dimension(dimension) => dimension.text.base.render_cache = None,
        Drawing::TextBox(textbox) => textbox.text.render_cache = None,
        Drawing::Table(table) => table.cells.iter_mut().for_each(|cell| cell.textbox.text.render_cache = None),
        _ => {}
    }
    drawing
}

pub fn footprint_without_render_caches(footprint: &Footprint) -> Footprint {
    let mut footprint = footprint.clone();
    footprint.fields.iter_mut().for_each(|field| field.text.base.render_cache = None);
    footprint.drawings = footprint.drawings.iter().map(without_render_caches).collect();
    footprint
}
