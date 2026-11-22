// Port of KiCad 10.0.8 eeschema/tools/sch_inspection_tool.cpp (SCH_INSPECTION_TOOL::ShowDatasheet): the datasheet of the selected symbol, or of the symbol in the symbol editor, opens in the system program; an empty text or ~ reports that no datasheet is defined.

use std::path::{Path, PathBuf};

use kelvin_engine::sch::screen::SchItem;
use kelvin_engine::sch::field::FieldId;
use kelvin_engine::sch::netlist::base::field_text;

use super::{State, View};

const NO_DATASHEET: &str = "No datasheet defined.";

pub enum Document {
    Url(String),
    File(PathBuf),
}

fn is_url(text: &str) -> bool {
    text.split_once("://").is_some_and(|(scheme, _)| !scheme.is_empty() && scheme.chars().all(|c| c.is_ascii_alphabetic()))
}

fn document(text: &str, project: &Path) -> Result<Document, String> {
    if text.is_empty() || text == "~" {
        return Err(NO_DATASHEET.to_owned());
    }
    if is_url(text) {
        return Ok(Document::Url(text.to_owned()));
    }
    let named = Path::new(text);
    let file = if named.is_absolute() { named.to_path_buf() } else { project.join(named) };
    if file.is_file() { Ok(Document::File(file)) } else { Err(format!("Document not found: {text}")) }
}

impl State {
    fn datasheet_text(&self) -> Option<String> {
        match self.ui.view {
            View::Symbol => self.symbol_editor.fields.iter().find(|row| row.name == "Datasheet").map(|row| row.text.clone()),
            View::Schematic => {
                let schematic = self.engine.as_ref()?.design().schematic.as_ref()?;
                let sheets = self.sheets.as_ref()?;
                sheets.screen(schematic).items.iter().find_map(|item| match item {
                    SchItem::Symbol(symbol) if self.selected.contains(&symbol.uuid) => Some(field_text(symbol, FieldId::Datasheet).to_owned()),
                    _ => None,
                })
            }
            _ => None,
        }
    }

    pub fn datasheet(&self) -> Option<Result<Document, String>> {
        let text = self.datasheet_text()?;
        let project = self.engine.as_ref().map(|engine| engine.design().dir.clone()).unwrap_or_default();
        Some(document(text.trim(), &project))
    }

    pub fn show_datasheet(&mut self) {
        match self.datasheet() {
            None => {}
            Some(Err(reason)) => self.toast("Show Datasheet", reason, false),
            Some(Ok(found)) if !rune::is_headless() && !cfg!(test) => {
                match found {
                    Document::Url(url) => crate::project_manager::files::open_in_system(url.as_ref()),
                    Document::File(file) => crate::project_manager::files::open_in_system(file.as_os_str()),
                };
            }
            Some(Ok(_)) => {}
        }
    }
}
