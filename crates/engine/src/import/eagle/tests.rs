// Port of KiCad 10.0.8 qa/tests/pcbnew/pcb_io/eagle/test_eagle_board_import.cpp, test_eagle_lbr_import.cpp,
// test_eagle_managed_lib_naming.cpp, and the footprint part of qa/pcbnew_utils/board_test_utils.cpp (CheckFootprint).

use std::fs;
use std::path::{Path, PathBuf};

use crate::pcb::board::Board;
use crate::pcb::track::BoardTrack;

use super::super::common::wx_log::WxLog;
use super::pcb_io_eagle::load_board;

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
