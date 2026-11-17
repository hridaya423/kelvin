// Port of KiCad 10.0.8 qa/tests/pcbnew/pcb_io/eagle/test_eagle_board_import.cpp and test_eagle_managed_lib_naming.cpp.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::pcb::board::Board;
use crate::pcb::item::Drawing;
use crate::pcb::layer::F_SILKS;
use crate::pcb::text::{FieldId, HAlign, VAlign};
use crate::pcb::track::BoardTrack;
use crate::pcb::trigo::EdaAngle;

use super::pcb_io_eagle::load_board;

fn test_data(relative: &str) -> PathBuf {
    let reference = std::env::var("KELVIN_REF").expect("KELVIN_REF names the reference directory");
    Path::new(&reference).join("kicad/qa/data/pcbnew/plugins/eagle").join(relative)
}

/// Loads a private copy, so that a rules file the import writes stays out of the reference tree.
fn load_copy(relative: &str, work: &str) -> (Board, PathBuf) {
    let source = test_data(relative);
    let dir = std::env::temp_dir().join(format!("kelvin-eagle-{work}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let copy = dir.join(source.file_name().unwrap());
    fs::copy(&source, &copy).unwrap();
    let board = load_board(&copy).unwrap_or_else(|error| panic!("loading {}: {error}", source.display()));
    (board, copy)
}

#[test]
fn via_net_assignment() {
    let (board, copy) = load_copy("Adafruit-AHT20-PCB/Adafruit AHT20 Temperature & Humidity.brd", "vias");
    let mut vias_per_net: BTreeMap<&str, i32> = BTreeMap::new();
    for track in &board.tracks {
        if let BoardTrack::Via(via) = track {
            *vias_per_net.entry(board.nets[via.net as usize].as_str()).or_default() += 1;
        }
    }
    for (net, count) in [("SDA", 2), ("SCL", 2), ("GND", 3), ("VCC", 2), ("VDD", 2)] {
        assert_eq!(vias_per_net.get(net).copied().unwrap_or(0), count, "vias on {net}");
    }
    assert_eq!(vias_per_net.get("").copied().unwrap_or(0), 0);
    let _ = fs::remove_dir_all(copy.parent().unwrap());
}

#[test]
fn text_justification() {
    let (board, copy) = load_copy("test_eagle_23016/test_eagle.brd", "text");
    assert_eq!(board.footprints.len(), 13);
    for footprint in &board.footprints {
        let reference = footprint.reference();
        if reference == "I2C0" || reference == "I2C1" {
            let field = footprint.fields.iter().find(|f| f.id == FieldId::Reference).unwrap();
            assert_eq!(field.text.base.h_align, HAlign::Left, "{reference} horizontal justification");
            assert_eq!(field.text.base.v_align, VAlign::Bottom, "{reference} vertical justification");
        }
    }
    let mut top_pin_label_count = 0;
    for drawing in &board.drawings {
        let Drawing::Text(text) = drawing else { continue };
        if text.base.text != "G  SDA SCL V+" || text.layer != F_SILKS {
            continue;
        }
        top_pin_label_count += 1;
        assert_eq!(text.base.h_align, HAlign::Left);
        assert_eq!(text.base.v_align, VAlign::Bottom);
        assert_eq!(text.base.angle, EdaAngle(90.0));
    }
    assert_eq!(top_pin_label_count, 2);
    let _ = fs::remove_dir_all(copy.parent().unwrap());
}

#[test]
fn footprint_names_have_no_urn_suffix() {
    let (board, copy) = load_copy("issue18515_managed_lib.brd", "managed");
    assert_eq!(board.footprints.len(), 2);
    let names: Vec<&str> = board.footprints.iter().map(|f| f.fpid.item.as_str()).collect();
    assert!(names.iter().all(|name| !name.contains("_38243636")), "{names:?}");
    assert!(names.contains(&"LED-0603"), "{names:?}");
    assert!(names.contains(&"R0603"), "{names:?}");
    assert!(!copy.with_extension("kicad_dru").exists(), "the importer wrote an empty rules file");
    let _ = fs::remove_dir_all(copy.parent().unwrap());
}
