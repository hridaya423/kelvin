// Port of KiCad 10.0.8 pcbnew/python/scripting/pcb_scripting_tool.cpp (SCRIPTING_TOOL::ShowPluginFolder) and scripting/python_scripting.cpp (SCRIPTING::PyPluginsPath, USER): Open Plugin Directory opens the user plugin directory in the file manager.

use std::path::{Path, PathBuf};

use kelvin_engine::project::platform::user_document_path;

use super::State;

pub fn plugin_directory() -> Option<PathBuf> {
    Some(user_document_path()?.join("scripting").join("plugins"))
}

pub fn show_plugin_folder(directory: &Path, launch: impl Fn(&Path) -> bool) -> Option<String> {
    if !directory.is_dir() && std::fs::create_dir_all(directory).is_err() {
        return Some(format!("Unable to create plugin directory '{}'.", directory.display()));
    }
    (!launch(directory)).then(|| format!("Unable to open plugin directory '{}'.", directory.display()))
}

impl State {
    pub fn open_plugin_directory(&mut self) {
        let Some(directory) = plugin_directory() else { return };
        let launch = |path: &Path| rune::is_headless() || cfg!(test) || crate::project_manager::files::open_in_system(path.as_os_str());
        if let Some(message) = show_plugin_folder(&directory, launch) {
            self.toast("Plugin Directory", message, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("kelvin-plugin-directory-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn an_existing_directory_is_launched_without_a_message() {
        let folder = scratch("existing");
        std::fs::create_dir_all(&folder).unwrap();
        let launched = RefCell::new(Vec::new());
        let message = show_plugin_folder(&folder, |path| {
            launched.borrow_mut().push(path.to_path_buf());
            true
        });
        assert_eq!(message, None);
        assert_eq!(launched.into_inner(), vec![folder.clone()]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_missing_directory_is_created_and_then_launched() {
        let folder = scratch("missing").join("scripting").join("plugins");
        assert_eq!(show_plugin_folder(&folder, |_| true), None);
        assert!(folder.is_dir());
        std::fs::remove_dir_all(folder.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn a_failed_launch_gives_the_message_of_kicad() {
        let folder = scratch("refused");
        std::fs::create_dir_all(&folder).unwrap();
        let message = show_plugin_folder(&folder, |_| false);
        assert_eq!(message, Some(format!("Unable to open plugin directory '{}'.", folder.display())));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    #[ignore = "opens the file manager on the desktop of the user; run it from run-interactive-tests.cmd"]
    fn the_file_manager_opens_the_plugin_directory() {
        let directory = plugin_directory().expect("the documents folder is known");
        let message = show_plugin_folder(&directory, |path| crate::project_manager::files::open_in_system(path.as_os_str()));
        assert_eq!(message, None);
    }

    #[test]
    fn the_directory_is_scripting_plugins_below_the_user_documents() {
        let directory = plugin_directory().expect("the documents folder is known");
        assert!(directory.ends_with(Path::new("scripting").join("plugins")));
    }
}
