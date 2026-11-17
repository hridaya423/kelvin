use super::*;
use std::path::PathBuf;

fn corpus_dir() -> PathBuf {
    PathBuf::from(std::env::var("KELVIN_SPECCTRA_CORPUS").unwrap_or_else(|_| "D:/kelvin/oracle/specctra/dsn".to_string()))
}

fn files_with_extension(dir: &std::path::Path, extension: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|found| found == extension))
        .collect();
    files.sort();
    files
}

fn first_difference(expected: &str, actual: &str) -> String {
    let line = expected.lines().zip(actual.lines()).position(|(a, b)| a != b).unwrap_or_else(|| expected.lines().count().min(actual.lines().count()));
    format!(
        "line {}:\n  expected: {:?}\n  actual:   {:?}",
        line + 1,
        expected.lines().nth(line),
        actual.lines().nth(line)
    )
}

/// Every DSN file that KiCad wrote must come back byte for byte. KiCad writes `\r\n` on Windows.
#[test]
fn kicad_dsn_files_round_trip() {
    let files = files_with_extension(&corpus_dir(), "dsn");
    let mut identical = 0;
    let mut failures = Vec::new();

    for path in &files {
        let bytes = std::fs::read(path).unwrap();
        let text = String::from_utf8(bytes).unwrap();
        let crlf = text.contains("\r\n");
        let mut db = SpecctraDb::default();

        let result = db.load_pcb(&text).map(|()| db.export_pcb().unwrap());
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        match result {
            Ok(written) => {
                let written = if crlf { written.replace('\n', "\r\n") } else { written };
                if written == text {
                    identical += 1;
                } else {
                    failures.push(format!("{name}: {}", first_difference(&text, &written)));
                }
            }
            Err(error) => failures.push(format!("{name}: {error}")),
        }
    }

    println!("specctra dsn round trip: {} files, {} identical, {} failed", files.len(), identical, failures.len());
    for failure in &failures {
        println!("  {failure}");
    }
    assert!(failures.is_empty());
}

#[test]
fn lexer_splits_pin_references() {
    let mut db = SpecctraDb::default();
    db.load_pcb("(pcb x (network (net N1 (pins U1-1 \"U 2\"-\"3\" R1-2))))\n").unwrap();
    let net = &db.pcb.as_ref().unwrap().network.as_ref().unwrap().nets[0];
    let pins: Vec<(&str, &str)> = net.pins.iter().map(|pin| (pin.component_id.as_str(), pin.pin_id.as_str())).collect();
    assert_eq!(pins, vec![("U1", "1"), ("U 2", "3"), ("R1", "2")]);
}

#[test]
fn rejects_a_broken_design() {
    let mut db = SpecctraDb::default();
    assert!(db.load_pcb("(pcb x (structure (bogus)))").is_err());
    assert!(db.load_pcb("(pcb x (unit mm)").is_err());
}
