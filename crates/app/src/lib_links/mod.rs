// Port of KiCad 10.0.8 eeschema/dialogs/dialog_edit_symbols_libid.cpp (the grid of library references, Map Orphans, Update symbol fields from new library, OK).

pub mod scenes;
mod view;

use kelvin_engine::core::Call;
use rune::TextEdit;
use rune_kit::Kit;
use serde_json::{Value, json};

pub use view::view;

use crate::shell::State;
use crate::theme::kit;

pub const TITLE: &str = "Symbol Library References";

pub struct LinkRow {
    pub lib_id: String,
    pub references: String,
    pub orphan: bool,
    pub candidates: Vec<String>,
    pub new: TextEdit,
}

pub struct LibLinks {
    pub rows: Vec<LinkRow>,
    pub update_fields: bool,
    pub status: Option<(String, bool)>,
    pub kit: Kit,
}

fn panel(s: &mut State) -> &mut LibLinks {
    s.lib_links.as_mut().expect("Symbol Library References is open")
}

pub fn edit_of(s: &mut State, row: usize) -> &mut TextEdit {
    &mut panel(s).rows[row].new
}

impl State {
    pub fn open_lib_links(&mut self) {
        let Some(engine) = self.engine.as_ref().filter(|engine| engine.design().schematic.is_some()) else {
            self.toast(TITLE, "Open a project with a schematic first.", false);
            return;
        };
        let answer = match engine.query("symbol.library_links", &json!({})) {
            Ok(answer) => answer,
            Err(error) => {
                self.toast(TITLE, self.refusal_words(&error), false);
                return;
            }
        };
        let text = |row: &Value, key: &str| row[key].as_str().unwrap_or_default().to_owned();
        let rows = answer["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| LinkRow {
                lib_id: text(row, "lib_id"),
                references: text(row, "references"),
                orphan: row["orphan"].as_bool().unwrap_or(false),
                candidates: row["candidates"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect(),
                new: TextEdit::new(""),
            })
            .collect();
        self.lib_links = Some(Box::new(LibLinks { rows, update_fields: false, status: None, kit: kit(&self.theme.c) }));
        self.ui.palette_open = false;
    }

    pub fn close_lib_links(&mut self) {
        self.lib_links = None;
    }

    pub fn lib_links_update_fields(&mut self) {
        let links = panel(self);
        links.update_fields = !links.update_fields;
    }

    pub fn lib_links_map_orphans(&mut self) {
        let links = panel(self);
        let (mut fixed, mut orphans) = (0, 0);
        for row in links.rows.iter_mut().filter(|row| row.orphan) {
            orphans += 1;
            if let Some(first) = row.candidates.first() {
                row.new = TextEdit::new(first.as_str());
                fixed += 1;
            }
        }
        let links_of = |n: usize| if n == 1 { "1 link".to_owned() } else { format!("{n} links") };
        let message = if fixed < orphans { format!("{} mapped, {} not found", links_of(fixed), orphans - fixed) } else { format!("{} resolved", links_of(fixed)) };
        links.status = Some((message, false));
    }

    pub fn lib_links_choose(&mut self, row: usize, candidate: usize) {
        let links = panel(self);
        if let Some(chosen) = links.rows.get(row).and_then(|row| row.candidates.get(candidate)).cloned() {
            links.rows[row].new = TextEdit::new(chosen);
        }
    }

    pub fn lib_links_ok(&mut self) {
        let links = panel(self);
        let changes: Vec<Value> = links
            .rows
            .iter()
            .filter(|row| !row.new.text.trim().is_empty() && row.new.text.trim() != row.lib_id)
            .map(|row| json!({ "from": row.lib_id, "to": row.new.text.trim() }))
            .collect();
        if changes.is_empty() {
            self.close_lib_links();
            return;
        }
        let update_fields = links.update_fields;
        match self.engine_apply(Call { command: "symbol.set_library_links".into(), args: json!({ "links": changes, "update_fields": update_fields }) }) {
            Ok(applied) => {
                self.close_lib_links();
                if let Some((description, count)) = applied {
                    self.toast(description, format!("{count} {} changed.", if count == 1 { "item" } else { "items" }), true);
                }
            }
            Err(message) => {
                let reason = message.strip_prefix("argument `").and_then(|rest| rest.split_once("`: ")).map_or(message.clone(), |(_, reason)| reason.to_owned());
                panel(self).status = Some((reason, true));
            }
        }
    }
}
