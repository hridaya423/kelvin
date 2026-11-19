// Port of KiCad 10.0.8 pcbnew/widgets/pcb_properties_panel.cpp (valueChanged, without board variants) and
// pcbnew/footprint.cpp (SetPosition, SetLayerAndFlip): a property edit of board items as one commit.

use serde_json::{Value as Json, json};

use crate::geom::V2;
use crate::geom::shape::FlipDirection;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::footprint::Footprint;
use crate::pcb::item::Drawing;
use crate::pcb::layer::{B_CU, F_CU, PCB_LAYER_ID_COUNT, PcbLayerId};
use crate::pcb::track::BoardTrack;
use crate::pcb::trigo::EdaAngle;
use crate::properties::single::Surroundings;
use crate::properties::symbol_view::Owner;
use crate::properties::{self, Choices, Cx, ItemMut, ItemRef, Kind, Listed, Value, ValueKind};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_item::{self, BoardItem};
use super::pcb_transform::{self, FlipContext};
use super::{CommandError, item_properties};

pub(super) const LOCK: CommandDef = CommandDef {
    name: "board_item.lock",
    title: "Lock or unlock items",
    description: "Locks or unlocks board items and footprint children, as KiCad's Lock, Unlock and Toggle Lock do: \
                  toggle locks every item unless one of them is locked, and then unlocks every item. Pads are \
                  skipped. A tuning pattern that holds an item takes the same lock. Unlocking a footprint unlocks \
                  its children too.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The board items, or footprint children.").required(),
        ArgDef::new("mode", ArgKind::Text, "lock, unlock, or toggle.").values(&["lock", "unlock", "toggle"]).default("\"toggle\""),
    ],
    kicad_actions: &["pcbnew.EditorControl.lock", "pcbnew.EditorControl.unlock", "pcbnew.EditorControl.toggleLock"],
    run: item_lock,
};

/// Partial registry setters whose missing part is a check or a lookup that a commit does: the net lookup and the
/// connectivity update, and validators of design rules that the board does not hold here.
const ACCEPTED: &[&str] = &["Net", "Diameter", "Layer Top", "Layer Bottom", "Locked", "Knockout"];

/// Whether the edit of a partial registry setter is complete for this item kind, here, in `complete`, in
/// `set_members_layer`, or in `lock_item`: a position of any item but a tuning pattern or a group, the orientation of a
/// footprint, and the layer of an item whose `SetLayer` is `BOARD_ITEM::SetLayer`, `PCB_SHAPE::SetLayer`,
/// `FOOTPRINT::SetLayerAndFlip`, or `PCB_TUNING_PATTERN::SetLayer`.
pub(super) fn completed(kind: Kind, name: &str) -> bool {
    match name {
        "Position X" | "Position Y" => !matches!(kind, Kind::TuningPattern | Kind::PcbGroup),
        "Orientation" => kind == Kind::Footprint,
        "Layer" => matches!(
            kind,
            Kind::Footprint
                | Kind::PcbShape
                | Kind::PcbText
                | Kind::PcbField
                | Kind::PcbTextBox
                | Kind::PcbTrack
                | Kind::PcbArc
                | Kind::Point
                | Kind::Target
                | Kind::ReferenceImage
                | Kind::DimAligned
                | Kind::DimOrthogonal
                | Kind::DimRadial
                | Kind::DimLeader
                | Kind::DimCenter
                | Kind::TuningPattern
        ),
        _ => ACCEPTED.contains(&name),
    }
}

fn board_view(item: &mut BoardItem) -> ItemMut<'_> {
    match item {
        BoardItem::Footprint(footprint) => ItemMut::Footprint(footprint),
        BoardItem::Drawing(drawing) => properties::walk::drawing(drawing),
        BoardItem::Track(BoardTrack::Track(track)) => ItemMut::Track(track),
        BoardItem::Track(BoardTrack::Via(via)) => ItemMut::Via(via),
        BoardItem::Zone(zone) => ItemMut::Zone(zone),
        BoardItem::Point(point) => ItemMut::Point(point),
        BoardItem::Group(group) => ItemMut::PcbGroup(group),
        BoardItem::Generator(generator) => ItemMut::TuningPattern(generator),
    }
}

