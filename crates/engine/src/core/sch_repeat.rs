// Port of KiCad 10.0.8 eeschema/tools/sch_edit_tool.cpp (SCH_EDIT_TOOL::RepeatDrawItem), with SCH_ITEM::Duplicate
// (eeschema/sch_item.cpp), SCH_LABEL_BASE::IncrementLabel (eeschema/sch_label.cpp), IncrementString
// (common/increment.cpp), and the defaults of drawing.default_repeat_offset_x, default_repeat_offset_y, and
// repeat_label_increment (eeschema/eeschema_settings.cpp).

use crate::kiid::Kiid;
use crate::sch::screen::SchItem;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use crate::sch::annotate::{self, AnnotateScope, SymbolFilter};

use super::sch_annotate::{AnnotateOptions, annotate_symbols};
use super::sch_edit::{Target, clean_up_selection, selection};
use super::{CommandError, sch_item};

pub(super) const ITEM_REPEAT: CommandDef = CommandDef {
    name: "item.repeat",
    title: "Repeat items",
    description: "Adds a copy of each item, moved by an offset, as KiCad's repeat of the last drawn items does: a \
                  label's last number goes up by the increment, unless it would go below zero. The copies get new \
                  identifiers; wires that a copy shorts are trimmed, junctions are added, and wires are cleaned up. \
                  A symbol copy moves by the offset too, where KiCad moves it with the cursor, and loses its \
                  annotation and is annotated on the sheet as KiCad's automatic annotation does. A sheet copy uses \
                  the same file and keeps the source's page numbers, as KiCad's copy keeps its instances; its symbols \
                  get instances on the new sheet paths. Groups are refused: KiCad's copy of a group holds the members \
                  of the source.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The items to repeat, all on one sheet.").required(),
        ArgDef::new("dx", ArgKind::Integer, "The offset to the right, in nanometres, a multiple of 100.").default("0"),
        ArgDef::new("dy", ArgKind::Integer, "The offset down, in nanometres, a multiple of 100.").default("2540000"),
        ArgDef::new("increment", ArgKind::Integer, "The step of a label's last number.").default("1"),
        ArgDef::new("annotate", ArgKind::Bool, "Annotate a symbol copy, as automatic annotation does; false keeps the source's reference.").default("true"),
    ],
    kicad_actions: &["eeschema.InteractiveEdit.repeatDrawItem"],
    run: item_repeat,
};

/// `IncrementString`: the last run of digits steps by `increment` with its width kept; a text without digits stays
/// as it is. `None` when the number would go below zero or does not fit the 32-bit `long` of MSVC.
pub(super) fn increment_string(name: &str, increment: i64) -> Option<String> {
    let chars: Vec<char> = name.chars().collect();
    let suffix_start = chars.iter().rposition(|c| c.is_ascii_digit()).map_or(0, |last| last + 1);
    let digits_start = chars[..suffix_start].iter().rposition(|c| !c.is_ascii_digit()).map_or(0, |other| other + 1);
    if digits_start == suffix_start {
        return Some(name.to_string());
    }
    let digits: String = chars[digits_start..suffix_start].iter().collect();
    let number = digits.parse::<i32>().ok()?.wrapping_add(increment as i32);
    if number <= -1 {
        return None;
    }
    let prefix: String = chars[..digits_start].iter().collect();
    let suffix: String = chars[suffix_start..].iter().collect();
    Some(format!("{prefix}{number:0width$}{suffix}", width = digits.len()))
}

/// `Duplicate`: a new uuid for the item. KiCad's copies of pins, sheet pins and table cells keep the source's uuids;
/// they get new ones here, which the engine's one-owner rule for identifiers needs.
fn set_new_uuid(item: &mut SchItem) {
    sch_item::set_uuid(item, Kiid::random());
    match item {
        SchItem::Symbol(symbol) => symbol.pins.iter_mut().for_each(|pin| pin.uuid = Kiid::random()),
        SchItem::Sheet(sheet) => sheet.pins.iter_mut().for_each(|pin| pin.uuid = Kiid::random()),
        SchItem::Table(table) => table.cells.iter_mut().for_each(|cell| cell.uuid = Kiid::random()),
        _ => {}
    }
}

fn item_repeat(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let (doc, targets) = selection(commit, args.ids("ids"))?;
    let delta = commit.design().offset(doc, args.int("dx"), args.int("dy"))?;
    let increment = args.int("increment");
    let DocId::Screen(screen) = doc else { unreachable!("a selection is on a screen") };
    let current = commit.design().schematic().hierarchy.iter().find(|path| path.screen == screen).cloned();
    let mut copies = Vec::new();
    for target in targets {
        let Target::Item(id) = target else {
            return Err(CommandError::argument("ids", "a sheet pin is not repeated by this command".to_string()));
        };
        let screen = commit.design().screen(doc);
        let mut item = screen.items.iter().find(|item| item.uuid() == id).cloned().ok_or(CommandError::UnknownItem(id))?;
        if matches!(item, SchItem::Group(_)) {
            return Err(CommandError::argument("ids", format!("{id} is a {}, which this command does not repeat", sch_item::kind(&item))));
        }
        set_new_uuid(&mut item);
        if let SchItem::Label(label) = &mut item
            && let Some(text) = increment_string(&label.text.text, increment)
        {
            label.text.text = text;
        }
        let annotated = match (&mut item, &current) {
            (SchItem::Symbol(symbol), Some(_)) if args.bool("annotate") => {
                annotate::clear_annotation(symbol, None, false);
                true
            }
            _ => false,
        };
        sch_item::move_item(&mut item, delta);
        let copy = item.uuid();
        copies.push(Target::Item(copy));
        let sheet = matches!(item, SchItem::Sheet(_));
        commit.add(doc, Item::Sch(item))?;
        if sheet {
            super::sch_create::add_new_symbol_instances(commit, copy)?;
        }
        if let Some(current) = current.as_ref().filter(|_| annotated) {
            let settings = commit.design().annotation;
            let options = AnnotateOptions {
                scope: AnnotateScope::Selection,
                order: settings.sort_order,
                method: settings.method,
                start_number: settings.start_number,
                recursive: true,
                reset: false,
                regroup: false,
                filter: SymbolFilter::NonPower,
            };
            annotate_symbols(commit, current, &[copy], &[], options)?;
        }
    }
    clean_up_selection(commit, doc, &copies)
}

#[cfg(test)]
mod tests;
