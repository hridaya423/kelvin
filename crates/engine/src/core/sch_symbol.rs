// Port of KiCad 10.0.8 eeschema/picksymbol.cpp (SCH_EDIT_FRAME::SelectUnit, SelectBodyStyle), with
// SCH_EDIT_TOOL::CycleBodyStyle (eeschema/tools/sch_edit_tool.cpp) and FindSymbolByRefAndUnit
// (eeschema/tools/sch_tool_utils.cpp).

use crate::kiid::Kiid;
use crate::sch::annotate::{Reference, SymbolFilter, set_unit_selection, sheet_symbols, symbol_ref};
use crate::sch::screen::SchItem;
use crate::sch::symbol::Symbol;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{Design, DocId, Item};
use super::sch_properties::current_sheet;
use super::{CommandError, sch_create, sch_edit};

pub(super) const SYMBOL_SET_UNIT: CommandDef = CommandDef {
    name: "symbol.set_unit",
    title: "Change a symbol's unit",
    description: "Changes the unit of a multi-unit symbol on the sheet path that the document is edited on, as KiCad's \
                  unit menu does. The unit count comes from the symbol library. A unit above the count becomes the \
                  last unit. When a symbol with the same reference already has the new unit, swap gives that symbol \
                  the old unit; without swap, both symbols have the new unit. Autoplaced fields are placed again.",
    args: &[
        ArgDef::new("id", ArgKind::Id, "The symbol.").required(),
        ArgDef::new("unit", ArgKind::Integer, "The new unit, from 1.").required(),
        ArgDef::new("swap", ArgKind::Bool, "Whether a symbol that already has the new unit takes the old unit.").default("false"),
    ],
    kicad_actions: &[],
    run: symbol_set_unit,
};

pub(super) const SYMBOL_SET_BODY_STYLE: CommandDef = CommandDef {
    name: "symbol.set_body_style",
    title: "Change a symbol's body style",
    description: "Changes the body style of a symbol, such as its De Morgan alternate, as KiCad's body style command \
                  does. Without a body style, the next one is taken, and the last one wraps to the first. A body style \
                  above the count becomes the last one. The symbol's pins follow the new body style.",
    args: &[
        ArgDef::new("id", ArgKind::Id, "The symbol.").required(),
        ArgDef::new("body_style", ArgKind::Integer, "The new body style, from 1; without it, the next one."),
    ],
    kicad_actions: &["eeschema.InteractiveEdit.toggleDeMorgan"],
    run: symbol_set_body_style,
};

fn symbol_of(commit: &Commit, id: Kiid) -> Result<(DocId, Symbol), CommandError> {
    let doc = commit.find(id)?;
    let found = match doc {
        DocId::Screen(_) => commit.design().screen(doc).items.iter().find(|item| item.uuid() == id),
        DocId::Board | DocId::SymbolLib(_) => None,
    };
    match found {
        Some(SchItem::Symbol(symbol)) => Ok((doc, symbol.clone())),
        _ => Err(CommandError::argument("id", format!("{id} is not a schematic symbol"))),
    }
}

fn positive(name: &str, value: i64) -> Result<i32, CommandError> {
    i32::try_from(value).ok().filter(|value| *value >= 1).ok_or_else(|| CommandError::argument(name, format!("{value} is not 1 or more")))
}

/// `FindSymbolByRefAndUnit`.
fn find_symbol_by_ref_and_unit(design: &Design, reference: &str, unit: i32) -> Option<Reference> {
    let schematic = design.schematic();
    for path in &schematic.hierarchy {
        let mut symbols: Vec<Reference> = Vec::new();
        sheet_symbols(&mut symbols, schematic, path, SymbolFilter::All, false);
        if let Some(found) = symbols.into_iter().find(|other| other.reference == reference && other.unit == unit) {
            return Some(found);
        }
    }
    None
}

/// `SCH_EDIT_FRAME::SelectUnit`, where `swap` answers the dialog for a unit that is already placed.
fn symbol_set_unit(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = args.id("id");
    let mut unit = positive("unit", args.int("unit"))?;
    let (doc, symbol) = symbol_of(commit, id)?;
    let unit_count = sch_create::cached_lib_symbol(commit, &symbol.lib_id)?.unit_count;
    if unit_count <= 1 {
        return Err(CommandError::Refused(format!("the library symbol {} has one unit", symbol.lib_id.format())));
    }
    let design = commit.design();
    let sheet = current_sheet(design, doc).cloned().ok_or_else(|| CommandError::Refused("the document is on no sheet path".to_string()))?;
    let current_unit = symbol.instance(&sheet.path).map_or(symbol.unit, |instance| instance.unit);
    if current_unit == unit {
        return Ok(());
    }
    unit = unit.min(unit_count);
    let other = find_symbol_by_ref_and_unit(design, &symbol_ref(&symbol, &sheet.path), unit);
    if let Some(other) = other.filter(|_| args.bool("swap")) {
        commit.modify(DocId::Screen(other.screen), other.symbol, |item| {
            if let Item::Sch(SchItem::Symbol(symbol)) = item {
                set_unit_selection(symbol, &other.sheet_path, current_unit);
                symbol.unit = current_unit;
            }
        })?;
    }
    let (_, mut symbol) = symbol_of(commit, id)?;
    symbol.unit = unit;
    set_unit_selection(&mut symbol, &sheet.path, unit);
    if symbol.fields_autoplaced {
        sch_edit::autoplace_placed_symbol(commit.design(), doc, &mut symbol);
    }
    commit.modify(doc, id, |slot| *slot = Item::Sch(SchItem::Symbol(symbol)))
}

/// `SCH_EDIT_TOOL::CycleBodyStyle` without a body style, and `SCH_EDIT_FRAME::SelectBodyStyle`.
fn symbol_set_body_style(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = args.id("id");
    let (doc, symbol) = symbol_of(commit, id)?;
    let name = symbol.sch_symbol_library_name();
    let count = commit
        .design()
        .lib_symbol(doc, &name)
        .ok_or_else(|| CommandError::Refused(format!("the schematic has no library symbol {name}")))?
        .body_style_count();
    let mut body_style = match args.opt_int("body_style") {
        Some(value) => positive("body_style", value)?,
        None if symbol.body_style + 1 > count => 1,
        None => symbol.body_style + 1,
    };
    if count <= 1 {
        return Err(CommandError::Refused(format!("the library symbol {name} has one body style")));
    }
    if body_style == symbol.body_style {
        return Ok(());
    }
    body_style = body_style.min(count);
    commit.modify(doc, id, |item| {
        if let Item::Sch(SchItem::Symbol(symbol)) = item {
            symbol.body_style = body_style;
        }
    })
}
