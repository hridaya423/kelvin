// Port of KiCad 10.0.8 pcbnew/api/api_handler_pcb.cpp (createItemForType, handleCreateUpdateItemsInternal,
// deleteItemsInternal), with CreateItemForType of pcbnew/api/api_pcb_utils.cpp, TypeNameFromAny of
// common/api/api_utils.cpp, and the CHT_REMOVE rules of BOARD_COMMIT::Push in pcbnew/board_commit.cpp.

use std::collections::BTreeMap;

use kelvin_engine::core::pcb_item::{write_item_with_nets, BoardRef};
use kelvin_engine::core::{Call, Engine};
use kelvin_engine::import::common::render_cache::{fill_drawing_render_cache, fill_footprint_render_caches};
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::expr::item::find_by_uuid;
use kelvin_engine::pcb::footprint::Footprint;
use kelvin_engine::pcb::group::Group;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::layer::{Lset, PcbLayerId, UNDEFINED_LAYER};
use kelvin_engine::pcb::pad::Pad;
use kelvin_engine::pcb::point::Point;
use kelvin_engine::pcb::text::{Field, FieldId, Text};
use kelvin_engine::pcb::track::{BoardTrack, Via};
use kelvin_engine::pcb::zone::{TeardropType, Zone};
use prost_types::Any;
use serde_json::json;

use super::{board, resolve_item, ItemRef, PcbHandler};
use crate::board::*;
use crate::editor::PendingCommit;
use crate::enums::KicadT;
use crate::kiapi::board::types as bt;
use crate::kiapi::common::commands as cmd;
use crate::kiapi::common::types as ct;
use crate::kiapi::common::ApiResponseStatus;
use crate::server::bad_request;
use crate::utils::unpack_any;

const TYPE_URLS: &[(&str, KicadT)] = &[
    ("type.googleapis.com/kiapi.board.types.Track", KicadT::PcbTrace),
    ("type.googleapis.com/kiapi.board.types.Arc", KicadT::PcbArc),
    ("type.googleapis.com/kiapi.board.types.Via", KicadT::PcbVia),
    ("type.googleapis.com/kiapi.board.types.BoardText", KicadT::PcbText),
    ("type.googleapis.com/kiapi.board.types.BoardTextBox", KicadT::PcbTextbox),
    ("type.googleapis.com/kiapi.board.types.Table", KicadT::PcbTable),
    ("type.googleapis.com/kiapi.board.types.TableCell", KicadT::PcbTablecell),
    ("type.googleapis.com/kiapi.board.types.BoardGraphicShape", KicadT::PcbShape),
    ("type.googleapis.com/kiapi.board.types.Barcode", KicadT::PcbBarcode),
    ("type.googleapis.com/kiapi.board.types.Pad", KicadT::PcbPad),
    ("type.googleapis.com/kiapi.board.types.Zone", KicadT::PcbZone),
    ("type.googleapis.com/kiapi.board.types.Dimension", KicadT::PcbDimension),
    ("type.googleapis.com/kiapi.board.types.ReferenceImage", KicadT::PcbReferenceImage),
    ("type.googleapis.com/kiapi.board.types.ReferencePoint", KicadT::PcbPoint),
    ("type.googleapis.com/kiapi.board.types.Group", KicadT::PcbGroup),
    ("type.googleapis.com/kiapi.board.types.Field", KicadT::PcbField),
    ("type.googleapis.com/kiapi.board.types.FootprintInstance", KicadT::PcbFootprint),
];

/// `TypeNameFromAny`: the type that the message's URL names, compared whole.
pub fn type_name_from_any(any: &Any) -> Option<KicadT> {
    TYPE_URLS.iter().find(|(url, _)| *url == any.type_url).map(|(_, kind)| *kind)
}

