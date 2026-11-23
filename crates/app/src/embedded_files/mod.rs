// Port of KiCad 10.0.8 common/tool/embed_tool.cpp (EMBED_TOOL: AddFile, RemoveFile, GetFileList) and the extract action of common/tool/actions.cpp: the dialog that lists the embedded files of the board or the schematic and adds, removes and extracts them.

pub mod scenes;
mod view;

use std::path::Path;

use kelvin_engine::core::Call;
use rune_kit::Kit;
use serde_json::json;

pub use view::view;

use crate::shell::{State, View};
use crate::theme::kit;

pub const TITLE: &str = "Embedded Files";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Board,
    Schematic,
}

pub struct EmbeddedFilesDialog {
    pub target: Target,
    pub selected: Option<String>,
    pub status: Option<(String, bool)>,
    pub kit: Kit,
}

fn dialog(s: &mut State) -> &mut EmbeddedFilesDialog {
    s.embedded_files.as_mut().expect("the embedded files dialog is open")
}

impl Target {
    fn command(self, verb: &str) -> String {
        format!("{}.{verb}_embedded_file", if self == Target::Board { "board" } else { "sch" })
    }
}

fn type_label(name: &str) -> &'static str {
    match name {
        "Datasheet" => "Datasheet",
        "Font" => "Font",
        "Model" => "3D model",
        "Worksheet" => "Drawing sheet",
        _ => "Other",
    }
}

impl State {
    pub fn open_embedded_files(&mut self) {
        let target = match (self.ui.view, self.engine.as_ref().map(|engine| (engine.design().board.is_some(), engine.design().schematic.is_some()))) {
            (View::Board, Some((true, _))) => Target::Board,
            (View::Schematic, Some((_, true))) => Target::Schematic,
            _ => {
                self.toast(TITLE, "Open a board or a schematic first.", false);
                return;
            }
        };
        self.embedded_files = Some(Box::new(EmbeddedFilesDialog { target, selected: None, status: None, kit: kit(&self.theme.c) }));
        self.ui.palette_open = false;
    }

    pub fn close_embedded_files(&mut self) {
        self.embedded_files = None;
    }

    pub fn embedded_file_list(&self) -> Vec<(String, &'static str)> {
        let (Some(dialog), Some(engine)) = (self.embedded_files.as_ref(), self.engine.as_ref()) else { return Vec::new() };
        match dialog.target {
            Target::Board => engine.design().board.as_ref().map(|_| engine.design().pcb().embedded_files.values().map(|file| (file.name.clone(), type_label(&format!("{:?}", file.file_type)))).collect()),
            Target::Schematic => engine.design().schematic.as_ref().map(|schematic| schematic.embedded_files.0.values().map(|file| (file.name.clone(), type_label(&format!("{:?}", file.kind)))).collect()),
        }
        .unwrap_or_default()
    }

    pub fn embedded_files_select(&mut self, name: &str) {
        dialog(self).selected = Some(name.to_owned());
    }

    pub fn embedded_files_add(&mut self, path: &Path) {
        let command = dialog(self).target.command("add");
        self.engine_call(Call { command, args: json!({ "file": path.to_string_lossy() }) });
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned());
        dialog(self).selected = name;
    }

    pub fn embedded_files_remove(&mut self) {
        let Some(name) = dialog(self).selected.take() else { return };
        let command = dialog(self).target.command("remove");
        self.engine_call(Call { command, args: json!({ "name": name }) });
    }

    pub fn embedded_files_extract(&mut self, path: &Path) {
        let Some(name) = dialog(self).selected.clone() else { return };
        let target = dialog(self).target;
        let Some(engine) = self.engine.as_ref() else { return };
        let result = match target {
            Target::Board => engine.extract_board_embedded_file(&name, path),
            Target::Schematic => engine.extract_schematic_embedded_file(&name, path),
        };
        dialog(self).status = Some(match result {
            Ok(()) => (format!("Extracted '{name}' to '{}'", path.display()), false),
            Err(error) => (error, true),
        });
    }
}
