// Port of KiCad 10.0.8 eeschema/dialogs/dialog_lib_symbol_properties.cpp (Validate, TransferDataFromWindow,
// OnAddField, OnDeleteField) with LIB_SYMBOL::SetBodyStyleCount, LIB_SYMBOL::HasPinNumber (eeschema/lib_symbol.cpp)
// and UTIL::GetRefDesPrefix (common/refdes_utils.cpp).

use std::collections::{BTreeMap, BTreeSet};

use crate::font::strings::{EscapeContext, escape_string};
use crate::geom::V2;
use crate::sch::connectivity::items::expand_stacked_pin_notation;
use crate::sch::field::{Field, FieldId, MANDATORY_FIELDS};
use crate::sch::format::mils_to_iu;
use crate::sch::lib_symbol::{LibItem, LibSymbol, PowerKind, SymbolLib};
use crate::sch::connectivity::design::letter_sub_reference;

use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;
use super::super::sch_create::{point_iu, to_iu};
use super::super::CommandError;
use super::{Edit, LIBRARY, SYMBOL};

pub(in crate::core) const LIB_SYMBOL_SET_PROPERTIES: CommandDef = CommandDef {
    name: "lib_symbol.set_properties",
    title: "Symbol properties",
    description: "Sets the properties of a library symbol as KiCad's Symbol Properties dialog applies them; an argument \
                  that is left out keeps its value. Fewer units delete the draw items of the units above the count; \
                  more units copy the items of unit A. A De Morgan body style copies the pins of the standard one, \
                  custom body styles copy every item; fewer body styles delete the items above the count. A derived \
                  symbol takes its units and body styles from its parent, so those arguments are refused for it. A \
                  power symbol's value becomes its name. Pin names inside the body need an offset: an offset of 0 \
                  becomes 20 internal units (2 micrometres), as KiCad's dialog makes it.",
    args: &[
        LIBRARY,
        SYMBOL,
        ArgDef::new("keywords", ArgKind::Text, "The keywords."),
        ArgDef::new("parent", ArgKind::Text, "For a derived symbol: another root symbol of the library to derive from."),
        ArgDef::new("unit_count", ArgKind::Integer, "The number of units, 1 to 64."),
        ArgDef::new("units_interchangeable", ArgKind::Bool, "All units are interchangeable."),
        ArgDef::new("unit_names", ArgKind::Texts, "The display name of each unit from A on; an empty name shows the letter."),
        ArgDef::new("body_styles", ArgKind::Text, "One body style, the standard and alternate De Morgan styles, or custom styles.")
            .values(&["single", "demorgan", "custom"]),
        ArgDef::new("body_style_names", ArgKind::Texts, "The names of custom body styles; empty names are dropped, at least two remain."),
        ArgDef::new("power", ArgKind::Text, "Whether the symbol is a power symbol, and of which kind.").values(&["no", "global", "local"]),
        ArgDef::new("exclude_from_sim", ArgKind::Bool, "Excludes the symbol from simulation."),
        ArgDef::new("exclude_from_bom", ArgKind::Bool, "Excludes the symbol from the bill of materials."),
        ArgDef::new("exclude_from_board", ArgKind::Bool, "Excludes the symbol from the board."),
        ArgDef::new("exclude_from_pos_files", ArgKind::Bool, "Excludes the symbol from position files."),
        ArgDef::new("show_pin_numbers", ArgKind::Bool, "Shows pin numbers."),
        ArgDef::new("show_pin_names", ArgKind::Bool, "Shows pin names."),
        ArgDef::new("pin_names_inside", ArgKind::Bool, "Places pin names inside the body, at the offset."),
        ArgDef::new("pin_name_offset", ArgKind::Integer, "The offset of pin names inside the body, in nanometres."),
        ArgDef::new("footprint_filters", ArgKind::Texts, "The footprint filters."),
        ArgDef::new("duplicate_pins_are_jumpers", ArgKind::Bool, "All pins with duplicate numbers are jumpers."),
        ArgDef::new(
            "jumper_pin_groups",
            ArgKind::Texts,
            "The explicit jumper pin groups, each the pin numbers of one group separated by commas or white space.",
        ),
    ],
    kicad_actions: &["eeschema.InteractiveEdit.symbolProperties"],
    run: lib_symbol_set_properties,
};

