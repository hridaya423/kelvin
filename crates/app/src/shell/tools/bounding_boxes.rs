// Port of KiCad 10.0.8 pcbnew/pcb_painter.cpp (PCB_PAINTER::Draw: the bounding box of each painted item, behind the advanced setting DrawBoundingBoxes) and eeschema/sch_painter.cpp (SCH_PAINTER::drawItemBoundingBox).

use std::collections::BTreeSet;

use kelvin_engine::geom::V2;
use rune::{Color, El, LineCap, Shape, canvas};

use super::super::{SHEET, State, View};
use super::{board, screen, world};

const SELECTED: Color = Color { r: 1.0, g: 0.2, b: 0.2, a: 1.0 };
const FOOTPRINT: Color = Color { r: 1.0, g: 0.0, b: 1.0, a: 1.0 };
const SCHEMATIC_ITEM: Color = Color { r: 0.2, g: 0.2, b: 0.2, a: 1.0 };
const ITEM: Color = Color { r: 0.4, g: 0.4, b: 0.4, a: 1.0 };

pub fn toggle(s: &mut State) {
    if s.ui.advanced.draw_bounding_boxes {
        s.ui.bounding_boxes = !s.ui.bounding_boxes;
    }
}

pub fn boxes(s: &State) -> Vec<((V2, V2), Color)> {
    if s.ui.view == View::Schematic {
        return sheet_boxes(s);
    }
    board_boxes(s)
}

fn sheet_boxes(s: &State) -> Vec<((V2, V2), Color)> {
    let Some(sheets) = s.sheets.as_ref().filter(|_| s.ui.bounding_boxes) else { return Vec::new() };
    let scene = &s.canvases[SHEET].scene;
    (0..sheets.items.len()).filter_map(|k| Some((sheets.bounds_of(scene, k)?, if s.selected.contains(&sheets.items[k].uuid) { SELECTED } else { SCHEMATIC_ITEM }))).collect()
}

fn board_boxes(s: &State) -> Vec<((V2, V2), Color)> {
    let Some(host) = board::host(s).filter(|_| s.ui.bounding_boxes) else { return Vec::new() };
    let scene = &s.canvases[host.canvas].scene;
    let viewport = s.canvases[host.canvas].viewport();
    let (lo, hi) = (world(s, [0.0, 0.0]), world(s, [viewport[0] as f32, viewport[1] as f32]));
    let (lo, hi) = (V2::new(lo.x.min(hi.x), lo.y.min(hi.y)), V2::new(lo.x.max(hi.x), lo.y.max(hi.y)));
    let painted: Vec<_> = scene.query(lo, hi).into_iter().filter_map(|h| host.pcb.item_of(h)).collect::<BTreeSet<_>>().into_iter().collect();
    let footprints: BTreeSet<usize> = painted.iter().filter_map(|&p| board::engine_item(p)).filter_map(|item| item.parent_footprint()).collect();
    let mut out: Vec<((V2, V2), Color)> = painted
        .iter()
        .filter_map(|&p| {
            let item = board::engine_item(p)?;
            let rect = super::super::sheets::box_of(scene, host.pcb.handles(p))?;
            Some((rect, if s.selected.contains(&host.top(item).uuid(host.board)) { SELECTED } else { ITEM }))
        })
        .collect();
    for f in footprints {
        let fp = &host.board.footprints[f];
        let parts = (0..fp.pads.len()).map(|p| kelvin_render::pcb::ItemId::FpPad(f, p)).chain((0..fp.drawings.len()).map(|d| kelvin_render::pcb::ItemId::FpDrawing(f, d)));
        if let Some(rect) = parts.filter_map(|part| super::super::sheets::box_of(scene, host.pcb.handles(part))).reduce(super::super::sheets::join) {
            out.push((rect, if s.selected.contains(&fp.uuid) { SELECTED } else { FOOTPRINT }));
        }
    }
    out
}

pub fn overlay(s: &State) -> Vec<El> {
    let boxes = boxes(s);
    if boxes.is_empty() {
        return Vec::new();
    }
    let shape = boxes.into_iter().fold(Shape::new(), |shape, ((lo, hi), color)| {
        let corners: Vec<[f32; 2]> = [lo, V2::new(hi.x, lo.y), hi, V2::new(lo.x, hi.y)].into_iter().map(|p| screen(s, p)).collect();
        shape.stroke_with(corners, true, 1.0, LineCap::Butt, color)
    });
    vec![canvas(shape).key("bounding-boxes").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))]
}
