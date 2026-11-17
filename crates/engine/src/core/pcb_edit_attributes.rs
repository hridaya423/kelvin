// Port of KiCad 10.0.8 pcbnew/tools/edit_tool.cpp: EDIT_TOOL::JustifyText, EDIT_TOOL::ChangeTrackWidth and
// EDIT_TOOL::ToggleFootprintAttribute, with their selection filters, without the selection tool.

use serde_json::json;

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::item::Drawing;
use crate::pcb::layer::F_CU;
use crate::pcb::track::{BoardTrack, ViaType};
use crate::pcb::units::mm_to_iu;
use crate::router::pns_kicad_iface::get_effective_net_class;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{Design, DocId, Item};
use super::pcb_align::{Children, hierarchy, refuse_locked, top_items};
use super::pcb_item::{BoardItem, BoardRef};
use super::pcb_property::{get_property, set_property};
use super::pcb_track::net_class_track_width;
use super::pcb_transform::FlipContext;
use super::pcb_via::current_via_size;
use super::CommandError;

pub(super) const JUSTIFY_TEXT: CommandDef = CommandDef {
    name: "board_item.justify_text",
    title: "Justify text",
    description: "Sets the horizontal justification of the board texts, footprint fields and texts, and text boxes \
                  among the items, as KiCad's Left, Center and Right Justify do; other items are left alone. An item \
                  in a group stands for its top group, and a footprint's own text goes when the footprint is named. A \
                  locked item, or a group that holds one, makes KiCad change nothing, and the command is refused.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The texts, fields and text boxes.").required(),
        ArgDef::new("justify", ArgKind::Text, "left, center or right.").required().values(&["left", "center", "right"]),
    ],
    kicad_actions: &["common.Control.leftJustify", "common.Control.centerJustify", "common.Control.rightJustify"],
    run: justify_text,
};

pub(super) const CHANGE_TRACK_WIDTH: CommandDef = CommandDef {
    name: "board_item.change_track_width",
    title: "Change track width and via size",
    description: "Gives the tracks and arcs among the items the current track width, and the vias the current via \
                  size and drill, as KiCad's Edit Track Width/Via Size does with the first entry of the size lists: \
                  the values of the default net class. A microvia takes the microvia sizes of its own net class. \
                  Other items are left alone. A locked track or via makes KiCad change nothing, and the command is \
                  refused.",
    args: &[ArgDef::new("ids", ArgKind::Ids, "The tracks, arcs and vias.").required()],
    kicad_actions: &["pcbnew.InteractiveEdit.changeTrackWidth"],
    run: change_track_width,
};

const ATTRIBUTES: &[&str] = &["exclude_from_bom", "exclude_from_pos_files"];

pub(super) const TOGGLE_FOOTPRINT_ATTRIBUTE: CommandDef = CommandDef {
    name: "board_item.toggle_footprint_attribute",
    title: "Toggle a footprint attribute",
    description: "Toggles Exclude from bill of materials or Exclude from position files of the footprints among the \
                  items, as KiCad's toggle actions do: every footprint is excluded unless all of them are, and then \
                  none is. Other items are left alone; locked footprints change too. Board variants are not ported, \
                  so the footprint's own attribute changes.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The footprints.").required(),
        ArgDef::new("attribute", ArgKind::Text, "exclude_from_bom or exclude_from_pos_files.").required().values(ATTRIBUTES),
    ],
    kicad_actions: &["pcbnew.InteractiveEdit.toggleExcludeFromBOM", "pcbnew.InteractiveEdit.toggleExcludeFromPosFiles"],
    run: toggle_footprint_attribute,
};

