use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;

use serde_json::json;

use crate::pcb::board::Board;
use crate::project::first_save::BackupFailed;
use crate::sch;

use super::{DocId, EMPTY_DRAWING_SHEET_FILE, Engine, SaveError, draft, symbol_edit};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Editor {
    Board,
    Schematic,
}

impl Engine {
    fn save_allowed(&self) -> Result<(), SaveError> {
        match self.drafting.is_some() {
            true => Err(SaveError { path: self.design.dir.clone(), error: io::Error::other(draft::BUSY) }),
            false => Ok(()),
        }
    }

    pub fn save_footprint(&mut self, doc: DocId) -> Result<Vec<PathBuf>, SaveError> {
        self.save_allowed()?;
        let DocId::Footprint(index) = doc else { panic!("{doc:?} is not a library footprint") };
        self.backup_before_first_save()?;
        let path = self.design.library_footprints[index].file();
        let written = self.design.save_library_footprint(index).map_err(|error| SaveError { path, error })?;
        self.modified.remove(&doc);
        Ok(written)
    }

    pub fn save_library(&mut self, doc: DocId) -> Result<Vec<PathBuf>, SaveError> {
        self.save_allowed()?;
        if !self.modified.contains(&doc) {
            return Ok(Vec::new());
        }
        self.backup_before_first_save()?;
        let written = self.write_document(doc)?;
        self.note_disk(&written);
        Ok(written)
    }

    pub(super) fn write_document(&mut self, doc: DocId) -> Result<Vec<PathBuf>, SaveError> {
        let path = self.design.file(doc).to_path_buf();
        if path.as_os_str().is_empty() {
            self.modified.remove(&doc);
            return Ok(Vec::new());
        }
        crate::atomic_file::write_text(&path, &self.design.render(doc)).map_err(|error| SaveError { path: path.clone(), error })?;
        if let DocId::SymbolLib(index) = doc {
            let table = self.design.libraries[index].table_row.clone().unwrap_or_default();
            symbol_edit::write_table_row(&mut self.design, index).map_err(|error| SaveError { path: table, error })?;
        }
        self.modified.remove(&doc);
        Ok(vec![path])
    }

    pub fn save(&mut self) -> Result<Vec<PathBuf>, SaveError> {
        self.save_writing_board(true, Editor::Board).map(|(written, _)| written)
    }

    pub fn save_board_later(&mut self, editor: Editor) -> Result<(Vec<PathBuf>, Option<LaterWrites>), SaveError> {
        self.save_writing_board(false, editor)
    }

    pub fn writes_every_sheet(&self, editor: Editor) -> bool {
        let Some(schematic) = &self.design.schematic else { return false };
        let older = schematic.screens[schematic.top_levels[0].screen].screen.version < sch::SEXPR_SCHEMATIC_FILE_VERSION;
        editor == Editor::Schematic || self.modified.iter().any(|doc| matches!(doc, DocId::Screen(_))) || (older && self.design.board.is_none())
    }

    pub fn kept_sheets(&self) -> &[String] {
        &self.kept_sheets
    }

    fn keep_incomplete_sheets(&mut self, every_sheet: bool) -> BTreeSet<DocId> {
        self.kept_sheets.clear();
        let mut held = BTreeSet::new();
        let Some(schematic) = &self.design.schematic else { return held };
        for (index, loaded) in schematic.screens.iter().enumerate() {
            let doc = DocId::Screen(index);
            let edited = self.modified.contains(&doc);
            if !edited && !every_sheet {
                continue;
            }
            match schematic.kept_from_writing(&loaded.file) {
                Some(why) => {
                    self.kept_sheets.push(why);
                    if edited {
                        held.insert(doc);
                    }
                }
                None => {
                    self.modified.insert(doc);
                }
            }
        }
        held
    }

    pub fn mark_unsaved(&mut self, doc: DocId) {
        self.modified.insert(doc);
        if let Some(marked) = &mut self.drafting {
            marked.insert(doc);
        }
    }

