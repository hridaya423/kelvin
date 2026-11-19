// Port of KiCad 10.0.8 pcbnew/api/api_handler_pcb.cpp (handleGetNets, handleGetItemsByNet, handleGetItemsByNetClass,
// parseRequestedItemTypes, handleGetBoardEnabledLayers, handleGetBoardOrigin, handleGetBoardLayerName,
// handleGetBoardLayerByName) and BOARD::GetLayerID of pcbnew/board.cpp.

use std::collections::BTreeSet;

use kelvin_engine::core::Engine;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::board_connected_item::ItemRef as ConnectedRef;
use kelvin_engine::pcb::item::{PCB_ARC_T, PCB_PAD_T, PCB_SHAPE_T, PCB_TRACE_T, PCB_VIA_T, PCB_ZONE_T};
use kelvin_engine::pcb::layer::{Lset, PcbLayerId, PCB_LAYER_ID_COUNT, RESCUE, UNDEFINED_LAYER};
use kelvin_engine::pcb::net_settings::NetSettings;
use kelvin_engine::sch::connectivity::graph::wx_cmp;
use prost_types::Any;

use super::{board, validate_document_internal, ItemRef, PcbHandler};
use crate::board::{pack_layer_set, BoardCtx};
use crate::enums::{kicad_t_from_proto, layer_from_proto, layer_to_proto, KicadT};
use crate::kiapi::board::commands as bc;
use crate::kiapi::board::types as bt;
use crate::kiapi::common::commands as cmd;
use crate::kiapi::common::types as ct;
use crate::kiapi::common::ApiResponseStatus;
use crate::server::{bad_request, unhandled};
use crate::utils::pack_vector2;

/// `API_HANDLER_EDITOR::validateDocument`.
pub(super) fn validate_document(engine: &Engine, document: Option<&ct::DocumentSpecifier>) -> Result<(), ApiResponseStatus> {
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

/// `parseRequestedItemTypes`: the known types, in request order.
fn parse_requested_item_types(types: &[i32]) -> Vec<KicadT> {
    types.iter().filter_map(|&value| kicad_t_from_proto(value)).collect()
}

/// The `KICAD_T` value that the connectivity items carry.
fn connectivity_type(kind: KicadT) -> Option<i32> {
    Some(match kind {
        KicadT::PcbPad => PCB_PAD_T,
        KicadT::PcbVia => PCB_VIA_T,
        KicadT::PcbTrace => PCB_TRACE_T,
        KicadT::PcbArc => PCB_ARC_T,
        KicadT::PcbShape => PCB_SHAPE_T,
        KicadT::PcbZone => PCB_ZONE_T,
        _ => return None,
    })
}

fn connected_item(board: &Board, item: ConnectedRef) -> ItemRef<'_> {
    match item {
        ConnectedRef::Pad { footprint, pad } => {
            let footprint = &board.footprints[footprint as usize];
            ItemRef::Pad(&footprint.pads[pad as usize], footprint)
        }
        ConnectedRef::Track(index) => ItemRef::Track(&board.tracks[index as usize]),
        ConnectedRef::Zone(index) => ItemRef::Zone(&board.zones[index as usize], None),
        ConnectedRef::Shape(index) => ItemRef::Drawing(&board.drawings[index as usize], None),
    }
}

/// The nets as `NETINFO_LIST` iterates them: by name, one net for each name.
fn nets_by_name(board: &Board) -> Vec<(i32, &str)> {
    let mut nets: Vec<(i32, &str)> = board.nets.iter().enumerate().map(|(code, name)| (code as i32, name.as_str())).collect();
    nets.sort_by(|a, b| wx_cmp(a.1, b.1));
    nets.dedup_by(|a, b| a.1 == b.1);
    nets
}

/// The settings that give `NETINFO_ITEM::GetNetClass`: `SynchronizeNetsAndNetClasses` sets each net's effective net
/// class from the project's net settings.
fn net_settings(engine: &Engine, board: &Board) -> NetSettings {
    NetSettings::load(engine.project.as_ref().map(|project| &project.file), &board.legacy)
}

/// Whether the effective net class of `net` is one of `classes`, as `ContainsNetclassWithName` matches them.
fn in_net_classes(settings: &NetSettings, net: &str, classes: &BTreeSet<String>) -> bool {
    let nc = settings.effective_net_class(net);
    classes.iter().any(|class| nc.contains_netclass_with_name(class))
}

