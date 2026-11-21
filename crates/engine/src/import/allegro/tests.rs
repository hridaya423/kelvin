// Port of KiCad 10.0.8 qa/tests/pcbnew/pcb_io/allegro/test_allegro_import.cpp (FootprintRefDes, PadSizes, ViaSizes,
// TrackWidths, PadNumbers, BoardOutline, PadsInsideOutline, PadSizesPositive, ViaDrillNotLargerThanSize, SmdPadDetection,
// PadDrillConsistency, PadContainedInFabOutline, PadOrientationP6P10, SlotHoles, FootprintOrientation,
// UIImportPath_NullBoard, SmdPadLayerConsistency, SmdFootprintTechLayers, BeagleBone_DrillSlotOrientation,
// BeagleBone_ZoneFills, BeagleBone_Teardrops, PreV172_NoTeardrops, BeagleBone_OutermostZoneNets, FootprintLayerPlacement, ArcConnectivity, PreV16FileRejection, RectsZoneVsCopperPolygon, CopperText,
// AllTracksPositiveWidth, LegacyNetclassFlags, NetclassesCreatedForAllBoards).

use std::path::{Path, PathBuf};

use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::import::common::wx_log::WxLog;
use crate::pcb::board::Board;
use crate::pcb::item::Drawing;
use crate::pcb::net_settings::NetSettings;
use crate::pcb::pad::PadAttrib;
use crate::pcb::board_bbox::zone_bbox;
use crate::pcb::item_bbox::{drawing_bbox, pad_bbox};
use crate::pcb::layer::{B_CU, B_FAB, EDGE_CUTS, F_CU, F_FAB, PCB_LAYER_ID_COUNT, PcbLayerId};
use crate::pcb::padstack::{DrillShape, is_back_layer, is_front_layer};
use crate::pcb::shape::{ARC_HIGH_DEF, ShapeType};
use crate::pcb::track::BoardTrack;

use super::{can_read_board, load_board_file, load_board_with_net_settings};

