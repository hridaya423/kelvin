use std::process::ExitCode;
use std::time::Instant;

use kelvin_engine::library::{LibraryKind, LibraryManager};

/// Loads every library of the stock tables twice, and counts what loaded and what did not.
pub fn load() -> ExitCode {
    let manager = LibraryManager::for_directory(None);
    let mut failed = 0;
    for kind in [LibraryKind::Symbol, LibraryKind::Footprint] {
        let rows = manager.rows(kind);
        let enabled: Vec<_> = rows.iter().filter(|row| !row.disabled).collect();
        let (mut libraries, mut items) = (0, 0);
        let first = Instant::now();
        for row in &enabled {
            let started = Instant::now();
            let loaded = match kind {
                LibraryKind::Symbol => manager.symbol_library(&row.nickname).map(|library| (library.infos.len(), Vec::new())),
                LibraryKind::Footprint => manager.footprint_library(&row.nickname).map(|library| {
                    (library.infos.len(), library.errors.iter().map(|error| format!("{}: {}", error.name, error.message)).collect())
                }),
            };
            if started.elapsed().as_secs_f64() > 0.5 {
                eprintln!("slow: {} {:.2} s", row.nickname, started.elapsed().as_secs_f64());
            }
            match loaded {
                Ok((count, bad)) => {
                    libraries += 1;
                    items += count;
                    failed += bad.len();
                    for message in bad {
                        println!("FAIL {}:{message}", row.nickname);
                    }
                }
                Err(error) => {
                    failed += 1;
                    println!("FAIL {}: {error}", row.nickname);
                }
            }
        }
        let first = first.elapsed();
        let second = Instant::now();
        for row in &enabled {
            let _ = match kind {
                LibraryKind::Symbol => manager.symbol_library(&row.nickname).map(drop),
                LibraryKind::Footprint => manager.footprint_library(&row.nickname).map(drop),
            };
        }
        println!(
            "{:<9} table rows {:>4}, enabled {:>4}, loaded {libraries:>4}, items {items:>6}, first load {:.2} s, again {:.0} ms",
            kind.name(),
            rows.len(),
            enabled.len(),
            first.as_secs_f64(),
            second.elapsed().as_secs_f64() * 1000.0,
        );
    }
    for problem in manager.problems() {
        println!("TABLE PROBLEM {}: {}", problem.table.display(), problem.message);
        failed += 1;
    }
    println!("failures: {failed}");
    if failed == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
