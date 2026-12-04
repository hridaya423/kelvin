use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{Value, json};

use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::item_bbox::footprint_bbox;
use crate::pcb::track::BoardTrack;
use crate::sch::common::KiidPath;
use crate::sch::screen::SchItem;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{Design, DocId};
use super::queries::QueryDef;
use super::sch_clipboard::{Anchor, PasteMode, copy_text, current_sheet, paste};
use super::{CommandError, Engine, design_block, pcb_clipboard, pcb_item, sch_create, sync};

const ROUTING_MARGIN: i32 = 500_000;
const BESIDE_BOARD: i32 = 10_000_000;

pub(super) const CIRCUIT_COPY: QueryDef = QueryDef {
    name: "circuit.copy",
    title: "Copy a circuit with its layout",
    description: "Copies schematic items of one sheet together with the board layout of their symbols, for circuit.paste \
                  in another project. The board part holds the footprints of the copied symbols and the tracks and vias \
                  whose net reaches a pad of those footprints and that lie within 0.5 mm of their boxes. The answer \
                  holds `schematic` and `board` (clipboard texts), the copied references, and the counts.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "Schematic items of one sheet: the symbols, wires and labels of the circuit.").required(),
        ArgDef::new("page", ArgKind::Text, "The page number of the sheet, when several sheets show the document."),
    ],
    run: circuit_copy,
};

pub(super) const CIRCUIT_PASTE: CommandDef = CommandDef {
    name: "circuit.paste",
    title: "Paste a circuit with its layout",
    description: "Pastes what circuit.copy returned into this project as one step: the schematic items onto a sheet with \
                  new unique references, the footprints at the same places relative to each other and linked to the new \
                  symbols, then Update PCB from Schematic with its default options so that the footprints take the \
                  references, fields and nets of the new symbols, then the tracks and vias on the nets that their pads \
                  now have. A footprint keeps its own geometry and library id. The output names the new references, \
                  the counts, and the update report.",
    args: &[
        ArgDef::new("document", ArgKind::Text, "The schematic document, as summary names it.").required(),
        ArgDef::new("page", ArgKind::Text, "The page number of the sheet, when several sheets show the document."),
        ArgDef::new("schematic", ArgKind::Text, "The schematic text of circuit.copy.").required(),
        ArgDef::new("board", ArgKind::Text, "The board text of circuit.copy; empty when the circuit has no layout.").default("\"\""),
        ArgDef::new("at", ArgKind::Point, "Where the top-left item of the schematic part lands, in nanometres."),
        ArgDef::new("board_at", ArgKind::Point, "Where the top-left corner of the layout lands, in nanometres; left out, beside the board."),
    ],
    kicad_actions: &[],
    run: circuit_paste,
};

fn footprint_box(board: &Board, index: usize) -> Option<Box2I> {
    footprint_bbox(board, &board.footprints[index], false)
}

fn track_points(track: &BoardTrack) -> Vec<V2> {
    match track {
        BoardTrack::Track(track) => [Some(track.start), track.mid, Some(track.end)].into_iter().flatten().collect(),
        BoardTrack::Via(via) => vec![via.pos],
    }
}

fn track_net(track: &BoardTrack) -> i32 {
    match track {
        BoardTrack::Track(track) => track.net,
        BoardTrack::Via(via) => via.net,
    }
}

fn symbol_ids(design: &Design, ids: &[Kiid]) -> HashSet<Kiid> {
    let schematic = design.schematic();
    schematic
        .screens
        .iter()
        .flat_map(|screen| &screen.screen.items)
        .filter_map(|item| match item {
            SchItem::Symbol(symbol) if ids.contains(&symbol.uuid) => Some(symbol.uuid),
            _ => None,
        })
        .collect()
}

fn circuit_copy(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let design = engine.design();
    if design.schematic.is_none() {
        return Err(CommandError::Refused("the project has no schematic".to_string()));
    }
    let ids = args.ids("ids");
    let (_, _, schematic) = copy_text(design, ids, args.opt_text("page"))?;
    let symbols = symbol_ids(design, ids);
    let Some((_, board)) = design.board.as_ref() else {
        return Ok(json!({ "schematic": schematic, "board": "", "references": [], "footprints": 0, "tracks": 0 }));
    };
    let linked: Vec<usize> = (0..board.footprints.len())
        .filter(|&index| KiidPath::parse(&board.footprints[index].path).0.last().is_some_and(|uuid| symbols.contains(uuid)))
        .collect();
    let nets: HashSet<i32> = linked.iter().flat_map(|&index| board.footprints[index].pads.iter().map(|pad| pad.net)).filter(|&net| net > 0).collect();
    let boxes: Vec<Box2I> = linked.iter().filter_map(|&index| footprint_box(board, index)).map(|bbox| bbox.inflated_by(ROUTING_MARGIN)).collect();
    let routed: Vec<Kiid> = board
        .tracks
        .iter()
        .filter(|track| nets.contains(&track_net(track)) && track_points(track).iter().all(|point| boxes.iter().any(|bbox| bbox.contains(*point))))
        .map(BoardTrack::uuid)
        .collect();
    let mut board_ids: Vec<Kiid> = linked.iter().map(|&index| board.footprints[index].uuid).collect();
    board_ids.extend(&routed);
    let board_text = if board_ids.is_empty() { String::new() } else { pcb_clipboard::copy(design, &board_ids, None)? };
    let references: Vec<&str> = linked.iter().map(|&index| board.footprints[index].reference()).collect();
    Ok(json!({ "schematic": schematic, "board": board_text, "references": references, "footprints": linked.len(), "tracks": routed.len() }))
}

