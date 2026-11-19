// Port of KiCad 10.0.8 the text variable resolvers of eeschema/sch_symbol.cpp (SCH_SYMBOL::ResolveTextVar),
// eeschema/sch_sheet.cpp (SCH_SHEET::ResolveTextVar), eeschema/schematic.cpp (SCHEMATIC::ResolveTextVar),
// common/title_block.cpp (TITLE_BLOCK::TextVarResolver) and common/project.cpp (PROJECT::TextVarResolver).

use crate::sch::common::unescape_string;
use crate::font::strings::{ExpandFlags, expand_text_vars, resolve_text_vars, restore_escaped_markers};
use crate::sch::field::{Field, FieldId, FieldParent};
use crate::sch::lib_symbol::LibSymbol;
use crate::sch::erc::describe::current_sheet;
use crate::sch::netlist::spice::symbol_model_input;
use crate::sch::operating_point::{SimProject, operating_point_pin, shown_operating_point};
use crate::sch::symbol::Symbol;
use crate::sch::variants::Attribute;

use super::design::Design;

const SIM_FIELDS: [&str; 6] = ["SIM.DEVICE", "SIM.TYPE", "SIM.PINS", "SIM.PARAMS", "SIM.LIBRARY", "SIM.NAME"];

fn same_no_case(a: &str, b: &str) -> bool {
    a.chars().flat_map(char::to_lowercase).eq(b.chars().flat_map(char::to_lowercase))
}

fn has_text_vars(text: &str) -> bool {
    text.contains("${") || text.contains("@{")
}

/// `LIB_SYMBOL::ResolveTextVar` for its fields and the simulation fields.
fn resolve_lib_symbol_var(lib: &LibSymbol, token: &mut String, depth: i32) -> bool {
    if let Some(field) = lib.fields.iter().find(|f| f.canonical_name(FieldParent::LibSymbol).to_uppercase() == *token || same_no_case(token, &f.display_name())) {
        *token = lib_symbol_text(lib, &field.text.text, depth + 1);
        return true;
    }
    if SIM_FIELDS.contains(&token.as_str()) {
        token.clear();
        return true;
    }
    false
}

/// A text of a library symbol after `LIB_SYMBOL::ResolveTextVar` resolves its variables.
pub fn lib_symbol_text(lib: &LibSymbol, text: &str, depth: i32) -> String {
    if !has_text_vars(text) {
        return text.to_string();
    }
    let resolver = |token: &mut String| resolve_lib_symbol_var(lib, token, depth + 1);
    let mut depth = depth;
    resolve_text_vars(text, Some(&resolver), &mut depth)
}

impl<'a> Design<'a> {
    /// `SCH_FIELD::GetShownText( aPath, false )` for a field outside a symbol: the sheet path resolves the variables,
    /// and the escaped `${` and `@{` come back.
    pub fn field_shown_text(&self, text: &str, sheet: usize) -> String {
        restore_escaped_markers(&self.path_text(text, sheet, 0))
    }

    fn path_text(&self, text: &str, sheet: usize, depth: i32) -> String {
        if !has_text_vars(text) {
            return text.to_string();
        }
        let resolver = |token: &mut String| self.resolve_path_var(sheet, token, depth + 1);
        let mut depth = depth;
        resolve_text_vars(text, Some(&resolver), &mut depth)
    }

    /// `ExpandTextVars( aSource, aProject )`: one pass with the project's variables.
    pub fn project_text(&self, text: &str) -> String {
        let resolver = |token: &mut String| self.resolve_project_var(token);
        expand_text_vars(text, Some(&resolver), ExpandFlags::default(), 0)
    }

    /// `SCH_FIELD::GetShownText( aPath, false )` for a field of a symbol.
    pub fn symbol_field_text(&self, screen: usize, symbol: &Symbol, field: &Field, sheet: usize) -> String {
        if field.id == FieldId::Reference {
            return self.symbol_ref(screen, symbol, sheet, true);
        }
        restore_escaped_markers(&self.symbol_text(screen, symbol, &field.text.text, sheet, 0))
    }

    /// The text of a symbol field after `SCH_SYMBOL::ResolveTextVar` resolves its variables.
    pub fn symbol_text(&self, screen: usize, symbol: &Symbol, text: &str, sheet: usize, depth: i32) -> String {
        if !has_text_vars(text) {
            return text.to_string();
        }
        let resolver = |token: &mut String| self.resolve_symbol_var(screen, symbol, sheet, token, depth + 1);
        let mut depth = depth;
        resolve_text_vars(text, Some(&resolver), &mut depth)
    }

    /// `SCH_FIELD::GetShownText( false, 0 )` for a field of a library symbol.
    pub fn lib_symbol_text(&self, lib: &LibSymbol, text: &str, depth: i32) -> String {
        lib_symbol_text(lib, text, depth)
    }