fn drawing_view(drawing: &mut Drawing, id: Kiid) -> Option<ItemMut<'_>> {
    if drawing.uuid() == id {
        return Some(properties::walk::drawing(drawing));
    }
    let Drawing::Table(table) = drawing else { return None };
    let at = table.cells.iter().position(|cell| cell.textbox.uuid == id)?;
    Some(ItemMut::PcbTableCell(&mut table.cells[at]))
}

fn child_view(footprint: &mut Footprint, id: Kiid) -> Option<ItemMut<'_>> {
    if let Some(at) = footprint.fields.iter().position(|field| field.text.uuid == id) {
        return Some(ItemMut::PcbField(&mut footprint.fields[at]));
    }
    if let Some(at) = footprint.pads.iter().position(|pad| pad.uuid == id) {
        return Some(ItemMut::Pad(&mut footprint.pads[at]));
    }
    if let Some(at) = footprint.zones.iter().position(|zone| zone.uuid == id) {
        return Some(ItemMut::Zone(&mut footprint.zones[at]));
    }
    if let Some(at) = footprint.groups.iter().position(|group| group.uuid == id) {
        return Some(ItemMut::PcbGroup(&mut footprint.groups[at]));
    }
    if let Some(at) = footprint.points.iter().position(|point| point.uuid == id) {
        return Some(ItemMut::Point(&mut footprint.points[at]));
    }
    footprint.drawings.iter_mut().find_map(|drawing| drawing_view(drawing, id))
}

/// The registry's view of `id` inside the top-level `item`, and whether it is a footprint child.
fn view(item: &mut BoardItem, id: Kiid) -> Option<(ItemMut<'_>, bool)> {
    if item.as_ref().uuid() == id {
        return Some((board_view(item), false));
    }
    match item {
        BoardItem::Footprint(footprint) => child_view(footprint, id).map(|view| (view, true)),
        BoardItem::Drawing(drawing) => drawing_view(drawing, id).map(|view| (view, false)),
        _ => None,
    }
}

/// The top-level board item that is `id` or holds it.
fn owner(design: &super::design::Design, id: Kiid) -> Result<Kiid, CommandError> {
    if let Some((doc, _)) = design.find(id).first() {
        return match doc {
            DocId::Board => Ok(id),
            _ => Err(CommandError::Refused(format!("{id} is not a board item"))),
        };
    }
    design
        .board_items()
        .find(|(_, item)| pcb_item::ids(*item).contains(&id))
        .map(|(_, item)| item.uuid())
        .ok_or(CommandError::UnknownItem(id))
}

fn top_item(design: &super::design::Design, id: Kiid) -> Result<BoardItem, CommandError> {
    let slot = design.locate(DocId::Board, id).ok_or(CommandError::UnknownItem(id))?;
    match design.get(DocId::Board, slot) {
        Item::Board(item) => Ok(item),
        Item::Sch(_) => unreachable!("a board slot holds a board item"),
    }
}

fn context(board: &Board, in_footprint: bool) -> Cx<'_> {
    Cx { nets: &board.nets, has_board: true, legacy_teardrops: board.legacy_teardrops, in_footprint, ..Cx::default() }
}

/// The property as `set` resolves it: the first of that name that the item offers.
fn listed(cx: &Cx, item: &ItemRef, name: &str) -> Option<Listed> {
    properties::available(cx, item).into_iter().find(|listed| listed.prop.name.eq_ignore_ascii_case(name))
}

pub(super) fn layer_by_name(board: &Board, name: &str) -> Option<PcbLayerId> {
    (0..PCB_LAYER_ID_COUNT).map(PcbLayerId).find(|&layer| board.layer_name(layer) == name).or_else(|| PcbLayerId::name_to_layer(name))
}

fn kind_name(kind: ValueKind) -> &'static str {
    match kind {
        ValueKind::Int => "int",
        ValueKind::Long => "long",
        ValueKind::Uint => "uint",
        ValueKind::Double => "double",
        ValueKind::Angle => "angle",
        ValueKind::Bool => "bool",
        ValueKind::Str => "string",
        ValueKind::Color => "color",
        ValueKind::OptInt => "optional int",
        ValueKind::OptDouble => "optional double",
        ValueKind::Enum(Choices::Fixed(_)) => "choice",
        ValueKind::Enum(Choices::AllLayers) => "layer",
        ValueKind::Enum(Choices::FootprintLayers) => "footprint layer",
        ValueKind::Enum(Choices::Nets) => "net",
        ValueKind::Enum(Choices::Dynamic) => "dynamic choice",
    }
}

