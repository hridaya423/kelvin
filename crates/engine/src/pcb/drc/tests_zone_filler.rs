// Port of KiCad 10.0.8 qa/tests/pcbnew/test_zone_filler.cpp (BasicZoneFills, RegressionNetTie, RegressionCoincidentPadClearance, NotchedZones, RegressionZoneFillTests, RegressionSliverZoneFillTests, RegressionTeardropFill, RegressionZoneClearanceWithIterativeRefill (both modes), RegressionZonePriorityIsolatedIslands, RegressionViaFlashingUnreachableZone, RegressionViaZoneNetShort, HatchZoneThermalConnectivity, RegressionShallowArcZoneFill, RegressionIterativeRefillRespectsKeepouts, RegressionTHPadInnerLayerFlashing, RegressionThermalReliefAnnularRing45, RegressionRoundRectTeardropGeometry, RegressionTeardropSpike, RegressionTeardropCustomPadAnchor, RegressionTeardropArcAnchor, OvalPadTeardropGeometry, LargeCircleTeardropGeometry, ZoneViaNetClearance, RegressionZoneFillMinWidthAfterKnockout, RegressionSameNetOverlappingZones, RegressionDiffNetOverlappingZones, RegressionThermalReliefsToNowhere, OffCenterTeardropSymmetry, ElongatedPadTeardropContainment, TwoSegmentAngledTeardropNoSelfIntersection, OffCenterTwoSegmentTeardropNoSpike, MultiTrackSharedInsideJunctionNoSelfIntersection, CloseViaShortRadialTrackTeardrop, RegressionKeepoutBoundaryMissingFill, RegressionNonCopperZoneKeepoutIslands, RegressionCascadingIslandRefill, IterativeRefillConvergenceLimit, RegressionZoneFillNarrowBridge, RegressionIterativeRefillFullWidthBridge, RegressionHatchedZonePriorityRefill, SameNetBorderIdenticalAcrossFillModes, RegressionSameNetMergeAroundHigherPriorityZone, RegressionSameNetZoneFillScheduler, RegressionHatchBorderAroundOverlap, RegressionSameNetTouchingZonesCorner, RegressionIterativeRefillKeepsClearanceHoles, RegressionApiSubsetFillPanelized, ZoneFillDependencyKnockoutMargin, HatchZoneViaConnectionRespectsSetting, HatchZoneFullViaStaysConnected, CrossingTrackTeardropOnViaStaysOnTrack, CrossingTrackTeardropOnPadStaysOnTrack).

use crate::geom::shape_poly_set::ShapePolySet;

use crate::libeval::drc_rule::Severity;

use super::super::board_connected_item::ItemRef;
use super::super::board_outline::board_polygon_outlines;
use super::super::item::PCB_ZONE_T;
use super::super::expr::item::ItemId;
use super::super::layer::{PcbLayerId, B_CU, F_CU, IN1_CU};
use super::super::teardrop::update_teardrops;
use super::super::zone_fill::{fill, with_board_rules, FillReport, FillRules};
use crate::geom::corner_strategy::CornerStrategy;
use crate::geom::seg::Seg;
use crate::geom::shape::{ErrorLoc, ARC_HIGH_DEF};
use super::super::track::BoardTrack;
use super::describe::item_map;
use super::geometry::zone_outline_poly_set;
use super::job::DrcBoard;
use crate::pcb::units::mm_to_iu;
use super::code::DrcCode;
use super::tests::{fill_zones, fill_zones_with, qa_board, run};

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
    for iterative in [true, false] {
        let mut drc = qa_board("issue23053/issue23053");
        fill_zones_with(&mut drc, iterative);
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
        assert_eq!(zone_to_zone, 0, "iterative refill {iterative}");
    }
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

#[test]
fn regression_shallow_arc_zone_fill() {
    let mut drc = qa_board("issue22475/issue22475");
    let in1_cu = IN1_CU;
    let gnd = drc.board.nets.iter().position(|name| name == "GND").expect("the board has the net GND") as i32;
    let index = drc.board.zones.iter().position(|zone| zone.net == gnd && zone.layers.contains(in1_cu)).expect("GND zone on In1.Cu not found in test board");
    fill_zones(&mut drc);
    let zone = &drc.board.zones[index];
    assert!(zone.fills.contains_key(&in1_cu), "GND zone has no fill on In1.Cu");
    let fill = zone.fill_poly_set(in1_cu);
    assert_eq!(fill.outline_count(), 1);
    let outline_area = zone_outline_poly_set(zone).area();
    assert!(outline_area > 0.0);
    let fill_area: f64 = (0..fill.outline_count()).map(|i| fill.coutline(i).area(true).abs()).sum();
    assert!(fill_area / outline_area >= 0.90, "fill ratio {}", fill_area / outline_area);
}

#[test]
fn regression_iterative_refill_respects_keepouts() {
    let mut drc = qa_board("issue22809/issue22809");
    fill_zones(&mut drc);
    let keepouts: Vec<_> = drc.board.zones.iter().filter(|zone| zone.is_rule_area && zone.do_not_allow_zone_fills).collect();
    assert!(!keepouts.is_empty(), "No zone keepouts found in test board");
    let mut violations = 0;
    for keepout in keepouts {
        let mut outline = zone_outline_poly_set(keepout);
        outline.clear_arcs();
        for layer in keepout.layers.seq() {
            for zone in drc.board.zones.iter().filter(|zone| !zone.is_rule_area && zone.layers.contains(layer) && zone.fills.contains_key(&layer)) {
                let mut intersection = zone.fill_poly_set(layer);
                intersection.boolean_intersection(&outline);
                let area: f64 = (0..intersection.outline_count()).map(|i| intersection.coutline(i).area(true).abs()).sum();
                if area > 1e6 {
                    violations += 1;
                }
            }
        }
    }
    assert_eq!(violations, 0);
}

#[test]
fn regression_th_pad_inner_layer_flashing() {
    let mut drc = qa_board("issue22826/issue22826");
    fill_zones(&mut drc);
    drc.rebuild_connectivity();
    let in2_cu = PcbLayerId(IN1_CU.0 + 2);
    let mut missing = 0;
    for (footprint_index, footprint) in drc.board.footprints.iter().enumerate() {
        for (pad_index, pad) in footprint.pads.iter().enumerate() {
            let net_name = drc.board.net_name(pad.net);
            if !pad.padstack.remove_unconnected() || pad.padstack.drill.size.x <= 0 || pad.padstack.drill.size.y <= 0 || !matches!(net_name, "VBUS_DUT" | "VBUS_DBG") {
                continue;
            }
            let should_flash = drc
                .board
                .zones
                .iter()
                .filter(|zone| !zone.is_rule_area && zone.net == pad.net && zone.layers.contains(in2_cu))
                .any(|zone| zone_outline_poly_set(zone).contains(pad.pos, -1, 0, false));
            let item = ItemRef::Pad { footprint: footprint_index as u32, pad: pad_index as u32 };
            if should_flash && !drc.connectivity.flash_layer(&drc.board, item, in2_cu) {
                missing += 1;
            }
        }
    }
    assert_eq!(missing, 0);
}

fn with_teardrops(name: &str) -> DrcBoard {
    with_edited_teardrops(name, |_| {})
}

fn with_edited_teardrops(name: &str, edit: impl FnOnce(&mut super::super::board::Board)) -> DrcBoard {
    let mut drc = qa_board(name);
    edit(&mut drc.board);
    update_board_teardrops(&mut drc);
    drc
}

fn update_board_teardrops(drc: &mut DrcBoard) {
    let path = std::path::absolute(&drc.path).expect("a test board path is absolute");
    with_board_rules(&mut drc.board, &path, |board, rules| {
        update_teardrops(board, rules);
        FillReport { refill_converged: true, refused: Vec::new() }
    });
}

fn teardrop_zones(drc: &DrcBoard) -> Vec<usize> {
    (0..drc.board.zones.len()).filter(|&index| drc.board.zones[index].is_teardrop_area()).collect()
}

