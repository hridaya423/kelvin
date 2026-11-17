use std::collections::BTreeMap;

use crate::sch::LibSymbol;
use crate::sch::screen::SchItem;

use super::args::{ArgDef, ArgKind, Args};
use super::commit::Commit;
use super::design::{DocId, Item};
use super::{CommandError, item_properties, pcb_item, sch_item, variants};

pub struct CommandDef {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub args: &'static [ArgDef],
    pub kicad_actions: &'static [&'static str],
    pub run: fn(&mut Commit, &Args) -> Result<(), CommandError>,
}

pub static COMMANDS: &[CommandDef] = &[
    CommandDef {
        name: "item.add",
        title: "Add items",
        description: "Adds items written as KiCad file text to a document, as a paste does: a group keeps only members \
                      from the same text, and a symbol needs its library symbol in the document or in a (lib_symbols ...) \
                      list in the text. On a board, a net name that the board lacks is added. Every uuid must be new \
                      to the document.",
        args: &[
            ArgDef::new("document", ArgKind::Text, "The document, as summary names it.").required(),
            ArgDef::new("text", ArgKind::Text, "One or more items in KiCad file syntax, such as (wire (pts (xy 0 0) (xy 10 0)) (uuid \"…\")).")
                .required(),
        ],
        kicad_actions: &["common.Interactive.paste"],
        run: item_add,
    },
    CommandDef {
        name: "item.delete",
        title: "Delete items",
        description: "Deletes items. Deleting a group or a generator deletes its members; an item in a group leaves \
                      the group. Wires are not merged and junctions stay.",
        args: &[ArgDef::new("ids", ArgKind::Ids, "The items to delete.").required()],
        kicad_actions: &["common.Interactive.delete"],
        run: item_delete,
    },
    CommandDef {
        name: "item.move",
        title: "Move items",
        description: "Moves items by an offset in nanometres; moving a group or a generator moves its members. \
                      Connected wires and tracks do not follow. A schematic offset is a multiple of 100 nm.",
        args: &[
            ArgDef::new("ids", ArgKind::Ids, "The items to move.").required(),
            ArgDef::new("dx", ArgKind::Integer, "The offset to the right, in nanometres.").default("0"),
            ArgDef::new("dy", ArgKind::Integer, "The offset down, in nanometres.").default("0"),
        ],
        kicad_actions: &["eeschema.InteractiveMove.move", "pcbnew.InteractiveMove.move"],
        run: item_move,
    },
    CommandDef {
        name: "item.replace",
        title: "Replace item",
        description: "Replaces one item with new KiCad file text of the same kind and uuid, as the item query writes it. \
                      A group or a generator keeps its members.",
        args: &[
            ArgDef::new("id", ArgKind::Id, "The item to replace.").required(),
            ArgDef::new("text", ArgKind::Text, "The new item in KiCad file syntax.").required(),
        ],
        kicad_actions: &[],
        run: item_replace,
    },
    CommandDef {
        name: "item.set",
        title: "Set property",
        description: "Sets one property of an item as the properties panel does, with the side effects of KiCad's setter.                       The item.properties query lists the properties with type, unit, choices, and whether they are writable.                       A length is in nanometres (a multiple of 100 in a schematic), an angle in degrees, a choice by name or                       number, a colour as {r, g, b, a} between 0 and 1, an optional value as null or a number.",
        args: &[
            ArgDef::new("id", ArgKind::Id, "The item.").required(),
            ArgDef::new("property", ArgKind::Text, "The property name, as item.properties lists it.").required(),
            ArgDef::new("value", ArgKind::Json, "The new value.").required(),
        ],
        kicad_actions: &["eeschema.InteractiveEdit.properties", "pcbnew.InteractiveEdit.properties"],
        run: item_set,
    },
    CommandDef {
        name: "variant.add",
        title: "Add design variant",
        description: "Adds a design variant to the schematic or the board and makes it the current variant, as KiCad's \
                      new-variant dialog does. The name is trimmed; it must not be empty, \"< Default >\", or a name that \
                      exists without regard to case.",
        args: &[
            ArgDef::new("editor", ArgKind::Text, "The variant list: schematic or board.").required().values(variants::EDITORS),
            ArgDef::new("name", ArgKind::Text, "The new variant name.").required(),
            ArgDef::new("description", ArgKind::Text, "An optional description."),
        ],
        kicad_actions: &["eeschema.EditorControl.addVariant"],
        run: variants::variant_add,
    },
    CommandDef {
        name: "variant.delete",
        title: "Remove design variant",
        description: "Removes a design variant: the list, the description, and the variant data of every symbol and sheet \
                      instance or every footprint lose it. The current variant becomes the default when it was this one.",
        args: &[
            ArgDef::new("editor", ArgKind::Text, "The variant list: schematic or board.").required().values(variants::EDITORS),
            ArgDef::new("name", ArgKind::Text, "The variant name.").required(),
        ],
        kicad_actions: &["eeschema.EditorControl.removeVariant"],
        run: variants::variant_delete,
    },
    CommandDef {
        name: "variant.rename",
        title: "Rename design variant",
        description: "Renames a design variant in the list, its description, the current variant, and every instance or \
                      footprint that holds it.",
        args: &[
            ArgDef::new("editor", ArgKind::Text, "The variant list: schematic or board.").required().values(variants::EDITORS),
            ArgDef::new("name", ArgKind::Text, "The variant name.").required(),
            ArgDef::new("new_name", ArgKind::Text, "The new name.").required(),
        ],
        kicad_actions: &[],
        run: variants::variant_rename,
    },
    CommandDef {
        name: "variant.copy",
        title: "Copy design variant",
        description: "Makes a new design variant with the data of an existing one in every instance or footprint. The new \
                      variant takes the source's description unless one is given.",
        args: &[
            ArgDef::new("editor", ArgKind::Text, "The variant list: schematic or board.").required().values(variants::EDITORS),
            ArgDef::new("name", ArgKind::Text, "The source variant.").required(),
            ArgDef::new("new_name", ArgKind::Text, "The new variant name.").required(),
            ArgDef::new("description", ArgKind::Text, "An optional description for the new variant."),
        ],
        kicad_actions: &[],
        run: variants::variant_copy,
    },
    CommandDef {
        name: "variant.set_description",
        title: "Edit variant description",
        description: "Sets the description of a design variant; an empty description removes it. A schematic description \
                      is saved in the project file.",
        args: &[
            ArgDef::new("editor", ArgKind::Text, "The variant list: schematic or board.").required().values(variants::EDITORS),
            ArgDef::new("name", ArgKind::Text, "The variant name.").required(),
            ArgDef::new("description", ArgKind::Text, "The description.").required(),
        ],
        kicad_actions: &["eeschema.EditorControl.editVariantDescription"],
        run: variants::variant_set_description,
    },
    CommandDef {
        name: "variant.set_current",
        title: "Select design variant",
        description: "Selects the current design variant of the schematic or the board; an empty name or \"< Default >\" \
                      selects the default variant. No file stores the current variant.",
        args: &[
            ArgDef::new("editor", ArgKind::Text, "The variant list: schematic or board.").required().values(variants::EDITORS),
            ArgDef::new("name", ArgKind::Text, "The variant name.").required(),
        ],
        kicad_actions: &[],
        run: variants::variant_set_current,
    },
    CommandDef {
        name: "variant.set_attribute",
        title: "Set variant attribute",
        description: "Sets DNP or an exclusion of a symbol or sheet instance, or of a footprint, for one design variant, \
                      as KiCad's setters do: a variant that the instance lacks is made only when the value differs from \
                      the item's own. An empty variant sets the item's own attribute. A sheet's board exclusion has no \
                      variant; a footprint has dnp, exclude_from_bom, and exclude_from_pos_files.",
        args: &[
            ArgDef::new("id", ArgKind::Id, "A symbol, sheet, or footprint.").required(),
            ArgDef::new("variant", ArgKind::Text, "The variant name; empty for the item's own attribute.").default("\"\""),
            ArgDef::new("attribute", ArgKind::Text, "The attribute.").required().values(variants::ATTRIBUTES),
            ArgDef::new("value", ArgKind::Json, "true or false.").required(),
            ArgDef::new("sheet_path", ArgKind::Text, "The sheet path of the instance, such as /uuid/uuid; the first path that shows the item's sheet by default."),
        ],
        kicad_actions: &[],
        run: variants::variant_set_attribute,
    },
    CommandDef {
        name: "variant.set_field",
        title: "Set variant field",
        description: "Sets the text of one field of a symbol or sheet instance, or of a footprint, for one design variant. \
                      A symbol or sheet variant holds the text only while it differs from the field's own text. The \
                      reference has no variant value.",
        args: &[
            ArgDef::new("id", ArgKind::Id, "A symbol, sheet, or footprint.").required(),
            ArgDef::new("variant", ArgKind::Text, "The variant name; empty for the field's own text of a symbol or sheet.").default("\"\""),
            ArgDef::new("field", ArgKind::Text, "The field name, such as Value.").required(),
            ArgDef::new("text", ArgKind::Text, "The new text.").required(),
            ArgDef::new("sheet_path", ArgKind::Text, "The sheet path of the instance, such as /uuid/uuid; the first path that shows the item's sheet by default."),
        ],
        kicad_actions: &[],
        run: variants::variant_set_field,
    },
];

