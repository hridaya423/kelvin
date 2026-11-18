// Port of KiCad 10.0.8 qa/tests/pcbnew/drc/ (test_drc_copper_graphics.cpp, test_drc_physical_clearance.cpp,
// test_drc_arc_arc_edge_clearance.cpp, test_drc_issue23469.cpp, test_drc_hole_clearance_issue24355.cpp,
// test_drc_starved_thermal.cpp, test_solder_mask_bridging.cpp, test_drc_solder_mask_npth_bridge.cpp,
// test_drc_multi_netclasses.cpp, test_drc_issue24211.cpp DRCIssue24211BothCustomRulesFire, test_drc_issue24264.cpp,
// test_custom_rule_severities.cpp), for the providers of part 2.

use crate::kiid::Kiid;
use crate::libeval::drc_rule::Severity;

use super::cache::DrcCaches;
use super::code::DrcCode;
use super::describe::item_map;
use super::job::DrcBoard;
use super::report::Violation;
use super::tests::{ignore, qa_board, run};

fn only(drc: &mut DrcBoard, code: DrcCode) -> Vec<Violation> {
    ignore(drc, &DrcCode::ALL);
    drc.design.set_severity(code, Severity::Error);
    run(drc).into_iter().filter(|v| v.code == code).collect()
}

fn errors(drc: &mut DrcBoard) -> Vec<Violation> {
    run(drc).into_iter().filter(|v| v.severity(&drc.design) == Severity::Error).collect()
}

fn not_excluded(drc: &mut DrcBoard) -> Vec<Violation> {
    run(drc).into_iter().filter(|v| !drc.design.drc_exclusions.contains(&v.serialize())).collect()
}

fn codes(violations: &[Violation]) -> Vec<&'static str> {
    violations.iter().map(|v| v.code.settings_key()).collect()
}

const ROUTINE_IGNORES: [DrcCode; 6] = [
    DrcCode::InvalidOutline,
    DrcCode::UnconnectedItems,
    DrcCode::CopperSliver,
    DrcCode::StarvedThermal,
    DrcCode::LibFootprintIssues,
    DrcCode::LibFootprintMismatch,
];

#[test]
fn copper_graphics() {
    let mut drc = qa_board("test_copper_graphics");
    drc.refill_zones();
    ignore(
        &mut drc,
        &[
            DrcCode::LibFootprintIssues,
            DrcCode::LibFootprintMismatch,
            DrcCode::CopperSliver,
            DrcCode::StarvedThermal,
            DrcCode::SilkMaskClearance,
            DrcCode::IsolatedCopper,
            DrcCode::MirroredTextOnFrontLayer,
            DrcCode::NonmirroredTextOnBackLayer,
        ],
    );
    let violations = not_excluded(&mut drc);
    assert_eq!(violations.len(), 4, "{:?}", codes(&violations));
}

#[test]
fn physical_clearance_not_inflated_by_conditional_rules() {
    let drc = qa_board("issue4139");
    let board = drc.expr_board();
    let engine = drc.engine(&board);
    assert_eq!(DrcCaches::generate(&engine, &board).max_physical_clearance, 0);
}

#[test]
fn arc_arc_edge_clearance_internal_containment() {
    let mut drc = qa_board("drc_arc_arc_edge_clearance/drc_arc_arc_edge_clearance");
    let violations = only(&mut drc, DrcCode::EdgeClearance);
    let track = Kiid::parse("e918352c-937f-4a75-aac0-7856db5d052e").expect("a uuid");
    let cutout = Kiid::parse("b9bfe430-49e3-430b-b86f-c88b7c1be60e").expect("a uuid");
    let names = |uuid: Kiid| violations.iter().any(|v| v.main_item() == uuid || v.aux_item() == uuid);
    assert!(names(track) && names(cutout), "{} edge clearance violations", violations.len());
}

#[test]
fn reference_reduces_edge_clearance_issue23469() {
    let mut drc = qa_board("issue23469/issue23469");
    ignore(&mut drc, &ROUTINE_IGNORES);
    let violations = run(&mut drc);
    let items = item_map(&drc.board);
    let count = |code: DrcCode, reference: &str, both: bool| {
        violations
            .iter()
            .filter(|v| v.code == code)
            .filter(|v| {
                let hits = [v.main_item(), v.aux_item()]
                    .into_iter()
                    .filter(|&uuid| uuid != Kiid::NIL)
                    .filter_map(|uuid| items.get(&uuid))
                    .filter(|item| item.parent_footprint().is_some_and(|fp| drc.board.footprints[fp].reference() == reference))
                    .count();
                if both { hits >= 2 } else { hits > 0 }
            })
            .count()
    };
    assert!(count(DrcCode::EdgeClearance, "SW1", false) > 0);
    assert_eq!(count(DrcCode::EdgeClearance, "J1", false), 0);
    assert_eq!(count(DrcCode::HoleClearance, "J1", true), 0);
}

