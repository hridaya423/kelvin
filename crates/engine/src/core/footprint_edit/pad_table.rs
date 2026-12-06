// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_fp_edit_pad_table.cpp (TransferDataToWindow and TransferDataFromWindow:
// the row of each pad and the way a row changes its pad).

use crate::core::ReadScope;
use serde_json::{Value, json};

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::layer::PcbLayerId;
use crate::pcb::pad::{Pad, PadAttrib};
use crate::pcb::padstack::PadShape;

use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;
use super::super::queries::QueryDef;
use super::super::{CommandError, Engine};
use super::{footprint_document, modify_footprint};

const SHAPES: [(&str, PadShape); 7] = [
    ("circle", PadShape::Circle),
    ("oval", PadShape::Oval),
    ("rectangle", PadShape::Rectangle),
    ("trapezoid", PadShape::Trapezoid),
    ("roundrect", PadShape::RoundRect),
    ("chamfered", PadShape::ChamferedRect),
    ("custom", PadShape::Custom),
];

pub(in super::super) const PAD_TABLE: QueryDef = QueryDef {
    name: "footprint.pad_table",
    effects: &[],
    scope: ReadScope::Board,
    title: "Pad table",
    description: "Returns one row for each pad of a library footprint, in the order of the footprint, as the Pad Table \
                  dialog shows them: the id, the number, the type (through_hole, smd, connector, npth or aperture), \
                  the shape (a token, or null when the unique layers of the padstack differ), the position, the width \
                  and height (null when the layers differ), the drill (only on through-hole and not-plated pads with a \
                  hole), and the pad to die length and delay (only when not zero). Lengths are nanometres.",
    args: &[ArgDef::new("document", ArgKind::Text, "The footprint document, as Nickname:Name.").required()],
    run: pad_table,
};

pub(in super::super) const EDIT_PADS: CommandDef = CommandDef {
    name: "footprint.edit_pads",
    effects: &[],
    title: "Edit Pads",
    description: "Sets the pads of a library footprint from the rows of the Pad Table dialog in one step. Each row holds the \
                  `id` of a pad and its values: `number`, `type` (through_hole, smd, connector or npth; aperture leaves the \
                  type as it is), `shape` (a token; null or left out keeps the shapes), `x` and `y` (the position), \
                  `size_x` and `size_y` (null or left out keeps the size of each layer), `drill_x` and `drill_y` (used \
                  on through-hole and not-plated pads when one of them is above zero; a missing one takes the other), \
                  `pad_to_die_length` and `pad_to_die_delay` (left out or null means zero). The shape and the size go to \
                  every unique layer of the padstack. Lengths are nanometres.",
    args: &[
        ArgDef::new("document", ArgKind::Text, "The footprint document, as Nickname:Name.").required(),
        ArgDef::new("rows", ArgKind::Json, "An array with one object for each pad to set.").required(),
    ],
    kicad_actions: &[],
    run: edit_pads,
};

fn type_token(pad: &Pad) -> &'static str {
    if pad.is_aperture_pad() {
        return "aperture";
    }
    match pad.attribute {
        PadAttrib::Pth => "through_hole",
        PadAttrib::Smd => "smd",
        PadAttrib::Conn => "connector",
        PadAttrib::Npth => "npth",
    }
}

fn shape_token(shape: PadShape) -> &'static str {
    SHAPES.iter().find(|(_, candidate)| *candidate == shape).map_or("circle", |(token, _)| token)
}

fn uniform<T: PartialEq + Copy>(layers: &[PcbLayerId], value: impl Fn(PcbLayerId) -> T) -> Option<T> {
    let first = value(layers[0]);
    layers.iter().all(|&layer| value(layer) == first).then_some(first)
}

fn row(pad: &Pad) -> Value {
    let layers = pad.padstack.unique_layers();
    let mut row = json!({
        "id": pad.uuid.to_string(),
        "number": pad.number,
        "type": type_token(pad),
        "shape": uniform(&layers, |layer| pad.shape(layer)).map(shape_token),
        "x": pad.pos.x,
        "y": pad.pos.y,
        "size_x": uniform(&layers, |layer| pad.size(layer).x),
        "size_y": uniform(&layers, |layer| pad.size(layer).y),
    });
    if matches!(pad.attribute, PadAttrib::Pth | PadAttrib::Npth) {
        let drill = pad.padstack.drill.size;
        if drill.x > 0 {
            row["drill_x"] = json!(drill.x);
        }
        if drill.y > 0 {
            row["drill_y"] = json!(drill.y);
        }
    }
    if pad.pad_to_die_length != 0 {
        row["pad_to_die_length"] = json!(pad.pad_to_die_length);
    }
    if pad.pad_to_die_delay != 0 {
        row["pad_to_die_delay"] = json!(pad.pad_to_die_delay);
    }
    row
}

