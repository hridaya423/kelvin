// Port of KiCad 10.0.8 eeschema/sch_symbol.cpp (ResolveTextVar, GetRef, SubReference, GetUnitSelection, GetDNP),
// eeschema/sch_sheet.cpp (ResolveTextVar), eeschema/schematic.cpp (ResolveTextVar, GetOperatingPoint),
// eeschema/sch_label.cpp (ResolveTextVar, getElectricalTypeLabel), eeschema/sch_field.cpp (GetShownText),
// eeschema/sch_item.cpp (ResolveText), eeschema/sch_sheet_path.cpp (PathHumanReadable) and common/title_block.cpp
// (TextVarResolver).

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::font::strings::{ExpandFlags, expand_text_vars, resolve_text_vars, restore_escaped_markers, unescape_string};
use crate::sch::common::KiidPath;
use crate::sch::field::{Field, FieldId, SHEET_MANDATORY_FIELDS};
use crate::sch::label::{Label, LabelKind, LabelShape};
use crate::sch::lib_symbol::LibSymbol;
use crate::sch::netlist::spice::{convert_to_spice_markup, model_pin_numbers};
use crate::sch::operating_point::{SimProject, operating_point_pin, shown_operating_point};
use crate::sch::screen::{SchItem, TitleBlock};
use crate::sch::sheet::Sheet;
use crate::sch::symbol::Symbol;
use crate::sim::lib_mgr::SymbolModelInput;
use crate::sim::model::SimField;

use super::PlotContext;
use super::xref::Attribute;

/// The project values that text variables read.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectInfo {
    pub name: String,
    pub text_vars: BTreeMap<String, String>,
    /// The root schematic file, as `SCHEMATIC::GetFileName` gives it.
    pub root_file: PathBuf,
    pub subpart_id_separator: u32,
    pub subpart_first_id: u32,
    /// The name of each top-level sheet, by `Schematic::top_levels` index, as `LoadSchematic` sets it.
    pub top_level_names: Vec<String>,
}

impl Default for ProjectInfo {
    fn default() -> ProjectInfo {
        ProjectInfo {
            name: String::new(),
            text_vars: BTreeMap::new(),
            root_file: PathBuf::new(),
            subpart_id_separator: 0,
            subpart_first_id: 'A' as u32,
            top_level_names: Vec::new(),
        }
    }
}