    fn save_writing_board(&mut self, board_now: bool, editor: Editor) -> Result<(Vec<PathBuf>, Option<LaterWrites>), SaveError> {
        self.save_allowed()?;
        let mut later = LaterWrites::default();
        match self.write_modified(board_now, editor, &mut later) {
            Ok(written) => {
                self.note_disk(&written);
                self.forget_disk(later.all_files());
                Ok((written, (!later.is_empty()).then_some(later)))
            }
            Err(error) => {
                later.documents().into_iter().for_each(|doc| self.mark_unsaved(doc));
                later.text_files().into_iter().for_each(|(kind, _)| self.mark_text_unsaved(kind));
                Err(error)
            }
        }
    }

    fn write_modified(&mut self, board_now: bool, editor: Editor, later: &mut LaterWrites) -> Result<Vec<PathBuf>, SaveError> {
        let held = self.keep_incomplete_sheets(self.writes_every_sheet(editor));
        if self.settings_moved && !self.modified.is_empty() {
            self.project_modified = true;
        }
        let board_saved = self.modified.contains(&DocId::Board);
        let sheet_saved = self.modified.iter().any(|doc| matches!(doc, DocId::Screen(_)));
        if !self.modified.is_empty() || self.project_modified || self.drc_rules_modified {
            self.backup_before_first_save()?;
        }
        let mut written = Vec::new();
        while let Some(doc) = self.modified.iter().copied().find(|doc| !held.contains(doc)) {
            if let DocId::Footprint(_) = doc {
                written.extend(self.save_footprint(doc)?);
                continue;
            }
            let path = self.design.file(doc).to_path_buf();
            if !board_now && !path.as_os_str().is_empty() {
                let write = match doc {
                    DocId::Board => self.design.board_snapshot().map(LaterWrite::Board),
                    DocId::Screen(index) => self.design.schematic.as_ref().map(|schematic| LaterWrite::Screen(schematic.screens[index].screen.clone(), schematic.save_context(index))),
                    _ => None,
                };
                if let Some(write) = write {
                    written.push(path.clone());
                    later.writes.push((doc, path, write));
                    self.modified.remove(&doc);
                    continue;
                }
            }
            written.extend(self.write_document(doc)?);
        }
        if board_saved {
            written.extend(self.save_board_project_into(later_if(board_now, &mut *later))?);
        }
        if sheet_saved {
            written.extend(self.save_legacy_schematic_project()?);
        }
        if let (true, Some(path)) = (self.drc_rules_modified, self.design.drc_rules_file()) {
            let written_rules = match &self.design.drc_rules {
                Some(text) => crate::atomic_file::write(&path, text.as_bytes()),
                None if path.exists() => std::fs::remove_file(&path),
                None => Ok(()),
            };
            written_rules.map_err(|error| SaveError { path: path.clone(), error })?;
            self.drc_rules_modified = false;
            written.push(path);
        }
        written.extend(self.save_project_into(later_if(board_now, later))?);
        Ok(written)
    }

    pub fn mark_text_unsaved(&mut self, kind: TextKind) {
        match kind {
            TextKind::Project => self.project_modified = true,
            TextKind::Local => self.local_settings_moved = true,
        }
    }

    pub fn use_empty_drawing_sheet(&mut self) {
        self.design.drawing_sheet = crate::project::drawing_sheet::DrawingSheet::empty_sheet();
        self.empty_drawing_sheet_pending = true;
        self.project_modified = true;
    }

    pub fn start_first_save_backup(&mut self, done: impl FnOnce() + Send + 'static) {
        if let Some(project) = self.project.as_ref().map(|project| project.path.clone()) {
            self.first_save.start(project, done);
        }
    }

    pub fn first_save_backup_running(&self) -> bool {
        self.first_save.running()
    }

    pub fn wait_for_first_save_backup(&mut self) {
        self.first_save.wait();
    }

    pub fn backup_before_first_save(&mut self) -> Result<(), SaveError> {
        let Some(project) = self.project.as_ref().map(|project| project.path.clone()) else { return Ok(()) };
        self.first_save.complete(&project).map_err(|failed: BackupFailed| SaveError {
            path: project,
            error: io::Error::other(format!("Kelvin could not write its backup into {} ({}). Save again to save without a backup, or turn off automatic backup in Preferences", failed.folder.display(), failed.cause)),
        })
    }

    pub fn save_project(&mut self) -> Result<Option<PathBuf>, SaveError> {
        let written = self.save_project_into(None)?;
        self.note_disk(&written);
        Ok(written.into_iter().next())
    }

