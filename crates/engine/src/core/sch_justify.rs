// Port of KiCad 10.0.8 eeschema/tools/sch_edit_tool.cpp (SCH_EDIT_TOOL::JustifyText).

use crate::sch::common::HAlign;
use crate::sch::label::LabelKind;
use crate::sch::screen::SchItem;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::sch_properties::{field_index, field_parent, fields_mut};
use super::CommandError;

pub(super) const TEXT_JUSTIFY: CommandDef = CommandDef {
    name: "text.justify",
    effects: &[],
    title: "Justify texts and fields",
    description: "Sets the horizontal justification of texts, text boxes, horizontal local labels, or fields, as \
                  KiCad's Left, Center, and Right Justify commands do. Other labels, vertical local labels, and other \
                  items stay as they are. With `field`, each id is a symbol, sheet, or label whose named field is \
                  justified, and the owner's fields are no longer autoplaced.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The texts, text boxes, and labels, or the owners of the fields.").required(),
        ArgDef::new("justify", ArgKind::Text, "The horizontal justification.").values(&["left", "center", "right"]).required(),
        ArgDef::new("field", ArgKind::Text, "The name of the field to justify on each owner."),
    ],
    kicad_actions: &["common.Control.leftJustify", "common.Control.centerJustify", "common.Control.rightJustify"],
    run: text_justify,
};

fn text_justify(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let h_align = match args.text("justify") {
        "left" => HAlign::Left,
        "center" => HAlign::Center,
        _ => HAlign::Right,
    };
    for &id in args.ids("ids") {
        let doc = commit.find(id)?;
        let found = match doc {
            DocId::Screen(_) => commit.design().screen(doc).items.iter().find(|item| item.uuid() == id).cloned(),
            DocId::Board | DocId::DrawingSheet | DocId::Footprint(_) | DocId::SymbolLib(_) => None,
        };
        let Some(mut item) = found else {
            return Err(CommandError::argument("ids", format!("{id} is not a schematic item")));
        };
        match args.opt_text("field") {
            Some(name) => {
                let Some(parent) = field_parent(&item) else {
                    return Err(CommandError::argument("ids", format!("{id} is not a schematic symbol, sheet, or label")));
                };
                let Some(index) = field_index(&mut item, parent, name) else {
                    return Err(CommandError::argument("field", format!("{id} has no field named {name:?}")));
                };
                fields_mut(&mut item)[index].text.h_align = h_align;
                match &mut item {
                    SchItem::Symbol(symbol) => symbol.fields_autoplaced = false,
                    SchItem::Sheet(sheet) => sheet.fields_autoplaced = false,
                    SchItem::Label(label) => label.fields_autoplaced = false,
                    _ => unreachable!("field_parent admits symbols, sheets and labels only"),
                }
            }
            None => match &mut item {
                SchItem::Text(text) => text.text.h_align = h_align,
                SchItem::TextBox(text_box) => text_box.text.h_align = h_align,
                SchItem::Label(label) if label.kind == LabelKind::Local && label.text.angle == 0.0 => label.text.h_align = h_align,
                _ => continue,
            },
        }
        commit.modify(doc, id, |slot| *slot = Item::Sch(item))?;
    }
    Ok(())
}
