// Port of KiCad 10.0.8 eeschema/sch_io/easyedapro/sch_easyedapro_parser.cpp (ParseSymbol and ParseSchematic, the branches of
// an SVG picture) and eeschema/sch_io/easyeda/sch_easyeda_parser.cpp (the same branches of the Standard importer).

use crate::geom::vector2d::V2D;
use crate::geom::V2;
use crate::import_gfx::nanosvg;
use crate::import_gfx::sch::{SchImporter, Target};
use crate::import_gfx::svg;
use crate::sch::format::IU_PER_MM;
use crate::sch::lib_symbol::LibItem;
use crate::sch::screen::SchItem;
use crate::sch::transform::{line_mirror, line_rotate, shape_mirror, shape_rotate};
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
    import(data, size, offset, upside_down, SchImporter::new(Target::Symbol { unit: 0 })).map(SchImporter::into_symbol_items).unwrap_or_default()
}

pub fn sheet_items(data: &[u8], size: V2D, offset: V2D) -> Vec<SchItem> {
    import(data, size, offset, false, SchImporter::new(Target::Sheet)).map(SchImporter::into_sheet_items).unwrap_or_default()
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
