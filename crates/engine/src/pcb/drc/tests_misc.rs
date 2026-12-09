// Port of KiCad 10.0.8 qa/tests/pcbnew/drc/ (test_drc_copper_conn.cpp, test_drc_copper_sliver.cpp,
// test_drc_invalid_outline_issue24078.cpp, test_drc_orientation.cpp, test_drc_component_classes.cpp,
// test_drc_text_var_issue24442.cpp, test_drc_lengths.cpp DRCLengths, test_drc_skew.cpp, test_drc_tuning_profiles.cpp), for
// the providers of part 3.

use std::path::Path;

use crate::libeval::drc_rule::Severity;
use crate::libeval::units::EdaUnits;

use super::code::DrcCode;
use super::engine::DrcEngine;
use super::job::DrcBoard;
use super::provider::RunOptions;
use super::report::Violation;
use super::run::run_tests;
use super::tests::{ignore, qa_board, run};

const REGRESSION_IGNORES: [DrcCode; 8] = [
    DrcCode::InvalidOutline,
    DrcCode::UnconnectedItems,
    DrcCode::CopperSliver,
    DrcCode::StarvedThermal,
    DrcCode::DrillOutOfRange,
    DrcCode::ViaDiameter,
    DrcCode::LibFootprintIssues,
    DrcCode::LibFootprintMismatch,
];

fn errors(drc: &DrcBoard, violations: &[Violation]) -> Vec<&'static str> {
    violations.iter().filter(|v| v.severity(&drc.design) == Severity::Error).map(|v| v.code.settings_key()).collect()
}

#[test]
fn invalid_outline_bezier_slot_issue24078() {
    let mut drc = qa_board("issue24078/issue24078");
    ignore(&mut drc, &DrcCode::ALL);
    drc.design.set_severity(DrcCode::InvalidOutline, Severity::Error);
    let violations = run(&mut drc);
    assert!(!errors(&drc, &violations).is_empty());
}

#[test]
fn text_variables_issue24442() {
    let mut drc = qa_board("issue24442");
    ignore(&mut drc, &DrcCode::ALL);
    drc.design.set_severity(DrcCode::GenericError, Severity::Error);
    drc.design.set_severity(DrcCode::GenericWarning, Severity::Warning);
    drc.design.set_severity(DrcCode::UnresolvedVariable, Severity::Error);
    let violations = run(&mut drc);
    let messages =
        |code: DrcCode| -> Vec<&str> { violations.iter().filter(|v| v.code == code).map(|v| v.error_message()).collect() };
    let (error_messages, warning_messages) = (messages(DrcCode::GenericError), messages(DrcCode::GenericWarning));
    assert_eq!((error_messages.len(), warning_messages.len(), messages(DrcCode::UnresolvedVariable).len()), (3, 2, 1));
    let contains = |list: &[&str], needle: &str| list.iter().any(|message| message.contains(needle));
    for needle in ["start_of_text", "placeholder_text", "text_box_error"] {
        assert!(contains(&error_messages, needle), "{needle}: {error_messages:?}");
    }
    for needle in ["this_is_warning", "embedded_warning"] {
        assert!(contains(&warning_messages, needle), "{needle}: {warning_messages:?}");
    }
    assert!(!contains(&error_messages, "not_a_real_error"));
}

fn inline_skew_rule(min: &str, max: &str, subdir: &str) -> usize {
    let dir = crate::test_ref::scratch(subdir);
    let rules = dir.join("skew.kicad_dru");
    let text = format!(
        "(version 1)\n(rule \"skew\"\n    (constraint skew (min {min}mm) (max {max}mm) (within_diff_pairs))\n    (condition \"A.inDiffPair('*')\")\n)\n"
    );
    std::fs::write(&rules, text).expect("write the rule file");
    let mut drc = qa_board("diff_pair_uncoupled_tuning_drc");
    ignore(
        &mut drc,
        &[
            DrcCode::InvalidOutline,
            DrcCode::UnconnectedItems,
            DrcCode::LibFootprintIssues,
            DrcCode::LibFootprintMismatch,
            DrcCode::DanglingVia,
            DrcCode::DrillOutOfRange,
        ],
    );
    drc.design.set_severity(DrcCode::SkewOutOfRange, Severity::Error);
    let violations = run_with_rules(&mut drc, &rules);
    let _ = std::fs::remove_file(&rules);
    violations.iter().filter(|v| v.code == DrcCode::SkewOutOfRange).count()
}

