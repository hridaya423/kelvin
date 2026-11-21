// Port of KiCad 10.0.8 qa/tests/pcbnew/pcb_io/allegro/test_allegro_import.cpp (FootprintRefDes, PreV16FileRejection,
// RectsZoneVsCopperPolygon, CopperText, AllTracksPositiveWidth, LegacyNetclassFlags, NetclassesCreatedForAllBoards).

use std::path::{Path, PathBuf};

use crate::import::common::wx_log::WxLog;
use crate::pcb::board::Board;
use crate::pcb::item::Drawing;
use crate::pcb::net_settings::NetSettings;
use crate::pcb::shape::ShapeType;
use crate::pcb::track::BoardTrack;

use super::{can_read_board, load_board_file, load_board_with_net_settings};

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

fn all_board_files() -> Vec<PathBuf> {
    let root = board_path("");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&root)
        .expect("the board folder is read")
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .flat_map(|entry| std::fs::read_dir(entry.path()).into_iter().flatten().filter_map(Result::ok).map(|file| file.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("brd")))
        .collect();
    files.sort();
    files
}

#[test]
fn the_importer_sets_the_legacy_design_settings_flag() {
    assert!(load("TRS80_POWER/TRS80_POWER.brd").legacy.design_settings_loaded);
}

#[test]
fn the_net_settings_of_the_importer_reach_the_net_settings_of_the_board() {
    let mut with_classes = 0;
    for path in all_board_files() {
        if std::fs::metadata(&path).expect("the board has metadata").len() > 4_000_000 {
            continue;
        }
        let data = std::fs::read(&path).expect("the board is read");
        let mut board = Board::default();
        let Ok(built) = load_board_with_net_settings(&data, &mut board, &mut WxLog::default()) else { continue };
        let read = NetSettings::load(None, &board.legacy);
        assert_eq!(read.default_net_class, built.default_net_class, "{}", path.display());
        assert_eq!(read.net_classes, built.net_classes, "{}", path.display());
        assert_eq!(read.loaded(), built.loaded(), "{}", path.display());
        if !built.net_classes.is_empty() {
            with_classes += 1;
        }
    }
    assert!(with_classes > 0);
}

#[test]
fn net_classes_made_from_constraint_sets_have_a_positive_track_width_and_width_classes_are_named_in_mils() {
    let mut with_classes = 0;
    for path in all_board_files() {
        if std::fs::metadata(&path).expect("the board has metadata").len() > 4_000_000 {
            continue;
        }
        let data = std::fs::read(&path).expect("the board is read");
        let mut board = Board::default();
        let Ok(net_settings) = load_board_with_net_settings(&data, &mut board, &mut WxLog::default()) else { continue };
        if !net_settings.net_classes.is_empty() {
            with_classes += 1;
        }
        for (name, netclass) in &net_settings.net_classes {
            let width_mils = name.strip_prefix('W').and_then(|rest| rest.strip_suffix("mil")).and_then(|mils| mils.parse::<i32>().ok());
            if let Some(mils) = width_mils {
                assert_eq!((netclass.track_width.get() + 12700) / 25400, mils, "{}: {name}", path.display());
            } else if !name.starts_with("DP_") && !name.starts_with("MG_") {
                assert!(netclass.track_width.has() && netclass.track_width.get() > 0, "{}: {name}", path.display());
            }
        }
    }
    assert!(with_classes > 0);
}
