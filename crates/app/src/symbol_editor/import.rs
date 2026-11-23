// Port of KiCad 10.0.8 eeschema/symbol_editor/symbol_editor_import_export.cpp (SYMBOL_EDIT_FRAME::ImportSymbol) with the list of eeschema/dialogs/dialog_import_symbol_select.cpp.

use std::path::PathBuf;

use rune::Tx;
use serde_json::json;

use super::super::confirm::{self, Dialog, Icon, Reply};
use super::super::State;

impl State {
    pub fn take_symbol_import(&mut self, tx: &mut Tx) -> bool {
        if !std::mem::take(&mut self.symbol_editor.import_requested) {
            return false;
        }
        let Some((library, _)) = self.symbol_library_target() else {
            self.toast("Import Symbol", "Select a library first.", false);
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

    pub fn choose_symbols_to_import(&mut self, library: String, path: PathBuf) {
        let Some(engine) = self.engine.as_ref() else { return };
        let reply = match engine.query("lib_symbol.file_symbols", &json!({ "library": library, "path": path.to_string_lossy() })) {
            Ok(reply) => reply,
            Err(error) => return confirm::display_error(self, &error.to_string()),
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
            let conflicts = picked.iter().filter(|&&index| rows[index].1).count();
            if conflicts == 0 {
                return s.import_symbols(&library, &path, names, "overwrite", 0);
            }
            let message = format!("{conflicts} of the symbols already exist in the library {library}. Choose how to handle them.");
            let dialog = Dialog::of_kind(Icon::Question, &message, "Resolve Import Conflicts", move |s, answer| match answer.reply {
                Reply::Yes => s.import_symbols(&library, &path, names, "overwrite", 0),
                Reply::No => s.import_symbols(&library, &path, names, "skip", conflicts),
                _ => {}
            })
            .buttons(&[(Reply::Yes, "Overwrite All"), (Reply::No, "Skip All"), (Reply::Cancel, "Cancel")], Some(Reply::Yes));
            confirm::show(s, dialog);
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
        let imported = names.len() - skipped;
        let detail = if skipped > 0 { format!("Imported {imported} symbol(s), skipped {skipped}.") } else { format!("Imported {imported} symbol(s).") };
        self.toast("Import Symbol", detail, false);
    }
}