#[test]
fn a_physical_clearance_marker_carries_the_path_between_the_two_shapes() {
    let dir = crate::test_ref::scratch("physical-clearance-path");
    let rules = dir.join("physical.kicad_dru");
    std::fs::write(&rules, "(version 1)
(rule \"physical\"
    (constraint physical_clearance (min 3mm))
)
").expect("write the rule file");
    let mut drc = qa_board("issue4139");
    ignore(&mut drc, &DrcCode::ALL);
    drc.design.set_severity(DrcCode::Clearance, Severity::Error);
    let violations: Vec<Violation> = run_with_rules(&mut drc, &rules).into_iter().filter(|v| v.code == DrcCode::Clearance).collect();
    let _ = std::fs::remove_file(&rules);
    assert!(!violations.is_empty());
    assert!(violations.iter().all(|violation| violation.path.is_some()));
    assert!(violations.iter().any(|violation| violation.path.is_some_and(|(start, end)| start != end)));
}

fn run_with_rules(drc: &mut DrcBoard, rules: &Path) -> Vec<Violation> {
    drc.rebuild_connectivity();
    let board = drc.expr_board();
    let engine = DrcEngine::new(&board, Some(rules)).0;
    run_tests(&engine, &board, &drc.state, RunOptions { units: EdaUnits::Mm, report_all_track_errors: true, test_footprints: false }, None)
}

fn silk_markers(rule: &str, subdir: &str) -> usize {
    let dir = crate::test_ref::scratch(subdir);
    let rules = dir.join("silk.kicad_dru");
    std::fs::write(&rules, format!("(version 1)\n{rule}\n")).expect("write the rule file");
    let mut drc = qa_board("multinetclasses_drc");
    ignore(&mut drc, &DrcCode::ALL);
    drc.design.set_severity(DrcCode::SilkClearance, Severity::Error);
    let violations = run_with_rules(&mut drc, &rules);
    let _ = std::fs::remove_file(&rules);
    violations.iter().filter(|v| v.code == DrcCode::SilkClearance).count()
}

#[test]
fn a_silk_clearance_rule_on_a_copper_layer_still_tests_silk_against_copper() {
    let plain = silk_markers("", "kelvin-silk-plain");
    let copper = silk_markers("(rule \"silk_cu\" (layer \"F.Cu\") (constraint silk_clearance (min 2mm)))", "kelvin-silk-cu");
    let ignored = silk_markers("(rule \"silk_cu\" (layer \"F.Cu\") (severity ignore) (constraint silk_clearance (min 2mm)))", "kelvin-silk-ignored");
    assert_eq!((plain, copper, ignored), (0, 36, 0));
}

#[test]
fn the_silk_stamp_of_a_text_changes_with_each_input_of_its_shape() {
    use crate::pcb::text::Text;
    use super::silk_clearance::shape_stamp;
    let text = Text::new_on_board();
    let base = shape_stamp(&text, "R1", true, 5000);
    assert_eq!(base, shape_stamp(&text.clone(), "R1", true, 5000));
    let mut moved = text.clone();
    moved.base.pos.x += 1;
    let mut knocked = text.clone();
    knocked.knockout = true;
    let others = [shape_stamp(&moved, "R1", true, 5000), shape_stamp(&knocked, "R1", true, 5000), shape_stamp(&text, "R2", true, 5000), shape_stamp(&text, "R1", false, 5000), shape_stamp(&text, "R1", true, 5001)];
    assert!(others.iter().all(|&other| other != base), "{base} {others:?}");
}

#[test]
fn inline_skew_rule_cases() {
    let cases: [(&str, fn()); 2] = [
        ("skew_minimum_not_tested_against_reference_net", || {
            assert_eq!(inline_skew_rule("0.05", "0.55", "kicad_drc_skew_min_ref"), 0);
        }),
        ("skew_minimum_still_catches_under_skewed_pair", || {
            assert_eq!(inline_skew_rule("0.45", "0.55", "kicad_drc_skew_min_under"), 1);
        }),
    ];
    for (label, case) in cases {
        if let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(case)) {
            let message = payload.downcast_ref::<&str>().map(|text| (*text).to_owned()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_default();
            panic!("{label}: {message}");
        }
    }
}

