// Port of KiCad 10.0.8 pcbnew/pcbexpr_functions.cpp. The results that KiCad defers with SetDeferredEval are computed
// when the function runs; the memo caches of BOARD are left out, as they do not change a result.

use std::rc::Rc;

use crate::geom::box2::Box2I;
use crate::libeval::drc_rule::DrcConstraintType;
use crate::libeval::units::wild_compare_string;
use crate::libeval::value::Value;
use crate::libeval::vm::{FuncCall, VarRef};
use crate::properties::ItemRef;

use super::super::drc::geometry;
use super::super::drc::rule_match::match_dp_suffix;
use super::super::footprint::Footprint;
use super::super::item::{PCB_FOOTPRINT_T, PCB_PAD_T, PCB_VIA_T, PCB_ZONE_T};
use super::super::layer::{Lset, PcbLayerId, B_CRTYD, B_CU, B_SILKS, F_CRTYD, F_CU, F_SILKS, UNDEFINED_LAYER};
use super::super::pad::PadAttrib;
use super::super::track::ViaType;
use super::item::ItemId;
use super::resolver::object_of;
use super::{ExprBoard, PcbContext, PcbExpr};

type Func = fn(&mut PcbContext, Option<&dyn VarRef<PcbExpr>>);

/// `PCBEXPR_BUILTIN_FUNCTIONS::RegisterAllFunctions`: the lower-case name, the function, and whether it depends on
/// geometry.
const FUNCTIONS: &[(&str, Func, bool)] = &[
    ("existsonlayer", exists_on_layer, false),
    ("isplated", is_plated, false),
    ("insidecourtyard", intersects_courtyard, true),
    ("insidefrontcourtyard", intersects_front_courtyard, true),
    ("insidebackcourtyard", intersects_back_courtyard, true),
    ("intersectscourtyard", intersects_courtyard, true),
    ("intersectsfrontcourtyard", intersects_front_courtyard, true),
    ("intersectsbackcourtyard", intersects_back_courtyard, true),
    ("insidearea", intersects_keepout, true),
    ("intersectsarea", intersects_area, true),
    ("intersectskeepout", intersects_keepout, true),
    ("enclosedbyarea", enclosed_by_area, true),
    ("ismicrovia", is_micro_via, false),
    ("isblindvia", is_blind_via, false),
    ("isburiedvia", is_buried_via, false),
    ("isblindburiedvia", is_blind_buried_via, false),
    ("memberof", member_of_group, false),
    ("memberofgroup", member_of_group, false),
    ("memberoffootprint", member_of_footprint, false),
    ("memberofsheet", member_of_sheet, false),
    ("memberofsheetorchildren", member_of_sheet_or_children, false),
    ("fromto", from_to, false),
    ("iscoupleddiffpair", is_coupled_diff_pair, false),
    ("indiffpair", in_diff_pair, false),
    ("getfield", get_field, false),
    ("hasnetclass", has_netclass, false),
    ("hasexactnetclass", has_exact_netclass, false),
    ("hascomponentclass", has_component_class, false),
];

pub fn get(lower_name: &str) -> Option<FuncCall<PcbExpr>> {
    FUNCTIONS.iter().find(|(name, _, _)| *name == lower_name).map(|(_, func, _)| {
        let func = *func;
        Rc::new(move |ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>| func(ctx, vref)) as FuncCall<PcbExpr>
    })
}

pub fn is_geometry_dependent(lower_name: &str) -> bool {
    FUNCTIONS.iter().any(|(name, _, geometry)| *name == lower_name && *geometry)
}

fn push_number(ctx: &mut PcbContext, value: bool) {
    ctx.push(Rc::new(Value::from_f64(if value { 1.0 } else { 0.0 })));
}

/// Pops the argument; reports `message` and pushes 0 when it is missing or empty.
fn string_argument(ctx: &mut PcbContext, message: &str) -> Option<String> {
    let arg = ctx.pop().as_string();
    if arg.is_empty() {
        if ctx.has_error_callback() {
            ctx.report_error(message);
        }
        push_number(ctx, false);
        return None;
    }
    Some(arg)
}

fn board_and_item(ctx: &PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) -> Option<(&'_ ExprBoard<'_>, ItemId)> {
    let item = object_of(ctx, vref)?;
    Some((ctx.env.board?, item))
}

