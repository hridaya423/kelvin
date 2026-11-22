// Port of KiCad 10.0.8 eeschema/dialogs/dialog_symbol_properties.cpp (OnAddField, OnDeleteField, TransferDataFromWindow for new and deleted fields).

use crate::kiid::Kiid;
use crate::sch::field::{MANDATORY_FIELDS, field_names_are_duplicates};
use crate::sch::screen::SchItem;
use crate::sch::symbol::Symbol;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::sch_fields::new_field;
use super::CommandError;

pub(super) const SYMBOL_FIELD_ADD: CommandDef = CommandDef {
    name: "symbol.field_add",
    title: "Add a field to one symbol",
    description: "Adds a user field to one symbol, as the Add Field button of KiCad's Symbol Properties dialog does: \
                  the field is hidden, empty, at the position of the symbol, at the angle of the reference. Without \
                  a name it is named Field followed by the number of fields of the symbol; a name that a field of the \
                  symbol has already is refused, and so is a default name that is taken: the number then counts up.",
    args: &[
        ArgDef::new("id", ArgKind::Id, "The symbol.").required(),
        ArgDef::new("name", ArgKind::Text, "The field name; Field<N> when absent."),
    ],
    kicad_actions: &[],
    run: symbol_field_add,
};

pub(super) const SYMBOL_FIELD_DELETE: CommandDef = CommandDef {
    name: "symbol.field_delete",
    title: "Delete a field of one symbol",
    description: "Deletes a user field of one symbol, as the Delete Field button of KiCad's Symbol Properties dialog \
                  does. The mandatory fields (Reference, Value, Footprint, Datasheet, Description) are refused with \
                  KiCad's message.",
    args: &[
        ArgDef::new("id", ArgKind::Id, "The symbol.").required(),
        ArgDef::new("field", ArgKind::Text, "The field name.").required(),
    ],
    kicad_actions: &[],
    run: symbol_field_delete,
};

fn symbol_of(commit: &Commit, id: Kiid) -> Result<(DocId, Symbol), CommandError> {
    let doc = commit.find(id)?;
    let found = match doc {
        DocId::Screen(_) => commit.design().screen(doc).items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.uuid == id => Some(symbol.clone()),
            _ => None,
        }),
        DocId::Board | DocId::DrawingSheet | DocId::Footprint(_) | DocId::SymbolLib(_) => None,
    };
    found.map(|symbol| (doc, symbol)).ok_or_else(|| CommandError::argument("id", format!("{id} is not a schematic symbol")))
}

fn has_field(symbol: &Symbol, name: &str) -> bool {
    symbol.fields.iter().any(|field| field_names_are_duplicates(&field.display_name(), name))
}

fn symbol_field_add(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = args.id("id");
    let (doc, symbol) = symbol_of(commit, id)?;
    let name = match args.opt_text("name") {
        Some(name) if has_field(&symbol, name) => return Err(CommandError::argument("name", format!("{id} has a field named {name:?} already"))),
        Some(name) => name.to_string(),
        None => (symbol.fields.len()..).map(|number| format!("Field{number}")).find(|name| !has_field(&symbol, name)).expect("an unbounded range has a free name"),
    };
    let mut field = new_field(commit.design(), &symbol, &name);
    field.text.visible = false;
    commit.modify(doc, id, |item| {
        if let Item::Sch(SchItem::Symbol(symbol)) = item {
            symbol.fields.push(field);
        }
    })
}

fn symbol_field_delete(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = args.id("id");
    let (doc, symbol) = symbol_of(commit, id)?;
    let name = args.text("field");
    let Some(row) = symbol.fields.iter().position(|field| field.display_name() == name) else {
        return Err(CommandError::argument("field", format!("{id} has no field named {name:?}")));
    };
    if symbol.fields[row].id.is_mandatory() {
        return Err(CommandError::argument("field", format!("The first {} fields are mandatory.", MANDATORY_FIELDS.len())));
    }
    commit.modify(doc, id, |item| {
        if let Item::Sch(SchItem::Symbol(symbol)) = item {
            symbol.fields.remove(row);
        }
    })
}