pub fn find_command(name: &str) -> Option<&'static CommandDef> {
    COMMANDS.iter().find(|def| def.name == name)
}

struct ParsedText {
    items: Vec<Item>,
    lib_symbols: BTreeMap<String, LibSymbol>,
    nets: Option<Vec<String>>,
}

fn parse_text(commit: &Commit, doc: DocId, text: &str) -> Result<ParsedText, CommandError> {
    match doc {
        DocId::Screen(_) => {
            let (items, lib_symbols) = sch_item::parse_text(text).map_err(CommandError::Text)?;
            Ok(ParsedText { items: items.into_iter().map(Item::Sch).collect(), lib_symbols, nets: None })
        }
        DocId::Board => {
            let (items, nets) = pcb_item::parse_text(commit.design().pcb(), text).map_err(CommandError::Text)?;
            Ok(ParsedText { items: items.into_iter().map(Item::Board).collect(), lib_symbols: BTreeMap::new(), nets: Some(nets) })
        }
    }
}

/// Stages what the items need besides themselves: the library symbol of each symbol that the document's cache lacks,
/// and the board's net list with the new nets of the text.
fn stage(commit: &mut Commit, doc: DocId, parsed: &ParsedText) -> Result<(), CommandError> {
    if let Some(nets) = &parsed.nets {
        commit.set_nets(nets.clone());
    }
    stage_lib_symbols(commit, doc, &parsed.items, &parsed.lib_symbols)
}