fn value_from_json(board: &Board, kind: ValueKind, json: &Json) -> Result<Value, String> {
    let wrong = || format!("{json} is not a value of type {}", kind_name(kind));
    let int = || json.as_i64().and_then(|value| i32::try_from(value).ok()).ok_or_else(wrong);
    let number = || json.as_f64().filter(|value| value.is_finite()).ok_or_else(wrong);
    Ok(match kind {
        ValueKind::Int => Value::Int(int()?),
        ValueKind::Long => Value::Long(json.as_i64().ok_or_else(wrong)?),
        ValueKind::Uint => Value::Uint(json.as_u64().and_then(|value| u32::try_from(value).ok()).ok_or_else(wrong)?),
        ValueKind::Double => Value::Double(number()?),
        ValueKind::Angle => Value::Angle(number()?),
        ValueKind::Bool => Value::Bool(json.as_bool().ok_or_else(wrong)?),
        ValueKind::Str => Value::Str(json.as_str().ok_or_else(wrong)?.to_string()),
        ValueKind::OptInt if json.is_null() => Value::OptInt(None),
        ValueKind::OptInt => Value::OptInt(Some(int()?)),
        ValueKind::OptDouble if json.is_null() => Value::OptDouble(None),
        ValueKind::OptDouble => Value::OptDouble(Some(number()?)),
        ValueKind::Enum(choices) => {
            let Some(text) = json.as_str() else { return Err(format!("{json} is not a name of a {}", kind_name(kind))) };
            let code = match choices {
                Choices::Fixed(list) => list.iter().find(|(_, label)| label.eq_ignore_ascii_case(text)).map(|(code, _)| *code),
                Choices::AllLayers => layer_by_name(board, text).map(|layer| layer.0),
                Choices::FootprintLayers => layer_by_name(board, text).filter(|&layer| layer == F_CU || layer == B_CU).map(|layer| layer.0),
                Choices::Nets => board.find_net_by_name(text),
                Choices::Dynamic => None,
            };
            Value::Enum(code.ok_or_else(|| format!("{text:?} is not a choice of this property"))?)
        }
        ValueKind::Color => return Err("colours are not set through this command".to_string()),
    })
}

fn value_to_json(board: &Board, kind: ValueKind, value: &Value) -> Json {
    match value {
        Value::Int(v) => json!(v),
        Value::Long(v) => json!(v),
        Value::Uint(v) => json!(v),
        Value::Double(v) | Value::Angle(v) => json!(v),
        Value::Bool(v) => json!(v),
        Value::Str(v) => json!(v),
        Value::OptInt(v) => json!(v),
        Value::OptDouble(v) => json!(v),
        Value::Color(c) => json!([c.r, c.g, c.b, c.a]),
        Value::Enum(code) => match kind {
            ValueKind::Enum(Choices::Fixed(list)) => list.iter().find(|(c, _)| c == code).map_or(json!(code), |(_, label)| json!(label)),
            ValueKind::Enum(Choices::AllLayers | Choices::FootprintLayers) => json!(board.layer_name(PcbLayerId(*code))),
            ValueKind::Enum(Choices::Nets) => json!(board.net_name(*code)),
            _ => json!(code),
        },
    }
}

/// Why `set_property` refuses the property, if it does.
fn unported(cx: &Cx, item: &ItemRef, listed: &Listed) -> Option<String> {
    let accessor = properties::core::accessor_of(listed)?;
    let name = listed.prop.name;
    if let Err(properties::PropError::SetterIncomplete(reason)) = (accessor.get)(cx, item) {
        return Some(format!("{name} is not ported for this item: {reason}"));
    }
    (!accessor.incomplete.is_empty() && !completed(item.kind(), name)).then(|| format!("{name} is not fully ported: {}", accessor.incomplete))
}

/// `SetPosition` of a shape, a text box or a table: a move of the whole item.
fn move_drawing(drawing: &mut Drawing, delta: impl Fn(V2) -> V2) -> bool {
    if !matches!(drawing, Drawing::Shape(_) | Drawing::TextBox(_) | Drawing::Table(_)) {
        return false;
    }
    let mut item = BoardItem::Drawing(drawing.clone());
    let Some(old) = pcb_item::position(item.as_ref()) else { return false };
    pcb_item::move_item(&mut item, delta(old));
    let BoardItem::Drawing(moved) = item else { unreachable!("a drawing moves as a drawing") };
    *drawing = moved;
    true
}

