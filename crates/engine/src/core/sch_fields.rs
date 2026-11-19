// Port of KiCad 10.0.8 eeschema/fields_data_model.cpp (updateDataStoreSymbolField, SetValue, AddColumn,
// RemoveColumn, RenameColumn, and ApplyData without a variant) over the list and the columns that
// eeschema/dialogs/dialog_symbol_fields_table.cpp fills (LoadFieldNames, OnAddField, OnRemoveField, OnRenameField,
// with SCH_SHEET_LIST::GetSymbols( SYMBOL_FILTER_NON_POWER )), FieldNamesAreDuplicates
// (common/template_fieldnames.cpp), and the drawing.field_names parameter of
// eeschema/schematic_settings.cpp with TEMPLATES::AddTemplateFieldName (common/template_fieldnames.cpp).

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::kiid::Kiid;
use crate::sch::annotate::{Reference, SymbolFilter, sheet_symbols};
use crate::sch::field::{Field, FieldId, MANDATORY_FIELDS, is_generated_field};
use crate::sch::screen::SchItem;
use crate::sch::symbol::Symbol;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{Design, DocId, Item};
use super::queries::QueryDef;
use super::sch_properties::convert_refs_to_kiids;
use super::{CommandError, Engine};

pub(super) const SYMBOL_SET_FIELDS: CommandDef = CommandDef {
    name: "symbol.set_fields",
    title: "Set symbol fields",
    description: "Sets fields of symbols by reference, as KiCad's symbol fields table applies its edits: every unit with \
                  the reference, on every sheet path, gets the value. A symbol on a shared sheet has one field for all \
                  its sheet paths, so the last edit of it wins. A field that the symbol lacks is added when the value \
                  is not empty: at the symbol's position, at the angle of the reference, hidden unless a field name \
                  template of the project shows it. A private field becomes public when it gets a value. The names \
                  ${DNP}, ${EXCLUDE_FROM_BOARD}, ${EXCLUDE_FROM_BOM}, ${EXCLUDE_FROM_POS_FILES}, and \
                  ${EXCLUDE_FROM_SIM} set the attribute with \"1\" and clear it with any other value. The reference \
                  and other generated names cannot be set. Power symbols are not in the table.",
    args: &[ArgDef::new(
        "edits",
        ArgKind::FieldEdits,
        "The edits in order: each the reference of the symbols, the field name, and the new value.",
    )
    .required()],
    kicad_actions: &["eeschema.EditorControl.editSymbolFields"],
    run: symbol_set_fields,
};

pub(super) const SYMBOL_ADD_FIELD: CommandDef = CommandDef {
    name: "symbol.add_field",
    title: "Add symbol field",
    description: "Adds a field column to the symbol fields table and applies the table, as KiCad's Add Field button \
                  and OK do: every symbol of the table that lacks the field gets it, empty, at the symbol's position, \
                  at the angle of the reference, hidden unless a field name template of the project shows it. An empty \
                  name, or a name that a column has already (in any case for a mandatory field), is refused. A \
                  generated name such as ${FOO} adds no field. Power symbols are not in the table.",
    args: &[ArgDef::new("name", ArgKind::Text, "The field name.").required()],
    kicad_actions: &[],
    run: symbol_add_field,
};

pub(super) const SYMBOL_RENAME_FIELD: CommandDef = CommandDef {
    name: "symbol.rename_field",
    title: "Rename symbol field",
    description: "Renames a field column of the symbol fields table and applies the table, as KiCad's Rename Field \
                  button and OK do: each symbol of the table whose column text is not empty gets a new field with the \
                  new name and the text, placed as symbol.add_field places one, and loses its public fields of the old \
                  name, with their positions and visibility. The text of a generated column such as ${QUANTITY} is its \
                  name; a generated new name such as ${DNP} sets the attribute, and others add no field. Mandatory \
                  fields are not renamed. An empty new name, or one that a column has already, is refused.",
    args: &[
        ArgDef::new("from", ArgKind::Text, "The column's field name.").required(),
        ArgDef::new("to", ArgKind::Text, "The new field name.").required(),
    ],
    kicad_actions: &[],
    run: symbol_rename_field,
};

