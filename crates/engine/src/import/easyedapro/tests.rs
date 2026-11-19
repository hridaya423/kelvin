// Port of KiCad 10.0.8 qa/tests/pcbnew/pcb_io/easyedapro/test_easyedapro_import.cpp.

use std::path::{Path, PathBuf};

use crate::pcb::layer::F_CU;
use crate::pcb::padstack::PadShape;

use super::pcb::footprint_load;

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