/// The edit that the registry's setter leaves out, on the owner of the item: `SetPosition` as a move of every child,
/// a pad's position as a move of its footprint, `FOOTPRINT::SetOrientation` with every child, and `SetLayerAndFlip`.
/// False when the registry's own edit is the whole edit.
fn complete(owner: &mut BoardItem, id: Kiid, name: &str, value: &Value, context: &FlipContext) -> bool {
    let is_footprint = matches!(owner, BoardItem::Footprint(footprint) if footprint.uuid == id);
    match name {
        "Position X" | "Position Y" => {
            let Value::Int(coordinate) = *value else { unreachable!("a position is an integer") };
            let delta = |old: V2| if name == "Position X" { V2::new(coordinate - old.x, 0) } else { V2::new(0, coordinate - old.y) };
            match owner {
                BoardItem::Footprint(footprint) => {
                    let pad = footprint.pads.iter().find(|pad| pad.uuid == id).map(|pad| pad.pos);
                    if let Some(old) = pad.or(is_footprint.then_some(footprint.pos)) {
                        pcb_item::move_item(owner, delta(old));
                        return true;
                    }
                    footprint.drawings.iter_mut().find(|drawing| drawing.uuid() == id).is_some_and(|drawing| move_drawing(drawing, delta))
                }
                BoardItem::Drawing(drawing) if drawing.uuid() == id => move_drawing(drawing, delta),
                _ => false,
            }
        }
        "Orientation" if is_footprint => {
            let (BoardItem::Footprint(footprint), Value::Double(degrees) | Value::Angle(degrees)) = (&mut *owner, value) else {
                unreachable!("a footprint orientation is a number")
            };
            pcb_transform::set_footprint_orientation(footprint, EdaAngle(*degrees), context.max_error);
            true
        }
        "Layer" if is_footprint => {
            let (BoardItem::Footprint(footprint), Value::Enum(layer)) = (&*owner, value) else { unreachable!("a layer is an enumeration") };
            if footprint.layer.0 != *layer {
                let centre = footprint.pos;
                pcb_transform::flip_item(owner, centre, FlipDirection::LeftRight, context);
            }
            true
        }
        _ => false,
    }
}

/// Whether `item.set` of the property `name` on board item `id` takes `set_property`: the registry's setter is partial
/// and `complete` finishes it.
pub(super) fn completes(design: &super::design::Design, id: Kiid, name: &str) -> bool {
    let Ok(mut owner) = owner(design, id).and_then(|owner_id| top_item(design, owner_id)) else { return false };
    let Some((item, in_footprint)) = view(&mut owner, id) else { return false };
    let cx = context(design.pcb(), in_footprint);
    let item = item.as_ref();
    listed(&cx, &item, name).is_some_and(|listed| {
        properties::core::accessor_of(&listed).is_some_and(|accessor| !accessor.incomplete.is_empty()) && completed(item.kind(), listed.prop.name)
    })
}

/// The registry's setter of the property `name` of `id` with the value as JSON, and the edit that it leaves out.
pub(super) fn set_property(commit: &mut Commit, flip_context: &FlipContext, id: Kiid, name: &str, json: &Json) -> Result<(), CommandError> {
    let refuse = |reason: String| CommandError::argument("name", reason);
    let design = commit.design();
    let board = design.pcb();
    let owner_id = owner(design, id)?;
    let mut owner = top_item(design, owner_id)?;
    let mut changed = owner.clone();
    let (mut item, in_footprint) = view(&mut changed, id).ok_or(CommandError::UnknownItem(id))?;
    let cx = context(board, in_footprint);
    let listed = listed(&cx, &item.as_ref(), name).ok_or_else(|| refuse(format!("{id} has no property {name:?}")))?;
    if let Some(reason) = unported(&cx, &item.as_ref(), &listed) {
        return Err(refuse(reason));
    }
    let value = value_from_json(board, listed.prop.kind, json).map_err(|reason| CommandError::argument("value", reason))?;
    if let ("Locked", Value::Bool(lock)) = (listed.prop.name, &value) {
        return lock_item(commit, id, *lock);
    }
    properties::set(&cx, &mut item, listed.prop.name, value.clone()).map_err(|error| CommandError::argument("value", error.to_string()))?;
    let new = if complete(&mut owner, id, listed.prop.name, &value, flip_context) { owner } else { changed };
    let members = match (&new, listed.prop.name, &value) {
        (BoardItem::Generator(generator), "Layer", Value::Enum(layer)) => Some((generator.members.clone(), PcbLayerId(*layer))),
        _ => None,
    };
    commit.modify(DocId::Board, owner_id, |slot| *slot = Item::Board(new))?;
    if let Some((members, layer)) = members {
        set_members_layer(commit, &members, layer)?;
    }
    Ok(())
}

