use std::process::ExitCode;
use std::time::Instant;

use kelvin_engine::library::search::search;
use kelvin_engine::library::{LibraryKind, LibraryManager};

/// Loads every library of the stock tables twice, and counts what loaded and what did not.
pub fn load(args: &[&str]) -> ExitCode {
    let verbose = args.contains(&"-v");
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
            if verbose || started.elapsed().as_secs_f64() > 0.5 {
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

const QUERIES: [&str; 20] = [
    "0603 resistor",
    "stm32f103",
    "usb c",
    "lm358",
    "tssop-20",
    "100nf capacitor",
    "led 5mm",
    "pin header 2x05",
    "esp32",
    "atmega328",
    "crystal",
    "ne555",
    "mosfet",
    "soic-8",
    "barrel jack",
    "sot-23",
    "r",
    "1n4148",
    "rj45",
    "qfn-32",
];

/// Prints the top five rows of each fixed query for symbols and for footprints, with the time of each search.
pub fn search_cases() -> ExitCode {
    let manager = LibraryManager::for_directory(None);
    let first = Instant::now();
    for kind in [LibraryKind::Symbol, LibraryKind::Footprint] {
        search(&manager, kind, "", 1, None);
    }
    println!("first search, which loads every library: {:.2} s", first.elapsed().as_secs_f64());
    let mut slowest = 0.0f64;
    for query in QUERIES {
        for kind in [LibraryKind::Symbol, LibraryKind::Footprint] {
            let started = Instant::now();
            let result = search(&manager, kind, query, 5, None);
            let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
            slowest = slowest.max(milliseconds);
            println!("== {query:?} {} ({} found, {milliseconds:.0} ms)", kind.name(), result.total);
            for hit in &result.hits {
                println!("{:>5}{} {} | {}", hit.score, if hit.exact { "*" } else { " " }, hit.lib_id, hit.description);
            }
            for problem in &result.problems {
                println!("PROBLEM {problem}");
            }
        }
    }
    println!("slowest search: {slowest:.0} ms");
    ExitCode::SUCCESS
}
