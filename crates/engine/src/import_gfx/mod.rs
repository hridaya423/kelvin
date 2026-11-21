pub mod buffer;
pub mod dxf;
pub mod dxflib;
pub mod importer;
pub mod nanosvg;
pub mod pcb;
pub mod sch;
pub mod svg;
pub mod tinyspline;

#[cfg(test)]
mod dxf_tests;
#[cfg(test)]
mod nanosvg_tests;
#[cfg(test)]
mod svg_tests;

use crate::geom::vector2d::V2D;

pub fn import_svg(data: &[u8], scale: f64, importer: &mut pcb::PcbImporter) {
    let image = nanosvg::parse(data, "mm", svg::SVG_DPI);
    importer.scale = V2D::new(scale, scale);
    svg::import(&image).import_to(importer);
}

pub fn import_dxf(data: &[u8], scale: f64, importer: &mut pcb::PcbImporter, unit: dxf::DxfImportUnits) {
    let mut plugin = dxf::DxfPlugin::new(importer.line_width_mm, unit);
    dxflib::Reader::new().read(data, &mut plugin);
    let (buffer, messages) = plugin.into_buffer();
    importer.messages.extend(messages);
    importer.scale = V2D::new(scale, scale);
    buffer.import_to(importer);
}
