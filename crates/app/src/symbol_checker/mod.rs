// Port of KiCad 10.0.8 eeschema/tools/sch_inspection_tool.cpp (SCH_INSPECTION_TOOL::CheckSymbol: the messages of CheckLibSymbol in an HTML message box titled "Symbol Warnings", or the information "No symbol issues found.") for the symbol editor: Inspect > Symbol Checker.

pub mod scenes;
mod view;

use rune_kit::Kit;
use serde_json::json;

pub use view::view;

use crate::shell::model::Units;
use crate::shell::State;
use crate::theme::kit;

pub const WARNINGS: &str = "Symbol Warnings";
pub const NO_ISSUES: &str = "No symbol issues found.";

pub struct SymbolChecker {
    pub lines: Vec<String>,
    pub kit: Kit,
}

pub fn plain_lines(html: &str) -> Vec<String> {
    let mut text = String::new();
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        text.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('>') else { break };
        if rest[open..open + close + 1].eq_ignore_ascii_case("<br>") {
            text.push('\n');
        }
        rest = &rest[open + close + 1..];
    }
    text.push_str(rest);
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&").lines().map(|line| line.trim_end().to_owned()).collect()
}

impl State {
    pub fn open_symbol_checker(&mut self) {
        if !self.symbol_call_ready() {
            return;
        }
        let units = match self.doc.cursor.units {
            Units::Mm => "mm",
            Units::Mil => "mils",
        };
        let (library, symbol) = self.symbol_editor.open.as_deref().and_then(|lib_id| lib_id.split_once(':')).map(|(a, b)| (a.to_owned(), b.to_owned())).expect("a symbol is open");
        let args = json!({ "library": library, "symbol": symbol, "grid": self.grid(), "units": units });
        let answer = self.engine.as_ref().map(|engine| engine.query("lib_symbol.check", &args));
        match answer {
            Some(Ok(answer)) => {
                let messages = answer["messages"].as_array().map(Vec::as_slice).unwrap_or_default();
                let lines = if messages.is_empty() { vec![NO_ISSUES.to_owned()] } else { messages.iter().filter_map(|message| message.as_str()).flat_map(plain_lines).collect() };
                self.symbol_checker = Some(Box::new(SymbolChecker { lines, kit: kit(&self.theme.c) }));
                self.ui.palette_open = false;
            }
            Some(Err(error)) => self.toast("Symbol Checker", error.to_string(), false),
            None => {}
        }
    }

    pub fn close_symbol_checker(&mut self) {
        self.symbol_checker = None;
    }

    fn symbol_call_ready(&self) -> bool {
        self.symbol_editor.open.is_some() && self.ui.view == crate::shell::View::Symbol
    }
}