#[test]
fn regression_thermal_relief_annular_ring_45() {
    let mut drc = qa_board("issue24865/issue24865");
    fill_zones(&mut drc);
    drc.rebuild_connectivity();
    let in2_cu = PcbLayerId(IN1_CU.0 + 2);
    let mut missing = 0;
    for (footprint_index, footprint) in drc.board.footprints.iter().enumerate() {
        for (pad_index, pad) in footprint.pads.iter().enumerate() {
            if !pad.padstack.remove_unconnected() || pad.padstack.drill.size.x <= 0 || pad.padstack.drill.size.y <= 0 {
                continue;
            }
            for layer in [IN1_CU, in2_cu] {
                let inside = drc
                    .board
                    .zones
                    .iter()
                    .filter(|zone| !zone.is_rule_area && zone.net == pad.net && zone.layers.contains(layer))
                    .any(|zone| zone_outline_poly_set(zone).contains(pad.pos, -1, 0, false));
                let item = ItemRef::Pad { footprint: footprint_index as u32, pad: pad_index as u32 };
                if inside && !drc.connectivity.flash_layer(&drc.board, item, layer) {
                    missing += 1;
                }
            }
        }
    }
    assert_eq!(missing, 0);
}

#[test]
fn regression_round_rect_teardrop_geometry() {
    let drc = with_teardrops("issue19405_roundrect_teardrop");
    let zones = teardrop_zones(&drc);
    assert!(!zones.is_empty(), "Expected at least one teardrop zone");
    for index in zones {
        let outline = zone_outline_poly_set(&drc.board.zones[index]);
        if outline.outline_count() == 0 {
            continue;
        }
        let chain = outline.coutline(0);
        let count = chain.point_count();
        let concave = (0..count)
            .filter(|&i| {
                let (previous, next) = (chain.cpoint((i + count - 1) % count), chain.cpoint((i + 1) % count));
                let (v1, v2) = (chain.cpoint(i) - previous, next - chain.cpoint(i));
                (v1.x as i64 * v2.y as i64 - v1.y as i64 * v2.x as i64) < -1000
            })
            .count();
        assert!(concave <= 5, "Teardrop has {concave} concave vertices");
    }
}

#[test]
fn regression_teardrop_spike() {
    let drc = with_teardrops("teardrop_spike");
    let zones = teardrop_zones(&drc);
    assert!(!zones.is_empty(), "Expected at least one teardrop zone");
    let max_error = drc.design.max_error;
    let expr = drc.expr_board();
    for index in zones {
        let zone = &drc.board.zones[index];
        let layer = zone.first_layer();
        let mut corridor = ShapePolySet::new();
        for (footprint_index, footprint) in drc.board.footprints.iter().enumerate() {
            for (pad_index, pad) in footprint.pads.iter().enumerate() {
                if pad.net == zone.net && pad.is_on_layer(layer) {
                    let item = ItemId::Pad { footprint: footprint_index as u32, pad: pad_index as u32 };
                    expr.transform_shape_to_polygon(item, &mut corridor, layer, 0, max_error, ErrorLoc::Outside);
                }
            }
        }
        for (track_index, track) in drc.board.tracks.iter().enumerate() {
            let (net, on_layer) = match track {
                BoardTrack::Track(track) => (track.net, track.layer == layer),
                BoardTrack::Via(via) => (via.net, via.is_on_layer(layer, &drc.board)),
            };
            if net == zone.net && on_layer {
                expr.transform_shape_to_polygon(ItemId::Track(track_index as u32), &mut corridor, layer, 0, max_error, ErrorLoc::Outside);
            }
        }
        corridor.inflate(mm_to_iu(0.127), CornerStrategy::RoundAllCorners, max_error, false);
        corridor.simplify();
        let mut outside = zone_outline_poly_set(zone);
        outside.boolean_subtract(&corridor);
        let teardrop_area = zone_outline_poly_set(zone).area().abs();
        let outside_area = outside.area().abs();
        let ratio = if teardrop_area > 0.0 { outside_area / teardrop_area } else { 0.0 };
        assert!(ratio <= 0.02, "a teardrop on layer {} sweeps {:.1}% outside the corridor", layer.0, ratio * 100.0);
    }
}

fn concave_vertices(drc: &DrcBoard, index: usize) -> Option<usize> {
    let outline = zone_outline_poly_set(&drc.board.zones[index]);
    if outline.outline_count() == 0 {
        return None;
    }
    let chain = outline.coutline(0);
    let count = chain.point_count();
    Some(
        (0..count)
            .filter(|&i| {
                let (previous, next) = (chain.cpoint((i + count - 1) % count), chain.cpoint((i + 1) % count));
                let (v1, v2) = (chain.cpoint(i) - previous, next - chain.cpoint(i));
                (v1.x as i64 * v2.y as i64 - v1.y as i64 * v2.x as i64) < -1000
            })
            .count(),
    )
}

#[test]
fn regression_teardrop_custom_pad_anchor() {
    let drc = with_teardrops("teardrop_custom_pad_anchor");
    let max_reach = drc
        .board
        .footprints
        .iter()
        .flat_map(|footprint| footprint.pads.iter())
        .map(|pad| {
            let size = pad.size(F_CU);
            pad.teardrop.max_len + size.x.min(size.y)
        })
        .max()
        .unwrap_or(0);
    assert!(max_reach > 0);
    let zones = teardrop_zones(&drc);
    for &index in &zones {
        let zone = &drc.board.zones[index];
        let layer = zone.first_layer();
        for &point in zone_outline_poly_set(zone).coutline(0).cpoints() {
            let best = drc
                .board
                .tracks
                .iter()
                .filter_map(|track| match track {
                    BoardTrack::Track(track) if track.layer == layer => Some(Seg::new(track.start, track.end).squared_distance(point)),
                    _ => None,
                })
                .min()
                .unwrap_or(i64::MAX);
            assert!((best as f64).sqrt() <= max_reach as f64, "a teardrop vertex is {} nm from the nearest track, at most {max_reach}", (best as f64).sqrt());
        }
    }
    assert_eq!(zones.len(), 2, "Expected a teardrop on each of the two pads covering the track end");
}

#[test]
fn regression_teardrop_arc_anchor() {
    let drc = with_teardrops("teardrop_arc_anchor");
    let pad = &drc.board.footprints.first().expect("the board has a footprint").pads.first().expect("the footprint has a pad");
    let min_edge_length = 2 * drc.design.max_error;
    let zones = teardrop_zones(&drc);
    for &index in &zones {
        let outline = zone_outline_poly_set(&drc.board.zones[index]);
        let chain = outline.coutline(0);
        let mut throat: Option<(Seg, i64)> = None;
        for i in 0..chain.segment_count() {
            let seg = chain.csegment(i);
            if seg.length() < min_edge_length {
                continue;
            }
            let center = seg.center();
            let distance = (center.x as i64 - pad.pos.x as i64).pow(2) + (center.y as i64 - pad.pos.y as i64).pow(2);
            if throat.is_none_or(|(_, best)| distance > best) {
                throat = Some((seg, distance));
            }
        }
        let (throat, _) = throat.expect("the teardrop has an edge");
        for point in [throat.a, throat.b] {
            let on_track = drc.board.tracks.iter().any(|track| match track {
                BoardTrack::Track(track) => track.hit_test(point, 0),
                BoardTrack::Via(via) => via.hit_test(point, 0),
            });
            assert!(on_track, "the teardrop anchor {point:?} is off the track copper");
        }
    }
    assert_eq!(zones.len(), 1);
}

#[test]
fn oval_pad_teardrop_geometry() {
    let drc = with_teardrops("oval_teardrop");
    let zones = teardrop_zones(&drc);
    assert!(!zones.is_empty(), "Expected at least one teardrop zone");
    for index in zones {
        if let Some(concave) = concave_vertices(&drc, index) {
            assert!(concave <= 5, "Oval teardrop has {concave} concave vertices");
        }
    }
}

#[test]
fn large_circle_teardrop_geometry() {
    let drc = with_teardrops("large_circle_teardrop");
    assert!(drc.board.footprints.iter().flat_map(|footprint| footprint.pads.iter()).any(|pad| pad.padstack.copper_layer(F_CU).shape.shape == crate::pcb::padstack::PadShape::Circle), "Expected a circular pad in test board");
    let zones = teardrop_zones(&drc);
    assert!(!zones.is_empty(), "Expected at least one teardrop zone");
    for index in zones {
        if let Some(concave) = concave_vertices(&drc, index) {
            assert!(concave <= 5, "Large circle teardrop has {concave} concave vertices");
        }
    }
}

