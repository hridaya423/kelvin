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
fn the_browse_choice_of_an_interpreter_fills_the_field_and_the_setting() {
    let mut s = opened();
    let path = row_of("api.interpreter_path");
    s.preferences_set_interpreter("C:/tools/python3.exe".to_owned());
    assert_eq!(interpreter(&s), "C:/tools/python3.exe");
    assert_eq!(s.preferences.as_ref().unwrap().edits[page()][path].text, "C:/tools/python3.exe", "the field shows the chosen file");
    assert!(PAGES[page()].rows.iter().any(|row| matches!(row, Row::Button("Browse…", Maintenance::BrowsePython))));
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

#[cfg(windows)]
#[test]
fn ok_with_a_new_interpreter_makes_the_stale_environment_of_a_python_plugin_again() {
    let schema = std::path::PathBuf::from(crate::test_ref::corpus("kicad/api/schemas/api.v1.schema.json"));
    let folder = std::env::temp_dir().join(format!("kelvin-python-stale-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let plugin = folder.join("plugins").join("good");
    std::fs::create_dir_all(&plugin).unwrap();
    std::fs::write(
        plugin.join("plugin.json"),
        r#"{ "identifier": "org.example.python", "name": "Test", "description": "A plugin", "runtime": { "type": "python" }, "actions": [{ "identifier": "run", "name": "Run", "description": "Runs", "entrypoint": "main.py", "scopes": ["pcb"] }] }"#,
    )
    .unwrap();
    std::fs::write(plugin.join("main.py"), "print('hello')
").unwrap();
    std::fs::write(plugin.join("requirements.txt"), "requests
").unwrap();
    let environment = folder.join("environments").join("org.example.python");
    let mut manager = kelvin_api::plugin::PluginManager::new(&schema, std::path::Path::new("C:/old-python/python.exe"), &folder.join("environments")).expect("the schema loads");
    manager.set_offline(false);
    assert!(manager.reload_plugins(&[folder.join("plugins")]).is_empty());
    std::fs::create_dir_all(&environment).unwrap();
    std::fs::write(environment.join("pyvenv.cfg"), "home = C:/old-python
version = 3.11.4
").unwrap();

    let fake = folder.join("python3.bat");
    std::fs::write(&fake, "@echo Python 3.11.4
").unwrap();
    let name = fake.to_string_lossy().into_owned();
    let mut s = opened();
    s.plugins.set_manager(manager);
    let path = row_of("api.interpreter_path");
    s.preferences.as_mut().unwrap().edits[page()][path] = TextEdit::new(&name);
    s.preferences_edited(page(), path);
    s.preferences_ok();
    assert_eq!(s.ui.common.api_interpreter_path, name, "the valid interpreter is saved");
    let gone = !environment.join("pyvenv.cfg").is_file();
    let _ = std::fs::remove_dir_all(&folder);
    assert!(gone, "the plugin manager made the stale environment again: the old one was removed");
}

#[test]
fn the_api_server_starts_with_the_box_names_its_socket_on_the_page_and_answers_a_client_through_the_session() {
    let _one_server = crate::shell::ONE_API_SERVER_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    use kelvin_api::nng::RequestClient;
    let mut s = State::blank();
    s.waker = Some(std::sync::Arc::new(|| {}));
    s.ui.common.api_enable_server = true;
    s.sync_api_server();
    let socket = s.api_socket().expect("the server runs after the box is on");
    s.open_preferences();
    s.preferences_page(page());
    let enable = row_of("api.enable_server");
    if !s.preferences.as_ref().unwrap().flag(&PAGES[page()].rows[enable], File::Common) {
        s.preferences_toggle(page(), enable);
    }
    assert_eq!(s.preferences.as_ref().unwrap().api_status(), format!("Listening at {socket}"));
    s.preferences_toggle(page(), enable);
    assert_eq!(s.preferences.as_ref().unwrap().api_status(), "", "the line is empty while the box is off");
    s.preferences_toggle(page(), enable);

    let path = std::path::PathBuf::from(socket.strip_prefix("ipc://").expect("an ipc url"));
    let client = std::thread::spawn(move || RequestClient::dial(&path).expect("the client connects").request(b"not a request").expect("the server answers"));
    while !client.is_finished() {
        s.take_api();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let reply = client.join().expect("the client ends");
    assert!(String::from_utf8_lossy(&reply).contains("request could not be parsed"), "the API server of the session answered");

    s.ui.common.api_enable_server = false;
    s.sync_api_server();
    assert!(s.api_socket().is_none(), "with the box off the page names no socket");
    let path = std::path::PathBuf::from(socket.strip_prefix("ipc://").expect("an ipc url"));
    let closed = (0..400).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(5));
        RequestClient::dial(&path).is_err()
    });
    assert!(closed, "with the box off the socket is closed, not only silent");
    s.ui.common.api_enable_server = true;
    s.sync_api_server();
    assert!(s.api_socket().is_some(), "the next switch on binds a socket again");
}

#[cfg(windows)]
#[test]
fn the_status_line_checks_the_interpreter_off_the_interface_thread_and_shows_the_answer_when_it_arrives() {
    let folder = std::env::temp_dir().join(format!("kelvin-python-async-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let fake = folder.join("python3.bat");
    std::fs::write(&fake, "@echo Python 3.11.4
").unwrap();
    let mut s = opened();
    let enable = row_of("api.enable_server");
    if !s.preferences.as_ref().unwrap().flag(&PAGES[page()].rows[enable], File::Common) {
        s.preferences_toggle(page(), enable);
    }
    s.preferences_set_interpreter(fake.to_string_lossy().into_owned());
    assert_eq!(s.preferences.as_ref().unwrap().python_status(), "Checking the Python interpreter…", "the first view does not wait for Python");
    let started = std::time::Instant::now();
    while !s.take_python_check() {
        assert!(started.elapsed().as_secs() < 30, "the check ends");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(s.preferences.as_ref().unwrap().python_status(), "Found Python 3.11.4");
    let _ = std::fs::remove_dir_all(&folder);
}
