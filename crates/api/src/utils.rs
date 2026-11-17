// Port of KiCad 10.0.8 common/api/api_utils.cpp and common/api/api_text_attributes.cpp, with the protobuf
// Serialize and Deserialize methods of common/eda_text.cpp and common/eda_shape.cpp.

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::polyline::{LineChain, ShapeArc};
use kelvin_engine::pcb::shape::{ArcMidData, EdaShape, FillType, PolySet, ShapeType, Stroke, StrokeColor};
use kelvin_engine::pcb::text::EdaText;
use kelvin_engine::pcb::trigo::EdaAngle;
use kelvin_engine::pcb::units::ki_round;

use prost::Message;

use crate::enums::{h_align_from_proto, h_align_to_proto, line_style_from_proto, line_style_to_proto, v_align_from_proto, v_align_to_proto};
use crate::kiapi::common::types as ct;

const KICAD_FONT_NAME: &str = "KiCad Font";

pub fn pack_kiid(id: Kiid) -> Option<ct::Kiid> {
    Some(ct::Kiid { value: id.to_string() })
}

/// `KIID( std::string )`: text that is no identifier gives a new random one.
pub fn unpack_kiid(id: Option<&ct::Kiid>) -> Kiid {
    id.and_then(|id| Kiid::parse(&id.value)).unwrap_or_else(Kiid::random)
}

pub fn pack_vector2(v: V2) -> Option<ct::Vector2> {
    Some(ct::Vector2 { x_nm: v.x as i64, y_nm: v.y as i64 })
}

/// A message that is absent reads as its default, zero, as protobuf's accessors give it.
pub fn unpack_vector2(v: Option<&ct::Vector2>) -> V2 {
    v.map_or(V2::default(), |v| V2 { x: v.x_nm as i32, y: v.y_nm as i32 })
}

pub fn pack_distance(value: i32) -> Option<ct::Distance> {
    Some(ct::Distance { value_nm: value as i64 })
}

pub fn unpack_distance(value: Option<&ct::Distance>) -> i32 {
    value.map_or(0, |d| d.value_nm as i32)
}

pub fn pack_angle(angle: EdaAngle) -> Option<ct::Angle> {
    Some(ct::Angle { value_degrees: angle.degrees() })
}

pub fn unpack_angle(angle: Option<&ct::Angle>) -> EdaAngle {
    EdaAngle(angle.map_or(0.0, |a| a.value_degrees))
}

pub fn locked_state(locked: bool) -> i32 {
    if locked { ct::LockedState::LsLocked as i32 } else { ct::LockedState::LsUnlocked as i32 }
}

pub fn is_locked(state: i32) -> bool {
    state == ct::LockedState::LsLocked as i32
}

pub fn pack_box2(position: V2, size: V2) -> ct::Box2 {
    ct::Box2 { position: pack_vector2(position), size: pack_vector2(size) }
}

pub fn pack_poly_line(chain: &LineChain) -> ct::PolyLine {
    use ct::poly_line_node::Geometry;
    let mut nodes = Vec::new();
    for vertex in 0..chain.point_count() {
        if chain.is_arc_start(vertex) {
            let arc = &chain.arcs[chain.arc_index(vertex) as usize];
            let arc = ct::ArcStartMidEnd { start: pack_vector2(arc.start), mid: pack_vector2(arc.mid), end: pack_vector2(arc.end) };
            nodes.push(ct::PolyLineNode { geometry: Some(Geometry::Arc(arc)) });
        } else if !chain.is_arc_segment(vertex) {
            nodes.push(ct::PolyLineNode { geometry: pack_vector2(chain.points[vertex]).map(Geometry::Point) });
        }
    }
    ct::PolyLine { nodes, closed: chain.closed }
}

pub fn unpack_poly_line(input: &ct::PolyLine) -> LineChain {
    use ct::poly_line_node::Geometry;
    let mut chain = LineChain::default();
    for node in &input.nodes {
        match &node.geometry {
            Some(Geometry::Point(point)) => chain.append(unpack_vector2(Some(point))),
            Some(Geometry::Arc(arc)) => chain.append_arc(ShapeArc::new(
                unpack_vector2(arc.start.as_ref()),
                unpack_vector2(arc.mid.as_ref()),
                unpack_vector2(arc.end.as_ref()),
            )),
            None => {}
        }
    }
    chain.set_closed(input.closed);
    chain
}

pub fn pack_poly_set(poly: &PolySet) -> ct::PolySet {
    let polygons = poly
        .iter()
        .filter(|polygon| !polygon.is_empty())
        .map(|polygon| ct::PolygonWithHoles {
            outline: Some(pack_poly_line(&polygon[0])),
            holes: polygon[1..].iter().map(pack_poly_line).collect(),
        })
        .collect();
    ct::PolySet { polygons }
}

