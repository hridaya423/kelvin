use crate::shell::{State, View};

fn fixture_directory() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("KELVIN_REF").unwrap_or_else(|_| "D:/kelvin/ref".to_owned())).join("kicad/qa/data/dblib")
}

pub fn open(s: &mut State) {
    s.set_view(View::Schematic);
    s.open_database_settings(&fixture_directory().join("qa_dblib.kicad_dbl"));
}

pub fn unreachable(s: &mut State) {
    s.set_view(View::Schematic);
    let dir = std::env::temp_dir().join(format!("kelvin-dbl-scene-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("parts.kicad_dbl");
    let _ = std::fs::write(&path, r#"{"meta":{"version":0},"name":"Parts","source":{"type":"odbc","dsn":"kelvin-parts","username":"reader","password":"secret","timeout_seconds":1,"connection_string":""},"libraries":[]}"#);
    s.open_database_settings(&path);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(name: &str, source: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("kelvin-dbl-test-{name}-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("parts.kicad_dbl");
        std::fs::write(&path, format!(r#"{{"meta":{{"version":0}},"name":"Parts","source":{source},"libraries":[]}}"#)).unwrap();
        path
    }

    #[test]
    fn the_dialog_shows_the_connection_and_cache_of_the_file_and_a_dsn_that_does_not_exist_fails_the_test() {
        let mut s = State::blank();
        let path = written("dsn", r#"{"type":"odbc","dsn":"kelvin-missing-dsn","username":"reader","password":"secret","timeout_seconds":1,"connection_string":""}"#);
        s.open_database_settings(&path);
        let d = s.database_settings.as_ref().unwrap();
        assert!(!d.uses_connection_string());
        assert_eq!((d.source.dsn.as_str(), d.source.username.as_str(), d.source.password.as_str()), ("kelvin-missing-dsn", "reader", "secret"));
        assert!(d.connection_status.starts_with("Database connection failed: "), "a configuration that may be valid is tested at once: {}", d.connection_status);
        s.database_settings_reload();
        assert_eq!(s.database_settings.as_ref().unwrap().libraries_status, "No connection to database");
        s.close_database_settings();
        assert!(s.database_settings.is_none());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_connection_string_takes_the_place_of_the_dsn_and_an_empty_configuration_is_not_tested() {
        let mut s = State::blank();
        let path = written("string", r#"{"type":"odbc","dsn":"","username":"","password":"","timeout_seconds":1,"connection_string":"Driver={Missing};Database=none"}"#);
        s.open_database_settings(&path);
        assert!(s.database_settings.as_ref().unwrap().uses_connection_string());
        let empty = written("empty", r#"{"type":"odbc","dsn":"","username":"","password":"","timeout_seconds":1,"connection_string":""}"#);
        s.open_database_settings(&empty);
        assert!(s.database_settings.as_ref().unwrap().connection_status.is_empty(), "no test runs without a DSN or a connection string");
        s.open_database_settings(&path.with_file_name("missing.kicad_dbl"));
        assert!(s.database_settings.as_ref().unwrap().load_error.is_some(), "a missing file is reported");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
        let _ = std::fs::remove_dir_all(empty.parent().unwrap());
    }

    #[test]
    fn the_edit_options_button_of_a_database_row_opens_the_dialog_for_its_file() {
        let mut s = State::blank();
        let path = written("table", r#"{"type":"odbc","dsn":"","username":"","password":"","timeout_seconds":1,"connection_string":""}"#);
        s.open_library_tables(kelvin_engine::library::LibraryKind::Symbol);
        s.library_tables_add();
        let row = s.library_tables.as_ref().unwrap().selected.unwrap();
        crate::library_tables::edit_of(&mut s, row, crate::library_tables::URI).clone_from(&rune::TextEdit::new(path.to_string_lossy()));
        crate::library_tables::edit_of(&mut s, row, crate::library_tables::FORMAT).clone_from(&rune::TextEdit::new("Database"));
        s.library_tables_edit_options();
        assert!(s.database_settings.is_some() && s.library_tables.as_ref().is_some_and(|tables| tables.options.is_none()));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    #[ignore = "interactive: needs an ODBC driver and a database that answers"]
    fn interactive_the_qa_database_connects_and_lists_its_libraries() {
        let mut s = State::blank();
        s.open_database_settings(&fixture_directory().join("qa_dblib.kicad_dbl"));
        let d = s.database_settings.as_ref().unwrap();
        assert_eq!(d.connection_status, "Connected to database successfully");
        assert_eq!(d.libraries_status, "Loaded 2 libraries");
    }
}
