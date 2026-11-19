// Port of KiCad 10.0.8 pcbnew/pcb_edit_frame.cpp (ExchangeFootprint with the default flags that
// BOARD_NETLIST_UPDATER passes, processTextItem, matchItemsBySimilarity), pcbnew/load_select_footprint.cpp
// (PlaceFootprint with a position) and pcbnew/footprint.cpp (FixUpPadsForBoard).

use std::collections::HashMap;

use crate::geom::shape::FlipDirection;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::footprint::{Footprint, StackupMode};
use crate::pcb::item::Drawing;
use crate::pcb::layer::Lset;
use crate::pcb::pad::PadAttrib;
use crate::pcb::text::{FieldId, Text};

use super::super::pcb_edit::drawing_uuid;
use super::super::pcb_item::{BoardItem, move_item};
use super::super::pcb_transform::{FlipContext, flip_item, keep_upright, set_footprint_orientation};
use super::similarity::{drawing_similarity, field_similarity, group_similarity, match_by_similarity, pad_similarity, point_similarity, zone_similarity};

/// `FOOTPRINT::FixUpPadsForBoard`: with the inner layers expanded, a plated pad gets every copper layer of the board.
pub(super) fn fix_up_pads_for_board(footprint: &mut Footprint, board: &Board) {
    if footprint.stackup_mode != StackupMode::ExpandInnerLayers {
        return;
    }
    let board_copper = Lset::all_cu_mask(board.copper_layer_count);
    for pad in &mut footprint.pads {
        if pad.attribute == PadAttrib::Pth {
            pad.padstack.layer_set = pad.padstack.layer_set.or(board_copper);
        }
    }
}

/// `processTextItem` with every reset flag set, and the content reset unless `copy_content`: the text turns upright
/// and takes the old text's lock and identifier.
fn process_text_item(source: &Text, dest: &mut Text, copy_content: bool) {
    if copy_content {
        dest.base.text = source.base.text.clone();
    }
    keep_upright(dest);
    dest.locked = source.locked;
    dest.uuid = source.uuid;
}

/// `PCB_EDIT_FRAME::ExchangeFootprint( aExisting, aNew, aCommit )` with `deleteExtraTexts` and every reset flag set,
/// as the netlist updater calls it. Returns the footprint that takes the place of `existing` in the board.
pub(super) fn exchange_footprint(board: &Board, existing: &Footprint, new: Footprint) -> Footprint {
    let context = FlipContext::new(board);
    let mut item = BoardItem::Footprint(new);
    let BoardItem::Footprint(new) = &item else { unreachable!("the item is a footprint") };
    let delta = existing.pos - new.pos;
    move_item(&mut item, delta);
    let BoardItem::Footprint(new) = &item else { unreachable!("the item is a footprint") };
    if new.layer != existing.layer {
        let position = new.pos;
        flip_item(&mut item, position, FlipDirection::LeftRight, &context);
    }
    let BoardItem::Footprint(mut new) = item else { unreachable!("the item is a footprint") };
    if new.orient != existing.orient {
        set_footprint_orientation(&mut new, existing.orient, context.max_error);
    }
    new.locked = existing.locked;
    new.uuid = existing.uuid;
    let mut renamed: HashMap<Kiid, Kiid> = HashMap::new();
    let mut rename = |id: &mut Kiid, to: Kiid| {
        renamed.insert(*id, to);
        *id = to;
    };

    for (old, matched) in match_by_similarity(existing.pads.len(), new.pads.len(), |e, n| {
        let (old, pad) = (&existing.pads[e], &new.pads[n]);
        pad_similarity(old, pad) + if old.number == pad.number { 2.0 } else { 0.0 }
    }) {
        let old = &existing.pads[old];
        let pad = &mut new.pads[matched];
        rename(&mut pad.uuid, old.uuid);
        pad.pin_function = old.pin_function.clone();
        pad.pin_type = old.pin_type.clone();
        pad.net = if pad.is_on_copper_layer() { old.net } else { 0 };
    }

    let max_error = board.design.max_error;
    let drawing_matches = match_by_similarity(existing.drawings.len(), new.drawings.len(), |e, n| {
        let (old, drawing) = (&existing.drawings[e], &new.drawings[n]);
        if old.kicad_type() != drawing.kicad_type() { 0.0 } else { drawing_similarity(old, drawing, max_error) }
    });
    for &(old, matched) in &drawing_matches {
        let id = existing.drawings[old].uuid();
        rename(drawing_uuid(&mut new.drawings[matched]), id);
    }
    for (old, matched) in match_by_similarity(existing.zones.len(), new.zones.len(), |e, n| zone_similarity(&existing.zones[e], &new.zones[n])) {
        rename(&mut new.zones[matched].uuid, existing.zones[old].uuid);
    }
    for (old, matched) in match_by_similarity(existing.points.len(), new.points.len(), |e, n| point_similarity(&existing.points[e], &new.points[n])) {
        rename(&mut new.points[matched].uuid, existing.points[old].uuid);
    }
    let group_matches = match_by_similarity(existing.groups.len(), new.groups.len(), |e, n| {
        group_similarity(&existing.groups[e], existing, &new.groups[n], &new, max_error)
    });
    for (old, matched) in group_matches {
        rename(&mut new.groups[matched].uuid, existing.groups[old].uuid);
    }
    let other_fields = |footprint: &Footprint| -> Vec<usize> {
        (0..footprint.fields.len()).filter(|&i| !matches!(footprint.fields[i].id, FieldId::Reference | FieldId::Value)).collect()
    };
    let (old_fields, new_fields) = (other_fields(existing), other_fields(&new));
    let field_matches = match_by_similarity(old_fields.len(), new_fields.len(), |e, n| {
        field_similarity(&existing.fields[old_fields[e]], &new.fields[new_fields[n]])
    });
    for &(old, matched) in &field_matches {
        let id = existing.fields[old_fields[old]].text.uuid;
        rename(&mut new.fields[new_fields[matched]].text.uuid, id);
    }
    for group in &mut new.groups {
        for member in &mut group.members {
            if let Some(&to) = renamed.get(member) {
                *member = to;
            }
        }
    }

    for &(old, matched) in &drawing_matches {
        if let (Drawing::Text(source), Drawing::Text(dest)) = (&existing.drawings[old], &mut new.drawings[matched]) {
            process_text_item(source, dest, false);
        }
    }
    let field = |footprint: &Footprint, id: FieldId| footprint.fields.iter().position(|field| field.id == id).expect("mandatory fields exist");
    let (old_reference, new_reference) = (field(existing, FieldId::Reference), field(&new, FieldId::Reference));
    process_text_item(&existing.fields[old_reference].text, &mut new.fields[new_reference].text, true);
    let (old_value, new_value) = (field(existing, FieldId::Value), field(&new, FieldId::Value));
    let reset_value = existing.value() == existing.fpid.item;
    process_text_item(&existing.fields[old_value].text, &mut new.fields[new_value].text, !reset_value);
    for &(old, matched) in &field_matches {
        let source = existing.fields[old_fields[old]].text.clone();
        process_text_item(&source, &mut new.fields[new_fields[matched]].text, false);
    }

    new.path = existing.path.clone();
    new.sheetfile = existing.sheetfile.clone();
    new.sheetname = existing.sheetname.clone();
    new.filters = existing.filters.clone();
    new.component_classes = existing.component_classes.clone();
    new
}
