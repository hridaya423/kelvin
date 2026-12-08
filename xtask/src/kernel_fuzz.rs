use std::process::ExitCode;

#[cfg(feature = "kernel-diff")]
pub fn run(rest: &[&str]) -> ExitCode {
    use std::time::Instant;

    use kelvin_engine::geom::kernel_fuzz::{fuzz_all, FuzzReport};
    let per_kind: usize = rest.first().and_then(|n| n.parse().ok()).unwrap_or(10_000);
    let seeds: u64 = rest.get(1).and_then(|n| n.parse().ok()).unwrap_or(40);
    let lowered = rest.get(2) == Some(&"lowered");
    let started = Instant::now();
    let mut total = FuzzReport::default();
    for seed in 1..=seeds {
        let report = fuzz_all(seed, per_kind, lowered);
        println!("seed {seed}: {} cases, {} different, {} both panicked, {} reference would overflow, {} stripe builds, {} block splits", report.cases, report.different.len(), report.both_panicked, report.reference_would_overflow, report.stripe_builds, report.ael_block_splits);
        total.merge(report);
    }
    for case in total.different.iter().take(32) {
        println!("different: {case}");
    }
    println!(
        "{} thresholds: {} cases, {} different, {} both panicked, {} reference would overflow, {} stripe builds, {} block splits, {:.1} s",
        if lowered { "lowered" } else { "shipped" },
        total.cases,
        total.different.len(),
        total.both_panicked,
        total.reference_would_overflow,
        total.stripe_builds,
        total.ael_block_splits,
        started.elapsed().as_secs_f64()
    );
    if total.different.is_empty() && total.cases > 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

#[cfg(not(feature = "kernel-diff"))]
pub fn run(_rest: &[&str]) -> ExitCode {
    eprintln!("kernel-fuzz needs the build `cargo run -q --bin xtask --features kernel-diff -- kernel-fuzz`");
    ExitCode::FAILURE
}
