// Port of KiCad 10.0.8 qa/tests/eeschema/test_symbol_clipboard_export.cpp (SymbolClipboardExport): the symbol is built as
// a library file and the SVG comes from the symbol export job.

use std::path::PathBuf;

use crate::font;
use crate::geom::box2::Box2I;
use crate::jobs::SymExportSvg;
use crate::sch::bbox::{pin_bbox, shape_bbox};
use crate::sch::lib_read::parse_symbol_lib;
use crate::sch::lib_symbol::LibItem;

use super::plot::sym_export::run_sym_export_svg;

const MILS_TO_MM: f64 = 0.0254;
const IU_PER_MILS: i64 = 254;

fn mm(mils: i32) -> f64 {
    f64::from(mils) * MILS_TO_MM
}

fn stroke() -> &'static str {
    "(stroke (width 0.254) (type solid)) (fill (type none))"
}

fn pin(x: i32, y: i32, name: &str, number: &str) -> String {
    format!("(pin passive line (at {} {} 0) (length {}) (name \"{name}\" (effects (font (size 1.27 1.27)))) (number \"{number}\" (effects (font (size 1.27 1.27)))))", mm(x), mm(y), mm(100))
}

fn rectangle(x1: i32, y1: i32, x2: i32, y2: i32) -> String {
    format!("(rectangle (start {} {}) (end {} {}) {})", mm(x1), mm(y1), mm(x2), mm(y2), stroke())
}

fn circle(cx: i32, cy: i32, radius: i32) -> String {
    format!("(circle (center {} {}) (radius {}) {})", mm(cx), mm(cy), mm(radius), stroke())
}

fn polyline(points: &[(i32, i32)]) -> String {
    let points: Vec<String> = points.iter().map(|(x, y)| format!("(xy {} {})", mm(*x), mm(*y))).collect();
    format!("(polyline (pts {}) {})", points.join(" "), stroke())
}

fn text(x: i32, y: i32, text: &str) -> String {
    format!("(text \"{text}\" (at {} {} 0) (effects (font (size {} {}))))", mm(x), mm(y), mm(50), mm(50))
}

fn library(items: &[String]) -> String {
    format!(
        "(kicad_symbol_lib (version 20241209) (generator \"kicad_symbol_editor\") (generator_version \"9.0\") (symbol \"TestSymbol\" (exclude_from_sim no) (in_bom yes) (on_board yes) (symbol \"TestSymbol_1_1\" {}) (embedded_fonts no)))",
        items.join(" ")
    )
}

fn bounding_box(items: &[String]) -> Box2I {
    let lib = parse_symbol_lib(&library(items)).unwrap();
    let symbol = &lib.symbols[0];
    let pin_font = font::get_font("", false, false, &[]);
    let mut bbox = Box2I::default();
    for item in &symbol.items {
        let item_bbox = match item {
            LibItem::Shape(shape) => shape_bbox(shape),
            LibItem::Pin(pin) => pin_bbox(pin, Some((symbol, &pin_font))),
            LibItem::Text(_) | LibItem::TextBox(_) => continue,
        };
        if bbox.width() == 0 && bbox.height() == 0 {
            bbox = item_bbox;
        } else {
            bbox.merge(&item_bbox);
        }
    }
    bbox
}