pub(super) const SYMBOL_REMOVE_FIELD: CommandDef = CommandDef {
    name: "symbol.remove_field",
    title: "Remove symbol field",
    description: "Removes a field column of the symbol fields table and applies the table, as KiCad's Remove Field \
                  button and OK do: every symbol of the table loses its public fields of that name. Mandatory fields \
                  are not removed, and a name that is not a column is refused.",
    args: &[ArgDef::new("name", ArgKind::Text, "The column's field name.").required()],
    kicad_actions: &[],
    run: symbol_remove_field,
};

pub(super) const SYMBOL_FIELDS: QueryDef = QueryDef {
    name: "symbol.fields",
    title: "Symbol fields table",
    description: "The symbol fields table of the schematic: one row for each unit of each symbol on each sheet path, \
                  in page order, without power symbols. A row holds the reference, the unit, the symbol id, the sheet \
                  path, the text of each field that is not private (a reference to another symbol shows as the file \
                  stores it), and the attributes dnp, exclude_from_board, exclude_from_bom, exclude_from_pos_files, \
                  and exclude_from_sim.",
    args: &[],
    run: symbol_fields,
};

const ATTRIBUTES: [&str; 5] = ["${DNP}", "${EXCLUDE_FROM_BOARD}", "${EXCLUDE_FROM_BOM}", "${EXCLUDE_FROM_POS_FILES}", "${EXCLUDE_FROM_SIM}"];

/// A project field name template: `TEMPLATE_FIELDNAME`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemplateField {
    pub name: String,
    pub visible: bool,
    pub url: bool,
}

/// `TEMPLATES::AddTemplateFieldName`: a case variant of a mandatory field name is refused, and a name already in the
/// list replaces that template.
pub fn add_template_field_name(templates: &mut Vec<TemplateField>, field: TemplateField) {
    if MANDATORY_FIELDS.iter().any(|id| id.canonical_name().to_lowercase() == field.name.to_lowercase()) {
        return;
    }
    match templates.iter_mut().find(|existing| existing.name == field.name) {
        Some(template) => *template = field,
        None => templates.push(field),
    }
}

/// The `drawing.field_names` parameter: the templates of a JSON list, each with a name, `url`, and `visible`.
pub fn template_fields(json: Option<&Value>) -> Vec<TemplateField> {
    let mut templates = Vec::new();
    for entry in json.and_then(Value::as_array).into_iter().flatten() {
        let (Some(name), Some(url), Some(visible)) =
            (entry.get("name").and_then(Value::as_str), entry.get("url").and_then(Value::as_bool), entry.get("visible").and_then(Value::as_bool))
        else {
            continue;
        };
        add_template_field_name(&mut templates, TemplateField { name: name.to_string(), visible, url });
    }
    templates
}

pub(super) fn template_field_names(json: Option<&Value>) -> Vec<(String, bool)> {
    template_fields(json).into_iter().map(|field| (field.name, field.visible)).collect()
}

fn symbol_list(design: &Design) -> Vec<Reference> {
    let schematic = design.schematic();
    let mut list = Vec::new();
    for sheet in &schematic.hierarchy {
        sheet_symbols(&mut list, schematic, sheet, SymbolFilter::NonPower, false);
    }
    list
}

fn symbol_set_fields(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let list = symbol_list(commit.design());
    let mut store: Vec<((usize, Kiid), BTreeMap<String, String>)> = Vec::new();
    for edit in args.field_edits("edits") {
        if edit.field == FieldId::Reference.canonical_name() {
            return Err(CommandError::argument("edits", "the reference is not edited in the fields table; use field.set".to_string()));
        }
        if is_generated_field(&edit.field) && !ATTRIBUTES.contains(&edit.field.as_str()) {
            return Err(CommandError::argument("edits", format!("{} is a generated field", edit.field)));
        }
        let rows: Vec<&Reference> = list.iter().filter(|row| row.reference == edit.reference).collect();
        if rows.is_empty() {
            return Err(CommandError::argument("edits", format!("no symbol in the fields table has the reference {}", edit.reference)));
        }
        for row in rows {
            let key = (row.screen, row.symbol);
            let index = match store.iter().position(|(existing, _)| *existing == key) {
                Some(index) => index,
                None => {
                    store.push((key, BTreeMap::new()));
                    store.len() - 1
                }
            };
            store[index].1.insert(edit.field.clone(), edit.value.clone());
        }
    }
    for ((screen, id), fields) in store {
        let doc = DocId::Screen(screen);
        let design = commit.design();
        let Some(SchItem::Symbol(current)) = design.screen(doc).items.iter().find(|item| item.uuid() == id) else {
            unreachable!("the fields table lists symbols of the design")
        };
        let mut symbol = current.clone();
        for (name, value) in &fields {
            apply_data(design, &mut symbol, name, value, false);
        }
        if symbol != *current {
            commit.modify(doc, id, |item| *item = Item::Sch(SchItem::Symbol(symbol)))?;
        }
    }
    Ok(())
}

