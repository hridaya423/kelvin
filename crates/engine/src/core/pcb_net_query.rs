// Port of KiCad 10.0.8 pcbnew/connectivity/connectivity_data.cpp (GetPadCount, GetNodeCount, GetNetItems,
// GetRatsnestForNet, GetRatsnestForComponent, RunOnUnconnectedEdges) as queries.

use crate::core::ReadScope;
use std::collections::BTreeMap;

use serde_json::{Value as Json, json};

use crate::pcb::board::Board;
use crate::pcb::board_connected_item::ItemRef;
use crate::pcb::connectivity::{ConnectivityData, UnconnectedEdge};
use crate::pcb::item::{PCB_ARC_T, PCB_PAD_T, PCB_SHAPE_T, PCB_TRACE_T, PCB_VIA_T, PCB_ZONE_T};

use super::args::{ArgDef, ArgKind, Args};
use super::queries::QueryDef;
use super::{CommandError, Engine};

pub(super) const NETS: QueryDef = QueryDef {
    name: "board.nets",
    effects: &[],
    scope: ReadScope::Board,
    title: "Nets",
    description: "Lists the board's nets with code, name, the number of pads, the number of ratsnest nodes, and the \
                  number of unconnected edges.",
    args: &[],
    run: nets,
};

pub(super) const NET_ITEMS: QueryDef = QueryDef {
    name: "board.net_items",
    effects: &[],
    scope: ReadScope::Board,
    title: "Net items",
    description: "Lists the connected items of one net: pads, tracks, arcs, vias, zones and copper shapes, with id and \
                  kind.",
    args: &[ArgDef::new("net", ArgKind::Text, "The net name; an empty name is the unconnected net 0.").required()],
    run: net_items,
};

pub(super) const RATSNEST: QueryDef = QueryDef {
    name: "board.ratsnest",
    effects: &[],
    scope: ReadScope::Board,
    title: "Ratsnest",
    description: "Lists the unconnected edges of the ratsnest, as DRC reports them: for each edge its net, the ids of \
                  the two items, their anchor positions in nanometres, and whether the ratsnest shows it. Without \
                  arguments it lists every net; net limits it to one net, footprint to the edges that end at a pad \
                  of that footprint.",
    args: &[
        ArgDef::new("net", ArgKind::Text, "Only this net."),
        ArgDef::new("footprint", ArgKind::Id, "Only the edges at the pads of this footprint."),
    ],
    run: ratsnest,
};

fn board_of(engine: &Engine) -> Result<(&Board, &ConnectivityData), CommandError> {
    let design = engine.design();
    let data = design.connectivity().ok_or_else(|| CommandError::Refused("the design has no board".to_string()))?;
    Ok((design.pcb(), data))
}

fn net_code(board: &Board, name: &str) -> Result<i32, CommandError> {
    board.find_net_by_name(name).ok_or_else(|| CommandError::argument("net", format!("the board has no net {name:?}")))
}

fn kind_name(type_: i32) -> &'static str {
    match type_ {
        PCB_PAD_T => "pad",
        PCB_TRACE_T => "segment",
        PCB_ARC_T => "arc",
        PCB_VIA_T => "via",
        PCB_ZONE_T => "zone",
        PCB_SHAPE_T => "shape",
        _ => unreachable!("a connected item is a pad, track, arc, via, zone or shape"),
    }
}

fn nets(engine: &Engine, _: &Args) -> Result<Json, CommandError> {
    let (board, data) = board_of(engine)?;
    let items = &data.algo.list.items;
    let mut pads: BTreeMap<i32, usize> = BTreeMap::new();
    for &id in &data.algo.list.order {
        let item = &items[id];
        if item.valid() && item.kicad_type == PCB_PAD_T {
            *pads.entry(board.item_net(item.parent)).or_default() += 1;
        }
    }
    let mut unconnected: BTreeMap<i32, usize> = BTreeMap::new();
    for edge in data.unconnected_edges() {
        *unconnected.entry(edge.net).or_default() += 1;
    }
    let list: Vec<Json> = (0..board.net_count() as i32)
        .map(|code| {
            json!({
                "code": code,
                "name": board.net_name(code),
                "pads": pads.get(&code).copied().unwrap_or(0),
                "nodes": data.node_count(code),
                "unconnected": unconnected.get(&code).copied().unwrap_or(0),
            })
        })
        .collect();
    Ok(json!({ "nets": list }))
}

fn net_items(engine: &Engine, args: &Args) -> Result<Json, CommandError> {
    let (board, data) = board_of(engine)?;
    let net = net_code(board, args.text("net"))?;
    let types = [PCB_PAD_T, PCB_TRACE_T, PCB_ARC_T, PCB_VIA_T, PCB_ZONE_T, PCB_SHAPE_T];
    let list: Vec<Json> = data
        .net_items(net, &types)
        .into_iter()
        .map(|item| json!({ "id": board.item_uuid(item).to_string(), "kind": kind_name(board.item_type(item)) }))
        .collect();
    Ok(json!({ "net": board.net_name(net), "items": list }))
}

fn edge_json(board: &Board, edge: &UnconnectedEdge) -> Json {
    let end = |item: ItemRef, at: crate::geom::V2| json!({ "id": board.item_uuid(item).to_string(), "at": [at.x, at.y] });
    json!({
        "net": board.net_name(edge.net),
        "source": end(edge.source, edge.source_pos),
        "target": end(edge.target, edge.target_pos),
        "visible": edge.visible,
    })
}

fn ratsnest(engine: &Engine, args: &Args) -> Result<Json, CommandError> {
    let (board, data) = board_of(engine)?;
    let mut edges = match args.opt_id("footprint") {
        Some(id) => {
            let index = board
                .footprints
                .iter()
                .position(|footprint| footprint.uuid == id)
                .ok_or_else(|| CommandError::argument("footprint", format!("{id} is not a footprint of the board")))?;
            data.ratsnest_for_component(board, index)
        }
        None => data.unconnected_edges(),
    };
    if let Some(name) = args.opt_text("net") {
        let net = net_code(board, name)?;
        edges.retain(|edge| edge.net == net);
    }
    Ok(json!({ "edges": edges.iter().map(|edge| edge_json(board, edge)).collect::<Vec<_>>() }))
}
