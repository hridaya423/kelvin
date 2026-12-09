use std::path::{Path, PathBuf};

use super::env_vars::Environment;
use super::library_table::{LibraryTable, LibraryTableRow, LibraryTableType};
use super::start_wizard::{
    LibrariesMode, apply_library_defaults, create_global_table, finish_libraries, finish_privacy, finish_settings, invalid_global_tables, migrate_built_in_libraries, settings_need_user_input,
    stock_tables_missing,
};
use crate::settings::common_settings::new_common_settings;
use crate::settings::kicad_settings::new_kicad_settings;

const STOCK_SYMBOLS: &str = "C:/stock/template/sym-lib-table";

fn stock_environment(stock: &Path) -> Environment {
    let mut environment = Environment::new();
    environment.set("KICAD10_TEMPLATE_DIR", &stock.to_string_lossy());
    environment
}

fn stock_folder(name: &str) -> PathBuf {
    let stock = crate::test_ref::scratch(name);
    std::fs::write(stock.join("sym-lib-table"), "(sym_lib_table (version 7))").unwrap();
    std::fs::write(stock.join("fp-lib-table"), "(fp_lib_table (version 7))").unwrap();
    stock
}

fn row(nickname: &str, library_type: &str, uri: &str) -> LibraryTableRow {
    LibraryTableRow { nickname: nickname.to_owned(), library_type: library_type.to_owned(), uri: uri.to_owned(), ..LibraryTableRow::default() }
}

fn table(table_type: LibraryTableType, rows: Vec<LibraryTableRow>) -> LibraryTable {
    LibraryTable { table_type, version: Some(7), rows }
}

#[test]
fn the_global_tables_are_created_with_the_stock_chain_or_empty_and_then_count_as_valid() {
    let settings = crate::test_ref::scratch("create-settings");
    let stock = stock_folder("create-stock");
    let environment = stock_environment(&stock);
    assert_eq!(invalid_global_tables(&settings), [LibraryTableType::Symbol, LibraryTableType::Footprint, LibraryTableType::DesignBlock]);
    assert!(create_global_table(&settings, &environment, LibraryTableType::Symbol, true));
    assert!(create_global_table(&settings, &environment, LibraryTableType::Footprint, false));
    let chained = LibraryTable::read(&settings.join("sym-lib-table"), LibraryTableType::Symbol).unwrap();
    assert_eq!(chained.rows.len(), 1);
    let link = &chained.rows[0];
    assert_eq!((link.nickname.as_str(), link.library_type.as_str(), link.description.as_str()), ("KiCad", "Table", "KiCad Default Libraries"));
    assert_eq!(link.uri, stock.join("sym-lib-table").to_string_lossy().replace('\\', "/"));
    assert!(LibraryTable::read(&settings.join("fp-lib-table"), LibraryTableType::Footprint).unwrap().rows.is_empty());
    assert_eq!(invalid_global_tables(&settings), [LibraryTableType::DesignBlock]);
    std::fs::write(settings.join("design-block-lib-table"), "(not a table").unwrap();
    assert_eq!(invalid_global_tables(&settings), [LibraryTableType::DesignBlock], "a table that does not parse is invalid");
    apply_library_defaults(&settings, &environment);
    assert!(invalid_global_tables(&settings).is_empty());
    assert_eq!(LibraryTable::read(&settings.join("design-block-lib-table"), LibraryTableType::DesignBlock).unwrap().rows.len(), 1, "the defaults of Cancel chain the stock tables");
}

#[test]
fn the_wizard_reports_the_stock_tables_that_are_missing_except_for_design_blocks() {
    let stock = stock_folder("missing-stock");
    let environment = stock_environment(&stock);
    assert!(!stock_tables_missing(&environment, &[LibraryTableType::Symbol, LibraryTableType::DesignBlock]), "the stock folder has no design block table, which KiCad ignores");
    std::fs::remove_file(stock.join("fp-lib-table")).unwrap();
    assert!(stock_tables_missing(&environment, &[LibraryTableType::Footprint]));
}

