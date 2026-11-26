// Port of KiCad 10.0.8 pcbnew/python/scripting/pcb_scripting_tool.cpp (SCRIPTING_TOOL::ShowPluginFolder) and scripting/python_scripting.cpp (SCRIPTING::PyPluginsPath, USER): Open Plugin Directory opens the user plugin directory in the file manager.

use std::path::{Path, PathBuf};

use kelvin_engine::project::platform::user_document_path;

use super::State;

pub fn plugin_directory() -> Option<PathBuf> {
    Some(user_document_path()?.join("scripting").join("plugins"))
}

pub fn launch_directory(directory: &Path, launch: impl Fn(&Path) -> bool) -> Option<String> {
    (!launch(directory)).then(|| format!("Unable to open plugin directory '{}'.", directory.display()))
}

pub fn make_and_launch(directory: &Path, launch: impl Fn(&Path) -> bool) -> Option<String> {
    if std::fs::create_dir_all(directory).is_err() {
        return Some(format!("Unable to create plugin directory '{}'.", directory.display()));
    }
    launch_directory(directory, launch)
}

fn system_launch(path: &Path) -> bool {
    rune::is_headless() || cfg!(test) || crate::project_manager::files::open_in_system(path.as_os_str())
}

impl State {
    pub fn open_plugin_directory(&mut self) {
        let Some(directory) = plugin_directory() else { return };
        self.show_plugin_folder(directory, system_launch);
    }

    pub(super) fn show_plugin_folder(&mut self, directory: PathBuf, launch: impl Fn(&Path) -> bool + 'static) {
        if directory.is_dir() {
            if let Some(message) = launch_directory(&directory, launch) {
                self.toast("Plugin Directory", message, false);
            }
            return;
        }
        let question = format!("The plugin directory '{}' does not exist.  Create it?", directory.display());
        super::confirm::is_ok(self, &question, move |s, create| {
            if create && let Some(message) = make_and_launch(&directory, launch) {
                s.toast("Plugin Directory", message, false);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use rune::{Key, KeyEvent, Mods, Tx};

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("kelvin-plugin-directory-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    fn press(s: &mut State, key: Key) {
        super::super::confirm::on_key(s, &KeyEvent { key, mods: Mods::default() }, &mut Tx::default());
    }

    fn launches() -> (Rc<RefCell<Vec<PathBuf>>>, impl Fn(&Path) -> bool + 'static) {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let record = seen.clone();
        (seen, move |path: &Path| {
            record.borrow_mut().push(path.to_path_buf());
            true
        })
    }

    #[test]
    fn an_existing_directory_is_launched_without_a_question() {
        let folder = scratch("existing");
        std::fs::create_dir_all(&folder).unwrap();
        let (seen, launch) = launches();
        let mut s = State::blank();
        s.show_plugin_folder(folder.clone(), launch);
        assert!(!s.confirm.is_open());
        assert_eq!(*seen.borrow(), vec![folder.clone()]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_missing_directory_asks_and_yes_creates_it_and_launches_it() {
        let folder = scratch("yes").join("scripting").join("plugins");
        let (seen, launch) = launches();
        let mut s = State::blank();
        s.show_plugin_folder(folder.clone(), launch);
        assert!(s.confirm.is_open(), "the question is shown");
        assert!(!folder.exists(), "nothing is made before the answer");
        press(&mut s, Key::Enter);
        assert!(!s.confirm.is_open());
        assert!(folder.is_dir());
        assert_eq!(*seen.borrow(), vec![folder.clone()]);
        std::fs::remove_dir_all(folder.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn a_missing_directory_asks_and_no_or_escape_changes_nothing() {
        for key in [Key::Escape] {
            let folder = scratch("no").join("scripting").join("plugins");
            let (seen, launch) = launches();
            let mut s = State::blank();
            s.show_plugin_folder(folder.clone(), launch);
            press(&mut s, key);
            assert!(!s.confirm.is_open());
            assert!(!folder.exists());
            assert!(seen.borrow().is_empty());
        }
    }

    #[test]
    fn a_failed_launch_gives_the_message_of_kicad() {
        let folder = scratch("refused");
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(launch_directory(&folder, |_| false), Some(format!("Unable to open plugin directory '{}'.", folder.display())));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_directory_that_cannot_be_made_gives_the_message_of_kicad() {
        let file = scratch("blocked");
        std::fs::write(&file, "x").unwrap();
        let folder = file.join("plugins");
        assert_eq!(make_and_launch(&folder, |_| true), Some(format!("Unable to create plugin directory '{}'.", folder.display())));
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    #[ignore = "opens the file manager on the desktop of the user; run it from run-interactive-tests.cmd; the test closes the window again"]
    fn the_file_manager_opens_the_plugin_directory() {
        let directory = scratch("shown").join(format!("plugins-{}", std::process::id()));
        assert_eq!(make_and_launch(&directory, |path| crate::project_manager::files::open_in_system(path.as_os_str())), None);
        #[cfg(windows)]
        {
            use crate::shell::send_input::{close_explorer_windows, wait_for_explorer_window};
            let title = directory.file_name().unwrap().to_string_lossy().into_owned();
            let shown = wait_for_explorer_window(&title, 15);
            close_explorer_windows(&title);
            assert!(shown, "a window of the file explorer shows the folder {title}");
        }
    }

    #[test]
    fn the_directory_is_scripting_plugins_below_the_user_documents() {
        let directory = plugin_directory().expect("the documents folder is known");
        assert!(directory.ends_with(Path::new("scripting").join("plugins")));
    }
}