    /// `SCH_SYMBOL::ResolveTextVar` without cross-references, template field names and the pin
    /// functions.
    pub(crate) fn resolve_symbol_var(&self, screen: usize, symbol: &Symbol, sheet: usize, token: &mut String, depth: i32) -> bool {
        if let Some(pin) = operating_point_pin(token) {
            let root_file = &self.schematic.screens[self.schematic.top_levels[0].screen].file;
            let project = SimProject { dir: root_file.parent().filter(|dir| !dir.as_os_str().is_empty()), text_vars: &self.text_vars };
            let current = current_sheet(self);
            let resolve = |text: &str, depth: i32| self.symbol_text(screen, symbol, &unescape_string(text), current, depth);
            *token = shown_operating_point(symbol, pin, || symbol_model_input(self, screen, symbol, sheet, current), Some(&resolve), depth, &project);
            return true;
        }
        for field in &symbol.fields {
            let name = field.display_name();
            if same_no_case(&field.text.text.replace(' ', ""), &format!("${{{name}}}")) {
                return true;
            }
            if same_no_case(token, &name) {
                *token = if field.id == FieldId::Reference {
                    self.symbol_ref(screen, symbol, sheet, true)
                } else {
                    self.symbol_text(screen, symbol, &field.text.text, sheet, depth + 1)
                };
                return true;
            }
        }
        if SIM_FIELDS.contains(&token.as_str()) {
            token.clear();
            return true;
        }
        let footprint = || {
            let text = symbol.fields.iter().find(|f| f.id == FieldId::Footprint).map_or("", |f| f.text.text.as_str());
            self.symbol_text(screen, symbol, text, sheet, depth + 1)
        };
        let flag = |set: bool, message: &str| if set { message.to_string() } else { String::new() };
        let value = match token.as_str() {
            "FOOTPRINT_LIBRARY" => footprint().split(':').next().unwrap_or_default().to_string(),
            "FOOTPRINT_NAME" => footprint().split(':').nth(1).unwrap_or_default().to_string(),
            "UNIT" => self.sub_reference(screen, symbol, self.unit_selection(symbol, sheet), true),
            "SHORT_REFERENCE" => self.symbol_ref(screen, symbol, sheet, false),
            "SYMBOL_LIBRARY" => symbol.lib_id.lib_nickname.clone(),
            "SYMBOL_NAME" => symbol.lib_id.item_name.clone(),
            "SYMBOL_DESCRIPTION" => self
                .lib_symbol(screen, symbol)
                .and_then(|lib| lib.field(FieldId::Description))
                .map_or(String::new(), |f| self.path_text(&f.text.text, sheet, depth + 1)),
            "SYMBOL_KEYWORDS" => self.lib_symbol(screen, symbol).map_or(String::new(), |lib| lib.keywords.clone()),
            "EXCLUDE_FROM_BOM" => flag(self.symbol_flag(symbol, sheet, Attribute::ExcludedFromBom), "Excluded from BOM"),
            "EXCLUDE_FROM_BOARD" => flag(self.symbol_flag(symbol, sheet, Attribute::ExcludedFromBoard), "Excluded from board"),
            "EXCLUDE_FROM_SIM" => flag(self.symbol_flag(symbol, sheet, Attribute::ExcludedFromSim), "Excluded from simulation"),
            "DNP" => flag(self.symbol_flag(symbol, sheet, Attribute::Dnp), "DNP"),
            _ => return self.resolve_path_var(sheet, token, depth + 1),
        };
        *token = value;
        true
    }

    /// `aPath->GetDNP( variant ) || ResolveDNP( aPath, variant )` and the exclusions, for the current variant.
    fn symbol_flag(&self, symbol: &Symbol, sheet: usize, attribute: Attribute) -> bool {
        let variant = self.schematic.variants.get_current_variant();
        self.path_flag(sheet, attribute) || symbol.get_attribute(attribute, Some(&self.sheets[sheet].path), variant)
    }

    /// `SCH_SHEET_PATH::GetDNP( variant )` and the exclusions, for the current variant.
    fn path_flag(&self, sheet: usize, attribute: Attribute) -> bool {
        let variant = self.schematic.variants.get_current_variant();
        if !variant.is_empty() {
            return self.schematic.sheet_path_attribute(&self.sheets[sheet].path, attribute, variant);
        }
        match attribute {
            Attribute::Dnp => self.dnp(sheet),
            Attribute::ExcludedFromBom => self.excluded_from_bom(sheet),
            Attribute::ExcludedFromSim => self.excluded_from_sim(sheet),
            Attribute::ExcludedFromBoard => self.excluded_from_board(sheet),
            Attribute::ExcludedFromPosFiles => false,
        }
    }

