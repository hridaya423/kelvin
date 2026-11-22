use kelvin_engine::core::pcb_item;
use kelvin_engine::core::{DocId, Engine, Item};
use kelvin_engine::kiid::Kiid;
use serde_json::json;

use super::commit::{call, item_status};
use super::flip::{item_ref, unported};
use super::{board, resolve_item, ItemRef, PcbHandler};
use crate::board::BoardCtx;
use crate::kiapi::board::commands as bc;
use crate::kiapi::common::commands as cmd;
use crate::kiapi::common::types as ct;
use crate::kiapi::common::ApiResponseStatus;
use crate::server::unhandled;
use crate::utils::unpack_vector2;

impl PcbHandler {
    pub(super) fn handle_move_items(&mut self, engine: &mut Engine, client: &str, request: &bc::KelvinMoveItems) -> Result<bc::KelvinMoveItemsResponse, ApiResponseStatus> {
        if Self::validate_item_header_document(engine, request.header.as_ref()).is_err() {
            return Err(unhandled());
        }
        let delta = unpack_vector2(request.delta.as_ref());
        let mut response = bc::KelvinMoveItemsResponse { header: request.header.clone(), status: ct::ItemRequestStatus::IrsOk as i32, moved_items: Vec::new() };
        let mut moves = Vec::new();
        {
            let (_, board) = board(engine);
            let ctx = BoardCtx::new(board, self.board_uuid);
            for id in &request.items {
                let uuid = Kiid::parse(&id.value);
                let Some(found) = uuid.and_then(|uuid| resolve_item(board, self.board_uuid, uuid)) else {
                    let message = format!("an item with UUID {} does not exist", id.value);
                    response.moved_items.push(bc::KelvinItemMoveResult { status: Some(item_status(cmd::ItemStatusCode::IscNonexistent, message)), item: None });
                    continue;
                };
                let uuid = uuid.expect("a resolved item has a parsed id");
                match found {
                    ItemRef::Footprint(_) | ItemRef::Track(_) | ItemRef::Drawing(_, None) | ItemRef::Zone(_, None) | ItemRef::Point(_, None) => {}
                    _ => return Err(unported("a board, a group, a generator or an item inside a footprint on its own")),
                }
                let design = engine.design();
                let slot = design.locate(DocId::Board, uuid).expect("a resolved top-level item has a slot");
                let Item::Board(mut moved) = design.get(DocId::Board, slot) else { unreachable!("a board slot holds a board item") };
                pcb_item::move_item(&mut moved, delta);
                response.moved_items.push(bc::KelvinItemMoveResult { status: Some(item_status(cmd::ItemStatusCode::IscOk, "")), item: Some(item_ref(&moved).pack(&ctx)) });
                moves.push(call("item.move", json!({ "ids": [uuid.to_string()], "dx": delta.x, "dy": delta.y })));
            }
        }
        if !moves.is_empty() {
            self.commits.current(client).calls.extend(moves);
            if !self.commits.is_active(client) {
                self.commits.push(engine, client, "Moved items via API")?;
            }
        }
        Ok(response)
    }
}