pub(in crate::core) const LIB_FIELD_SET: CommandDef = CommandDef {
    name: "lib_field.set",
    title: "Edit symbol field",
    description: "Edits a field of a library symbol as a row of KiCad's Symbol Properties dialog; an argument that is \
                  left out keeps its value. A field that the symbol lacks is added as Add Field adds one: hidden, at \
                  the origin, 50 mils high. A derived symbol that changes a field of its parent gets its own copy. The \
                  reference of a root symbol must start with a letter; a user field with text needs a name; a power \
                  symbol's value is its name.",
    args: &[
        LIBRARY,
        SYMBOL,
        ArgDef::new("field", ArgKind::Text, "The field name: Reference, Value, Footprint, Datasheet, Description, or a user field.").required(),
        ArgDef::new("text", ArgKind::Text, "The field text."),
        ArgDef::new("name", ArgKind::Text, "A new name for a user field."),
        ArgDef::new("visible", ArgKind::Bool, "Shows the field."),
        ArgDef::new("show_name", ArgKind::Bool, "Shows the field name before the text."),
        ArgDef::new("at", ArgKind::Point, "The text position in nanometres, in the symbol's coordinates."),
    ],
    kicad_actions: &[],
    run: lib_field_set,
};

pub(in crate::core) const LIB_FIELD_REMOVE: CommandDef = CommandDef {
    name: "lib_field.remove",
    title: "Delete symbol field",
    description: "Removes a user field from a library symbol, as Delete Field in KiCad's Symbol Properties dialog. The \
                  five mandatory fields stay. A derived symbol removes only a field of its own; its parent's field then \
                  shows again.",
    args: &[LIBRARY, SYMBOL, ArgDef::new("field", ArgKind::Text, "The user field name.").required()],
    kicad_actions: &[],
    run: lib_field_remove,
};

/// `UTIL::GetRefDesPrefix`.
fn ref_des_prefix(reference: &str) -> &str {
    reference.trim_end_matches(|c: char| c == '?' || c.is_ascii_digit())
}

/// `LIB_SYMBOL::HasPinNumber` of a symbol with its inheritance flattened.
fn has_pin_number(symbol: &LibSymbol, number: &str) -> bool {
    symbol.items.iter().any(|item| match item {
        LibItem::Pin(pin) => pin.number == number || expand_stacked_pin_notation(&pin.number).0.iter().any(|logical| logical == number),
        _ => false,
    })
}

fn root_symbol_names(lib: &SymbolLib) -> impl Iterator<Item = &str> {
    lib.symbols.iter().filter(|symbol| !symbol.is_derived).map(|symbol| symbol.name.as_str())
}