#[test]
fn zone_via_net_clearance() {
    let mut drc = qa_board("connect/connect");
    fill_zones(&mut drc);
    let violations = run(&mut drc);
    let map = item_map(&drc.board);
    let zone_clearance = violations
        .iter()
        .filter(|violation| violation.code == DrcCode::Clearance)
        .filter(|violation| [violation.main_item(), violation.aux_item()].iter().any(|id| map.get(id).map(|item| item.kicad_type(&drc.board)) == Some(PCB_ZONE_T)))
        .count();
    assert_eq!(zone_clearance, 0);
}

fn islands_keep_their_area_under_min_width_pruning(drc: &DrcBoard) {
    let epsilon = mm_to_iu(0.001);
    for zone in &drc.board.zones {
        let half_min_width = zone.min_thickness / 2;
        if half_min_width - epsilon <= epsilon {
            continue;
        }
        for layer in zone.layers.seq() {
            if !zone.fills.contains_key(&layer) {
                continue;
            }
            let fill = zone.fill_poly_set(layer);
            for outline in 0..fill.outline_count() {
                let mut island = ShapePolySet::new();
                island.add_outline(fill.coutline(outline));
                for hole in 0..fill.hole_count(outline) {
                    island.add_hole(fill.chole(outline, hole), 0);
                }
                let original_area = island.area();
                if original_area <= 0.0 {
                    continue;
                }
                let mut test = island.clone_drop_triangulation();
                test.deflate(half_min_width - epsilon, CornerStrategy::ChamferAllCorners, ARC_HIGH_DEF);
                test.inflate(half_min_width - epsilon, CornerStrategy::RoundAllCorners, ARC_HIGH_DEF, true);
                let loss = (original_area - test.area()) / original_area;
                assert!(loss < 0.01, "zone {} layer {} island {outline} lost {:.2}% area from min-width pruning", drc.board.net_name(zone.net), layer.0, loss * 100.0);
            }
        }
    }
}

#[test]
fn regression_zone_fill_min_width_after_knockout() {
    let mut drc = qa_board("issue23332_min_width/issue23332_min_width");
    fill_zones(&mut drc);
    islands_keep_their_area_under_min_width_pruning(&drc);
}

#[test]
fn regression_same_net_overlapping_zones() {
    let mut drc = qa_board("issue23418/testing");
    fill_zones(&mut drc);
    islands_keep_their_area_under_min_width_pruning(&drc);
}

#[test]
fn regression_diff_net_overlapping_zones() {
    for iterative in [false, true] {
        let mut drc = qa_board("issue23418_diffnet/testing");
        fill_zones_with(&mut drc, iterative);
        islands_keep_their_area_under_min_width_pruning(&drc);
    }
}

#[test]
fn regression_thermal_reliefs_to_nowhere() {
    let mut drc = qa_board("issue23535_minimal/issue23535_minimal");
    fill_zones(&mut drc);
    let gnd = drc.board.nets.iter().position(|name| name == "GND").expect("the board has the net GND") as i32;
    let zone = drc.board.zones.iter().find(|zone| zone.net == gnd).expect("GND zone");
    assert!(zone.fills.contains_key(&F_CU));
    let fill = zone.fill_poly_set(F_CU);
    let point = |x: f64, y: f64| crate::geom::V2::new(mm_to_iu(x), mm_to_iu(y));
    assert!(!fill.contains(point(7.4, 5.0), -1, 0, false), "a thermal relief spoke leads to nowhere (issue 23535)");
    assert!(fill.contains(point(5.6, 5.0), -1, 0, false), "the valid spoke was removed");
}

fn first_via_curved(curved: bool) -> impl FnOnce(&mut super::super::board::Board) {
    move |board| {
        if let Some(BoardTrack::Via(via)) = board.tracks.iter_mut().find(|track| matches!(track, BoardTrack::Via(_))) {
            via.teardrop.curved_edges = curved;
        }
    }
}

fn polygon_self_intersects(drc: &DrcBoard, index: usize) -> bool {
    let outline = zone_outline_poly_set(&drc.board.zones[index]);
    if outline.outline_count() == 0 {
        return false;
    }
    let chain = outline.coutline(0);
    let n = chain.point_count();
    for i in 0..n {
        let a = Seg::new(chain.cpoint(i), chain.cpoint((i + 1) % n));
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            if a.intersect(&Seg::new(chain.cpoint(j), chain.cpoint((j + 1) % n)), false, false).is_some() {
                return true;
            }
        }
    }
    false
}

#[test]
fn off_center_teardrop_symmetry() {
    let drc = with_teardrops("off_center_teardrop");
    let zones = teardrop_zones(&drc);
    assert!(!zones.is_empty(), "Expected at least one teardrop zone for off-center track");
    let track_y = mm_to_iu(99.0);
    for index in zones {
        let outline = zone_outline_poly_set(&drc.board.zones[index]);
        if outline.outline_count() == 0 {
            continue;
        }
        let (mut above, mut below) = (0, 0);
        for &point in outline.coutline(0).cpoints() {
            let dy = point.y - track_y;
            if dy < 0 {
                above = above.max(-dy);
            } else {
                below = below.max(dy);
            }
        }
        assert!(above > 0 && below > 0, "Teardrop should extend on both sides of the track axis");
        let ratio = above.min(below) as f64 / above.max(below) as f64;
        assert!(ratio > 0.7, "Teardrop asymmetry ratio {ratio:.2} is too low (above={above}, below={below})");
    }
}

#[test]
fn elongated_pad_teardrop_containment() {
    let drc = with_teardrops("teardrop_elongated_pad");
    let pad = drc.board.footprints.iter().flat_map(|footprint| footprint.pads.iter()).find(|pad| pad.number == "7").expect("Could not find pad 7 in test board");
    let max_error = drc.design.max_error;
    let tolerance = max_error.max(mm_to_iu(0.001));
    let mut pad_poly = ShapePolySet::new();
    pad.transform_shape_to_polygon(&mut pad_poly, crate::pcb::layer::B_CU, tolerance, max_error, ErrorLoc::Outside, max_error);
    let track_anchor = crate::geom::V2::new(mm_to_iu(136.45), mm_to_iu(99.16));
    let zones = teardrop_zones(&drc);
    assert!(!zones.is_empty(), "Expected at least one teardrop zone for elongated pad");
    for index in zones {
        let outline = zone_outline_poly_set(&drc.board.zones[index]);
        assert!(outline.outline_count() > 0, "Teardrop zone has no outline");
        for &point in outline.coutline(0).cpoints() {
            if point.distance(pad.pos) < point.distance(track_anchor) {
                assert!(pad_poly.contains(point, -1, 0, false), "Teardrop vertex {point:?} is outside the pad outline with {tolerance} nm tolerance");
            }
        }
    }
}

#[test]
fn two_segment_angled_teardrop_no_self_intersection() {
    for curved in [true, false] {
        let drc = with_edited_teardrops("two_segment_teardrop", first_via_curved(curved));
        let zones = teardrop_zones(&drc);
        assert!(!zones.is_empty(), "Expected at least one teardrop zone (curved={curved})");
        assert!(!zones.iter().any(|&index| polygon_self_intersects(&drc, index)), "Teardrop polygon has self-intersecting edges (curved={curved})");
    }
}

#[test]
fn off_center_two_segment_teardrop_no_spike() {
    for curved in [true, false] {
        let drc = with_edited_teardrops("teardrop_offcenter_two_segment", first_via_curved(curved));
        let (via_pos, via_radius) = drc
            .board
            .tracks
            .iter()
            .find_map(|track| match track {
                BoardTrack::Via(via) => Some((via.pos, via.width(PcbLayerId(-1)) / 2)),
                BoardTrack::Track(_) => None,
            })
            .expect("the board has a via");
        assert!(via_radius > 0);
        let zones = teardrop_zones(&drc);
        assert_eq!(zones.len(), 0, "Expected no teardrop on grazing-entry track (curved={curved})");
        for index in zones {
            for &point in zone_outline_poly_set(&drc.board.zones[index]).coutline(0).cpoints() {
                if point.x - via_pos.x < 0 {
                    assert!(point.distance(via_pos) <= via_radius as f64 * 1.2);
                }
            }
        }
    }
}

