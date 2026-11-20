use super::buffer::ImportedShape;
use super::nanosvg::parse;
use super::pcb::PcbImporter;
use super::{import_svg, svg};
use crate::pcb::layer::DWGS_USER;
use crate::pcb::shape::{FillType, ShapeType};

fn import(svg: &[u8], scale: f64) -> PcbImporter {
    let mut importer = PcbImporter::new(DWGS_USER);
    importer.line_width_mm = 0.0;
    import_svg(svg, scale, &mut importer);
    importer
}

fn near(a: i32, b: i32) -> bool {
    (a - b).abs() <= 5
}

#[test]
fn a_filled_rectangle_becomes_one_filled_polygon_in_nanometres() {
    let importer = import(br##"<svg width="10mm" height="10mm" viewBox="0 0 10 10"><rect x="2" y="3" width="4" height="5" fill="#ff0000"/></svg>"##, 1.0);
    assert_eq!(importer.items.len(), 1);
    let shape = importer.shapes()[0];
    assert_eq!((shape.base.shape, shape.base.fill, shape.layer), (ShapeType::Poly, FillType::FilledShape, DWGS_USER));
    let points: Vec<_> = shape.base.poly[0][0].points.iter().collect();
    assert!(points.iter().all(|p| near(p.x, 2_000_000) || near(p.x, 6_000_000)), "{points:?}");
    assert!(points.iter().all(|p| near(p.y, 3_000_000) || near(p.y, 8_000_000)), "{points:?}");
    assert!(points.iter().any(|p| near(p.x, 6_000_000) && near(p.y, 8_000_000)));
}

#[test]
fn the_scale_multiplies_the_coordinates_and_the_stroke_width() {
    let svg = br##"<svg width="10mm" height="10mm" viewBox="0 0 10 10"><path d="M0 0 C 0 10 10 10 10 0" stroke="#0000ff" stroke-width="0.5" fill="none"/></svg>"##;
    let importer = import(svg, 2.0);
    assert_eq!(importer.items.len(), 1);
    let shape = importer.shapes()[0];
    assert_eq!(shape.base.shape, ShapeType::Bezier);
    assert!(near(shape.base.bezier_c1.y, 20_000_000) && near(shape.base.end.x, 20_000_000), "{:?}", shape.base);
    assert!((shape.base.stroke.width - 1_000_000).abs() <= 5, "{}", shape.base.stroke.width);
    assert_eq!((shape.base.stroke.color.r, shape.base.stroke.color.g, shape.base.stroke.color.b), (0, 0, 255));
}

#[test]
fn a_straight_stroke_is_a_segment_and_a_dot_is_dropped() {
    let svg = br##"<svg width="10mm" height="10mm" viewBox="0 0 10 10"><path d="M1 1 L9 1" stroke="#000" stroke-width="0.2" fill="none"/><path d="M5 5 L5 5" stroke="#000" stroke-width="0.2" fill="none"/></svg>"##;
    let importer = import(svg, 1.0);
    assert_eq!(importer.items.len(), 1);
    assert_eq!(importer.shapes()[0].base.shape, ShapeType::Segment);
    assert!(near(importer.shapes()[0].base.end.x - importer.shapes()[0].base.start.x, 8_000_000));
}

#[test]
fn an_even_odd_square_with_a_hole_becomes_one_fractured_polygon() {
    let svg = br##"<svg width="10mm" height="10mm" viewBox="0 0 10 10"><path d="M0 0 H10 V10 H0 Z M2 2 H8 V8 H2 Z" fill="#00ff00" fill-rule="evenodd"/></svg>"##;
    let importer = import(svg, 1.0);
    assert_eq!(importer.items.len(), 1);
    assert!(importer.shapes()[0].base.poly[0][0].points.len() >= 10, "{}", importer.shapes()[0].base.poly[0][0].points.len());
}

#[test]
fn a_gradient_fill_counts_as_filled_and_the_image_size_is_in_millimetres() {
    let svg = br##"<svg width="10mm" height="5mm" viewBox="0 0 10 5"><defs><linearGradient id="g"><stop offset="0" stop-color="#f00"/></linearGradient></defs><rect width="4" height="4" fill="url(#g)"/></svg>"##;
    let image = parse(svg, "mm", svg::SVG_DPI);
    assert!((svg::image_width(&image) - 10.0).abs() < 1e-4 && (svg::image_height(&image) - 5.0).abs() < 1e-4);
    let buffer = svg::import(&image);
    assert!(matches!(buffer.shapes.as_slice(), [ImportedShape::Polygon(polygon)] if polygon.filled));
}
