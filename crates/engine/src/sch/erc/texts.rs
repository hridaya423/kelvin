// Port of KiCad 10.0.8 eeschema/erc/erc.cpp (TestTextVars for the schematic items, TestFieldNameWhitespace).

use std::collections::HashMap;

use crate::geom::V2;
use crate::sch::field::{Field, FieldId, strip_whitespace};
use crate::sch::screen::SchItem;

use super::Erc;
use super::describe::{current_sheet, item_position, shown_text};
use super::label_text::LabelText;
use super::item::{ErcCode, ErcItem, ItemRef, Part};

/// The next match of `(^|[^\\])\$\{<token>\s*([^}]*)\}` in `text`: the end of the whole match and the message.
fn next_assertion(text: &str, token: &str) -> Option<(usize, String)> {
    let opening = format!("${{{token}");
    let mut from = 0;
    while let Some(found) = text[from..].find(&opening) {
        let at = from + found;
        let escaped = text[..at].ends_with('\\');
        let rest = &text[at + opening.len()..];
        if !escaped && let Some(close) = rest.find('}') {
            let message = rest[..close].trim_start_matches(|c: char| c.is_whitespace()).to_string();
            return Some((at + opening.len() + close + 1, message));
        }
        from = at + 1;
    }
    None
}

/// `wxString::Matches( "*${*}*" )`.
fn has_variable(text: &str) -> bool {
    text.find("${").is_some_and(|at| text[at + 2..].contains('}'))
}

impl Erc<'_, '_> {
    /// The `testAssertion` lambda: a marker for each `${ERC_WARNING ...}` and `${ERC_ERROR ...}` of the text.
    fn test_assertion(&mut self, item: ItemRef, sheet: usize, text: &str, position: V2) -> bool {
        let mut found = false;
        for (token, code) in [("ERC_WARNING", ErcCode::GenericWarning), ("ERC_ERROR", ErcCode::GenericError)] {
            let mut remaining = text;
            while let Some((end, message)) = next_assertion(remaining, token) {
                found = true;
                let erc = ErcItem::new(code).item(item).sheet_specific(sheet).message(message);
                self.add_marker(erc, position, self.sheet_screen(sheet));
                remaining = &remaining[end..];
            }
        }
        found
    }

    fn unresolved_marker(&mut self, item: ItemRef, sheet: usize, position: V2) {
        let erc = ErcItem::new(ErcCode::UnresolvedVariable).item(item).sheet_specific(sheet);
        self.add_marker(erc, position, self.sheet_screen(sheet));
    }

    /// The field loop of `TestTextVars` for a symbol, a label or a sheet: the marker of an unresolved variable goes on
    /// the parent.
    fn test_field_vars(&mut self, screen: usize, index: usize, field_index: usize, field: &Field, shown: String, sheet: usize) {
        let field_ref = ItemRef { screen, index, part: Part::Field(field_index) };
        if !self.test_assertion(field_ref, sheet, &field.text.text, field.text.pos) && has_variable(&shown) {
            self.unresolved_marker(ItemRef::whole(screen, index), sheet, field.text.pos);
        }
    }

