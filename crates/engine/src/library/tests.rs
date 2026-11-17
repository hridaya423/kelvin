use std::path::PathBuf;

use crate::project::env_vars::Environment;

use super::search::{FootprintFilter, search};
use super::{LibraryError, LibraryKind, LibraryManager};

const SYMBOLS: &str = r#"(kicad_symbol_lib (version 20251024) (generator "test") (generator_version "10.0")
  (symbol "R" (pin_numbers (hide yes)) (pin_names (offset 0)) (exclude_from_sim no) (in_bom yes) (on_board yes)
    (property "Reference" "R" (at 0 0 0) (effects (font (size 1.27 1.27))))
    (property "Value" "R" (at 0 0 0) (effects (font (size 1.27 1.27))))
    (property "Footprint" "" (at 0 0 0) (effects (font (size 1.27 1.27)) (hide yes)))
    (property "Datasheet" "~" (at 0 0 0) (effects (font (size 1.27 1.27)) (hide yes)))
    (property "Description" "Resistor" (at 0 0 0) (effects (font (size 1.27 1.27)) (hide yes)))
    (property "ki_keywords" "R res resistor" (at 0 0 0) (effects (font (size 1.27 1.27)) (hide yes)))
    (property "ki_fp_filters" "R_*" (at 0 0 0) (effects (font (size 1.27 1.27)) (hide yes)))
    (symbol "R_1_1"
      (pin passive line (at 0 3.81 270) (length 1.27) (name "~" (effects (font (size 1.27 1.27)))) (number "1" (effects (font (size 1.27 1.27)))))
      (pin passive line (at 0 -3.81 90) (length 1.27) (name "~" (effects (font (size 1.27 1.27)))) (number "2" (effects (font (size 1.27 1.27)))))))
  (symbol "R_Small" (extends "R")
    (property "Reference" "R" (at 0 0 0) (effects (font (size 1.27 1.27))))
    (property "Value" "R_Small" (at 0 0 0) (effects (font (size 1.27 1.27))))
    (property "Footprint" "" (at 0 0 0) (effects (font (size 1.27 1.27)) (hide yes)))
    (property "Datasheet" "~" (at 0 0 0) (effects (font (size 1.27 1.27)) (hide yes)))
    (property "Description" "" (at 0 0 0) (effects (font (size 1.27 1.27)) (hide yes)))))
"#;

fn footprint(name: &str, description: &str, pads: &[&str]) -> String {
    let mut text = format!(
        "(footprint \"{name}\"\n\t(version 20260206)\n\t(generator \"test\")\n\t(layer \"F.Cu\")\n\t(descr \"{description}\")\n\t(tags \"resistor\")\n\t(attr smd)\n"
    );
    for (index, number) in pads.iter().enumerate() {
        text.push_str(&format!(
            "\t(pad \"{number}\" smd roundrect (at {} 0) (size 0.8 0.95) (layers \"F.Cu\" \"F.Mask\" \"F.Paste\") (roundrect_rratio 0.25))\n",
            index as f64 - 0.5
        ));
    }
    text.push_str(")\n");
    text
}

struct Project {
    dir: PathBuf,
}

impl Project {
    fn new(name: &str) -> Project {
        let dir = std::env::temp_dir().join(format!("kelvin-library-project-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Resistor_SMD.pretty")).unwrap();
        std::fs::write(dir.join("Device.kicad_sym"), SYMBOLS).unwrap();
        std::fs::write(
            dir.join("sym-lib-table"),
            "(sym_lib_table\n\t(version 7)\n\t(lib (name \"Device\") (type \"KiCad\") (uri \"${KIPRJMOD}/Device.kicad_sym\") (options \"\") (descr \"Parts\"))\n\t(lib (name \"Off\") (type \"KiCad\") (uri \"${KIPRJMOD}/Off.kicad_sym\") (options \"\") (descr \"\") (disabled))\n)\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("fp-lib-table"),
            "(fp_lib_table\n\t(version 7)\n\t(lib (name \"Resistor_SMD\") (type \"KiCad\") (uri \"${KIPRJMOD}/Resistor_SMD.pretty\") (options \"\") (descr \"\"))\n)\n",
        )
        .unwrap();
        std::fs::write(dir.join("Resistor_SMD.pretty/R_0603.kicad_mod"), footprint("R_0603", "Resistor SMD 0603", &["1", "2"])).unwrap();
        std::fs::write(dir.join("Resistor_SMD.pretty/R_Array_4.kicad_mod"), footprint("R_Array_4", "Resistor array", &["1", "2", "3", "4"])).unwrap();
        std::fs::write(dir.join("Resistor_SMD.pretty/Broken.kicad_mod"), "(footprint \"Broken\" (version").unwrap();
        Project { dir }
    }