/// The item that owns a field, for its text resolution and placement.
#[derive(Clone, Copy)]
pub enum FieldOwner<'a> {
    Symbol(&'a Symbol),
    LibSymbol(&'a LibSymbol),
    Sheet(&'a Sheet),
    Label(&'a Label),
}

/// `ADVANCED_CFG::m_ResolveTextRecursionDepth`.
const RESOLVE_TEXT_RECURSION_DEPTH: i32 = 6;

fn has_text_vars(text: &str) -> bool {
    text.contains("${") || text.contains("@{")
}

/// `^OP(.([0-9])?([a-zA-Z]*))?$`, the operating point token of `SCH_LABEL_BASE::ResolveTextVar`.
fn is_label_operating_point(token: &str) -> bool {
    let Some(rest) = token.strip_prefix("OP") else { return false };
    let mut chars = rest.chars();
    if chars.next().is_none() {
        return true;
    }
    let rest = chars.as_str();
    let rest = rest.strip_prefix(|c: char| c.is_ascii_digit()).unwrap_or(rest);
    rest.chars().all(|c| c.is_ascii_alphabetic())
}

/// `SCHEMATIC::GetOperatingPoint` without simulation results.
fn operating_point(net_name: &str) -> String {
    let spice_net_name = convert_to_spice_markup(&net_name.to_lowercase());
    if spice_net_name == "gnd" || spice_net_name == "0" { String::new() } else { "--".to_string() }
}

/// `getElectricalTypeLabel`.
fn electrical_type_label(shape: LabelShape) -> &'static str {
    match shape {
        LabelShape::Input => "Input",
        LabelShape::Output => "Output",
        LabelShape::Bidi => "Bidirectional",
        LabelShape::TriState => "Tri-State",
        LabelShape::Unspecified => "Passive",
        LabelShape::Dot | LabelShape::Round | LabelShape::Diamond | LabelShape::Rectangle => "???",
    }
}

/// `LIB_SYMBOL::LetterSubReference`.
pub fn letter_sub_reference(mut unit: i32, initial: u32) -> String {
    let mut suffix = String::new();
    loop {
        let u = (unit - 1) % 26;
        suffix.insert(0, char::from_u32(initial.wrapping_add(u as u32)).unwrap_or('?'));
        unit = (unit - u) / 26;
        if unit <= 0 {
            break;
        }
    }
    suffix
}

/// `TITLE_BLOCK::TextVarResolver` without the clock tokens.
fn title_block_var(title_block: &TitleBlock, token: &mut String, project: &ProjectInfo) -> bool {
    let original = token.clone();
    let value = match token.as_str() {
        "ISSUE_DATE" => title_block.date.clone(),
        "REVISION" => title_block.revision.clone(),
        "TITLE" => title_block.title.clone(),
        "COMPANY" => title_block.company.clone(),
        t if t.len() == 8 && t.starts_with("COMMENT") && ('1'..='9').contains(&t.as_bytes()[7].into()) => {
            title_block.comments[(t.as_bytes()[7] - b'1') as usize].clone()
        }
        _ => return false,
    };
    let resolver = |token: &mut String| project_var(project, token);
    *token = expand_text_vars(&value, Some(&resolver), ExpandFlags::default(), 0);
    *token != format!("${{{original}}}")
}

/// `PROJECT::TextVarResolver` without the clock and VCS tokens.
pub(super) fn project_var(project: &ProjectInfo, token: &mut String) -> bool {
    if token == "PROJECTNAME" {
        *token = project.name.clone();
        return true;
    }
    if let Some(value) = project.text_vars.get(token.as_str()) {
        *token = value.clone();
        return true;
    }
    false
}

impl PlotContext<'_> {
    /// The screen of the sheet path made of the first `len` entries of the current path.
    pub(super) fn prefix_entry(&self, len: usize) -> Option<&crate::sch::hierarchy::SheetPath> {
        let path = &self.sheet().path.0[..len];
        self.schematic.hierarchy.iter().find(|entry| entry.path.0 == path)
    }

    /// The hierarchy index of the current path extended by the sheet `uuid`.
    pub(super) fn child_sheet_index(&self, uuid: crate::kiid::Kiid) -> Option<usize> {
        let path = &self.sheet().path.0;
        self.schematic
            .hierarchy
            .iter()
            .position(|entry| entry.path.0.len() == path.len() + 1 && entry.path.0.starts_with(path) && entry.path.0[path.len()] == uuid)
    }

    /// The page number of the current path extended by the sheet `uuid`.
    pub(super) fn child_page_number(&self, uuid: crate::kiid::Kiid) -> String {
        self.child_sheet_index(uuid).map(|index| self.schematic.hierarchy[index].page_number.clone()).unwrap_or_default()
    }

    /// The `SCH_SHEET` that is the last entry of the prefix; `None` for a top-level sheet.
    pub(super) fn prefix_sheet(&self, len: usize) -> Option<&Sheet> {
        if len < 2 {
            return None;
        }
        let parent = self.prefix_entry(len - 1)?;
        let uuid = self.sheet().path.0[len - 1];
        self.schematic.screens[parent.screen].screen.sheets().find(|sheet| sheet.uuid == uuid)
    }

    /// `SCH_SHEET_PATH::PathHumanReadable()` of the current path: the short root name, and the top-level sheet's name
    /// when the schematic has more than one.
    pub fn path_human_readable(&self) -> String {
        let first = if self.schematic.top_levels.len() > 1 { 1 } else { 2 };
        let mut s = String::from("/");
        for len in first..=self.sheet().path.0.len() {
            s.push_str(&unescape_string(&self.sheet_name(len)));
            s.push('/');
        }
        s
    }

    /// `SCH_SHEET::ResolveTextVar` for the sheet that ends the path prefix of length `len`.
    fn sheet_var(&self, len: usize, token: &mut String, depth: i32) -> bool {
        if token.contains(':') && self.resolve_cross_reference(token, depth + 1) {
            return true;
        }
        if let Some(sheet) = self.prefix_sheet(len) {
            for field in &sheet.fields {
                let name = if field.id.is_mandatory() { field.id.canonical_name().to_uppercase() } else { field.name.clone() };
                if *token == name {
                    *token = self.field_shown_text(field, FieldOwner::Sheet(sheet), false, depth + 1);
                    return true;
                }
            }
        }
        if let Some(entry) = self.prefix_entry(len)
            && title_block_var(&self.schematic.screens[entry.screen].screen.title_block, token, self.project)
        {
            return true;
        }
        match token.as_str() {
            "#" => {
                *token = self.prefix_entry(len).map(|entry| entry.page_number.clone()).unwrap_or_default();
                return true;
            }
            "##" => {
                *token = self.schematic.hierarchy.len().to_string();
                return true;
            }
            "SHEETPATH" => {
                *token = self.path_human_readable();
                return true;
            }
            _ => {}
        }
        if let Some(attribute) = Attribute::of_token(token) {
            *token = attribute.shown(self.sheet_attribute(attribute, len));
            return true;
        }
        if len >= 2 { self.sheet_var(len - 1, token, depth + 1) } else { self.schematic_var(token) }
    }

    /// `SCHEMATIC::ResolveTextVar` for the current path.
    fn schematic_var(&self, token: &mut String) -> bool {
        let value = match token.as_str() {
            "#" => self.sheet().page_number.clone(),
            "##" => self.schematic.hierarchy.len().to_string(),
            "SHEETPATH" => self.path_human_readable(),
            "SHEETNAME" => self.sheet_name(self.sheet().path.0.len()),
            "FILENAME" => self.project.root_file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            "FILEPATH" => self.project.root_file.to_string_lossy().into_owned(),
            "PROJECTNAME" => self.project.name.clone(),
            "VARIANTNAME" | "VARIANT" => self.variant().to_string(),
            "VARIANT_DESC" => self.schematic.variants.get_variant_description(self.variant()).to_string(),
            _ => {
                if title_block_var(&self.screen().title_block, token, self.project) {
                    return true;
                }
                return project_var(self.project, token);
            }
        };
        *token = value;
        true
    }

    /// `SCH_SHEET::GetName` of the sheet that ends the path prefix of length `len`.
    pub fn sheet_name(&self, len: usize) -> String {
        if let Some(sheet) = self.prefix_sheet(len) {
            return sheet.name().to_string();
        }
        let top = self.sheet().path.0.first().and_then(|uuid| self.schematic.top_levels.iter().position(|top| top.uuid == *uuid));
        top.and_then(|index| self.project.top_level_names.get(index)).cloned().unwrap_or_default()
    }

    /// `SCHEMATIC::ResolveTextVar( &CurrentSheet(), token, 0 )`.
    pub fn schematic_text_var(&self, token: &str) -> Option<String> {
        let mut token = token.to_string();
        self.schematic_var(&mut token).then_some(token)
    }

    /// `ExpandTextVars( aSource, &Project() )`.
    pub fn expand_project_text(&self, text: &str) -> String {
        let resolver = |token: &mut String| project_var(self.project, token);
        expand_text_vars(text, Some(&resolver), ExpandFlags::default(), 0)
    }

    /// The text variables of an item on the current sheet: `SCH_SHEET::ResolveTextVar` of `aPath->Last()`.
    pub fn resolve_sheet_token(&self, token: &mut String, depth: i32) -> bool {
        self.sheet_var(self.sheet().path.0.len(), token, depth)
    }

    pub fn lib_symbol(&self, symbol: &Symbol) -> Option<&LibSymbol> {
        self.screen().lib_symbols.get(&symbol.sch_symbol_library_name())
    }

    fn instance_path(&self) -> &KiidPath {
        &self.sheet().path
    }

    /// `SCH_SYMBOL::GetUnitSelection`, which `UpdateAllScreenReferences` copies into `m_unit`.
    pub fn symbol_unit(&self, symbol: &Symbol) -> i32 {
        symbol.instance(self.instance_path()).map(|instance| instance.unit).unwrap_or(symbol.unit)
    }

    /// `SCH_SYMBOL::SubReference`.
    pub fn sub_reference(&self, symbol: &Symbol, unit: i32, add_separator: bool) -> String {
        if let Some(name) = self.lib_symbol(symbol).and_then(|lib| lib.unit_display_names.get(&unit)).filter(|name| !name.is_empty()) {
            let mut sub = String::new();
            if self.project.subpart_id_separator != 0 && add_separator {
                sub.push(char::from_u32(self.project.subpart_id_separator).unwrap_or('?'));
            }
            sub.push_str(name);
            return sub;
        }
        if unit < 1 {
            return String::new();
        }
        let mut sub = String::new();
        if self.project.subpart_id_separator != 0 && add_separator {
            sub.push(char::from_u32(self.project.subpart_id_separator).unwrap_or('?'));
        }
        let first = self.project.subpart_first_id;
        if (b'0' as u32..=b'9' as u32).contains(&first) {
            sub.push_str(&unit.to_string());
        } else {
            sub.push_str(&letter_sub_reference(unit, first));
        }
        sub
    }

    /// `SCH_SYMBOL::GetRef`.
    pub fn symbol_ref(&self, symbol: &Symbol, include_unit: bool) -> String {
        let (mut reference, mut sub) = (String::new(), String::new());
        if let Some(instance) = symbol.instance(self.instance_path()) {
            reference = instance.reference.clone();
            sub = self.sub_reference(symbol, instance.unit, true);
        }
        let field_text = &symbol.fields.iter().find(|f| f.id == FieldId::Reference).map(|f| f.text.text.clone()).unwrap_or_default();
        if reference.is_empty() && !field_text.is_empty() {
            reference = field_text.clone();
        }
        if reference.is_empty() {
            reference = format!("{}?", symbol.prefix);
        }
        if include_unit && self.lib_symbol(symbol).is_some_and(|lib| lib.unit_count > 1) {
            reference.push_str(&sub);
        }
        reference
    }

    fn symbol_variant<'s>(&self, symbol: &'s Symbol) -> Option<&'s crate::sch::symbol::Variant> {
        if self.variant().is_empty() {
            return None;
        }
        symbol.instance(self.instance_path()).and_then(|instance| instance.variants.get(self.variant()))
    }

    /// `SCH_SYMBOL::GetDNP` for the current sheet and variant.
    pub fn symbol_dnp(&self, symbol: &Symbol) -> bool {
        self.symbol_variant(symbol).map(|variant| variant.dnp).unwrap_or(symbol.dnp)
    }

    /// The operating point token of `SCH_SYMBOL::ResolveTextVar`, whose pin group is `pin`.
    fn symbol_operating_point(&self, symbol: &Symbol, pin: &str, depth: i32) -> String {
        let dir = self.project.root_file.parent().filter(|dir| !dir.as_os_str().is_empty());
        let project = SimProject { dir, text_vars: &self.project.text_vars };
        let resolve = |text: &str, depth: i32| {
            let resolver = |token: &mut String| self.resolve_symbol_token(symbol, token, depth + 1);
            self.resolve_text(&unescape_string(text), &resolver, depth)
        };
        shown_operating_point(symbol, pin, || self.symbol_model_input(symbol, depth + 1), Some(&resolve), depth, &project)
    }

    /// The input of `SIM_LIB_MGR::CreateModel( aSheetPath, aSymbol, ... )` for the current sheet.
    fn symbol_model_input<'s>(&self, symbol: &'s Symbol, depth: i32) -> SymbolModelInput<'s> {
        let fields = symbol
            .ordered_fields()
            .into_iter()
            .filter_map(|field| {
                let name = field.display_name();
                if field.id == FieldId::Reference {
                    Some(SimField::new(&name, &self.symbol_ref(symbol, false)))
                } else if field.id == FieldId::Value || name.starts_with("Sim.") {
                    Some(SimField::new(&name, &self.field_shown_text(field, FieldOwner::Symbol(symbol), false, depth)))
                } else {
                    None
                }
            })
            .collect();
        let (unit_pin_numbers, lib_pin_numbers) = self
            .lib_symbol(symbol)
            .map_or((Vec::new(), Vec::new()), |lib| model_pin_numbers(symbol, lib, self.symbol_unit(symbol)));
        SymbolModelInput { fields, prefix: &symbol.prefix, unit_pin_numbers, lib_pin_numbers }
    }

    /// `SCH_SYMBOL::ResolveTextVar( aPath, token, aDepth )`.
    pub fn resolve_symbol_token(&self, symbol: &Symbol, token: &mut String, depth: i32) -> bool {
        self.resolve_symbol_token_in_variant(symbol, token, "", depth)
    }

    /// `SCH_SYMBOL::ResolveTextVar( aPath, token, aVariantName, aDepth )`; an empty `variant_name` is the current
    /// variant.
    pub(super) fn resolve_symbol_token_in_variant(&self, symbol: &Symbol, token: &mut String, variant_name: &str, depth: i32) -> bool {
        if let Some(pin) = operating_point_pin(token) {
            *token = self.symbol_operating_point(symbol, pin, depth);
            return true;
        }
        if token.contains(':') && self.resolve_cross_reference(token, depth + 1) {
            return true;
        }
        let field_variant = if variant_name.is_empty() {
            self.symbol_variant(symbol)
        } else {
            symbol.instance(self.instance_path()).and_then(|instance| instance.variants.get(variant_name))
        };
        for field in &symbol.fields {
            let name = if field.id.is_mandatory() { field.id.canonical_name() } else { field.name.clone() };
            let text_token: String = field.text.text.chars().filter(|c| *c != ' ').collect();
            if text_token.eq_ignore_ascii_case(&format!("${{{name}}}")) {
                return true;
            }
            if token.eq_ignore_ascii_case(&name) {
                *token = if field.id == FieldId::Reference {
                    self.symbol_ref(symbol, true)
                } else if let Some(value) = field_variant.and_then(|variant| variant.fields.get(&name)) {
                    value.clone()
                } else {
                    self.field_shown_text(field, FieldOwner::Symbol(symbol), false, depth + 1)
                };
                return true;
            }
        }
        if matches!(token.as_str(), "SIM.DEVICE" | "SIM.TYPE" | "SIM.PINS" | "SIM.PARAMS" | "SIM.LIBRARY" | "SIM.NAME") {
            token.clear();
            return true;
        }
        if self.settings.template_field_names.iter().any(|name| token == name || *token == name.to_uppercase()) {
            token.clear();
            return true;
        }
        let footprint = || {
            symbol.fields.iter().find(|f| f.id == FieldId::Footprint).map(|f| unescape_string(&f.text.text)).unwrap_or_default()
        };
        let value = match token.as_str() {
            "FOOTPRINT_LIBRARY" => footprint().split(':').next().unwrap_or("").to_string(),
            "FOOTPRINT_NAME" => {
                let footprint = footprint();
                let parts: Vec<&str> = footprint.split(':').collect();
                if parts.len() > 1 { parts[1].to_string() } else { String::new() }
            }
            "UNIT" => self.sub_reference(symbol, self.symbol_unit(symbol), true),
            "SHORT_REFERENCE" => self.symbol_ref(symbol, false),
            "SYMBOL_LIBRARY" => symbol.lib_id.lib_nickname.clone(),
            "SYMBOL_NAME" => symbol.lib_id.item_name.clone(),
            "SYMBOL_DESCRIPTION" => self
                .lib_symbol(symbol)
                .and_then(|lib| lib.field(FieldId::Description))
                .map(|f| unescape_string(&f.text.text))
                .unwrap_or_default(),
            "SYMBOL_KEYWORDS" => self.lib_symbol(symbol).map(|lib| lib.keywords.clone()).unwrap_or_default(),
            other => {
                if let Some(attribute) = Attribute::of_token(other) {
                    let variant = if variant_name.is_empty() { self.variant() } else { variant_name };
                    attribute.shown(self.symbol_attribute(symbol, attribute, variant))
                } else if let Some(value) = self.pin_function(symbol, other) {
                    value
                } else {
                    return self.resolve_sheet_token(token, depth + 1);
                }
            }
        };
        *token = value;
        true
    }

    /// `SCH_GLOBALLABEL::ResolveTextVar` and `SCH_LABEL_BASE::ResolveTextVar`.
    pub fn resolve_label_token(&self, label: &Label, token: &mut String, depth: i32) -> bool {
        if label.kind == LabelKind::Global && token == "INTERSHEET_REFS" {
            *token = self.intersheet_refs(label, depth);
            return true;
        }
        let connection = self.net(label.uuid).filter(|info| info.net.is_some());
        if is_label_operating_point(token) {
            *token = connection.and_then(|info| info.net.as_deref()).map_or_else(|| "?".to_string(), operating_point);
            return true;
        }
        if token.contains(':') && self.resolve_cross_reference(token, depth + 1) {
            return true;
        }
        if matches!(label.kind, LabelKind::Global | LabelKind::Hierarchical) && token == "CONNECTION_TYPE" {
            *token = electrical_type_label(label.shape).to_string();
            return true;
        }
        let net_value = match token.as_str() {
            "SHORT_NET_NAME" => Some(connection.map(|info| info.local_name.clone())),
            "NET_NAME" => Some(connection.and_then(|info| info.net.clone())),
            "NET_CLASS" => Some(connection.map(|info| info.net_class_name.clone())),
            _ => None,
        };
        if let Some(value) = net_value {
            *token = value.unwrap_or_default();
            return true;
        }
        if label.kind == LabelKind::Directive
            && let Some(attribute) = Attribute::of_token(token)
        {
            *token = attribute.shown(self.directive_attribute(label, attribute));
            return true;
        }
        for field in &label.fields {
            if *token == field.name {
                *token = self.field_shown_text(field, FieldOwner::Label(label), false, depth + 1);
                return true;
            }
        }
        self.resolve_sheet_token(token, depth + 1)
    }

    /// The `INTERSHEET_REFS` value of `SCH_GLOBALLABEL::ResolveTextVar`.
    fn intersheet_refs(&self, label: &Label, depth: i32) -> String {
        let settings = self.settings;
        let pages = if !has_text_vars(&label.text.text) || depth < RESOLVE_TEXT_RECURSION_DEPTH {
            self.page_refs.get(&super::label::label_shown_text_at(label, self, depth))
        } else {
            None
        };
        let refs = match pages {
            None => "?".to_string(),
            Some(pages) => {
                let current = self.sheet().virtual_page_number;
                let own_page = settings.intersheet_refs_list_own_page;
                let numbers: Vec<String> =
                    pages.iter().filter(|&&page| own_page || page != current).map(|&page| self.sheet_page(page)).collect();
                if settings.intersheet_refs_format_short && numbers.len() > 2 {
                    format!("{}..{}", numbers[0], numbers[numbers.len() - 1])
                } else {
                    numbers.join(",")
                }
            }
        };
        format!("{}{refs}{}", settings.intersheet_refs_prefix, settings.intersheet_refs_suffix)
    }

    /// The page numbers of `SCH_LABEL_BASE::GetIntersheetRefs`.
    pub fn intersheet_ref_pages(&self, label: &Label) -> Vec<String> {
        let Some(pages) = self.page_refs.get(&super::label::label_shown_text(label, self)) else { return Vec::new() };
        let current = self.sheet().virtual_page_number;
        let own_page = self.settings.intersheet_refs_list_own_page;
        pages.iter().filter(|&&page| own_page || page != current).map(|&page| self.sheet_page(page)).collect()
    }

    /// `SCHEMATIC::GetVirtualPageToSheetPagesMap()[ virtual_page ]`.
    fn sheet_page(&self, virtual_page: usize) -> String {
        let sheet = self.schematic.hierarchy.iter().find(|sheet| sheet.virtual_page_number == virtual_page);
        sheet.map(|sheet| sheet.page_number.clone()).unwrap_or_default()
    }

    /// `LIB_SYMBOL::ResolveTextVar`: the symbol's fields by name.
    pub fn resolve_lib_symbol_token(&self, symbol: &LibSymbol, token: &mut String, depth: i32) -> bool {
        for field in &symbol.fields {
            if token.eq_ignore_ascii_case(&field.display_name()) {
                *token = self.field_shown_text(field, FieldOwner::LibSymbol(symbol), false, depth + 1);
                return true;
            }
        }
        false
    }

    /// `ResolveTextVars` with a resolver.
    pub fn resolve_text(&self, text: &str, resolver: &dyn Fn(&mut String) -> bool, depth: i32) -> String {
        let mut depth = depth;
        resolve_text_vars(text, Some(resolver), &mut depth)
    }

    /// `SCH_FIELD::getUnescapedText`.
    fn field_unescaped_text(&self, field: &Field, owner: FieldOwner) -> String {
        let text = unescape_string(&field.text.text);
        if let FieldOwner::Symbol(symbol) = owner {
            if field.id == FieldId::Reference {
                return self.symbol_ref(symbol, true);
            }
            if let Some(value) = self.symbol_variant(symbol).and_then(|variant| variant.fields.get(&field.display_name())) {
                return value.clone();
            }
        }
        text
    }

    /// `SCH_FIELD::GetShownText( aPath, aAllowExtraText, aDepth, variant )`.
    pub fn field_shown_text(&self, field: &Field, owner: FieldOwner, allow_extra_text: bool, depth: i32) -> String {
        let mut text = self.field_unescaped_text(field, owner);
        if field.show_name && allow_extra_text {
            text = format!("{}: {text}", field.display_name());
        }
        if has_text_vars(&text) {
            let resolver = |token: &mut String| -> bool {
                match owner {
                    FieldOwner::Symbol(symbol) => self.resolve_symbol_token(symbol, token, depth + 1),
                    FieldOwner::LibSymbol(symbol) => self.resolve_lib_symbol_token(symbol, token, depth + 1),
                    FieldOwner::Sheet(_) => self.resolve_sheet_token(token, depth + 1),
                    FieldOwner::Label(label) => self.resolve_label_token(label, token, depth + 1),
                }
            };
            text = self.resolve_text(&text, &resolver, depth);
        }
        if field.id == FieldId::SheetFilename && allow_extra_text && !field.show_name {
            text = format!("File: {text}");
        }
        restore_escaped_markers(&text)
    }

    /// `SCH_TEXT::GetShownText`: for text in a symbol, `parent` resolves first.
    pub fn text_shown_text(&self, raw: &str, parent: Option<&Symbol>) -> String {
        let mut text = unescape_string(raw);
        if has_text_vars(&text) {
            let resolver = |token: &mut String| -> bool {
                if let Some(symbol) = parent
                    && self.resolve_symbol_token(symbol, token, 1)
                {
                    return true;
                }
                self.resolve_sheet_token(token, 1)
            };
            text = self.resolve_text(&text, &resolver, 0);
        }
        restore_escaped_markers(&text)
    }

    /// `SCH_TEXT::GetShownText` while the parser loads. The current sheet is then the unnamed top-level sheet of
    /// `SCHEMATIC::CreateDefaultScreens`: its name and file fields and the title block of its screen are empty.
    pub fn text_shown_text_while_loading(&self, raw: &str) -> String {
        let mut text = unescape_string(raw);
        if has_text_vars(&text) {
            let resolver = |token: &mut String| -> bool {
                if SHEET_MANDATORY_FIELDS.iter().any(|id| *token == id.canonical_name().to_uppercase()) {
                    token.clear();
                    return true;
                }
                title_block_var(&TitleBlock::default(), token, self.project)
            };
            text = self.resolve_text(&text, &resolver, 0);
        }
        restore_escaped_markers(&text)
    }

    /// `SCH_TEXT::GetShownText` of a text whose parent is a library symbol outside a schematic.
    pub fn lib_text_shown_text(&self, raw: &str, lib: &LibSymbol) -> String {
        let mut text = unescape_string(raw);
        if has_text_vars(&text) {
            let resolver = |token: &mut String| -> bool { self.resolve_lib_symbol_token(lib, token, 1) };
            text = self.resolve_text(&text, &resolver, 0);
        }
        restore_escaped_markers(&text)
    }

    /// The symbol items on the current screen.
    pub fn symbols(&self) -> impl Iterator<Item = &Symbol> {
        self.screen().items.iter().filter_map(|item| if let SchItem::Symbol(symbol) = item { Some(symbol) } else { None })
    }
}