/// `fromTo`: needs `FROM_TO_CACHE`; without one KiCad warns and returns 0.
fn from_to(ctx: &mut PcbContext, _vref: Option<&dyn VarRef<PcbExpr>>) {
    ctx.pop();
    ctx.pop();
    push_number(ctx, false);
}

fn exists_on_layer(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    let item = object_of(ctx, vref);
    let layer_name = ctx.pop().as_string();
    let Some((board, item)) = item.and_then(|item| Some((ctx.env.board?, item))) else {
        push_number(ctx, false);
        return;
    };
    if layer_name.is_empty() {
        if ctx.has_error_callback() {
            ctx.report_error("Missing layer name argument to existsOnLayer().");
        }
        push_number(ctx, false);
        return;
    }
    let choices = board.layer_choices.clone();
    if ctx.has_error_callback() {
        let mut any_match = false;
        let mut result = false;
        let mask = choices.matching(&layer_name);
        if choices.any_match(&layer_name) {
            any_match = true;
            result = mask.seq().into_iter().any(|layer| item.is_on_layer(board.board, layer));
        }
        if !any_match {
            ctx.report_error(&format!("Unrecognized layer '{layer_name}'"));
        }
        push_number(ctx, result);
    } else {
        let mask = choices.matching(&layer_name);
        let result = item.layer_set(board.board).and(mask).any();
        push_number(ctx, result);
    }
}

fn is_plated(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    let result = board_and_item(ctx, vref).is_some_and(|(board, item)| match item.view(board.board) {
        ItemRef::Pad(pad) => pad.attribute == PadAttrib::Pth,
        ItemRef::Via(_) => true,
        _ => false,
    });
    push_number(ctx, result);
}

/// `testFootprintSelector`.
fn test_footprint_selector(board: &ExprBoard, footprint: usize, selector: &str) -> bool {
    let fp = &board.board.footprints[footprint];
    if selector.is_empty() {
        return false;
    }
    if selector.starts_with('$') && selector.ends_with('}') && selector.to_uppercase().starts_with("${CLASS:") {
        let name: String = selector.chars().skip(8).take(selector.chars().count().saturating_sub(9)).collect();
        board.component_class(footprint).contains_class_name(&name)
    } else if wild_compare_string(selector, fp.reference(), true) {
        true
    } else {
        selector.contains(':') && wild_compare_string(selector, &fp.fpid.format(), true)
    }
}

/// `collidesWithCourtyard`.
fn collides_with_courtyard(board: &ExprBoard, item: ItemId, layer: PcbLayerId, footprint: usize, side: PcbLayerId) -> bool {
    let courtyard = geometry::courtyard(board, footprint, side);
    if courtyard.outline_count() == 0 {
        return false;
    }
    if !courtyard.bbox(0).intersects(&geometry::bounding_box(board, item)) {
        return false;
    }
    let shape = match item.view(board.board) {
        ItemRef::Zone(_) => geometry::ItemShape::Poly(geometry::zone_outline(board, item)),
        _ => geometry::effective_shape(board, item, layer),
    };
    shape.collides_with_poly(&courtyard)
}

/// `searchFootprintsNearItem`, with a scan of all footprints in place of the courtyard index.
fn search_footprints_near_item(
    board: &ExprBoard,
    selector: &str,
    ctx: &PcbContext,
    item: ItemId,
    mut test: impl FnMut(usize) -> bool,
) -> bool {
    let pick = |slot: usize| match ctx.env.item(slot) {
        Some(ItemId::Footprint(index)) => Some(index as usize),
        _ => None,
    };
    match selector {
        "A" => return pick(0).is_some_and(&mut test),
        "B" => return pick(1).is_some_and(&mut test),
        _ => {}
    }
    let item_box = geometry::bounding_box(board, item);
    for footprint in 0..board.board.footprints.len() {
        let reach = geometry::courtyard(board, footprint, F_CU).bbox(0).merge(&geometry::courtyard(board, footprint, B_CU).bbox(0));
        if !overlaps_courtyard_index(&reach, &item_box) {
            continue;
        }
        if test_footprint_selector(board, footprint, selector) && test(footprint) {
            return true;
        }
    }
    false
}

/// A footprint whose courtyards are both empty has no entry in `FOOTPRINT_COURTYARD_INDEX`.
fn overlaps_courtyard_index(reach: &Option<Box2I>, item_box: &Box2I) -> bool {
    reach.as_ref().is_some_and(|reach| reach.intersects(item_box))
}