#[test]
fn migrate_built_in_libraries_cases() {
    let cases: [(&str, fn()); 2] = [
        ("migrating_the_built_in_libraries_replaces_the_versioned_rows_by_one_chained_row", || {
            let mut symbols = table(LibraryTableType::Symbol, vec![row("Device", "KiCad", "${KICAD8_SYMBOL_DIR}/Device.kicad_sym"), row("Mine", "KiCad", "/home/me/mine.kicad_sym"), row("R", "KiCad", "${KICAD9_SYMBOL_DIR}/R.kicad_sym")]);
            assert!(migrate_built_in_libraries(&mut symbols, STOCK_SYMBOLS, true));
            let names: Vec<&str> = symbols.rows.iter().map(|row| row.nickname.as_str()).collect();
            assert_eq!(names, ["KiCad", "Mine"]);
            assert_eq!((symbols.rows[0].library_type.as_str(), symbols.rows[0].uri.as_str()), ("Table", STOCK_SYMBOLS));

            let mut untouched = table(LibraryTableType::Symbol, vec![row("Mine", "KiCad", "/home/me/mine.kicad_sym")]);
            assert!(!migrate_built_in_libraries(&mut untouched, STOCK_SYMBOLS, true), "a table that never used the built-in libraries gets none");
            assert_eq!(untouched.rows.len(), 1);

            let mut footprints = table(LibraryTableType::Footprint, vec![row("Package_SO", "KiCad", "${KICAD7_FOOTPRINT_DIR}/Package_SO.pretty"), row("S", "KiCad", "${KICAD7_SYMBOL_DIR}/not-a-footprint")]);
            assert!(migrate_built_in_libraries(&mut footprints, "C:/stock/template/fp-lib-table", true));
            assert_eq!(footprints.rows.len(), 2, "the footprint pattern leaves a symbol path alone");
        }),
        ("an_existing_chained_row_is_pointed_at_the_stock_table_and_never_added_twice", || {
            let working = crate::test_ref::scratch("working-chain").join("sym-lib-table");
            std::fs::write(&working, "(sym_lib_table (version 7))").unwrap();
            let working_uri = working.to_string_lossy().into_owned();
            let mut old = table(LibraryTableType::Symbol, vec![row("KiCad", "Table", &working_uri), row("A", "KiCad", "${KICAD9_SYMBOL_DIR}/A.kicad_sym")]);
            assert!(migrate_built_in_libraries(&mut old, STOCK_SYMBOLS, false));
            assert_eq!((old.rows.len(), old.rows[0].uri.as_str()), (1, working_uri.as_str()), "a chained table that works stays when the stock path is missing, and no second chain is added");
            let mut moved = table(LibraryTableType::Symbol, vec![row("KiCad", "Table", &working_uri)]);
            assert!(migrate_built_in_libraries(&mut moved, STOCK_SYMBOLS, true));
            assert_eq!((moved.rows[0].uri.as_str(), moved.rows[0].description.as_str()), (STOCK_SYMBOLS, "KiCad Default Libraries"));

            let mut latest = table(LibraryTableType::Symbol, vec![row("KiCad", "Table", STOCK_SYMBOLS)]);
            assert!(!migrate_built_in_libraries(&mut latest, STOCK_SYMBOLS, true));

            let mut broken = table(LibraryTableType::Symbol, vec![row("KiCad", "Table", "C:/gone/sym-lib-table")]);
            assert!(migrate_built_in_libraries(&mut broken, STOCK_SYMBOLS, true));
            assert_eq!(broken.rows[0].uri, STOCK_SYMBOLS);

            let mut wild = table(LibraryTableType::Symbol, vec![row("KiCad", "Table", "C:/stock/*/sym-lib-table")]);
            assert!(!migrate_built_in_libraries(&mut wild, STOCK_SYMBOLS, true), "the test of the stock path is a wildcard match, as wxString::Matches");
        }),
    ];
    for (label, case) in cases {
        if let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(case)) {
            let message = payload.downcast_ref::<&str>().map(|text| (*text).to_owned()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_default();
            panic!("{label}: {message}");
        }
    }
}

