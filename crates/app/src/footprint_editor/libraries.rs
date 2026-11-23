// Port of KiCad 10.0.8 pcbnew/footprint_libraries_utils.cpp (PCB_BASE_EDIT_FRAME::AddLibrary and createNewLibrary: the file dialog, then the row in the project's footprint library table) and pcbnew/tools/pcb_control.cpp (PCB_CONTROL::DdAddLibrary: a dropped .pretty folder is added without a question).

use std::path::Path;

use kelvin_engine::core::Call;
use kelvin_engine::library::LibraryKind;
use rune::{FileDialogOptions, FileDialogResult, Tx};
use serde_json::json;

use super::super::{State, confirm};

const PRETTY: &str = "pretty";

impl State {
    pub fn choose_footprint_library(&mut self, create: bool, tx: &mut Tx) {
        let directory = self.engine.as_ref().map(|engine| engine.design().dir.clone());
        let title = if create { "New Footprint Library" } else { "Add Footprint Library" };
        let options = FileDialogOptions { title: title.into(), directory, ..Default::default() };
        let answer = move |s: &mut State, result: FileDialogResult, _: &mut Tx| match result {
            Ok(Some(path)) => s.footprint_library_chosen(create, &path),
            Ok(None) => {}
            Err(error) => s.toast("No file dialog", error.to_string(), false),
        };
        if create {
            tx.save_file(options, answer);
        } else {
            tx.open_folder(options, answer);
        }
    }

    pub fn footprint_library_chosen(&mut self, create: bool, path: &Path) {
        let global = self.engine.as_ref().is_some_and(|engine| engine.design().library_manager.global_table_file(LibraryKind::Footprint).is_some());
        if !global {
            self.footprint_library_apply(create, path, "project");
            return;
        }
        let path = path.to_path_buf();
        let title = if create { "New Footprint Library" } else { "Add Footprint Library" };
        confirm::select_single_option(self, title, "Which library table gets the library?", &["Project table", "Global table"], move |s, choice| {
            if let Some(choice) = choice {
                s.footprint_library_apply(create, &path, if choice == 0 { "project" } else { "global" });
            }
        });
    }

    pub fn footprint_library_apply(&mut self, create: bool, path: &Path, table: &str) {
        let command = if create { "footprint_library.create" } else { "footprint_library.add" };
        let title = if create { "New Footprint Library" } else { "Add Footprint Library" };
        match self.engine_apply(Call { command: command.into(), args: json!({ "path": path.to_string_lossy(), "table": table }) }) {
            Ok(_) => {
                let name = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default().to_owned();
                self.toast(title, format!("The library {name} is in the {table} library table."), true);
                self.footprint_rows();
            }
            Err(error) => self.toast(title, error, false),
        }
    }

    pub fn footprint_library_target(&self) -> Option<String> {
        let (nickname, _) = self.footprint_editor.open.as_deref()?.split_once(':')?;
        Some(nickname.to_owned())
    }

    pub fn footprint_pin_library(&mut self, pinned: bool) {
        let Some(nickname) = self.footprint_library_target() else { return };
        self.set_library_pinned(LibraryKind::Footprint, &nickname, pinned);
    }

    pub fn dropped_footprint_library(&mut self, folder: &Path) -> bool {
        if !folder.is_dir() || folder.extension().and_then(|extension| extension.to_str()) != Some(PRETTY) {
            return false;
        }
        self.footprint_library_apply(false, folder, "project");
        true
    }
}
