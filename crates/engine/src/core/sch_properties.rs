// Port of KiCad 10.0.8 eeschema/tools/sch_edit_tool.cpp (SetAttribute, editFieldText, EditPageNumber for a
// selected sheet), with SCH_SHEET_PATH::SetPageNumber (eeschema/sch_sheet_path.cpp), CollectOtherUnits
// (eeschema/sch_collectors.cpp), SCH_SYMBOL::IsAnnotated, SetFieldText and SetRef (eeschema/sch_symbol.cpp), the
// attribute getters and setters of SCH_SYMBOL, SCH_SHEET and SCH_RULE_AREA for the default variant,
// DIALOG_FIELD_PROPERTIES::UpdateField (eeschema/dialogs/dialog_field_properties.cpp), SCHEMATIC::ConvertRefsToKIIDs
// (eeschema/schematic.cpp), and the path test of ConvertPathToFileUri (common/string_utils.cpp).

use crate::kiid::Kiid;
use crate::sch::annotate::{Reference, SymbolFilter, set_ref, sheet_symbols, symbol_ref};
use crate::sch::bounding_box::{field_drawn_pos, field_text_pos};
use crate::sch::connectivity::design::Design as TextResolver;
use crate::sch::field::{Field, FieldId, FieldParent};
use crate::sch::hierarchy::SheetPath;
use crate::sch::label::LabelKind;
use crate::sch::screen::SchItem;
use crate::sch::sheet::SheetInstance;
use crate::sch::symbol::Symbol;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{Design, DocId, Item};
use super::{CommandError, sch_create, sch_edit};

const ATTRIBUTES: &[&str] = &["dnp", "exclude_from_bom", "exclude_from_board", "exclude_from_sim", "exclude_from_pos_files"];

pub(super) const ITEM_SET_ATTRIBUTE: CommandDef = CommandDef {
    name: "item.set_attribute",
    title: "Set an attribute",
    description: "Sets or clears do-not-populate or an exclusion on symbols, sheets, and rule areas, as KiCad's \
                  attribute toggles do. The other units of an annotated symbol follow it on every sheet. Without a \
                  value, the attribute is set when one of the items lacks it, and cleared otherwise. The exclusion \
                  from position files takes symbols only. Variants are not edited: the attribute is the default one.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The symbols, sheets, and rule areas.").required(),
        ArgDef::new("attribute", ArgKind::Text, "The attribute.").values(ATTRIBUTES).required(),
        ArgDef::new("value", ArgKind::Bool, "true sets the attribute and false clears it; without it, the toggle rule decides."),
    ],
    kicad_actions: &[
        "eeschema.EditorControl.setDNP",
        "eeschema.EditorControl.setExcludeFromBOM",
        "eeschema.EditorControl.setExcludeFromBoard",
        "eeschema.EditorControl.setExcludeFromSimulation",
        "eeschema.EditorControl.setExcludeFromPosFiles",
    ],
    run: item_set_attribute,
};

pub(super) const FIELD_SET: CommandDef = CommandDef {
    name: "field.set",
    title: "Edit a field",
    description: "Changes the text, the position, or the visibility of one field of a symbol, a sheet, or a label, as \
                  KiCad's field dialog does. A reference changes on the sheet path that the document is edited on. \
                  The value, footprint, and datasheet of an annotated symbol change on its other units as well. A \
                  moved field turns off the item's field autoplace; otherwise autoplaced fields are placed again. A \
                  reference to another symbol's field, ${REF:FIELD}, is stored by identifier. A text that looks like \
                  a file path is refused, and so is the sheet file field.",
    args: &[
        ArgDef::new("id", ArgKind::Id, "The symbol, sheet, or label.").required(),
        ArgDef::new("field", ArgKind::Text, "The field name: Reference, Value, Footprint, Datasheet, Description, Sheetname, or a user field.")
            .required(),
        ArgDef::new("text", ArgKind::Text, "The new text."),
        ArgDef::new("at", ArgKind::Point, "The new position of the field's text as drawn, in nanometres."),
        ArgDef::new("visible", ArgKind::Bool, "Whether the field shows."),
    ],
    kicad_actions: &["eeschema.InteractiveEdit.editReference", "eeschema.InteractiveEdit.editValue", "eeschema.InteractiveEdit.editFootprint"],
    run: field_set,
};

