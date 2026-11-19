// Port of KiCad 10.0.8 pcbnew/footprint_edit_frame.cpp, pcbnew/footprint_editor_utils.cpp and
// pcbnew/footprint_libraries_utils.cpp: the footprint editor's document, a library footprint that the editor holds on
// its own board and stages as a whole for every change of a child (BOARD_COMMIT in the footprint editor).

mod check;
mod items;
mod library;
mod pads;
mod properties;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::footprint::{Footprint, StackupMode};
use crate::pcb::group::Group;
use crate::pcb::item::Drawing;
use crate::pcb::layer::{
    B_ADHES, B_CRTYD, B_CU, B_FAB, B_MASK, B_PASTE, B_SILKS, CMTS_USER, DWGS_USER, ECO1_USER, ECO2_USER, EDGE_CUTS, F_ADHES, F_CRTYD, F_CU, F_FAB, F_MASK, F_PASTE,
    F_SILKS, IN1_CU, Lset, MARGIN,
};
use crate::pcb::pad::Pad;
use crate::pcb::point::Point;
use crate::pcb::text::Field;
use crate::pcb::zone::Zone;

use super::commit::{Commit, Picker};
use super::design::{Design, DocId, Item};
use super::pcb_item::{BoardItem, BoardRef};
use super::{CommandError, Diff, ItemChange};

pub(super) use check::CHECK;
pub(super) use items::{ITEM_ADD, ITEM_DELETE, ITEM_DUPLICATE, ITEM_FLIP, ITEM_MIRROR, ITEM_MOVE, ITEM_REPLACE, ITEM_ROTATE};
pub(super) use library::{CLOSE, DELETE, DUPLICATE, EDIT, IMPORT, NEW, PASTE, RENAME, REVERT, SAVE_AS};
pub(super) use pads::{APPLY_PAD_SETTINGS, COPY_PAD_SETTINGS, PLACE_PAD, PUSH_PAD_SETTINGS, RENUMBER_PADS};
pub(super) use properties::SET_PROPERTIES;