/// `magic_enum::enum_name` of the types that `CreateItemForType` leaves unhandled.
fn kicad_t_name(kind: KicadT) -> &'static str {
    match kind {
        KicadT::PcbTablecell => "PCB_TABLECELL_T",
        KicadT::PcbField => "PCB_FIELD_T",
        KicadT::PcbDimension => "PCB_DIMENSION_T",
        KicadT::PcbPad => "PCB_PAD_T",
        KicadT::PcbFootprint => "PCB_FOOTPRINT_T",
        _ => "TYPE_NOT_INIT",
    }
}

/// The `BOARD_ITEM_CONTAINER` that an item header names.
#[derive(Clone, Copy)]
enum Container<'a> {
    Board,
    Footprint(&'a Footprint),
    Table,
}

impl Container<'_> {
    /// `GetFriendlyName`. `BOARD` has no entry in the type map, which answers "UNDEFINED".
    fn friendly_name(self) -> &'static str {
        match self {
            Container::Board => "UNDEFINED",
            Container::Footprint(_) => "Footprint",
            Container::Table => "Table",
        }
    }
}

/// An item that `CreateItemForType` made and `Deserialize` filled.
enum NewItem {
    Track(BoardTrack),
    Drawing(Drawing),
    Zone(Zone),
    Point(Point),
    Group(Group),
    Footprint(Footprint),
    Pad(Pad),
    Field(Field),
}

impl NewItem {
    fn uuid(&self) -> Kiid {
        match self {
            NewItem::Track(track) => track.uuid(),
            NewItem::Drawing(drawing) => drawing.uuid(),
            NewItem::Zone(zone) => zone.uuid,
            NewItem::Point(point) => point.uuid,
            NewItem::Group(group) => group.uuid,
            NewItem::Footprint(footprint) => footprint.uuid,
            NewItem::Pad(pad) => pad.uuid,
            NewItem::Field(field) => field.text.uuid,
        }
    }

    /// `GetLayerSet` of the item's class.
    fn layer_set(&self, board: &Board) -> Lset {
        match self {
            NewItem::Track(track) => track.layer_set(board.copper_layer_count, board.design.tent_vias_front, board.design.tent_vias_back),
            NewItem::Drawing(drawing) => drawing.layer_set(),
            NewItem::Zone(zone) => zone.layers,
            NewItem::Point(point) => single_layer(point.layer),
            NewItem::Group(group) => {
                group.members.iter().filter_map(|id| find_by_uuid(board, id)).fold(Lset::EMPTY, |set, item| set.or(item.layer_set(board)))
            }
            NewItem::Footprint(footprint) => single_layer(footprint.layer),
            NewItem::Pad(pad) => pad.padstack.layer_set,
            NewItem::Field(field) => single_layer(field.text.layer),
        }
    }

    fn item_ref<'a>(&'a self, footprint: Option<&'a Footprint>) -> ItemRef<'a> {
        match self {
            NewItem::Track(track) => ItemRef::Track(track),
            NewItem::Drawing(drawing) => ItemRef::Drawing(drawing, footprint),
            NewItem::Zone(zone) => ItemRef::Zone(zone, footprint),
            NewItem::Point(point) => ItemRef::Point(point, footprint),
            NewItem::Group(group) => ItemRef::Group(group, footprint),
            NewItem::Footprint(footprint) => ItemRef::Footprint(footprint),
            NewItem::Pad(pad) => ItemRef::Pad(pad, footprint.expect("a pad belongs to a footprint")),
            NewItem::Field(field) => ItemRef::Field(field, footprint.expect("a field belongs to a footprint")),
        }
    }

    fn board_ref(&self) -> Option<BoardRef<'_>> {
        Some(match self {
            NewItem::Track(track) => BoardRef::Track(track),
            NewItem::Drawing(drawing) => BoardRef::Drawing(drawing),
            NewItem::Zone(zone) => BoardRef::Zone(zone),
            NewItem::Point(point) => BoardRef::Point(point),
            NewItem::Group(group) => BoardRef::Group(group),
            NewItem::Footprint(footprint) => BoardRef::Footprint(footprint),
            NewItem::Pad(_) | NewItem::Field(_) => return None,
        })
    }
}