/// The member loop of `PCB_TUNING_PATTERN::SetLayer`: `PCB_TRACK::SetLayer` of each member track, and
/// `PCB_VIA::SetLayer`, which sets the drill's start layer.
fn set_members_layer(commit: &mut Commit, members: &[Kiid], layer: PcbLayerId) -> Result<(), CommandError> {
    let on_board: Vec<Kiid> = members.iter().copied().filter(|&member| commit.design().locate(DocId::Board, member).is_some()).collect();
    for member in on_board {
        commit.modify(DocId::Board, member, |slot| match slot {
            Item::Board(BoardItem::Track(BoardTrack::Track(track))) => track.layer = layer,
            Item::Board(BoardItem::Track(BoardTrack::Via(via))) => via.padstack.drill.start = layer,
            _ => {}
        })?;
    }
    Ok(())
}

/// Whether `id` is a footprint child or a table cell of the board, which the generic `item.*` commands do not reach.
pub(super) fn is_board_child(design: &super::design::Design, id: Kiid) -> bool {
    match design.find_one(id) {
        Err(CommandError::InsideItem { parent, .. }) => design.find_one(parent).is_ok_and(|(doc, _)| doc == DocId::Board),
        _ => false,
    }
}

/// The keyword of the child `id` in the board file: a graphic of a footprint is an `fp_` item.
fn child_kind(owner: &BoardItem, id: Kiid) -> &'static str {
    let BoardItem::Footprint(footprint) = owner else { return "table_cell" };
    if footprint.fields.iter().any(|field| field.text.uuid == id) {
        return "property";
    }
    if footprint.pads.iter().any(|pad| pad.uuid == id) {
        return "pad";
    }
    if footprint.zones.iter().any(|zone| zone.uuid == id) {
        return "zone";
    }
    if footprint.groups.iter().any(|group| group.uuid == id) {
        return "group";
    }
    if footprint.points.iter().any(|point| point.uuid == id) {
        return "point";
    }
    let Some(drawing) = footprint.drawings.iter().find(|drawing| drawing.uuid() == id) else { return "table_cell" };
    match pcb_item::BoardRef::Drawing(drawing).kind() {
        "gr_line" => "fp_line",
        "gr_rect" => "fp_rect",
        "gr_arc" => "fp_arc",
        "gr_circle" => "fp_circle",
        "gr_poly" => "fp_poly",
        "gr_curve" => "fp_curve",
        "gr_text" => "fp_text",
        "gr_text_box" => "fp_text_box",
        kind => kind,
    }
}

/// The kind of a footprint child or a table cell of the board, and `item_properties::describe` of it.
pub(super) fn describe_child(design: &super::design::Design, id: Kiid) -> Result<(&'static str, Vec<Json>), CommandError> {
    let mut owner = top_item(design, owner(design, id)?)?;
    let kind = child_kind(&owner, id);
    let (item, in_footprint) = view(&mut owner, id).ok_or(CommandError::UnknownItem(id))?;
    let around = Surroundings::of_board(design.pcb(), Vec::new(), id);
    let cx = Cx { in_footprint, ..around.cx(Owner::default()) };
    Ok((kind, item_properties::describe_view(DocId::Board, &item, &cx)))
}

/// The registry's getter of the property `name` of `id`, as JSON.
pub(super) fn get_property(design: &super::design::Design, id: Kiid, name: &str) -> Result<Json, CommandError> {
    let mut owner = top_item(design, owner(design, id)?)?;
    let (item, in_footprint) = view(&mut owner, id).ok_or(CommandError::UnknownItem(id))?;
    let cx = context(design.pcb(), in_footprint);
    let item = item.as_ref();
    let listed = listed(&cx, &item, name).ok_or_else(|| CommandError::argument("name", format!("{id} has no property {name:?}")))?;
    let value = properties::get(&cx, &item, listed.prop.name).map_err(|error| CommandError::Refused(format!("{id}: {error}")))?;
    Ok(value_to_json(design.pcb(), listed.prop.kind, &value))
}

