// Port of KiCad 10.0.8 pcbnew/api/api_handler_pcb.cpp (handleFlipItems) and FromProtoEnum of
// common/api/api_enums.cpp (BoardFlipDirection).

use kelvin_engine::core::pcb_item::{self, BoardItem};
use kelvin_engine::core::pcb_transform::{flip_item, normalize_item, refusal, FlipContext};
use kelvin_engine::core::{DocId, Engine, Item};
use kelvin_engine::geom::shape::FlipDirection;
use kelvin_engine::kiid::Kiid;

use super::commit::item_status;
use super::move_items::stage_replacement;
use super::{board, resolve_item, ItemRef, PcbHandler};
use crate::board::BoardCtx;
use crate::kiapi::board::commands as bc;
use crate::kiapi::common::commands as cmd;
use crate::kiapi::common::types as ct;
use crate::kiapi::common::{ApiResponseStatus, ApiStatusCode};
use crate::server::{status, unhandled};

pub(super) fn item_ref(item: &BoardItem) -> ItemRef<'_> {
    match item {
        BoardItem::Footprint(footprint) => ItemRef::Footprint(footprint),
        BoardItem::Drawing(drawing) => ItemRef::Drawing(drawing, None),
        BoardItem::Track(track) => ItemRef::Track(track),
        BoardItem::Zone(zone) => ItemRef::Zone(zone, None),
        BoardItem::Point(point) => ItemRef::Point(point, None),
        BoardItem::Group(group) => ItemRef::Group(group, None),
        BoardItem::Generator(generator) => ItemRef::Generator(generator),
    }
}

pub(super) fn unported(what: &str) -> ApiResponseStatus {
    status(ApiStatusCode::AsUnimplemented, format!("Kelvin cannot flip {what} yet"))
}

impl PcbHandler {
    pub(super) fn handle_flip_items(&mut self, engine: &mut Engine, client: &str, request: &bc::FlipItems) -> Result<bc::FlipItemsResponse, ApiResponseStatus> {
        if Self::validate_item_header_document(engine, request.header.as_ref()).is_err() {
            return Err(unhandled());
        }
        let direction = match request.direction() {
            bc::BoardFlipDirection::BfdLeftRight => FlipDirection::LeftRight,
            bc::BoardFlipDirection::BfdUnknown | bc::BoardFlipDirection::BfdTopBottom => FlipDirection::TopBottom,
        };
        let mut response = bc::FlipItemsResponse { header: request.header.clone(), status: ct::ItemRequestStatus::IrsOk as i32, flipped_items: Vec::new() };
        let mut flips: Vec<BoardItem> = Vec::new();
        {
            let (_, board) = board(engine);
            let context = FlipContext::new(board);
            let ctx = BoardCtx::new(board, self.board_uuid);
            for id in &request.items {
                let uuid = Kiid::parse(&id.value);
                let Some(found) = uuid.and_then(|uuid| resolve_item(board, self.board_uuid, uuid)) else {
                    let message = format!("an item with UUID {} does not exist", id.value);
                    response.flipped_items.push(bc::ItemFlipResult { status: Some(item_status(cmd::ItemStatusCode::IscNonexistent, message)), item: None });
                    continue;
                };
                let uuid = uuid.expect("a resolved item has a parsed id");
                let top_level = match found {
                    ItemRef::Footprint(_) | ItemRef::Track(_) | ItemRef::Drawing(_, None) | ItemRef::Zone(_, None) | ItemRef::Point(_, None) => true,
                    ItemRef::Board => return Err(unported("the board")),
                    ItemRef::Generator(_) | ItemRef::Group(_, None) => return Err(unported("a group or a generator")),
                    ItemRef::Pad(..) | ItemRef::Field(..) | ItemRef::Drawing(_, Some(_)) | ItemRef::Zone(_, Some(_)) | ItemRef::Group(_, Some(_)) | ItemRef::Point(_, Some(_)) => false,
                };
                if !top_level {
                    return Err(unported("a pad, a field or another item inside a footprint on its own"));
                }
                let design = engine.design();
                let slot = design.locate(DocId::Board, uuid).expect("a resolved top-level item has a slot");
                let Item::Board(mut flipped) = design.get(DocId::Board, slot) else { unreachable!("a board slot holds a board item") };
                if let Some(reason) = refusal(&flipped, None) {
                    return Err(unported(&reason));
                }
                let centre = pcb_item::position(flipped.as_ref()).expect("a top-level item has a position");
                flip_item(&mut flipped, centre, direction, &context);
                normalize_item(&mut flipped);
                response.flipped_items.push(bc::ItemFlipResult {
                    status: Some(item_status(cmd::ItemStatusCode::IscOk, "")),
                    item: Some(item_ref(&flipped).pack(&ctx)),
                });
                flips.push(flipped);
            }
        }
        if !flips.is_empty() {
            let (_, board) = board(engine);
            let pending = self.commits.current(client);
            for item in flips {
                stage_replacement(pending, board, item);
            }
            if !self.commits.is_active(client) {
                self.commits.push(engine, client, "Flipped items via API")?;
            }
        }
        Ok(response)
    }
}
