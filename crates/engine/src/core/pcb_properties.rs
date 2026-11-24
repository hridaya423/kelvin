// Port of KiCad 10.0.8 pcbnew/board.cpp (BOARD::SetProperties) and pcbnew/footprint.cpp (FOOTPRINT::GetField, which creates a missing field).

use std::collections::BTreeMap;

use crate::pcb::text::{Field, FieldId, Text};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_item::BoardItem;
use super::CommandError;

pub const SET_PROPERTIES: CommandDef = CommandDef {
    name: "board.set_properties",
    title: "Set the board properties",
    description: "Replaces the properties of the board, the name and value pairs that the board file stores as (property \"name\" \"value\"). The pcbnew Python module sets them from the text variables of the project before it saves a board.",
    args: &[ArgDef::new("properties", ArgKind::Json, "An object that maps each property name to its text value.").required()],
    kicad_actions: &[],
    run: set_properties,
};

pub const ADD_FOOTPRINT_FIELD: CommandDef = CommandDef {
    name: "board.add_footprint_field",
    title: "Add a field to a footprint",
    description: "Appends the field that FOOTPRINT::GetField creates when the footprint has no field of the given FIELD_T id: an empty text at the footprint anchor on the silkscreen of its side, upright. A field with the user id gets the next ordinal from 42, a field with another id gets the ordinal 0. The pcbnew Python module sends it when a script asks for such a field.",
    args: &[
        ArgDef::new("footprint", ArgKind::Id, "The footprint of the board.").required(),
        ArgDef::new("field", ArgKind::Id, "The identifier of the new field.").required(),
        ArgDef::new("id", ArgKind::Integer, "The FIELD_T id that the script asked for.").required(),
    ],
    kicad_actions: &[],
    run: add_footprint_field,
};

fn add_footprint_field(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let (footprint, uuid, id) = (args.id("footprint"), args.id("field"), args.int("id"));
    commit.modify_changed(DocId::Board, footprint, |slot| {
        let Item::Board(BoardItem::Footprint(footprint)) = slot else { return };
        let mut text = Text::new_in_footprint(footprint.pos, footprint.layer);
        text.uuid = uuid;
        let ordinal = if id == 0 { footprint.next_field_ordinal() } else { 0 };
        footprint.fields.push(Field { text, id: FieldId::User, ordinal, name: String::new() });
    })
}

fn set_properties(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let object = args.json("properties").as_object().ok_or_else(|| CommandError::argument("properties", "expected an object of text values".to_string()))?;
    let mut properties = BTreeMap::new();
    for (name, value) in object {
        let value = value.as_str().ok_or_else(|| CommandError::argument("properties", format!("the value of {name:?} is not text")))?;
        properties.insert(name.clone(), value.to_string());
    }
    commit.edit_board_settings(|settings| {
        settings.properties = properties;
        Ok(())
    })
}