    /// `ERC_TESTER::TestTextVars` for the items of the schematic. The drawing sheet and the text items inside library
    /// symbols are not checked yet.
    pub(super) fn test_text_vars(&mut self) {
        let design = self.netlist.design;
        let hierarchy = self.netlist.loaded.hierarchy.clone();
        let mut label_fields: HashMap<(usize, usize, usize), String> = HashMap::new();
        {
            let labels = LabelText::new(&self.netlist.graph, &hierarchy, self.netlist.loaded.project.as_ref(), current_sheet(design));
            for &sheet in &hierarchy {
                let screen = design.sheets[sheet].screen;
                for (index, item) in design.screen(screen).items.iter().enumerate() {
                    if let SchItem::Label(label) = item {
                        for (i, field) in label.fields.iter().enumerate() {
                            label_fields.insert((sheet, index, i), labels.shown_text(screen, index, &field.text.text, sheet, 0));
                        }
                    }
                }
            }
        }
        for &sheet in &hierarchy {
            let screen = design.sheets[sheet].screen;
            for (index, item) in design.screen(screen).items.iter().enumerate() {
                let whole = ItemRef::whole(screen, index);
                match item {
                    SchItem::Symbol(symbol) => {
                        for (i, field) in symbol.fields.iter().enumerate() {
                            let shown = design.symbol_field_text(screen, symbol, field, sheet);
                            self.test_field_vars(screen, index, i, field, shown, sheet);
                        }
                    }
                    SchItem::Label(label) => {
                        for (i, field) in label.fields.iter().enumerate() {
                            let shown = label_fields.remove(&(sheet, index, i)).expect("every label field was resolved");
                            self.test_field_vars(screen, index, i, field, shown, sheet);
                        }
                    }
                    SchItem::Sheet(sheet_item) => {
                        for (i, field) in sheet_item.fields.iter().enumerate() {
                            self.test_field_vars(screen, index, i, field, shown_text(design, &field.text.text, sheet), sheet);
                        }
                        let child = design.child_sheet(sheet, (screen, index)).unwrap_or(sheet);
                        for (pin, sheet_pin) in sheet_item.pins.iter().enumerate() {
                            if has_variable(&shown_text(design, &sheet_pin.text.text, child)) {
                                let pin_ref = ItemRef { screen, index, part: Part::SheetPin(pin) };
                                self.unresolved_marker(pin_ref, sheet, item_position(&self.netlist.graph, pin_ref));
                            }
                        }
                    }
                    SchItem::Text(text) => {
                        if !self.test_assertion(whole, sheet, &text.text.text, text.text.pos)
                            && has_variable(&shown_text(design, &text.text.text, sheet))
                        {
                            self.unresolved_marker(whole, sheet, text.text.pos);
                        }
                    }
                    SchItem::TextBox(text) => {
                        if !self.test_assertion(whole, sheet, &text.text.text, text.start)
                            && has_variable(&shown_text(design, &text.text.text, sheet))
                        {
                            self.unresolved_marker(whole, sheet, text.start);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// `ERC_TESTER::TestDuplicateSheetNames( true )`.
    pub(super) fn test_duplicate_sheet_names(&mut self) {
        let design = self.netlist.design;
        let mut markers = Vec::new();
        for screen in 0..design.schematic.screens.len() {
            let Some(text_sheet) = (0..design.sheets.len()).find(|&s| design.sheets[s].screen == screen) else { continue };
            let items = &design.screen(screen).items;
            let sheets: Vec<(usize, String)> = (0..items.len())
                .filter_map(|i| match &items[i] {
                    SchItem::Sheet(sheet) => {
                        let name = sheet.field(FieldId::SheetName).map_or(String::new(), |f| shown_text(design, &f.text.text, text_sheet));
                        Some((i, name.to_lowercase()))
                    }
                    _ => None,
                })
                .collect();
            for (i, (index, name)) in sheets.iter().enumerate() {
                for (other, other_name) in &sheets[i + 1..] {
                    if name == other_name {
                        let erc = ErcItem::new(ErcCode::DuplicateSheetName)
                            .items(Some(ItemRef::whole(screen, *index)), Some(ItemRef::whole(screen, *other)));
                        markers.push((erc, design.sheet_item(screen, *index).position, screen));
                    }
                }
            }
        }
        for (item, position, screen) in markers {
            self.add_marker(item, position, screen);
        }
    }

    /// `ERC_TESTER::TestFieldNameWhitespace`.
    pub(super) fn test_field_name_whitespace(&mut self) {
        let design = self.netlist.design;
        let mut markers = Vec::new();
        for &sheet in &self.netlist.loaded.hierarchy {
            let screen = design.sheets[sheet].screen;
            for (index, item) in design.screen(screen).items.iter().enumerate() {
                let fields = match item {
                    SchItem::Symbol(symbol) => &symbol.fields,
                    SchItem::Sheet(sheet_item) => &sheet_item.fields,
                    _ => continue,
                };
                for (i, field) in fields.iter().enumerate() {
                    let name = field.display_name();
                    if strip_whitespace(&name) != name {
                        let erc = ErcItem::new(ErcCode::FieldNameWhitespace)
                            .items(Some(ItemRef::whole(screen, index)), Some(ItemRef { screen, index, part: Part::Field(i) }))
                            .sheets(sheet, Some(sheet))
                            .sheet_specific(sheet)
                            .message(format!("Field name has leading or trailing whitespace: '{name}'"));
                        markers.push((erc, field.text.pos, screen));
                    }
                }
            }
        }
        for (item, position, screen) in markers {
            self.add_marker(item, position, screen);
        }
    }
}