#[test]
fn finishing_the_libraries_page_follows_the_chosen_mode() {
    let stock = stock_folder("finish-stock");
    let environment = stock_environment(&stock);
    let imported = crate::test_ref::scratch("finish-import");
    std::fs::write(imported.join("sym-lib-table"), table(LibraryTableType::Symbol, vec![row("Device", "KiCad", "${KICAD8_SYMBOL_DIR}/Device.kicad_sym")]).write()).unwrap();
    finish_libraries(&imported, &environment, LibrariesMode::Import, true);
    let symbols = LibraryTable::read(&imported.join("sym-lib-table"), LibraryTableType::Symbol).unwrap();
    assert_eq!((symbols.rows.len(), symbols.rows[0].nickname.as_str()), (1, "KiCad"), "the imported table is migrated");
    assert!(LibraryTable::read(&imported.join("fp-lib-table"), LibraryTableType::Footprint).unwrap().rows.is_empty(), "a table that the import did not bring is made empty");

    let kept = crate::test_ref::scratch("finish-keep");
    std::fs::write(kept.join("sym-lib-table"), table(LibraryTableType::Symbol, vec![row("Device", "KiCad", "${KICAD8_SYMBOL_DIR}/Device.kicad_sym")]).write()).unwrap();
    finish_libraries(&kept, &environment, LibrariesMode::Import, false);
    assert_eq!(LibraryTable::read(&kept.join("sym-lib-table"), LibraryTableType::Symbol).unwrap().rows[0].nickname, "Device", "without the migration the rows stay");

    let blank = crate::test_ref::scratch("finish-blank");
    finish_libraries(&blank, &environment, LibrariesMode::CreateBlank, true);
    assert!(invalid_global_tables(&blank).is_empty());
    assert!(LibraryTable::read(&blank.join("sym-lib-table"), LibraryTableType::Symbol).unwrap().rows.is_empty());

    let stocked = crate::test_ref::scratch("finish-defaults");
    finish_libraries(&stocked, &environment, LibrariesMode::UseDefaults, true);
    assert_eq!(LibraryTable::read(&stocked.join("sym-lib-table"), LibraryTableType::Symbol).unwrap().rows.len(), 1);
}

#[test]
fn the_settings_page_imports_a_previous_version_or_writes_the_defaults() {
    let fresh = crate::test_ref::scratch("settings-fresh").join("10.0");
    assert!(settings_need_user_input(&fresh), "no settings folder asks the user");
    finish_settings(&fresh, None);
    assert!(fresh.join("kicad_common.json").is_file());
    assert!(!settings_need_user_input(&fresh));

    let previous = crate::test_ref::scratch("settings-previous");
    let mut old = new_common_settings();
    old.values.system_text_editor = "C:/old/editor.exe".to_owned();
    old.save_to_file(Some(&previous), true);
    std::fs::write(previous.join("old.hotkeys"), "x").unwrap();
    let imported = crate::test_ref::scratch("settings-imported").join("10.0");
    finish_settings(&imported, Some(&previous));
    let mut common = new_common_settings();
    common.load_from_file(Some(&imported)).unwrap();
    assert_eq!(common.values.system_text_editor, "C:/old/editor.exe");
    assert!(!imported.join("old.hotkeys").exists(), "hotkey files are not imported");
}

#[test]
fn the_privacy_page_writes_the_package_choice_and_leaves_what_kicad_asks_for_itself() {
    let settings = crate::test_ref::scratch("privacy");
    finish_privacy(&settings, false);
    let mut kicad = new_kicad_settings();
    kicad.load_from_file(Some(&settings)).unwrap();
    assert_eq!((kicad.values.system_check_for_kicad_updates, kicad.values.pcm_check_for_updates), (true, false));
    let mut common = new_common_settings();
    let _ = common.load_from_file(Some(&settings));
    assert!(!common.values.do_not_show_again_update_check_prompt && !common.values.do_not_show_again_data_collection_prompt);
}

#[test]
fn a_library_table_that_the_wizard_cannot_write_is_named() {
    let environment = stock_environment(&stock_folder("unwritable-stock"));
    let settings = crate::test_ref::scratch("unwritable");
    let table_path = settings.join("sym-lib-table");
    let old = table(LibraryTableType::Symbol, vec![row("Device", "KiCad", "${KICAD8_SYMBOL_DIR}/Device.kicad_sym")]).write();
    std::fs::write(&table_path, &old).unwrap();
    std::fs::create_dir(settings.join("fp-lib-table")).unwrap();
    let mut permissions = std::fs::metadata(&table_path).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&table_path, permissions.clone()).unwrap();
    let failures = finish_libraries(&settings, &environment, LibrariesMode::Import, true);
    permissions.set_readonly(false);
    std::fs::set_permissions(&table_path, permissions).unwrap();
    assert_eq!(std::fs::read_to_string(&table_path).unwrap(), old);
    assert!(failures.len() == 2 && failures[0].contains("sym-lib-table") && failures[1].contains("fp-lib-table"), "{failures:?}");
    std::fs::remove_dir(settings.join("fp-lib-table")).unwrap();
    assert_eq!(finish_libraries(&settings, &environment, LibrariesMode::Import, true), Vec::<String>::new());
}