fn single_layer(layer: PcbLayerId) -> Lset {
    if layer == UNDEFINED_LAYER { Lset::EMPTY } else { Lset::of(&[layer]) }
}

/// `API_HANDLER_PCB::createItemForType` and the null returns of `CreateItemForType`.
fn create_item_for_type(kind: KicadT, container: Container) -> Result<(), String> {
    match (kind, container) {
        (KicadT::PcbPad, Container::Footprint(_)) | (KicadT::PcbField, Container::Footprint(_)) | (KicadT::PcbFootprint, Container::Board) => Ok(()),
        (KicadT::PcbPad, _) => Err(format!("Tried to create a pad in {}, which is not a footprint", container.friendly_name())),
        (KicadT::PcbFootprint, _) => Err(format!("Tried to create a footprint in {}, which is not a board", container.friendly_name())),
        (
            KicadT::PcbTrace
            | KicadT::PcbArc
            | KicadT::PcbVia
            | KicadT::PcbText
            | KicadT::PcbTextbox
            | KicadT::PcbTable
            | KicadT::PcbShape
            | KicadT::PcbPoint
            | KicadT::PcbBarcode
            | KicadT::PcbZone
            | KicadT::PcbGroup
            | KicadT::PcbReferenceImage
            | KicadT::PcbDimAligned
            | KicadT::PcbDimOrthogonal
            | KicadT::PcbDimRadial
            | KicadT::PcbDimLeader
            | KicadT::PcbDimCenter,
            _,
        ) => Ok(()),
        (KicadT::PcbTablecell, Container::Table) => Err("Kelvin does not create table cells through the API yet".to_string()),
        _ => Err(format!("Tried to create an item of type {}, which is unhandled", kicad_t_name(kind))),
    }
}

/// `GetClass` of the new item, for the message of a failed `Deserialize`.
fn class_name(kind: KicadT) -> &'static str {
    match kind {
        KicadT::PcbTrace => "PCB_TRACK",
        KicadT::PcbArc => "PCB_ARC",
        KicadT::PcbVia => "PCB_VIA",
        KicadT::PcbText => "PCB_TEXT",
        KicadT::PcbTextbox => "PCB_TEXTBOX",
        KicadT::PcbTable => "PCB_TABLE",
        KicadT::PcbShape => "PCB_SHAPE",
        KicadT::PcbPoint => "PCB_POINT",
        KicadT::PcbBarcode => "BARCODE",
        KicadT::PcbZone => "ZONE",
        KicadT::PcbGroup => "PCB_GROUP",
        KicadT::PcbReferenceImage => "PCB_REFERENCE_IMAGE",
        KicadT::PcbPad => "PAD",
        KicadT::PcbField => "PCB_FIELD",
        KicadT::PcbFootprint => "FOOTPRINT",
        KicadT::PcbDimAligned => "PCB_DIM_ALIGNED",
        KicadT::PcbDimOrthogonal => "PCB_DIM_ORTHOGONAL",
        KicadT::PcbDimRadial => "PCB_DIM_RADIAL",
        KicadT::PcbDimLeader => "PCB_DIM_LEADER",
        KicadT::PcbDimCenter => "PCB_DIM_CENTER",
        _ => unreachable!("create_item_for_type refuses the other types"),
    }
}

