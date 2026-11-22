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

fn spawn(command: &str) {
    if rune::is_headless() {
        return;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let (program, rest) = command.split_once(' ').unwrap_or((command, ""));
        let _ = std::process::Command::new(program).raw_arg(rest).spawn();
    }
    #[cfg(not(windows))]
    let _ = std::process::Command::new("sh").arg("-c").arg(command).spawn();
}

pub fn run(s: &mut State, open: Open, file: &Path) {
    match open {
        Open::TextEditor => tree_ops::edit_in_text_editor(s, &[file.to_path_buf()]),
        Open::Directory => match explorer(&s.ui.common.system_file_explorer, file) {
            Some(Explorer::Directory(directory)) => files::launch(&directory),
            Some(Explorer::Command(command)) => spawn(&command),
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
        let file = Path::new("D:/kelvin/shell/lib.kicad_sym");
        assert_eq!(explorer("explorer.exe /n,/select,%F", file), Some(Explorer::Command("explorer.exe /n,/select,\"D:/kelvin/shell/lib.kicad_sym\"".to_owned())));
        assert_eq!(explorer("files --open", file), Some(Explorer::Malformed));
        assert_eq!(explorer("", Path::new("D:/kelvin/no-such-folder/lib.kicad_sym")), None, "a directory that does not exist is not launched");
        assert_eq!(explorer("", Path::new("D:/kelvin/shell/lib.kicad_sym")), Some(Explorer::Directory(PathBuf::from("D:/kelvin/shell"))));
    }
}
