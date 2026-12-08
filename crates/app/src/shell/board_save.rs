// Port of KiCad 10.0.8 pcbnew/files.cpp (PCB_EDIT_FRAME::SaveBoard with aSaveAs and aSaveCopy, AskSaveBoardFileName) and eeschema/files-io.cpp (SCH_EDIT_FRAME::SaveProject with aSaveAs): Save As... and Save a Copy... ask for the board file name, write the board and, in a project, the project files that go with it; the schematic editor writes a copy of the sheets and the project.

use std::path::{Path, PathBuf};

use rune::{FileDialogOptions, Tx};

use super::{State, View};

impl State {
    pub(super) fn request_save_board(&mut self, copy: bool) {
        let ready = self.engine.as_ref().is_some_and(|engine| match self.ui.view {
            View::Board => engine.design().board.is_some(),
            View::Schematic => engine.design().schematic.is_some(),
            _ => false,
        });
        if ready {
            self.save_board_requested = Some(copy);
        } else {
            self.toast("Save", "Open a board or a schematic first.", false);
        }
    }

    pub fn take_save_board(&mut self, tx: &mut Tx) -> bool {
        let Some(copy) = self.save_board_requested.take() else { return false };
        let schematic = self.ui.view == View::Schematic;
        let Some(file) = self.engine.as_ref().and_then(|engine| match &engine.design().schematic {
            Some(sheets) if schematic => Some(sheets.screens[sheets.top_levels[0].screen].file.clone()),
            _ => engine.design().board.as_ref().map(|(path, _)| path.clone()),
        }) else {
            return false;
        };
        let (title, kind, extension) = if schematic { ("Save Schematic File As", "KiCad schematic files", "kicad_sch") } else { ("Save Board File As", "KiCad board files", "kicad_pcb") };
        let options = FileDialogOptions {
            title: title.into(),
            directory: file.parent().map(Path::to_path_buf),
            file_name: file.file_name().map(|name| name.to_string_lossy().into_owned()),
            ..FileDialogOptions::default()
        }
        .filter(kind, &[extension]);
        tx.save_file(options, move |s: &mut State, result: rune::FileDialogResult, _: &mut Tx| {
            if let Ok(Some(path)) = result {
                if schematic {
                    s.save_schematic_to(&path);
                } else {
                    s.save_board_to(&path, copy);
                }
            }
        });
        true
    }

    pub fn save_schematic_to(&mut self, path: &Path) {
        let Some(engine) = self.engine.as_ref() else { return };
        match engine.save_schematic_copy(path) {
            Ok((written, kept)) => {
                self.toast("Saved a copy", written.first().map(|file| file.display().to_string()).unwrap_or_default(), false);
                self.warn_of_kept_sheets(&kept);
            }
            Err(error) => self.toast("Not saved", super::words::save_failure(&error.to_string(), false), false),
        }
    }

    pub fn save_board_to(&mut self, path: &Path, copy: bool) {
        let Some(engine) = self.engine.as_ref() else { return };
        let written = match engine.save_board_copy(path, engine.project.is_some()) {
            Ok(written) => written,
            Err(error) => return self.toast("Not saved", super::words::save_failure(&error.to_string(), false), false),
        };
        let Some(board) = written.first() else { return };
        if copy {
            return self.toast("Saved a copy", board.display().to_string(), false);
        }
        let board = board.clone();
        let project: Option<PathBuf> = written.iter().find(|file| file.extension().is_some_and(|extension| extension == "kicad_pro")).cloned();
        self.keep_view = Some(View::Board);
        match project {
            Some(project) => crate::project_manager::open_in_place(self, project, false),
            None => self.switch_project(Some(board.clone())),
        }
        self.toast("Saved", board.display().to_string(), false);
    }
}
