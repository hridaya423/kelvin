// Port of KiCad 10.0.8 qa/tests/eeschema/test_schematic_clipboard_export.cpp (SchematicClipboardExport): the items of the
// fixture are built as the model structs and the cases check what the fixture creates.

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::sch::common::{Color, LineStyle, Stroke};
use crate::sch::format::mils_to_iu;
use crate::sch::items::{BusEntry, Junction, Line, LineLayer, NoConnect};
use crate::sch::label::{Label, LabelKind};
use crate::sch::screen::SchItem;
use crate::sch::shape::{Shape, ShapeKind};
use crate::sch::text::Text;

fn mils(value: i32) -> i32 {
    mils_to_iu(f64::from(value))
}

fn point(x: i32, y: i32) -> V2 {
    V2::new(mils(x), mils(y))
}

fn line(layer: LineLayer, x1: i32, y1: i32, x2: i32, y2: i32) -> Line {
    Line { layer, start: point(x1, y1), end: point(x2, y2), stroke: Stroke::new(0, LineStyle::Default), uuid: Kiid::random() }
}

fn wire(x1: i32, y1: i32, x2: i32, y2: i32) -> Line {
    line(LineLayer::Wire, x1, y1, x2, y2)
}

fn bus(x1: i32, y1: i32, x2: i32, y2: i32) -> Line {
    line(LineLayer::Bus, x1, y1, x2, y2)
}

fn junction(x: i32, y: i32) -> Junction {
    Junction { position: point(x, y), diameter: 0, color: Color::default(), uuid: Kiid::random() }
}

fn no_connect(x: i32, y: i32) -> NoConnect {
    NoConnect { position: point(x, y), uuid: Kiid::random() }
}

fn bus_entry(x: i32, y: i32) -> BusEntry {
    BusEntry { position: point(x, y), ..BusEntry::new() }
}

fn text(x: i32, y: i32, content: &str) -> Text {
    let mut text = Text::new(Kiid::random());
    text.text.text = content.to_string();
    text.text.pos = point(x, y);
    text.text.size = point(50, 50);
    text
}

fn label(kind: LabelKind, x: i32, y: i32, content: &str) -> Label {
    let mut label = Label::new(kind);
    label.text.text = content.to_string();
    label.text.pos = point(x, y);
    label
}

fn stroked(mut shape: Shape) -> Shape {
    shape.stroke = Stroke::new(mils(10), LineStyle::Solid);
    shape
}

fn rectangle(x1: i32, y1: i32, x2: i32, y2: i32) -> Shape {
    let mut shape = stroked(Shape::new(ShapeKind::Rectangle, Kiid::random()));
    shape.start = point(x1, y1);
    shape.end = point(x2, y2);
    shape
}

fn circle(cx: i32, cy: i32, radius: i32) -> Shape {
    let mut shape = stroked(Shape::new(ShapeKind::Circle, Kiid::random()));
    shape.start = point(cx, cy);
    shape.end = point(cx + radius, cy);
    shape
}

fn polyline(points: &[(i32, i32)]) -> Shape {
    let mut shape = stroked(Shape::new(ShapeKind::Poly, Kiid::random()));
    shape.points = points.iter().map(|&(x, y)| point(x, y)).collect();
    shape
}

fn is_wire(line: &Line) -> bool {
    line.layer == LineLayer::Wire
}

fn is_bus(line: &Line) -> bool {
    line.layer == LineLayer::Bus
}

#[test]
fn element_creation_wires() {
    let wire = wire(0, 0, 100, 0);
    assert!(is_wire(&wire));
    assert_eq!(wire.start.x, mils(0));
    assert_eq!(wire.end.x, mils(100));
}

#[test]
fn element_creation_buses() {
    assert!(is_bus(&bus(0, 0, 0, 100)));
}

#[test]
fn element_creation_junctions() {
    let junction = junction(50, 50);
    assert_eq!(junction.position.x, mils(50));
    assert_eq!(junction.position.y, mils(50));
}

#[test]
fn element_creation_no_connect() {
    assert!(matches!(SchItem::NoConnect(no_connect(100, 100)), SchItem::NoConnect(_)));
}

#[test]
fn element_creation_bus_entry() {
    assert!(matches!(SchItem::BusEntry(bus_entry(150, 150)), SchItem::BusEntry(_)));
}

#[test]
fn element_creation_text() {
    assert_eq!(text(200, 200, "Test Text").text.text, "Test Text");
}

