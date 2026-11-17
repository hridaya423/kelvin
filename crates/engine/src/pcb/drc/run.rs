// Port of KiCad 10.0.8 pcbnew/drc/drc_engine.cpp (RunTests). The component classes are computed when the
// expression board is built, so the recalculation that KiCad does here has nothing to do.

use super::super::expr::ExprBoard;
use super::cache::DrcCaches;
use super::engine::DrcEngine;
use super::provider::{BoardState, DrcRun, RunOptions};
use super::registry::PROVIDERS;
use super::report::Violation;

/// `DRC_ENGINE::RunTests`: the error limits, the caches, then each ported provider in registration order.
pub fn run_tests(engine: &DrcEngine, board: &ExprBoard, state: &BoardState, options: RunOptions) -> Vec<Violation> {
    engine.reset_error_limits(board.design);
    board.increment_time_stamp();
    let caches = DrcCaches::generate(engine, board);
    let mut run = DrcRun { engine, board, caches, state, options, violations: Vec::new() };
    for provider in PROVIDERS {
        let Some(func) = provider.run else { continue };
        if !func(&mut run) {
            break;
        }
    }
    run.violations
}