/// `BOARD_ITEM::IsLocked`: an item in a locked group is locked; otherwise its own lock, read through the registry,
/// where an item kind without a lock reads as unlocked. `FOOTPRINT::IsLocked` reads the footprint's own lock only.
pub(super) fn is_locked(design: &super::design::Design, id: Kiid) -> Result<bool, CommandError> {
    let footprint = design.pcb().footprints.iter().any(|footprint| footprint.uuid == id);
    if !footprint
        && let Some(group) = design.parent_group(DocId::Board, id)
        && is_locked(design, group)?
    {
        return Ok(true);
    }
    let mut owner = top_item(design, owner(design, id)?)?;
    let (item, in_footprint) = view(&mut owner, id).ok_or(CommandError::UnknownItem(id))?;
    let cx = context(design.pcb(), in_footprint);
    Ok(matches!(properties::get(&cx, &item.as_ref(), "Locked"), Ok(Value::Bool(true))))
}

/// `SetLocked` through the registry, for an item kind that has a lock, with `PCB_GROUP::SetLocked` for a group of
/// footprint children.
fn set_locked(board: &Board, owner: &mut BoardItem, id: Kiid, lock: bool) -> Result<(), CommandError> {
    let (mut item, in_footprint) = view(owner, id).ok_or(CommandError::UnknownItem(id))?;
    let cx = context(board, in_footprint);
    if properties::get(&cx, &item.as_ref(), "Locked").is_err() {
        return Ok(());
    }
    properties::set(&cx, &mut item, "Locked", Value::Bool(lock)).map_err(|error| CommandError::Refused(format!("{id}: {error}")))?;
    let BoardItem::Footprint(footprint) = owner else { return Ok(()) };
    let Some(group) = footprint.groups.iter().find(|group| group.uuid == id) else { return Ok(()) };
    for member in group.members.clone() {
        set_locked(board, owner, member, lock)?;
    }
    Ok(())
}

/// `BOARD_ITEM::SetLocked` as one change of the commit, with `PCB_GROUP::SetLocked`, which locks the members of a
/// group or a tuning pattern too.
fn lock_item(commit: &mut Commit, id: Kiid, lock: bool) -> Result<(), CommandError> {
    let design = commit.design();
    let board = design.pcb();
    let owner_id = owner(design, id)?;
    let mut changed = top_item(design, owner_id)?;
    set_locked(board, &mut changed, id, lock)?;
    let groups = board.groups.iter().map(|group| (group.uuid, &group.members));
    let members = groups.chain(board.generators.iter().map(|generator| (generator.uuid, &generator.members)));
    let members = members.filter(|(uuid, _)| *uuid == id).flat_map(|(_, members)| members.clone()).collect::<Vec<_>>();
    commit.modify(DocId::Board, owner_id, |slot| *slot = Item::Board(changed))?;
    for member in members {
        lock_item(commit, member, lock)?;
    }
    Ok(())
}

/// `BOARD_EDITOR_CONTROL::modifyLockSelected`.
fn item_lock(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let ids = args.ids("ids");
    let lock = match args.text("mode") {
        "lock" => true,
        "unlock" => false,
        _ => {
            let mut any_locked = false;
            for &id in ids {
                any_locked |= is_locked(commit.design(), id)?;
            }
            !any_locked
        }
    };
    let mut generators = Vec::new();
    for &id in ids {
        let design = commit.design();
        let owner_id = owner(design, id)?;
        if matches!(view(&mut top_item(design, owner_id)?, id), Some((ItemMut::Pad(_), _))) {
            continue;
        }
        if let Some(generator) = design.pcb().generators.iter().find(|generator| generator.members.contains(&id))
            && !generators.contains(&generator.uuid)
        {
            let generator = generator.uuid;
            generators.push(generator);
            lock_item(commit, generator, lock)?;
        }
        lock_item(commit, id, lock)?;
        let design = commit.design();
        let mut changed = top_item(design, owner_id)?;
        if !lock && owner_id == id && matches!(changed, BoardItem::Footprint(_)) {
            for child in pcb_item::ids(changed.as_ref()).into_iter().skip(1) {
                set_locked(design.pcb(), &mut changed, child, false)?;
            }
            commit.modify(DocId::Board, owner_id, |slot| *slot = Item::Board(changed))?;
        }
    }
    Ok(())
}
