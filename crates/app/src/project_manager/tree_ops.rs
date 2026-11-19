// Port of KiCad 10.0.8 kicad/project_tree_pane.cpp (onCreateNewDirectory, onRenameFile, onDeleteFile, onOpenSelectedFileWithTextEditor) and kicad/project_tree_item.cpp (CanDelete, CanRename, Rename, Delete).

use std::path::{Path, PathBuf};
use std::process::Command;

use kelvin_engine::project::tree::{FileKind, kind_extension};
use kelvin_engine::project::user_settings_dir;
use kelvin_engine::settings::common_settings::new_common_settings;

use super::{NameKind, Prompt};
use crate::shell::State;

/// `PROJECT_TREE_ITEM::CanDelete`; `CanRename` is the same test.
pub fn can_change(kind: FileKind) -> bool {
    !matches!(
        kind,
        FileKind::Directory
            | FileKind::LegacyProject
            | FileKind::JsonProject
            | FileKind::LegacySchematic
            | FileKind::SexprSchematic
            | FileKind::LegacyPcb
            | FileKind::SexprPcb
            | FileKind::DrawingSheet
            | FileKind::FootprintFile
            | FileKind::SchematicLibfile
            | FileKind::SexprSymbolLibFile
            | FileKind::DesignRules
    )
}

pub fn ask_new_directory(s: &mut State, directory: &Path) {
    ask(s, NameKind::NewDirectory, directory, "");
}

pub fn ask_rename(s: &mut State, path: &Path) {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    ask(s, NameKind::Rename, path, &name);
}

fn ask(s: &mut State, kind: NameKind, path: &Path, first: &str) {
    s.manager.entry = rune::TextEdit::new(first);
    s.manager.entry_error = None;
    s.manager.entry_extension_asked = false;
    s.manager.prompt = Some(Prompt::Name { kind, path: path.to_path_buf() });
}

/// The words above the input, as KiCad's text entry dialog shows them.
pub fn name_words(kind: NameKind, path: &Path) -> (&'static str, String) {
    match kind {
        NameKind::NewDirectory => ("Create New Directory", "Directory name:".to_owned()),
        NameKind::Rename => ("Change filename", format!("Change filename: '{}'", path.display())),
    }
}

/// OK of the name question. An empty name ends the question, as KiCad's does. A failure keeps the question open with the
/// cause under the input.
pub fn commit_name(s: &mut State) {
    let Some(Prompt::Name { kind, path }) = s.manager.prompt.clone() else { return };
    let name = s.manager.entry.text.trim().to_owned();
    if name.is_empty() {
        s.manager.prompt = None;
        return;
    }
    let result = match kind {
        NameKind::NewDirectory => std::fs::create_dir(path.join(&name)).map_err(|error| format!("Cannot create the directory '{name}': {error}.")),
        NameKind::Rename => rename(s, &path, &name),
    };
    match result {
        Ok(()) => {
            s.manager.prompt = None;
            if let Some(files) = s.manager.files.as_mut() {
                files.refresh();
            }
        }
        Err(error) => s.manager.entry_error = Some(error),
    }
}

/// `PROJECT_TREE_ITEM::Rename`: the new name goes in the file's folder; a name without the extension of the file's kind is
/// asked once, as KiCad asks "Changing file extension will change file type".
fn rename(s: &mut State, path: &Path, name: &str) -> Result<(), String> {
    let new = path.parent().map_or_else(|| PathBuf::from(name), |dir| dir.join(name));
    if new == path {
        return Ok(());
    }
    let kind = s.manager.files.as_ref().and_then(|files| files.rows.iter().find(|row| row.item.path == path)).map(|row| row.item.kind);
    let extension = kind.and_then(kind_extension).unwrap_or_default().to_lowercase();
    if !extension.is_empty() && !new.to_string_lossy().to_lowercase().ends_with(&format!(".{extension}")) && !s.manager.entry_extension_asked {
        s.manager.entry_extension_asked = true;
        return Err("Changing file extension will change file type. Press Enter again to continue.".to_owned());
    }
    std::fs::rename(path, &new).map_err(|error| format!("Unable to rename file: {error}."))
}

/// `PROJECT_TREE_ITEM::Delete`: to the recycle bin or trash.
pub fn delete(s: &mut State, path: &Path) {
    match move_to_trash(path) {
        Ok(()) => {
            if let Some(files) = s.manager.files.as_mut() {
                files.refresh();
            }
        }
        Err(cause) => {
            let place = if cfg!(target_os = "windows") { "recycle bin" } else { "trash" };
            s.manager.prompt = Some(Prompt::Failed { title: "Error".to_owned(), message: format!("Can not move '{}' to {place}.\n{cause}", path.display()) });
        }
    }
}

/// `KIPLATFORM::ENV::MoveToTrash`, through the system's own trash command.
fn move_to_trash(path: &Path) -> Result<(), String> {
    if rune::is_headless() {
        return Err("A headless run does not move files to the trash.".to_owned());
    }
    let mut command = if cfg!(target_os = "windows") {
        let mut command = Command::new("powershell");
        command.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile($env:KELVIN_TRASH, 'OnlyErrorDialogs', 'SendToRecycleBin')",
        ]);
        command.env("KELVIN_TRASH", path);
        command
    } else if cfg!(target_os = "macos") {
        let mut command = Command::new("osascript");
        command.args(["-e", "on run argv", "-e", "tell application \"Finder\" to delete POSIX file (item 1 of argv)", "-e", "end run"]).arg(path);
        command
    } else {
        let mut command = Command::new("gio");
        command.arg("trash").arg(path);
        command
    };
    let output = command.output().map_err(|error| error.to_string())?;
    if output.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&output.stderr).trim().to_owned()) }
}

/// `PGM_BASE::GetTextEditor`: the setting, else `EDITOR`. KiCad then asks for a program; Kelvin hands the file to the
/// system's application for it.
fn text_editor() -> Option<String> {
    let mut common = new_common_settings();
    let _ = common.load_from_file(user_settings_dir().as_deref());
    Some(common.values.system_text_editor).filter(|editor| !editor.is_empty()).or_else(|| std::env::var("EDITOR").ok().filter(|editor| !editor.is_empty()))
}

pub fn edit_in_text_editor(path: &Path) {
    let Some(editor) = text_editor() else { return super::files::launch(path) };
    if rune::is_headless() {
        return;
    }
    let (program, first) = match editor.split_once(' ') {
        Some((program, rest)) if !Path::new(&editor).exists() => (program.to_owned(), Some(rest.to_owned())),
        _ => (editor, None),
    };
    let _ = Command::new(program).args(first).arg(path).spawn();
}