fn courtyard_function(
    ctx: &mut PcbContext,
    vref: Option<&dyn VarRef<PcbExpr>>,
    name: &str,
    sides: fn(&Footprint) -> &'static [PcbLayerId],
) {
    let Some(selector) = string_argument(ctx, &format!("Missing footprint argument (A, B, or reference designator) to {name}.")) else {
        return;
    };
    let Some((board, item)) = board_and_item(ctx, vref) else {
        push_number(ctx, false);
        return;
    };
    let layer = ctx.env.layer;
    let result = search_footprints_near_item(board, &selector, ctx, item, |footprint| {
        sides(&board.board.footprints[footprint]).iter().any(|&side| collides_with_courtyard(board, item, layer, footprint, side))
    });
    push_number(ctx, result);
}

fn intersects_courtyard(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    courtyard_function(ctx, vref, "intersectsCourtyard()", |_| &[F_CU, B_CU]);
}

fn intersects_front_courtyard(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    courtyard_function(ctx, vref, "intersectsFrontCourtyard()", |fp| if fp.layer == B_CU { &[B_CU] } else { &[F_CU] });
}

fn intersects_back_courtyard(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    courtyard_function(ctx, vref, "intersectsBackCourtyard()", |fp| if fp.layer == B_CU { &[F_CU] } else { &[B_CU] });
}

/// `collidesWithArea`.
fn collides_with_area(ctx: &mut PcbContext, board: &ExprBoard, item: ItemId, layer: PcbLayerId, area: ItemId, for_keepout: bool) -> bool {
    let area_outline = geometry::deflated_zone_outline(board, area);
    let area_bbox = geometry::bounding_box(board, area);
    let item_type = item.kicad_type(board.board);
    if ctx.env.hole_proxy == Some(item) {
        if item_type == PCB_PAD_T {
            return geometry::effective_hole_shape(board, item).is_some_and(|hole| area_outline.collides_with_segment(&hole));
        }
        if item_type == PCB_VIA_T {
            let overlap = item.layer_set(board.board).and(area.layer_set(board.board));
            if overlap.any() && (ctx.env.layer == UNDEFINED_LAYER || overlap.contains(ctx.env.layer)) {
                return geometry::effective_hole_shape(board, item).is_some_and(|hole| area_outline.collides_with_segment(&hole));
            }
        }
        return false;
    }
    if let ItemId::Footprint(footprint) = item {
        let footprint = footprint as usize;
        if geometry::has_malformed_courtyard(board, footprint) {
            if ctx.has_error_callback() {
                ctx.report_error("Footprint's courtyard is not a single, closed shape.");
            }
            return false;
        }
        let area_layers = area.layer_set(board.board);
        for (mask, side, message) in [
            (Lset::front_mask(), F_CRTYD, "Footprint has no front courtyard."),
            (Lset::back_mask(), B_CRTYD, "Footprint has no back courtyard."),
        ] {
            if area_layers.and(mask).any() {
                let courtyard = geometry::courtyard(board, footprint, if side == F_CRTYD { F_CU } else { B_CU });
                if courtyard.outline_count() == 0 {
                    if ctx.has_error_callback() {
                        ctx.report_error(message);
                    }
                } else if area_outline.collides_with_outline(courtyard.coutline(0)) {
                    return true;
                }
            }
        }
        return false;
    }
    if item_type == PCB_ZONE_T {
        if for_keepout {
            let ItemRef::Zone(zone) = item.view(board.board) else { unreachable!() };
            if !zone.is_filled {
                return false;
            }
            return geometry::zone_fill_collides(board, item, layer, &area_bbox, &area_outline);
        }
        return area_outline.collides_with_poly(&geometry::zone_outline(board, item));
    }
    if !area.layer_set(board.board).contains(layer) {
        return false;
    }
    area_outline.collides_with_shape(&geometry::effective_shape(board, item, layer))
}

/// `searchAreas`.
fn search_areas(board: &ExprBoard, selector: &str, ctx: &PcbContext, mut test: impl FnMut(Option<ItemId>) -> bool) -> bool {
    let zone_in = |slot: usize| ctx.env.item(slot).filter(|item| item.kicad_type(board.board) == PCB_ZONE_T);
    match selector {
        "A" => return test(zone_in(0)),
        "B" => return test(zone_in(1)),
        _ => {}
    }
    if crate::kiid::Kiid::sniff_test(selector) {
        let target = crate::kiid::Kiid::parse(selector);
        return match geometry::item_by_uuid(board, &target) {
            Some(item) if item.kicad_type(board.board) == PCB_ZONE_T => test(Some(item)),
            _ => false,
        };
    }
    for item in geometry::zones_named(board, selector) {
        if test(Some(item)) {
            return true;
        }
    }
    false
}