pub fn unpack_poly_set(input: &ct::PolySet) -> PolySet {
    input
        .polygons
        .iter()
        .map(|polygon| {
            let mut chains = vec![unpack_poly_line(&polygon.outline.clone().unwrap_or_default())];
            chains.extend(polygon.holes.iter().map(unpack_poly_line));
            chains
        })
        .collect()
}

/// `PackColor` of a stroke colour, whose components the model keeps as the integers of the file.
pub fn pack_stroke_color(color: StrokeColor) -> ct::Color {
    ct::Color { r: color.r as f64 / 255.0, g: color.g as f64 / 255.0, b: color.b as f64 / 255.0, a: color.a }
}

/// `UnpackColor`, then the rounding of the file writer.
pub fn unpack_stroke_color(color: &ct::Color) -> StrokeColor {
    let component = |value: f64| ki_round(value.clamp(0.0, 1.0) * 255.0);
    StrokeColor { r: component(color.r), g: component(color.g), b: component(color.b), a: color.a.clamp(0.0, 1.0) }
}

pub fn pack_stroke(stroke: &Stroke) -> ct::StrokeAttributes {
    ct::StrokeAttributes {
        width: pack_distance(stroke.width),
        style: line_style_to_proto(stroke.style) as i32,
        color: (!stroke.color.is_unspecified()).then(|| pack_stroke_color(stroke.color)),
    }
}

pub fn unpack_stroke(stroke: &mut Stroke, input: &ct::StrokeAttributes) {
    stroke.width = unpack_distance(input.width.as_ref());
    stroke.style = line_style_from_proto(input.style());
    stroke.color = input.color.as_ref().map_or(StrokeColor::default(), unpack_stroke_color);
}

/// `PackTextAttributes`. The model's stroke font has no name, as KiCad's null font pointer has none.
pub fn pack_text_attributes(text: &EdaText) -> ct::TextAttributes {
    ct::TextAttributes {
        font_name: text.font_name.clone(),
        horizontal_alignment: h_align_to_proto(text.h_align) as i32,
        vertical_alignment: v_align_to_proto(text.v_align) as i32,
        angle: pack_angle(text.angle),
        line_spacing: text.line_spacing,
        stroke_width: pack_distance(text.stroke_width),
        italic: text.italic,
        bold: text.bold,
        underlined: false,
        visible: false,
        mirrored: text.mirrored,
        multiline: text.multiline,
        keep_upright: text.keep_upright,
        size: pack_vector2(text.size),
    }
}

/// `UnpackTextAttributes`. A font name that `FONT::GetFont` resolves to the stroke font selects the model's default.
pub fn unpack_text_attributes(text: &mut EdaText, input: &ct::TextAttributes) {
    text.bold = input.bold;
    text.italic = input.italic;
    text.mirrored = input.mirrored;
    text.multiline = input.multiline;
    text.keep_upright = input.keep_upright;
    text.size = unpack_vector2(input.size.as_ref());
    if !input.font_name.is_empty() {
        text.font_name = if input.font_name.starts_with(KICAD_FONT_NAME) { String::new() } else { input.font_name.clone() };
    }
    text.angle = unpack_angle(input.angle.as_ref());
    text.line_spacing = input.line_spacing;
    text.stroke_width = unpack_distance(input.stroke_width.as_ref());
    text.h_align = h_align_from_proto(input.horizontal_alignment());
    text.v_align = v_align_from_proto(input.vertical_alignment());
}

/// `EDA_TEXT::Serialize`.
pub fn pack_text(text: &EdaText) -> ct::Text {
    let mut attributes = pack_text_attributes(text);
    attributes.visible = true;
    ct::Text {
        position: pack_vector2(text.pos),
        attributes: Some(attributes),
        text: text.text.clone(),
        hyperlink: text.hyperlink.clone(),
    }
}

/// `EDA_TEXT::Deserialize`.
pub fn unpack_text(text: &mut EdaText, input: &ct::Text) {
    text.text = input.text.clone();
    text.hyperlink = input.hyperlink.clone();
    text.pos = unpack_vector2(input.position.as_ref());
    if let Some(attributes) = &input.attributes {
        unpack_text_attributes(text, attributes);
    }
}

