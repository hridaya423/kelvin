// Port of KiCad 10.0.8 qa/tests/pcbnew/drc/ (test_drc_regressions.cpp DRCFalsePositiveRegressions,
// test_drc_via_dangling.cpp, test_drc_error_limit.cpp, test_drc_keepout_disallow.cpp,
// test_drc_incorrect_text_mirror.cpp, test_drc_annular_overlap_issue24340.cpp, test_drc_issue24525.cpp,
// test_drc_issue24211.cpp DRCIssue24211ComponentClassesAfterLoad), for the providers of part 1.

use std::path::PathBuf;

use crate::libeval::drc_rule::Severity;
use crate::libeval::units::EdaUnits;

use super::super::item::{
    PCB_BARCODE_T, PCB_DIMENSION_T, PCB_DIM_ALIGNED_T, PCB_DIM_ORTHOGONAL_T, PCB_FOOTPRINT_T, PCB_REFERENCE_IMAGE_T, PCB_TABLE_T,
    PCB_TEXT_T, PCB_TRACE_T, PCB_VIA_T,
};
use super::super::units::mm_to_iu;
use super::code::DrcCode;
use super::describe::item_map;
use super::job::DrcBoard;
use super::provider::RunOptions;
use super::report::Violation;
use super::run::run_tests;

/// `KI_TEST::LoadBoard`: a board of `qa/data/pcbnew` with its project.
pub(super) fn qa_board(name: &str) -> DrcBoard {
    let root = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml"));
    let path = root.join("kicad/qa/data/pcbnew").join(format!("{name}.kicad_pcb"));
    DrcBoard::load(&path).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// `RunTests( EDA_UNITS::MM, true, false )`: every marker that reaches the violation handler.
pub(super) fn run(drc: &mut DrcBoard) -> Vec<Violation> {
    drc.rebuild_connectivity();
    let board = drc.expr_board();
    let engine = drc.engine(&board);
    run_tests(&engine, &board, &drc.state, RunOptions { units: EdaUnits::Mm, report_all_track_errors: true, test_footprints: false })
}

pub(super) fn ignore(drc: &mut DrcBoard, codes: &[DrcCode]) {
    for &code in codes {
        drc.design.set_severity(code, Severity::Ignore);
    }
}

fn main_type(drc: &DrcBoard, violation: &Violation) -> Option<i32> {
    item_map(&drc.board).get(&violation.main_item()).map(|item| item.kicad_type(&drc.board))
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
fn via_dangling_rule() {
    let mut drc = qa_board("via_dangling");
    let violations = run(&mut drc);
    let kept: Vec<&Violation> = violations.iter().filter(|v| !drc.design.drc_exclusions.contains(&v.serialize())).collect();
    let dangling = kept.iter().filter(|v| v.code == DrcCode::DanglingVia).count();
    let codes: Vec<&str> = kept.iter().map(|v| v.code.settings_key()).collect();
    assert_eq!((dangling, kept.len()), (1, 1), "{codes:?}");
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

fn keepout_board(name: &str, extra_ignored: &[DrcCode]) -> (DrcBoard, Vec<Violation>) {
    let mut drc = qa_board(name);
    ignore(
        &mut drc,
        &[
            DrcCode::InvalidOutline,
            DrcCode::UnconnectedItems,
            DrcCode::LibFootprintIssues,
            DrcCode::LibFootprintMismatch,
            DrcCode::CopperSliver,
            DrcCode::StarvedThermal,
        ],
    );
    ignore(&mut drc, extra_ignored);
    drc.design.set_severity(DrcCode::AllowedItems, Severity::Error);
    let violations = run(&mut drc).into_iter().filter(|v| v.code == DrcCode::AllowedItems).collect();
    (drc, violations)
}

#[test]
fn keepout_disallow_vias_and_tracks() {
    let (drc, violations) = keepout_board("keepout_disallow/keepout_disallow", &[DrcCode::DrillOutOfRange, DrcCode::ViaDiameter]);
    let vias = violations.iter().filter(|v| main_type(&drc, v) == Some(PCB_VIA_T)).count();
    let tracks = violations.iter().filter(|v| main_type(&drc, v) == Some(PCB_TRACE_T)).count();
    assert_eq!((vias, tracks, violations.len()), (2, 1, 3));
}

#[test]
fn keepout_footprint_excludes_itself() {
    let (drc, violations) = keepout_board("issue24924/keepout_self_exclude", &[DrcCode::DrillOutOfRange, DrcCode::Padstack]);
    assert_eq!(violations.iter().filter(|v| main_type(&drc, v) == Some(PCB_FOOTPRINT_T)).count(), 0);
}

#[test]
fn keepout_no_clearance_inflation() {
    let (_, violations) = keepout_board("keepout_no_clearance/keepout_no_clearance", &[]);
    assert!(violations.is_empty(), "{} keepout violations", violations.len());
}

#[test]
fn incorrect_text_mirror() {
    let mut drc = qa_board("incorrect_text_mirroring_drc");
    ignore(&mut drc, &DrcCode::ALL);
    drc.design.set_severity(DrcCode::MirroredTextOnFrontLayer, Severity::Error);
    drc.design.set_severity(DrcCode::NonmirroredTextOnBackLayer, Severity::Error);
    let violations = run(&mut drc);
    assert_eq!(violations.iter().filter(|v| v.severity(&drc.design) == Severity::Error).count(), 8);
}

#[test]
fn annular_overlap_issue24340() {
    let mut drc = qa_board("issue24340/issue24340");
    ignore(&mut drc, &DrcCode::ALL);
    drc.design.set_severity(DrcCode::AnnularWidth, Severity::Error);
    let violations: Vec<Violation> = run(&mut drc).into_iter().filter(|v| v.code == DrcCode::AnnularWidth).collect();
    let near = |x: f64, y: f64| {
        let tol = mm_to_iu(0.5);
        violations.iter().filter(|v| (v.position.x - mm_to_iu(x)).abs() < tol && (v.position.y - mm_to_iu(y)).abs() < tol).count()
    };
    assert_eq!((near(128.6, 95.5), near(174.6, 95.5)), (0, 1));
}

#[test]
fn table_and_barcode_on_edge_cuts_issue24525() {
    let mut drc = qa_board("issue24525/issue24525");
    drc.design.set_severity(DrcCode::TextOnEdgecuts, Severity::Error);
    let violations: Vec<Violation> = run(&mut drc).into_iter().filter(|v| v.code == DrcCode::TextOnEdgecuts).collect();
    let base_type = |ty: i32| if (PCB_DIM_ALIGNED_T..=PCB_DIM_ORTHOGONAL_T).contains(&ty) { PCB_DIMENSION_T } else { ty };
    let count = |ty: i32| violations.iter().filter(|v| main_type(&drc, v).map(base_type) == Some(ty)).count();
    let by_type = [PCB_TEXT_T, PCB_DIMENSION_T, PCB_TABLE_T, PCB_BARCODE_T, PCB_REFERENCE_IMAGE_T].map(count);
    assert_eq!((by_type, violations.len()), ([1, 1, 2, 1, 0], 5));
}

#[test]
fn component_classes_after_load_issue24211() {
    let drc = qa_board("issue24211/issue24211");
    let board = drc.expr_board();
    let l1 = drc.board.footprints.iter().position(|footprint| footprint.reference() == "L1").expect("L1 is on the board");
    assert!(board.component_class(l1).contains_class_name("Inductor"));
}