    fn save_project_into(&mut self, mut later: Option<&mut LaterWrites>) -> Result<Vec<PathBuf>, SaveError> {
        self.save_allowed()?;
        if self.project_modified || self.empty_drawing_sheet_pending {
            self.backup_before_first_save()?;
        }
        let mut written = None;
        if self.empty_drawing_sheet_pending
            && let Some(project) = &mut self.project
        {
            let sheet = self.design.dir.join(EMPTY_DRAWING_SHEET_FILE);
            if !sheet.exists() {
                crate::atomic_file::write_text(&sheet, crate::project::drawing_sheet::EMPTY_DRAWING_SHEET).map_err(|error| SaveError { path: sheet.clone(), error })?;
            }
            project.file.set("schematic.page_layout_descr_file", json!(EMPTY_DRAWING_SHEET_FILE));
            project.schematic_drawing_sheet_file = Some(sheet);
            self.empty_drawing_sheet_pending = false;
        }
        if self.project_modified
            && let Some(project) = &mut self.project
        {
            if let Some(schematic) = &self.design.schematic {
                project.file.set("schematic.variants", schematic.variants.descriptions_json());
            }
            project.file.apply_defaults(self.design.board.is_some(), self.design.schematic.is_some());
            let text = project.file.write();
            match later.as_deref_mut() {
                Some(later) => later.texts.push((TextKind::Project, project.path.clone(), text)),
                None => crate::atomic_file::write(&project.path, text.as_bytes()).map_err(|error| SaveError { path: project.path.clone(), error })?,
            }
            written = Some(project.path.clone());
            self.settings_moved = false;
        }
        self.project_modified = false;
        Ok(written.into_iter().collect())
    }
}

fn later_if(board_now: bool, later: &mut LaterWrites) -> Option<&mut LaterWrites> {
    (!board_now).then_some(later)
}

enum LaterWrite {
    Board(std::sync::Arc<Board>),
    Screen(crate::pcb::shared::Shared<sch::screen::Screen>, sch::SaveContext),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKind {
    Project,
    Local,
}

#[derive(Default)]
pub struct LaterWrites {
    writes: Vec<(DocId, PathBuf, LaterWrite)>,
    texts: Vec<(TextKind, PathBuf, String)>,
}

impl LaterWrites {
    pub fn documents(&self) -> Vec<DocId> {
        self.writes.iter().map(|(doc, _, _)| *doc).collect()
    }

    pub fn files(&self) -> impl Iterator<Item = &std::path::Path> {
        self.writes.iter().map(|(_, path, _)| path.as_path())
    }

    pub fn text_files(&self) -> Vec<(TextKind, PathBuf)> {
        self.texts.iter().map(|(kind, path, _)| (*kind, path.clone())).collect()
    }

    pub fn all_files(&self) -> impl Iterator<Item = &std::path::Path> {
        self.files().chain(self.texts.iter().map(|(_, path, _)| path.as_path()))
    }

    pub fn drop_text(&mut self, path: &std::path::Path) {
        self.texts.retain(|(_, kept, _)| kept != path);
    }

    pub(super) fn push_text(&mut self, kind: TextKind, path: PathBuf, text: String) {
        self.texts.push((kind, path, text));
    }

    fn is_empty(&self) -> bool {
        self.writes.is_empty() && self.texts.is_empty()
    }

    pub fn write(&self) -> Result<(), SaveError> {
        self.write_noting(|_, _| {})
    }

    pub fn write_noting(&self, mut note: impl FnMut(&std::path::Path, &str)) -> Result<(), SaveError> {
        for (_, path, write) in &self.writes {
            let text = match write {
                LaterWrite::Board(board) => crate::pcb::write_board(board),
                LaterWrite::Screen(screen, context) => sch::write_screen(screen, context),
            };
            note(path, &text);
            crate::atomic_file::write_text(path, &text).map_err(|error| SaveError { path: path.clone(), error })?;
        }
        for (_, path, text) in &self.texts {
            note(path, text);
            crate::atomic_file::write(path, text.as_bytes()).map_err(|error| SaveError { path: path.clone(), error })?;
        }
        Ok(())
    }
}
