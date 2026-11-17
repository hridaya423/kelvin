// Port of KiCad 10.0.8 DIALOG_FOOTPRINT_CHECKER::runChecks (pcbnew/dialogs/dialog_footprint_checker.cpp) with
// FOOTPRINT::CheckShortingPads, CheckNetTies, CheckClippedSilk and GetNetTiePads (pcbnew/footprint.cpp),
// PAD::SameLogicalPadAs (pcbnew/pad.h) and PADSTACK::RelevantShapeLayers (pcbnew/padstack.cpp). The attribute, pad
// and net-tie group checks are the DRC port's (pcbnew/drc/drc_test_provider_footprint_checks.cpp).

use crate::geom::V2;
use crate::geom::shape::ErrorLoc;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::kiid::Kiid;
use crate::libeval::units::EdaUnits;

use super::super::drc::cache::DrcCaches;
use super::super::drc::code::DrcCode;
use super::super::drc::footprint_checks::{check_footprint_attributes, check_net_tie_pad_groups, check_pad};
use super::super::drc::geometry::Courtyard;
use super::super::drc::item_props::map_pad_numbers_to_net_tie_groups;
use super::super::drc::job::DrcBoard;
use super::super::drc::provider::{DrcRun, RunOptions};
use super::super::expr::ExprBoard;
use super::super::expr::item::ItemId;
use super::super::footprint::Footprint;
use super::super::item::Drawing;
use super::super::item_hit::{drawing_hit_point, zone_hit_point};
use super::super::layer::{B_CRTYD, B_CU, B_MASK, B_SILKS, F_CRTYD, F_CU, F_MASK, F_SILKS, IN1_CU, Lset, PcbLayerId};
use super::super::padstack::PadstackMode;
use super::{EditorDesignSettings, holder_board};

/// One marker of the footprint checker: the DRC code, the detail text, the items, and the marker position.
#[derive(Debug, Clone, PartialEq)]
pub struct Marker {
    pub code: DrcCode,
    pub detail: String,
    pub items: Vec<Kiid>,
    pub position: V2,
}

fn uuid(footprint: &Footprint, item: ItemId) -> Kiid {
    match item {
        ItemId::Pad { pad, .. } => footprint.pads[pad as usize].uuid,
        ItemId::FpDrawing { drawing, .. } => footprint.drawings[drawing as usize].uuid(),
        ItemId::FpZone { zone, .. } => footprint.zones[zone as usize].uuid,
        ItemId::Field { field, .. } => footprint.fields[field as usize].text.uuid,
        _ => footprint.uuid,
    }
}

/// `DIALOG_FOOTPRINT_CHECKER::runChecks` on the footprint editor's board. `original` is the footprint as loaded.
pub fn run_checks(footprint: &Footprint, original: Option<&Footprint>, settings: &EditorDesignSettings) -> Vec<Marker> {
    let drc = DrcBoard::from_board(holder_board(footprint, original, settings));
    let board = drc.expr_board();
    let engine = drc.engine(&board);
    let caches = DrcCaches::generate(&engine, &board);
    let options = RunOptions { units: EdaUnits::Mm, report_all_track_errors: false, test_footprints: false };
    let run = DrcRun { engine: &engine, board: &board, caches, state: &drc.state, options, violations: Vec::new() };
    let fp = &drc.board.footprints[0];
    let mut markers = Vec::new();
    let mut mark = |code: DrcCode, detail: String, items: &[ItemId], position: V2| {
        markers.push(Marker { code, detail, items: items.iter().map(|&item| uuid(fp, item)).collect(), position });
    };
    let courtyard = Courtyard::build(fp, drc.board.design.max_error);
    for (malformed, layer) in [(courtyard.malformed_front, F_CRTYD), (courtyard.malformed_back, B_CRTYD)] {
        if malformed {
            let shape = fp.drawings.iter().position(|drawing| matches!(drawing, Drawing::Shape(shape) if shape.layer == layer));
            let items: Vec<ItemId> = shape.map(|drawing| ItemId::FpDrawing { footprint: 0, drawing: drawing as u32 }).into_iter().collect();
            mark(DrcCode::MalformedCourtyard, String::new(), &items, V2::default());
        }
    }
    if !fp.allow_missing_courtyard && courtyard.front.outline_count() == 0 && courtyard.back.outline_count() == 0 {
        mark(DrcCode::MissingCourtyard, String::new(), &[ItemId::Footprint(0)], V2::default());
    }
    if let Some(detail) = check_footprint_attributes(fp) {
        mark(DrcCode::FootprintTypeMismatch, detail, &[ItemId::Footprint(0)], V2::default());
    }
    for index in 0..fp.pads.len() as u32 {
        for (code, detail) in check_pad(&run, 0, index) {
            mark(code, detail, &[ItemId::Pad { footprint: 0, pad: index }], fp.pads[index as usize].pos);
        }
    }
    for (a, b, code, position) in shorting_pads(&board, fp) {
        mark(code, String::new(), &[a, b], position);
    }
    if fp.is_net_tie() {
        for detail in check_net_tie_pad_groups(fp) {
            mark(DrcCode::Footprint, detail, &[ItemId::Footprint(0)], V2::default());
        }
        for (items, position) in net_ties(&board, fp) {
            mark(DrcCode::ShortingItems, String::new(), &items, position);
        }
    }
    for (a, b, position) in clipped_silk(&board, fp) {
        mark(DrcCode::SilkMaskClearance, String::new(), &[a, b], position);
    }
    markers
}

