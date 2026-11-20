pub mod buffer;
pub mod nanosvg;
pub mod pcb;
pub mod svg;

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
