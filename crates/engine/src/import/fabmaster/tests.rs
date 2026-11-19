// Port of KiCad 10.0.8 qa/tests/pcbnew/pcb_io/fabmaster/test_fabmaster_import.cpp.

use std::path::{Path, PathBuf};

use crate::import::common::wx_log::WxLog;
use crate::pcb::board::Board;
use crate::pcb::footprint::Footprint;
use crate::pcb::layer::{B_CU, F_CU};
use crate::pcb::pad::{Pad, PadAttrib};
use crate::pcb::padstack::{PadShape, PadstackMode};

use super::load_board;

fn load(name: &str) -> Board {
    let reference = std::env::var("KELVIN_REF").expect("KELVIN_REF names the reference directory");
    let path: PathBuf = Path::new(&reference).join("kicad/qa/data/pcbnew/plugins/fabmaster").join(name);
    load_board(&path, &mut WxLog::default()).expect("the board loads")
}

fn find_pad_by_number<'a>(fp: &'a Footprint, number: &str) -> &'a Pad {
    fp.pads.iter().find(|pad| pad.number == number).unwrap_or_else(|| panic!("pad {number}"))
}

#[test]
fn empty_refdes_in_pins() {
    let board = load("cds2f_only_2_comp.txt");
    assert!(!board.footprints.is_empty());
    let total_pads: usize = board.footprints.iter().map(|fp| fp.pads.len()).sum();
    assert!(total_pads > 0, "Footprints should have pads when REFDES is empty in PIN section");
}

#[test]
fn static_shapes_preserved() {
    let board = load("cds2f_14066-20316FBRD.txt");
    let zones_with_nets = board.zones.iter().filter(|zone| zone.net > 0).count();
    assert!(zones_with_nets > 0, "Static shape zones with nets should be preserved");
}

#[test]
fn pad_stack_different_layers() {
    let board = load("cds2f_padstack_test.txt");
    let fp = board.footprints.first().expect("the board has footprints");
    assert_eq!(fp.pads.len(), 3);
    let pad1 = find_pad_by_number(fp, "1");
    assert_eq!(pad1.padstack.mode, PadstackMode::FrontInnerBack);
    assert_eq!(pad1.shape(F_CU), PadShape::Circle);
    assert_eq!(pad1.shape(B_CU), PadShape::Rectangle);
    let front = pad1.size(F_CU);
    assert!(front.x > 0);
    assert_eq!(front.x, front.y);
    let back = pad1.size(B_CU);
    assert!(back.x > 0);
    assert!(back.y > back.x);
    assert_eq!(pad1.attribute, PadAttrib::Pth);
    assert!(pad1.padstack.drill.size.x > 0);
}

#[test]
fn pad_stack_same_layers() {
    let board = load("cds2f_padstack_test.txt");
    let fp = board.footprints.first().expect("the board has footprints");
    let pad2 = find_pad_by_number(fp, "2");
    assert_eq!(pad2.padstack.mode, PadstackMode::Normal);
    assert_eq!(pad2.shape(F_CU), PadShape::Rectangle);
}

#[test]
fn pad_stack_smd_pad() {
    let board = load("cds2f_padstack_test.txt");
    let fp = board.footprints.first().expect("the board has footprints");
    let pad3 = find_pad_by_number(fp, "3");
    assert_eq!(pad3.attribute, PadAttrib::Smd);
    assert_eq!(pad3.shape(F_CU), PadShape::Oval);
}

#[test]
fn area_classes_imported_as_rule_areas() {
    let board = load("cds2f_issue7732_shape_pads2.txt");
    let (mut route_keepouts, mut via_keepouts, mut footprint_keepouts, mut marker_areas) = (0, 0, 0, 0);
    for zone in board.zones.iter().filter(|zone| zone.is_rule_area) {
        let (tracks, vias, pads, fills, footprints) = (
            zone.do_not_allow_tracks,
            zone.do_not_allow_vias,
            zone.do_not_allow_pads,
            zone.do_not_allow_zone_fills,
            zone.do_not_allow_footprints,
        );
        if footprints && !tracks && !vias {
            footprint_keepouts += 1;
        } else if tracks && vias && pads && fills {
            route_keepouts += 1;
        } else if vias && !tracks && !footprints {
            via_keepouts += 1;
        } else if !tracks && !vias && !pads && !footprints && !fills {
            marker_areas += 1;
        }
    }
    assert_eq!(route_keepouts, 5);
    assert_eq!(via_keepouts, 5);
    assert_eq!(footprint_keepouts, 3);
    assert_eq!(marker_areas, 10);
}
