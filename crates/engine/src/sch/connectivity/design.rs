// Port of KiCad 10.0.8 eeschema/sch_sheet_path.cpp (Path, PathAsString, PathHumanReadable, the exclusion flags) and
// the per-instance accessors of eeschema/sch_symbol.cpp (GetRef, SubReference, GetUnitSelection, GetValue).

use std::collections::BTreeMap;

use crate::kiid::Kiid;
use crate::sch::common::KiidPath;
use crate::sch::field::FieldId;
use crate::sch::hierarchy::Schematic;
use crate::sch::lib_symbol::{LibSymbol, PowerKind};
use crate::sch::screen::{SchItem, Screen};
use crate::sch::sheet::Sheet;
use crate::sch::symbol::Symbol;

use super::connection::escape_net_name;

/// One `SCH_SHEET_PATH` of the hierarchy. `chain[k]` is the sheet item, as (parent screen, item index), of the
/// `k + 1`-th level; the top-level sheet has no item.
#[derive(Debug, Clone)]
pub struct SheetInfo {
    pub path: KiidPath,
    pub screen: usize,
    pub top: usize,
    pub chain: Vec<(usize, usize)>,
    pub page_number: String,
}

/// The loaded schematic with the information the connection graph and the netlist read from it.
pub struct Design<'a> {
    pub schematic: &'a Schematic,
    pub sheets: Vec<SheetInfo>,
    /// The name of each top-level sheet, as `LoadSchematic` sets it.
    pub top_names: Vec<String>,
    pub text_vars: BTreeMap<String, String>,
    pub subpart_id_separator: u32,
    pub subpart_first_id: u32,
}

impl<'a> Design<'a> {
    pub fn new(schematic: &'a Schematic, top_names: Vec<String>, text_vars: BTreeMap<String, String>) -> Design<'a> {
        let sheets = schematic
            .hierarchy
            .iter()
            .map(|entry| {
                let top = schematic.top_levels.iter().position(|t| Some(&t.uuid) == entry.path.0.first()).unwrap_or(0);
                let mut screen = schematic.top_levels[top].screen;
                let mut chain = Vec::new();
                for uuid in entry.path.0.iter().skip(1) {
                    let found = schematic.screens[screen]
                        .screen
                        .items
                        .iter()
                        .enumerate()
                        .filter(|(_, item)| matches!(item, SchItem::Sheet(_)))
                        .enumerate()
                        .find(|(_, (_, item))| item.uuid() == *uuid);
                    let Some((k, (index, _))) = found else { break };
                    chain.push((screen, index));
                    screen = schematic.sheet_screens[screen][k];
                }
                SheetInfo { path: entry.path.clone(), screen: entry.screen, top, chain, page_number: entry.page_number.clone() }
            })
            .collect();
        Design { schematic, sheets, top_names, text_vars, subpart_id_separator: 0, subpart_first_id: 'A' as u32 }
    }

    pub fn screen(&self, screen: usize) -> &'a Screen {
        &self.schematic.screens[screen].screen
    }

