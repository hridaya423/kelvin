// Port of KiCad 10.0.8 qa/tests/pcbnew/drc/ (test_drc_regressions.cpp,
// test_drc_via_dangling.cpp, test_drc_error_limit.cpp, test_drc_keepout_disallow.cpp,
// test_drc_incorrect_text_mirror.cpp, test_drc_annular_overlap_issue24340.cpp, test_drc_issue24525.cpp,
// test_drc_issue24211.cpp DRCIssue24211ComponentClassesAfterLoad).

use std::path::PathBuf;

use crate::libeval::drc_rule::Severity;
use crate::libeval::units::{EdaDataType, EdaUnits, PCB_IU_SCALE};
use crate::properties::units::message_text_from_value;

use super::super::item::PCB_FIELD_T;
use super::super::zone_fill::{fill, with_board_rules, FillRules};
use super::code::DrcCode;
use super::describe::item_map;
use super::job::DrcBoard;
use super::provider::RunOptions;
use super::report::Violation;
use super::run::run_tests;

pub(super) fn qa_board(name: &str) -> DrcBoard {
    let root = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml"));
    let path = root.join("kicad/qa/data/pcbnew").join(format!("{name}.kicad_pcb"));
    DrcBoard::load(&path).unwrap_or_else(|error| panic!("{name}: {error}"))
}

pub(super) fn fill_zones(drc: &mut DrcBoard) {
    fill_zones_with(drc, true);
}

pub(super) fn fill_zones_with(drc: &mut DrcBoard, iterative_refill: bool) {
    let path = std::path::absolute(&drc.path).expect("a test board path is absolute");
    with_board_rules(&mut drc.board, &path, |board, rules| {
        fill(board, &FillRules { iterative_refill, ..*rules }, &(0..board.zones.len() as u32).collect::<Vec<_>>())
    });
}

pub(super) fn run(drc: &mut DrcBoard) -> Vec<Violation> {
    drc.rebuild_connectivity();
    let board = drc.expr_board();
    let engine = drc.engine(&board);
    run_tests(&engine, &board, &drc.state, RunOptions { units: EdaUnits::Mm, report_all_track_errors: true, test_footprints: false }, None)
}

pub(super) fn ignore(drc: &mut DrcBoard, codes: &[DrcCode]) {
    for &code in codes {
        drc.design.set_severity(code, Severity::Ignore);
    }
}

#[test]
fn false_positive_regressions() {
    let boards = [
        "issue4139",
        "issue4774",
        "issue5978",
        "issue5990",
        "issue6443",
        "issue7567",
        "issue7975",
        "issue8407",
        "issue10906",
        "issue12609",
        "issue14412",
        "issue15280",
        "issue14008",
        "issue17967/issue17967",
        "issue18203",
        "issue18839",
        "unconnected-netnames/unconnected-netnames",
        "net_tie_drc",
        "issue24974",
        "diff_pair_uncoupled_tuning_drc",
    ];
    for name in boards {
        let mut drc = qa_board(name);
        ignore(
            &mut drc,
            &[
                DrcCode::InvalidOutline,
                DrcCode::UnconnectedItems,
                DrcCode::CopperSliver,
                DrcCode::StarvedThermal,
                DrcCode::LibFootprintIssues,
                DrcCode::LibFootprintMismatch,
            ],
        );
        let violations = run(&mut drc);
        let errors: Vec<&Violation> = violations.iter().filter(|v| v.severity(&drc.design) == Severity::Error).collect();
        let codes: Vec<&str> = errors.iter().map(|v| v.code.settings_key()).collect();
        assert!(errors.is_empty(), "{name}: {codes:?}");
    }
}

#[test]
fn error_limit_cap_is_exact() {
    let drc = qa_board("via_dangling");
    let board = drc.expr_board();
    let engine = drc.engine(&board);
    let code = DrcCode::AssertionFailure;
    let mut reported = 0;
    while !engine.is_error_limit_exceeded(code) {
        reported += i32::from(engine.take_error_slot(code));
    }
    assert!(reported > 0);
    for _ in 0..500 {
        assert!(!engine.take_error_slot(code));
    }
}

