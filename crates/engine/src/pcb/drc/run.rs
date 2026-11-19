// Port of KiCad 10.0.8 pcbnew/drc/drc_engine.cpp (RunTests). The component classes are computed when the
// expression board is built, so the recalculation that KiCad does here has nothing to do. With a progress
// reporter, each provider reports the first phase of its `Run` (`reportPhase`), and a cancel stops the run before
// the next provider.

use crate::progress_reporter::ProgressReporter;

use super::super::expr::ExprBoard;
use super::cache::DrcCaches;
use super::engine::DrcEngine;
use super::provider::{BoardState, DrcRun, RunOptions};
use super::registry::PROVIDERS;
use super::report::Violation;

/// The phases that `run_tests` reports: the cache generator's, then one for each provider that reports one.
pub fn phase_count() -> i32 {
    1 + PROVIDERS.iter().filter(|provider| provider.run.is_some() && provider.phase.is_some()).count() as i32
}

/// `DRC_ENGINE::RunTests`: the error limits, the caches, then each ported provider in registration order.
pub fn run_tests(engine: &DrcEngine, board: &ExprBoard, state: &BoardState, options: RunOptions, progress: Option<&ProgressReporter>) -> Vec<Violation> {
    let report_phase = |message: &str| progress.is_none_or(|progress| {
        progress.advance_phase(message);
        progress.keep_refreshing()
    });
    engine.reset_error_limits(board.design);
    board.increment_time_stamp();
    if !report_phase("Gathering copper items...") {
        return Vec::new();
    }
    let caches = DrcCaches::generate(engine, board);
    let mut run = DrcRun { engine, board, caches, state, options, violations: Vec::new() };
    for provider in PROVIDERS {
        let Some(func) = provider.run else { continue };
        if let Some(phase) = provider.phase
            && !report_phase(phase)
        {
            break;
        }
        let started = std::time::Instant::now();
        let keep_going = func(&mut run);
        if std::env::var_os("KELVIN_DRC_TRACE").is_some() {
            eprintln!("provider {}: {:.2} s, {} violations", provider.name, started.elapsed().as_secs_f64(), run.violations.len());
        }
        if !keep_going {
            break;
        }
    }
    run.violations
}
