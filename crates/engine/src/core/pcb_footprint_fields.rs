// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_footprint_properties.cpp (TransferDataToWindow, Validate and TransferDataFromWindow for the Fields page of a footprint of the board).

use crate::core::ReadScope;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::font::text::clamp_text_pen_size;
use crate::geom::V2;
use crate::kiid::Kiid;
use crate::libeval::units::{EdaDataType, EdaUnits, PCB_IU_SCALE};
use crate::pcb::text::{Field, FieldId, Text};
use crate::pcb::text_cross_refs::{convert_cross_references_to_kiids, convert_kiids_to_cross_references};
use crate::pcb::units::mm_to_iu;
use crate::properties::units::string_from_value;
use crate::sch::common::{TEXT_MAX_SIZE_MM, TEXT_MIN_SIZE_MM};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::footprint_edit::{row, set_row};
use super::pcb_item::BoardItem;
use super::queries::QueryDef;
use super::{CommandError, Engine};

const EMBEDDED_PREFIX: &str = "kicad-embed://";
const FIRST_USER_ORDINAL: i32 = 42;

pub(super) const FOOTPRINT_FIELD_TABLE: QueryDef = QueryDef {
    name: "board.footprint_field_table",
    effects: &[],
    scope: ReadScope::Board,
    title: "Footprint field table",
    description: "Returns one row for each field of a footprint of the board, in the order of the footprint, as the Fields page of \
                  Footprint Properties shows them: the id, the name, the text of the current variant with the footprint ids of \
                  cross references written as references, whether the field is mandatory, shown, the text width, height and thickness, \
                  italic, the layer name, the orientation in degrees relative to the footprint, keep upright, the offset from the \
                  footprint anchor, knockout and mirrored. Lengths are nanometres.",
    args: &[ArgDef::new("footprint", ArgKind::Id, "The footprint of the board.").required()],
    run: footprint_field_table,
};

pub(super) const EDIT_FOOTPRINT_FIELDS: CommandDef = CommandDef {
    name: "board.edit_footprint_fields",
    effects: &[],
    title: "Edit footprint fields",
    description: "Replaces the fields of a footprint of the board by the rows of the Fields page of Footprint Properties, as its OK button \
                  does: a row with the `id` of a field keeps that field, a row without an id adds a new user field, a field without a row is \
                  removed, and the embedded files that only a removed or changed field pointed at are removed. The first rows must be the \
                  mandatory fields in their order. Cross references in the text are stored as footprint ids. With a current variant on the \
                  board, the texts go to that variant and the base texts stay. The user fields get the ordinals from 42. Each row holds \
                  `name`, `text`, `shown`, `width`, `height`, `thickness` (nanometres), `italic`, `layer` (a layer name), `orientation` \
                  (degrees, relative to the footprint), `upright`, `x` and `y` (nanometres from the footprint anchor), `knockout` and `mirrored`.",
    args: &[
        ArgDef::new("footprint", ArgKind::Id, "The footprint of the board.").required(),
        ArgDef::new("rows", ArgKind::Json, "An array with one object for each field, in order.").required(),
    ],
    kicad_actions: &[],
    run: edit_footprint_fields,
};

fn footprint_field_table(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let id = args.id("footprint");
    let (_, board) = engine.design().board.as_ref().ok_or_else(|| CommandError::Refused("No board is open.".to_string()))?;
    let footprint = board.footprints.iter().find(|footprint| footprint.uuid == id).ok_or(CommandError::UnknownItem(id))?;
    let fields: Vec<Value> = footprint
        .fields
        .iter()
        .map(|field| {
            let mut held = row(footprint, field);
            let text = footprint.field_value_for_variant(&board.current_variant, &field.name());
            held["text"] = json!(convert_kiids_to_cross_references(board, &text));
            held
        })
        .collect();
    Ok(json!({ "footprint": id.to_string(), "fields": fields }))
}

fn bad(reason: impl Into<String>) -> CommandError {
    CommandError::argument("rows", reason.into())
}

fn size(row: &Value, key: &str) -> Result<i32, CommandError> {
    row[key].as_i64().and_then(|value| i32::try_from(value).ok()).ok_or_else(|| bad(format!("`{key}` is not a length in nanometres")))
}

