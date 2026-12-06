// Port of KiCad 10.0.8 pcbnew/drc/drc_test_provider_via_diameter.cpp.

use crate::libeval::drc_rule::{DrcConstraintType, Severity};
use crate::properties::ItemRef;

use super::super::expr::item::ItemId;
use super::super::layer::{B_CU, F_CU};
use super::super::padstack::PadstackMode;
use super::code::DrcCode;
use super::provider::DrcRun;

pub fn run(run: &mut DrcRun) -> bool {
    if run.is_error_limit_exceeded(DrcCode::ViaDiameter) || !run.engine.has_rules_for_constraint_type(DrcConstraintType::ViaDiameter) {
        return true;
    }
    let board = run.board.board;
    let tracks: Vec<u32> = (0..board.tracks.len() as u32).collect();
    run.for_each_unit(&tracks, |run, &index| {
        if !run.report_progress_every(index as usize, board.tracks.len(), 500) {
            return;
        }
        if run.is_error_limit_exceeded(DrcCode::ViaDiameter) {
            return;
        }
        let item = ItemId::Track(index);
        let ItemRef::Via(via) = item.view(board) else { return };
        if !run.engine.examines_item(via.uuid) {
            return;
        }
        for layer in via.padstack.unique_layers() {
            let constraint = run.engine.eval_rules(run.board, DrcConstraintType::ViaDiameter, Some(item), None, layer);
            let mut fail_min = false;
            let mut fail_max = false;
            let mut constraint_diameter = 0;
            let actual = via.width(layer);
            let layer_desc = || {
                if layer == F_CU || layer == B_CU {
                    board.layer_name(layer)
                } else if via.padstack.mode == PadstackMode::FrontInnerBack {
                    "Inner Layers".to_string()
                } else {
                    board.layer_name(layer)
                }
            };
            if constraint.severity(run.engine) != Severity::Ignore {
                if constraint.value.has_min() && actual < constraint.value.min() {
                    fail_min = true;
                    constraint_diameter = constraint.value.min();
                }
                if constraint.value.has_max() && actual > constraint.value.max() {
                    fail_max = true;
                    constraint_diameter = constraint.value.max();
                }
            }
            if !fail_min && !fail_max {
                continue;
            }
            let mut name = constraint.name(run.engine);
            let normal = via.padstack.mode == PadstackMode::Normal;
            let (value, actual) = (constraint_diameter as f64, actual as f64);
            let msg = if fail_min {
                if constraint.implicit_min {
                    name = "board setup constraints".to_string();
                }
                if normal {
                    run.format_msg("(%s min diameter %s; actual %s)", &name, value, actual)
                } else {
                    run.format_msg_with("(%s min diameter %s; actual %s on %s)", &name, value, actual, Some(&layer_desc()))
                }
            } else if normal {
                run.format_msg("(%s max diameter %s; actual %s)", &name, value, actual)
            } else {
                run.format_msg_with("(%s max diameter %s; actual %s on %s)", &name, value, actual, Some(&layer_desc()))
            };
            let mut violation = run.item(DrcCode::ViaDiameter, &[item], via.pos, item.layer(board));
            violation.set_error_detail(&msg);
            violation.rule = run.violating_rule(&constraint);
            run.report_violation(violation);
        }
    });
    true
}
