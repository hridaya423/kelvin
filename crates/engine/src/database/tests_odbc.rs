use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::sch::common::LibId;
use crate::sch::field::FieldId;
use crate::sch::lib_symbol::LibSymbol;

use super::connection::DatabaseConnection;
use super::sch_io_database::SchIoDatabase;

const DRIVER: &str = "Microsoft Access Text Driver (*.txt, *.csv)";
const PARTS: &str = "Part ID,Value,Cost,Symbols,Footprints\r\nR-1,10k,0.5,Device:R,Resistor_SMD:R_0603_1608Metric\r\nR-2,4k7,1.25,Device:R,Resistor_SMD:R_0402_1005Metric\r\nR-3,1M,,Device:R,\r\n";

fn scratch(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("database-odbc-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the scratch directory is created");
    std::fs::write(directory.join("Parts.csv"), PARTS).expect("the table is written");
    directory
}

fn connection_string(directory: &std::path::Path) -> String {
    format!("Driver={{{DRIVER}}};Dbq={};Extensions=asc,csv,tab,txt;", directory.to_string_lossy().replace('\\', "/"))
}

fn names(columns: &[&str]) -> BTreeSet<String> {
    columns.iter().map(|column| column.to_string()).collect()
}

fn connect(directory: &std::path::Path) -> Option<DatabaseConnection> {
    let mut dc = DatabaseConnection::new(&connection_string(directory), 2, false);
    if dc.connect() {
        return Some(dc);
    }
    println!("skipped: the ODBC driver {DRIVER:?} is not usable here: {}", dc.last_error());
    None
}

fn no_source(_: &LibId) -> Option<LibSymbol> {
    None
}

#[test]
fn a_text_source_connects_through_the_odbc_manager_and_reads_rows() {
    let directory = scratch("rows");
    let Some(mut dc) = connect(&directory) else { return };
    assert!(dc.is_connected());
    assert!(dc.cache_table_info("Parts.csv", &names(&["Part ID", "Value", "Cost"]), &BTreeSet::new()));

    let found = dc.select_one("Parts.csv", ("Part ID", "R-2"));
    assert!(found.is_some(), "R-2 is in the table: {}", dc.last_error());
    let row = found.expect("R-2 is in the table");
    assert_eq!(row.get("Value").map(String::as_str), Some("4k7"));
    assert_eq!(row.get("Cost").map(String::as_str), Some("1.25"));

    let row = dc.select_one("Parts.csv", ("Part ID", "R-3")).expect("R-3 is in the table");
    assert_eq!(row.get("Cost").map(String::as_str), Some(""), "an empty number is an empty string");

    let all = dc.select_all("Parts.csv", "Part ID").expect("the table is read");
    assert_eq!(all.len(), 3);

    assert!(dc.select_one("Parts.csv", ("Part ID", "R-9")).is_none());
    assert!(dc.is_connected());
    dc.disconnect();
    assert!(!dc.is_connected());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_table_the_source_lacks_is_not_cached() {
    let directory = scratch("missing");
    let Some(mut dc) = connect(&directory) else { return };
    assert!(!dc.cache_table_info("Nothing.csv", &names(&["Part ID"]), &BTreeSet::new()));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_broken_source_reports_the_message_of_the_driver() {
    let directory = scratch("broken");
    let mut dc = DatabaseConnection::new(&format!("Driver={{{DRIVER}}};Dbq={}/no/such/folder;", directory.to_string_lossy().replace('\\', "/")), 2, false);
    if dc.connect() {
        println!("skipped: the driver accepted a folder that does not exist");
        return;
    }
    assert!(!dc.last_error().is_empty());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_library_file_names_the_text_driver_and_its_rows_become_symbols() {
    let directory = scratch("plugin");
    if connect(&directory).is_none() {
        return;
    }
    let library = serde_json::json!({
        "meta": { "version": 0, "filename": "text.kicad_dbl" },
        "name": "Text source",
        "description": "Rows of a CSV file through the ODBC manager",
        "source": { "type": "odbc", "dsn": "", "username": "", "password": "", "timeout_seconds": 2, "connection_string": connection_string(&directory) },
        "libraries": [{ "name": "Parts", "table": "Parts.csv", "key": "Part ID", "symbols": "Symbols", "footprints": "Footprints", "fields": [{ "column": "Value", "name": "Value", "visible_on_add": true, "visible_in_chooser": true, "show_name": false }] }]
    });
    let path = directory.join("text.kicad_dbl");
    std::fs::write(&path, serde_json::to_string_pretty(&library).expect("the library is serialized")).expect("the library is written");

    let mut plugin = SchIoDatabase::new();
    let symbols = plugin.enumerate_symbol_lib(&path.to_string_lossy(), false, &no_source).expect("the library loads");
    assert_eq!(symbols.len(), 3);
    let symbol = plugin.load_symbol(&path.to_string_lossy(), "Parts/R-2", &no_source).expect("the library loads").expect("Parts/R-2 loads");
    assert_eq!(symbol.field(FieldId::Footprint).map(|field| field.text.text.as_str()), Some("Resistor_SMD:R_0402_1005Metric"));
    let _ = std::fs::remove_dir_all(&directory);
}