/// The body of `ApplyData`'s loop for one field of one symbol. A column that the user added creates its field
/// without a value.
fn apply_data(design: &Design, symbol: &mut Symbol, name: &str, value: &str, user_added: bool) {
    let enable = value == "1";
    match name {
        "${DNP}" => symbol.dnp = enable,
        "${EXCLUDE_FROM_BOARD}" => symbol.excluded_from_board = enable,
        "${EXCLUDE_FROM_BOM}" => symbol.excluded_from_bom = enable,
        "${EXCLUDE_FROM_POS_FILES}" => symbol.excluded_from_pos_files = enable,
        "${EXCLUDE_FROM_SIM}" => symbol.excluded_from_sim = enable,
        _ if is_generated_field(name) => {}
        _ => {
            let mut index = symbol.fields.iter().position(|field| field.display_name() == name);
            if let Some(found) = index
                && symbol.fields[found].private
            {
                if value.is_empty() {
                    return;
                }
                symbol.fields[found].private = false;
            }
            if index.is_none() && (!value.is_empty() || user_added) {
                symbol.fields.push(new_field(design, symbol, name));
                index = Some(symbol.fields.len() - 1);
            }
            let Some(index) = index else { return };
            symbol.fields[index].set_text(&convert_refs_to_kiids(design, value));
        }
    }
}

/// The field that `ApplyData` creates: at the symbol's position, at the angle of the reference, hidden unless a field
/// name template shows it.
fn new_field(design: &Design, symbol: &Symbol, name: &str) -> Field {
    let mut field = Field::new(FieldId::User, name, symbol.next_field_ordinal());
    let size = design.drawing.default_text_size;
    field.text.size.x = size;
    field.text.size.y = size;
    field.text.angle = symbol.fields.iter().find(|field| field.id == FieldId::Reference).map_or(0.0, |field| field.text.angle);
    field.text.visible = design.drawing.template_field_names.iter().find(|(template, _)| template == name).is_some_and(|&(_, visible)| visible);
    field.text.pos = symbol.position;
    field
}

/// `FieldNamesAreDuplicates`: equal names, or two spellings of a mandatory field's name.
fn field_names_are_duplicates(lhs: &str, rhs: &str) -> bool {
    lhs == rhs
        || (lhs.to_lowercase() == rhs.to_lowercase() && MANDATORY_FIELDS.iter().any(|id| id.canonical_name().to_lowercase() == lhs.to_lowercase()))
}

fn is_mandatory_name(name: &str) -> bool {
    MANDATORY_FIELDS.iter().any(|id| field_names_are_duplicates(name, &id.canonical_name()))
}

/// The columns of `DIALOG_SYMBOL_FIELDS_TABLE::LoadFieldNames`: the mandatory fields, the quantity and the item number,
/// the public user fields of the table's symbols, and the field name templates.
fn columns(design: &Design, symbols: &[(usize, Kiid)]) -> Vec<String> {
    let mut names: Vec<String> = MANDATORY_FIELDS.iter().map(|id| id.canonical_name()).collect();
    names.push("${QUANTITY}".to_string());
    names.push("${ITEM_NUMBER}".to_string());
    let mut user = std::collections::BTreeSet::new();
    for &(screen, id) in symbols {
        user.extend(table_symbol(design, screen, id).fields.iter().filter(|field| !field.id.is_mandatory() && !field.private).map(|field| field.name.clone()));
    }
    names.extend(user);
    names.extend(design.drawing.template_field_names.iter().map(|(name, _)| name.clone()));
    names
}

fn table_symbol(design: &Design, screen: usize, id: Kiid) -> &Symbol {
    let Some(SchItem::Symbol(symbol)) = design.screen(DocId::Screen(screen)).items.iter().find(|item| item.uuid() == id) else {
        unreachable!("the fields table lists symbols of the design")
    };
    symbol
}

/// Each symbol of the table once, in table order.
fn table_symbols(design: &Design) -> Vec<(usize, Kiid)> {
    let mut symbols = Vec::new();
    for row in symbol_list(design) {
        if !symbols.contains(&(row.screen, row.symbol)) {
            symbols.push((row.screen, row.symbol));
        }
    }
    symbols
}

