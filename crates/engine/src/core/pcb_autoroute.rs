// Port of KiCad 10.0.8 pcbnew/router/router_tool.cpp (ROUTER_TOOL::RouteSelected, the Autoroute variant) as one call.

use std::collections::BTreeSet;

use serde_json::json;

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::board_connected_item::ItemRef;
use crate::pcb::track::BoardTrack;
use crate::router::pns_kicad_iface::net_handle;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::pcb_route::{apply, copper_layer, mode, router_tool};
use super::CommandError;

pub(super) const AUTOROUTE_SELECTED: CommandDef = CommandDef {
    name: "board.autoroute_selected",
    title: "Autoroute selected items",
    description: "Attempts to finish the unrouted connections of the given pads, footprints, tracks and vias, one after \
                  the other, as Attempt Finish Selected (Autoroute) does: each connection starts at the item and the router \
                  tries to complete it to the other end of the ratsnest line. A connection that completes is kept; one that \
                  does not is left unrouted and listed. All kept connections are one undo step. The output gives the number \
                  routed and, for each that failed, the net, the start point and the reason.",
    args: &[
        ArgDef::new("items", ArgKind::Ids, "The pads, footprints, tracks and vias, in selection order.").required(),
        ArgDef::new("layer", ArgKind::Text, "The active copper layer, such as F.Cu.").default("\"F.Cu\""),
        ArgDef::new("mode", ArgKind::Text, "The router mode.").default("\"walkaround\"").values(&["walkaround", "shove", "mark_obstacles"]),
    ],
    kicad_actions: &["pcbnew.InteractiveRouter.Autoroute"],
    run: autoroute_selected,
};

fn selected_items(board: &Board, ids: &[Kiid]) -> Result<Vec<ItemRef>, CommandError> {
    let mut items = Vec::new();
    for &id in ids {
        if let Some((footprint, owner)) = board.footprints.iter().enumerate().find(|(_, footprint)| footprint.uuid == id) {
            items.extend((0..owner.pads.len()).map(|pad| ItemRef::Pad { footprint: footprint as u32, pad: pad as u32 }));
            continue;
        }
        let pad = board.footprints.iter().enumerate().find_map(|(footprint, owner)| {
            owner.pads.iter().position(|pad| pad.uuid == id).map(|pad| ItemRef::Pad { footprint: footprint as u32, pad: pad as u32 })
        });
        let track = board.tracks.iter().position(|track| match track {
            BoardTrack::Track(track) => track.uuid == id,
            BoardTrack::Via(via) => via.uuid == id,
        });
        match (pad, track) {
            (Some(pad), _) => items.push(pad),
            (None, Some(track)) => items.push(ItemRef::Track(track as u32)),
            (None, None) => return Err(CommandError::argument("items", format!("{id} is not a pad, footprint, track or via of the board"))),
        }
    }
    Ok(items)
}

fn autoroute_selected(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let board = commit.design().pcb();
    let layer = copper_layer(board, args.text("layer"))?;
    let items = selected_items(board, args.ids("items"))?;
    let edges = commit.design().connectivity().ok_or_else(|| CommandError::Refused("the design has no board".to_string()))?.unconnected_edges();

    let mut tool = router_tool(commit.design(), commit.project(), None, None)?;
    tool.set_mode(mode(args.text("mode")));
    let mut routed_edges = BTreeSet::new();
    let (mut routed, mut failed) = (0, Vec::new());

    for item in items {
        let anchors: Vec<(usize, V2)> = edges
            .iter()
            .enumerate()
            .filter_map(|(index, edge)| match (edge.source == item, edge.target == item) {
                (true, _) => Some((index, edge.source_pos)),
                (_, true) => Some((index, edge.target_pos)),
                _ => None,
            })
            .collect();
        for (index, at) in anchors {
            if routed_edges.contains(&index) {
                continue;
            }
            tool.set_active_layer(layer);
            let reason = match tool.start(at, net_handle(edges[index].net)) {
                Err(failure) => Some(failure.reason),
                Ok(()) => match tool.attempt_finish() {
                    Ok(true) => None,
                    Ok(false) => Some("no route is in progress".to_string()),
                    Err(failure) => Some(failure.reason),
                },
            };
            match reason {
                None => {
                    routed_edges.insert(index);
                    routed += 1;
                }
                Some(reason) => {
                    tool.cancel();
                    failed.push(json!({ "net": board.nets[edges[index].net as usize], "at": [at.x, at.y], "reason": reason }));
                }
            }
        }
    }

    let changes = tool.take_changes();
    drop(tool);
    apply(commit, changes)?;
    commit.output(json!({ "routed": routed, "failed": failed }));
    Ok(())
}