/// `parseRequestedItemTypes` with the default of the net requests: pads, vias, tracks, arcs, shapes and zones.
fn net_item_types(types: &[i32]) -> Result<Vec<i32>, ApiResponseStatus> {
    let mut parsed = parse_requested_item_types(types);
    if !types.is_empty() && parsed.is_empty() {
        return Err(bad_request("none of the requested types are valid for a Board object"));
    }
    if types.is_empty() {
        parsed = vec![KicadT::PcbPad, KicadT::PcbVia, KicadT::PcbTrace, KicadT::PcbArc, KicadT::PcbShape, KicadT::PcbZone];
    }
    Ok(parsed.into_iter().filter_map(connectivity_type).collect())
}

/// `GetNetItems` of each net code in turn, each item once.
fn net_items(engine: &Engine, ctx: &BoardCtx, board: &Board, codes: impl Iterator<Item = i32>, types: &[i32]) -> Vec<Any> {
    let data = engine.design().connectivity().expect("a loaded board has connectivity data");
    let mut inserted: BTreeSet<Kiid> = BTreeSet::new();
    let mut items = Vec::new();
    for code in codes {
        for item in data.net_items(code, types) {
            let item = connected_item(board, item);
            if inserted.insert(item_uuid(item)) {
                items.push(item.pack(ctx));
            }
        }
    }
    items
}

/// `BOARD::GetLayerID`: a layer's canonical or user name, then the standard names.
fn get_layer_id(board: &Board, name: &str) -> PcbLayerId {
    if let Some(index) = board.layers.iter().position(|layer| layer.name == name || layer.user_name == name) {
        return PcbLayerId(index as i32);
    }
    (0..PCB_LAYER_ID_COUNT).map(PcbLayerId).find(|layer| layer.standard_name() == name).unwrap_or(UNDEFINED_LAYER)
}

impl PcbHandler {
    /// `handleGetNets`: the nets in name order, those of the filter's net classes when it names any.
    pub(super) fn handle_get_nets(&self, engine: &Engine, request: &bc::GetNets) -> Result<bc::NetsResponse, ApiResponseStatus> {
        validate_document(engine, request.board.as_ref())?;
        let (_, board) = board(engine);
        let filter: BTreeSet<String> = request.netclass_filter.iter().cloned().collect();
        let settings = (!filter.is_empty()).then(|| net_settings(engine, board));
        let nets = nets_by_name(board)
            .into_iter()
            .filter(|(_, name)| settings.as_ref().is_none_or(|settings| in_net_classes(settings, name, &filter)))
            .map(|(code, name)| bt::Net { code: Some(bt::NetCode { value: code }), name: name.to_string() })
            .collect();
        Ok(bc::NetsResponse { nets })
    }

    /// `handleGetItemsByNet`: the connected items of each named net, each item once.
    pub(super) fn handle_get_items_by_net(&self, engine: &Engine, request: &bc::GetItemsByNet) -> Result<cmd::GetItemsResponse, ApiResponseStatus> {
        if Self::validate_item_header_document(engine, request.header.as_ref()).is_err() {
            return Err(unhandled());
        }
        let types = net_item_types(&request.types)?;
        let (_, board) = board(engine);
        let ctx = BoardCtx::new(board, self.board_uuid);
        let codes = request.nets.iter().filter_map(|net| board.nets.iter().position(|name| *name == net.name).map(|code| code as i32));
        let items = net_items(engine, &ctx, board, codes, &types);
        Ok(cmd::GetItemsResponse { header: None, status: ct::ItemRequestStatus::IrsOk as i32, items })
    }

    /// `handleGetItemsByNetClass`: the connected items of the nets in name order, of those whose effective net class
    /// is a requested one when the request names any.
    pub(super) fn handle_get_items_by_net_class(
        &self,
        engine: &Engine,
        request: &bc::GetItemsByNetClass,
    ) -> Result<cmd::GetItemsResponse, ApiResponseStatus> {
        if Self::validate_item_header_document(engine, request.header.as_ref()).is_err() {
            return Err(unhandled());
        }
        let types = net_item_types(&request.types)?;
        let (_, board) = board(engine);
        let classes: BTreeSet<String> = request.net_classes.iter().cloned().collect();
        let settings = net_settings(engine, board);
        let ctx = BoardCtx::new(board, self.board_uuid);
        let codes = nets_by_name(board)
            .into_iter()
            .filter(|(_, name)| classes.is_empty() || in_net_classes(&settings, name, &classes))
            .map(|(code, _)| code);
        let items = net_items(engine, &ctx, board, codes, &types);
        Ok(cmd::GetItemsResponse { header: None, status: ct::ItemRequestStatus::IrsOk as i32, items })
    }