#[test]
fn hole_clearance_issue24355() {
    let mut drc = qa_board("issue24355/issue24355");
    assert_eq!(drc.board.footprints.len(), 1);
    assert_eq!(only(&mut drc, DrcCode::HoleClearance).len(), 2);
}

#[test]
fn starved_thermal() {
    for (name, expected) in [("test_starved_thermal", 2), ("issue19090/issue19090", 0)] {
        let mut drc = qa_board(name);
        drc.refill_zones();
        drc.design.set_severity(DrcCode::StarvedThermal, Severity::Error);
        let violations = errors(&mut drc);
        assert_eq!(violations.len(), expected, "{name}: {:?}", codes(&violations));
    }
}

#[test]
fn solder_mask_bridging() {
    let mut drc = qa_board("solder_mask_bridge_test");
    drc.refill_zones();
    ignore(
        &mut drc,
        &[DrcCode::LibFootprintIssues, DrcCode::LibFootprintMismatch, DrcCode::CopperSliver, DrcCode::StarvedThermal, DrcCode::SilkMaskClearance],
    );
    let violations = not_excluded(&mut drc);
    assert_eq!(violations.len(), 4, "{:?}", codes(&violations));
}

#[test]
fn solder_mask_npth_bridge() {
    let mut drc = qa_board("npth_mask_bridge_test");
    drc.refill_zones();
    assert!(only(&mut drc, DrcCode::SoldermaskBridge).is_empty());
}

#[test]
fn multi_netclasses() {
    let mut drc = qa_board("multinetclasses_drc");
    drc.refill_zones();
    ignore(&mut drc, &ROUTINE_IGNORES);
    ignore(&mut drc, &[DrcCode::DrillOutOfRange, DrcCode::ViaDiameter]);
    drc.design.set_severity(DrcCode::TrackWidth, Severity::Error);
    let violations = errors(&mut drc);
    assert_eq!(violations.len(), 2, "{:?}", codes(&violations));
}

#[test]
fn both_custom_rules_fire_issue24211() {
    let mut drc = qa_board("issue24211/issue24211");
    let fired: std::collections::BTreeSet<String> =
        only(&mut drc, DrcCode::Clearance).into_iter().filter_map(|v| v.rule.map(|rule| rule.name)).collect();
    assert!(fired.contains("pcblint_buck_feedback_away_from_switch_node"), "{fired:?}");
    assert!(fired.contains("pcblint_inductor_sensitive_trace_keepout_no_track"), "{fired:?}");
}

#[test]
fn rule_severity_exclusion_marked_excluded_issue24264() {
    use super::report::{resolve_exclusions, effective_exclusions, Providers, ReportContext, SEVERITY_ERROR, SEVERITY_EXCLUSION, SEVERITY_WARNING};
    let mut drc = qa_board("issue24264/issue24264");
    ignore(
        &mut drc,
        &[DrcCode::LibFootprintIssues, DrcCode::LibFootprintMismatch, DrcCode::FootprintTypeMismatch, DrcCode::UnconnectedItems],
    );
    let mut violations = run(&mut drc);
    let board = drc.expr_board();
    resolve_exclusions(&mut violations, &effective_exclusions(&board));
    let courtyard: Vec<&Violation> = violations.iter().filter(|v| v.code == DrcCode::OverlappingFootprints).collect();
    assert!(!courtyard.is_empty());
    assert!(courtyard.iter().all(|v| v.severity(&drc.design) == Severity::Exclusion));
    let severities = SEVERITY_ERROR | SEVERITY_WARNING | SEVERITY_EXCLUSION;
    let providers = Providers::new(&violations, &drc.design, severities);
    let context = ReportContext::new(&board, crate::libeval::units::EdaUnits::Mm, drc.state.board_uuid, String::new(), String::new());
    let json: serde_json::Value = serde_json::from_str(&context.json_report(&violations, &providers, severities)).expect("a JSON report");
    let overlaps: Vec<&serde_json::Value> =
        json["violations"].as_array().into_iter().flatten().filter(|v| v["type"] == "courtyards_overlap").collect();
    assert_eq!(overlaps.len(), courtyard.len());
    assert!(overlaps.iter().all(|v| v["excluded"] == true));
    let text = context.text_report(&violations, &providers, severities);
    assert!(text.contains("courtyards_overlap") && text.contains("(excluded)"));
}

#[test]
fn custom_rule_severity() {
    let mut drc = qa_board("severities");
    drc.refill_zones();
    ignore(&mut drc, &[DrcCode::LibFootprintIssues, DrcCode::LibFootprintMismatch, DrcCode::FootprintTypeMismatch]);
    let violations = not_excluded(&mut drc);
    assert_eq!(violations.len(), 8, "{:?}", codes(&violations));
}