#[test]
fn multi_track_shared_inside_junction_no_self_intersection() {
    for curved in [true, false] {
        let drc = with_edited_teardrops("teardrop_multi_inside_via", first_via_curved(curved));
        let zones = teardrop_zones(&drc);
        assert!(!zones.is_empty(), "Expected at least one teardrop zone (curved={curved})");
        let crossing = zones.iter().filter(|&&index| polygon_self_intersects(&drc, index)).count();
        assert_eq!(crossing, 0, "{crossing} of {} teardrop polygons self-intersect (curved={curved})", zones.len());
    }
}

#[test]
fn close_via_short_radial_track_teardrop() {
    for fixture in ["teardrop_close_via", "teardrop_close_via_rotated_pad"] {
        for curved in [true, false] {
            let drc = with_edited_teardrops(fixture, |board| {
                for track in &mut board.tracks {
                    if let BoardTrack::Via(via) = track {
                        via.teardrop.curved_edges = curved;
                    }
                }
                for pad in board.footprints.iter_mut().flat_map(|footprint| footprint.pads.iter_mut()) {
                    pad.teardrop.curved_edges = curved;
                }
            });
            let pad_pos = drc.board.footprints[0].pads[0].pos;
            let has_pad_teardrop = teardrop_zones(&drc).into_iter().any(|index| zone_outline_poly_set(&drc.board.zones[index]).contains(pad_pos, -1, 0, false));
            assert!(has_pad_teardrop, "Expected the pad-anchored teardrop on the short track in {fixture} (curved={curved})");
        }
    }
}

#[test]
fn regression_keepout_boundary_missing_fill() {
    let total_area = |drc: &DrcBoard| -> f64 {
        drc.board
            .zones
            .iter()
            .filter(|zone| !zone.is_rule_area)
            .flat_map(|zone| zone.layers.seq().into_iter().filter(|layer| zone.fills.contains_key(layer)).map(|layer| zone.fill_poly_set(layer).area().abs()).collect::<Vec<_>>())
            .sum()
    };
    for iterative in [false, true] {
        let mut drc = qa_board("issue23515/issue23515");
        let stored = total_area(&drc);
        assert!(stored > 0.0, "Stored v9 fill has zero area");
        fill_zones_with(&mut drc, iterative);
        let ratio = total_area(&drc) / stored;
        assert!(ratio > 0.99999, "Refill with iterative {iterative} lost {:.4}% versus the stored v9 fill", (1.0 - ratio) * 100.0);
    }
}

#[test]
fn regression_non_copper_zone_keepout_islands() {
    let mut drc = qa_board("issue24089/issue24089");
    let count_islands = |drc: &DrcBoard| -> i32 {
        drc.board
            .zones
            .iter()
            .filter(|zone| !zone.is_rule_area)
            .flat_map(|zone| zone.layers.seq().into_iter().filter(|layer| zone.fills.contains_key(layer)).map(|layer| zone.fill_poly_set(layer).outline_count()).collect::<Vec<_>>())
            .sum()
    };
    let stored = count_islands(&drc);
    assert!(stored >= 3, "Stored v9 fill should have at least 3 silk islands; found {stored}");
    fill_zones(&mut drc);
    assert_eq!(count_islands(&drc), stored, "Refill lost silk islands");
}

#[test]
fn regression_cascading_island_refill() {
    let mut drc = qa_board("zone_refill_cascading_islands");
    fill_zones(&mut drc);
    let islands = |name: &str| {
        let zone = drc.board.zones.iter().find(|zone| zone.name == name).unwrap_or_else(|| panic!("Zone '{name}' not found in test board"));
        assert!(zone.fills.contains_key(&F_CU), "Zone '{name}' has no fill on F.Cu");
        zone.fill_poly_set(F_CU).outline_count()
    };
    for name in ["hi1"] {
        assert!(islands(name) >= 1);
    }
    for name in ["hi3", "hi5", "hi7"] {
        assert_eq!(islands(name), 2, "Zone '{name}' should have 2 filled islands");
    }
    for name in ["lo1", "lo2", "lo3", "lo4", "lo5", "lo6", "hi2", "hi4", "hi6"] {
        assert_eq!(islands(name), 1, "Zone '{name}' should have 1 filled island");
    }
}

#[test]
fn iterative_refill_convergence_limit() {
    let mut drc = qa_board("zone_refill_convergence_limit");
    let path = std::path::absolute(&drc.path).expect("a test board path is absolute");
    let report = with_board_rules(&mut drc.board, &path, super::super::zone_fill::fill_all_zones);
    assert!(!report.refill_converged, "the iterative refill should hit its iteration limit on this board");
}

#[test]
fn regression_zone_fill_narrow_bridge() {
    let mut drc = qa_board("issue24312/issue24312");
    drc.design.set_severity(DrcCode::ConnectionWidth, Severity::Error);
    fill_zones(&mut drc);
    let violations = run(&mut drc);
    let found = violations.iter().filter(|violation| violation.code == DrcCode::ConnectionWidth).count();
    assert_eq!(found, 0, "Zone fill produced {found} connection_width violations; expected 0 (issue 24312).");
}

#[test]
fn regression_iterative_refill_full_width_bridge() {
    let mut drc = qa_board("issue24835/issue24835-min");
    drc.design.min_conn = mm_to_iu(0.1016);
    drc.design.set_severity(DrcCode::ConnectionWidth, Severity::Error);
    fill_zones(&mut drc);
    let center = crate::geom::V2::new(mm_to_iu(104.220616), mm_to_iu(103.646866));
    let radius = mm_to_iu(0.2);
    for layer in [IN1_CU, PcbLayerId(IN1_CU.0 + 6)] {
        let mut largest = 0.0f64;
        for zone in drc.board.zones.iter().filter(|zone| zone.layers.contains(layer) && zone.fills.contains_key(&layer)) {
            let mut local = ShapePolySet::new();
            local.new_outline();
            for (dx, dy) in [(-radius, -radius), (radius, -radius), (radius, radius), (-radius, radius)] {
                local.append(crate::geom::V2::new(center.x + dx, center.y + dy), -1, -1);
            }
            local.boolean_intersection(&zone.fill_poly_set(layer));
            largest = largest.max(local.area().abs());
        }
        assert!(largest > 0.05 * 1e6 * 1e6, "Expected copper around the bridge on layer {}; the bridge must be widened, not removed.", layer.0);
    }
    let violations = run(&mut drc);
    let found = violations.iter().filter(|violation| violation.code == DrcCode::ConnectionWidth).count();
    assert_eq!(found, 0, "Iterative refill produced {found} connection_width violations; expected full-width bridges (issue 24835).");
}

#[test]
fn regression_hatched_zone_priority_refill() {
    for iterative in [true, false] {
        let mut drc = qa_board("issue24935/issue24935");
        fill_zones_with(&mut drc, iterative);
        let hatched = drc.board.zones.iter().rev().find(|zone| zone.fill_mode == crate::pcb::zone::ZoneFillMode::HatchPattern).expect("a hatched zone");
        let solid = drc.board.zones.iter().rev().find(|zone| zone.fill_mode != crate::pcb::zone::ZoneFillMode::HatchPattern).expect("a solid zone");
        assert!(hatched.priority > solid.priority);
        assert_eq!(hatched.net, solid.net);
        assert!(hatched.fills.contains_key(&F_CU) && solid.fills.contains_key(&F_CU));
        let hatched_fill = hatched.fill_poly_set(F_CU).clone_drop_triangulation();
        let hatched_outline = zone_outline_poly_set(hatched).clone_drop_triangulation();
        assert!(hatched_fill.area() < 0.8 * hatched_outline.area());
        let mut window = hatched_outline;
        window.deflate(mm_to_iu(0.05), CornerStrategy::ChamferAllCorners, ARC_HIGH_DEF);
        let mut leaked = solid.fill_poly_set(F_CU).clone_drop_triangulation();
        leaked.boolean_intersection(&window);
        let leaked_area = leaked.area() / 1e12;
        assert!(leaked_area < 0.01, "iterative refill {iterative}: lower-priority zone poured {leaked_area:.3} mm^2 inside the higher-priority hatched zone (issue 24935)");
    }
}