fn shown(value: i32) -> String {
    string_from_value(&PCB_IU_SCALE, EdaUnits::Mm, f64::from(value), true, EdaDataType::Distance)
}

fn validate_row(row: &Value) -> Result<(), CommandError> {
    if row["name"].as_str().unwrap_or_default().trim().is_empty() {
        return Err(CommandError::Refused("Fields must have a name.".to_string()));
    }
    let (min, max) = (mm_to_iu(TEXT_MIN_SIZE_MM), mm_to_iu(TEXT_MAX_SIZE_MM));
    let (width, height, thickness) = (size(row, "width")?, size(row, "height")?, size(row, "thickness")?);
    for (name, value) in [("width", width), ("height", height)] {
        if value < min {
            return Err(CommandError::Refused(format!("Text {name} must be at least {}.", shown(min))));
        }
        if value > max {
            return Err(CommandError::Refused(format!("Text {name} must be at most {}.", shown(max))));
        }
    }
    let clamped = clamp_text_pen_size(thickness, V2 { x: width, y: height });
    if thickness > clamped {
        return Err(CommandError::Refused(format!("Text thickness is too large for the text size.\nIt will be clamped at {}.", shown(clamped))));
    }
    Ok(())
}

fn edit_footprint_fields(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = args.id("footprint");
    let rows = args.json("rows").as_array().ok_or_else(|| bad("expected an array of rows"))?;
    let board = commit.design().pcb();
    let held = board.footprints.iter().find(|footprint| footprint.uuid == id).ok_or(CommandError::UnknownItem(id))?.clone();
    let variant = board.current_variant.clone();
    let mandatory = held.fields.iter().filter(|field| field.is_mandatory()).count();
    for (index, field) in held.fields.iter().take(mandatory).enumerate() {
        if rows.get(index).and_then(|row| row["id"].as_str()).and_then(Kiid::parse) != Some(field.text.uuid) {
            return Err(CommandError::Refused(format!("The first {mandatory} fields are mandatory.")));
        }
    }
    for row in rows {
        validate_row(row)?;
    }
    let kept: BTreeSet<&str> = rows.iter().filter_map(|row| row["text"].as_str()).filter(|text| text.starts_with(EMBEDDED_PREFIX)).collect();
    let dropped: Vec<String> = held
        .fields
        .iter()
        .map(|field| field.text.base.text.as_str())
        .filter(|text| text.starts_with(EMBEDDED_PREFIX) && !kept.contains(text))
        .map(|text| text[EMBEDDED_PREFIX.len()..].to_string())
        .collect();
    let base_values: BTreeMap<String, String> = held.fields.iter().map(|field| (field.name(), field.text.base.text.clone())).collect();

    let mut fields = Vec::new();
    let mut variant_values = Vec::new();
    let mut ordinal = FIRST_USER_ORDINAL;
    for row in rows {
        let existing = row["id"].as_str().and_then(Kiid::parse).and_then(|id| held.fields.iter().find(|field| field.text.uuid == id));
        let mut field = match existing {
            Some(field) => field.clone(),
            None => Field { text: Text::new_in_footprint(held.pos, held.layer), id: FieldId::User, ordinal: 0, name: String::new() },
        };
        set_row(&held, &mut field, row)?;
        let text = convert_cross_references_to_kiids(commit.design().pcb(), row["text"].as_str().unwrap_or_default());
        if variant.is_empty() {
            field.text.base.text = text;
        } else {
            field.text.base.text = base_values.get(&field.name()).cloned().unwrap_or_default();
            variant_values.push((field.name(), text));
        }
        if !field.is_mandatory() {
            field.ordinal = ordinal;
            ordinal += 1;
        }
        fields.push(field);
    }
    commit.modify_changed(DocId::Board, id, |slot| {
        let Item::Board(BoardItem::Footprint(footprint)) = slot else { return };
        footprint.fields = fields;
        for name in &dropped {
            footprint.embedded_files.remove(name);
        }
        if let Some(held) = footprint.add_variant(&variant) {
            held.fields.extend(variant_values);
        }
    })
}