/// Applies `edit` to every symbol of the table, as `ApplyData` after a column change.
fn apply_columns(commit: &mut Commit, edit: impl Fn(&Design, &mut Symbol)) -> Result<(), CommandError> {
    for (screen, id) in table_symbols(commit.design()) {
        let design = commit.design();
        let current = table_symbol(design, screen, id);
        let mut symbol = current.clone();
        edit(design, &mut symbol);
        if symbol != *current {
            commit.modify(DocId::Screen(screen), id, |item| *item = Item::Sch(SchItem::Symbol(symbol)))?;
        }
    }
    Ok(())
}

fn existing_column(design: &Design, arg: &str, name: &str) -> Result<(), CommandError> {
    if is_mandatory_name(name) {
        return Err(CommandError::Refused(format!("{name} is a mandatory field")));
    }
    if !columns(design, &table_symbols(design)).iter().any(|column| field_names_are_duplicates(column, name)) {
        return Err(CommandError::argument(arg, format!("no column of the fields table is named {name}")));
    }
    Ok(())
}

fn new_column(design: &Design, arg: &str, name: &str) -> Result<(), CommandError> {
    if name.is_empty() {
        return Err(CommandError::argument(arg, "the field needs a name".to_string()));
    }
    if columns(design, &table_symbols(design)).iter().any(|column| field_names_are_duplicates(column, name)) {
        return Err(CommandError::Refused(format!("the fields table already has a column {name}")));
    }
    Ok(())
}

/// `updateDataStoreSymbolField` for a column that is not an attribute: the text that the table holds for the symbol.
fn store_value(symbol: &Symbol, name: &str) -> String {
    match symbol.fields.iter().find(|field| field.display_name() == name) {
        Some(field) if field.private => String::new(),
        Some(field) => field.text.text.clone(),
        None if is_generated_field(name) => name.to_string(),
        None => String::new(),
    }
}

/// `OnAddField`, `AddColumn` with a column that the user added, and `ApplyData`.
fn symbol_add_field(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let name = args.text("name");
    new_column(commit.design(), "name", name)?;
    apply_columns(commit, |design, symbol| {
        let value = store_value(symbol, name);
        apply_data(design, symbol, name, &value, true);
    })
}

/// `OnRenameField`, `RenameColumn`, and `ApplyData`: the column's text moves to the new name, and the fields of the
/// old name go.
fn symbol_rename_field(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let (from, to) = (args.text("from"), args.text("to"));
    existing_column(commit.design(), "from", from)?;
    if from == to {
        return Ok(());
    }
    new_column(commit.design(), "to", to)?;
    apply_columns(commit, |design, symbol| {
        let value = store_value(symbol, from);
        apply_data(design, symbol, to, &value, false);
        symbol.fields.retain(|field| field.id.is_mandatory() || field.private || field.name != from);
    })
}

/// `OnRemoveField`, `RemoveColumn`, and `ApplyData`: the public fields of the name go.
fn symbol_remove_field(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let name = args.text("name");
    existing_column(commit.design(), "name", name)?;
    apply_columns(commit, |_, symbol| symbol.fields.retain(|field| field.id.is_mandatory() || field.private || field.name != name))
}

fn symbol_fields(engine: &Engine, _args: &Args) -> Result<Value, CommandError> {
    let design = engine.design();
    let rows: Vec<Value> = symbol_list(design)
        .iter()
        .map(|row| {
            let Some(SchItem::Symbol(symbol)) = design.screen(DocId::Screen(row.screen)).items.iter().find(|item| item.uuid() == row.symbol)
            else {
                unreachable!("the fields table lists symbols of the design")
            };
            let fields: Map<String, Value> =
                symbol.fields.iter().filter(|field| !field.private).map(|field| (field.display_name(), json!(field.text.text))).collect();
            json!({
                "reference": row.reference,
                "unit": row.unit,
                "id": row.symbol.to_string(),
                "sheet": row.sheet_path.as_string(),
                "fields": fields,
                "dnp": symbol.dnp,
                "exclude_from_board": symbol.excluded_from_board,
                "exclude_from_bom": symbol.excluded_from_bom,
                "exclude_from_pos_files": symbol.excluded_from_pos_files,
                "exclude_from_sim": symbol.excluded_from_sim,
            })
        })
        .collect();
    Ok(json!({ "rows": rows }))
}