#[test]
fn regression_same_net_merge_around_higher_priority_zone() {
    let mut drc = qa_board("issue23790/issue23790");
    fill_zones(&mut drc);
    let layer = F_CU;
    let margin = mm_to_iu(0.05);
    let mut merged_by_net: std::collections::BTreeMap<i32, ShapePolySet> = std::collections::BTreeMap::new();
    for zone in drc.board.zones.iter().filter(|zone| !zone.is_rule_area && zone.fills.contains_key(&layer)) {
        merged_by_net.entry(zone.net).or_insert_with(ShapePolySet::new).boolean_add(&zone.fill_poly_set(layer));
    }
    let legit_voids = |lower: &crate::pcb::zone::Zone, higher: &crate::pcb::zone::Zone| {
        let mut voids = ShapePolySet::new();
        for other in drc.board.zones.iter().filter(|other| other.layers.contains(layer)) {
            if other.is_rule_area {
                if other.do_not_allow_zone_fills {
                    voids.boolean_add(&zone_outline_poly_set(other));
                }
                continue;
            }
            if other.net == lower.net || other.priority <= lower.priority || other.priority <= higher.priority || !other.fills.contains_key(&layer) {
                continue;
            }
            let mut fill = other.fill_poly_set(layer);
            fill.inflate(mm_to_iu(0.6), CornerStrategy::RoundAllCorners, ARC_HIGH_DEF, false);
            voids.boolean_add(&fill);
        }
        voids
    };
    let zones: Vec<_> = drc.board.zones.iter().filter(|zone| !zone.is_rule_area && zone.net > 0 && zone.layers.contains(layer)).collect();
    let mut checked_pairs = 0;
    for i in 0..zones.len() {
        for j in i + 1..zones.len() {
            let (a, b) = (zones[i], zones[j]);
            if a.net != b.net {
                continue;
            }
            let mut overlap = zone_outline_poly_set(a);
            overlap.boolean_intersection(&zone_outline_poly_set(b));
            if overlap.outline_count() == 0 {
                continue;
            }
            let (lower, higher) = if a.priority <= b.priority { (a, b) } else { (b, a) };
            overlap.boolean_subtract(&legit_voids(lower, higher));
            overlap.deflate(margin, CornerStrategy::ChamferAllCorners, ARC_HIGH_DEF);
            if overlap.outline_count() == 0 {
                continue;
            }
            let mut uncovered = overlap;
            uncovered.boolean_subtract(&merged_by_net[&a.net]);
            let uncovered_area = uncovered.area() / 1e12;
            assert!(uncovered_area < 0.01, "same-net zones (priorities {} and {}) left {uncovered_area:.4} mm^2 of their overlap unfilled (issue 23790)", a.priority, b.priority);
            checked_pairs += 1;
        }
    }
    assert!(checked_pairs >= 2, "Expected at least two overlapping same-net zone pairs to exercise the merge, found {checked_pairs}.");
}

#[test]
fn regression_same_net_zone_fill_scheduler() {
    let mut drc = qa_board("issue24758/issue24758");
    let mut first_area = None;
    for pass in 0..4 {
        fill_zones(&mut drc);
        let mut merged = ShapePolySet::new();
        for zone in drc.board.zones.iter().filter(|zone| !zone.is_rule_area && zone.fills.contains_key(&F_CU)) {
            merged.boolean_add(&zone.fill_poly_set(F_CU));
        }
        assert!(merged.area() > 0.0, "Fill pass {pass} produced no copper.");
        assert_eq!(*first_area.get_or_insert(merged.area()), merged.area(), "Fill pass {pass} differs from pass 0.");
    }
}

#[test]
fn regression_hatch_border_around_overlap() {
    let mut drc = qa_board("issue24758/issue24758");
    fill_zones(&mut drc);
    let outline_no_arcs = |zone: &crate::pcb::zone::Zone| {
        let mut outline = zone_outline_poly_set(zone);
        outline.clear_arcs();
        outline
    };
    let mut checked_pairs = 0;
    for hatch in drc.board.zones.iter().filter(|zone| !zone.is_rule_area && zone.fill_mode == crate::pcb::zone::ZoneFillMode::HatchPattern && zone.fills.contains_key(&F_CU)) {
        let hatch_outline = outline_no_arcs(hatch);
        let fill = hatch.fill_poly_set(F_CU);
        for other in drc.board.zones.iter().filter(|other| other.uuid != hatch.uuid && !other.is_rule_area && other.layers.contains(F_CU) && other.priority > hatch.priority) {
            let mut carved = outline_no_arcs(other);
            carved.boolean_intersection(&hatch_outline);
            if carved.area() < (mm_to_iu(0.1) as f64) * (mm_to_iu(0.1) as f64) {
                continue;
            }
            let mut outer = carved.clone();
            outer.inflate(mm_to_iu(0.35), CornerStrategy::RoundAllCorners, ARC_HIGH_DEF, false);
            let mut inner = carved.clone();
            inner.inflate(mm_to_iu(0.20), CornerStrategy::RoundAllCorners, ARC_HIGH_DEF, false);
            let mut band = outer;
            band.boolean_subtract(&inner);
            band.boolean_intersection(&hatch_outline);
            if band.area() <= 0.0 {
                continue;
            }
            let mut covered = band.clone();
            covered.boolean_intersection(&fill);
            let coverage = covered.area() / band.area();
            checked_pairs += 1;
            assert!(coverage >= 0.85, "Hatch zone {} carved by {}: border ring only {:.0}% filled (issue 24758).", hatch.name, other.name, coverage * 100.0);
        }
    }
    assert!(checked_pairs >= 3, "Expected at least three carved hatch borders to check, found {checked_pairs}.");
}

#[test]
fn regression_same_net_touching_zones_corner() {
    let mut drc = qa_board("issue23790/touching_zones");
    fill_zones(&mut drc);
    let rails: Vec<_> = drc.board.zones.iter().filter(|zone| drc.board.net_name(zone.net) == "gate_drv_rail").collect();
    assert_eq!(rails.len(), 2);
    let reach = rails[0].min_thickness;
    let mut near_a = zone_outline_poly_set(rails[0]);
    let mut near_b = zone_outline_poly_set(rails[1]);
    near_a.inflate(reach, CornerStrategy::RoundAllCorners, ARC_HIGH_DEF, false);
    near_b.inflate(reach, CornerStrategy::RoundAllCorners, ARC_HIGH_DEF, false);
    let mut seam = zone_outline_poly_set(rails[0]);
    seam.boolean_add(&zone_outline_poly_set(rails[1]));
    seam.boolean_intersection(&near_a);
    seam.boolean_intersection(&near_b);
    seam.boolean_subtract(&rails[0].fill_poly_set(F_CU));
    seam.boolean_subtract(&rails[1].fill_poly_set(F_CU));
    let uncovered = seam.area() / 1e12;
    assert!(uncovered < 0.01, "{uncovered:.4} mm^2 unfilled at the shared edge");
}

#[test]
fn regression_iterative_refill_keeps_clearance_holes() {
    let mut drc = qa_board("issue25670/issue25670");
    fill_zones(&mut drc);
    let violations = run(&mut drc);
    let map = item_map(&drc.board);
    let zone_violations = violations
        .iter()
        .filter(|violation| matches!(violation.code, DrcCode::Clearance | DrcCode::ShortingItems))
        .filter(|violation| [violation.main_item(), violation.aux_item()].iter().any(|id| map.get(id).map(|item| item.kicad_type(&drc.board)) == Some(PCB_ZONE_T)))
        .count();
    assert_eq!(zone_violations, 0);
}

#[test]
fn regression_api_subset_fill_panelized() {
    let mut drc = qa_board("issue24643/issue24643");
    let to_fill: Vec<u32> = drc
        .board
        .zones
        .iter()
        .enumerate()
        .filter(|(_, zone)| !zone.is_rule_area && zone.layers.contains(B_CU) && !zone.is_filled)
        .map(|(index, _)| index as u32)
        .collect();
    assert!(!to_fill.is_empty(), "Expected at least one unfilled B.Cu zone to exercise the API path.");
    let path = std::path::absolute(&drc.path).expect("a test board path is absolute");
    with_board_rules(&mut drc.board, &path, |board, rules| crate::pcb::zone_fill::fill(board, rules, &to_fill));
    for index in to_fill {
        assert!(drc.board.zones[index as usize].is_filled, "zone {index} was not filled");
    }
}