    /// The sheet's part of `SCH_SHEET::ResolveTextVar`: its own flag joins the path's, because the sheet looks its
    /// instance up by its own path and finds none.
    fn sheet_flag(&self, sheet: usize, attribute: Attribute) -> bool {
        self.path_flag(sheet, attribute) || self.last_sheet(sheet).is_some_and(|item| item.get_attribute(attribute, None, ""))
    }

    /// `SCH_SHEET::ResolveTextVar` for the last sheet of a path, then its ancestors, then `SCHEMATIC::ResolveTextVar`.
    pub fn resolve_path_var(&self, sheet: usize, token: &mut String, depth: i32) -> bool {
        let mut level = sheet;
        loop {
            if self.resolve_sheet_var(level, token, depth) {
                return true;
            }
            match self.parent_sheet(level) {
                Some(parent) => level = parent,
                None => return self.resolve_schematic_var(token),
            }
        }
    }

    fn resolve_sheet_var(&self, sheet: usize, token: &mut String, depth: i32) -> bool {
        let fields: Vec<(String, String)> = match self.last_sheet(sheet) {
            Some(item) => item
                .fields
                .iter()
                .map(|f| (if f.id.is_mandatory() { f.id.canonical_name().to_uppercase() } else { f.display_name() }, f.text.text.clone()))
                .collect(),
            None => {
                let info = &self.sheets[sheet];
                let file = &self.schematic.screens[info.screen].file;
                let file_name = file.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                vec![("SHEETNAME".to_string(), self.top_names.get(info.top).cloned().unwrap_or_default()), ("SHEETFILE".to_string(), file_name)]
            }
        };
        if let Some((_, text)) = fields.iter().find(|(name, _)| name == token) {
            *token = self.path_text(text, sheet, depth + 1);
            return true;
        }
        if self.resolve_title_block_var(self.sheets[sheet].screen, token) {
            return true;
        }
        let flag = |set: bool, message: &str| if set { message.to_string() } else { String::new() };
        let value = match token.as_str() {
            "#" => self.sheets[sheet].page_number.clone(),
            "##" => self.sheets.len().to_string(),
            "SHEETPATH" => self.path_human_readable(sheet, false, false),
            "EXCLUDE_FROM_BOM" => flag(self.sheet_flag(sheet, Attribute::ExcludedFromBom), "Excluded from BOM"),
            "EXCLUDE_FROM_BOARD" => flag(self.sheet_flag(sheet, Attribute::ExcludedFromBoard), "Excluded from board"),
            "EXCLUDE_FROM_SIM" => flag(self.sheet_flag(sheet, Attribute::ExcludedFromSim), "Excluded from simulation"),
            "DNP" => flag(self.sheet_flag(sheet, Attribute::Dnp), "DNP"),
            _ => return false,
        };
        *token = value;
        true
    }

    /// `SCHEMATIC::ResolveTextVar` for the tokens that no sheet of the path resolves.
    fn resolve_schematic_var(&self, token: &mut String) -> bool {
        let root = &self.schematic.screens[self.schematic.top_levels[0].screen].file;
        let value = match token.as_str() {
            "FILENAME" => root.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()),
            "FILEPATH" => root.to_string_lossy().into_owned(),
            "PROJECTNAME" => self.schematic.project_name.clone(),
            "VARIANTNAME" | "VARIANT" => self.schematic.variants.current.clone(),
            "VARIANT_DESC" => self.schematic.variants.get_variant_description(&self.schematic.variants.current).to_string(),
            _ => return self.resolve_project_var(token),
        };
        *token = value;
        true
    }

    /// `TITLE_BLOCK::TextVarResolver` without the current date and time.
    fn resolve_title_block_var(&self, screen: usize, token: &mut String) -> bool {
        let block = &self.screen(screen).title_block;
        let value = match token.as_str() {
            "ISSUE_DATE" => &block.date,
            "REVISION" => &block.revision,
            "TITLE" => &block.title,
            "COMPANY" => &block.company,
            _ => match token.strip_prefix("COMMENT").and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=9).contains(n)) {
                Some(n) if token.len() == "COMMENT".len() + 1 => &block.comments[n - 1],
                _ => return false,
            },
        };
        let expanded = self.project_text(value);
        if expanded == format!("${{{token}}}") {
            return false;
        }
        *token = expanded;
        true
    }

    /// `PROJECT::TextVarResolver` without the current date and time and the VCS tokens.
    fn resolve_project_var(&self, token: &mut String) -> bool {
        if token == "PROJECTNAME" {
            *token = self.schematic.project_name.clone();
            return true;
        }
        match self.text_vars.get(token.as_str()) {
            Some(value) => {
                *token = value.clone();
                true
            }
            None => false,
        }
    }
}
