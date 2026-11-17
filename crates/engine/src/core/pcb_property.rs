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
use crate::properties::{self, Choices, Cx, ItemMut, ItemRef, Kind, Listed, Value, ValueKind};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_item::{self, BoardItem};
use super::pcb_transform::{self, FlipContext};
use super::queries::QueryDef;
use super::{CommandError, Engine};

pub(super) const SET_PROPERTY: CommandDef = CommandDef {
    name: "board_item.set_property",
    title: "Set a property",
    description: "Sets one property of board items, as KiCad's properties panel does; board_item.properties lists the \
                  properties of an item with their types. An id may name a footprint's pad, field, or graphic: a pad \
                  position moves the whole footprint. A layer is a layer name, a net a net name, a choice its label, \
                  an angle degrees, a length nanometres. A property whose KiCad setter is not fully ported is refused.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The board items, or footprint children, to change.").required(),
        ArgDef::new("name", ArgKind::Text, "The property name as KiCad shows it, such as Width or Net.").required(),
        ArgDef::new("value", ArgKind::Any, "The new value, of the property's type.").required(),
    ],
    kicad_actions: &["pcbnew.InteractiveEdit.properties"],
    run: item_set_property,
};

pub(super) const PROPERTIES: QueryDef = QueryDef {
    name: "board_item.properties",
    title: "Item properties",
    description: "Lists the properties that KiCad's properties panel shows for one board item or footprint child: \
                  name, group, type, value, whether board_item.set_property can write it, and the choices of an \
                  enumeration.",
    args: &[ArgDef::new("id", ArgKind::Id, "The board item or footprint child.").required()],
    run: item_properties,
};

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

/// Whether the edit of a partial registry setter is complete for this item kind, here or in `complete`: a position
/// of any item but a tuning pattern, the orientation of a footprint, and the layer of an item whose `SetLayer` is
/// `BOARD_ITEM::SetLayer`, `PCB_SHAPE::SetLayer`, or `FOOTPRINT::SetLayerAndFlip`.
fn completed(kind: Kind, name: &str) -> bool {
    match name {
        "Position X" | "Position Y" => kind != Kind::TuningPattern,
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
            pcb_transform::set_footprint_orientation(footprint, EdaAngle(*degrees));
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

fn item_set_property(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let flip_context = FlipContext::new(commit.design().pcb());
    for &id in args.ids("ids") {
        set_property(commit, &flip_context, id, args.text("name"), args.any("value"))?;
    }
    Ok(())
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
    properties::set(&cx, &mut item, listed.prop.name, value.clone()).map_err(|error| CommandError::argument("value", error.to_string()))?;
    let new = if complete(&mut owner, id, listed.prop.name, &value, flip_context) { owner } else { changed };
    commit.modify(DocId::Board, owner_id, |slot| *slot = Item::Board(new))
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

fn item_properties(engine: &Engine, args: &Args) -> Result<Json, CommandError> {
    let id = args.id("id");
    let design = engine.design();
    let board = design.pcb();
    let mut owner = top_item(design, owner(design, id)?)?;
    let (item, in_footprint) = view(&mut owner, id).ok_or(CommandError::UnknownItem(id))?;
    let cx = context(board, in_footprint);
    let item = item.as_ref();
    let list: Vec<Json> = properties::available(&cx, &item)
        .into_iter()
        .filter(|listed| !listed.prop.is_hidden_from(properties::core::HIDE_PROPERTIES_MANAGER))
        .map(|listed| {
            let prop = listed.prop;
            let value = properties::get(&cx, &item, prop.name).ok().map(|value| value_to_json(board, prop.kind, &value));
            let class = properties::class_of(item.kind()).expect("an available property has a class");
            let writable = !prop.read_only
                && properties::core::is_writable(class, &listed, &cx, &item)
                && unported(&cx, &item, &listed).is_none()
                && !matches!(prop.kind, ValueKind::Color | ValueKind::Enum(Choices::Dynamic));
            let mut entry = json!({ "name": prop.name, "group": prop.group, "type": kind_name(prop.kind), "value": value, "writable": writable });
            if let ValueKind::Enum(Choices::Fixed(list)) = prop.kind {
                entry["choices"] = json!(list.iter().map(|(_, label)| label).collect::<Vec<_>>());
            }
            entry
        })
        .collect();
    Ok(json!({ "id": id.to_string(), "kind": format!("{:?}", item.kind()), "properties": list }))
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

/// `SetLocked` through the registry, for an item kind that has a lock.
fn set_locked(board: &Board, owner: &mut BoardItem, id: Kiid, lock: bool) -> Result<(), CommandError> {
    let (mut item, in_footprint) = view(owner, id).ok_or(CommandError::UnknownItem(id))?;
    let cx = context(board, in_footprint);
    if properties::get(&cx, &item.as_ref(), "Locked").is_err() {
        return Ok(());
    }
    properties::set(&cx, &mut item, "Locked", Value::Bool(lock)).map_err(|error| CommandError::Refused(format!("{id}: {error}")))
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
        let board = design.pcb();
        let owner_id = owner(design, id)?;
        let mut changed = top_item(design, owner_id)?;
        if matches!(view(&mut changed, id), Some((ItemMut::Pad(_), _))) {
            continue;
        }
        if let Some(generator) = board.generators.iter().find(|generator| generator.members.contains(&id))
            && !generators.contains(&generator.uuid)
        {
            generators.push(generator.uuid);
            let generator = generator.uuid;
            let mut owner = top_item(design, generator)?;
            set_locked(board, &mut owner, generator, lock)?;
            commit.modify(DocId::Board, generator, |slot| *slot = Item::Board(owner))?;
        }
        let design = commit.design();
        let board = design.pcb();
        set_locked(board, &mut changed, id, lock)?;
        if !lock && owner_id == id && matches!(changed, BoardItem::Footprint(_)) {
            for child in pcb_item::ids(changed.as_ref()).into_iter().skip(1) {
                set_locked(board, &mut changed, child, false)?;
            }
        }
        commit.modify(DocId::Board, owner_id, |slot| *slot = Item::Board(changed))?;
    }
    Ok(())
}
