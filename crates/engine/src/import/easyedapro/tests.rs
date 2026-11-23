// Port of KiCad 10.0.8 qa/tests/pcbnew/pcb_io/easyedapro/test_easyedapro_import.cpp.

use std::path::{Path, PathBuf};

use crate::pcb::layer::F_CU;
use crate::pcb::padstack::PadShape;

use super::pcb::footprint_load;
use super::sch_sheet::symbol_picture;

fn test_data(relative: &str) -> PathBuf {
    let reference = std::env::var("KELVIN_REF").expect("KELVIN_REF names the reference directory");
    Path::new(&reference).join("kicad/qa/data/pcbnew/plugins/easyedapro").join(relative)
}

#[test]
fn polygon_pad_import() {
    let data_path = test_data("PDFN-8_L3.2-W3.1-P0.65-LS3.4-BL-EP2.efoo");
    let fp = footprint_load(&data_path, "PDFN-8_L3.2-W3.1-P0.65-LS3.4-BL-EP2").expect("the footprint loads").expect("the footprint exists");
    assert_eq!(fp.pads.len(), 10);
    let pad = |number: &str| fp.pads.iter().find(|pad| pad.number == number).unwrap_or_else(|| panic!("pad {number}"));
    for number in ["9", "10"] {
        assert_eq!(pad(number).shape(F_CU), PadShape::Custom);
        assert!(!pad(number).padstack.copper_layer(F_CU).custom_shapes.is_empty());
    }
}

fn picture_line(bytes: &[u8]) -> serde_json::Value {
    serde_json::json!(["OBJ", "id", 0, 0.0, 0.0, 20.0, 10.0, 0, 0, format!("data:image/png;base64,{}", crate::sch::items::base64_encode(bytes))])
}

#[test]
fn a_symbol_picture_that_is_not_svg_becomes_polygons_and_one_that_cannot_be_read_gives_none() {
    let image = image::RgbImage::from_fn(2, 1, |x, _| if x == 0 { image::Rgb([255, 0, 0]) } else { image::Rgb([0, 0, 255]) });
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).expect("the PNG is written");
    let mut symbol = crate::sch::lib_symbol::LibSymbol::new("S");
    symbol_picture(&picture_line(&png.into_inner()), &mut symbol).expect("the picture is read");
    assert_eq!(symbol.items.len(), 2);
    let mut empty = crate::sch::lib_symbol::LibSymbol::new("S");
    symbol_picture(&picture_line(b"not a picture"), &mut empty).expect("an unreadable picture is skipped");
    assert!(empty.items.is_empty());
}