fn zone_text(net: &str, priority: u32, points: &[(i64, i64)]) -> String {
    let points: String = points.iter().map(|(x, y)| format!("(xy {} {}) ", *x as f64 / 1e6, *y as f64 / 1e6)).collect();
    format!("(zone (net \"{net}\") (layer \"F.Cu\") (uuid \"{}\") (hatch edge 0.5) (priority {priority}) (min_thickness 0.25) (fill yes) (polygon (pts {points})))
", crate::kiid::Kiid::random())
}

#[test]
fn zone_fill_dependency_knockout_margin() {
    let clearance = mm_to_iu(2.0) as i64;
    let extra_margin = mm_to_iu(0.0005) as i64;
    let max_error = mm_to_iu(0.005) as i64;
    let separation = clearance + extra_margin + max_error / 2;
    let ax = mm_to_iu(100.0) as i64 + separation;
    let mm = |value: f64| mm_to_iu(value) as i64;
    let zone_a = zone_text("NET_A", 0, &[(ax, 0), (ax + mm(2.0), 0), (ax + mm(2.0), mm(10.0)), (ax, mm(10.0))]);
    let mut points = vec![(mm(1.0), 0), (mm(100.0), 0), (mm(100.0), mm(100.0)), (mm(1.0), mm(100.0))];
    for tooth in 0..1000 {
        let top = mm(100.0) - tooth * mm(0.1);
        points.push((0, top - mm(0.05)));
        points.push((mm(1.0), top - mm(0.1)));
    }
    let zone_b = zone_text("NET_B", 1, &points);
    let source = std::path::PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad/qa/data/pcbnew/issue23790");
    let mut project: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(source.join("touching_zones.kicad_pro")).expect("the project exists")).expect("the project parses");
    project["net_settings"]["classes"][0]["clearance"] = serde_json::json!(2.0);
    let dir = std::env::temp_dir().join(format!("kelvin-knockout-margin-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    let board_text = format!("(kicad_pcb (version 20260206) (generator \"pcbnew\") (generator_version \"10.0\") (general (thickness 1.6)) (paper \"A2\") (layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal) (25 \"Edge.Cuts\" user)) (setup (pad_to_mask_clearance 0))
{zone_a}{zone_b})
");
    std::fs::write(dir.join("knockout.kicad_pcb"), board_text).expect("the board is written");
    std::fs::write(dir.join("knockout.kicad_pro"), project.to_string()).expect("the project is written");
    let mut drc = DrcBoard::load(&dir.join("knockout.kicad_pcb")).unwrap_or_else(|error| panic!("{error}"));
    fill_zones(&mut drc);
    let _ = std::fs::remove_dir_all(&dir);
    let fill_a = drc.board.zones[0].fill_poly_set(F_CU);
    let fill_b = drc.board.zones[1].fill_poly_set(F_CU);
    assert!(fill_a.outline_count() > 0 && fill_b.outline_count() > 0);
    let mut reach = fill_a.clone_drop_triangulation();
    reach.inflate((clearance + extra_margin + max_error * 3 / 4) as i32, CornerStrategy::RoundAllCorners, ARC_HIGH_DEF, false);
    reach.boolean_intersection(&fill_b);
    assert_eq!(reach.outline_count(), 0, "Lower-priority zone filled before the higher-priority knockout was published; the fill depends on thread scheduling.");
}

fn text_board(name: &str, items: &str) -> DrcBoard {
    let dir = std::env::temp_dir().join(format!("kelvin-zone-filler-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    let board_text = format!("(kicad_pcb (version 20260206) (generator \"pcbnew\") (generator_version \"10.0\") (general (thickness 1.6)) (paper \"A3\") (layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal) (25 \"Edge.Cuts\" user)) (setup (pad_to_mask_clearance 0))
{items})
");
    let path = dir.join(format!("{name}.kicad_pcb"));
    std::fs::write(&path, board_text).expect("the board is written");
    let drc = DrcBoard::load(&path).unwrap_or_else(|error| panic!("{error}"));
    let _ = std::fs::remove_dir_all(&dir);
    drc
}

fn gnd_via(x: f64, y: f64, diameter: f64, drill: f64) -> String {
    format!("(via (at {x} {y}) (size {diameter}) (drill {drill}) (layers \"F.Cu\" \"B.Cu\") (net \"GND\") (uuid \"{}\"))
", crate::kiid::Kiid::random())
}

fn gnd_hatch_zone(connect: &str, min_thickness: f64, hatch_gap: f64, hatch_thickness: f64, low: f64, high: f64) -> String {
    format!(
        "(zone (net \"GND\") (layer \"F.Cu\") (uuid \"{}\") (hatch edge 0.5) (connect_pads {connect} (clearance 0.2)) (min_thickness {min_thickness}) (fill yes (mode hatch) (thermal_gap 0.5) (thermal_bridge_width 0.5) (hatch_thickness {hatch_thickness}) (hatch_gap {hatch_gap}) (hatch_orientation 0)) (polygon (pts (xy {low} {low}) (xy {high} {low}) (xy {high} {high}) (xy {low} {high}))))
",
        crate::kiid::Kiid::random()
    )
}

fn total_fill_area(drc: &DrcBoard) -> f64 {
    let fill = drc.board.zones[0].fill_poly_set(F_CU);
    (0..fill.outline_count()).map(|index| fill.coutline(index).area(true).abs()).sum()
}

#[test]
fn a_hatched_zone_whose_hole_grid_does_not_end_keeps_its_fill_and_the_other_zones_are_filled() {
    for hatch_gap in [-0.3, -1.0] {
        let bad = gnd_hatch_zone("yes", 0.2, hatch_gap, 0.3, 1.0, 9.0);
        let bad = bad.trim_end().strip_suffix(')').expect("a zone ends with a parenthesis");
        let bad = format!("{bad} (filled_polygon (layer \"F.Cu\") (pts (xy 2 2) (xy 8 2) (xy 8 8) (xy 2 8))))\n");
        let good = gnd_hatch_zone("yes", 0.2, 0.5, 0.3, 11.0, 19.0);
        let mut drc = text_board("hatch-without-an-end", &format!("{bad}{good}"));
        let kept = drc.board.zones[0].fills.clone();
        assert!(!kept[&F_CU].outlines.is_empty(), "the zone starts with a fill");
        fill_zones(&mut drc);
        assert_eq!(drc.board.zones[0].fills, kept, "gap {hatch_gap}: the previous fill stays");
        assert!(drc.board.zones[1].fills.get(&F_CU).is_some_and(|fill| !fill.outlines.is_empty()), "gap {hatch_gap}: the other zone is filled");
        let path = std::path::absolute(&drc.path).expect("a test board path is absolute");
        let report = with_board_rules(&mut drc.board, &path, |board, rules| fill(board, rules, &[0, 1]));
        assert_eq!(report.refused, [drc.board.zones[0].uuid], "gap {hatch_gap}: the report names the zone");
        let report = with_board_rules(&mut drc.board, &path, |board, rules| fill(board, &FillRules { prototype_zone_fill: true, ..*rules }, &[0, 1]));
        assert_eq!(report.refused, [], "gap {hatch_gap}: a prototype fill hatches no copper zone, so none is refused");
    }
}

#[test]
fn a_negative_hatch_pitch_that_kicad_finishes_gives_the_fill_of_kicad() {
    let cases = [
        ("never", "(pts (xy 1 1) (xy 9 1) (xy 9 9) (xy 1 9))", "8.959191 1.018907;8.995155 1.068407;9 1.099;9 8.901;8.981093 8.959191;8.931593 8.995155;8.901 9;1.099 9;1.040809 8.981093;1.004845 8.931593;1 8.901;1 1.099;1.018907 1.040809;1.068407 1.004845;1.099 1;8.901 1"),
        ("outer", "(pts (xy 15 1) (xy 25 1) (xy 25 9) (xy 15 9))", "24.959191 1.018907;24.995155 1.068407;25 1.099;25 8.901;24.981093 8.959191;24.931593 8.995155;24.901 9;15.099 9;15.040809 8.981093;15.004845 8.931593;15 8.901;15 1.099;15.018907 1.040809;15.068407 1.004845;15.099 1;24.901 1"),
        ("both", "(pts (xy 15 15) (xy 25 15) (xy 25 25) (xy 15 25))", "24.959191 15.018907;24.995155 15.068407;25 15.099;25 24.901;24.981093 24.959191;24.931593 24.995155;24.901 25;15.099 25;15.040809 24.981093;15.004845 24.931593;15 24.901;15 24.701;15.299 24.701;24.701 24.701;24.701 15.299;15.299 15.299;15.299 24.701;15 24.701;15 15.099;15.018907 15.040809;15.068407 15.004845;15.099 15;24.901 15"),
    ];
    for (name, corners, kicad) in cases {
        let zone = format!(
            "(zone (net \"GND\") (layer \"F.Cu\") (uuid \"{}\") (hatch edge 0.5) (connect_pads yes (clearance 0.2)) (min_thickness 0.2) (fill yes (mode hatch) (thermal_gap 0.5) (thermal_bridge_width 0.5) (hatch_thickness 0.3) (hatch_gap -20.3) (hatch_orientation 0)) (polygon {corners}))\n",
            crate::kiid::Kiid::random()
        );
        let mut drc = text_board("hatch-negative-pitch", &zone);
        fill_zones(&mut drc);
        let filled: Vec<Vec<String>> = drc.board.zones[0].fills[&F_CU]
            .outlines
            .iter()
            .map(|outline| outline.points.iter().map(|point| format!("{} {}", f64::from(point.x) / 1e6, f64::from(point.y) / 1e6)).collect())
            .collect();
        let wanted: Vec<String> = kicad.split(';').map(str::to_owned).collect();
        assert_eq!(filled, [wanted], "{name}: the points that kicad-cli 10.0.8 saved");
    }
}

#[test]
fn hatch_zone_via_connection_respects_setting() {
    let via = gnd_via(10.0, 10.0, 2.0, 1.0);
    let area = |connect: &str| {
        let mut drc = text_board("hatch-via-setting", &format!("{via}{}", gnd_hatch_zone(connect, 0.2, 0.5, 0.3, 1.0, 19.0)));
        fill_zones(&mut drc);
        assert!(drc.board.zones[0].fills.contains_key(&F_CU), "Zone should have fill on F.Cu with {connect} connection");
        total_fill_area(&drc)
    };
    let full = area("yes");
    let thermal = area("");
    let threshold = 0.2 * 1e12;
    assert!(thermal > full + threshold, "THERMAL connection fill area ({:.2} sq mm) should be larger than FULL fill area ({:.2} sq mm) by at least 0.2 sq mm (issue 23516).", thermal / 1e12, full / 1e12);
}

#[test]
fn hatch_zone_full_via_stays_connected() {
    let steps = 8;
    let step = 2.3 / steps as f64;
    let mut isolated = 0;
    for ix in 0..steps {
        for iy in 0..steps {
            let (x, y) = (9.0 + ix as f64 * step, 9.0 + iy as f64 * step);
            let mut drc = text_board("hatch-via-full", &format!("{}{}", gnd_via(x, y, 0.4, 0.2), gnd_hatch_zone("yes", 0.2, 2.0, 0.3, 0.0, 20.0)));
            fill_zones(&mut drc);
            assert!(drc.board.zones[0].fills.contains_key(&F_CU));
            let fill = drc.board.zones[0].fill_poly_set(F_CU);
            if !fill.collide_point(crate::geom::V2::new(mm_to_iu(x), mm_to_iu(y)), mm_to_iu(0.2), None, None) {
                isolated += 1;
            }
        }
    }
    assert_eq!(isolated, 0, "{isolated} of {} FULL-connection via positions were left isolated from the hatch fill (issue 24559).", steps * steps);
}

const TEARDROP_DEFAULTS: &str = "(teardrops (best_length_ratio 0.5) (max_length 1) (best_width_ratio 1) (max_width 2) (curved_edges no) (filter_ratio 0.9) (enabled yes) (allow_two_segments yes) (prefer_zone_connections yes))";

fn check_crossing_track_teardrops_stay_on_copper(name: &str, crossed: &str) {
    let track = format!("(segment (start 0 0) (end 0 20) (width 0.3) (layer \"F.Cu\") (net \"N1\") (uuid \"{}\"))
", crate::kiid::Kiid::random());
    let mut drc = text_board(name, &format!("{track}{crossed}"));
    update_board_teardrops(&mut drc);
    let tolerance = i64::from(drc.design.max_error.max(mm_to_iu(0.001)));
    let (track_half_width, crossed_radius) = (i64::from(mm_to_iu(0.15)), i64::from(mm_to_iu(0.5)));
    let center = (i64::from(mm_to_iu(0.1)), i64::from(mm_to_iu(10.0)));
    let mut teardrops = 0;
    for index in teardrop_zones(&drc) {
        teardrops += 1;
        let outline = zone_outline_poly_set(&drc.board.zones[index]);
        let chain = outline.coutline(0);
        for i in 0..chain.point_count() {
            let point = chain.cpoint(i);
            let on_track = i64::from(point.x).abs() <= track_half_width + tolerance && (-tolerance..=i64::from(mm_to_iu(20.0)) + tolerance).contains(&i64::from(point.y));
            let (dx, dy) = (i64::from(point.x) - center.0, i64::from(point.y) - center.1);
            let on_crossed = ((dx * dx + dy * dy) as f64).sqrt() <= (crossed_radius + tolerance) as f64;
            assert!(on_track || on_crossed, "Teardrop corner ({:.3}, {:.3}) mm lies outside both the track and the crossed item", point.x as f64 / 1e6, point.y as f64 / 1e6);
        }
    }
    assert_eq!(teardrops, 2);
}

#[test]
fn crossing_track_teardrop_on_via_stays_on_track() {
    let via = format!("(via (at 0.1 10) (size 1) (drill 0.3) (layers \"F.Cu\" \"B.Cu\") (net \"N1\") {TEARDROP_DEFAULTS} (uuid \"{}\"))
", crate::kiid::Kiid::random());
    check_crossing_track_teardrops_stay_on_copper("crossing-via", &via);
}

#[test]
fn crossing_track_teardrop_on_pad_stays_on_track() {
    let footprint = format!(
        "(footprint \"X\" (layer \"F.Cu\") (uuid \"{}\") (at 0 0) (pad \"1\" thru_hole circle (at 0.1 10) (size 1 1) (drill 0.3) (layers \"*.Cu\") (net \"N1\") {TEARDROP_DEFAULTS} (uuid \"{}\")))
",
        crate::kiid::Kiid::random(),
        crate::kiid::Kiid::random()
    );
    check_crossing_track_teardrops_stay_on_copper("crossing-pad", &footprint);
}

#[test]
fn basic_zone_fills() {
    let delta = mm_to_iu(0.006);
    let mut drc = qa_board("zone_filler");
    fill_zones(&mut drc);
    let mut oversized_pads = Vec::new();
    for pad in &mut drc.board.footprints[0].pads {
        if matches!(pad.number.as_str(), "2" | "4" | "6") {
            for props in pad.padstack.copper_props.values_mut() {
                props.shape.size = crate::geom::V2::new(props.shape.size.x + delta, props.shape.size.y + delta);
            }
            oversized_pads.push((pad.uuid, pad.number.clone()));
        }
    }
    let (mut arc8, mut arc12) = (None, None);
    let mut arcs = 0;
    for track in &mut drc.board.tracks {
        let BoardTrack::Track(track) = track else { continue };
        if track.mid.is_none() {
            continue;
        }
        arcs += 1;
        if arcs == 8 {
            arc8 = Some(track.uuid);
            track.width += delta + delta;
        } else if arcs == 12 {
            arc12 = Some(track.uuid);
            let shift = crate::geom::V2::new(-delta, -delta);
            track.start = track.start + shift;
            track.end = track.end + shift;
            track.mid = track.mid.map(|mid| mid + shift);
        }
    }
    let violations = run(&mut drc);
    let (mut pad2, mut pad4, mut pad6, mut arc8_error, mut arc12_error, mut other) = (false, false, false, false, false, false);
    let pad_number = |id| oversized_pads.iter().find(|(uuid, _)| *uuid == id).map(|(_, number)| number.as_str());
    for violation in violations.iter().filter(|violation| violation.code == DrcCode::Clearance) {
        let (a, b) = (violation.main_item(), violation.aux_item());
        match (pad_number(a), pad_number(b)) {
            (Some("2"), _) | (None, Some("2")) => pad2 = true,
            (Some("4"), _) | (None, Some("4")) => pad4 = true,
            (Some("6"), _) | (None, Some("6")) => pad6 = true,
            _ if Some(a) == arc8 || Some(b) == arc8 => arc8_error = true,
            _ if Some(a) == arc12 || Some(b) == arc12 => arc12_error = true,
            _ => other = true,
        }
    }
    assert!(pad2 && pad4 && pad6 && arc8_error && arc12_error, "missing clearance errors: pad2 {pad2}, pad4 {pad4}, pad6 {pad6}, arc8 {arc8_error}, arc12 {arc12_error}");
    assert!(!other, "a clearance error arose on an item that was not edited");
}

#[test]
fn regression_net_tie() {
    let mut drc = qa_board("issue19956/issue19956");
    fill_zones(&mut drc);
    let max_error = drc.design.max_error;
    let mut touching = Vec::new();
    let mut checked = 0;
    for zone in &drc.board.zones {
        for layer in zone.layers.seq() {
            let fill = zone.fills.contains_key(&layer).then(|| zone.fill_poly_set(layer));
            for footprint in &drc.board.footprints {
                for pad in &footprint.pads {
                    if pad.net == zone.net {
                        continue;
                    }
                    checked += 1;
                    let touches = match &fill {
                        None => true,
                        Some(fill) => {
                            let mut shape = ShapePolySet::new();
                            pad.transform_shape_to_polygon(&mut shape, layer, 0, max_error, ErrorLoc::Inside, max_error);
                            shape.inflate(1, CornerStrategy::RoundAllCorners, ARC_HIGH_DEF, false);
                            shape.boolean_intersection(fill);
                            shape.outline_count() > 0
                        }
                    };
                    if touches {
                        touching.push(format!("pad {} of {} (net {}) touches zone net {} on layer {}", pad.number, footprint.reference(), drc.board.net_name(pad.net), drc.board.net_name(zone.net), layer.0));
                    }
                }
            }
        }
    }
    assert!(checked > 0, "no pad and zone on different nets to compare");
    assert!(touching.is_empty(), "{touching:#?}");
}

#[test]
fn regression_coincident_pad_clearance() {
    let mut drc = qa_board("issue23123_minimal");
    fill_zones(&mut drc);
    let max_error = drc.design.max_error;
    let mut violations = Vec::new();
    let mut checked = 0;
    for zone in drc.board.zones.iter().filter(|zone| !zone.is_rule_area) {
        for layer in zone.layers.seq().into_iter().filter(|layer| zone.fills.contains_key(layer)) {
            let fill = zone.fill_poly_set(layer);
            for footprint in &drc.board.footprints {
                for pad in footprint.pads.iter().filter(|pad| pad.is_on_layer(layer) && pad.net != zone.net) {
                    checked += 1;
                    let mut shape = ShapePolySet::new();
                    pad.transform_shape_to_polygon(&mut shape, layer, 0, max_error, ErrorLoc::Inside, max_error);
                    shape.inflate(1, CornerStrategy::RoundAllCorners, ARC_HIGH_DEF, false);
                    shape.boolean_intersection(&fill);
                    if shape.outline_count() > 0 {
                        violations.push(format!("pad {} (net {}) has zero clearance to zone {} on layer {}", pad.number, drc.board.net_name(pad.net), drc.board.net_name(zone.net), layer.0));
                    }
                }
            }
        }
    }
    assert!(checked > 0, "no pad on another net than a filled zone");
    assert!(violations.is_empty(), "Found {} pads with missing zone clearance: {violations:#?}", violations.len());
}

#[test]
fn a_dimension_on_a_copper_layer_knocks_out_the_pour() {
    let dimension = format!(
        "(dimension (type orthogonal) (layer \"F.Cu\") (uuid \"{}\") (pts (xy 93.25 78.75) (xy 119.75 76.25)) (height 3.75) (orientation 0) (format (prefix \"\") (suffix \"\") (units 3) (units_format 1) (precision 4)) (style (thickness 0.2) (arrow_length 1.27) (text_position_mode 0) (arrow_direction outward) (extension_height 0.58642) (extension_offset 0.5) (keep_text_aligned yes)) (gr_text \"26.5000 mm\" (at 106.5 80.7 0) (layer \"F.Cu\") (uuid \"{}\") (effects (font (size 1.5 1.5) (thickness 0.3)))))
",
        crate::kiid::Kiid::random(),
        crate::kiid::Kiid::random()
    );
    let zone = gnd_hatch_zone("yes", 0.2, 0.5, 0.3, 70.0, 140.0).replace("(mode hatch)", "");
    let mut drc = text_board("dimension-knockout", &format!("{dimension}{zone}"));
    fill_zones(&mut drc);
    let fill = drc.board.zones[0].fill_poly_set(F_CU);
    assert!(fill.outline_count() > 0);
    let crate::pcb::item::Drawing::Dimension(dimension) = &drc.board.drawings[0] else { panic!("the first drawing is the dimension") };
    let mut holes = ShapePolySet::new();
    crate::pcb::dimension_geom::dimension_to_polygon(&drc.board, None, dimension, &mut holes, 0, drc.design.max_error, ErrorLoc::Outside);
    assert!(holes.outline_count() > 0);
    holes.boolean_intersection(&fill);
    assert_eq!(holes.outline_count(), 0, "copper under the dimension lines");
    assert!(!fill.collide_point(crate::geom::V2::new(mm_to_iu(106.5), mm_to_iu(80.7)), 0, None, None), "copper under the dimension text");
}

#[test]
fn same_net_border_identical_across_fill_modes() {
    let mut incremental = qa_board("issue23790/issue23790");
    fill_zones(&mut incremental);
    let mut one_shot = qa_board("issue23790/issue23790");
    fill_zones_with(&mut one_shot, false);

    let incremental_fills: std::collections::BTreeMap<crate::kiid::Kiid, ShapePolySet> = incremental
        .board
        .zones
        .iter()
        .filter(|zone| !zone.is_rule_area && zone.fills.contains_key(&F_CU))
        .map(|zone| (zone.uuid, zone.fill_poly_set(F_CU)))
        .collect();

    let reach = |zone: &super::super::zone::Zone| {
        let mut poly = zone_outline_poly_set(zone);
        poly.clear_arcs();
        poly.inflate(zone.min_thickness, CornerStrategy::RoundAllCorners, ARC_HIGH_DEF, false);
        poly
    };
    let mut checked_zones = 0;
    for zone in one_shot.board.zones.iter().filter(|zone| !zone.is_rule_area && zone.net > 0 && zone.fills.contains_key(&F_CU)) {
        let own = reach(zone);
        let mut band = ShapePolySet::new();
        for other in one_shot.board.zones.iter().filter(|other| other.uuid != zone.uuid && !other.is_rule_area && other.net == zone.net && other.layers.contains(F_CU)) {
            let mut shared = reach(other);
            shared.boolean_intersection(&own);
            band.boolean_add(&shared);
        }
        if band.outline_count() == 0 {
            continue;
        }
        let incremental_fill = incremental_fills.get(&zone.uuid).unwrap_or_else(|| panic!("zone {} is missing from the incremental fill", zone.uuid));
        let mut difference = zone.fill_poly_set(F_CU);
        difference.boolean_xor(incremental_fill);
        difference.boolean_intersection(&band);
        let area_mm2 = difference.area() / (mm_to_iu(1.0) as f64 * mm_to_iu(1.0) as f64);
        assert!(area_mm2 < 0.01, "zone {} (priority {}) fills {area_mm2:.4} mm^2 differently along a shared same-net border", zone.uuid, zone.priority);
        checked_zones += 1;
    }
    assert!(checked_zones >= 3, "expected at least three zones sharing a same-net border, found {checked_zones}");
}
