// Port of KiCad 10.0.8 eeschema/dialogs/dialog_lib_edit_pin_table.cpp (DIALOG_LIB_EDIT_PIN_TABLE: TransferDataToWindow,
// OnExportButtonClick, OnImportButtonClick and TransferDataFromWindow).

use std::path::Path;

use serde_json::{Value, json};

use crate::kiid::Kiid;
use crate::libeval::units::EdaUnits;
use crate::sch::lib_symbol::{LibItem, Pin};
use crate::sch::symbol_editor::pin_table::{export_data, import_data};

use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;
use super::super::queries::QueryDef;
use super::super::{CommandError, Engine};
use super::draw::{orientation_name, pin_shape_name, pin_type_name};
use super::{Edit, LIBRARY, SYMBOL, nm, symbol_in};

const UNITS: ArgDef =
    ArgDef::new("units", ArgKind::Text, "The user units of the sizes, lengths and positions in the table.").default("\"mils\"").values(&["mils", "mm", "in"]);

pub(in crate::core) const LIB_SYMBOL_PIN_TABLE: QueryDef = QueryDef {
    name: "lib_symbol.pin_table",
    title: "Export pin table",
    description: "The pins of a symbol as the pin table's Export writes them to a file or to the clipboard: a CSV text \
                  with a header row and one row per pin (number, name, electrical type, graphic style, orientation, \
                  number and name text size, length, X and Y position in the given units, visibility, unit, body \
                  style), as csv; and the same pins as pins, rows with their ids, sizes and positions in nanometres \
                  and the tokens that lib_pin.set takes. lib_pin.import_table reads the CSV back.",
    args: &[LIBRARY, SYMBOL, UNITS],
    run: lib_symbol_pin_table,
};

pub(in crate::core) const LIB_PIN_IMPORT_TABLE: CommandDef = CommandDef {
    name: "lib_pin.import_table",
    title: "Import pin table",
    description: "Reads pins from a CSV or TSV text, as the pin table's Import does from a file or the clipboard, and \
                  applies the table to the symbol: each column is found by its header, in any order and ignoring case; \
                  each row is a new pin. The new pins replace the symbol's pins, or are added to them. KiCad's error \
                  messages (unknown columns, a visibility that is no boolean) refuse the import unless ignore_errors \
                  is set, as the OK answer to them does. A text without pin rows changes nothing.",
    args: &[
        LIBRARY,
        SYMBOL,
        ArgDef::new("text", ArgKind::Text, "The CSV or TSV text, as the clipboard holds it."),
        ArgDef::new("path", ArgKind::Text, "A CSV or TSV file to read instead, absolute or relative to the project directory."),
        ArgDef::new("mode", ArgKind::Text, "Whether the new pins replace the symbol's pins or are added to them.")
            .default("\"replace\"")
            .values(&["replace", "append"]),
        UNITS,
        ArgDef::new("ignore_errors", ArgKind::Bool, "Imports in spite of error messages.").default("false"),
    ],
    kicad_actions: &["eeschema.InteractiveEdit.pinTable"],
    run: lib_pin_import_table,
};

fn units(args: &Args) -> EdaUnits {
    match args.text("units") {
        "mm" => EdaUnits::Mm,
        "in" => EdaUnits::Inch,
        _ => EdaUnits::Mils,
    }
}

fn lib_symbol_pin_table(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let lib = engine.design().library_view(args.text("library"))?;
    let mut symbol = lib.flatten(symbol_in(&lib, args.text("symbol"))?);
    symbol.sort_items();
    let pins: Vec<&Pin> = symbol
        .items
        .iter()
        .filter_map(|item| match item {
            LibItem::Pin(pin) => Some(pin),
            _ => None,
        })
        .collect();
    let rows: Vec<Value> = pins
        .iter()
        .map(|pin| {
            json!({
                "id": pin.uuid.to_string(),
                "number": pin.number,
                "name": pin.name,
                "type": pin_type_name(pin.kind),
                "shape": pin_shape_name(pin.shape),
                "orientation": orientation_name(pin.orientation),
                "number_size": nm(pin.number_text_size),
                "name_size": nm(pin.name_text_size),
                "length": nm(pin.length),
                "at": [nm(pin.position.x), nm(pin.position.y)],
                "visible": pin.visible,
                "unit": pin.unit,
                "body_style": pin.body_style,
            })
        })
        .collect();
    Ok(json!({ "csv": export_data(&symbol, &pins, units(args)), "pins": rows }))
}

fn lib_pin_import_table(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let text = match (args.opt_text("text"), args.opt_text("path")) {
        (Some(text), None) => text.to_string(),
        (None, Some(path)) => {
            let given = Path::new(path);
            let file = if given.is_absolute() { given.to_path_buf() } else { commit.design().dir.join(given) };
            std::fs::read_to_string(&file).map_err(|error| CommandError::Refused(format!("{}: {error}", file.display())))?
        }
        _ => return Err(CommandError::argument("text", "give the table as text or as path, one of them".to_string())),
    };
    let mut edit = Edit::open_drawing(commit, args)?;
    let (new_pins, messages) = import_data(&edit.symbol, &text, units(args));
    if !messages.is_empty() && !args.bool("ignore_errors") {
        return Err(CommandError::Refused(messages.join("\n")));
    }
    if new_pins.is_empty() {
        return Ok(());
    }
    if args.text("mode") == "replace" {
        edit.symbol.items.retain(|item| !matches!(item, LibItem::Pin(_)));
    }
    for mut pin in new_pins {
        pin.uuid = Kiid::random();
        edit.symbol.items.push(LibItem::Pin(pin));
    }
    edit.store(commit);
    Ok(())
}