pub(super) fn board_path(name: &str) -> PathBuf {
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

pub(super) fn all_board_files() -> Vec<PathBuf> {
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

#[test]
fn no_pad_has_a_zero_size_and_the_pad_sizes_are_counted() {
    let board = load("TRS80_POWER/TRS80_POWER.brd");
    let (mut zero, mut huge, mut valid) = (0, 0, 0);
    for footprint in &board.footprints {
        for pad in &footprint.pads {
            let size = pad.size(F_CU);
            if size.x == 0 || size.y == 0 {
                zero += 1;
            } else if size.x > 50_000_000 || size.y > 50_000_000 {
                huge += 1;
            } else {
                valid += 1;
            }
        }
    }
    assert_eq!(zero, 0, "valid {valid}, huge {huge}");
}

#[test]
fn vias_with_the_fallback_size_of_one_millimetre_do_not_fail_the_import() {
    let board = load("TRS80_POWER/TRS80_POWER.brd");
    let vias: Vec<i32> = board
        .tracks
        .iter()
        .filter_map(|item| match item {
            BoardTrack::Via(via) => Some(via.padstack.copper_layer(F_CU).shape.size.x),
            BoardTrack::Track(_) => None,
        })
        .collect();
    assert!(vias.iter().all(|width| *width >= 0));
}

#[test]
fn no_track_of_trs80_power_has_a_zero_width() {
    let board = load("TRS80_POWER/TRS80_POWER.brd");
    let zero = board.tracks.iter().filter(|item| matches!(item, BoardTrack::Track(track) if track.width == 0)).count();
    assert_eq!(zero, 0);
}

#[test]
fn pads_without_a_number_do_not_fail_the_import() {
    let board = load("TRS80_POWER/TRS80_POWER.brd");
    let numbered = board.footprints.iter().flat_map(|footprint| &footprint.pads).filter(|pad| !pad.number.is_empty()).count();
    assert!(numbered > 0);
}

fn outline_segments(board: &Board) -> Vec<(V2, V2)> {
    let mut segments = Vec::new();
    for drawing in &board.drawings {
        let Drawing::Shape(shape) = drawing else { continue };
        if shape.layer != EDGE_CUTS {
            continue;
        }
        let base = &shape.base;
        match base.shape {
            ShapeType::Segment | ShapeType::Arc | ShapeType::Bezier => segments.push((base.start, base.end)),
            ShapeType::Rectangle => {
                let corners = base.rect_corners();
                for i in 0..4 {
                    segments.push((corners[i], corners[(i + 1) % 4]));
                }
            }
            ShapeType::Poly => {
                let points: Vec<V2> = base.poly.first().and_then(|outline| outline.first()).map(|chain| chain.points.clone()).unwrap_or_default();
                for i in 0..points.len().saturating_sub(1) {
                    segments.push((points[i], points[(i + 1) % points.len()]));
                }
            }
            ShapeType::Circle => segments.push((base.start, base.start)),
        }
    }
    segments
}

#[test]
fn the_board_outline_of_trs80_power_is_closed() {
    let board = load("TRS80_POWER/TRS80_POWER.brd");
    let segments = outline_segments(&board);
    assert!(!segments.is_empty());
    let mut connected = 0;
    for (i, (a, b)) in segments.iter().enumerate() {
        for (j, (other_a, other_b)) in segments.iter().enumerate() {
            if i == j {
                continue;
            }
            if a == other_a || a == other_b {
                connected += 1;
            }
            if b == other_a || b == other_b {
                connected += 1;
            }
        }
    }
    assert!(connected >= segments.len() * 2, "{connected} connections for {} segments", segments.len());
}

#[test]
fn most_pads_of_trs80_power_lie_inside_the_board_outline() {
    let board = load("TRS80_POWER/TRS80_POWER.brd");
    let mut bbox: Option<Box2I> = None;
    for drawing in &board.drawings {
        let Drawing::Shape(shape) = drawing else { continue };
        if shape.layer != EDGE_CUTS {
            continue;
        }
        let item = shape.base.bounding_box(ARC_HIGH_DEF);
        match bbox.as_mut() {
            Some(merged) => {
                merged.merge(&item);
            }
            None => bbox = Some(item),
        }
    }
    let mut bbox = bbox.expect("the board has an outline");
    bbox.inflate_by(1000);
    let (mut inside, mut outside) = (0, 0);
    for pad in board.footprints.iter().flat_map(|footprint| &footprint.pads) {
        if bbox.contains(pad.pos) {
            inside += 1;
        } else {
            outside += 1;
        }
    }
    assert!(inside > outside, "inside {inside}, outside {outside}");
}

pub(super) struct CachedBoards {
    pub boards: Vec<(String, Board)>,
    pub error_counts: std::collections::BTreeMap<String, usize>,
}

pub(super) fn cached() -> &'static CachedBoards {
    static BOARDS: std::sync::OnceLock<CachedBoards> = std::sync::OnceLock::new();
    BOARDS.get_or_init(|| {
        let mut cached = CachedBoards { boards: Vec::new(), error_counts: std::collections::BTreeMap::new() };
        for path in all_board_files() {
            let Some(name) = path.file_name().map(|name| name.to_string_lossy().into_owned()) else { continue };
            if name == "v13_header.brd" || std::fs::metadata(&path).is_ok_and(|meta| meta.len() == 0) {
                continue;
            }
            let mut log = WxLog::default();
            let Ok(board) = load_board_file(&path, &mut log) else { continue };
            cached.error_counts.insert(name.clone(), log.lines.iter().filter(|line| line.starts_with("Error: ")).count());
            cached.boards.push((name, board));
        }
        cached
    })
}

pub(super) fn cached_boards() -> &'static Vec<(String, Board)> {
    &cached().boards
}

#[test]
fn no_pad_of_any_board_has_a_negative_size() {
    for (name, board) in cached_boards() {
        let negative = board.footprints.iter().flat_map(|footprint| &footprint.pads).filter(|pad| pad.size(F_CU).x < 0 || pad.size(F_CU).y < 0).count();
        assert_eq!(negative, 0, "{name}");
    }
}

#[test]
fn no_via_of_any_board_has_a_drill_larger_than_its_diameter() {
    for (name, board) in cached_boards() {
        let invalid = board
            .tracks
            .iter()
            .filter(|item| matches!(item, BoardTrack::Via(via) if via.padstack.drill.size.x > via.padstack.copper_layer(F_CU).shape.size.x))
            .count();
        assert_eq!(invalid, 0, "{name}");
    }
}

