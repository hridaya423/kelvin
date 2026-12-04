use std::path::{Path, PathBuf};

use super::{
    LegacyLibCache, create_library, delete_library, delete_symbol_from_library, format_part, save_library, save_symbol_to_library, write_library,
};

const SAMPLE: &str = "EESchema-LIBRARY Version 2.4\n#encoding utf-8\n#\n# 74LS00\n#\nDEF 74LS00 U 0 30 Y Y 4 F N\nF0 \"U\" 0 50 50 H V C CNN\nF1 \"74LS00\" 0 -50 50 H V C CNN\nF2 \"\" 0 0 50 H I C CNN\nF3 \"\" 0 0 50 H I C CNN\nALIAS 74HC00\n$FPLIST\n DIP*\n$ENDFPLIST\nDRAW\nP 3 1 1 10 -100 100 -100 -100 100 0 N\nX ~ 1 -300 50 200 R 50 50 1 1 I\nENDDRAW\nENDDEF\n#\n#End Library\n";

fn scratch(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("kelvin-legacy-lib-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    directory
}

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
fn every_corpus_library_reads_again_as_it_was_written() {
    let reference = PathBuf::from(std::env::var("KELVIN_REF").unwrap_or_else(|_| "D:/kelvin/ref".to_owned())).join("kicad");
    let mut found = Vec::new();
    libraries(&reference, &mut found);
    found.sort();
    let directory = scratch("corpus");
    let (mut equal, mut different) = (0, Vec::new());
    for (index, path) in found.iter().enumerate() {
        let Ok(cache) = LegacyLibCache::load(path) else { continue };
        let library = cache.symbol_lib();
        let copy = directory.join(format!("{index}.lib"));
        std::fs::write(&copy, write_library(&library)).unwrap();
        let again = LegacyLibCache::load(&copy).unwrap().symbol_lib();
        if again.symbols.len() == library.symbols.len() && again.symbols.iter().zip(&library.symbols).all(|(a, b)| a.name == b.name && a.items.len() == b.items.len()) {
            equal += 1;
        } else {
            different.push(path.display().to_string());
        }
    }
    let _ = std::fs::remove_dir_all(&directory);
    eprintln!("legacy library writer: {equal} equal, {} different of {}", different.len(), found.len());
    assert!(equal > 0);
    assert!(different.is_empty(), "{different:?}");
}

#[test]
fn a_symbol_goes_into_a_new_library_and_comes_out_again() {
    let directory = scratch("save");
    let source = directory.join("source.lib");
    std::fs::write(&source, SAMPLE).unwrap();
    std::fs::write(source.with_extension("dcm"), "EESchema-DOCLIB  Version 2.0\n#\n$CMP 74LS00\nD Quad NAND\n$ENDCMP\n#\n#End Doc Library\n").unwrap();
    let symbol = LegacyLibCache::load(&source).unwrap().symbol_lib().symbols.into_iter().find(|symbol| symbol.name == "74LS00").unwrap();
    let target = directory.join("target.lib");
    create_library(&target, true).unwrap();
    assert!(create_library(&target, true).is_err());
    assert_eq!(std::fs::read_to_string(&target).unwrap(), crate::richio::text_mode("EESchema-LIBRARY Version 2.4\n#encoding utf-8\n#\n#End Library\n"));
    assert_eq!(std::fs::read_to_string(target.with_extension("dcm")).unwrap(), crate::richio::text_mode("EESchema-DOCLIB  Version 2.0\n#\n#End Doc Library\n"));
    save_symbol_to_library(&target, &symbol, true).unwrap();
    let text = std::fs::read_to_string(&target).unwrap().replace("\r\n", "\n");
    assert!(text.contains("DEF 74LS00 U 0 30 Y Y 4 F N\n"));
    assert!(text.contains("$FPLIST\n DIP*\n$ENDFPLIST\n"));
    assert!(text.contains("X ~ 1 -300 50 200 R 50 50 1 1 I\n"));
    assert_eq!(std::fs::read_to_string(target.with_extension("dcm")).unwrap(), crate::richio::text_mode("EESchema-DOCLIB  Version 2.0\n#\n$CMP 74LS00\nD Quad NAND\n$ENDCMP\n#\n#End Doc Library\n"));
    let reloaded = LegacyLibCache::load(&target).unwrap().symbol_lib();
    assert_eq!(reloaded.symbols.len(), 1);
    assert_eq!(reloaded.symbols[0].items.len(), symbol.items.len());
    assert!(text.contains(&format_part(&symbol)));
    assert_eq!(reloaded.symbols[0].fp_filters, symbol.fp_filters);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn deleting_a_root_symbol_removes_its_aliases_and_deleting_an_alias_keeps_the_root() {
    let directory = scratch("delete");
    let path = directory.join("lib.lib");
    std::fs::write(&path, SAMPLE).unwrap();
    delete_symbol_from_library(&path, "74HC00", false).unwrap();
    let names: Vec<String> = LegacyLibCache::load(&path).unwrap().symbol_lib().symbols.into_iter().map(|symbol| symbol.name).collect();
    assert_eq!(names, ["74LS00"]);
    assert!(delete_symbol_from_library(&path, "missing", false).is_err());
    delete_symbol_from_library(&path, "74LS00", false).unwrap();
    assert!(LegacyLibCache::load(&path).unwrap().symbol_lib().symbols.is_empty());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn replacing_a_root_symbol_promotes_its_first_alias() {
    let directory = scratch("replace");
    let path = directory.join("lib.lib");
    std::fs::write(&path, SAMPLE).unwrap();
    let mut cache = LegacyLibCache::load(&path).unwrap();
    let mut replacement = cache.symbol_lib().symbols.into_iter().find(|symbol| symbol.name == "74LS00").unwrap();
    replacement.items.clear();
    cache.add_symbol(&replacement);
    let library = cache.symbol_lib();
    let alias = library.symbols.iter().find(|symbol| symbol.name == "74HC00").unwrap();
    assert!(!alias.is_derived, "the alias became a root symbol");
    assert_eq!(alias.items.len(), 2, "the alias took the drawing of the old root");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn save_library_writes_the_cache_to_another_file_and_delete_library_removes_a_file() {
    let directory = scratch("copy");
    let path = directory.join("lib.lib");
    std::fs::write(&path, SAMPLE).unwrap();
    let cache = LegacyLibCache::load(&path).unwrap();
    let copy = directory.join("copy.lib");
    save_library(&copy, Some(&cache), false).unwrap();
    assert_eq!(LegacyLibCache::load(&copy).unwrap().symbol_lib().symbols.len(), 2);
    assert!(!copy.with_extension("dcm").exists());
    let empty = directory.join("empty.lib");
    save_library(&empty, None, false).unwrap();
    assert!(LegacyLibCache::load(&empty).unwrap().symbol_lib().symbols.is_empty());
    assert!(delete_library(&copy).unwrap());
    assert!(!delete_library(&copy).unwrap());
    let _ = std::fs::remove_dir_all(&directory);
}