fn area_parent_is(area: ItemId, item: ItemId) -> bool {
    match (area, item) {
        (ItemId::FpZone { footprint, .. }, ItemId::Footprint(index)) => footprint == index,
        _ => false,
    }
}

fn do_intersects_area(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>, for_keepout: bool) {
    let name = if for_keepout { "intersectsKeepout()" } else { "intersectsArea()" };
    let Some(selector) = string_argument(ctx, &format!("Missing rule-area argument (A, B, or rule-area name) to {name}.")) else {
        return;
    };
    let Some((board, item)) = board_and_item(ctx, vref) else {
        push_number(ctx, false);
        return;
    };
    let layer = ctx.env.layer;
    let constraint = ctx.env.constraint;
    let item_bbox = geometry::bounding_box(board, item);
    let mut areas = Vec::new();
    search_areas(board, &selector, ctx, |area| {
        areas.push(area);
        false
    });
    let mut result = false;
    for area in areas {
        let Some(area) = area else { continue };
        if area == item || area_parent_is(area, item) {
            continue;
        }
        let mut area_layers = area.layer_set(board.board);
        if constraint == DrcConstraintType::SilkClearance as i32
            && ((area.is_on_layer(board.board, F_SILKS) && is_front_layer(layer))
                || (area.is_on_layer(board.board, B_SILKS) && is_back_layer(layer)))
        {
            area_layers.set(layer);
        }
        let common = area_layers.and(item.layer_set(board.board));
        if !common.any() {
            continue;
        }
        if !geometry::bounding_box(board, area).intersects(&item_bbox) {
            continue;
        }
        let test_layers = if layer != UNDEFINED_LAYER { Lset::of(&[layer]) } else { common };
        let mut any = false;
        for test_layer in test_layers.ui_order() {
            if geometry::with_layer_set(area, area_layers, || collides_with_area(ctx, board, item, test_layer, area, for_keepout)) {
                any = true;
            }
        }
        if any {
            result = true;
            break;
        }
    }
    push_number(ctx, result);
}

fn intersects_keepout(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    do_intersects_area(ctx, vref, true);
}

fn intersects_area(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    do_intersects_area(ctx, vref, false);
}

fn enclosed_by_area(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    let Some(selector) = string_argument(ctx, "Missing rule-area argument (A, B, or rule-area name) to enclosedByArea().") else {
        return;
    };
    let Some((board, item)) = board_and_item(ctx, vref) else {
        push_number(ctx, false);
        return;
    };
    let layer = ctx.env.layer;
    let max_error = board.design.max_error;
    let item_bbox = geometry::bounding_box(board, item);
    let result = search_areas(board, &selector, ctx, |area| {
        let Some(area) = area else { return false };
        if area == item || area_parent_is(area, item) {
            return false;
        }
        if item.kicad_type(board.board) != PCB_FOOTPRINT_T && !area.layer_set(board.board).and(item.layer_set(board.board)).any() {
            return false;
        }
        if !geometry::bounding_box(board, area).intersects(&item_bbox) {
            return false;
        }
        let mut item_shape = match item {
            ItemId::Footprint(footprint) => {
                let mut set = crate::geom::shape_poly_set::ShapePolySet::new();
                for test_layer in area.layer_set(board.board).seq() {
                    geometry::footprint_pads_and_shapes_to_poly_set(board, footprint as usize, test_layer, max_error, &mut set);
                }
                set
            }
            _ if item.kicad_type(board.board) == PCB_ZONE_T => geometry::zone_outline(board, item),
            _ => geometry::transform_shape_to_polygon(board, item, layer, 0, max_error),
        };
        if item_shape.is_empty() {
            return false;
        }
        item_shape.clear_arcs();
        item_shape.boolean_subtract(&geometry::zone_outline(board, area));
        item_shape.is_empty()
    });
    push_number(ctx, result);
}