#[test]
fn a_pad_without_a_drill_is_not_marked_through_hole() {
    for (name, board) in cached_boards() {
        let misclassified = board
            .footprints
            .iter()
            .flat_map(|footprint| &footprint.pads)
            .filter(|pad| !(pad.padstack.drill.size.x > 0 && pad.padstack.drill.size.y > 0) && pad.attribute == PadAttrib::Pth)
            .count();
        assert_eq!(misclassified, 0, "{name}");
    }
}

#[test]
fn the_outermost_zone_of_each_copper_layer_of_the_beaglebone_is_gnd_earth() {
    let board = load("BeagleBone_Black_RevC/BeagleBone_Black_RevC.brd");
    for layer_name in ["TOP", "LYR2_GND", "LYR5_PWR", "BOTTOM"] {
        let layer = (0..PCB_LAYER_ID_COUNT).map(PcbLayerId).find(|layer| board.layer_name(*layer) == layer_name).unwrap_or_else(|| panic!("layer {layer_name} exists"));
        let mut largest: Option<(f64, &crate::pcb::zone::Zone)> = None;
        for zone in &board.zones {
            if zone.is_rule_area || zone.net == 0 || !zone.layers.contains(layer) {
                continue;
            }
            let bbox = zone_bbox(zone);
            let area = bbox.width() as f64 * bbox.height() as f64;
            if largest.is_none_or(|(best, _)| area > best) {
                largest = Some((area, zone));
            }
        }
        let (_, zone) = largest.unwrap_or_else(|| panic!("a netted copper zone on {layer_name}"));
        assert_eq!(board.net_name(zone.net), "GND_EARTH", "{layer_name}");
    }
}

#[test]
fn c78_of_the_beaglebone_is_on_the_bottom_layer_and_both_sides_hold_footprints() {
    let board = load("BeagleBone_Black_RevC/BeagleBone_Black_RevC.brd");
    let c78 = board.footprints.iter().find(|footprint| footprint.reference() == "C78").expect("footprint C78 exists");
    assert_eq!(c78.layer, B_CU);
    assert!(c78.is_flipped());
    let top = board.footprints.iter().filter(|footprint| footprint.layer == F_CU).count();
    let bottom = board.footprints.iter().filter(|footprint| footprint.layer == B_CU).count();
    assert!(top > 0 && bottom > 0, "top {top}, bottom {bottom}");
}

#[test]
fn the_arcs_of_every_board_connect_to_tracks_vias_or_pads_of_their_net() {
    let near = |a: V2, b: V2| (((a.x - b.x) as f64).powi(2) + ((a.y - b.y) as f64).powi(2)).sqrt() < 1000.0;
    for (name, board) in cached_boards() {
        let mut endpoints: std::collections::BTreeMap<i32, Vec<V2>> = std::collections::BTreeMap::new();
        for item in &board.tracks {
            match item {
                BoardTrack::Track(track) if track.mid.is_none() => endpoints.entry(track.net).or_default().extend([track.start, track.end]),
                BoardTrack::Via(via) => endpoints.entry(via.net).or_default().push(via.pos),
                BoardTrack::Track(_) => {}
            }
        }
        for pad in board.footprints.iter().flat_map(|footprint| &footprint.pads) {
            if pad.net > 0 {
                endpoints.entry(pad.net).or_default().push(pad.pos);
            }
        }
        let (mut arcs, mut disconnected) = (0, 0);
        for item in &board.tracks {
            let BoardTrack::Track(arc) = item else { continue };
            if arc.mid.is_none() {
                continue;
            }
            arcs += 1;
            let points = endpoints.get(&arc.net).map(Vec::as_slice).unwrap_or_default();
            let start = points.iter().any(|point| near(*point, arc.start));
            let end = points.iter().any(|point| near(*point, arc.end));
            if !start && !end && points.len() > 2 {
                disconnected += 1;
            }
        }
        if arcs > 5 {
            assert!(disconnected <= arcs / 5, "{name}: {disconnected} of {arcs} arcs are disconnected");
        }
    }
}

