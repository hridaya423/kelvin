// Port of KiCad 10.0.8 pcbnew/api/api_handler_pcb.cpp (handleGetBoundingBox, handleGetPadShapeAsPolygon,
// handleCheckPadstackPresenceOnLayers).

use kelvin_engine::core::Engine;
use kelvin_engine::geom::shape::ErrorLoc;
use kelvin_engine::geom::shape_poly_set::ShapePolySet;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::design_settings::BoardDesignSettings;
use kelvin_engine::pcb::expr::item::ItemId;
use kelvin_engine::pcb::expr::ExprBoard;
use kelvin_engine::properties::ItemRef as ExprItem;
use kelvin_engine::pcb::layer::Lset;
use kelvin_engine::pcb::net_settings::NetSettings;
use kelvin_engine::pcb::polyline::file_poly;

use super::{board, validate_document_internal, PcbHandler};
use crate::enums::{layer_from_proto, layer_to_proto};
use crate::kiapi::board::commands as bc;
use crate::kiapi::common::commands as cmd;
use crate::kiapi::common::types as ct;
use crate::kiapi::common::ApiResponseStatus;
use crate::server::{bad_request, unhandled};
use crate::utils::{pack_box2, pack_poly_line};

fn with_expr_board<R>(engine: &Engine, look: impl FnOnce(&ExprBoard, &BoardDesignSettings) -> R) -> Result<R, ApiResponseStatus> {
    let (_, board) = board(engine);
    let file = engine.project.as_ref().map(|project| &project.file);
    let settings = BoardDesignSettings::load(file, board);
    let net_settings = NetSettings::load(file, &board.legacy);
    let connectivity = engine.design().connectivity().ok_or_else(|| bad_request("the board has no connectivity data"))?;
    let expr = ExprBoard::new(board, &settings, &net_settings, connectivity);
    Ok(look(&expr, &settings))
}

fn document_is_open(engine: &Engine, document: Option<&ct::DocumentSpecifier>) -> Result<(), ApiResponseStatus> {
    let document = document.cloned().unwrap_or_default();
    if validate_document_internal(engine, &document) {
        return Ok(());
    }
    let name = match &document.identifier {
        Some(ct::document_specifier::Identifier::BoardFilename(name)) => name.clone(),
        _ => String::new(),
    };
    Err(bad_request(format!("the requested document {name} is not open")))
}

impl PcbHandler {
    pub(super) fn handle_get_bounding_box(&self, engine: &Engine, request: &cmd::GetBoundingBox) -> Result<cmd::GetBoundingBoxResponse, ApiResponseStatus> {
        if Self::validate_item_header_document(engine, request.header.as_ref()).is_err() {
            return Err(unhandled());
        }
        let include_text = request.mode() == cmd::BoundingBoxMode::BbmItemAndChildText;
        with_expr_board(engine, |expr, _| {
            let mut response = cmd::GetBoundingBoxResponse::default();
            for id in &request.items {
                let Some(item) = Kiid::parse(&id.value).and_then(|uuid| expr.item_by_uuid(&uuid)) else { continue };
                let bbox = match item {
                    ItemId::Footprint(index) => expr.footprint_bbox(index as usize, include_text),
                    other => expr.bounding_box(other),
                };
                response.items.push(ct::Kiid { value: id.value.clone() });
                response.boxes.push(pack_box2(bbox.position(), V2::new(bbox.size().x as i32, bbox.size().y as i32)));
            }
            response
        })
    }

    pub(super) fn handle_get_pad_shape_as_polygon(&self, engine: &Engine, request: &bc::GetPadShapeAsPolygon) -> Result<bc::PadShapeAsPolygonResponse, ApiResponseStatus> {
        document_is_open(engine, request.board.as_ref())?;
        let layer = layer_from_proto(request.layer);
        with_expr_board(engine, |expr, settings| {
            let mut response = bc::PadShapeAsPolygonResponse::default();
            for id in &request.pads {
                let Some(item) = Kiid::parse(&id.value).and_then(|uuid| expr.item_by_uuid(&uuid)) else { continue };
                let ExprItem::Pad(pad) = item.view(expr.board) else { continue };
                response.pads.push(ct::Kiid { value: id.value.clone() });
                let mut poly = ShapePolySet::default();
                let effective = pad.padstack.effective_layer_for(layer);
                pad.transform_shape_to_polygon(&mut poly, effective, 0, settings.max_error, ErrorLoc::Inside, settings.max_error);
                let outline = file_poly(&poly).into_iter().next().and_then(|polygon| polygon.into_iter().next()).unwrap_or_default();
                response.polygons.push(ct::PolygonWithHoles { outline: Some(pack_poly_line(&outline)), holes: Vec::new() });
            }
            response
        })
    }

    pub(super) fn handle_check_padstack_presence(
        &self,
        engine: &Engine,
        request: &bc::CheckPadstackPresenceOnLayers,
    ) -> Result<bc::PadstackPresenceResponse, ApiResponseStatus> {
        document_is_open(engine, request.board.as_ref())?;
        let mut layers = Lset::default();
        for &layer in &request.layers {
            layers.set(layer_from_proto(layer));
        }
        with_expr_board(engine, |expr, _| {
            let mut response = bc::PadstackPresenceResponse::default();
            for id in &request.items {
                let Some(item) = Kiid::parse(&id.value).and_then(|uuid| expr.item_by_uuid(&uuid)) else { continue };
                if !matches!(item.view(expr.board), ExprItem::Pad(_) | ExprItem::Via(_)) {
                    continue;
                }
                let uuid = item.uuid(expr.board).to_string();
                for layer in layers.seq() {
                    let flashed = kelvin_engine::pcb::drc::geometry::flash_layer(expr, item, layer);
                    let presence = if flashed { bc::PadstackPresence::PspPresent } else { bc::PadstackPresence::PspNotPresent };
                    response.entries.push(bc::PadstackPresenceEntry { item: Some(ct::Kiid { value: uuid.clone() }), layer: layer_to_proto(layer), presence: presence as i32 });
                }
            }
            response
        })
    }
}
