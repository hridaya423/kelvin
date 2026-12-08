// Port of KiCad 10.0.8 pcbnew/drc/drc_test_provider_track_width.cpp.

use crate::libeval::drc_rule::{DrcConstraintType, Severity};
use crate::properties::ItemRef;

use super::super::expr::item::ItemId;
use super::code::DrcCode;
use super::provider::DrcRun;

pub fn run(run: &mut DrcRun) -> bool {
    if run.is_error_limit_exceeded(DrcCode::TrackWidth) || !run.engine.has_rules_for_constraint_type(DrcConstraintType::TrackWidth) {
        return true;
    }
    let tracks: Vec<u32> = (0..run.board.board.tracks.len() as u32).collect();
    run.for_each_unit(&tracks, |run, &index| {
        if !run.report_progress_every(index as usize, run.board.board.tracks.len(), 250) {
            return;
        }
        if run.is_error_limit_exceeded(DrcCode::TrackWidth) {
            return;
        }
        let item = ItemId::Track(index);
        if !run.engine.examines_item(item.uuid(run.board.board)) {
            return;
        }
        let ItemRef::Track(track) = item.view(run.board.board) else { return };
        let actual = track.width;
        let p0 = if track.mid.is_some() { track.start } else { (track.start + track.end) / 2.0 };
        let constraint = run.engine.eval_rules(run.board, DrcConstraintType::TrackWidth, Some(item), None, track.layer);
        let mut fail_min = false;
        let mut fail_max = false;
        let mut constraint_width = 0;
        if constraint.severity(run.engine) != Severity::Ignore {
            if constraint.value.has_min() && actual < constraint.value.min() {
                fail_min = true;
                constraint_width = constraint.value.min();
            }
            if constraint.value.has_max() && actual > constraint.value.max() {
                fail_max = true;
                constraint_width = constraint.value.max();
            }
        }
        if !fail_min && !fail_max {
            return;
        }
        let mut violation = run.item(DrcCode::TrackWidth, &[item], p0, track.layer);
        let mut name = constraint.name(run.engine);
        if fail_min {
            if constraint.implicit_min {
                name = "board setup constraints".to_string();
            }
            violation.set_error_detail(&run.format_msg("(%s min width %s; actual %s)", &name, constraint_width as f64, actual as f64));
        } else {
            violation.set_error_detail(&run.format_msg("(%s max width %s; actual %s)", &name, constraint_width as f64, actual as f64));
        }
        violation.rule = run.violating_rule(&constraint);
        run.report_violation(violation);
    });
    true
}