pub(super) const SHEET_SET_PAGE_NUMBER: CommandDef = CommandDef {
    name: "sheet.set_page_number",
    title: "Set a sheet's page number",
    description: "Sets the page number of a sheet under the sheet path that the document is edited on, as KiCad's page \
                  number dialog does for a selected sheet. A page number holds letters and digits only. The root \
                  sheet's page number is not set by this command.",
    args: &[
        ArgDef::new("id", ArgKind::Id, "The sheet.").required(),
        ArgDef::new("page", ArgKind::Text, "The new page number.").required(),
    ],
    kicad_actions: &["eeschema.EditorControl.editPageNumber"],
    run: sheet_set_page_number,
};

/// The sheet path that a screen is edited on: KiCad's current sheet, here the first path of the screen.
pub(super) fn current_sheet(design: &Design, doc: DocId) -> Option<&SheetPath> {
    let DocId::Screen(index) = doc else { return None };
    design.schematic().hierarchy.iter().find(|path| path.screen == index)
}

/// `SCH_SYMBOL::IsAnnotated`.
fn is_annotated(symbol: &Symbol, sheet: &SheetPath) -> bool {
    symbol.instance(&sheet.path).is_some_and(|instance| !instance.reference.is_empty() && !instance.reference.ends_with('?'))
}

/// `CollectOtherUnits` on every sheet of the hierarchy: the symbols with the reference and library identifier of
/// `symbol` and another unit, each with its screen.
pub(super) fn other_units(design: &Design, symbol: &Symbol, sheet: &SheetPath) -> Vec<(DocId, Kiid)> {
    let reference = symbol_ref(symbol, &sheet.path);
    let unit = symbol.instance(&sheet.path).map_or(symbol.unit, |instance| instance.unit);
    let schematic = design.schematic();
    let mut out = Vec::new();
    for path in &schematic.hierarchy {
        let mut symbols: Vec<Reference> = Vec::new();
        sheet_symbols(&mut symbols, schematic, path, SymbolFilter::All, false);
        for other in symbols {
            let Some(SchItem::Symbol(item)) = schematic.screens[other.screen].screen.items.iter().find(|item| item.uuid() == other.symbol)
            else {
                continue;
            };
            if other.reference == reference && item.lib_id == symbol.lib_id && other.unit != unit {
                out.push((DocId::Screen(other.screen), other.symbol));
            }
        }
    }
    out
}

fn flag<'a>(item: &'a mut SchItem, attribute: &str) -> Option<&'a mut bool> {
    match (item, attribute) {
        (SchItem::Symbol(symbol), "dnp") => Some(&mut symbol.dnp),
        (SchItem::Symbol(symbol), "exclude_from_bom") => Some(&mut symbol.excluded_from_bom),
        (SchItem::Symbol(symbol), "exclude_from_board") => Some(&mut symbol.excluded_from_board),
        (SchItem::Symbol(symbol), "exclude_from_sim") => Some(&mut symbol.excluded_from_sim),
        (SchItem::Symbol(symbol), "exclude_from_pos_files") => Some(&mut symbol.excluded_from_pos_files),
        (SchItem::Sheet(sheet), "dnp") => Some(&mut sheet.dnp),
        (SchItem::Sheet(sheet), "exclude_from_bom") => Some(&mut sheet.excluded_from_bom),
        (SchItem::Sheet(sheet), "exclude_from_board") => Some(&mut sheet.excluded_from_board),
        (SchItem::Sheet(sheet), "exclude_from_sim") => Some(&mut sheet.excluded_from_sim),
        (SchItem::RuleArea(area), "dnp") => Some(&mut area.dnp),
        (SchItem::RuleArea(area), "exclude_from_bom") => Some(&mut area.excluded_from_bom),
        (SchItem::RuleArea(area), "exclude_from_board") => Some(&mut area.excluded_from_board),
        (SchItem::RuleArea(area), "exclude_from_sim") => Some(&mut area.excluded_from_sim),
        _ => None,
    }
}

