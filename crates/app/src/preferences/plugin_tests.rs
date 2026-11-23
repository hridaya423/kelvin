use rune::TextEdit;
use serde_json::Value;

use super::pages::{File, Maintenance, PAGES, Row};
use super::plugin_status::status;
use crate::shell::State;

fn page() -> usize {
    PAGES.iter().position(|page| page.title == "KiCad API").expect("the Plugins group has the KiCad API page")
}

fn opened() -> State {
    let mut s = State::blank();
    s.open_preferences();
    s.preferences_page(page());
    s
}

fn row_of(path: &str) -> usize {
    PAGES[page()].rows.iter().position(|row| matches!(row, Row::Text(_, p) | Row::Check(_, p) if *p == path)).expect("the page has the row")
}

fn interpreter(s: &State) -> String {
    s.preferences.as_ref().unwrap().json(File::Common, "api.interpreter_path").and_then(Value::as_str).unwrap_or_default().to_owned()
}

#[test]
fn the_status_line_says_why_external_plugins_are_not_available_and_which_python_it_found() {
    assert_eq!(status(false, "C:/missing/python.exe"), "KiCad API is not enabled; external Python plugins will not be available");
    assert_eq!(status(true, "C:/missing/python.exe"), "No valid Python interpreter chosen; external Python plugins will not be available");
    #[cfg(windows)]
    {
        let folder = std::env::temp_dir().join(format!("kelvin-python-status-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let fake = |name: &str, answer: &str| {
            let path = folder.join(name);
            std::fs::write(&path, format!("@echo {answer}\r\n")).unwrap();
            path.to_string_lossy().into_owned()
        };
        assert_eq!(status(true, &fake("python3.bat", "Python 3.11.4")), "Found Python 3.11.4");
        assert_eq!(status(true, &fake("python2.bat", "Python 2.7.18")), "Not a valid Python 3 interpreter");
        let _ = std::fs::remove_dir_all(&folder);
    }
}

#[test]
fn the_page_follows_the_box_and_the_path_and_detect_automatically_fills_the_path_with_the_interpreter_that_it_finds() {
    let mut s = opened();
    let enable = row_of("api.enable_server");
    let was_on = s.preferences.as_ref().unwrap().flag(&PAGES[page()].rows[enable], File::Common);
    if was_on {
        s.preferences_toggle(page(), enable);
    }
    assert!(s.preferences.as_ref().unwrap().python_status().starts_with("KiCad API is not enabled"));
    s.preferences_toggle(page(), enable);
    let path = row_of("api.interpreter_path");
    s.preferences.as_mut().unwrap().edits[page()][path] = TextEdit::new("C:/missing/python.exe");
    s.preferences_edited(page(), path);
    assert!(s.preferences.as_ref().unwrap().python_status().starts_with("No valid Python interpreter chosen"), "the status follows the typed path");

    let found = kelvin_engine::settings::session_values::find_python_interpreter();
    s.preferences_maintain(Maintenance::DetectPython);
    if found.is_empty() {
        assert_eq!(interpreter(&s), "C:/missing/python.exe", "nothing found: the path stays");
    } else {
        assert_eq!(interpreter(&s), found);
        assert_eq!(s.preferences.as_ref().unwrap().edits[page()][path].text, found, "the field shows the detected path");
    }
}

#[test]
fn ok_saves_the_interpreter_only_when_it_is_valid_or_empty() {
    let typed = |s: &mut State, text: &str| {
        let path = row_of("api.interpreter_path");
        s.preferences.as_mut().unwrap().edits[page()][path] = TextEdit::new(text);
        s.preferences_edited(page(), path);
    };
    let mut s = opened();
    typed(&mut s, "C:/missing/python.exe");
    s.preferences_ok();
    assert_eq!(s.ui.common.api_interpreter_path, "", "an invalid path is not saved: the opening value stays");
    #[cfg(windows)]
    {
        let folder = std::env::temp_dir().join(format!("kelvin-python-ok-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let fake = folder.join("python3.bat");
        std::fs::write(&fake, "@echo Python 3.11.4\r\n").unwrap();
        let name = fake.to_string_lossy().into_owned();
        let mut s = opened();
        typed(&mut s, &name);
        s.preferences_ok();
        assert_eq!(s.ui.common.api_interpreter_path, name, "a valid interpreter is saved");
        let mut s2 = opened();
        s2.ui.common.api_interpreter_path = String::new();
        typed(&mut s2, "");
        s2.preferences_ok();
        assert_eq!(s2.ui.common.api_interpreter_path, "", "an empty path is saved");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
