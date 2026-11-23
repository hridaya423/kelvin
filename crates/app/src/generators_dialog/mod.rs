// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_generators.cpp (DIALOG_GENERATORS: one page for each generator name titled "<name> (<count>)", the columns of GetRowData, OnItemSelected, OnRebuildSelectedClick, OnRebuildTypeClick, OnRebuildAllClick) and pcbnew/tools/generator_tool.cpp (the modeless manager dialog).

pub mod scenes;
#[cfg(test)]
mod tests;
mod view;

use kelvin_engine::core::Call;
use kelvin_engine::kiid::Kiid;
use rune_kit::Kit;
use serde_json::json;

pub use view::view;

use crate::shell::State;
use crate::theme::kit;

pub const TITLE: &str = "Generator Objects";

pub struct Row {
    pub id: Kiid,
    pub net: String,
    pub tuning: String,
}

pub struct Table {
    pub name: String,
    pub rows: Vec<Row>,
}

pub struct GeneratorsDialog {
    pub page: Option<String>,
    pub selected: Vec<Kiid>,
    pub kit: Kit,
}

fn dialog(s: &mut State) -> &mut GeneratorsDialog {
    s.generators_dialog.as_mut().expect("the generators dialog is open")
}

impl State {
    pub fn generators_tables(&self) -> Vec<Table> {
        let Some(answer) = self.engine.as_ref().and_then(|engine| engine.query("board.generators", &json!({})).ok()) else { return Vec::new() };
        let text = |value: &serde_json::Value| value.as_str().unwrap_or_default().to_owned();
        answer["tables"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|table| Table {
                name: text(&table["name"]),
                rows: table["rows"].as_array().into_iter().flatten().filter_map(|row| Some(Row { id: Kiid::parse(row["id"].as_str()?)?, net: text(&row["net"]), tuning: text(&row["tuning"]) })).collect(),
            })
            .collect()
    }

    pub fn open_generators_dialog(&mut self) {
        if self.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).is_none_or(|(_, board)| board.generators.is_empty()) {
            self.toast(TITLE, "The board has no generators.", false);
            return;
        }
        if self.generators_dialog.is_none() {
            self.generators_dialog = Some(Box::new(GeneratorsDialog { page: None, selected: Vec::new(), kit: kit(&self.theme.c) }));
        }
        self.ui.palette_open = false;
    }

    pub fn close_generators_dialog(&mut self) {
        self.generators_dialog = None;
    }

    pub fn generators_page(&mut self, name: &str) {
        let panel = dialog(self);
        panel.page = Some(name.to_owned());
        panel.selected.clear();
    }

    pub fn generators_current_page(&self) -> Option<String> {
        let tables = self.generators_tables();
        let page = self.generators_dialog.as_ref()?.page.as_ref();
        tables.iter().find(|table| Some(&table.name) == page).or(tables.first()).map(|table| table.name.clone())
    }

    pub fn generators_row(&mut self, id: Kiid, extend: bool) {
        let panel = dialog(self);
        if extend {
            match panel.selected.iter().position(|row| *row == id) {
                Some(at) => {
                    panel.selected.remove(at);
                }
                None => panel.selected.push(id),
            }
        } else {
            panel.selected = vec![id];
        }
        let chosen = panel.selected.clone();
        self.set_selection(chosen.iter().copied().collect());
        self.focus_on_items(chosen);
        self.focus_on_selection();
    }

    fn generators_forget_removed(&mut self) {
        let alive: Vec<Kiid> = self.generators_tables().into_iter().flat_map(|table| table.rows).map(|row| row.id).collect();
        dialog(self).selected.retain(|id| alive.contains(id));
    }

    pub fn generators_rebuild_selected(&mut self) {
        self.generators_forget_removed();
    }

    pub fn generators_rebuild_type(&mut self) {
        let Some(page) = self.generators_current_page() else { return };
        let ids: Vec<Kiid> = self.generators_tables().into_iter().filter(|table| table.name == page).flat_map(|table| table.rows).map(|row| row.id).collect();
        self.set_selection(ids.iter().copied().collect());
        self.engine_call(Call { command: "board.regenerate_generators".into(), args: json!({ "ids": ids.iter().map(Kiid::to_string).collect::<Vec<_>>() }) });
        self.generators_forget_removed();
    }

    pub fn generators_rebuild_all(&mut self) {
        self.engine_call(Call { command: "board.regenerate_generators".into(), args: json!({}) });
        self.generators_forget_removed();
    }
}
