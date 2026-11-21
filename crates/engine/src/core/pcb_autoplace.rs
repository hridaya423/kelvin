// Port of KiCad 10.0.8 pcbnew/autorouter/autoplace_tool.cpp (autoplace, autoplaceSelected, autoplaceOffboard) as a command.

use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::board_bbox::board_edges_bbox;
use crate::pcb::board_outline::board_polygon_outlines;
use crate::pcb::component_class::{ComponentClassSettings, combined_component_classes};
use crate::pcb::connectivity::ConnectivityData;
use crate::pcb::design_settings::BoardDesignSettings;
use crate::pcb::drc::engine::DrcEngine;
use crate::pcb::expr::item::{ItemId, pad_principal_layer};
use crate::pcb::expr::ExprBoard;
use crate::pcb::net_settings::NetSettings;
use crate::router::pns_kicad_iface::needs_connectivity;

use super::ar_autoplacer::{ArAutoplacer, ArResult};
use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_item::{BoardItem, move_footprint};
use super::CommandError;

const OVERRIDE_LOCKS: ArgDef = ArgDef::new("override_locks", ArgKind::Bool, "Move locked footprints too.").default("false");

pub(super) const AUTOPLACE_SELECTED: CommandDef = CommandDef {
    name: "board.autoplace_selected",
    title: "Place selected footprints",
    description: "Places the selected footprints automatically on the free area of the board, as KiCad's Place Selected                   Footprints does: a 1 mm grid of cells inside the board edges, the footprints that stay in place                   filled in as obstacles, then the footprint with the most ratsnest edges first (the largest area                   first among equals) goes to the grid position of least cost, the cost being the ratsnest length                   with a penalty for slopes plus the keep-out cost of the cells under it. Locked footprints are not                   moved unless override_locks. The hooks of the engine (`Engine::set_autoplace_hooks`) give the caller the progress and a cancel flag, and each footprint that moved while the command runs. When the progress reporter is cancelled, the command stops after the footprint in hand, changes nothing and reports `cancelled`. The board edges must be defined on Edge.Cuts. Footprints of equal                   weight keep their order on the board, where KiCad's sort is unstable.",
    args: &[ArgDef::new("ids", ArgKind::Ids, "The footprints to place.").required(), OVERRIDE_LOCKS],
    kicad_actions: &["pcbnew.Autoplacer.autoplaceSelected"],
    run: autoplace_selected,
};

pub(super) const AUTOPLACE_OFFBOARD: CommandDef = CommandDef {
    name: "board.autoplace_offboard",
    title: "Place off-board footprints",
    description: "Places the footprints whose position lies outside the board outline automatically on the board, as                   KiCad's Place Off-Board Footprints does. See board.autoplace_selected for the method.",
    args: &[OVERRIDE_LOCKS],
    kicad_actions: &["pcbnew.Autoplacer.autoplaceOffboard"],
    run: autoplace_offboard,
};

fn pad_clearances(commit: &Commit, board: &Board) -> Vec<Vec<i32>> {
    let rules_path = commit.design().file(DocId::Board).with_extension("kicad_dru");
    let mut board = board.clone();
    let file = commit.project().map(|project| &project.file);
    let design = BoardDesignSettings::load(file, &board);
    let net_settings = NetSettings::load(file, &board.legacy);
    let connectivity = if needs_connectivity(&board) { ConnectivityData::build(&mut board) } else { ConnectivityData::default() };
    let mut expr = ExprBoard::new(&board, &design, &net_settings, &connectivity);
    let classes = combined_component_classes(&expr, &ComponentClassSettings::load(file));
    expr.set_component_classes(classes);
    let (engine, _) = DrcEngine::new(&expr, rules_path.is_file().then_some(rules_path.as_path()));
    board
        .footprints
        .iter()
        .enumerate()
        .map(|(footprint, item)| {
            item.pads
                .iter()
                .enumerate()
                .map(|(pad, shape)| engine.cached_own_clearance(&expr, ItemId::Pad { footprint: footprint as u32, pad: pad as u32 }, pad_principal_layer(shape)))
                .collect()
        })
        .collect()
}

fn autoplace_selected(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let board = commit.design().pcb();
    let mut chosen: Vec<Kiid> = Vec::new();
    for &id in args.ids("ids") {
        if board.footprints.iter().any(|footprint| footprint.uuid == id) && !chosen.contains(&id) {
            chosen.push(id);
        }
    }
    autoplace(commit, chosen, args.bool("override_locks"))
}

fn autoplace_offboard(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let board = commit.design().pcb();
    let (_, shape) = board_polygon_outlines(board, true);
    let chosen = board.footprints.iter().filter(|footprint| !shape.contains(footprint.pos, -1, 0, false)).map(|footprint| footprint.uuid).collect();
    autoplace(commit, chosen, args.bool("override_locks"))
}

fn autoplace(commit: &mut Commit, mut chosen: Vec<Kiid>, override_locks: bool) -> Result<(), CommandError> {
    let board = commit.design().pcb();
    let bbox = board_edges_bbox(board);
    if bbox.width() == 0 || bbox.height() == 0 {
        return Err(CommandError::Refused("Board edges must be defined on the Edge.Cuts layer.".to_string()));
    }
    if !override_locks {
        chosen.retain(|id| board.footprints.iter().any(|footprint| footprint.uuid == *id && !footprint.locked));
    }
    let clearances = pad_clearances(commit, board);
    let mut placer = ArAutoplacer::new(board, clearances);
    placer.set_hooks(commit.autoplace_hooks().clone());
    let (result, placements) = placer.autoplace_footprints(&chosen);
    match result {
        ArResult::Failure => return Err(CommandError::Refused("The autoplacer could not build its placement matrix.".to_string())),
        ArResult::Cancelled => {
            commit.output(serde_json::json!({ "placed": [], "cancelled": true }));
            return Ok(());
        }
        ArResult::Completed => {}
    }
    for placement in &placements {
        commit.modify(DocId::Board, placement.footprint, |item| {
            if let Item::Board(BoardItem::Footprint(footprint)) = item {
                let delta = placement.position - footprint.pos;
                move_footprint(footprint, delta);
            }
        })?;
    }
    commit.output(serde_json::json!({ "placed": placements.iter().map(|placement| placement.footprint.to_string()).collect::<Vec<_>>() }));
    Ok(())
}
