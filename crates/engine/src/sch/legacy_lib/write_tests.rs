use std::path::{Path, PathBuf};

use super::{LegacyLibCache, write_library};

fn libraries(root: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            libraries(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "lib") {
            found.push(path);
        }
    }
}

#[test]
#[ignore]
fn a_library_that_kicad_wrote_is_written_again_as_it_was() {
    let reference = PathBuf::from(std::env::var("KELVIN_REF").unwrap_or_else(|_| "D:/kelvin/ref".to_owned())).join("kicad/qa/data");
    let mut found = Vec::new();
    libraries(&reference, &mut found);
    found.sort();
    let (mut equal, mut different) = (0, Vec::new());
    for path in found {
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
        if !text.starts_with("EESchema-LIBRARY Version 2.4\n#encoding utf-8\n") {
            continue;
        }
        let Ok(cache) = LegacyLibCache::load(&path) else { continue };
        let written = write_library(&cache.symbol_lib());
        if written == text {
            equal += 1;
        } else {
            let line = written.lines().zip(text.lines()).position(|(a, b)| a != b).unwrap_or(0);
            different.push(format!("{} line {}: {:?} against {:?}", path.display(), line + 1, written.lines().nth(line), text.lines().nth(line)));
        }
    }
    eprintln!("legacy library writer: {equal} equal, {} different", different.len());
    for line in &different {
        eprintln!("{line}");
    }
    assert!(equal > 0);
}
