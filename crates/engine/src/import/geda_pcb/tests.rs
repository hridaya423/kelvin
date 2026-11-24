// Port of KiCad 10.0.8 qa/tests/pcbnew/pcb_io/geda/test_geda_pcb_import.cpp.

use std::path::{Path, PathBuf};

use crate::pcb::board::Board;
use crate::pcb::footprint::Footprint;
use crate::pcb::pad::PadAttrib;
use crate::pcb::track::BoardTrack;

use crate::import::common::wx_log::WxLog;

use super::{can_read_board, can_read_library, delete_library, footprint_delete, footprint_enumerate, footprint_load, load_board_with_cache, LoadedGedaBoard};

fn data_path(name: &str) -> PathBuf {
    let reference = std::env::var("KELVIN_REF").expect("KELVIN_REF names the reference directory");
    Path::new(&reference).join("kicad/qa/data/pcbnew/io/geda").join(name)
}

fn load(name: &str) -> LoadedGedaBoard {
    load_board_with_cache(&data_path(name)).unwrap_or_else(|error| panic!("loading {name}: {error}"))
}

fn footprint<'a>(board: &'a Board, reference: &str) -> &'a Footprint {
    board.footprints.iter().find(|footprint| footprint.reference() == reference).unwrap_or_else(|| panic!("{reference} not found"))
}

fn vias(board: &Board) -> usize {
    board.tracks.iter().filter(|track| matches!(track, BoardTrack::Via(_))).count()
}

#[test]
fn can_read_board_accepts_a_geda_board() {
    assert!(can_read_board(&data_path("minimal_test.pcb")));
}

#[test]
fn minimal_board_load() {
    let board = load("minimal_test.pcb").board;
    assert_eq!(board.footprints.len(), 2);
    footprint(&board, "R1");
    footprint(&board, "C1");
}

#[test]
fn minimal_board_pads() {
    let board = load("minimal_test.pcb").board;
    for footprint in &board.footprints {
        assert_eq!(footprint.pads.len(), 2, "{}", footprint.reference());
    }
}

#[test]
fn minimal_board_netlist() {
    assert!(load("minimal_test.pcb").board.nets.len() > 1);
}

#[test]
fn minimal_board_tracks() {
    assert!(!load("minimal_test.pcb").board.tracks.is_empty());
}

#[test]
fn minimal_board_vias() {
    assert!(vias(&load("minimal_test.pcb").board) > 0);
}

#[test]
fn minimal_board_copper_layers() {
    assert!(load("minimal_test.pcb").board.copper_layer_count >= 2);
}

#[test]
fn cached_library_footprints() {
    let loaded = load("minimal_test.pcb");
    assert_eq!(loaded.cached_footprints.len(), loaded.board.footprints.len());
}

#[test]
fn real_world_board_load() {
    let board = load("powermeter.pcb").board;
    assert!(!board.footprints.is_empty());
    assert!(!board.tracks.is_empty());
}

#[test]
fn rejects_non_geda_pcb_file() {
    assert!(!can_read_board(&data_path("non_geda.pcb")));
}

#[test]
fn rejects_non_pcb_extension() {
    assert!(!can_read_board(&data_path("minimal_test.pcb").with_extension("txt")));
}

#[test]
fn onsolder_element_flipped_to_back() {
    let board = load("onsolder_test.pcb").board;
    assert_eq!(board.footprints.len(), 2);
    assert!(!footprint(&board, "R1").is_flipped());
    assert!(footprint(&board, "C1").is_flipped());
}

#[test]
fn multilayer_board_copper_count() {
    assert_eq!(load("multilayer_test.pcb").board.copper_layer_count, 4);
}

#[test]
fn multilayer_board_through_hole_pins() {
    let board = load("multilayer_test.pcb").board;
    let u1 = footprint(&board, "U1");
    assert_eq!(u1.pads.len(), 8);
    for pad in &u1.pads {
        assert_eq!(pad.attribute, PadAttrib::Pth, "DIP8 pad {} should be PTH", pad.number);
    }
}

#[test]
fn multilayer_board_net_assignment() {
    let board = load("multilayer_test.pcb").board;
    assert!(board.nets.iter().any(|net| net == "GND"));
    assert!(board.nets.iter().any(|net| net == "VCC"));
}

#[test]
fn multilayer_board_vias() {
    let board = load("multilayer_test.pcb").board;
    assert_eq!(vias(&board), 1);
    assert_eq!(board.tracks.len() - vias(&board), 4);
}

#[test]
fn goodfet_board_load() {
    let board = load("goodfet50.pcb").board;
    assert!(board.footprints.len() > 5);
    assert!(board.tracks.len() > 10);
}

#[test]
fn scsi2sd_board_load() {
    let board = load("scsi2sd.pcb").board;
    assert!(board.footprints.len() > 10);
    assert!(board.tracks.len() > 50);
}

const SO8_FP: &str = "Element[\"\" \"SO8\" \"U1\" \"\" 0 0 0 0 0 100 \"\"]\n(\n\tPad[0 0 0 0 5000 2000 5500 \"1\" \"1\" \"square\"]\n\tPad[1000 0 1000 0 5000 2000 5500 \"2\" \"2\" \"\"]\n\tPin[2000 0 6000 2000 6500 3000 \"3\" \"3\" \"\"]\n\tElementLine[0 0 100 0 10]\n)\n";