fn svg(name: &str, items: &[String]) -> String {
    let directory: PathBuf = std::env::temp_dir().join(format!("kelvin-symbol-clipboard-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let file = directory.join("TestSymbol.kicad_sym");
    std::fs::write(&file, library(items)).unwrap();
    let mut job = SymExportSvg::default();
    job.library_path = file.to_string_lossy().into_owned();
    job.output_directory = directory.to_string_lossy().into_owned();
    let written = run_sym_export_svg(&job).unwrap();
    let content = std::fs::read_to_string(&written[0]).unwrap();
    std::fs::remove_dir_all(&directory).unwrap();
    content
}

#[test]
fn svg_export_contains_pins() {
    let svg = svg("pins", &[pin(0, 0, "VCC", "1"), pin(0, 100, "GND", "2"), pin(0, 200, "OUT", "3")]);
    assert!(svg.contains("<svg") && svg.contains("</svg>"));
    assert!(svg.contains("<path") || svg.contains("<line"));
}

#[test]
fn svg_export_contains_rectangle() {
    let svg = svg("rectangle", &[rectangle(-100, -100, 100, 100)]);
    assert!(svg.contains("<svg"));
    assert!(svg.contains("<path") || svg.contains("<rect"));
}

#[test]
fn svg_export_contains_circle() {
    let svg = svg("circle", &[circle(0, 0, 50)]);
    assert!(svg.contains("<svg"));
    assert!(svg.contains("<circle") || svg.contains("<ellipse") || svg.contains("<path"));
}

#[test]
fn svg_export_contains_polyline() {
    let svg = svg("polyline", &[polyline(&[(0, 0), (50, 50), (100, 0), (100, 100)])]);
    assert!(svg.contains("<svg"));
    assert!(svg.contains("<path") || svg.contains("<polyline"));
}

#[test]
fn svg_export_contains_text() {
    let svg = svg("text", &[text(0, 0, "Test Label")]);
    assert!(svg.contains("<svg"));
    assert!(svg.contains("<text") || svg.contains("<path"));
}

#[test]
fn bounding_box_pins() {
    let bbox = bounding_box(&[pin(0, 0, "PIN1", "1"), pin(200, 0, "PIN2", "2")]);
    assert!(bbox.width() > 0);
    assert!(bbox.height() > 0);
}

#[test]
fn bounding_box_rectangle() {
    let bbox = bounding_box(&[rectangle(-50, -50, 50, 50)]);
    let expected = 100 * IU_PER_MILS;
    assert!((bbox.width() - expected).abs() < 20 * IU_PER_MILS);
    assert!((bbox.height() - expected).abs() < 20 * IU_PER_MILS);
}

#[test]
fn bounding_box_circle() {
    let bbox = bounding_box(&[circle(0, 0, 100)]);
    let expected = 200 * IU_PER_MILS;
    assert!((bbox.width() - expected).abs() < 20 * IU_PER_MILS);
    assert!((bbox.height() - expected).abs() < 20 * IU_PER_MILS);
}

#[test]
fn svg_export_complex_symbol() {
    let items = [
        rectangle(-100, -150, 100, 150),
        pin(-200, -100, "A", "1"),
        pin(-200, 0, "B", "2"),
        pin(-200, 100, "C", "3"),
        pin(200, -100, "Y", "4"),
        pin(200, 0, "Z", "5"),
        pin(200, 100, "W", "6"),
        text(0, 0, "IC"),
    ];
    let svg = svg("complex", &items);
    assert!(svg.contains("<svg") && svg.contains("</svg>"));
    assert!(svg.matches("<path").count() >= 1);
}

fn alpha(white: [i32; 3], black: [i32; 3]) -> i32 {
    255 - ((white[0] - black[0]) + (white[1] - black[1]) + (white[2] - black[2])) / 3
}

#[test]
fn png_export_alpha_computation_opaque_pixel() {
    assert_eq!(alpha([255, 0, 0], [255, 0, 0]), 255);
}

#[test]
fn png_export_alpha_computation_transparent_pixel() {
    assert_eq!(alpha([255, 255, 255], [0, 0, 0]), 0);
}

#[test]
fn png_export_alpha_computation_semi_transparent_pixel() {
    let opacity = alpha([255, 128, 128], [128, 0, 0]);
    assert!(opacity > 120 && opacity < 140);
}

#[test]
fn svg_export_empty_symbol() {
    let bbox = bounding_box(&[]);
    assert!(bbox.width() == 0 || bbox.height() == 0);
}
