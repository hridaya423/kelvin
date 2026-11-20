// Port of KiCad 10.0.8 qa/tests/pcbnew/pcb_io/allegro/test_allegro_import.cpp (FootprintRefDes, PreV16FileRejection,
// RectsZoneVsCopperPolygon, CopperText, AllTracksPositiveWidth).

use std::path::{Path, PathBuf};

use crate::import::common::wx_log::WxLog;
use crate::pcb::board::Board;
use crate::pcb::item::Drawing;
use crate::pcb::shape::ShapeType;
use crate::pcb::track::BoardTrack;

use super::{can_read_board, load_board_file};

fn board_path(name: &str) -> PathBuf {
    let reference = std::env::var("KELVIN_REF").expect("KELVIN_REF names the reference directory");
    Path::new(&reference).join("kicad/qa/data/pcbnew/plugins/allegro/boards").join(name)
}

fn load(name: &str) -> Board {
    load_board_file(&board_path(name), &mut WxLog::default()).expect("the board loads")
}

#[test]
fn footprints_have_reference_designators() {
    let board = load("TRS80_POWER/TRS80_POWER.brd");
    let valid = board.footprints.iter().filter(|footprint| !footprint.reference().is_empty()).count();
    let empty = board.footprints.len() - valid;
    assert!(valid > empty);
}

#[test]
fn a_file_before_allegro_16_is_refused() {
    let message = load_board_file(&board_path("v13_header/v13_header.brd"), &mut WxLog::default()).expect_err("the board is refused");
    assert!(message.contains("predates Allegro 16.0"));
    assert!(message.contains("Allegro PCB Design"));
}

#[test]
fn rects_has_one_zone_and_one_copper_polygon_with_a_net() {
    let board = load("rects/rects.brd");
    assert_eq!(board.zones.len(), 1);
    let zone = &board.zones[0];
    assert!(zone.net > 0);
    assert!(zone.is_filled);
    let polygons: Vec<_> = board
        .drawings
        .iter()
        .filter_map(|drawing| match drawing {
            Drawing::Shape(shape) if shape.layer.is_copper() && shape.base.shape == ShapeType::Poly => Some(shape),
            _ => None,
        })
        .collect();
    assert_eq!(polygons.len(), 1);
    assert!(polygons[0].net > 0);
}

#[test]
fn copper_text_is_on_the_front_copper_layer() {
    let board = load("copper_text/copper_text.brd");
    let texts: Vec<_> = board
        .drawings
        .iter()
        .filter_map(|drawing| match drawing {
            Drawing::Text(text) if text.layer.is_copper() => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(texts.len(), 1);
    assert_eq!(texts[0].base.text, "TESTING");
    assert_eq!(texts[0].layer, crate::pcb::layer::F_CU);
}

#[test]
fn every_track_has_a_positive_width() {
    for name in ["TRS80_POWER/TRS80_POWER.brd", "led_youtube/led_youtube.brd", "BeagleBone-AI/BeagleBone-AI.brd"] {
        let board = load(name);
        let zero = board
            .tracks
            .iter()
            .filter(|item| matches!(item, BoardTrack::Track(track) if track.width <= 0))
            .count();
        assert_eq!(zero, 0, "{name}");
    }
}

#[test]
fn only_binary_allegro_files_are_read() {
    assert!(can_read_board(&board_path("led_youtube/led_youtube.brd")));
    assert!(!can_read_board(&board_path("led_youtube/missing.brd")));
}
