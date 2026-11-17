// Port of KiCad 10.0.8 pcbnew/drc/drc_test_provider_hole_size.cpp.

use crate::libeval::drc_rule::{DrcConstraintType, Severity};
use crate::properties::ItemRef;

use super::super::expr::item::ItemId;
use super::super::layer::UNDEFINED_LAYER;
use super::super::track::ViaType;
use super::code::DrcCode;
use super::provider::DrcRun;

pub fn run(run: &mut DrcRun) -> bool {
    let board = run.board.board;
    if !run.is_error_limit_exceeded(DrcCode::DrillOutOfRange) {
        for (f, fp) in board.footprints.iter().enumerate() {
            for pad in 0..fp.pads.len() as u32 {
                if !run.is_error_limit_exceeded(DrcCode::DrillOutOfRange) {
                    check_pad_hole(run, ItemId::Pad { footprint: f as u32, pad });
                }
            }
        }
    }
    if !run.is_error_limit_exceeded(DrcCode::MicroviaDrillOutOfRange) || !run.is_error_limit_exceeded(DrcCode::DrillOutOfRange) {
        for index in 0..board.tracks.len() as u32 {
            let item = ItemId::Track(index);
            if !matches!(item.view(board), ItemRef::Via(_)) {
                continue;
            }
            let exceed_micro = run.is_error_limit_exceeded(DrcCode::MicroviaDrillOutOfRange);
            let exceed_std = run.is_error_limit_exceeded(DrcCode::DrillOutOfRange);
            if exceed_micro && exceed_std {
                break;
            }
            check_via_hole(run, item, exceed_micro, exceed_std);
        }
    }
    true
}

fn check_pad_hole(run: &mut DrcRun, item: ItemId) {
    let ItemRef::Pad(pad) = item.view(run.board.board) else { unreachable!("a pad item is a pad") };
    let drill = pad.padstack.drill.size;
    let hole_minor = drill.x.min(drill.y);
    let hole_major = drill.x.max(drill.y);
    if hole_minor == 0 {
        return;
    }
    let constraint = run.engine.eval_rules(run.board, DrcConstraintType::HoleSize, Some(item), None, UNDEFINED_LAYER);
    if constraint.severity(run.engine) == Severity::Ignore {
        return;
    }
    let mut fail_min = false;
    let mut fail_max = false;
    let mut constraint_value = 0;
    if constraint.value.has_max() && hole_major > constraint.value.max() {
        fail_max = true;
        constraint_value = constraint.value.max();
    }
    if constraint.value.has_min() && hole_minor < constraint.value.min() {
        fail_min = true;
        constraint_value = constraint.value.min();
    }
    if !fail_min && !fail_max {
        return;
    }
    let mut violation = run.item(DrcCode::DrillOutOfRange, &[item], pad.pos, UNDEFINED_LAYER);
    let mut name = constraint.name(run.engine);
    if fail_min {
        if constraint.parent_rule.is_some_and(|rule| run.engine.rules[rule].is_implicit()) {
            name = "board setup constraints".to_string();
        }
        violation.set_error_detail(&run.format_msg("(%s min hole %s; actual %s)", &name, constraint_value as f64, hole_minor as f64));
    } else {
        violation.set_error_detail(&run.format_msg("(%s max hole %s; actual %s)", &name, constraint_value as f64, hole_major as f64));
    }
    violation.rule = run.violating_rule(&constraint);
    run.report_violation(violation);
}

/// `PCB_VIA::GetDrillValue`: the via's drill, else the drill of its net class.
fn via_drill_value(run: &DrcRun, item: ItemId) -> i32 {
    let ItemRef::Via(via) = item.view(run.board.board) else { unreachable!("a via item is a via") };
    if via.padstack.drill.size.x > 0 {
        return via.padstack.drill.size.x;
    }
    let netclass = run.board.effective_net_class(item);
    if via.via_type == ViaType::Micro { netclass.uvia_drill() } else { netclass.via_drill() }
}

fn check_via_hole(run: &mut DrcRun, item: ItemId, exceed_micro: bool, exceed_std: bool) {
    let ItemRef::Via(via) = item.view(run.board.board) else { unreachable!("a via item is a via") };
    let code = if via.via_type == ViaType::Micro {
        if exceed_micro {
            return;
        }
        DrcCode::MicroviaDrillOutOfRange
    } else {
        if exceed_std {
            return;
        }
        DrcCode::DrillOutOfRange
    };
    let constraint = run.engine.eval_rules(run.board, DrcConstraintType::HoleSize, Some(item), None, UNDEFINED_LAYER);
    let drill = via_drill_value(run, item);
    if constraint.severity(run.engine) == Severity::Ignore {
        return;
    }
    let mut fail_min = false;
    let mut fail_max = false;
    let mut constraint_value = 0;
    if constraint.value.has_min() && drill < constraint.value.min() {
        fail_min = true;
        constraint_value = constraint.value.min();
    }
    if constraint.value.has_max() && drill > constraint.value.max() {
        fail_max = true;
        constraint_value = constraint.value.max();
    }
    if !fail_min && !fail_max {
        return;
    }
    let mut violation = run.item(code, &[item], via.pos, UNDEFINED_LAYER);
    let mut name = constraint.name(run.engine);
    if fail_min {
        if constraint.implicit_min {
            name = "board setup constraints".to_string();
        }
        violation.set_error_detail(&run.format_msg("(%s min hole %s; actual %s)", &name, constraint_value as f64, drill as f64));
    } else {
        violation.set_error_detail(&run.format_msg("(%s max hole %s; actual %s)", &name, constraint_value as f64, drill as f64));
    }
    violation.rule = run.violating_rule(&constraint);
    run.report_violation(violation);
}
