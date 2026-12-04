// Port of KiCad 10.0.8 eeschema/symbol_editor/symbol_editor_import_export.cpp (SYMBOL_EDIT_FRAME::ImportSymbol) with the list of eeschema/dialogs/dialog_import_symbol_select.cpp.

use std::path::PathBuf;

use kelvin_engine::library::LibraryKind;
use rune::Tx;
use serde_json::json;

use super::super::confirm;
use super::super::State;

impl State {
    pub fn take_symbol_import(&mut self, tx: &mut Tx) -> bool {
        if !std::mem::take(&mut self.symbol_editor.import_requested) {
            return false;
        }
        let chosen = self.symbol_editor.import_library.take();
        let Some(library) = chosen.or_else(|| self.symbol_library_target().map(|(library, _)| library)) else {
            self.select_import_library();
            return true;
        };
        let directory = self.engine.as_ref().map(|engine| engine.design().dir.clone());
        let options = rune::FileDialogOptions { title: "Import Symbol".into(), directory, ..Default::default() }
            .filter("KiCad symbol libraries", &["kicad_sym"])
            .filter("Legacy symbol libraries", &["lib"]);
        tx.open_file(options, move |s: &mut State, result, _| {
            if let Ok(Some(path)) = result {
                s.choose_symbols_to_import(library, path);
            }
        });
        true
    }

    fn select_import_library(&mut self) {
        let Some(engine) = self.engine.as_ref() else { return };
        let rows: Vec<Vec<String>> = engine.design().library_manager.rows(LibraryKind::Symbol).iter().filter(|row| !row.disabled).map(|row| vec![row.nickname.clone(), row.description.clone()]).collect();
        let names: Vec<String> = rows.iter().map(|row| row[0].clone()).collect();
        let first = names.first().cloned().unwrap_or_default();
        confirm::ask_list(self, "Import Symbol", &["Library", "Description"], rows, &first, false, move |s, choice| {
            if let Some(name) = choice.and_then(|index| names.get(index)) {
                s.symbol_editor.import_library = Some(name.clone());
                s.symbol_editor.import_requested = true;
            }
        });
    }

    pub fn choose_symbols_to_import(&mut self, library: String, path: PathBuf) {
        let Some(engine) = self.engine.as_ref() else { return };
        let reply = match engine.query("lib_symbol.file_symbols", &json!({ "library": library, "path": path.to_string_lossy() })) {
            Ok(reply) => reply,
            Err(error) => {
                let text = error.to_string();
                let (message, reason) = text.split_once('\n').unwrap_or((&text, ""));
                return confirm::display_error_message(self, message, reason);
            }
        };
        let rows: Vec<(String, bool)> = reply["symbols"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|row| Some((row["name"].as_str()?.to_owned(), row["exists"].as_bool().unwrap_or(false))))
            .collect();
        let file = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let items = rows.iter().map(|(name, _)| vec![name.clone()]).collect();
        let title = format!("Import Symbols from {file}");
        confirm::select_many(self, &title, &["Symbol"], items, move |s, picked| {
            let Some(picked) = picked.filter(|picked| !picked.is_empty()) else { return };
            let names: Vec<String> = picked.iter().map(|&index| rows[index].0.clone()).collect();
            let conflicts: Vec<usize> = picked.iter().copied().filter(|&index| rows[index].1).collect();
            if conflicts.is_empty() {
                return s.import_symbols(&library, &path, names, "overwrite", 0);
            }
            let listed = conflicts.iter().map(|&index| vec![rows[index].0.clone()]).collect();
            let message = "Choose how to handle each conflict: a marked symbol overwrites the symbol of the library, an unmarked one is skipped. Select All overwrites all, Select None skips all.";
            confirm::mark_many(s, "Resolve Import Conflicts", message, &["Overwrite"], listed, true, move |s, overwritten| {
                let Some(overwritten) = overwritten else { return };
                let skipped: Vec<&String> = conflicts.iter().enumerate().filter(|(row, _)| !overwritten.contains(row)).map(|(_, &index)| &rows[index].0).collect();
                let names: Vec<String> = names.iter().filter(|name| !skipped.contains(name)).cloned().collect();
                if names.is_empty() {
                    return s.toast("Import Symbol", format!("Skipped {} symbol(s).", skipped.len()), false);
                }
                s.import_symbols(&library, &path, names, "overwrite", skipped.len());
            });
        });
    }

    pub fn import_symbols(&mut self, library: &str, path: &std::path::Path, names: Vec<String>, conflicts: &str, skipped: usize) {
        let args = json!({ "library": library, "path": path.to_string_lossy(), "symbols": names, "conflicts": conflicts });
        if let Err(reason) = self.apply_symbol_call("lib_symbol.import", args) {
            return self.toast("Import Symbol", reason, false);
        }
        self.symbol_rows();
        if let Some(first) = names.first() {
            self.open_library_symbol(format!("{library}:{first}"), true);
        }
        let imported = names.len();
        let detail = if skipped > 0 { format!("Imported {imported} symbol(s), skipped {skipped}.") } else { format!("Imported {imported} symbol(s).") };
        self.toast("Import Symbol", detail, false);
    }
}