#[test]
fn through_hole_pads_have_a_drill_and_surface_mount_pads_have_none() {
    for (name, board) in cached_boards() {
        let (mut through_without_drill, mut surface_with_drill) = (0, 0);
        for pad in board.footprints.iter().flat_map(|footprint| &footprint.pads) {
            let has_drill = pad.padstack.drill.size.x > 0;
            if pad.attribute == PadAttrib::Pth && !has_drill {
                through_without_drill += 1;
            }
            if pad.attribute == PadAttrib::Smd && has_drill {
                surface_with_drill += 1;
            }
        }
        assert_eq!(through_without_drill, 0, "{name}");
        assert_eq!(surface_with_drill, 0, "{name}");
    }
}

#[test]
fn the_pads_of_the_beaglebone_footprints_lie_inside_their_fab_outlines() {
    let board = load("BeagleBone_Black_RevC/BeagleBone_Black_RevC.brd");
    let targets = ["J1", "P5", "U5", "U13", "C78"];
    let (mut tested, mut failed) = (0, 0);
    for footprint in board.footprints.iter().filter(|footprint| targets.contains(&footprint.reference())) {
        let fab_layer = if footprint.is_flipped() { B_FAB } else { F_FAB };
        let mut fab: Option<Box2I> = None;
        for drawing in footprint.drawings.iter().filter(|drawing| drawing.layer() == fab_layer) {
            let Some(item) = drawing_bbox(&board, Some(footprint), drawing) else { continue };
            match fab.as_mut() {
                Some(merged) => {
                    merged.merge(&item);
                }
                None => fab = Some(item),
            }
        }
        let Some(mut fab) = fab else { continue };
        if footprint.pads.is_empty() {
            continue;
        }
        fab.inflate_by(3_000_000);
        tested += 1;
        failed += footprint.pads.iter().filter(|pad| !fab.contains(pad.pos)).count();
    }
    assert!(tested >= 4, "tested {tested}");
    assert_eq!(failed, 0);
}

#[test]
fn the_rectangular_pads_of_p6_and_p10_are_wider_than_tall() {
    let board = load("BeagleBone_Black_RevC/BeagleBone_Black_RevC.brd");
    for footprint in board.footprints.iter().filter(|footprint| footprint.reference() == "P6" || footprint.reference() == "P10") {
        for pad in &footprint.pads {
            let Ok(number) = pad.number.parse::<i64>() else { continue };
            if !(1..=19).contains(&number) {
                continue;
            }
            let bbox = pad_bbox(pad, board.design.max_error);
            if bbox.width() == bbox.height() {
                continue;
            }
            assert!(bbox.width() > bbox.height(), "{} pad {}: {} x {}", footprint.reference(), pad.number, bbox.width(), bbox.height());
        }
    }
}

#[test]
fn the_seven_slot_holes_of_the_beaglebone_are_oblong() {
    let board = load("BeagleBone_Black_RevC/BeagleBone_Black_RevC.brd");
    let mut oblong = 0;
    for pad in board.footprints.iter().flat_map(|footprint| &footprint.pads) {
        let drill = pad.padstack.drill.size;
        if drill.x <= 0 || drill.y <= 0 || drill.x == drill.y {
            continue;
        }
        oblong += 1;
        assert_eq!(pad.padstack.drill.shape, DrillShape::Oblong);
    }
    assert_eq!(oblong, 7);
}

#[test]
fn j1_of_the_beaglebone_is_oriented_at_ninety_degrees() {
    let board = load("BeagleBone_Black_RevC/BeagleBone_Black_RevC.brd");
    let j1 = board.footprints.iter().find(|footprint| footprint.reference() == "J1").expect("footprint J1 exists");
    assert!((j1.orient.degrees() - 90.0).abs() < 0.1 * 90.0 / 100.0, "{}", j1.orient.degrees());
}

#[test]
fn a_board_loads_without_a_target_board_and_reports_no_error() {
    let mut log = WxLog::untimed();
    let board = load_board_file(&board_path("ProiectBoard/ProiectBoard.brd"), &mut log).expect("the board loads");
    assert!(board.nets.len() > 1);
    assert!(!board.footprints.is_empty());
    assert!(!board.tracks.is_empty());
    assert_eq!(log.lines.iter().filter(|line| line.starts_with("Error: ")).count(), 0);
}