/// `EDA_SHAPE::Serialize`.
pub fn pack_shape(shape: &EdaShape) -> ct::GraphicShape {
    use ct::graphic_shape::Geometry;
    let fill_type = if shape.fill == FillType::FilledShape { ct::GraphicFillType::GftFilled } else { ct::GraphicFillType::GftUnfilled };
    let attributes = ct::GraphicAttributes {
        stroke: Some(pack_stroke(&shape.stroke)),
        fill: Some(ct::GraphicFillAttributes { fill_type: fill_type as i32, color: None }),
    };
    let geometry = match shape.shape {
        ShapeType::Segment => Geometry::Segment(ct::GraphicSegmentAttributes { start: pack_vector2(shape.start), end: pack_vector2(shape.end) }),
        ShapeType::Rectangle => Geometry::Rectangle(ct::GraphicRectangleAttributes {
            top_left: pack_vector2(shape.start),
            bottom_right: pack_vector2(shape.end),
            corner_radius: pack_distance(shape.corner_radius),
        }),
        ShapeType::Arc => Geometry::Arc(ct::GraphicArcAttributes {
            start: pack_vector2(shape.start),
            mid: pack_vector2(shape.arc_mid()),
            end: pack_vector2(shape.end),
        }),
        ShapeType::Circle => Geometry::Circle(ct::GraphicCircleAttributes { center: pack_vector2(shape.start), radius_point: pack_vector2(shape.end) }),
        ShapeType::Poly => Geometry::Polygon(pack_poly_set(&shape.poly)),
        ShapeType::Bezier => Geometry::Bezier(ct::GraphicBezierAttributes {
            start: pack_vector2(shape.start),
            control1: pack_vector2(shape.bezier_c1),
            control2: pack_vector2(shape.bezier_c2),
            end: pack_vector2(shape.end),
        }),
    };
    ct::GraphicShape { attributes: Some(attributes), geometry: Some(geometry) }
}

/// `EDA_SHAPE::Deserialize`: the geometry starts from zero, so that equal messages give equal shapes. A message
/// without geometry keeps the shape's kind.
pub fn unpack_shape(shape: &mut EdaShape, input: &ct::GraphicShape) {
    use ct::graphic_shape::Geometry;
    shape.start = V2::default();
    shape.end = V2::default();
    shape.arc_center = V2::default();
    shape.arc_mid_data = ArcMidData::default();
    shape.bezier_c1 = V2::default();
    shape.bezier_c2 = V2::default();
    shape.proxy_item = false;
    let attributes = input.attributes.clone().unwrap_or_default();
    let filled = attributes.fill.as_ref().is_some_and(|fill| fill.fill_type() == ct::GraphicFillType::GftFilled);
    shape.fill = if filled { FillType::FilledShape } else { FillType::NoFill };
    unpack_stroke(&mut shape.stroke, &attributes.stroke.unwrap_or_default());
    match &input.geometry {
        Some(Geometry::Segment(segment)) => {
            shape.shape = ShapeType::Segment;
            shape.start = unpack_vector2(segment.start.as_ref());
            shape.end = unpack_vector2(segment.end.as_ref());
        }
        Some(Geometry::Rectangle(rectangle)) => {
            shape.shape = ShapeType::Rectangle;
            shape.start = unpack_vector2(rectangle.top_left.as_ref());
            shape.end = unpack_vector2(rectangle.bottom_right.as_ref());
            shape.set_corner_radius(unpack_distance(rectangle.corner_radius.as_ref()));
        }
        Some(Geometry::Arc(arc)) => {
            shape.shape = ShapeType::Arc;
            shape.set_arc_geometry(unpack_vector2(arc.start.as_ref()), unpack_vector2(arc.mid.as_ref()), unpack_vector2(arc.end.as_ref()));
        }
        Some(Geometry::Circle(circle)) => {
            shape.shape = ShapeType::Circle;
            shape.start = unpack_vector2(circle.center.as_ref());
            shape.end = unpack_vector2(circle.radius_point.as_ref());
        }
        Some(Geometry::Polygon(polygon)) => {
            shape.shape = ShapeType::Poly;
            shape.poly = unpack_poly_set(polygon);
        }
        Some(Geometry::Bezier(bezier)) => {
            shape.shape = ShapeType::Bezier;
            shape.start = unpack_vector2(bezier.start.as_ref());
            shape.bezier_c1 = unpack_vector2(bezier.control1.as_ref());
            shape.bezier_c2 = unpack_vector2(bezier.control2.as_ref());
            shape.end = unpack_vector2(bezier.end.as_ref());
        }
        None => {}
    }
}

/// `google::protobuf::Any::PackFrom`.
pub fn pack_any<M: prost::Name>(msg: &M) -> prost_types::Any {
    prost_types::Any { type_url: M::type_url(), value: msg.encode_to_vec() }
}

/// `google::protobuf::Any::UnpackTo`: the type name after the last `/` of the URL must match the message's.
pub fn unpack_any<M: prost::Name + Default>(any: &prost_types::Any) -> Option<M> {
    let name = any.type_url.rsplit_once('/').map_or(any.type_url.as_str(), |(_, name)| name);
    if name != M::full_name() {
        return None;
    }
    M::decode(any.value.as_slice()).ok()
}
