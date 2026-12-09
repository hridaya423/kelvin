// Port of KiCad 10.0.8 eeschema/tools/symbol_editor_control.cpp (OpenDirectory, OpenWithTextEditor) and pcbnew/tools/footprint_editor_control.cpp (OpenDirectory, OpenWithTextEditor).

use std::path::{Path, PathBuf};

use super::State;
use crate::project_manager::{files, tree_ops};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Open {
    Directory,
    TextEditor,
}

#[derive(Debug, PartialEq)]
pub enum Explorer {
    Directory(PathBuf),
    Command(String),
    Malformed,
}

pub fn explorer(setting: &str, file: &Path) -> Option<Explorer> {
    if setting.is_empty() {
        return file.parent().filter(|directory| directory.is_dir()).map(|directory| Explorer::Directory(directory.to_path_buf()));
    }
    if !setting.ends_with("%F") {
        return Some(Explorer::Malformed);
    }
    let quoted = format!("\"{}\"", file.display().to_string().replace('"', "_"));
    Some(Explorer::Command(setting.replace("%F", &quoted)))
}

fn spawn(command: &str) -> std::io::Result<()> {
    if rune::is_headless() {
        return Ok(());
    }
    start(command)
}

fn start(command: &str) -> std::io::Result<()> {
    match kelvin_engine::command_line::command(command) {
        Some(mut command) => command.spawn().map(|_| ()),
        None => Ok(()),
    }
}

pub fn run(s: &mut State, open: Open, file: &Path) {
    match open {
        Open::TextEditor => tree_ops::edit_in_text_editor(s, &[file.to_path_buf()]),
        Open::Directory => match explorer(&s.ui.common.system_file_explorer, file) {
            Some(Explorer::Directory(directory)) => files::launch(&directory),
            Some(Explorer::Command(command)) => {
                if let Err(error) = spawn(&command) {
                    s.toast("File explorer", format!("Could not start the program: {error}"), false);
                }
            }
            Some(Explorer::Malformed) => s.toast("File explorer", "Missing/malformed file explorer argument '%F' in common settings.", false),
            None => {}
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_explorer_setting_gets_the_quoted_file_or_falls_back_to_the_directory() {
        let folder = std::env::temp_dir().join(format!("kelvin-explorer-setting-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("lib.kicad_sym");
        assert_eq!(explorer("explorer.exe /n,/select,%F", &file), Some(Explorer::Command(format!("explorer.exe /n,/select,\"{}\"", file.display()))));
        assert_eq!(explorer("files --open", &file), Some(Explorer::Malformed));
        assert_eq!(explorer("", &folder.join("no-such-folder").join("lib.kicad_sym")), None, "a directory that does not exist is not launched");
        assert_eq!(explorer("", &file), Some(Explorer::Directory(folder.clone())));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[cfg(windows)]
    fn wait_for(marker: &Path) -> Option<String> {
        for _ in 0..100 {
            if let Ok(text) = std::fs::read_to_string(marker)
                && !text.trim().is_empty()
            {
                return Some(text);
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        None
    }

    #[cfg(windows)]
    #[test]
    fn the_file_explorer_command_is_started_as_a_process_with_the_quoted_library_file() {
        let folder = std::env::temp_dir().join(format!("kelvin-explorer-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let marker = folder.join("marker.txt");
        let file = folder.join("lib with space.kicad_sym");
        std::fs::write(&file, "").unwrap();
        let setting = format!("cmd.exe /c echo started> \"{}\" & rem %F", marker.display());
        let Some(Explorer::Command(command)) = explorer(&setting, &file) else { panic!("the setting makes a command") };
        assert!(command.ends_with(&format!("\"{}\"", file.display())), "the file is quoted at the end: {command}");
        start(&command).unwrap();
        let written = wait_for(&marker);
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(written.map(|text| text.trim().to_owned()), Some("started".to_owned()), "the process ran and wrote its marker");
    }

    #[cfg(windows)]
    #[test]
    fn the_text_editor_is_started_as_a_process_that_gets_the_library_file_as_its_argument() {
        let folder = std::env::temp_dir().join(format!("kelvin-editor-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let marker = folder.join("marker.txt");
        let editor = folder.join("editor.cmd");
        std::fs::write(&editor, format!("@echo %~1> \"{}\"
", marker.display())).unwrap();
        let file = folder.join("lib.kicad_sym");
        std::fs::write(&file, "").unwrap();
        tree_ops::start_editor(&editor.display().to_string(), std::slice::from_ref(&file)).unwrap();
        let written = wait_for(&marker);
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(written.map(|text| PathBuf::from(text.trim())), Some(file), "the editor got the file");
    }
}