#[test]
fn false_negative_regressions() {
    use DrcCode::{DanglingTrack, DrilledHolesTooClose, UnconnectedItems};
    let boards: [(&str, usize, &[DrcCode]); 23] = [
        ("issue1358", 2, &[]),
        ("issue2512", 5, &[]),
        ("issue2528", 1, &[]),
        ("issue5750", 4, &[]),
        ("issue5854", 3, &[]),
        ("issue6879", 6, &[]),
        ("issue6945", 2, &[]),
        ("issue7241", 1, &[]),
        ("issue7267", 5, &[]),
        ("issue7325", 2, &[]),
        ("issue8003", 2, &[]),
        ("issue9081", 2, &[]),
        ("issue12109", 8, &[]),
        ("issue14334", 2, &[]),
        ("issue16566", 6, &[]),
        ("issue18142", 1, &[]),
        ("reverse_via", 3, &[]),
        ("intersectingzones", 1, &[]),
        ("fill_bad", 1, &[]),
        ("issue18878", 12, &[]),
        ("issue19325/issue19325", 4, &[DrilledHolesTooClose]),
        ("issue22102", 2, &[UnconnectedItems, DanglingTrack]),
        ("issue11814", 2, &[]),
    ];
    let mut failures = Vec::new();
    for (name, expected, ignored) in boards {
        let mut drc = qa_board(name);
        ignore(
            &mut drc,
            &[DrcCode::CopperSliver, DrcCode::LibFootprintIssues, DrcCode::LibFootprintMismatch, DrcCode::TrackNotCenteredOnVia],
        );
        ignore(&mut drc, ignored);
        let violations = run(&mut drc);
        let kept: Vec<&str> =
            violations.iter().filter(|v| !drc.design.drc_exclusions.contains(&v.serialize())).map(|v| v.code.settings_key()).collect();
        if kept.len() != expected {
            failures.push(format!("{name}: expected {expected}, found {} {kept:?}", kept.len()));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn zone_false_positive_regressions() {
    for name in ["issue19090/issue19090", "issue23467/issue23467"] {
        let mut drc = qa_board(name);
        fill_zones(&mut drc);
        ignore(
            &mut drc,
            &[
                DrcCode::InvalidOutline,
                DrcCode::UnconnectedItems,
                DrcCode::CopperSliver,
                DrcCode::LibFootprintIssues,
                DrcCode::LibFootprintMismatch,
            ],
        );
        drc.design.set_severity(DrcCode::StarvedThermal, Severity::Error);
        let violations = run(&mut drc);
        let errors: Vec<&str> =
            violations.iter().filter(|v| v.severity(&drc.design) == Severity::Error).map(|v| v.code.settings_key()).collect();
        assert!(errors.is_empty(), "{name}: {errors:?}");
    }
}

#[test]
fn teardrop_over_copper_field_issue24649() {
    let mut drc = qa_board("issue24649");
    fill_zones(&mut drc);
    ignore(
        &mut drc,
        &[
            DrcCode::UnconnectedItems,
            DrcCode::IsolatedCopper,
            DrcCode::CopperSliver,
            DrcCode::LibFootprintIssues,
            DrcCode::LibFootprintMismatch,
        ],
    );
    let violations = run(&mut drc);
    let items = item_map(&drc.board);
    let involves_field = |v: &Violation| {
        [v.main_item(), v.aux_item()].iter().any(|uuid| items.get(uuid).is_some_and(|item| item.kicad_type(&drc.board) == PCB_FIELD_T))
    };
    let field_shorts = violations.iter().filter(|v| v.code == DrcCode::ShortingItems && involves_field(v)).count();
    assert_eq!(field_shorts, 1);
}

#[test]
fn hole_to_hole_reports_rule_value_issue22267() {
    let mut drc = qa_board("issue22267");
    ignore(&mut drc, &[DrcCode::UnconnectedItems, DrcCode::LibFootprintIssues, DrcCode::LibFootprintMismatch]);
    let violations: Vec<Violation> = run(&mut drc).into_iter().filter(|v| v.code == DrcCode::DrilledHolesTooClose).collect();
    assert!(!violations.is_empty());
    let text = |value: i32| message_text_from_value(&PCB_IU_SCALE, EdaUnits::Mm, value as f64, true, EdaDataType::Distance);
    let minimum = drc.design.hole_to_hole_min;
    let (rule_value, relaxed_value) = (text(minimum), text(minimum - drc.expr_board().drc_epsilon()));
    assert_ne!(rule_value, relaxed_value);
    for violation in &violations {
        let message = violation.error_message();
        assert!(message.contains(&rule_value) && !message.contains(&relaxed_value), "{message}");
    }
}

#[test]
fn component_classes_after_load_issue24211() {
    let drc = qa_board("issue24211/issue24211");
    let board = drc.expr_board();
    let l1 = drc.board.footprints.iter().position(|footprint| footprint.reference() == "L1").expect("L1 is on the board");
    assert!(board.component_class(l1).contains_class_name("Inductor"));
}
