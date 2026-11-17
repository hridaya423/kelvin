// Port of KiCad 10.0.8 eeschema/tools/sch_edit_tool.cpp (SetAttribute), with CollectOtherUnits
// (eeschema/sch_collectors.cpp), SCH_SYMBOL::IsAnnotated (eeschema/sch_symbol.cpp), and the attribute getters and
// setters of SCH_SYMBOL, SCH_SHEET and SCH_RULE_AREA for the default variant.

use crate::kiid::Kiid;
use crate::sch::annotate::{Reference, SymbolFilter, sheet_symbols, symbol_ref};
use crate::sch::hierarchy::SheetPath;
use crate::sch::screen::SchItem;
use crate::sch::symbol::Symbol;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{Design, DocId, Item};
use super::CommandError;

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