/// `FOOTPRINT::GetNetTiePads`: the pads of the pad's net-tie group, the pad among them.
fn net_tie_pads(fp: &Footprint, pad: usize) -> Vec<usize> {
    let map = map_pad_numbers_to_net_tie_groups(fp);
    let group = map.get(&fp.pads[pad].number).copied().unwrap_or(-1);
    if group < 0 {
        return Vec::new();
    }
    (0..fp.pads.len()).filter(|&other| map.get(&fp.pads[other].number).copied().unwrap_or(-1) == group).collect()
}

/// `PADSTACK::RelevantShapeLayers`.
fn relevant_shape_layers(board: &ExprBoard, a: ItemId, b: ItemId) -> Vec<PcbLayerId> {
    let pad = |item: ItemId| match item {
        ItemId::Pad { pad, .. } => &board.board.footprints[0].pads[pad as usize],
        _ => unreachable!("only pads have padstacks here"),
    };
    let (a, b) = (pad(a), pad(b));
    if a.padstack.mode == PadstackMode::Normal && b.padstack.mode == PadstackMode::Normal {
        return vec![F_CU];
    }
    let mut layers = Lset::EMPTY;
    for layer in a.padstack.unique_layers().into_iter().chain(b.padstack.unique_layers()) {
        layers.set(layer);
    }
    layers.seq()
}

/// `FOOTPRINT::CheckShortingPads`. Each pair is checked once, the earlier pad first, as the pointer-ordered cache of
/// pairs gives when the pads were allocated in their order.
fn shorting_pads(board: &ExprBoard, fp: &Footprint) -> Vec<(ItemId, ItemId, DrcCode, V2)> {
    let mut out = Vec::new();
    let item = |pad: usize| ItemId::Pad { footprint: 0, pad: pad as u32 };
    for (i, pad) in fp.pads.iter().enumerate() {
        let ties = net_tie_pads(fp, i);
        for (j, other) in fp.pads.iter().enumerate().skip(i + 1) {
            let (a, b) = (item(i), item(j));
            if let (Some(hole_a), Some(hole_b)) = (board.effective_hole_shape(a), board.effective_hole_shape(b))
                && has_hole(pad)
                && has_hole(other)
            {
                if pad.pos == other.pos {
                    out.push((a, b, DrcCode::DrilledHolesColocated, pad.pos));
                } else if hole_a.collide_seg(hole_b.get_seg(), 0, None, None) {
                    out.push((a, b, DrcCode::DrilledHolesTooClose, pad.pos));
                }
            }
            let same_logical_pad = !pad.number.is_empty() && pad.number == other.number;
            if same_logical_pad || ties.contains(&j) {
                continue;
            }
            if !pad.padstack.layer_set.and(other.padstack.layer_set).and(Lset::all_cu()).any() {
                continue;
            }
            if board.bounding_box(a).intersects(&board.bounding_box(b)) {
                for layer in relevant_shape_layers(board, a, b) {
                    let (shape_a, shape_b) = (board.effective_shape(a, layer), board.effective_shape(b, layer));
                    let mut position = V2::default();
                    if shape_a.as_ref().collide(&shape_b.as_ref(), 0, None, Some(&mut position)) {
                        out.push((a, b, DrcCode::ShortingItems, position));
                    }
                }
            }
        }
    }
    out
}

/// `PAD::HasDrilledHole`.
fn has_hole(pad: &super::super::pad::Pad) -> bool {
    let drill = pad.padstack.drill.size;
    drill.x > 0 && drill.y > 0
}