/// Whether `id` is a `PCB_FIELD_T`, `PCB_TEXT_T` or `PCB_TEXTBOX_T`, on the board or in a footprint.
fn is_text(design: &Design, id: Kiid) -> bool {
    let text = |drawing: &Drawing| matches!(drawing, Drawing::Text(_) | Drawing::TextBox(_)) && drawing.uuid() == id;
    design.board_items().any(|(_, item)| match item {
        BoardRef::Drawing(drawing) => text(drawing),
        BoardRef::Footprint(footprint) => {
            footprint.fields.iter().any(|field| field.text.uuid == id) || footprint.drawings.iter().any(text)
        }
        _ => false,
    })
}

fn justify_text(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let ids = hierarchy(commit.design(), args.ids("ids"), Children::Keep)?;
    refuse_locked(commit, &ids, "justifies")?;
    let justify = match args.text("justify") {
        "left" => "Left",
        "center" => "Center",
        _ => "Right",
    };
    let context = FlipContext::new(commit.design().pcb());
    for id in ids {
        if is_text(commit.design(), id) {
            set_property(commit, &context, id, "Horizontal Justification", &json!(justify))?;
        }
    }
    Ok(())
}

/// The microvia diameter and drill of the via's effective net class, `GetuViaDiameter` and `GetuViaDrill`.
fn microvia_size(commit: &Commit, net: i32) -> Result<(i32, i32), CommandError> {
    let project = commit.project().ok_or_else(|| CommandError::Refused("a microvia's sizes need the project's net classes".to_string()))?;
    let settings = project.file.net_settings();
    let class = get_effective_net_class(&settings, commit.design().pcb().net_name(net))
        .map_err(|error| CommandError::Refused(format!("{error}: the microvia's net class is not known")))?;
    let found = settings.classes.iter().rev().find(|nc| nc.name == class);
    let size = |value: Option<f64>| value.map_or(-1, mm_to_iu);
    Ok((size(found.and_then(|nc| nc.microvia_diameter)), size(found.and_then(|nc| nc.microvia_drill))))
}

/// `EDIT_TOOL::ChangeTrackWidth` with the track width and via size index 0.
fn change_track_width(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let ids: Vec<Kiid> = {
        let items = top_items(commit.design());
        args.ids("ids").iter().copied().filter(|id| matches!(items.get(id), Some(BoardRef::Track(_)))).collect()
    };
    refuse_locked(commit, &ids, "resizes")?;
    let width = net_class_track_width(commit.design().pcb(), commit.project(), None)?;
    let via_size = current_via_size(commit.project());
    for id in ids {
        let microvia_net = match top_items(commit.design()).get(&id) {
            Some(BoardRef::Track(BoardTrack::Via(via))) if via.via_type == ViaType::Micro => Some(via.net),
            _ => None,
        };
        let (diameter, drill) = match microvia_net {
            Some(net) => microvia_size(commit, net)?,
            None => via_size,
        };
        commit.modify(DocId::Board, id, |item| match item {
            Item::Board(BoardItem::Track(BoardTrack::Via(via))) => {
                via.padstack.drill.size = V2::new(drill, drill);
                via.padstack.copper_layer_mut(F_CU).shape.size = V2::new(diameter, diameter);
            }
            Item::Board(BoardItem::Track(BoardTrack::Track(track))) => track.width = width,
            _ => {}
        })?;
    }
    Ok(())
}

/// `EDIT_TOOL::ToggleFootprintAttribute` with no current board variant.
fn toggle_footprint_attribute(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let property = match args.text("attribute") {
        "exclude_from_bom" => "Exclude From Bill of Materials",
        _ => "Exclude From Position Files",
    };
    let footprints: Vec<Kiid> = {
        let items = top_items(commit.design());
        args.ids("ids").iter().copied().filter(|id| matches!(items.get(id), Some(BoardRef::Footprint(_)))).collect()
    };
    let mut new_state = false;
    for &id in &footprints {
        new_state |= get_property(commit.design(), id, property)? != json!(true);
    }
    let context = FlipContext::new(commit.design().pcb());
    for id in footprints {
        set_property(commit, &context, id, property, &json!(new_state))?;
    }
    Ok(())
}