fn library(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kelvin-geda-pcb-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the library folder");
    for (file, text) in files {
        std::fs::write(dir.join(file), text).expect("write a footprint file");
    }
    dir
}

#[test]
fn a_folder_with_a_fp_file_is_a_library() {
    let with = library("can-read", &[("a.fp", SO8_FP)]);
    let without = library("cannot-read", &[("a.txt", SO8_FP)]);
    assert!(can_read_library(&with));
    assert!(!can_read_library(&without));
}

#[test]
fn footprint_enumerate_lists_the_file_names_in_order() {
    let dir = library("enumerate", &[("b.fp", SO8_FP), ("a.fp", SO8_FP), ("notes.txt", "x")]);
    assert_eq!(footprint_enumerate(&dir, &mut WxLog::default()), Ok(vec!["a".to_string(), "b".to_string()]));
}

#[test]
fn footprint_load_reads_the_pads_and_names_the_footprint_after_the_file() {
    let dir = library("load", &[("so8.fp", SO8_FP)]);
    let footprint = footprint_load(&dir, "so8", &mut WxLog::default()).expect("a readable library").expect("so8 exists");
    assert_eq!(footprint.fpid.item, "so8");
    assert_eq!(footprint.reference(), "U1");
    assert_eq!(footprint.value(), "VAL**");
    let numbers: Vec<&str> = footprint.pads.iter().map(|pad| pad.number.as_str()).collect();
    assert_eq!(numbers, ["3", "2", "1"]);
    assert_eq!(footprint_load(&dir, "missing", &mut WxLog::default()), Ok(None));
}

#[test]
fn a_broken_file_fails_the_whole_library_with_its_message() {
    let dir = library("broken", &[("good.fp", SO8_FP), ("bad.fp", "Foo[1 2 3]\n"), ("empty.fp", "")]);
    let error = footprint_enumerate(&dir, &mut WxLog::default()).expect_err("the library has broken files");
    assert!(error.contains("Unknown token 'Foo' in '"), "{error}");
    assert!(error.contains("bad.fp', line 1, offset 0."), "{error}");
    assert!(error.contains("empty.fp: empty file"), "{error}");
    assert!(error.contains("\n\n"), "{error}");
}

#[test]
fn a_zero_sized_pad_is_logged_and_left_out() {
    let text = SO8_FP.replace("Pad[1000 0 1000 0 5000", "Pad[1000 0 1000 0 0");
    let dir = library("zero-pad", &[("z.fp", &text)]);
    let mut log = WxLog::default();
    let footprint = footprint_load(&dir, "z", &mut log).expect("a readable library").expect("z exists");
    assert_eq!(footprint.pads.len(), 2);
    assert!(log.lines.iter().any(|line| line.contains("Invalid zero-sized pad ignored in\nfile: ")), "{:?}", log.lines);
}

#[test]
fn a_geda_board_loads_the_default_design_settings_and_net_classes() {
    let board = load("minimal_test.pcb").board;
    assert!(board.legacy.design_settings_loaded);
    let loaded = board.legacy.loaded_net_settings.clone().expect("the importer sets the flag of the loaded net classes");
    assert_eq!(loaded, crate::pcb::net_settings::NetSettings::default().loaded());
}

#[test]
fn footprint_delete_removes_the_file_of_the_footprint_and_refuses_a_missing_one() {
    let dir = library("delete-footprint", &[("a.fp", SO8_FP), ("b.fp", SO8_FP)]);
    assert_eq!(footprint_delete(&dir, "a", &mut WxLog::default()), Ok(()));
    assert!(!dir.join("a.fp").exists());
    assert!(dir.join("b.fp").exists());
    let error = footprint_delete(&dir, "a", &mut WxLog::default()).expect_err("a is gone");
    assert!(error.starts_with("Library '") && error.ends_with("has no footprint 'a'."), "{error}");
    assert_eq!(footprint_enumerate(&dir, &mut WxLog::default()), Ok(vec!["b".to_string()]));
}

#[test]
fn footprint_delete_fails_when_a_file_of_the_library_does_not_parse() {
    let dir = library("delete-broken", &[("a.fp", SO8_FP), ("bad.fp", "Foo[1 2 3]\n")]);
    assert!(footprint_delete(&dir, "a", &mut WxLog::default()).is_err());
    assert!(dir.join("a.fp").exists());
}

#[test]
fn delete_library_removes_a_folder_of_kicad_mod_files_and_refuses_the_others() {
    let missing = std::env::temp_dir().join(format!("kelvin-geda-pcb-no-library-{}", std::process::id()));
    assert_eq!(delete_library(&missing), Ok(false));

    let only_mod = library("delete-library", &[("a.kicad_mod", "x"), ("b.kicad_mod", "x")]);
    assert_eq!(delete_library(&only_mod), Ok(true));
    assert!(!only_mod.exists());

    let with_fp = library("delete-library-fp", &[("a.fp", SO8_FP)]);
    let error = delete_library(&with_fp).expect_err("KiCad accepts only .kicad_mod files");
    assert!(error.starts_with("Unexpected file '") && error.contains("a.fp"), "{error}");
    assert!(with_fp.join("a.fp").exists());

    let with_folder = library("delete-library-folder", &[("a.kicad_mod", "x")]);
    std::fs::create_dir(with_folder.join("sub")).unwrap();
    let error = delete_library(&with_folder).expect_err("sub-folders are refused");
    assert!(error.contains("has unexpected sub-folders."), "{error}");
}
