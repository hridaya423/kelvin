// Port of KiCad 10.0.8 eeschema/fields_data_model.cpp (updateDataStoreSymbolField, SetValue, and ApplyData without a
// variant, for rows of one reference) over the list that eeschema/dialogs/dialog_symbol_fields_table.cpp fills with
// SCH_SHEET_LIST::GetSymbols( SYMBOL_FILTER_NON_POWER ), and the drawing.field_names parameter of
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

/// The `drawing.field_names` parameter: the templates of a JSON list, each with a name, `url`, and `visible`, as
/// `TEMPLATES::AddTemplateFieldName` keeps them.
pub(super) fn template_field_names(json: Option<&Value>) -> Vec<(String, bool)> {
    let mut templates: Vec<(String, bool)> = Vec::new();
    for entry in json.and_then(Value::as_array).into_iter().flatten() {
        let (Some(name), Some(_), Some(visible)) =
            (entry.get("name").and_then(Value::as_str), entry.get("url").and_then(Value::as_bool), entry.get("visible").and_then(Value::as_bool))
        else {
            continue;
        };
        if MANDATORY_FIELDS.iter().any(|id| id.canonical_name().to_lowercase() == name.to_lowercase()) {
            continue;
        }
        match templates.iter_mut().find(|(existing, _)| existing == name) {
            Some(template) => template.1 = visible,
            None => templates.push((name.to_string(), visible)),
        }
    }
    templates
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
            apply_data(design, &mut symbol, name, value);
        }
        if symbol != *current {
            commit.modify(doc, id, |item| *item = Item::Sch(SchItem::Symbol(symbol)))?;
        }
    }
    Ok(())
}

/// The body of `ApplyData`'s loop for one field of one symbol.
fn apply_data(design: &Design, symbol: &mut Symbol, name: &str, value: &str) {
    let enable = value == "1";
    match name {
        "${DNP}" => symbol.dnp = enable,
        "${EXCLUDE_FROM_BOARD}" => symbol.excluded_from_board = enable,
        "${EXCLUDE_FROM_BOM}" => symbol.excluded_from_bom = enable,
        "${EXCLUDE_FROM_POS_FILES}" => symbol.excluded_from_pos_files = enable,
        "${EXCLUDE_FROM_SIM}" => symbol.excluded_from_sim = enable,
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
            if index.is_none() && !value.is_empty() {
                let mut field = Field::new(FieldId::User, name, symbol.next_field_ordinal());
                let size = design.drawing.default_text_size;
                field.text.size.x = size;
                field.text.size.y = size;
                field.text.angle = symbol.fields.iter().find(|field| field.id == FieldId::Reference).map_or(0.0, |field| field.text.angle);
                field.text.visible =
                    design.drawing.template_field_names.iter().find(|(template, _)| template == name).is_some_and(|&(_, visible)| visible);
                field.text.pos = symbol.position;
                symbol.fields.push(field);
                index = Some(symbol.fields.len() - 1);
            }
            let Some(index) = index else { return };
            if symbol.fields[index].id == FieldId::Reference {
                return;
            }
            symbol.fields[index].set_text(&convert_refs_to_kiids(design, value));
        }
    }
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