#[test]
fn surface_mount_pads_have_the_copper_layer_of_their_footprint_side() {
    for (name, board) in cached_boards() {
        let mut inconsistent = 0;
        for footprint in &board.footprints {
            let on_bottom = footprint.is_flipped();
            for pad in footprint.pads.iter().filter(|pad| pad.attribute == PadAttrib::Smd) {
                let top = pad.padstack.layer_set.contains(F_CU);
                let bottom = pad.padstack.layer_set.contains(B_CU);
                if (on_bottom && top && !bottom) || (!on_bottom && bottom && !top) {
                    inconsistent += 1;
                }
            }
        }
        assert_eq!(inconsistent, 0, "{name}");
    }
}

#[test]
fn the_surface_mount_footprints_of_the_evk_base_board_have_tech_layers_on_their_own_side() {
    let (_, board) = cached_boards().iter().find(|(name, _)| name == "EVK_BaseBoard.brd").expect("EVK_BaseBoard.brd loads");
    let (mut inconsistent, mut checked) = (0, 0);
    for footprint in &board.footprints {
        let has_smd = footprint.pads.iter().any(|pad| pad.attribute == PadAttrib::Smd);
        let has_through_hole = footprint.pads.iter().any(|pad| pad.attribute == PadAttrib::Pth);
        if !has_smd || has_through_hole {
            continue;
        }
        checked += 1;
        let on_bottom = footprint.is_flipped();
        for drawing in &footprint.drawings {
            let layer = drawing.layer();
            let wrong_side = (on_bottom && is_front_layer(layer)) || (!on_bottom && is_back_layer(layer));
            if wrong_side && (is_front_layer(layer) || is_back_layer(layer)) {
                inconsistent += 1;
            }
        }
    }
    assert!(checked > 0);
    assert_eq!(inconsistent, 0);
}

#[test]
fn the_drill_slots_of_the_beaglebone_connectors_follow_the_orientation_of_their_pads() {
    let board = load("BeagleBone_Black_RevC/BeagleBone_Black_RevC.brd");
    for (reference, number) in [("P6", "20"), ("P6", "21"), ("P3", "6"), ("P1", "1"), ("P1", "2"), ("P1", "3")] {
        let footprint = board.footprints.iter().find(|footprint| footprint.reference() == reference).unwrap_or_else(|| panic!("footprint {reference} exists"));
        let pad = footprint.pads.iter().find(|pad| pad.number == number).unwrap_or_else(|| panic!("pad {number} exists on {reference}"));
        let size = pad.size(F_CU);
        let drill = pad.padstack.drill.size;
        if drill.x != drill.y {
            assert_eq!(size.y > size.x, drill.y > drill.x, "{reference} pad {number}");
        }
    }
}

#[test]
fn the_beaglebone_has_filled_copper_zones() {
    let board = load("BeagleBone_Black_RevC/BeagleBone_Black_RevC.brd");
    let copper: Vec<_> = board.zones.iter().filter(|zone| !zone.is_rule_area && zone.net != 0).collect();
    assert!(!copper.is_empty());
    assert!(copper.iter().any(|zone| zone.is_filled));
}

#[test]
fn the_beaglebone_has_teardrop_zones_and_anchors_with_teardrops_enabled() {
    let board = load("BeagleBone_Black_RevC/BeagleBone_Black_RevC.brd");
    assert!(board.zones.iter().filter(|zone| zone.is_teardrop_area()).count() > 1000);
    assert!(board.footprints.iter().flat_map(|footprint| &footprint.pads).any(|pad| pad.teardrop.enabled));
    assert!(board.tracks.iter().any(|item| matches!(item, BoardTrack::Via(via) if via.teardrop.enabled)));
}

#[test]
fn a_board_before_version_172_has_no_teardrops() {
    let board = load("ProiectBoard/ProiectBoard.brd");
    assert_eq!(board.zones.iter().filter(|zone| zone.is_teardrop_area()).count(), 0);
    assert_eq!(board.footprints.iter().flat_map(|footprint| &footprint.pads).filter(|pad| pad.teardrop.enabled).count(), 0);
}