fn lib_symbol_set_properties(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let mut edit = Edit::open(commit, args)?;
    let lib = commit.design().lib(edit.doc);
    let flat = lib.flatten(&edit.symbol);
    let symbol = &mut edit.symbol;
    let derived = symbol.is_derived;

    let drawing_args = [
        ("unit_count", args.opt_int("unit_count").is_some()),
        ("units_interchangeable", args.opt_bool("units_interchangeable").is_some()),
        ("unit_names", args.opt_texts("unit_names").is_some()),
        ("body_styles", args.opt_text("body_styles").is_some()),
        ("body_style_names", args.opt_texts("body_style_names").is_some()),
    ];
    if derived && let Some((arg, _)) = drawing_args.iter().find(|(_, given)| *given) {
        return Err(CommandError::argument(
            arg,
            format!("symbol {} derives from {}; its units and body styles are the parent's", symbol.name, symbol.parent_name),
        ));
    }
    if let Some(parent) = args.opt_text("parent") {
        if !derived {
            return Err(CommandError::argument("parent", format!("symbol {} is a root symbol; it has no parent", symbol.name)));
        }
        if parent.is_empty() {
            return Err(CommandError::argument("parent", "Derived symbol must have a parent selected".to_string()));
        }
        let parent = escape_string(parent, EscapeContext::LibId);
        if parent == symbol.name || !root_symbol_names(lib).any(|name| name == parent) {
            return Err(CommandError::argument("parent", format!("the library has no other root symbol {parent:?}")));
        }
        symbol.parent_name = parent;
    }

    let unit_count = match args.opt_int("unit_count") {
        Some(count @ 1..=64) => count as i32,
        Some(count) => return Err(CommandError::argument("unit_count", format!("{count} is outside 1 to 64"))),
        None => symbol.unit_count,
    };
    let interchangeable = args.opt_bool("units_interchangeable").unwrap_or(!symbol.units_locked || symbol.unit_count == 1);
    let unit_names: Vec<String> = match args.opt_texts("unit_names") {
        Some(names) if names.len() > unit_count as usize => {
            return Err(CommandError::argument("unit_names", format!("{} names for {unit_count} units", names.len())));
        }
        Some(names) => names.to_vec(),
        None => (1..=unit_count).map(|unit| symbol.unit_display_names.get(&unit).cloned().unwrap_or_default()).collect(),
    };
    let mut seen_sub_refs = BTreeSet::new();
    for (row, name) in unit_names.iter().enumerate() {
        let sub_ref = if name.is_empty() { letter_sub_reference(row as i32 + 1, u32::from(b'A')) } else { name.clone() };
        if !seen_sub_refs.insert(sub_ref.to_uppercase()) {
            return Err(CommandError::argument("unit_names", format!("The unit name '{sub_ref}' is already in use.")));
        }
    }

    let current_style = if symbol.demorgan {
        "demorgan"
    } else if symbol.body_style_names.len() > 1 {
        "custom"
    } else {
        "single"
    };
    let body_styles = args.opt_text("body_styles").unwrap_or(current_style);
    let body_style_names: Vec<String> = args
        .opt_texts("body_style_names")
        .map(<[String]>::to_vec)
        .unwrap_or_else(|| symbol.body_style_names.clone())
        .into_iter()
        .filter(|name| !name.is_empty())
        .collect();
    if body_styles == "custom" && body_style_names.len() < 2 {
        return Err(CommandError::argument("body_style_names", "Custom body styles must have at least 2 entries".to_string()));
    }

    let mut jumper_pin_groups = symbol.jumper_pin_groups.clone();
    if let Some(cells) = args.opt_texts("jumper_pin_groups") {
        jumper_pin_groups.clear();
        for (row, cell) in cells.iter().enumerate() {
            let mut group = BTreeSet::new();
            for token in cell.split([',', ' ', '\t', '\r', '\n']).filter(|token| !token.is_empty()) {
                if !has_pin_number(&flat, token) {
                    return Err(CommandError::argument(
                        "jumper_pin_groups",
                        format!("Pin '{token}' in jumper pin group {} does not exist in this symbol.", row + 1),
                    ));
                }
                group.insert(token.to_string());
            }
            jumper_pin_groups.push(group);
        }
    }

    if let Some(keywords) = args.opt_text("keywords") {
        symbol.keywords = keywords.to_string();
    }
    if !derived {
        symbol.set_unit_count(unit_count, true);
        symbol.units_locked = symbol.unit_count > 1 && !interchangeable;
        symbol.unit_display_names = unit_names
            .into_iter()
            .enumerate()
            .filter(|(_, name)| !name.is_empty())
            .map(|(row, name)| (row as i32 + 1, name))
            .collect::<BTreeMap<i32, String>>();
        match body_styles {
            "single" => {
                symbol.set_body_style_count(1, false, false);
                symbol.demorgan = false;
                symbol.body_style_names.clear();
            }
            "demorgan" => {
                symbol.set_body_style_count(2, false, true);
                symbol.demorgan = true;
                symbol.body_style_names.clear();
            }
            _ => {
                symbol.set_body_style_count(body_style_names.len() as i32, true, true);
                symbol.demorgan = false;
                symbol.body_style_names = body_style_names;
            }
        }
    }

    symbol.power = match args.opt_text("power") {
        Some("global") => PowerKind::Global,
        Some("local") => PowerKind::Local,
        Some(_) => PowerKind::Normal,
        None => symbol.power,
    };
    if symbol.power != PowerKind::Normal {
        let name = symbol.name.clone();
        symbol.field_mut(FieldId::Value).expect("a library symbol has every mandatory field").set_text(&name);
    }
    for (arg, flag) in [
        ("exclude_from_sim", &mut symbol.excluded_from_sim),
        ("exclude_from_bom", &mut symbol.excluded_from_bom),
        ("exclude_from_board", &mut symbol.excluded_from_board),
        ("exclude_from_pos_files", &mut symbol.excluded_from_pos_files),
        ("show_pin_numbers", &mut symbol.show_pin_numbers),
        ("show_pin_names", &mut symbol.show_pin_names),
        ("duplicate_pins_are_jumpers", &mut symbol.duplicate_pin_numbers_are_jumpers),
    ] {
        if let Some(value) = args.opt_bool(arg) {
            *flag = value;
        }
    }
    let inside = args.opt_bool("pin_names_inside").unwrap_or(symbol.pin_name_offset != 0);
    let offset = match args.opt_int("pin_name_offset") {
        Some(offset) => to_iu("pin_name_offset", offset)?,
        None => symbol.pin_name_offset,
    };
    symbol.pin_name_offset = match (inside, offset) {
        (false, _) => 0,
        (true, 0) => 20,
        (true, offset) => offset,
    };
    if let Some(filters) = args.opt_texts("footprint_filters") {
        symbol.fp_filters = filters.to_vec();
    }
    symbol.jumper_pin_groups = jumper_pin_groups;
    edit.store(commit);
    Ok(())
}

