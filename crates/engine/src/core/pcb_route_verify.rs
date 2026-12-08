use std::collections::HashSet;
use std::path::Path;

use crate::kiid::Kiid;
use crate::libeval::drc_rule::Severity;
use crate::libeval::units::EdaUnits;
use crate::pcb::board::Board;
use crate::pcb::drc::code::DrcCode;
use crate::pcb::drc::job::DrcBoard;
use crate::pcb::drc::provider::RunOptions;
use crate::pcb::drc::report::Violation;
use crate::pcb::drc::run::run_tests;
use crate::pcb::text_vars;
use crate::project::project_file::ProjectFile;

const PLACEMENT: [DrcCode; 9] = [
    DrcCode::AllowedItems,
    DrcCode::Clearance,
    DrcCode::DrilledHolesColocated,
    DrcCode::DrilledHolesTooClose,
    DrcCode::EdgeClearance,
    DrcCode::HoleClearance,
    DrcCode::ShortingItems,
    DrcCode::SoldermaskBridge,
    DrcCode::TracksCrossing,
];

pub(super) fn broken_rules(file: &Path, project: Option<&ProjectFile>, mut board: Board, new: &HashSet<Kiid>) -> Vec<Violation> {
    text_vars::set_project(&mut board, file);
    board.synchronize_properties();
    let mut drc = DrcBoard::new(file, board, project.cloned());
    for code in DrcCode::ALL {
        if !PLACEMENT.contains(&code) {
            drc.design.set_severity(code, Severity::Ignore);
        }
    }
    let fills_are_stale = drc.board.zones.iter().map(|zone| !zone.is_rule_area).collect();
    let mut expr = drc.expr_board();
    expr.hide_zones(fills_are_stale);
    let mut checker = drc.engine(&expr);
    checker.report_every_error();
    checker.skip_ignored_providers();
    let options = RunOptions { units: EdaUnits::Mm, report_all_track_errors: true, test_footprints: false };
    run_tests(&checker, &expr, &drc.state, options, None)
        .into_iter()
        .filter(|violation| PLACEMENT.contains(&violation.code) && violation.items.iter().any(|id| new.contains(id)))
        .collect()
}