/// `SCH_EDIT_TOOL::SetAttribute`.
fn item_set_attribute(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let attribute = args.text("attribute");
    let design = commit.design();
    let mut collected: Vec<(DocId, Kiid)> = Vec::new();
    for &id in args.ids("ids") {
        let doc = commit.find(id)?;
        let item = match doc {
            DocId::Screen(_) => design.screen(doc).items.iter().find(|item| item.uuid() == id).cloned(),
            DocId::Board => None,
        };
        let Some(mut item) = item.filter(|item| matches!(item, SchItem::Symbol(_) | SchItem::Sheet(_) | SchItem::RuleArea(_))) else {
            return Err(CommandError::argument("ids", format!("{id} is not a schematic symbol, sheet, or rule area")));
        };
        if flag(&mut item, attribute).is_none() {
            return Err(CommandError::argument("ids", format!("{id} has no attribute {attribute}")));
        }
        collected.push((doc, id));
        if let SchItem::Symbol(symbol) = &item
            && let Some(sheet) = current_sheet(design, doc)
            && is_annotated(symbol, sheet)
        {
            collected.extend(other_units(design, symbol, sheet));
        }
    }
    let mut unique: Vec<(DocId, Kiid)> = Vec::new();
    for pair in collected {
        if !unique.contains(&pair) {
            unique.push(pair);
        }
    }
    let lacks = |&(doc, id): &(DocId, Kiid)| {
        let mut item = design.screen(doc).items.iter().find(|item| item.uuid() == id).cloned();
        item.as_mut().and_then(|item| flag(item, attribute).map(|value| !*value)).unwrap_or(false)
    };
    let new_state = args.opt_bool("value").unwrap_or_else(|| unique.iter().any(lacks));
    for (doc, id) in unique {
        commit.modify(doc, id, |item| {
            if let Item::Sch(item) = item
                && let Some(value) = flag(item, attribute)
            {
                *value = new_state;
            }
        })?;
    }
    Ok(())
}

/// `SCH_EDIT_TOOL::EditPageNumber` with a selected sheet: the dialog's `wxFILTER_ALPHANUMERIC`, then
/// `SCH_SHEET_PATH::SetPageNumber` on the current sheet path with the sheet appended.
fn sheet_set_page_number(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = args.id("id");
    let page = args.text("page");
    if let Some(bad) = page.chars().find(|c| !c.is_alphanumeric()) {
        return Err(CommandError::argument("page", format!("{bad:?} is not a letter or a digit")));
    }
    let doc = commit.find(id)?;
    let design = commit.design();
    let Some(SchItem::Sheet(sheet)) = (match doc {
        DocId::Screen(_) => design.screen(doc).items.iter().find(|item| item.uuid() == id),
        DocId::Board => None,
    }) else {
        return Err(CommandError::argument("id", format!("{id} is not a schematic sheet")));
    };
    let parent = current_sheet(design, doc).ok_or_else(|| CommandError::Refused("the document is on no sheet path".to_string()))?.path.clone();
    if sheet.page_number(&parent) == page {
        return Ok(());
    }
    let project_name = design.schematic().project_name.clone();
    commit.modify(doc, id, |item| {
        let Item::Sch(SchItem::Sheet(sheet)) = item else { return };
        if !sheet.instances.iter().any(|instance| instance.path == parent) {
            sheet.instances.push(SheetInstance { path: parent.clone(), page_number: String::new(), project_name, variants: Default::default() });
        }
        if let Some(instance) = sheet.instances.iter_mut().find(|instance| instance.path == parent) {
            instance.page_number = page.to_string();
        }
    })
}