fn pad_table(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let design = engine.design();
    let doc = footprint_document(design, args.text("document"))?;
    let footprint = design.footprint(doc);
    Ok(json!({ "document": design.library_footprint(doc).lib_id(), "pads": footprint.pads.iter().map(row).collect::<Vec<_>>() }))
}

fn length(row: &Value, key: &str) -> Result<Option<i32>, CommandError> {
    match &row[key] {
        Value::Null => Ok(None),
        value => value
            .as_i64()
            .and_then(|nanometres| i32::try_from(nanometres).ok())
            .map(Some)
            .ok_or_else(|| CommandError::argument("rows", format!("`{key}` is not a length in nanometres"))),
    }
}

fn set_row(pad: &mut Pad, row: &Value) -> Result<(), CommandError> {
    if let Some(number) = row["number"].as_str() {
        pad.number = number.to_string();
    }
    match row["type"].as_str() {
        Some("through_hole") => pad.set_attribute(PadAttrib::Pth),
        Some("smd") => pad.set_attribute(PadAttrib::Smd),
        Some("connector") => pad.set_attribute(PadAttrib::Conn),
        Some("npth") => pad.set_attribute(PadAttrib::Npth),
        _ => {}
    }
    let layers = pad.padstack.unique_layers();
    if let Some(token) = row["shape"].as_str() {
        let shape = SHAPES
            .iter()
            .find(|(candidate, _)| *candidate == token)
            .map(|(_, shape)| *shape)
            .ok_or_else(|| CommandError::argument("rows", format!("`{token}` is not a pad shape")))?;
        for &layer in &layers {
            pad.padstack.copper_layer_mut(layer).shape.shape = shape;
        }
    }
    pad.pos = V2 { x: length(row, "x")?.unwrap_or(pad.pos.x), y: length(row, "y")?.unwrap_or(pad.pos.y) };
    if let Some(width) = length(row, "size_x")? {
        for &layer in &layers {
            let height = pad.size(layer).y;
            pad.padstack.set_size(V2 { x: width, y: height }, layer);
        }
    }
    if let Some(height) = length(row, "size_y")? {
        for &layer in &layers {
            let width = pad.size(layer).x;
            pad.padstack.set_size(V2 { x: width, y: height }, layer);
        }
    }
    if matches!(pad.attribute, PadAttrib::Pth | PadAttrib::Npth) {
        let (mut drill_x, mut drill_y) = (length(row, "drill_x")?.unwrap_or(0), length(row, "drill_y")?.unwrap_or(0));
        if drill_x > 0 || drill_y > 0 {
            if drill_x <= 0 {
                drill_x = drill_y;
            }
            if drill_y <= 0 {
                drill_y = drill_x;
            }
            pad.padstack.drill.size = V2 { x: drill_x, y: drill_y };
        }
    }
    pad.pad_to_die_length = length(row, "pad_to_die_length")?.unwrap_or(0);
    pad.pad_to_die_delay = length(row, "pad_to_die_delay")?.unwrap_or(0);
    Ok(())
}

fn edit_pads(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let doc = footprint_document(commit.design(), args.text("document"))?;
    let rows = args.json("rows").as_array().ok_or_else(|| CommandError::argument("rows", "expected an array of rows".to_string()))?;
    let mut footprint = commit.design().footprint(doc).clone();
    for row in rows {
        let id = row["id"].as_str().and_then(Kiid::parse).ok_or_else(|| CommandError::argument("rows", "a row has no pad id".to_string()))?;
        let pad = footprint
            .pads
            .iter_mut()
            .find(|pad| pad.uuid == id)
            .ok_or_else(|| CommandError::Refused(format!("{id} is not a pad of the footprint")))?;
        set_row(pad, row)?;
    }
    if footprint == *commit.design().footprint(doc) {
        return Ok(());
    }
    modify_footprint(commit, doc, |held| {
        *held = footprint;
        Ok(())
    })
}