    fn manager(&self) -> LibraryManager {
        LibraryManager::new(Environment::new(), Some(&self.dir), None, None)
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn rows_come_from_the_project_tables_and_a_disabled_library_refuses() {
    let project = Project::new("rows");
    let manager = project.manager();
    let rows = manager.rows(LibraryKind::Symbol);
    assert_eq!(rows.iter().map(|row| row.nickname.as_str()).collect::<Vec<_>>(), ["Device", "Off"]);
    assert_eq!(rows[0].path, project.dir.join("Device.kicad_sym"));
    assert!(rows[1].disabled);
    assert_eq!(manager.symbol_library("Off").unwrap_err(), LibraryError::Disabled("Off".to_string()));
    assert!(matches!(manager.symbol_library("Nope"), Err(LibraryError::NoSuchLibrary { .. })));
    assert_eq!(manager.chooser_rows(LibraryKind::Symbol).count(), 1);
}

#[test]
fn a_derived_symbol_shows_what_it_inherits() {
    let project = Project::new("derived");
    let manager = project.manager();
    let library = manager.symbol_library("Device").unwrap();
    let names: Vec<&str> = library.infos.iter().map(|info| info.name.as_str()).collect();
    assert_eq!(names, ["R", "R_Small"]);
    let small = &library.infos[1];
    assert_eq!(small.derived_from.as_deref(), Some("R"));
    assert_eq!(small.description, "Resistor");
    assert_eq!((small.pins, small.units), (2, 1));
    let detail = library.detail("R_Small").unwrap();
    assert_eq!(detail.lib_id, "Device:R_Small");
    assert_eq!(detail.value, "R_Small");
    assert_eq!(detail.pin_list.iter().map(|pin| pin.number.as_str()).collect::<Vec<_>>(), ["1", "2"]);
    assert_eq!(manager.symbol("Device:R_Small").unwrap().items.len(), 2);
    assert!(matches!(manager.symbol("Device:Nope"), Err(LibraryError::NoSuchItem { .. })));
    assert!(matches!(manager.symbol("Device"), Err(LibraryError::BadLibId(_))));
}

#[test]
fn a_footprint_library_lists_its_files_and_reports_the_one_that_does_not_read() {
    let project = Project::new("footprints");
    let manager = project.manager();
    let library = manager.footprint_library("Resistor_SMD").unwrap();
    assert_eq!(library.infos.iter().map(|info| (info.name.as_str(), info.unique_pad_count)).collect::<Vec<_>>(), [("R_0603", 2), ("R_Array_4", 4)]);
    assert_eq!(library.errors.len(), 1);
    assert_eq!(library.errors[0].name, "Broken");
    let detail = library.detail("R_0603").unwrap();
    assert_eq!(detail.attributes, ["smd"]);
    assert_eq!(detail.pads.len(), 2);
    assert_eq!(detail.pads[0].shape, "roundrect");
    assert_eq!(detail.layers, ["F.Cu", "F.Mask", "F.Paste"]);
    assert_eq!(manager.footprint("Resistor_SMD:R_0603").unwrap().fpid.format(), "Resistor_SMD:R_0603");
}

#[test]
fn a_library_loads_again_when_its_file_changed() {
    let project = Project::new("stale");
    let manager = project.manager();
    let first = manager.symbol_library("Device").unwrap();
    assert!(std::sync::Arc::ptr_eq(&first, &manager.symbol_library("Device").unwrap()));
    let footprints = manager.footprint_library("Resistor_SMD").unwrap();
    std::fs::write(project.dir.join("Device.kicad_sym"), SYMBOLS.replace("(symbol \"R_Small\"", "(symbol \"R_Tiny\"").replace("\"R_Small\"", "\"R_Tiny\"")).unwrap();
    std::fs::write(project.dir.join("Resistor_SMD.pretty/R_1206.kicad_mod"), footprint("R_1206", "Resistor SMD 1206", &["1", "2"])).unwrap();
    assert!(std::sync::Arc::ptr_eq(&first, &manager.symbol_library("Device").unwrap()));
    std::thread::sleep(super::manager::RECHECK_AFTER + std::time::Duration::from_millis(100));
    assert_eq!(manager.symbol_library("Device").unwrap().infos[1].name, "R_Tiny");
    assert_eq!(manager.footprint_library("Resistor_SMD").unwrap().infos.len(), footprints.infos.len() + 1);
}

#[test]
fn search_ranks_by_name_then_score_and_filters_footprints_by_symbol() {
    let project = Project::new("search");
    let manager = project.manager();
    let result = search(&manager, LibraryKind::Symbol, "res", 10, None);
    assert_eq!(result.hits.iter().map(|hit| hit.lib_id.as_str()).collect::<Vec<_>>(), ["Device:R", "Device:R_Small"]);
    assert_eq!(search(&manager, LibraryKind::Symbol, "r", 10, None).hits[0].lib_id, "Device:R");
    assert!(search(&manager, LibraryKind::Symbol, "res zzz", 10, None).hits.is_empty());
    assert_eq!(search(&manager, LibraryKind::Symbol, "", 1, None).total, 2);

    let footprints = search(&manager, LibraryKind::Footprint, "0603", 10, None);
    assert_eq!(footprints.hits.iter().map(|hit| hit.lib_id.as_str()).collect::<Vec<_>>(), ["Resistor_SMD:R_0603"]);
    let filter = FootprintFilter::for_symbol(&manager, "Device:R").unwrap();
    assert_eq!((filter.patterns.as_slice(), filter.pin_count), (["R_*".to_string()].as_slice(), 2));
    let kept = search(&manager, LibraryKind::Footprint, "", 10, Some(&filter));
    assert_eq!(kept.hits.iter().map(|hit| hit.name.as_str()).collect::<Vec<_>>(), ["R_0603"]);
}