/// `Deserialize` of the class that `CreateItemForType` makes for `kind` in `container`.
fn deserialize(kind: KicadT, any: &Any, container: Container, board: &Board, board_uuid: Kiid, nets: &mut Nets) -> Option<NewItem> {
    let frame = match container {
        Container::Footprint(footprint) => Some((footprint.pos, footprint.layer)),
        _ => None,
    };
    Some(match kind {
        KicadT::PcbTrace => NewItem::Track(BoardTrack::Track(unpack_track(&unpack_any::<bt::Track>(any)?, nets))),
        KicadT::PcbArc => NewItem::Track(BoardTrack::Track(unpack_arc(&unpack_any::<bt::Arc>(any)?, nets))),
        KicadT::PcbVia => NewItem::Track(BoardTrack::Via(unpack_via(&unpack_any::<bt::Via>(any)?, Via::new(), nets)?)),
        KicadT::PcbPoint => NewItem::Point(unpack_point(&unpack_any::<bt::ReferencePoint>(any)?)),
        KicadT::PcbZone => NewItem::Zone(unpack_zone(&unpack_any::<bt::Zone>(any)?, frame.is_some(), nets)?),
        KicadT::PcbGroup => {
            let msg = unpack_any::<bt::Group>(any)?;
            NewItem::Group(unpack_group(&msg, |id| resolve_item(board, board_uuid, id).is_some()))
        }
        KicadT::PcbFootprint => NewItem::Footprint(unpack_footprint(&unpack_any::<bt::FootprintInstance>(any)?, board.copper_layer_count, nets)?),
        KicadT::PcbPad => {
            let Container::Footprint(footprint) = container else { unreachable!("a pad is made in a footprint") };
            NewItem::Pad(unpack_pad(&unpack_any::<bt::Pad>(any)?, Pad::new(footprint.pos, board.copper_layer_count), nets))
        }
        KicadT::PcbField => {
            let Container::Footprint(footprint) = container else { unreachable!("a field is made in a footprint") };
            let text = Text::new_in_footprint(footprint.pos, footprint.layer);
            let mut field = Field { text, id: FieldId::User, ordinal: footprint.next_field_ordinal(), name: String::new() };
            unpack_field(&unpack_any::<bt::Field>(any)?, &mut field);
            NewItem::Field(field)
        }
        _ => NewItem::Drawing(unpack_drawing(any, frame, nets)?),
    })
}

fn set_drawing_uuid(drawing: &mut Drawing) {
    match drawing {
        Drawing::Shape(shape) => shape.uuid = Kiid::random(),
        Drawing::Text(text) => text.uuid = Kiid::random(),
        Drawing::Dimension(dimension) => dimension.text.uuid = Kiid::random(),
        Drawing::Target(target) => target.uuid = Kiid::random(),
        Drawing::TextBox(textbox) => textbox.uuid = Kiid::random(),
        Drawing::ReferenceImage(image) => image.uuid = Kiid::random(),
        Drawing::Table(table) => {
            table.uuid = Kiid::random();
            for cell in &mut table.cells {
                cell.textbox.uuid = Kiid::random();
            }
        }
        Drawing::Barcode(barcode) => barcode.uuid = Kiid::random(),
    }
}

/// `RunOnChildren( ResetUuid, RECURSE )` of a new footprint.
fn reset_child_uuids(footprint: &mut Footprint) {
    for field in &mut footprint.fields {
        field.text.uuid = Kiid::random();
    }
    for pad in &mut footprint.pads {
        pad.uuid = Kiid::random();
    }
    footprint.drawings.iter_mut().for_each(set_drawing_uuid);
    for zone in &mut footprint.zones {
        zone.uuid = Kiid::random();
    }
    for point in &mut footprint.points {
        point.uuid = Kiid::random();
    }
    for group in &mut footprint.groups {
        group.uuid = Kiid::random();
    }
}