    pub fn sheet_screen(&self, sheet: usize) -> &'a Screen {
        self.screen(self.sheets[sheet].screen)
    }

    pub fn symbol(&self, screen: usize, index: usize) -> &'a Symbol {
        match &self.screen(screen).items[index] {
            SchItem::Symbol(symbol) => symbol,
            _ => panic!("item {index} of screen {screen} is a symbol"),
        }
    }

    pub fn sheet_item(&self, screen: usize, index: usize) -> &'a Sheet {
        match &self.screen(screen).items[index] {
            SchItem::Sheet(sheet) => sheet,
            _ => panic!("item {index} of screen {screen} is a sheet"),
        }
    }

    /// `SCH_SHEET_PATH::Last()` as a sheet item; `None` for a top-level sheet.
    pub fn last_sheet(&self, sheet: usize) -> Option<&'a Sheet> {
        self.sheets[sheet].chain.last().map(|&(screen, index)| self.sheet_item(screen, index))
    }

    pub fn last_uuid(&self, sheet: usize) -> Kiid {
        *self.sheets[sheet].path.0.last().expect("a sheet path is never empty")
    }

    /// The sheet path one level down through the sheet item `(screen, index)`.
    pub fn child_sheet(&self, sheet: usize, sheet_item: (usize, usize)) -> Option<usize> {
        let uuid = self.sheet_item(sheet_item.0, sheet_item.1).uuid;
        let parent = &self.sheets[sheet].path.0;
        self.sheets.iter().position(|s| s.path.0.len() == parent.len() + 1 && s.path.0.starts_with(parent) && s.path.0.last() == Some(&uuid))
    }

    pub fn parent_sheet(&self, sheet: usize) -> Option<usize> {
        let path = &self.sheets[sheet].path.0;
        let parent = &path[..path.len().checked_sub(1)?];
        self.sheets.iter().position(|s| s.path.0 == parent)
    }

    pub fn lib_symbol(&self, screen: usize, symbol: &Symbol) -> Option<&'a LibSymbol> {
        self.screen(screen).lib_symbols.get(&symbol.sch_symbol_library_name())
    }

    pub fn sheet_name(&self, sheet: usize, level: usize) -> String {
        if level == 0 {
            return self.top_names.get(self.sheets[sheet].top).cloned().unwrap_or_default();
        }
        let (screen, index) = self.sheets[sheet].chain[level - 1];
        self.field_shown_text(self.sheet_item(screen, index).name(), sheet)
    }

    /// `SCH_SHEET_PATH::PathHumanReadable` with the short root name.
    pub fn path_human_readable(&self, sheet: usize, strip_trailing_separator: bool, escape_sheet_names: bool) -> String {
        let mut s = String::from("/");
        let levels = self.sheets[sheet].path.0.len();
        let start = if self.schematic.top_levels.len() > 1 { 0 } else { 1 };
        for level in start..levels {
            let name = self.sheet_name(sheet, level);
            s.push_str(&if escape_sheet_names { escape_net_name(&name) } else { name });
            s.push('/');
        }
        if strip_trailing_separator && s.ends_with('/') {
            s.pop();
        }
        s
    }

    /// `SCH_SHEET_PATH::PathAsString`: the identifiers below the top-level sheet.
    pub fn path_as_string(&self, sheet: usize) -> String {
        let mut s = String::from("/");
        for uuid in self.sheets[sheet].path.0.iter().skip(1) {
            s.push_str(&uuid.to_string());
            s.push('/');
        }
        s
    }

    fn sheets_on_path(&self, sheet: usize) -> impl Iterator<Item = &'a Sheet> + '_ {
        self.sheets[sheet].chain.iter().map(|&(screen, index)| self.sheet_item(screen, index))
    }

    pub fn excluded_from_board(&self, sheet: usize) -> bool {
        self.sheets_on_path(sheet).any(|s| s.excluded_from_board)
    }

    pub fn excluded_from_bom(&self, sheet: usize) -> bool {
        self.sheets_on_path(sheet).any(|s| s.excluded_from_bom)
    }

    pub fn excluded_from_sim(&self, sheet: usize) -> bool {
        self.sheets_on_path(sheet).any(|s| s.excluded_from_sim)
    }

    pub fn dnp(&self, sheet: usize) -> bool {
        self.sheets_on_path(sheet).any(|s| s.dnp)
    }

    /// `SCH_SYMBOL::GetUnitSelection`.
    pub fn unit_selection(&self, symbol: &Symbol, sheet: usize) -> i32 {
        symbol.instance(&self.sheets[sheet].path).map_or(symbol.unit, |instance| instance.unit)
    }

    /// `SCH_SYMBOL::GetRef`.
    pub fn symbol_ref(&self, screen: usize, symbol: &Symbol, sheet: usize, include_unit: bool) -> String {
        let mut sub_ref = String::new();
        let mut reference = String::new();
        if let Some(instance) = symbol.instance(&self.sheets[sheet].path) {
            reference = instance.reference.clone();
            sub_ref = self.sub_reference(screen, symbol, instance.unit, true);
        }
        if reference.is_empty() {
            reference = symbol.fields.iter().find(|f| f.id == FieldId::Reference).map(|f| f.text.text.clone()).unwrap_or_default();
        }
        if reference.is_empty() {
            reference = format!("{}?", ref_des_prefix(&symbol.prefix));
        }
        if include_unit && self.lib_symbol(screen, symbol).is_some_and(|lib| lib.unit_count > 1) {
            reference.push_str(&sub_ref);
        }
        reference
    }

    /// `SCH_SYMBOL::SubReference`.
    pub fn sub_reference(&self, screen: usize, symbol: &Symbol, unit: i32, add_separator: bool) -> String {
        if let Some(name) = self.lib_symbol(screen, symbol).and_then(|lib| lib.unit_display_names.get(&unit)).filter(|n| !n.is_empty()) {
            let mut sub = String::new();
            if self.subpart_id_separator != 0 && add_separator {
                sub.extend(char::from_u32(self.subpart_id_separator));
            }
            sub.push_str(name);
            return sub;
        }
        let mut sub = String::new();
        if unit < 1 {
            return sub;
        }
        if self.subpart_id_separator != 0 && add_separator {
            sub.extend(char::from_u32(self.subpart_id_separator));
        }
        if (u32::from('0')..=u32::from('9')).contains(&self.subpart_first_id) {
            sub.push_str(&unit.to_string());
        } else {
            sub.push_str(&letter_sub_reference(unit, self.subpart_first_id));
        }
        sub
    }

    /// The text of a field after variable expansion, as `GetShownText` gives it for a sheet.
    pub fn field_shown_text(&self, text: &str, _sheet: usize) -> String {
        if !text.contains("${") {
            return text.to_string();
        }
        let vars = &self.text_vars;
        let resolver = |token: &mut String| match vars.get(token.as_str()) {
            Some(value) => {
                *token = value.clone();
                true
            }
            None => false,
        };
        let mut depth = 0;
        crate::font::strings::resolve_text_vars(text, Some(&resolver), &mut depth)
    }

    pub fn symbol_value(&self, symbol: &Symbol, sheet: usize) -> String {
        let value = symbol.fields.iter().find(|f| f.id == FieldId::Value).map(|f| f.text.text.as_str()).unwrap_or("");
        self.field_shown_text(value, sheet)
    }

    pub fn is_global_power(lib: Option<&LibSymbol>) -> bool {
        lib.is_some_and(|lib| lib.power == PowerKind::Global)
    }

    pub fn is_local_power(lib: Option<&LibSymbol>) -> bool {
        lib.is_some_and(|lib| lib.power == PowerKind::Local)
    }
}

/// `LIB_SYMBOL::LetterSubReference`.
pub fn letter_sub_reference(unit: i32, initial: u32) -> String {
    let mut unit = unit;
    let mut suffix = String::new();
    loop {
        let u = (unit - 1).rem_euclid(26);
        suffix.insert(0, char::from_u32(initial + u as u32).unwrap_or('?'));
        unit = (unit - u) / 26;
        if unit <= 0 {
            break;
        }
    }
    suffix
}

/// `UTIL::GetRefDesPrefix`.
pub fn ref_des_prefix(reference: &str) -> &str {
    reference.trim_end_matches(|c: char| c == '?' || c.is_ascii_digit())
}