/// `SCHEMATIC::ConvertRefsToKIIDs`: `${REF:FIELD}` becomes `${/sheet/path/symbol:FIELD}`, from the first symbol of the
/// hierarchy whose reference with its unit is `REF`. Escaped expressions stay as they are.
fn convert_refs_to_kiids(design: &Design, source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let len = chars.len();
    let mut out = String::new();
    let mut i = 0;
    while i < len {
        if chars[i] == '\\' && i + 2 < len && chars[i + 2] == '{' && (chars[i + 1] == '$' || chars[i + 1] == '@') {
            out.extend(&chars[i..i + 3]);
            i += 3;
            let mut depth = 1;
            while i < len && depth > 0 {
                if chars[i] == '{' {
                    depth += 1;
                } else if chars[i] == '}' {
                    depth -= 1;
                }
                out.push(chars[i]);
                i += 1;
            }
            continue;
        }
        if chars[i] == '$' && i + 1 < len && chars[i + 1] == '{' {
            let mut token = String::new();
            let mut is_cross_ref = false;
            let mut nesting = 0;
            i += 2;
            while i < len {
                if chars[i] == '{' && matches!(chars[i - 1], '_' | '^' | '~') {
                    nesting += 1;
                }
                if chars[i] == '}' {
                    nesting -= 1;
                    if nesting < 0 {
                        break;
                    }
                }
                if chars[i] == ':' {
                    is_cross_ref = true;
                }
                token.push(chars[i]);
                i += 1;
            }
            if is_cross_ref {
                let (reference, remainder) = token.split_once(':').unwrap_or((token.as_str(), ""));
                if let Some(path) = symbol_path_of_reference(design, reference) {
                    token = format!("{}:{remainder}", path.as_string());
                }
            }
            out.push_str("${");
            out.push_str(&token);
            out.push('}');
            i += 1;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// The sheet path and identifier of the first symbol of `Hierarchy().GetSymbols( SYMBOL_FILTER_ALL )` whose
/// `GetRef( sheet, true )` is the reference. The hierarchy is in the model's order.
fn symbol_path_of_reference(design: &Design, reference: &str) -> Option<crate::sch::common::KiidPath> {
    let schematic = design.schematic();
    let mut resolver = TextResolver::new(schematic, Vec::new(), design.text_vars.clone());
    resolver.subpart_id_separator = design.annotation.subpart_id_separator;
    resolver.subpart_first_id = design.annotation.subpart_first_id;
    for (sheet, path) in schematic.hierarchy.iter().enumerate() {
        let screen = &schematic.screens[path.screen].screen;
        for item in &screen.items {
            let SchItem::Symbol(symbol) = item else { continue };
            if !screen.lib_symbols.contains_key(&symbol.sch_symbol_library_name()) {
                continue;
            }
            if resolver.symbol_ref(path.screen, symbol, sheet, true) == reference {
                let mut found = path.path.clone();
                found.0.push(symbol.uuid);
                return Some(found);
            }
        }
    }
    None
}

/// `ConvertPathToFileUri`: a text that names an existing file or directory becomes a `file://` URI. Environment and
/// text variables are not resolved here, so a path that starts with `${` is refused.
fn convert_path_to_file_uri(project_dir: &std::path::Path, text: &str) -> Result<String, CommandError> {
    if text.is_empty() || text == "~" {
        return Ok(text.to_string());
    }
    let first: Vec<char> = text.chars().take(2).collect();
    let drive = first.len() == 2 && first[0].is_alphabetic() && first[1] == ':';
    let unc = text.starts_with("\\\\");
    let relative = ["./", "../", ".\\", "..\\"].iter().any(|prefix| text.starts_with(prefix));
    if !(text.starts_with('/') || text.starts_with("${") || relative || drive || unc) {
        return Ok(text.to_string());
    }
    if text.starts_with("${") {
        return Err(CommandError::argument("text", "a path that starts with a variable is not resolved; Kelvin cannot tell whether KiCad would store it as a file URI".to_string()));
    }
    let path = std::path::Path::new(text);
    let resolved = if path.is_absolute() { path.to_path_buf() } else { project_dir.join(path) };
    if !unc && !resolved.exists() {
        return Ok(text.to_string());
    }
    Ok(if text.starts_with('/') || text.starts_with("./") || text.starts_with("../") {
        format!("file://{text}")
    } else if unc {
        format!("file://{}", text[2..].replace('\\', "/"))
    } else if drive {
        format!("file:///{}", text.replace('\\', "/"))
    } else if text.starts_with(".\\") || text.starts_with("..\\") {
        format!("file://{}", text.replace('\\', "/"))
    } else {
        text.to_string()
    })
}

fn field_parent(item: &SchItem) -> Option<FieldParent> {
    match item {
        SchItem::Symbol(_) => Some(FieldParent::Symbol),
        SchItem::Sheet(_) => Some(FieldParent::Sheet),
        SchItem::Label(label) if label.kind == LabelKind::Global => Some(FieldParent::GlobalLabel),
        SchItem::Label(_) => Some(FieldParent::Label),
        _ => None,
    }
}

fn fields_mut(item: &mut SchItem) -> &mut Vec<Field> {
    match item {
        SchItem::Symbol(symbol) => &mut symbol.fields,
        SchItem::Sheet(sheet) => &mut sheet.fields,
        SchItem::Label(label) => &mut label.fields,
        _ => unreachable!("field_parent admits symbols, sheets and labels only"),
    }
}

/// `SCH_EDIT_TOOL::editFieldText` with `DIALOG_FIELD_PROPERTIES::UpdateField`, where the dialog changes only the
/// text, the position, and the visibility. A text not given is the dialog's initial text. Field autoplace is on, as
/// in KiCad's default settings.
fn field_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = args.id("id");
    let doc = commit.find(id)?;
    let design = commit.design();
    let found = match doc {
        DocId::Screen(_) => design.screen(doc).items.iter().find(|item| item.uuid() == id).cloned(),
        DocId::Board => None,
    };
    let Some((mut item, parent)) = found.and_then(|item| field_parent(&item).map(|parent| (item, parent))) else {
        return Err(CommandError::argument("id", format!("{id} is not a schematic symbol, sheet, or label")));
    };
    let name = args.text("field");
    let index = fields_mut(&mut item).iter().position(|field| match parent {
        FieldParent::Symbol => field.display_name() == name,
        _ => field.canonical_name(parent) == name,
    });
    let Some(index) = index else {
        return Err(CommandError::argument("field", format!("{id} has no field named {name:?}")));
    };
    let field_id = fields_mut(&mut item)[index].id;
    if field_id == FieldId::SheetFilename {
        return Err(CommandError::argument("field", "the sheet file changes with the sheet's own edit, which loads the file".to_string()));
    }
    let sheet = current_sheet(design, doc).cloned();
    let initial = match (&item, field_id, &sheet) {
        (SchItem::Symbol(symbol), FieldId::Reference, Some(sheet)) => symbol_ref(symbol, &sheet.path),
        _ => fields_mut(&mut item)[index].text.text.clone(),
    };
    let text = convert_refs_to_kiids(design, args.opt_text("text").unwrap_or(&initial));
    let text = convert_path_to_file_uri(&design.dir, &text)?;
    let at = args.opt_point("at").map(|point| sch_create::point_iu("at", point)).transpose()?;
    let mut synced_units = Vec::new();
    let mut positioning_modified = false;
    match &mut item {
        SchItem::Symbol(symbol) => {
            let sheet = sheet.as_ref().ok_or_else(|| CommandError::Refused("the document is on no sheet path".to_string()))?;
            if field_id == FieldId::Reference {
                set_ref(symbol, &sheet.path, &text, true);
            } else if symbol.fields[index].text.text != text {
                symbol.fields[index].set_text(&text);
            }
            if let Some(at) = at {
                positioning_modified = field_drawn_pos(symbol, symbol.fields[index].text.pos) != at;
                symbol.fields[index].text.pos = field_text_pos(symbol, at);
            }
            if is_annotated(symbol, sheet) && matches!(field_id, FieldId::Value | FieldId::Footprint | FieldId::Datasheet) {
                synced_units = other_units(design, symbol, sheet);
            }
        }
        _ => {
            let field = &mut fields_mut(&mut item)[index];
            field.set_text(&text);
            if let Some(at) = at {
                positioning_modified = field.text.pos != at;
                field.text.pos = at;
            }
        }
    }
    if let Some(visible) = args.opt_bool("visible") {
        fields_mut(&mut item)[index].text.visible = visible;
    }
    match &mut item {
        SchItem::Symbol(symbol) => {
            symbol.fields_autoplaced &= !positioning_modified;
            if symbol.fields_autoplaced {
                sch_edit::autoplace_placed_symbol(design, doc, symbol);
            }
        }
        SchItem::Sheet(sheet) => {
            sheet.fields_autoplaced &= !positioning_modified;
            if sheet.fields_autoplaced {
                crate::sch::transform::sheet_autoplace_fields(sheet, &design.drawing);
            }
        }
        SchItem::Label(label) => {
            label.fields_autoplaced &= !positioning_modified;
            if label.fields_autoplaced {
                sch_edit::autoplace_placed_label(design, doc, label);
            }
        }
        _ => {}
    }
    commit.modify(doc, id, |slot| *slot = Item::Sch(item))?;
    for (unit_doc, unit) in synced_units {
        let text = text.clone();
        commit.modify(unit_doc, unit, |slot| {
            if let Item::Sch(SchItem::Symbol(symbol)) = slot {
                symbol.field_mut(field_id).set_text(&text);
            }
        })?;
    }
    Ok(())
}
