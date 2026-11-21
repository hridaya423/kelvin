// Port of KiCad 10.0.8 eeschema/sch_io/easyedapro/sch_easyedapro_parser.cpp (ParseSymbol and ParseSchematic, the branches of
// an SVG picture) and eeschema/sch_io/easyeda/sch_easyeda_parser.cpp (the same branches of the Standard importer).

use std::sync::LazyLock;

use regex::Regex;

use crate::geom::vector2d::V2D;
use crate::geom::V2;
use crate::import_gfx::nanosvg;
use crate::import_gfx::sch::{SchGraphic, SchImporter};
use crate::import_gfx::svg;
use crate::sch::format::IU_PER_MM;
use crate::sch::lib_symbol::LibItem;
use crate::sch::screen::SchItem;
use crate::sch::transform::{line_mirror, line_rotate, shape_mirror, shape_move, shape_rotate};
use crate::geom::shape::FlipDirection;

use super::sch_parser::scale_size;

fn import(data: &[u8], size: V2D, offset: V2D, flip_y: bool, mut importer: SchImporter) -> Option<SchImporter> {
    let image = nanosvg::parse(data, "mm", svg::SVG_DPI);
    let (width, height) = (svg::image_width(&image), svg::image_height(&image));
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let mut scale = V2D::new(scale_size(size.x) / IU_PER_MM / width, scale_size(size.y) / IU_PER_MM / height);
    if flip_y {
        scale.y = -scale.y;
    }
    importer.scale = scale;
    importer.import_offset_mm = V2D::new(offset.x / IU_PER_MM, offset.y / IU_PER_MM);
    svg::import(&image).import_to(&mut importer);
    Some(importer)
}

pub fn symbol_items(data: &[u8], size: V2D, offset: V2D, upside_down: bool) -> Vec<LibItem> {
    let imported = import(data, size, offset, upside_down, SchImporter::new(Some(0))).map(|importer| importer.items).unwrap_or_default();
    imported
        .into_iter()
        .filter_map(|item| match item {
            SchGraphic::Shape(shape) => Some(LibItem::Shape(shape)),
            SchGraphic::Text(text) => Some(LibItem::Text(text)),
            SchGraphic::Line(_) => None,
        })
        .collect()
}

pub fn sheet_items(data: &[u8], size: V2D, offset: V2D) -> Vec<SchItem> {
    let imported = import(data, size, offset, false, SchImporter::new(None)).map(|importer| importer.items).unwrap_or_default();
    imported
        .into_iter()
        .map(|item| match item {
            SchGraphic::Line(line) => SchItem::Line(line),
            SchGraphic::Shape(shape) => SchItem::Shape(shape),
            SchGraphic::Text(text) => SchItem::Text(text),
        })
        .collect()
}

pub fn rotate_clockwise(item: &mut SchItem, centre: V2) {
    match item {
        SchItem::Line(line) => line_rotate(line, centre, false, true, true),
        SchItem::Shape(shape) => shape_rotate(shape, centre, false),
        _ => {}
    }
}

pub fn mirror_horizontally(item: &mut SchItem, centre: i32) {
    match item {
        SchItem::Line(line) => line_mirror(line, centre, FlipDirection::LeftRight, true, true),
        SchItem::Shape(shape) => shape_mirror(shape, centre, FlipDirection::LeftRight),
        _ => {}
    }
}

pub fn data_url(url: &str) -> (String, String) {
    let Some((scheme, rest)) = url.split_once(':') else { return (String::new(), String::new()) };
    if scheme != "data" {
        return (String::new(), String::new());
    }
    let (params, data) = rest.split_once(',').map_or((rest, ""), |(params, data)| (params, data));
    (params.split(';').next().unwrap_or("").to_string(), data.to_string())
}

static TRANSFORM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(rotate|translate|scale)\(([\w\s,.\-]*)\)").expect("the transform pattern is valid"));

pub fn parse_image_transform(data: &str) -> Vec<(String, Vec<f64>)> {
    let mut commands: Vec<(String, Vec<f64>)> = TRANSFORM
        .captures_iter(data)
        .map(|groups| {
            let arguments = groups[2].split(',').map(|part| part.trim().parse::<f64>().unwrap_or(0.0)).collect();
            (groups[1].trim().to_lowercase(), arguments)
        })
        .collect();
    commands.reverse();
    commands
}

pub fn move_by(item: &mut SchItem, delta: V2) {
    match item {
        SchItem::Line(line) => {
            line.start += delta;
            line.end += delta;
        }
        SchItem::Shape(shape) => shape_move(shape, delta),
        _ => {}
    }
}

pub fn mirror_vertically(item: &mut SchItem, centre: i32) {
    match item {
        SchItem::Line(line) => line_mirror(line, centre, FlipDirection::TopBottom, true, true),
        SchItem::Shape(shape) => shape_mirror(shape, centre, FlipDirection::TopBottom),
        _ => {}
    }
}