fn member_of_group(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    let Some(pattern) = string_argument(ctx, "Missing group name argument to memberOfGroup().") else { return };
    let Some((board, item)) = board_and_item(ctx, vref) else {
        push_number(ctx, false);
        return;
    };
    let board = board.board;
    let mut group = item.parent_group(board);
    if group.is_none() {
        if let Some(footprint) = item.parent_footprint() {
            group = ItemId::Footprint(footprint as u32).parent_group(board);
        }
    }
    let mut result = false;
    while let Some(current) = group {
        let name = match current.view(board) {
            ItemRef::PcbGroup(g) => g.name.clone(),
            ItemRef::TuningPattern(g) => g.name.clone(),
            _ => String::new(),
        };
        if wild_compare_string(&pattern, &name, true) {
            result = true;
            break;
        }
        group = current.parent_group(board);
    }
    push_number(ctx, result);
}

fn footprint_of(item: ItemId) -> Option<usize> {
    match item {
        ItemId::Footprint(index) => Some(index as usize),
        other => other.parent_footprint(),
    }
}

fn trim_trailing_slash(text: &str) -> &str {
    text.strip_suffix('/').unwrap_or(text)
}

fn member_of_sheet(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    let Some(reference) = string_argument(ctx, "Missing sheet name argument to memberOfSheet().") else { return };
    let Some((board, item)) = board_and_item(ctx, vref) else {
        push_number(ctx, false);
        return;
    };
    let Some(footprint) = footprint_of(item) else {
        push_number(ctx, false);
        return;
    };
    let sheet_name = trim_trailing_slash(&board.board.footprints[footprint].sheetname);
    let reference = trim_trailing_slash(&reference);
    let result = wild_compare_string(reference, sheet_name, true)
        || ((wild_compare_string("/", reference, true) || reference.is_empty()) && sheet_name.is_empty());
    push_number(ctx, result);
}

fn member_of_sheet_or_children(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    let Some(reference) = string_argument(ctx, "Missing sheet name argument to memberOfSheetOrChildren().") else { return };
    let Some((board, item)) = board_and_item(ctx, vref) else {
        push_number(ctx, false);
        return;
    };
    let Some(footprint) = footprint_of(item) else {
        push_number(ctx, false);
        return;
    };
    let sheet_name = trim_trailing_slash(&board.board.footprints[footprint].sheetname);
    let reference = trim_trailing_slash(&reference);
    let split = |text: &str| -> Vec<String> { if text.is_empty() { Vec::new() } else { text.split('/').map(String::from).collect() } };
    let sheet_path = split(sheet_name);
    let ref_path = split(reference);
    let result = if ref_path.len() > sheet_path.len() {
        false
    } else if (wild_compare_string("/", reference, true) || reference.is_empty()) && sheet_name.is_empty() {
        true
    } else {
        ref_path.iter().zip(&sheet_path).all(|(r, s)| wild_compare_string(r, s, true))
    };
    push_number(ctx, result);
}

fn member_of_footprint(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    let Some(selector) = string_argument(ctx, "Missing footprint argument (reference designator) to memberOfFootprint().") else {
        return;
    };
    let result = board_and_item(ctx, vref)
        .is_some_and(|(board, item)| item.parent_footprint().is_some_and(|fp| test_footprint_selector(board, fp, &selector)));
    push_number(ctx, result);
}

fn via_test(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>, test: fn(&super::super::track::Via) -> bool) {
    let result = board_and_item(ctx, vref).is_some_and(|(board, item)| match item.view(board.board) {
        ItemRef::Via(via) => test(via),
        _ => false,
    });
    push_number(ctx, result);
}

fn is_outer(layer: PcbLayerId) -> bool {
    layer == F_CU || layer == B_CU
}

/// `PCB_VIA::IsBlindVia`.
pub fn via_is_blind(via: &super::super::track::Via) -> bool {
    matches!(via.via_type, ViaType::Blind | ViaType::Buried)
        && (is_outer(via.padstack.drill.start) ^ is_outer(via.padstack.drill.end))
}

/// `PCB_VIA::IsBuriedVia`.
pub fn via_is_buried(via: &super::super::track::Via) -> bool {
    matches!(via.via_type, ViaType::Blind | ViaType::Buried)
        && !is_outer(via.padstack.drill.start)
        && !is_outer(via.padstack.drill.end)
}

fn is_micro_via(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    via_test(ctx, vref, |via| via.via_type == ViaType::Micro);
}

fn is_blind_via(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    via_test(ctx, vref, via_is_blind);
}

fn is_buried_via(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    via_test(ctx, vref, via_is_buried);
}

fn is_blind_buried_via(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    via_test(ctx, vref, |via| via_is_blind(via) || via_is_buried(via));
}