/// The child of a footprint copy that has `id`, replaced by `item` when both are of one kind, or removed when `item`
/// is `None`. A removed field is hidden instead, as `BOARD_COMMIT::Push` hides it.
fn edit_child(footprint: &mut Footprint, id: Kiid, item: Option<NewItem>) {
    match item {
        None => {
            if let Some(field) = footprint.fields.iter_mut().find(|field| field.text.uuid == id) {
                field.text.base.visible = false;
            }
            footprint.pads.retain(|pad| pad.uuid != id);
            footprint.drawings.retain(|drawing| drawing.uuid() != id);
            footprint.zones.retain(|zone| zone.uuid != id);
            footprint.points.retain(|point| point.uuid != id);
            footprint.groups.retain(|group| group.uuid != id);
        }
        Some(NewItem::Pad(pad)) => replace_where(&mut footprint.pads, pad, |pad| pad.uuid == id),
        Some(NewItem::Field(field)) => replace_where(&mut footprint.fields, field, |field| field.text.uuid == id),
        Some(NewItem::Drawing(drawing)) => replace_where(&mut footprint.drawings, drawing, |drawing| drawing.uuid() == id),
        Some(NewItem::Zone(zone)) => replace_where(&mut footprint.zones, zone, |zone| zone.uuid == id),
        Some(NewItem::Point(point)) => replace_where(&mut footprint.points, point, |point| point.uuid == id),
        Some(NewItem::Group(group)) => replace_where(&mut footprint.groups, group, |group| group.uuid == id),
        Some(NewItem::Track(_) | NewItem::Footprint(_)) => {}
    }
}

fn replace_where<T>(items: &mut [T], item: T, matches: impl Fn(&T) -> bool) {
    if let Some(slot) = items.iter_mut().find(|slot| matches(slot)) {
        *slot = item;
    }
}

/// `FOOTPRINT::Add` of a new child. A track or a footprint is not a footprint child: KiCad's `Add` drops it.
fn add_child(footprint: &mut Footprint, item: NewItem) {
    match item {
        NewItem::Pad(pad) => footprint.pads.push(pad),
        NewItem::Field(field) => footprint.fields.push(field),
        NewItem::Drawing(drawing) => footprint.drawings.push(drawing),
        NewItem::Zone(zone) => footprint.zones.push(zone),
        NewItem::Point(point) => footprint.points.push(point),
        NewItem::Group(group) => footprint.groups.push(group),
        NewItem::Track(_) | NewItem::Footprint(_) => {}
    }
}

fn staged_footprint<'a>(pending: &'a mut PendingCommit, footprint: &Footprint) -> &'a mut Footprint {
    pending.footprints.entry(footprint.uuid).or_insert_with(|| footprint.clone())
}

fn item_status(code: cmd::ItemStatusCode, message: impl Into<String>) -> cmd::ItemStatus {
    cmd::ItemStatus { code: code as i32, error_message: message.into() }
}

fn call(command: &str, args: serde_json::Value) -> Call {
    Call { command: command.to_string(), args }
}

/// The text of a board item for `item.add` and `item.replace`, with the render caches that KiCad's writer builds as
/// it saves. KiCad's writer leaves out the uuid of a teardrop zone, and the engine finds the item by the uuid of the
/// text, so the text of a teardrop zone gets its uuid back.
fn item_text(board: &Board, nets: &[String], item: &mut NewItem) -> Option<String> {
    match item {
        NewItem::Drawing(drawing) => fill_drawing_render_cache(board, drawing),
        NewItem::Footprint(footprint) => fill_footprint_render_caches(board, footprint),
        _ => {}
    }
    let text = write_item_with_nets(board, nets, item.board_ref()?);
    Some(match item {
        NewItem::Zone(zone) if zone.teardrop_type != TeardropType::None => text.replacen("(zone", &format!("(zone (uuid \"{}\")", zone.uuid), 1),
        _ => text,
    })
}