/// `FOOTPRINT::CheckNetTies` for copper graphic shapes and zones. Copper texts and fields have no polygon port in the
/// DRC geometry, so they take no part.
fn net_ties(board: &ExprBoard, fp: &Footprint) -> Vec<(Vec<ItemId>, V2)> {
    let groups = map_pad_numbers_to_net_tie_groups(fp);
    let mut copper: Vec<ItemId> = Vec::new();
    for (index, drawing) in fp.drawings.iter().enumerate() {
        if matches!(drawing, Drawing::Shape(_)) && drawing.layer_set().and(Lset::all_cu()).any() {
            copper.push(ItemId::FpDrawing { footprint: 0, drawing: index as u32 });
        }
    }
    for (index, zone) in fp.zones.iter().enumerate() {
        if !zone.is_rule_area && zone.layers.and(Lset::all_cu()).any() {
            copper.push(ItemId::FpZone { footprint: 0, zone: index as u32 });
        }
    }
    let max_error = board.design.max_error;
    let mut out = Vec::new();
    for layer in [F_CU, IN1_CU, B_CU] {
        let mut outlines = ShapePolySet::new();
        for &item in &copper {
            if item.is_on_layer(board.board, layer) {
                board.transform_shape_to_polygon(item, &mut outlines, layer, 0, max_error, ErrorLoc::Outside);
            }
        }
        outlines.simplify();
        let mut by_outline: std::collections::BTreeMap<usize, Vec<usize>> = std::collections::BTreeMap::new();
        for pad in 0..fp.pads.len() {
            let shape = board.effective_shape(ItemId::Pad { footprint: 0, pad: pad as u32 }, layer);
            for outline in 0..outlines.outline_count() {
                let chain = crate::geom::shape::Shape::LineChain(outlines.coutline(outline as i32).clone());
                if shape.as_ref().collide(&chain.as_ref(), 0, None, None) {
                    by_outline.entry(outline).or_default().push(pad);
                }
            }
        }
        for (outline, pads) in by_outline {
            let Some((&first, rest)) = pads.split_first() else { continue };
            let group = |pad: usize| groups.get(&fp.pads[pad].number).copied().unwrap_or(-1);
            for &this in rest {
                if group(this) < 0 || group(this) != group(first) {
                    let middle = (fp.pads[first].pos + fp.pads[this].pos) / 2;
                    let position = outlines.coutline(outline as i32).nearest_point(middle, false);
                    let (a, b) = (ItemId::Pad { footprint: 0, pad: first as u32 }, ItemId::Pad { footprint: 0, pad: this as u32 });
                    let hit = |item: ItemId| match item {
                        ItemId::FpDrawing { drawing, .. } => {
                            drawing_hit_point(board.board, Some(fp), &fp.drawings[drawing as usize], position, 1).unwrap_or(false)
                        }
                        ItemId::FpZone { zone, .. } => zone_hit_point(&fp.zones[zone as usize], position, 1),
                        _ => false,
                    };
                    let shorting = copper.iter().copied().find(|&item| hit(item));
                    out.push((shorting.map_or(vec![a, b], |item| vec![item, a, b]), position));
                }
            }
        }
    }
    out
}

/// `FOOTPRINT::CheckClippedSilk`. Texts give no effective shape in the DRC geometry, so only graphic shapes and pads
/// collide.
fn clipped_silk(board: &ExprBoard, fp: &Footprint) -> Vec<(ItemId, ItemId, V2)> {
    let mut out = Vec::new();
    let drawings: Vec<ItemId> = (0..fp.drawings.len()).map(|drawing| ItemId::FpDrawing { footprint: 0, drawing: drawing as u32 }).collect();
    let pads: Vec<ItemId> = (0..fp.pads.len()).map(|pad| ItemId::Pad { footprint: 0, pad: pad as u32 }).collect();
    for &item in &drawings {
        let others = drawings.iter().copied().filter(|&other| other != item).chain(pads.iter().copied());
        for other in others {
            for (silk, mask) in [(F_SILKS, F_MASK), (B_SILKS, B_MASK)] {
                if !item.is_on_layer(board.board, silk) || !other.is_on_layer(board.board, mask) {
                    continue;
                }
                let (a, b) = (board.effective_shape(item, silk), board.effective_shape(other, mask));
                let (mut actual, mut position) = (0, V2::default());
                if a.as_ref().collide(&b.as_ref(), 0, Some(&mut actual), Some(&mut position)) {
                    out.push((item, other, position));
                }
            }
        }
    }
    out
}