fn field_index(symbol: &LibSymbol, name: &str) -> Option<usize> {
    symbol.fields.iter().position(|field| field.display_name() == name)
}

/// The renumbering of the dialog's transfer: user fields get ordinals from 42 on, in their order.
fn renumber_user_fields(symbol: &mut LibSymbol) {
    let mut order: Vec<usize> = (0..symbol.fields.len()).filter(|&index| !symbol.fields[index].id.is_mandatory()).collect();
    order.sort_by_key(|&index| symbol.fields[index].ordinal());
    for (ordinal, index) in (42..).zip(order) {
        symbol.fields[index].ordinal = ordinal;
    }
}

fn lib_field_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let mut edit = Edit::open(commit, args)?;
    let flat = commit.design().lib(edit.doc).flatten(&edit.symbol);
    let symbol = &mut edit.symbol;
    let name = args.text("field");
    let inherited = flat.fields.iter().find(|field| field.display_name() == name).cloned();
    let owned_before = field_index(symbol, name).is_some();
    let index = match field_index(symbol, name) {
        Some(index) => index,
        None => {
            let field = match inherited.clone().filter(|_| symbol.is_derived) {
                Some(field) => field,
                None => {
                    let mut field = Field::new(FieldId::User, name, crate::sch::field::next_field_ordinal(&symbol.fields));
                    field.text.size = V2::new(mils_to_iu(50.0), mils_to_iu(50.0));
                    field.text.visible = false;
                    field
                }
            };
            symbol.fields.push(field);
            symbol.fields.len() - 1
        }
    };
    let id = symbol.fields[index].id;
    if id == FieldId::Value && symbol.power != PowerKind::Normal && args.opt_text("text").is_some() {
        return Err(CommandError::argument("text", format!("{} is a power symbol: its value is its name", symbol.name)));
    }
    if let Some(new_name) = args.opt_text("name") {
        if id.is_mandatory() {
            return Err(CommandError::argument("name", format!("{name} is a mandatory field; its name is fixed")));
        }
        if new_name != name && symbol.fields.iter().any(|other| other.display_name() == new_name) {
            return Err(CommandError::argument("name", format!("the symbol has a field {new_name:?} already")));
        }
        symbol.fields[index].set_name(new_name);
    }
    let field = &mut symbol.fields[index];
    if let Some(text) = args.opt_text("text") {
        field.set_text(text);
    }
    if let Some(visible) = args.opt_bool("visible") {
        field.text.visible = visible;
    }
    if let Some(show_name) = args.opt_bool("show_name") {
        field.show_name = show_name;
    }
    if let Some(at) = args.opt_point("at") {
        field.text.pos = point_iu("at", at)?;
    }
    if !field.id.is_mandatory() && field.name.is_empty() && !field.text.text.is_empty() {
        return Err(CommandError::argument("name", "Fields must have a name.".to_string()));
    }
    if field.id == FieldId::Reference && !symbol.is_derived && ref_des_prefix(&field.text.text).is_empty() {
        return Err(CommandError::argument("text", "References must start with a letter.".to_string()));
    }
    if symbol.is_derived && !owned_before && inherited.as_ref() == Some(&symbol.fields[index]) {
        symbol.fields.remove(index);
    }
    renumber_user_fields(symbol);
    edit.store(commit);
    Ok(())
}

fn lib_field_remove(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let mut edit = Edit::open(commit, args)?;
    let name = args.text("field");
    if MANDATORY_FIELDS.iter().any(|id| id.canonical_name() == name) {
        return Err(CommandError::argument("field", format!("The first {} fields are mandatory.", MANDATORY_FIELDS.len())));
    }
    let Some(index) = field_index(&edit.symbol, name) else {
        return Err(CommandError::argument("field", format!("symbol {} has no field {name:?} of its own", edit.symbol.name)));
    };
    edit.symbol.fields.remove(index);
    renumber_user_fields(&mut edit.symbol);
    edit.store(commit);
    Ok(())
}