impl PcbHandler {
    /// `handleCreateUpdateItemsInternal`: the status and the message of each item, in request order.
    pub(super) fn handle_create_update_items_internal(
        &mut self,
        create: bool,
        client: &str,
        engine: &mut Engine,
        header: Option<&ct::ItemHeader>,
        items: &[Any],
    ) -> Result<Vec<(cmd::ItemStatus, Any)>, ApiResponseStatus> {
        let container_id = Self::validate_item_header_document(engine, header)?;
        let (_, board) = board(engine);
        let container = match container_id {
            None => Container::Board,
            Some(id) => match resolve_item(board, self.board_uuid, id) {
                Some(ItemRef::Board) => Container::Board,
                Some(ItemRef::Footprint(footprint)) => Container::Footprint(footprint),
                Some(ItemRef::Drawing(Drawing::Table(_), _)) => Container::Table,
                Some(_) => return Err(bad_request(format!("The requested container {id} is not a valid board item container"))),
                None => return Err(bad_request(format!("The requested container {id} does not exist in this document"))),
            },
        };
        let document = engine.design().name(kelvin_engine::core::design::DocId::Board);
        let pending = self.commits.current(client);
        let mut nets = pending.nets.take().unwrap_or_else(|| board.nets.clone());
        let ctx = BoardCtx::new(board, self.board_uuid);
        let mut results = Vec::new();
        for any in items {
            let Some(mut kind) = type_name_from_any(any) else {
                let message = format!("Could not decode a valid type from {}", any.type_url);
                results.push((item_status(cmd::ItemStatusCode::IscInvalidType, message), any.clone()));
                continue;
            };
            if kind == KicadT::PcbDimension
                && let Some(dimension) = unpack_any::<bt::Dimension>(any)
            {
                kind = match dimension.dimension_style {
                    Some(bt::dimension::DimensionStyle::Aligned(_)) => KicadT::PcbDimAligned,
                    Some(bt::dimension::DimensionStyle::Orthogonal(_)) => KicadT::PcbDimOrthogonal,
                    Some(bt::dimension::DimensionStyle::Radial(_)) => KicadT::PcbDimRadial,
                    Some(bt::dimension::DimensionStyle::Leader(_)) => KicadT::PcbDimLeader,
                    Some(bt::dimension::DimensionStyle::Center(_)) => KicadT::PcbDimCenter,
                    None => KicadT::PcbDimension,
                };
            }
            if let Err(message) = create_item_for_type(kind, container) {
                results.push((item_status(cmd::ItemStatusCode::IscInvalidType, message), any.clone()));
                continue;
            }
            let Some(mut item) = deserialize(kind, any, container, board, self.board_uuid, &mut Nets(&mut nets)) else {
                pending.nets = Some(nets);
                return Err(bad_request(format!("could not unpack {} from request", class_name(kind))));
            };
            let existing = resolve_item(board, self.board_uuid, item.uuid());
            if create && existing.is_some() {
                let message = format!("an item with UUID {} already exists", item.uuid());
                results.push((item_status(cmd::ItemStatusCode::IscExisting, message), any.clone()));
                continue;
            }
            if !create && existing.is_none() {
                let message = format!("an item with UUID {} does not exist", item.uuid());
                results.push((item_status(cmd::ItemStatusCode::IscNonexistent, message), any.clone()));
                continue;
            }
            if create && !board.enabled_layers.and(item.layer_set(board)).any() {
                let message = "attempted to add item with no overlapping layers with the board";
                results.push((item_status(cmd::ItemStatusCode::IscInvalidData, message), any.clone()));
                continue;
            }
            if matches!(item, NewItem::Group(_)) && matches!(container, Container::Board) && create {
                let message = "Kelvin does not create a group of board items through the API yet";
                results.push((item_status(cmd::ItemStatusCode::IscInvalidType, message), any.clone()));
                continue;
            }
            let ok = item_status(cmd::ItemStatusCode::IscOk, "");
            if create {
                if let NewItem::Footprint(footprint) = &mut item {
                    reset_child_uuids(footprint);
                }
                match container {
                    Container::Footprint(footprint) => {
                        let staged = staged_footprint(pending, footprint);
                        let packed = item.item_ref(Some(staged)).pack(&ctx);
                        add_child(staged, item);
                        results.push((ok, packed));
                    }
                    Container::Board | Container::Table => {
                        let packed = item.item_ref(None).pack(&ctx);
                        if let Some(text) = item_text(board, &nets, &mut item) {
                            pending.calls.push(call("item.add", json!({ "document": document, "text": text })));
                        }
                        results.push((ok, packed));
                    }
                }
                continue;
            }
            let id = item.uuid();
            let packed = match existing.expect("an update names an item") {
                ItemRef::Footprint(_) => {
                    let NewItem::Footprint(footprint) = item else {
                        results.push((ok, Any::default()));
                        continue;
                    };
                    let packed = ItemRef::Footprint(&footprint).pack(&ctx);
                    pending.footprints.insert(id, footprint);
                    packed
                }
                ItemRef::Pad(_, footprint)
                | ItemRef::Field(_, footprint)
                | ItemRef::Drawing(_, Some(footprint))
                | ItemRef::Zone(_, Some(footprint))
                | ItemRef::Group(_, Some(footprint))
                | ItemRef::Point(_, Some(footprint)) => {
                    let staged = staged_footprint(pending, footprint);
                    let packed = item.item_ref(Some(staged)).pack(&ctx);
                    edit_child(staged, id, Some(item));
                    packed
                }
                ItemRef::Board | ItemRef::Generator(_) => item.item_ref(None).pack(&ctx),
                ItemRef::Track(_) | ItemRef::Drawing(_, None) | ItemRef::Zone(_, None) | ItemRef::Group(_, None) | ItemRef::Point(_, None) => {
                    let packed = item.item_ref(None).pack(&ctx);
                    if let Some(text) = item_text(board, &nets, &mut item) {
                        pending.calls.push(call("item.replace", json!({ "id": id.to_string(), "text": text })));
                    }
                    packed
                }
            };
            results.push((ok, packed));
        }
        pending.nets = Some(nets);
        if !self.commits.is_active(client) {
            let message = if create { "Created items via API" } else { "Modified items via API" };
            self.commits.push(engine, client, message)?;
        }
        Ok(results)
    }

