// Port of KiCad 10.0.8 qa/tests/pcbnew/pcb_io/eagle/test_eagle_board_import.cpp, test_eagle_lbr_import.cpp,
// test_eagle_managed_lib_naming.cpp, and the footprint part of qa/pcbnew_utils/board_test_utils.cpp (CheckFootprint).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::pcb::board::Board;
use crate::pcb::footprint::Footprint;
use crate::pcb::item::Drawing;
use crate::pcb::layer::*;
use crate::pcb::shape::ShapeType;
use crate::pcb::text::{FieldId, HAlign, VAlign};
use crate::pcb::track::BoardTrack;
use crate::pcb::trigo::EdaAngle;

use super::super::common::wx_log::WxLog;
use super::pcb_io_eagle::load_board;
use super::pcb_io_eagle_library::{footprint_enumerate, footprint_load};

fn test_data(relative: &str) -> PathBuf {
    let reference = std::env::var("KELVIN_REF").expect("KELVIN_REF names the reference directory");
    Path::new(&reference).join("kicad/qa/data/pcbnew/plugins/eagle").join(relative)
}

fn load_copy(relative: &str, work: &str) -> (Board, PathBuf) {
    let source = test_data(relative);
    let dir = std::env::temp_dir().join(format!("kelvin-eagle-{work}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let copy = dir.join(source.file_name().unwrap());
    fs::copy(&source, &copy).unwrap();
    let board = load_board(&copy, &mut WxLog::default()).unwrap_or_else(|error| panic!("loading {}: {error}", source.display()));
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

fn check_footprint(expected: &Footprint, fp: &Footprint) {
    assert_eq!(expected.pos, fp.pos);
    assert_eq!(expected.orient, fp.orient);
    assert_eq!(expected.reference(), fp.reference());
    assert_eq!(expected.value(), fp.value());
    assert_eq!(expected.lib_description, fp.lib_description);
    assert_eq!(expected.keywords, fp.keywords);
    assert_eq!(expected.attributes, fp.attributes);
    assert_eq!(expected.fields.len(), fp.fields.len());
    assert_eq!(expected.pads.len(), fp.pads.len());
    assert_eq!(expected.drawings.len(), fp.drawings.len());
    assert_eq!(expected.zones.len(), fp.zones.len());
    assert_eq!(expected.groups.len(), fp.groups.len());
    assert_eq!(expected.models.len(), fp.models.len());
    let pads = |f: &Footprint| {
        let mut pads: Vec<String> = f
            .pads
            .iter()
            .map(|p| format!("{} {:?} {:?} {:?} {:?} {:?} {:?}", p.number, p.pos, p.size(F_CU), p.shape(F_CU), p.padstack.drill.size, p.padstack.layer_set, p.padstack.orientation))
            .collect();
        pads.sort();
        pads
    };
    assert_eq!(pads(expected), pads(fp));
    let shapes = |f: &Footprint| {
        let mut shapes: Vec<String> = f
            .drawings
            .iter()
            .filter_map(|d| match d {
                Drawing::Shape(s) => Some(format!("{:?} {:?} {:?} {:?} {}", s.layer, s.base.shape, s.base.start, s.base.end, s.base.stroke.width)),
                _ => None,
            })
            .collect();
        shapes.sort();
        shapes
    };
    assert_eq!(shapes(expected), shapes(fp));
}

#[test]
fn eagle_lbr_lib_import() {
    let library = test_data("lbr/SparkFun-GPS.lbr");
    let gold = test_data("lbr/SparkFun-GPS.pretty");
    let names = footprint_enumerate(&library, &mut WxLog::default());
    let gold_count = fs::read_dir(&gold).unwrap().filter(|e| e.as_ref().unwrap().path().extension().is_some_and(|x| x == "kicad_mod")).count();
    assert_eq!(names.len(), gold_count);
    for name in &names {
        let fp = footprint_load(&library, name).unwrap_or_else(|| panic!("load {name}"));
        assert_eq!(fp.reference(), "REF**", "{name}");
        assert_eq!(fp.value(), name, "{name}");
        let text = fs::read_to_string(gold.join(format!("{name}.kicad_mod"))).unwrap();
        let expected = crate::pcb::parse_footprint(&text).unwrap();
        check_footprint(&expected, &fp);
    }
}

#[test]
fn user_layer_mapping() {
    let fp = footprint_load(&test_data("lbr/user-layers-test.lbr"), "USER_LAYERS_TEST").expect("the footprint loads");
    let checks = [
        (-5_000_000, ECO1_USER),
        (-7_000_000, ECO2_USER),
        (-9_000_000, DWGS_USER),
        (-11_000_000, MARGIN),
        (-13_000_000, USER_1),
        (-15_000_000, PcbLayerId(USER_1.0 + 2)),
        (-17_000_000, PcbLayerId(USER_1.0 + 4)),
        (-19_000_000, PcbLayerId(USER_1.0 + 6)),
        (-21_000_000, PcbLayerId(USER_1.0 + 8)),
        (-23_000_000, PcbLayerId(USER_1.0 + 10)),
        (-25_000_000, PcbLayerId(USER_1.0 + 12)),
        (-27_000_000, PcbLayerId(USER_1.0 + 14)),
        (-29_000_000, PcbLayerId(USER_1.0 + 16)),
    ];
    let mut lines_by_y = BTreeMap::new();
    for drawing in &fp.drawings {
        let Drawing::Shape(shape) = drawing else { continue };
        if shape.base.shape != ShapeType::Segment {
            continue;
        }
        let y_mid = (shape.base.start.y + shape.base.end.y) / 2;
        assert!(lines_by_y.insert(y_mid, shape.layer).is_none(), "duplicate segment at y={y_mid}");
    }
    assert_eq!(lines_by_y.len(), checks.len());
    for (y, layer) in checks {
        assert_eq!(lines_by_y.get(&y), Some(&layer), "line at y={y}");
    }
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

#[test]
fn the_net_classes_of_an_eagle_board_reach_the_net_settings_of_the_board() {
    let (board, copy) = load_copy("Adafruit-AHT20-PCB/Adafruit AHT20 Temperature & Humidity.brd", "net-classes");
    let loaded = board.legacy.loaded_net_settings.clone().expect("the importer sets the flag of the loaded net classes");
    assert!(board.legacy.design_settings_loaded);
    assert_eq!(board.legacy.min_clearance, Some(203_200));
    assert_eq!(loaded.pattern_assignments, [("VCC".to_string(), "highpower".to_string())]);
    let vcc = board.nets.iter().position(|net| net == "VCC").expect("the board has the net VCC") as i32;
    let narrowest = board.tracks.iter().filter_map(|track| match track {
        BoardTrack::Track(track) if track.net == vcc => Some(track.width),
        _ => None,
    }).min().expect("the net VCC has tracks");
    let values = |name: &str| {
        let class = &loaded.net_classes[name];
        (class.track_width.value, class.via_diameter.value, class.via_drill.value, class.clearance.value)
    };
    assert_eq!(values("highpower"), (Some(narrowest), Some(889_000), Some(482_600), Some(200_000)));
    assert_eq!(values("lowpower"), (Some(200_000), Some(600_000), Some(300_000), Some(200_000)));
    let default = &loaded.default_net_class;
    assert_eq!((default.track_width.value, default.via_diameter.value, default.via_drill.value), (Some(200_000), Some(600_000), Some(300_000)));
    assert_eq!(crate::pcb::net_settings::NetSettings::load(None, &board.legacy).loaded(), loaded);
    let _ = fs::remove_dir_all(copy.parent().unwrap());
}
