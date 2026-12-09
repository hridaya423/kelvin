use crate::shell::{State, View};

fn fixture_directory() -> std::path::PathBuf {
    crate::test_ref::reference("kicad/qa/data/dblib")
}

pub fn open(s: &mut State) {
    s.set_view(View::Schematic);
    s.open_database_settings(&fixture_directory().join("qa_dblib.kicad_dbl"));
}

pub fn unreachable(s: &mut State) {
    s.set_view(View::Schematic);
    let dir = std::env::temp_dir().join(format!("kelvin-dbl-scene-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scene database_settings unreachable: create fixture directory");
    let path = dir.join("parts.kicad_dbl");
    std::fs::write(&path, r#"{"meta":{"version":0},"name":"Parts","source":{"type":"odbc","dsn":"kelvin-parts","username":"reader","password":"secret","timeout_seconds":1,"connection_string":""},"libraries":[]}"#).expect("scene database_settings unreachable: write fixture database");
    s.open_database_settings(&path);
}

#[cfg(test)]
mod tests {
    use super::*;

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