    /// `deleteItemsInternal`: each found item is removed in one commit. A footprint's own item leaves the footprint,
    /// and a field is hidden; a group or a generator goes without its members.
    pub(super) fn delete_items_internal(
        &mut self,
        engine: &mut Engine,
        client: &str,
        items_to_delete: &mut BTreeMap<Kiid, cmd::ItemDeletionStatus>,
    ) -> Result<(), ApiResponseStatus> {
        let (_, board) = board(engine);
        let pending = self.commits.current(client);
        for (id, status) in items_to_delete.iter_mut() {
            let Some(item) = resolve_item(board, self.board_uuid, *id) else { continue };
            *status = cmd::ItemDeletionStatus::IdsOk;
            match item {
                ItemRef::Footprint(footprint) => {
                    pending.footprints.remove(&footprint.uuid);
                    pending.calls.push(call("item.delete", json!({ "ids": [footprint.uuid.to_string()] })));
                }
                ItemRef::Pad(_, footprint)
                | ItemRef::Field(_, footprint)
                | ItemRef::Drawing(_, Some(footprint))
                | ItemRef::Zone(_, Some(footprint))
                | ItemRef::Group(_, Some(footprint))
                | ItemRef::Point(_, Some(footprint)) => edit_child(staged_footprint(pending, footprint), *id, None),
                ItemRef::Group(group, None) => pending.calls.push(call("board_item.ungroup", json!({ "ids": [group.uuid.to_string()] }))),
                ItemRef::Generator(generator) => pending.calls.push(call("board_item.ungroup", json!({ "ids": [generator.uuid.to_string()] }))),
                ItemRef::Track(track) => pending.calls.push(call("item.delete", json!({ "ids": [track.uuid().to_string()] }))),
                ItemRef::Drawing(drawing, None) => pending.calls.push(call("item.delete", json!({ "ids": [drawing.uuid().to_string()] }))),
                ItemRef::Zone(zone, None) => pending.calls.push(call("item.delete", json!({ "ids": [zone.uuid.to_string()] }))),
                ItemRef::Point(point, None) => pending.calls.push(call("item.delete", json!({ "ids": [point.uuid.to_string()] }))),
                ItemRef::Board => {}
            }
        }
        if !self.commits.is_active(client) {
            self.commits.push(engine, client, "Deleted items via API")?;
        }
        Ok(())
    }
}
