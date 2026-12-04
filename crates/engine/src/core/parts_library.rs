use super::design::read_library;
use super::{DocId, Engine};
use crate::parts::LIBRARY_NICKNAME;

impl Engine {
    pub fn parts_library_has_unsaved_edits(&self) -> bool {
        self.design.libraries.iter().enumerate().any(|(index, doc)| doc.nickname == LIBRARY_NICKNAME && self.modified.contains(&DocId::SymbolLib(index)))
    }

    pub fn reread_parts_library(&mut self) {
        self.design.library_manager.reload_tables();
        self.design.library_manager.forget(LIBRARY_NICKNAME);
        for doc in self.design.libraries.iter_mut().filter(|doc| doc.nickname == LIBRARY_NICKNAME) {
            if let Ok(lib) = read_library(&doc.file) {
                doc.lib = lib;
            }
        }
    }
}
