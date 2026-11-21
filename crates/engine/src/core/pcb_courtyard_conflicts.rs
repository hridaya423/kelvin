// Port of KiCad 10.0.8 pcbnew/drc/drc_interactive_courtyard_clearance.cpp (Init, Run and UpdateConflicts as one query: the conflicts of footprints that move by an offset).

use serde_json::{json, Value};

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::component_class::{combined_component_classes, ComponentClassSettings};
use crate::pcb::connectivity::ConnectivityData;
use crate::pcb::design_settings::BoardDesignSettings;
use crate::pcb::drc::engine::DrcEngine;
use crate::pcb::drc::interactive_courtyard_clearance::interactive_courtyard_conflicts;
use crate::pcb::expr::item::ItemId;
use crate::pcb::expr::ExprBoard;
use crate::pcb::layer::{B_CRTYD, F_CRTYD};
use crate::pcb::net_settings::NetSettings;

use super::args::{ArgDef, ArgKind, Args};
use super::design::DocId;
use super::pcb_item::move_footprint;
use super::queries::QueryDef;
use super::CommandError;
use super::Engine;

pub(super) const COURTYARD_CONFLICTS: QueryDef = QueryDef {
    name: "pcb.courtyard_conflicts",
    title: "Courtyard conflicts of moving footprints",
    description: "Lists the footprints and keepout areas whose courtyards collide with the courtyards, or the pad holes, of \
                  the given footprints after they move by an offset, as the move and drag tools show them while a footprint \
                  moves. Each conflict has the item, its kind (footprint or zone) and the outlines that the view shades: the \
                  courtyard outlines of a footprint and the outline of a zone, in the positions after the move. Nothing on \
                  the board changes.",
    args: &[
        ArgDef::new("items", ArgKind::Ids, "The footprints that move.").required(),
        ArgDef::new("offset", ArgKind::Point, "The movement of the footprints, in nanometres; left out, they stay."),
        ArgDef::new("highlight_moved", ArgKind::Bool, "Also list the moving footprints that are in conflict, as the move tool does and the router drag does not.")
            .default("true"),
    ],
    run: courtyard_conflicts,
};

fn courtyard_conflicts(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let source = engine.design().pcb();
    let offset = args.opt_point("offset").map_or(V2::ZERO, |[x, y]| V2::new(x as i32, y as i32));
    let mut moving = Vec::new();
    for &id in args.ids("items") {
        let Some(index) = source.footprints.iter().position(|footprint| footprint.uuid == id) else {
            return Err(CommandError::argument("items", format!("{id} is not a footprint of the board")));
        };
        moving.push(index);
    }
    let mut board = source.clone();
    for &index in &moving {
        move_footprint(&mut board.footprints[index], offset);
    }
    let file = engine.project.as_ref().map(|project| &project.file);
    let design = BoardDesignSettings::load(file, &board);
    let net_settings = NetSettings::load(file, &board.legacy);
    let connectivity = ConnectivityData::default();
    let mut expr = ExprBoard::new(&board, &design, &net_settings, &connectivity);
    let classes = combined_component_classes(&expr, &ComponentClassSettings::load(file));
    expr.set_component_classes(classes);
    let rules_path = engine.design().file(DocId::Board).with_extension("kicad_dru");
    let (drc, _) = DrcEngine::new(&expr, rules_path.is_file().then_some(rules_path.as_path()));
    let highlight_moved = args.bool("highlight_moved");
    let mut conflicts = Vec::new();
    for item in interactive_courtyard_conflicts(&drc, &expr, &moving) {
        match item {
            ItemId::Footprint(index) if highlight_moved || !moving.contains(&(index as usize)) => {
                let outlines: Vec<Vec<[i32; 2]>> = [F_CRTYD, B_CRTYD]
                    .into_iter()
                    .flat_map(|layer| {
                        let courtyard = expr.courtyard(index as usize, layer);
                        (0..courtyard.outline_count()).map(|outline| points(courtyard.coutline(outline).cpoints())).collect::<Vec<_>>()
                    })
                    .collect();
                conflicts.push(conflict(board.footprints[index as usize].uuid, "footprint", outlines));
            }
            ItemId::Zone(index) => {
                let outline = expr.zone_outline(item);
                let outlines = if outline.outline_count() > 0 { vec![points(outline.coutline(0).cpoints())] } else { Vec::new() };
                conflicts.push(conflict(board.zones[index as usize].uuid, "zone", outlines));
            }
            _ => {}
        }
    }
    Ok(json!({ "conflicts": conflicts }))
}

fn points(chain: &[V2]) -> Vec<[i32; 2]> {
    chain.iter().map(|point| [point.x, point.y]).collect()
}

fn conflict(uuid: Kiid, kind: &str, outlines: Vec<Vec<[i32; 2]>>) -> Value {
    json!({ "item": uuid.to_string(), "kind": kind, "outlines": outlines })
}