#[test]
fn element_creation_labels() {
    let items = [
        SchItem::Label(label(LabelKind::Local, 0, 0, "NET1")),
        SchItem::Label(label(LabelKind::Global, 100, 0, "VCC")),
        SchItem::Label(label(LabelKind::Hierarchical, 200, 0, "DATA_IN")),
    ];
    let kinds: Vec<LabelKind> = items.iter().map(|item| match item {
        SchItem::Label(label) => label.kind,
        _ => unreachable!("every item is a label"),
    }).collect();
    assert_eq!(kinds, [LabelKind::Local, LabelKind::Global, LabelKind::Hierarchical]);
}

#[test]
fn element_creation_shapes() {
    assert_eq!(rectangle(0, 0, 100, 100).kind, ShapeKind::Rectangle);
    assert_eq!(circle(200, 50, 50).kind, ShapeKind::Circle);
    assert_eq!(polyline(&[(300, 0), (350, 50), (300, 100)]).kind, ShapeKind::Poly);
}

#[test]
fn wire_endpoints() {
    let (wire1, wire2) = (wire(0, 0, 100, 0), wire(0, 0, 0, 100));
    assert_eq!(wire1.start.x, mils(0));
    assert_eq!(wire1.end.x, mils(100));
    assert_eq!(wire2.start.y, mils(0));
    assert_eq!(wire2.end.y, mils(100));
}

#[test]
fn mixed_elements_positions() {
    let (wire, junction, text) = (wire(0, 0, 100, 0), junction(100, 0), text(150, 0, "Label"));
    assert_eq!(wire.end.x, mils(100));
    assert_eq!(junction.position.x, mils(100));
    assert_eq!(text.text.pos.x, mils(150));
}

#[test]
fn rectangle_dimensions() {
    let rectangle = rectangle(-50, -50, 50, 50);
    assert_eq!(rectangle.start.x, mils(-50));
    assert_eq!(rectangle.start.y, mils(-50));
    assert_eq!(rectangle.end.x, mils(50));
    assert_eq!(rectangle.end.y, mils(50));
}

#[test]
fn circle_creation() {
    let radius = 100;
    let circle = circle(0, 0, radius);
    assert_eq!(circle.start.x, mils(0));
    assert_eq!(circle.start.y, mils(0));
    assert_eq!(circle.end.x, mils(radius));
}

fn alpha(white: [i32; 3], black: [i32; 3]) -> i32 {
    255 - ((white[0] - black[0]) + (white[1] - black[1]) + (white[2] - black[2])) / 3
}

#[test]
fn png_export_alpha_computation_opaque() {
    assert_eq!(alpha([128, 128, 128], [128, 128, 128]), 255);
}

#[test]
fn png_export_alpha_computation_transparent() {
    assert_eq!(alpha([255, 255, 255], [0, 0, 0]), 0);
}

#[test]
fn complex_schematic_multiple_layers() {
    let (wire1, wire2) = (wire(0, 0, 200, 0), wire(200, 0, 200, 100));
    let junction = junction(200, 0);
    let bus = bus(0, 200, 300, 200);
    let bus_entry = bus_entry(150, 200);
    let local_label = label(LabelKind::Local, 50, -20, "NET_A");
    let global_label = label(LabelKind::Global, 250, 50, "VCC");
    let text = text(100, 300, "Note: Power section");
    let rectangle = rectangle(-50, -50, 350, 350);
    let items = vec![
        SchItem::Line(wire1.clone()),
        SchItem::Line(wire2.clone()),
        SchItem::Junction(junction),
        SchItem::Line(bus.clone()),
        SchItem::BusEntry(bus_entry),
        SchItem::Label(local_label.clone()),
        SchItem::Label(global_label.clone()),
        SchItem::Text(text),
        SchItem::Shape(rectangle.clone()),
    ];
    assert_eq!(items.len(), 9);
    assert!(is_wire(&wire1) && is_wire(&wire2) && is_bus(&bus));
    assert!(matches!(items[2], SchItem::Junction(_)) && matches!(items[4], SchItem::BusEntry(_)));
    assert_eq!((local_label.kind, global_label.kind), (LabelKind::Local, LabelKind::Global));
    assert!(matches!(items[7], SchItem::Text(_)));
    assert_eq!(rectangle.kind, ShapeKind::Rectangle);
}