fn layout_corner(clip: &Board) -> V2 {
    let mut corner: Option<Box2I> = None;
    for index in 0..clip.footprints.len() {
        if let Some(bbox) = footprint_box(clip, index) {
            corner.get_or_insert(bbox).merge(&bbox);
        }
    }
    corner.map_or(V2::ZERO, |bbox| bbox.position())
}

fn beside_board(design: &Design) -> V2 {
    let board = design.pcb();
    let mut right: Option<Box2I> = None;
    for index in 0..board.footprints.len() {
        if let Some(bbox) = footprint_box(board, index) {
            right.get_or_insert(bbox).merge(&bbox);
        }
    }
    right.map_or(V2::ZERO, |bbox| V2::new(bbox.right() + BESIDE_BOARD, bbox.top()))
}

fn new_paths(commit: &Commit, renamed: &BTreeMap<Kiid, Kiid>) -> Result<HashMap<Kiid, (String, String)>, CommandError> {
    let netlist = sync::schematic_netlist(commit.design(), commit.project())?;
    let mut paths = HashMap::new();
    for (&old, &new) in renamed {
        if let Some(component) = netlist.components.iter().find(|component| component.kiids.contains(&new)) {
            let mut path = component.path.clone();
            path.0.push(new);
            paths.insert(old, (path.as_string(), component.reference.clone()));
        }
    }
    Ok(paths)
}

fn circuit_paste(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    if commit.design().board.is_none() {
        return Err(CommandError::Refused("the project has no board".to_string()));
    }
    let doc = sch_create::screen_document(commit.design(), args.text("document"))?;
    let current = current_sheet(commit.design(), doc, args.opt_text("page"))?;
    let at = args.opt_point("at").map(|at| sch_create::point_iu("at", at)).transpose()?;
    let renamed = paste(commit, doc, &current, args.text("schematic"), Some(PasteMode::Unique), true, at.map(|at| (at, Anchor::TopLeft)))?;
    let paths = new_paths(commit, &renamed)?;
    let mut clip = match args.text("board") {
        "" => Board::default(),
        text => pcb_clipboard::parse(text).ok_or_else(|| CommandError::argument("board", "is not a board clipboard text".to_string()))?,
    };
    let target = match args.opt_point("board_at") {
        Some([x, y]) => commit.design().offset(DocId::Board, x, y)?,
        None => beside_board(commit.design()),
    };
    let delta = target - layout_corner(&clip);
    let clip_nets = clip.nets.clone();
    let mut pad_nets: HashMap<String, (String, String)> = HashMap::new();
    let mut linked_paths = Vec::new();
    let mut footprints = std::mem::take(&mut clip.footprints);
    footprints.retain(|footprint| KiidPath::parse(&footprint.path).0.last().and_then(|old| paths.get(old)).is_some());
    for footprint in &mut footprints {
        let footprint = &mut **footprint;
        let old = *KiidPath::parse(&footprint.path).0.last().expect("kept footprints have a path");
        let (path, _) = &paths[&old];
        for pad in &mut footprint.pads {
            if let Some(name) = clip_nets.get(usize::try_from(pad.net).unwrap_or(0)).filter(|_| pad.net > 0) {
                pad_nets.entry(name.clone()).or_insert_with(|| (path.clone(), pad.number.clone()));
            }
            pad.net = 0;
        }
        footprint.path.clone_from(path);
        linked_paths.push(path.clone());
    }
    let parts = Board { footprints, tracks: Default::default(), drawings: Default::default(), zones: Default::default(), groups: Vec::new(), generators: Vec::new(), points: Vec::new(), ..clip.clone() };
    for mut item in design_block::appended_items(commit, &parts)? {
        pcb_item::move_item(&mut item, delta);
        commit.add(DocId::Board, super::design::Item::Board(item))?;
    }
    let update = Args::parse(sync::UPDATE_FROM_SCHEMATIC.args, &json!({}))?;
    (sync::UPDATE_FROM_SCHEMATIC.run)(commit, &update)?;
    let report = commit.take_output();
    let board = commit.design().pcb();
    let renamed_nets: Vec<String> = clip_nets
        .iter()
        .map(|name| {
            pad_nets
                .get(name)
                .and_then(|(path, number)| board.footprints.iter().find(|footprint| footprint.path == *path)?.pads.iter().find(|pad| pad.number == *number))
                .and_then(|pad| board.nets.get(usize::try_from(pad.net).ok()?).filter(|_| pad.net > 0).cloned())
                .unwrap_or_default()
        })
        .collect();
    let routing = Board { nets: renamed_nets, footprints: Vec::new(), drawings: Default::default(), zones: Default::default(), groups: Vec::new(), generators: Vec::new(), points: Vec::new(), ..clip };
    let mut tracks = 0;
    for mut item in design_block::appended_items(commit, &routing)? {
        pcb_item::move_item(&mut item, delta);
        commit.add(DocId::Board, super::design::Item::Board(item))?;
        tracks += 1;
    }
    let references: Vec<String> = linked_paths.iter().filter_map(|path| paths.values().find(|(found, _)| found == path).map(|(_, reference)| reference.clone())).collect();
    commit.output(json!({ "symbols": paths.len(), "footprints": references.len(), "tracks": tracks, "references": references, "update": report }));
    Ok(())
}
