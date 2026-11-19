// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_export_idf.cpp (BOARD_EDITOR_CONTROL::ExportIDF) and
// pcbnew/tools/board_editor_control.cpp (BOARD_EDITOR_CONTROL::ExportHyperlynx) and pcbnew/dialogs/dialog_export_vrml.cpp
// (BOARD_EDITOR_CONTROL::ExportVRML): File > Export with the values that KiCad's dialogs open with, written under the
// board's name next to the board.

use std::path::PathBuf;

use serde_json::json;

use super::State;
use super::keymap::Action;

impl State {
    /// Runs the engine query of the export and writes its files. The queries take every setting of KiCad's dialogs
    /// as arguments; the menu item uses their first values.
    pub(super) fn export_board(&mut self, action: Action) {
        let (title, query, files, args): (&str, &str, &[(&str, &str)], serde_json::Value) = match action {
            Action::ExportIdf => ("IDFv3 export", "board.export_idf", &[("emn", "emn"), ("emp", "emp")], json!({})),
            Action::ExportHyperlynx => ("Hyperlynx export", "board.export_hyperlynx", &[("hyp", "text")], json!({})),
            Action::ExportVrml => ("VRML export", "board.export_vrml", &[("wrl", "text")], json!({ "units": "m", "origin": [0, 0] })),
            _ => return,
        };
        let Some(engine) = &self.engine else { return };
        let Some((board, _)) = engine.design().board.as_ref() else {
            self.toast(title, "The project has no board.", false);
            return;
        };
        let written = engine.query(query, &args).map_err(|error| error.to_string()).and_then(|out| {
            let mut paths: Vec<PathBuf> = Vec::new();
            for (extension, field) in files {
                let path = board.with_extension(extension);
                std::fs::write(&path, out[field].as_str().unwrap_or_default()).map_err(|error| format!("Failed to create file '{}': {error}.", path.display()))?;
                paths.push(path);
            }
            let errors: Vec<String> = out["errors"].as_array().into_iter().chain(out["messages"].as_array()).flatten().filter_map(|e| e.as_str().map(str::to_owned)).collect();
            Ok((paths, errors))
        });
        let detail = match written {
            Ok((paths, errors)) => {
                let names: Vec<String> = paths.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).collect();
                let wrote = format!("Wrote {} next to the board.", names.join(" and "));
                if errors.is_empty() { wrote } else { format!("{wrote} {}", errors.join(" ")) }
            }
            Err(error) => error,
        };
        self.toast(title, detail, false);
    }
}