    /// `handleGetBoardEnabledLayers`: the Rescue layer is left out and every copper layer is in.
    pub(super) fn handle_get_board_enabled_layers(
        &self,
        engine: &Engine,
        request: &bc::GetBoardEnabledLayers,
    ) -> Result<bc::BoardEnabledLayersResponse, ApiResponseStatus> {
        validate_document(engine, request.board.as_ref())?;
        let (_, board) = board(engine);
        let mut enabled = board.enabled_layers;
        enabled.reset(RESCUE);
        let enabled = enabled.or(Lset::all_cu_mask(board.copper_layer_count));
        Ok(bc::BoardEnabledLayersResponse { copper_layer_count: board.copper_layer_count as u32, layers: pack_layer_set(enabled) })
    }

    pub(super) fn handle_get_board_origin(&self, engine: &Engine, request: &bc::GetBoardOrigin) -> Result<ct::Vector2, ApiResponseStatus> {
        validate_document(engine, request.board.as_ref())?;
        let (_, board) = board(engine);
        let origin = match request.r#type() {
            bc::BoardOriginType::BotGrid => board.design.grid_origin,
            bc::BoardOriginType::BotDrill => board.design.aux_origin,
            bc::BoardOriginType::BotUnknown => return Err(bad_request("Unexpected origin type")),
        };
        Ok(pack_vector2(origin).unwrap_or_default())
    }

    pub(super) fn handle_get_board_layer_name(&self, engine: &Engine, request: &bc::GetBoardLayerName) -> Result<bc::BoardLayerNameResponse, ApiResponseStatus> {
        validate_document(engine, request.board.as_ref())?;
        let (_, board) = board(engine);
        Ok(bc::BoardLayerNameResponse { name: board.layer_name(layer_from_proto(request.layer)) })
    }

    pub(super) fn handle_get_board_layer_by_name(&self, engine: &Engine, request: &bc::GetBoardLayerByName) -> Result<bc::BoardLayerResponse, ApiResponseStatus> {
        validate_document(engine, request.board.as_ref())?;
        let (_, board) = board(engine);
        Ok(bc::BoardLayerResponse { layer: layer_to_proto(get_layer_id(board, &request.name)) })
    }
}

impl PcbHandler {
    pub(super) fn handle_get_title_block_info(&self, engine: &Engine, request: &cmd::GetTitleBlockInfo) -> Result<ct::TitleBlockInfo, ApiResponseStatus> {
        validate_document(engine, request.document.as_ref())?;
        let (_, board) = board(engine);
        let block = &board.title_block;
        let [comment1, comment2, comment3, comment4, comment5, comment6, comment7, comment8, comment9] = block.comments.clone();
        Ok(ct::TitleBlockInfo {
            title: block.title.clone(),
            date: block.date.clone(),
            revision: block.revision.clone(),
            company: block.company.clone(),
            comment1,
            comment2,
            comment3,
            comment4,
            comment5,
            comment6,
            comment7,
            comment8,
            comment9,
        })
    }

    /// `handleGetVariants`: the variant names in the board's order, each with `GetVariantDescription`.
    pub(super) fn handle_get_variants(&self, engine: &Engine, request: &cmd::GetVariants) -> Result<cmd::VariantsResponse, ApiResponseStatus> {
        validate_document(engine, request.document.as_ref())?;
        let (_, board) = board(engine);
        let variants =
            board.variants.iter().map(|variant| ct::DesignVariant { name: variant.name.clone(), description: variant.description.clone() }).collect();
        Ok(cmd::VariantsResponse { document: request.document.clone(), variants })
    }

    /// `handleGetCurrentVariant`. The engine keeps no current variant, so the answer is KiCad's for a board just
    /// opened: none.
    pub(super) fn handle_get_current_variant(&self, engine: &Engine, request: &cmd::GetCurrentVariant) -> Result<cmd::CurrentVariantResponse, ApiResponseStatus> {
        validate_document(engine, request.document.as_ref())?;
        Ok(cmd::CurrentVariantResponse { name: None })
    }

    /// `handleSaveDocument`. The engine writes the documents that changed; KiCad's `SaveBoard` also rewrites an
    /// unchanged board.
    pub(super) fn handle_save_document(&self, engine: &mut Engine, request: &cmd::SaveDocument) -> Result<(), ApiResponseStatus> {
        validate_document(engine, request.document.as_ref())?;
        engine.save().map(|_| ()).map_err(|error| bad_request(error.to_string()))
    }
}

fn item_uuid(item: ItemRef) -> Kiid {
    match item {
        ItemRef::Pad(pad, _) => pad.uuid,
        ItemRef::Track(track) => track.uuid(),
        ItemRef::Zone(zone, _) => zone.uuid,
        ItemRef::Drawing(drawing, _) => drawing.uuid(),
        _ => unreachable!("a connected item is a pad, track, zone or shape"),
    }
}
