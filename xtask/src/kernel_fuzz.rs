use std::process::ExitCode;
use std::time::Instant;

#[cfg(feature = "kernel-diff")]
pub fn run(rest: &[&str]) -> ExitCode {
    use kelvin_engine::geom::kernel_fuzz::{fuzz_all, FuzzReport};
    let per_kind: usize = rest.first().and_then(|n| n.parse().ok()).unwrap_or(10_000);
    let seeds: u64 = rest.get(1).and_then(|n| n.parse().ok()).unwrap_or(40);
    let started = Instant::now();
    let mut total = FuzzReport::default();
    for seed in 1..=seeds {
        let report = fuzz_all(seed, per_kind);
        println!("seed {seed}: {} cases, {} different, {} both panicked", report.cases, report.different.len(), report.both_panicked);
        total.merge(report);
    }
    for case in total.different.iter().take(32) {
        println!("different: {case}");
    }
    println!("{} cases, {} different, {} both panicked, {:.1} s", total.cases, total.different.len(), total.both_panicked, started.elapsed().as_secs_f64());
    if total.different.is_empty() && total.cases > 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

#[cfg(not(feature = "kernel-diff"))]
pub fn run(_rest: &[&str]) -> ExitCode {
    let _ = Instant::now();
    eprintln!("kernel-fuzz needs the build `cargo run -q --bin xtask --features kernel-diff -- kernel-fuzz`");
    ExitCode::FAILURE
}