fn is_coupled_diff_pair(ctx: &mut PcbContext, _vref: Option<&dyn VarRef<PcbExpr>>) {
    let result = (|| {
        let board = ctx.env.board?;
        let a = ctx.env.item(0).filter(|a| a.is_connected(board.board))?;
        let b = ctx.env.item(1).filter(|b| b.is_connected(board.board));
        let net = a.net(board.board).filter(|&net| net >= 0)?;
        let (polarity, coupled_net, _) = match_dp_suffix(&board.board.nets[net as usize]);
        if polarity == 0 {
            return Some(false);
        }
        let constraint = ctx.env.constraint;
        if (constraint == DrcConstraintType::DiffPairGap as i32
            || constraint == DrcConstraintType::Length as i32
            || constraint == DrcConstraintType::Skew as i32)
            && board.board.find_net_by_name(&coupled_net).is_some()
        {
            return Some(true);
        }
        Some(b.is_some_and(|b| b.net_name(board.board) == coupled_net))
    })()
    .unwrap_or(false);
    push_number(ctx, result);
}

fn in_diff_pair(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    let item = object_of(ctx, vref);
    let Some(arg) = string_argument(ctx, "Missing diff-pair name argument to inDiffPair().") else { return };
    let result = (|| {
        let board = ctx.env.board?;
        let item = item?;
        let net = item.net(board.board).filter(|&net| net >= 0)?;
        let (polarity, coupled_net, base_name) = match_dp_suffix(&board.board.nets[net as usize]);
        if polarity != 0 && board.board.find_net_by_name(&coupled_net).is_some() {
            if wild_compare_string(&arg, &base_name, true) {
                return Some(true);
            }
            if let Some(stripped) = base_name.strip_suffix('_') {
                let before_last = stripped.rfind('_').map_or("", |at| &base_name[..at]);
                let before_last = if base_name.ends_with('_') { &base_name[..base_name.rfind('_').unwrap_or(0)] } else { before_last };
                if wild_compare_string(&arg, before_last, true) {
                    return Some(true);
                }
            }
        }
        Some(false)
    })()
    .unwrap_or(false);
    push_number(ctx, result);
}

fn get_field(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    let name = ctx.pop().as_string();
    let text = match board_and_item(ctx, vref) {
        Some((board, ItemId::Footprint(index))) => {
            let fp = &board.board.footprints[index as usize];
            fp.field_by_name(&name).map(|f| fp.fields[f].text.base.text.clone()).unwrap_or_default()
        }
        _ => String::new(),
    };
    ctx.push(Rc::new(Value::from_string(&text, false)));
}

fn has_netclass(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    let Some(name) = string_argument(ctx, "Missing netclass name argument to hasNetclass()") else { return };
    let result = board_and_item(ctx, vref).is_some_and(|(board, item)| {
        item.is_connected(board.board) && board.effective_net_class(item).contains_netclass_with_name(&name)
    });
    push_number(ctx, result);
}

fn has_exact_netclass(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    let Some(name) = string_argument(ctx, "Missing netclass name argument to hasExactNetclass()") else { return };
    let result = board_and_item(ctx, vref)
        .is_some_and(|(board, item)| item.is_connected(board.board) && board.effective_net_class(item).name() == name);
    push_number(ctx, result);
}

fn has_component_class(ctx: &mut PcbContext, vref: Option<&dyn VarRef<PcbExpr>>) {
    let Some(name) = string_argument(ctx, "Missing component class name argument to hasComponentClass()") else { return };
    let result = board_and_item(ctx, vref)
        .is_some_and(|(board, item)| footprint_of(item).is_some_and(|fp| board.component_class(fp).contains_class_name(&name)));
    push_number(ctx, result);
}

/// `IsFrontLayer`.
fn is_front_layer(layer: PcbLayerId) -> bool {
    use super::super::layer::{F_ADHES, F_CRTYD, F_FAB, F_MASK, F_PASTE};
    matches!(layer, F_CU | F_MASK | F_SILKS | F_ADHES | F_PASTE | F_CRTYD | F_FAB)
}

/// `IsBackLayer`.
fn is_back_layer(layer: PcbLayerId) -> bool {
    use super::super::layer::{B_ADHES, B_FAB, B_MASK, B_PASTE};
    matches!(layer, B_CU | B_MASK | B_SILKS | B_ADHES | B_PASTE | B_CRTYD | B_FAB)
}
