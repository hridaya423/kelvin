// Port of KiCad 10.0.8 qa/tests/pcbnew/pcb_io/geda/test_geda_pcb_import.cpp.

use std::path::{Path, PathBuf};

use crate::pcb::board::Board;
use crate::pcb::footprint::Footprint;
use crate::pcb::pad::PadAttrib;
use crate::pcb::track::BoardTrack;

use super::{can_read_board, load_board_with_cache, LoadedGedaBoard};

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
