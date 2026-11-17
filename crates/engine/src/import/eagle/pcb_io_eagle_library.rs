// Port of KiCad 10.0.8 pcbnew/pcb_io/eagle/pcb_io_eagle.cpp: CanReadLibrary, cacheLib, FootprintEnumerate, and
// FootprintLoad.

use std::fs;
use std::path::Path;

use crate::pcb::footprint::Footprint;

use super::pcb_io_eagle::{check_header, PcbIoEagle};
use super::pcb_io_eagle_elements::duplicate_footprint;
use super::xml::parse_document;

/// `PCB_IO_EAGLE::CanReadLibrary`: an `.lbr` file with `<eagle` in its first eight lines.
pub fn can_read_library(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lbr")) && check_header(path)
}

/// `cacheLib`. KiCad catches every error here, so a broken library keeps the packages read before the error.
fn cache_lib(path: &Path) -> PcbIoEagle {
    let mut io = PcbIoEagle::new();
    io.library_cache = true;
    let Ok(bytes) = fs::read(path) else { return io };
    let Ok(doc) = parse_document(&String::from_utf8_lossy(&bytes)) else { return io };
    let drawing = doc.mapped_child("drawing");
    io.xpath.push("eagle.drawing.layers", "");
    if io.load_layer_defs(drawing.and_then(|d| d.mapped_child("layers"))).is_err() {
        return io;
    }
    io.map_eagle_layers_to_kicad(true);
    io.xpath.pop();
    io.xpath.push("eagle.drawing.library", "");
    if let Some(library) = drawing.and_then(|d| d.mapped_child("library")) {
        let _ = io.load_library(library, None);
    }
    io
}

/// `FootprintEnumerate`: the package names in key order.
pub fn footprint_enumerate(path: &Path) -> Vec<String> {
    cache_lib(path).templates.into_keys().collect()
}

/// `FootprintLoad`: a copy of the package with new identifiers.
pub fn footprint_load(path: &Path, name: &str) -> Option<Footprint> {
    cache_lib(path).templates.get(name).map(duplicate_footprint)
}