/// A child of a footprint, as the footprint editor addresses it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Child<'a> {
    Field(&'a Field),
    Pad(&'a Pad),
    Drawing(&'a Drawing),
    Zone(&'a Zone),
    Point(&'a Point),
    Group(&'a Group),
}

/// The kinds of `child_kind` that no board item has.
pub const CHILD_KINDS: &[&str] = &["property", "pad", "fp_line", "fp_rect", "fp_arc", "fp_circle", "fp_poly", "fp_curve", "fp_text", "fp_text_box"];

/// The footprint file token of a child.
pub fn child_kind(child: Child) -> &'static str {
    match child {
        Child::Field(_) => "property",
        Child::Pad(_) => "pad",
        Child::Drawing(drawing) => match BoardRef::Drawing(drawing).kind() {
            "gr_line" => "fp_line",
            "gr_rect" => "fp_rect",
            "gr_arc" => "fp_arc",
            "gr_circle" => "fp_circle",
            "gr_poly" => "fp_poly",
            "gr_curve" => "fp_curve",
            "gr_text" => "fp_text",
            "gr_text_box" => "fp_text_box",
            other => other,
        },
        Child::Zone(_) => "zone",
        Child::Point(_) => "point",
        Child::Group(_) => "group",
    }
}

/// Every child of the footprint with its uuid, in the order of `pcb_item::ids`.
pub fn children(footprint: &Footprint) -> Vec<(Kiid, Child<'_>)> {
    let mut out: Vec<(Kiid, Child)> = Vec::new();
    out.extend(footprint.fields.iter().map(|field| (field.text.uuid, Child::Field(field))));
    out.extend(footprint.pads.iter().map(|pad| (pad.uuid, Child::Pad(pad))));
    out.extend(footprint.drawings.iter().map(|drawing| (drawing.uuid(), Child::Drawing(drawing))));
    out.extend(footprint.zones.iter().map(|zone| (zone.uuid, Child::Zone(zone))));
    out.extend(footprint.points.iter().map(|point| (point.uuid, Child::Point(point))));
    out.extend(footprint.groups.iter().map(|group| (group.uuid, Child::Group(group))));
    out
}

/// The position of a child in internal units and its label for the `items` query: a pad's number, a field's name
/// and text, a group's name, and the label of a drawing as the board lists it.
pub fn child_position_and_label(child: Child) -> (Option<V2>, String) {
    match child {
        Child::Field(field) => (Some(field.text.base.pos), format!("{}: {}", field.name(), field.text.base.text)),
        Child::Pad(pad) => (Some(pad.pos), pad.number.clone()),
        Child::Drawing(drawing) => (super::pcb_item::position(BoardRef::Drawing(drawing)), super::pcb_item::label(BoardRef::Drawing(drawing), &Board::default())),
        Child::Zone(zone) => (super::pcb_item::position(BoardRef::Zone(zone)), zone.name.clone()),
        Child::Point(point) => (Some(point.pos), String::new()),
        Child::Group(group) => (None, group.name.clone()),
    }
}

/// `FOOTPRINT_EDITOR_SETTINGS`' default of `design_settings.user_layer_count`, with no `default_footprint_layer_names`.
const USER_DEFINED_LAYER_COUNT: usize = 4;

/// `FOOTPRINT_EDIT_FRAME::AddFootprintToBoard` and `updateEnabledLayers`: the board that the footprint editor shows,
/// which holds the footprint alone.
pub fn editor_board(footprint: &Footprint) -> Board {
    let mut board = Board::default();
    let mut enabled = Lset::of(&[
        B_ADHES, F_ADHES, B_PASTE, F_PASTE, B_SILKS, F_SILKS, B_MASK, F_MASK, B_CRTYD, F_CRTYD, B_FAB, F_FAB, DWGS_USER, CMTS_USER, ECO1_USER, ECO2_USER,
        EDGE_CUTS, MARGIN,
    ]);
    board.set_copper_layer_count(footprint.stackup_layers.copper_only().count() as i32);
    match footprint.stackup_mode {
        StackupMode::ExpandInnerLayers => {
            enabled = enabled.or(Lset::of(&[F_CU, IN1_CU, B_CU]));
            board.layers[IN1_CU.0 as usize].user_name = "Inner layers".to_string();
        }
        StackupMode::CustomLayers => board.layers[IN1_CU.0 as usize].user_name = String::new(),
    }
    enabled = enabled.or(footprint.stackup_layers);
    let child_layers = footprint
        .fields
        .iter()
        .map(|field| Lset::of(&[field.text.layer]))
        .chain(footprint.pads.iter().map(|pad| pad.padstack.layer_set))
        .chain(footprint.drawings.iter().map(|drawing| Lset::of(&[drawing.layer()])))
        .chain(footprint.zones.iter().map(|zone| zone.layers))
        .chain(footprint.points.iter().map(|point| Lset::of(&[point.layer])));
    for layers in child_layers {
        enabled = enabled.or(layers.and(Lset::user_defined_layers()));
    }
    enabled = enabled.or(Lset::of(&Lset::user_defined_layers().seq()[..USER_DEFINED_LAYER_COUNT]));
    board.set_enabled_layers(enabled);
    board.footprints.push(footprint.clone());
    board
}

/// The changes of the children of each library footprint that the pickers touch, so that a caller of the footprint
/// editor learns which pad, field or graphic changed, besides the footprint itself.
pub(super) fn child_changes(design: &Design, pickers: &[Picker], diff: &mut Diff) {
    let mut before: BTreeMap<usize, Option<&Footprint>> = BTreeMap::new();
    for picker in pickers {
        match picker {
            Picker::New { doc: DocId::Footprint(index), .. } => {
                before.entry(*index).or_insert(None);
            }
            Picker::Deleted { doc: DocId::Footprint(index), item: Item::Board(BoardItem::Footprint(footprint)), .. }
            | Picker::Changed { doc: DocId::Footprint(index), item: Item::Board(BoardItem::Footprint(footprint)), .. } => {
                before.entry(*index).or_insert(Some(footprint));
            }
            _ => {}
        }
    }
    for (index, old) in before {
        let entry = &design.library_footprints[index];
        let document = entry.lib_id();
        let old_children = old.map(children).unwrap_or_default();
        let new_children = entry.footprint.as_ref().map(children).unwrap_or_default();
        let change = |id: Kiid, child: Child| ItemChange { document: document.clone(), id: id.to_string(), kind: child_kind(child) };
        for &(id, child) in &new_children {
            match old_children.iter().find(|(old_id, _)| *old_id == id) {
                None => diff.added.push(change(id, child)),
                Some((_, old_child)) if *old_child != child => diff.modified.push(change(id, child)),
                Some(_) => {}
            }
        }
        for &(id, child) in &old_children {
            if !new_children.iter().any(|(new_id, _)| *new_id == id) {
                diff.removed.push(change(id, child));
            }
        }
    }
}

/// A whole library footprint from its file text, for `item.add` and `item.replace` on a footprint document.
pub(super) fn parse_footprint_text(text: &str) -> Result<Footprint, CommandError> {
    crate::pcb::parse_footprint(text).map_err(|error| CommandError::Text(error.to_string()))
}

/// The library footprint document that `name` names, as `Nickname:Name`.
fn footprint_document(design: &Design, name: &str) -> Result<DocId, CommandError> {
    match design.document(name)? {
        doc @ DocId::Footprint(_) => Ok(doc),
        _ => Err(CommandError::Refused(format!("{name:?} is not a library footprint; footprint.edit opens one"))),
    }
}

/// The open library footprint that holds the child `id`, or the footprint whose uuid `id` is.
fn child_document(design: &Design, id: Kiid) -> Result<DocId, CommandError> {
    let mut found = design.documents().into_iter().filter(|doc| {
        matches!(doc, DocId::Footprint(_)) && super::pcb_item::ids(BoardRef::Footprint(design.footprint(*doc))).contains(&id)
    });
    match (found.next(), found.next()) {
        (Some(doc), None) => Ok(doc),
        (Some(_), Some(_)) => Err(CommandError::AmbiguousItem(id)),
        (None, _) => Err(CommandError::Refused(format!("{id} is not in an open library footprint"))),
    }
}

/// The one document that holds every child of `ids`.
fn children_document(design: &Design, ids: &[Kiid]) -> Result<DocId, CommandError> {
    let mut doc = None;
    for &id in ids {
        let found = child_document(design, id)?;
        if doc.is_some_and(|doc| doc != found) {
            return Err(CommandError::Refused("the items are in different library footprints".to_string()));
        }
        doc = Some(found);
    }
    doc.ok_or_else(|| CommandError::argument("ids", "no item is named".to_string()))
}

/// Changes the footprint of a library footprint document as one staged item, as `BOARD_COMMIT::Modify` of a child
/// stages its parent footprint in the footprint editor.
fn modify_footprint<R>(commit: &mut Commit, doc: DocId, change: impl FnOnce(&mut Footprint) -> Result<R, CommandError>) -> Result<R, CommandError> {
    let mut footprint = commit.design().footprint(doc).clone();
    let id = footprint.uuid;
    let result = change(&mut footprint)?;
    commit.modify(doc, id, |item| *item = Item::Board(BoardItem::Footprint(footprint)))?;
    Ok(result)
}
