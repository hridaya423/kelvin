// Port of KiCad 10.0.8 qa/tests/pcbnew/test_zone_filler.cpp (NotchedZones, RegressionZoneFillTests, RegressionSliverZoneFillTests, RegressionTeardropFill, RegressionZoneClearanceWithIterativeRefill, RegressionZonePriorityIsolatedIslands, RegressionViaFlashingUnreachableZone, RegressionViaZoneNetShort, HatchZoneThermalConnectivity).

use crate::geom::shape_poly_set::ShapePolySet;

use crate::libeval::drc_rule::Severity;

use super::super::board_connected_item::ItemRef;
use super::super::board_outline::board_polygon_outlines;
use super::super::item::PCB_ZONE_T;
use super::super::layer::{PcbLayerId, F_CU, IN1_CU};
use super::super::track::BoardTrack;
use super::describe::item_map;
use super::code::DrcCode;
use super::tests::{fill_zones, qa_board, run};

#[test]
fn notched_zones() {
    let mut drc = qa_board("notched_zones");
    fill_zones(&mut drc);
    let mut front_copper = ShapePolySet::new();
    for zone in drc.board.zones.iter().filter(|zone| zone.layers.contains(F_CU)) {
        front_copper.boolean_add(&zone.fill_poly_set(F_CU));
    }
    assert_eq!(front_copper.outline_count(), 2);
}

fn zone_fill_leaves_no_violation(name: &str, code: DrcCode) {
    let mut drc = qa_board(name);
    fill_zones(&mut drc);
    drc.design.set_severity(code, Severity::Error);
    let violations = run(&mut drc);
    let found = violations.iter().filter(|violation| violation.code == code).count();
    assert_eq!(found, 0, "{name}");
}

macro_rules! regression_zone_fill {
    ($($test:ident: $board:literal),* $(,)?) => {
        $(#[test]
        fn $test() {
            zone_fill_leaves_no_violation($board, DrcCode::Clearance);
        })*
    };
}

regression_zone_fill! {
    regression_zone_fill_issue18: "issue18",
    regression_zone_fill_issue2568: "issue2568",
    regression_zone_fill_issue3812: "issue3812",
    regression_zone_fill_issue5102: "issue5102",
    regression_zone_fill_issue5313: "issue5313",
    regression_zone_fill_issue5320: "issue5320",
    regression_zone_fill_issue5567: "issue5567",
    regression_zone_fill_issue5830: "issue5830",
    regression_zone_fill_issue6039: "issue6039",
    regression_zone_fill_issue6260: "issue6260",
    regression_zone_fill_issue6284: "issue6284",
    regression_zone_fill_issue7086: "issue7086",
    regression_zone_fill_issue14294: "issue14294",
    regression_zone_fill_fill_bad: "fill_bad",
}

#[test]
fn regression_sliver_zone_fill_issue16182() {
    zone_fill_leaves_no_violation("issue16182", DrcCode::CopperSliver);
}

#[test]
fn regression_teardrop_fill() {
    let mut drc = qa_board("teardrop_issue_JPC2");
    fill_zones(&mut drc);
    assert_eq!(drc.board.zones.iter().filter(|zone| zone.is_teardrop_area()).count(), 5);
}

#[test]
fn regression_zone_clearance_with_iterative_refill() {
    let mut drc = qa_board("issue23053/issue23053");
    fill_zones(&mut drc);
    let violations = run(&mut drc);
    let map = item_map(&drc.board);
    let zone_to_zone = violations
        .iter()
        .filter(|violation| violation.code == DrcCode::Clearance)
        .filter(|violation| {
            let kind = |id: crate::kiid::Kiid| map.get(&id).map(|item| item.kicad_type(&drc.board));
            kind(violation.main_item()) == Some(PCB_ZONE_T) && kind(violation.aux_item()) == Some(PCB_ZONE_T)
        })
        .count();
    assert_eq!(zone_to_zone, 0);
}

#[test]
fn regression_zone_priority_isolated_islands() {
    let mut drc = qa_board("issue21746/issue21746");
    fill_zones(&mut drc);
    let gnd = drc.board.nets.iter().position(|name| name == "GND").expect("the board has the net GND") as i32;
    let zone = drc.board.zones.iter().find(|zone| zone.net == gnd).expect("GND zone not found in test board");
    let (found, outline) = board_polygon_outlines(&drc.board, true);
    assert!(found, "Board outline not found");
    let board_area: f64 = (0..outline.outline_count()).map(|i| outline.coutline(i).area(true)).sum();
    let filled_area: f64 = zone.layers.seq().into_iter().filter(|layer| zone.fills.contains_key(layer)).map(|layer| zone.fill_poly_set(layer).area()).sum();
    assert!(filled_area / board_area >= 0.25, "fill ratio {}", filled_area / board_area);
}

#[test]
fn regression_via_flashing_unreachable_zone() {
    let in2_cu = PcbLayerId(IN1_CU.0 + 2);
    let mut drc = qa_board("issue22010/issue22010");
    fill_zones(&mut drc);
    drc.rebuild_connectivity();
    let mut unreachable = 0;
    for (index, track) in drc.board.tracks.iter().enumerate() {
        let BoardTrack::Via(via) = track else { continue };
        if !via.padstack.remove_unconnected() {
            continue;
        }
        let flashed = |layer| drc.connectivity.flash_layer(&drc.board, ItemRef::Track(index as u32), layer);
        if !flashed(IN1_CU) && !flashed(in2_cu) {
            continue;
        }
        let hole_radius = via.drill_value(&drc.board.legacy, drc.board.net_name(via.net)) / 2;
        let reached = drc.board.zones.iter().filter(|zone| !zone.is_rule_area && zone.net == via.net).any(|zone| {
            [IN1_CU, in2_cu].into_iter().filter(|layer| zone.layers.contains(*layer) && zone.fills.contains_key(layer)).any(|layer| zone.fill_poly_set(layer).contains(via.pos, -1, hole_radius, false))
        });
        if !reached {
            unreachable += 1;
        }
    }
    assert_eq!(unreachable, 0);
}

#[test]
fn regression_via_zone_net_short() {
    let mut drc = qa_board("issue12964/issue12964");
    fill_zones(&mut drc);
    drc.rebuild_connectivity();
    let mut shorting = 0;
    for (index, track) in drc.board.tracks.iter().enumerate() {
        let BoardTrack::Via(via) = track else { continue };
        if !via.padstack.remove_unconnected() {
            continue;
        }
        for zone in drc.board.zones.iter().filter(|zone| !zone.is_rule_area && zone.net != via.net) {
            for layer in zone.layers.seq() {
                if !drc.connectivity.flash_layer(&drc.board, ItemRef::Track(index as u32), layer) || !zone.fills.contains_key(&layer) {
                    continue;
                }
                if zone.fill_poly_set(layer).contains(via.pos, -1, via.width(layer) / 2, false) {
                    shorting += 1;
                }
            }
        }
    }
    assert_eq!(shorting, 0);
}

#[test]
fn hatch_zone_thermal_connectivity() {
    let mut drc = qa_board("hatch_thermal_connectivity/hatch_thermal_connectivity");
    fill_zones(&mut drc);
    drc.rebuild_connectivity();
    assert_eq!(drc.connectivity.unconnected_count(false), 0);
}
