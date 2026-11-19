// Port of KiCad 10.0.8 pcbnew/tools/pcb_group_tool.cpp (Group, canGroupItem), common/tool/group_tool.cpp (Ungroup)
// and pcbnew/board_item.cpp (IsGroupableType).

use crate::kiid::Kiid;
use crate::pcb::group::Group;
use crate::pcb::item::Drawing;
use crate::pcb::zone::TeardropType;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_item::BoardItem;
use super::pcb_property::is_locked;
use super::CommandError;

pub(super) const GROUP: CommandDef = CommandDef {
    name: "board_item.group",
    title: "Group items",
    description: "Makes a new unnamed group of the board items, as KiCad's Group Items does: footprint children, \
                  targets and teardrop zones (which KiCad's selection never holds) cannot be grouped and are left out; an item that is in a group or a tuning pattern leaves \
                  it; the group is locked when one of its items is. Fewer than two items that can be grouped make \
                  no group and are refused.",
    args: &[ArgDef::new("ids", ArgKind::Ids, "The top-level board items to group.").required()],
    kicad_actions: &["common.Interactive.group"],
    run: group,
};

pub(super) const UNGROUP: CommandDef = CommandDef {
    name: "board_item.ungroup",
    title: "Ungroup items",
    description: "Removes the groups and tuning patterns among the items, as KiCad's Ungroup Items does: their \
                  members stay where they are, in no group. Items that are not groups are left alone.",
    args: &[ArgDef::new("ids", ArgKind::Ids, "The groups to remove.").required()],
    kicad_actions: &["common.Interactive.ungroup"],
    run: ungroup,
};

/// The top-level board item `id`, or `None` for a footprint child.
fn top_level(commit: &Commit, id: Kiid) -> Result<Option<BoardItem>, CommandError> {
    let design = commit.design();
    if let Some(slot) = design.locate(DocId::Board, id) {
        return match design.get(DocId::Board, slot) {
            Item::Board(item) => Ok(Some(item)),
            Item::Sch(_) => Err(CommandError::Refused(format!("{id} is not a board item"))),
        };
    }
    if design.board_items().any(|(_, item)| super::pcb_item::ids(item).contains(&id)) {
        return Ok(None);
    }
    Err(CommandError::UnknownItem(id))
}

/// `PCB_GROUP_TOOL::Group` in the board editor.
fn group(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let mut members = Vec::new();
    for &id in args.ids("ids") {
        match top_level(commit, id)? {
            Some(BoardItem::Drawing(Drawing::Target(_))) | None => {}
            Some(BoardItem::Zone(zone)) if zone.teardrop_type != TeardropType::None && !commit.design().pcb().legacy_teardrops => {}
            Some(_) if !members.contains(&id) => members.push(id),
            Some(_) => {}
        }
    }
    if members.len() < 2 {
        return Err(CommandError::argument("ids", "a group needs two items that can be grouped".to_string()));
    }
    let mut locked = false;
    for &id in &members {
        locked |= is_locked(commit.design(), id)?;
    }
    for &id in &members {
        if let Some(existing) = commit.design().parent_group(DocId::Board, id) {
            commit.modify(DocId::Board, existing, |item| {
                if let Some(old) = item.members_mut() {
                    old.retain(|member| *member != id);
                }
            })?;
        }
    }
    let group = Group { name: String::new(), uuid: Kiid::random(), locked, lib_id: None, members };
    commit.add(DocId::Board, Item::Board(BoardItem::Group(group)))
}

/// `GROUP_TOOL::Ungroup`: each group goes; its members stay.
fn ungroup(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    for &id in args.ids("ids") {
        if matches!(top_level(commit, id)?, Some(BoardItem::Group(_) | BoardItem::Generator(_))) {
            commit.remove(DocId::Board, id)?;
        }
    }
    Ok(())
}
