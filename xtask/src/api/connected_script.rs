use std::collections::BTreeSet;

use kelvin_api::enums::{kicad_t_to_proto, KicadT};
use kelvin_api::kiapi::board::commands as bc;
use kelvin_api::kiapi::common::commands as cmd;
use kelvin_api::kiapi::common::types as ct;
use kelvin_api::kiapi::common::{ApiResponse, ApiStatusCode};
use kelvin_api::board::BoardCtx;
use kelvin_engine::core::Engine;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board_connected_item::ItemRef as ConnectedRef;
use kelvin_engine::pcb::item::{PCB_PAD_T, PCB_VIA_T};

use super::common_script::pcb_document;
use super::{connected_item, error, item_uuid, ok, request, Snapshot, Tally};

const SOURCES_CHECKED: usize = 40;

fn uuid_of(board: &kelvin_engine::pcb::board::Board, item: ConnectedRef) -> Kiid {
    item_uuid(&connected_item(board, item))
}

pub fn expectations(engine: &Engine, snapshot: &Snapshot, name: &str, tally: &mut Tally, token: &str, board_uuid: Kiid) -> Vec<(String, Vec<u8>, ApiResponse)> {
    let board = &snapshot.board;
    let Some(data) = engine.design().connectivity() else { return Vec::new() };
    let ctx = BoardCtx::new(board, board_uuid);
    let document = pcb_document(snapshot);
    let header = Some(ct::ItemHeader { document: Some(document.clone()), container: None, field_mask: None });
    let mut sources: Vec<ConnectedRef> = Vec::new();
    for (index, footprint) in board.footprints.iter().enumerate().take(20) {
        sources.extend(footprint.pads.iter().enumerate().take(2).map(|(pad, _)| ConnectedRef::Pad { footprint: index as u32, pad: pad as u32 }));
    }
    sources.extend((0..board.tracks.len().min(SOURCES_CHECKED) as u32).map(ConnectedRef::Track));
    sources.extend((0..board.zones.len().min(5) as u32).map(ConnectedRef::Zone));
    sources.truncate(SOURCES_CHECKED + 40);
    let mut seen = BTreeSet::new();
    let mut unique = BTreeSet::new();
    for source in &sources {
        let uuid = uuid_of(board, *source);
        if !seen.insert(uuid) {
            unique.insert(uuid);
        }
    }
    sources.retain(|source| !unique.contains(&uuid_of(board, *source)));

    let connected = |sources: &[ConnectedRef], only: Option<i32>| {
        let mut inserted = BTreeSet::new();
        let mut items = Vec::new();
        for source in sources {
            for item in data.connected_items_clean(board, *source, false, false) {
                if only.is_some_and(|kind| board.item_type(item) != kind) {
                    continue;
                }
                let item = connected_item(board, item);
                if inserted.insert(item_uuid(&item)) {
                    items.push(item.pack(&ctx));
                }
            }
        }
        cmd::GetItemsResponse { header: None, status: ct::ItemRequestStatus::IrsOk as i32, items }
    };
    let ids = |sources: &[ConnectedRef]| -> Vec<ct::Kiid> { sources.iter().map(|source| ct::Kiid { value: uuid_of(board, *source).to_string() }).collect() };
    let ask = |sources: &[ConnectedRef], types: Vec<i32>| request(token, &bc::GetConnectedItems { header: header.clone(), items: ids(sources), types });

    let mut out = Vec::new();
    let mut checked = 0usize;
    for source in &sources {
        let net = board.item_net(*source);
        let found = data.connected_items_clean(board, *source, false, false);
        if net > 0 {
            let on_net: BTreeSet<ConnectedRef> = snapshot.net_items[net as usize].iter().copied().collect();
            let passed = found.is_empty() || found.contains(source) && found.iter().all(|item| board.item_net(*item) == net && on_net.contains(item));
            tally.check(name, "GetConnectedItems (items of one net, source included)", passed, || format!("source {source:?}, net {net}, found {found:?}"));
        }
        checked += 1;
        if checked <= SOURCES_CHECKED {
            out.push(("GetConnectedItems (one item)".to_string(), ask(std::slice::from_ref(source), Vec::new()), ok(token, &connected(std::slice::from_ref(source), None))));
        }
    }
    let no_sources = error(token, ApiStatusCode::AsBadRequest, "none of the requested IDs were found or valid connected items");
    if sources.is_empty() {
        out.push(("GetConnectedItems (no valid source)".to_string(), ask(&sources, Vec::new()), no_sources.clone()));
    } else {
        out.push(("GetConnectedItems (all sources)".to_string(), ask(&sources, Vec::new()), ok(token, &connected(&sources, None))));
        let pad = kicad_t_to_proto(KicadT::PcbPad) as i32;
        let via = kicad_t_to_proto(KicadT::PcbVia) as i32;
        out.push(("GetConnectedItems (pads)".to_string(), ask(&sources, vec![pad]), ok(token, &connected(&sources, Some(PCB_PAD_T)))));
        out.push(("GetConnectedItems (vias)".to_string(), ask(&sources, vec![via]), ok(token, &connected(&sources, Some(PCB_VIA_T)))));
    }
    let footprint = kicad_t_to_proto(KicadT::PcbFootprint) as i32;
    out.push((
        "GetConnectedItems (footprints)".to_string(),
        ask(&sources, vec![footprint]),
        if sources.is_empty() { no_sources } else { ok(token, &cmd::GetItemsResponse { header: None, status: ct::ItemRequestStatus::IrsOk as i32, items: Vec::new() }) },
    ));
    out.push((
        "GetConnectedItems (unknown type)".to_string(),
        ask(&sources, vec![ct::KiCadObjectType::KotUnknown as i32]),
        error(token, ApiStatusCode::AsBadRequest, "none of the requested types are valid for a Board object"),
    ));
    let missing = bc::GetConnectedItems { header: header.clone(), items: vec![ct::Kiid { value: Kiid::random().to_string() }], types: Vec::new() };
    out.push((
        "GetConnectedItems (unknown id)".to_string(),
        request(token, &missing),
        error(token, ApiStatusCode::AsBadRequest, "none of the requested IDs were found or valid connected items"),
    ));
    let other = ct::DocumentSpecifier { identifier: Some(ct::document_specifier::Identifier::BoardFilename("other.kicad_pcb".to_string())), ..document };
    let elsewhere = bc::GetConnectedItems { header: Some(ct::ItemHeader { document: Some(other), container: None, field_mask: None }), items: ids(&sources), types: Vec::new() };
    out.push(("GetConnectedItems (other board)".to_string(), request(token, &elsewhere), error(token, ApiStatusCode::AsUnhandled, "no handler available for request of type kiapi.board.commands.GetConnectedItems")));
    out
}
