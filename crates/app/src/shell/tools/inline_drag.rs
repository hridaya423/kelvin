// Port of KiCad 10.0.8 pcbnew/router/router_tool.cpp (NeighboringSegmentFilter, and the dynamic ratsnest of InlineDrag: the ratsnest lines of the pads of the moving footprints are blocked and drawn again from the moved pads) and of pcbnew/tools/board_inspection_tool.cpp (UpdateLocalRatsnest, calculateSelectionRatsnest: the same for the footprints that the Move tool carries).

use std::collections::HashSet;

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_engine::settings::layer_ids::LAYER_RATSNEST;
use rune::{Color, El, LineCap, Shape, canvas, color};

use super::select::Candidate;
use super::{Active, editor, screen};
use crate::shell::{BOARD, State, View};

struct Piece {
    start: V2,
    end: V2,
    net: i32,
    width: i32,
    via: bool,
    arc: bool,
}

fn piece(tracks: &[BoardTrack], id: Kiid) -> Option<Piece> {
    match tracks.iter().find(|t| t.uuid() == id)? {
        BoardTrack::Track(t) => Some(Piece { start: t.start, end: t.end, net: t.net, width: t.width, via: false, arc: t.mid.is_some() }),
        BoardTrack::Via(v) => Some(Piece { start: v.pos, end: v.pos, net: v.net, width: 0, via: true, arc: false }),
    }
}

fn within(a: V2, b: V2, margin: i32) -> bool {
    (f64::from(a.x - b.x).hypot(f64::from(a.y - b.y))).round() <= f64::from(margin)
}

pub fn neighboring_segment(s: &State, at: V2, kept: &mut Vec<Candidate>) {
    let Some(engine) = s.engine.as_ref() else { return };
    let tracks = &engine.design().pcb().tracks;
    let found: Vec<(usize, Piece)> = kept.iter().enumerate().filter_map(|(at, c)| piece(tracks, c.id).map(|p| (at, p))).collect();
    let vias = found.iter().filter(|(_, p)| p.via).count();
    let arcs = found.iter().filter(|(_, p)| p.arc).count();
    let traces = found.len() - vias - arcs;
    if arcs > 0 || vias + traces == 0 || vias > 1 || traces > 2 {
        return;
    }
    let (index, reference) = &found[0];
    let margin = reference.width / 2;
    let point = if reference.via || within(at, reference.start, margin) {
        reference.start
    } else if within(at, reference.end, margin) {
        reference.end
    } else {
        at
    };
    if found.iter().skip(1).any(|(_, n)| n.net != reference.net || (n.start != point && n.end != point)) {
        return;
    }
    let only = kept[*index].clone();
    kept.clear();
    kept.push(only);
}

pub fn dragged_pads(s: &State, footprints: &[Kiid]) -> HashSet<Kiid> {
    let Some(engine) = s.engine.as_ref() else { return HashSet::new() };
    let board = engine.design().pcb();
    let pads = board.footprints.iter().filter(|f| footprints.contains(&f.uuid)).flat_map(|f| f.pads.iter().map(|pad| pad.uuid));
    pads.chain(board.tracks.iter().map(|track| track.uuid()).filter(|id| footprints.contains(id))).collect()
}

pub type Lines = Vec<(i32, [V2; 2])>;

pub fn lines(s: &mut State) -> Lines {
    if !s.ui.pcbnew.pcb_display_ratsnest_footprint {
        return Vec::new();
    }
    s.engine.as_mut().map(|engine| engine.route_dynamic_ratsnest().into_iter().map(|line| (line.net_code, [line.a, line.b])).collect()).unwrap_or_default()
}

pub fn move_lines(s: &mut State, ids: &[Kiid], offset: V2) -> Lines {
    let footprints: Vec<Kiid> = match s.engine.as_ref() {
        Some(engine) if s.ui.view == View::Board && s.ui.pcbnew.pcb_display_ratsnest_footprint => {
            let board = engine.design().pcb();
            board.footprints.iter().map(|f| f.uuid).chain(board.tracks.iter().map(|track| track.uuid())).filter(|id| ids.contains(id)).collect()
        }
        _ => Vec::new(),
    };
    let Some(engine) = s.engine.as_mut() else { return Vec::new() };
    if footprints.is_empty() {
        engine.clear_dynamic_ratsnest();
        return Vec::new();
    }
    engine.dynamic_ratsnest(&footprints, offset).into_iter().map(|line| (line.net_code, [line.a, line.b])).collect()
}

pub fn sync_block(s: &mut State) {
    if s.away.is_some() {
        return;
    }
    let blocked = match &s.tools.active {
        Some(Active::Route(r)) if r.dragging() && s.ui.pcbnew.pcb_display_ratsnest_footprint => dragged_pads(s, r.drag_footprints()),
        Some(Active::Move(m)) if !m.dynamic_ratsnest.is_empty() => dragged_pads(s, &m.ids),
        _ => {
            if let Some(engine) = s.engine.as_mut().filter(|_| s.ui.view == View::Board) {
                engine.clear_dynamic_ratsnest();
            }
            HashSet::new()
        }
    };
    if let Some(pcb) = s.pcb.as_mut() {
        pcb.block_ratsnest(&mut s.canvases[BOARD].scene, blocked);
    }
}

pub fn overlay(s: &State, lines: &[(i32, [V2; 2])]) -> Vec<El> {
    let (Some(pcb), true) = (s.pcb.as_ref().filter(|pcb| pcb.element_visible(LAYER_RATSNEST)), !lines.is_empty()) else { return Vec::new() };
    let mut shape = Shape::new();
    for &(net, [a, b]) in lines {
        let [r, g, bl, alpha] = pcb.dynamic_ratsnest_color(net);
        let color = Color { r: color::srgb_decode(r), g: color::srgb_decode(g), b: color::srgb_decode(bl), a: alpha };
        let (a, b) = (screen(s, editor(s).mirror(s, a)), screen(s, editor(s).mirror(s, b)));
        shape = shape.stroke_with(vec![a, b], false, 1.0, LineCap::Round, color);
    }
    vec![canvas(shape).key("dynamic-ratsnest").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))]
}