/// Puts the library symbol of each symbol into the document's cache when the cache lacks it.
fn stage_lib_symbols(commit: &mut Commit, doc: DocId, items: &[Item], lib_symbols: &BTreeMap<String, LibSymbol>) -> Result<(), CommandError> {
    for item in items {
        let Item::Sch(SchItem::Symbol(symbol)) = item else { continue };
        let name = symbol.sch_symbol_library_name();
        if commit.design().lib_symbol(doc, &name).is_none()
            && let Some(lib_symbol) = lib_symbols.get(&name)
        {
            commit.insert_lib_symbol(doc, &name, lib_symbol.clone())?;
        }
    }
    Ok(())
}

fn item_add(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let doc = commit.design().document(args.text("document"))?;
    let parsed = parse_text(commit, doc, args.text("text"))?;
    if parsed.items.is_empty() {
        return Err(CommandError::argument("text", "the text holds no item".to_string()));
    }
    stage(commit, doc, &parsed)?;
    for item in parsed.items {
        commit.add(doc, item)?;
    }
    Ok(())
}

fn item_delete(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    for (doc, id) in commit.expand_groups(args.ids("ids"))? {
        if commit.design().locate(doc, id).is_some() {
            commit.remove(doc, id)?;
        }
    }
    Ok(())
}

fn item_move(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    for (doc, id) in commit.expand_groups(args.ids("ids"))? {
        let delta = commit.design().offset(doc, args.int("dx"), args.int("dy"))?;
        commit.modify(doc, id, |item| item.move_by(delta))?;
    }
    Ok(())
}

fn item_replace(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = args.id("id");
    let doc = commit.find(id)?;
    let mut parsed = parse_text(commit, doc, args.text("text"))?;
    if parsed.items.len() != 1 {
        return Err(CommandError::argument("text", format!("the text holds {} items, not one", parsed.items.len())));
    }
    let mut item = parsed.items.remove(0);
    if item.uuid() != id {
        return Err(CommandError::argument("text", format!("the item's uuid is {}, not {id}", item.uuid())));
    }
    let slot = commit.design().locate(doc, id).ok_or(CommandError::UnknownItem(id))?;
    let current = commit.design().get(doc, slot);
    if item.kind() != current.kind() {
        return Err(CommandError::argument("text", format!("the item is a {}, and {id} is a {}", item.kind(), current.kind())));
    }
    if let (Some(new), Some(old)) = (item.members_mut(), current.members()) {
        new.clone_from(old);
    }
    parsed.items = vec![item];
    stage(commit, doc, &parsed)?;
    let item = parsed.items.remove(0);
    commit.modify(doc, id, |slot| *slot = item)
}

fn item_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = args.id("id");
    let doc = commit.find(id)?;
    let slot = commit.design().locate(doc, id).ok_or(CommandError::UnknownItem(id))?;
    let mut item = commit.design().get(doc, slot);
    item_properties::set_property(commit.design(), doc, &mut item, args.text("property"), args.json("value"))?;
    commit.modify(doc, id, |slot| *slot = item)
}
