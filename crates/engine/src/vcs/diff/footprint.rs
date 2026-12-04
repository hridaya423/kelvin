use std::collections::HashMap;

use crate::core::pcb_item::move_footprint;
use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::footprint::{Footprint, FP_BOARD_ONLY, FP_DNP, FP_EXCLUDE_FROM_BOM, FP_EXCLUDE_FROM_POS_FILES, FP_SMD, FP_THROUGH_HOLE};
use crate::pcb::footprint_flip::flip_footprint;
use crate::pcb::footprint_rotate::set_footprint_orientation;
use crate::pcb::item::Drawing;
use crate::pcb::item_bbox::{drawing_bbox, footprint_bbox, pad_bbox, text_bbox};
use crate::pcb::layer::{B_CU, F_CU};
use crate::pcb::out::{Out, CTL_FOR_BOARD};
use crate::pcb::pad::Pad;
use crate::pcb::text::{FieldId, Text};

use super::board::{drop_render_cache, layer_name, layer_names, length, locked, Boards};
use super::{degrees, joined, Change, ItemKind, Motion, Property, Status};

const SLACK: i32 = 3;
const ANGLE_SLACK: f64 = 0.01;

fn near(a: V2, b: V2) -> bool {
    (a.x - b.x).abs() <= SLACK && (a.y - b.y).abs() <= SLACK
}

fn turned(a: f64, b: f64, modulus: f64) -> bool {
    let gap = (a - b).rem_euclid(modulus);
    gap > ANGLE_SLACK && modulus - gap > ANGLE_SLACK
}

fn signed_angle(angle: f64) -> f64 {
    let wrapped = (angle + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped <= -180.0 + ANGLE_SLACK { 180.0 } else { wrapped }
}

fn area_of(board: &Board, footprint: &Footprint) -> Option<Box2I> {
    footprint_bbox(board, footprint, false)
}

fn side_word(footprint: &Footprint) -> &'static str {
    if footprint.layer == B_CU { "back" } else { "front" }
}

fn record(board: &Board, status: Status, footprint: &Footprint) -> Change {
    let reference = footprint.reference();
    let name = if reference.is_empty() { footprint.fpid.item.clone() } else { reference.to_string() };
    let mut change = Change::new(status, ItemKind::Footprint, name);
    change.description = [footprint.value(), footprint.fpid.item.as_str()].iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join(" \u{b7} ");
    change.layer = layer_name(board, footprint.layer);
    change
}

fn whole(change: &mut Change, board: &Board, footprint: &Footprint, side_after: bool) {
    let area = area_of(board, footprint);
    if side_after {
        change.after = vec![footprint.uuid];
        change.after_area = area;
    } else {
        change.before = vec![footprint.uuid];
        change.before_area = area;
    }
}

pub(super) fn footprint_changes(boards: &Boards) -> Vec<Change> {
    let mut old: HashMap<Kiid, &Footprint> = boards.before.footprints.iter().map(|f| (f.uuid, &**f)).collect();
    let mut changes = Vec::new();
    let mut added: Vec<&Footprint> = Vec::new();
    for footprint in boards.after.footprints.iter() {
        match old.remove(&footprint.uuid) {
            Some(was) => changes.extend(compare(boards, was, footprint)),
            None => added.push(footprint),
        }
    }
    let mut removed: Vec<&Footprint> = boards.before.footprints.iter().filter(|f| old.contains_key(&f.uuid)).map(|f| &**f).collect();
    for footprint in added {
        let reference = footprint.reference();
        let named = !reference.is_empty() && !reference.ends_with('?') && !reference.contains('*');
        match removed.iter().position(|was| named && was.reference() == reference) {
            Some(at) => {
                let was = removed.remove(at);
                changes.extend(compare(boards, was, footprint));
            }
            None => {
                let mut change = record(boards.after, Status::Added, footprint);
                whole(&mut change, boards.after, footprint, true);
                changes.push(change);
            }
        }
    }
    for footprint in removed {
        let mut change = record(boards.before, Status::Removed, footprint);
        whole(&mut change, boards.before, footprint, false);
        changes.push(change);
    }
    changes
}

fn identical(boards: &Boards, was: &Footprint, is: &Footprint) -> bool {
    if was.pads.len() != is.pads.len() {
        return false;
    }
    if was.pads.iter().zip(&is.pads).any(|(a, b)| boards.before.net_name(a.net) != boards.after.net_name(b.net)) {
        return false;
    }
    let mut copy = was.clone();
    copy.pads.iter_mut().zip(&is.pads).for_each(|(pad, now)| pad.net = now.net);
    copy.file_format_version_at_load = is.file_format_version_at_load;
    copy.zones.iter_mut().zip(&is.zones).for_each(|(zone, now)| zone.net = now.net);
    copy == *is
}

struct Aligned {
    footprint: Footprint,
    flipped: bool,
    turn: f64,
    pure_shift: bool,
}

fn align(board: &Board, was: &Footprint, is: &Footprint) -> Aligned {
    let mut footprint = was.clone();
    let flipped = (footprint.layer == F_CU) != (is.layer == F_CU);
    if flipped {
        flip_footprint(board, &mut footprint);
    }
    let turn = signed_angle(is.orient.degrees() - footprint.orient.degrees());
    let rotated = turn.abs() > ANGLE_SLACK;
    if rotated {
        set_footprint_orientation(&mut footprint, is.orient, board.design.max_error);
    }
    let by = is.pos - footprint.pos;
    move_footprint(&mut footprint, by);
    Aligned { footprint, flipped, turn: if rotated { turn } else { 0.0 }, pure_shift: !flipped && !rotated }
}

fn authored(footprint: &Footprint) -> Footprint {
    let mut copy = footprint.clone();
    copy.fields.iter_mut().for_each(|field| field.text.base.render_cache = None);
    copy.drawings.iter_mut().for_each(drop_render_cache);
    copy
}

fn compare(boards: &Boards, was: &Footprint, is: &Footprint) -> Option<Change> {
    if was.uuid == is.uuid && identical(boards, was, is) {
        return None;
    }
    let (was, is) = (&authored(was), &authored(is));
    if was.uuid == is.uuid && identical(boards, was, is) {
        return None;
    }
    let aligned = align(boards.after, was, is);
    let mut parts = Parts::default();
    compare_identity(was, is, &mut parts);
    compare_pads(boards, &aligned, was, is, &mut parts);
    compare_fields(boards, &aligned, was, is, &mut parts);
    compare_drawings(boards, &aligned, was, is, &mut parts);
    compare_rest(&aligned, was, is, &mut parts);
    let moved = aligned.flipped || aligned.turn != 0.0 || was.pos != is.pos;
    if was.uuid != is.uuid {
        parts.add(Property::new("re-created on the board", "", ""));
        parts.whole = true;
    } else if !moved && parts.properties.is_empty() {
        if printed(boards.after, &aligned.footprint, boards.before) == printed(boards.after, is, boards.after) {
            return None;
        }
        parts.add(Property::new("footprint data", "", ""));
        parts.whole = true;
    }
    let mut change = record(boards.after, if moved { Status::Moved } else { Status::Changed }, is);
    if moved {
        change.motion = Some(Motion { from: was.pos, to: is.pos, turn: aligned.turn, flipped: aligned.flipped });
        if aligned.flipped {
            change.properties.push(Property::new("side", side_word(was), side_word(is)));
        }
    }
    change.properties.append(&mut parts.properties);
    change.before_area = area_of(boards.before, was);
    change.after_area = area_of(boards.after, is);
    if moved || parts.whole {
        change.before = vec![was.uuid];
        change.after = vec![is.uuid];
    } else {
        change.before = parts.before;
        change.after = parts.after;
        change.before_area = joined(change.before_area, parts.before_area);
        change.after_area = joined(change.after_area, parts.after_area);
    }
    Some(change)
}

fn printed(layers: &Board, footprint: &Footprint, nets: &Board) -> String {
    let mut copy = footprint.clone();
    copy.uuid = Kiid::NIL;
    copy.file_format_version_at_load = 0;
    let mut out = Out::new(CTL_FOR_BOARD, Some(layers.copper_layer_count), &nets.nets);
    out.board = Some(layers);
    out.format_footprint(&copy, None);
    let text = out.w.finish(crate::sexpr::FormatMode::Normal);
    text.lines().filter(|line| !line.trim_start().starts_with("(uuid ")).collect()
}

#[derive(Default)]
struct Parts {
    properties: Vec<Property>,
    before: Vec<Kiid>,
    after: Vec<Kiid>,
    before_area: Option<Box2I>,
    after_area: Option<Box2I>,
    whole: bool,
}

impl Parts {
    fn add(&mut self, property: Property) {
        self.properties.push(property);
    }

    fn whole_part(&mut self, name: &str, before: impl Into<String>, after: impl Into<String>) {
        let (before, after) = (before.into(), after.into());
        if before != after {
            self.add(Property::new(name, before, after));
            self.whole = true;
        }
    }

    fn child(&mut self, before: Option<(Kiid, Option<Box2I>)>, after: Option<(Kiid, Option<Box2I>)>) {
        if let Some((id, area)) = before {
            self.before.push(id);
            self.before_area = joined(self.before_area, area);
        }
        if let Some((id, area)) = after {
            self.after.push(id);
            self.after_area = joined(self.after_area, area);
        }
    }
}

fn compare_identity(was: &Footprint, is: &Footprint, parts: &mut Parts) {
    parts.whole_part("reference", was.reference(), is.reference());
    parts.whole_part("value", was.value(), is.value());
    parts.whole_part("footprint", was.fpid.format(), is.fpid.format());
    if was.locked != is.locked {
        parts.add(locked(is.locked));
        parts.whole = true;
    }
    let flag = |footprint: &Footprint, bit: i32| footprint.attributes & bit != 0;
    for (bit, on, off) in [
        (FP_DNP, "marked do not populate", "populated again"),
        (FP_EXCLUDE_FROM_BOM, "excluded from BOM", "included in BOM"),
        (FP_EXCLUDE_FROM_POS_FILES, "excluded from position files", "included in position files"),
        (FP_BOARD_ONLY, "marked board only", "no longer board only"),
    ] {
        if flag(was, bit) != flag(is, bit) {
            parts.add(Property::new(if flag(is, bit) { on } else { off }, "", ""));
            parts.whole = true;
        }
    }
    let mount = |footprint: &Footprint| {
        if flag(footprint, FP_SMD) {
            "SMD"
        } else if flag(footprint, FP_THROUGH_HOLE) {
            "through hole"
        } else {
            "unspecified"
        }
    };
    parts.whole_part("mounting type", mount(was), mount(is));
    if was.path != is.path || was.sheetfile != is.sheetfile {
        parts.whole_part("schematic link", format!("{}{}", was.sheetfile, was.path), format!("{}{}", is.sheetfile, is.path));
    }
    let models = |footprint: &Footprint| footprint.models.iter().map(|model| model.filename.rsplit(['/', '\\']).next().unwrap_or_default().to_string()).collect::<Vec<_>>().join(", ");
    if was.models != is.models {
        let (a, b) = (models(was), models(is));
        parts.add(if a == b { Property::new("3D model placement", "", "") } else { Property::new("3D model", a, b) });
        parts.whole = true;
    }
    let local = |value: Option<i32>| value.map_or_else(|| "inherited".to_string(), length);
    parts.whole_part("clearance", local(was.clearance), local(is.clearance));
    parts.whole_part("solder mask margin", local(was.solder_mask_margin), local(is.solder_mask_margin));
    parts.whole_part("solder paste margin", local(was.solder_paste_margin), local(is.solder_paste_margin));
    parts.whole_part("zone connection", was.zone_connection.to_string(), is.zone_connection.to_string());
}

fn pad_label(pad: &Pad) -> String {
    if pad.number.is_empty() { "unnumbered pad".into() } else { format!("pad {}", pad.number) }
}

fn pad_shape(pad: &Pad) -> String {
    let layer = pad.padstack.layer_set.seq().into_iter().find(|layer| layer.is_copper()).unwrap_or(F_CU);
    let size = pad.size(layer);
    format!("{} {} \u{d7} {}", format!("{:?}", pad.shape(layer)).to_lowercase(), length(size.x).trim_end_matches(" mm"), length(size.y))
}

fn net_or_none(name: &str) -> &str {
    if name.is_empty() { "no net" } else { name }
}

fn compare_pads(boards: &Boards, aligned: &Aligned, was: &Footprint, is: &Footprint, parts: &mut Parts) {
    let max_error = boards.after.design.max_error;
    let mut old: Vec<(&Pad, &Pad)> = was.pads.iter().zip(&aligned.footprint.pads).collect();
    let mut added = Vec::new();
    for pad in &is.pads {
        let at = old.iter().position(|(a, _)| a.uuid == pad.uuid).or_else(|| old.iter().position(|(a, _)| a.number == pad.number && !pad.number.is_empty()));
        let Some(at) = at else {
            added.push(pad);
            continue;
        };
        let (original, placed) = old.remove(at);
        let label = pad_label(pad);
        let mut found = Vec::new();
        let (a, b) = (boards.before.net_name(original.net), boards.after.net_name(pad.net));
        if a != b {
            found.push(Property::new(format!("{label} net"), net_or_none(a), net_or_none(b)));
        }
        if original.number != pad.number {
            found.push(Property::new("pad number", original.number.clone(), pad.number.clone()));
        }
        if pad_shape(original) != pad_shape(pad) {
            found.push(Property::new(format!("{label} shape"), pad_shape(original), pad_shape(pad)));
        }
        if original.padstack.drill.size != pad.padstack.drill.size {
            found.push(Property::new(format!("{label} drill"), length(original.padstack.drill.size.x.max(0)), length(pad.padstack.drill.size.x.max(0))));
        }
        if original.attribute != pad.attribute {
            found.push(Property::new(format!("{label} type"), format!("{:?}", original.attribute).to_uppercase(), format!("{:?}", pad.attribute).to_uppercase()));
        }
        if !aligned.flipped && original.padstack.layer_set != pad.padstack.layer_set {
            found.push(Property::new(format!("{label} layers"), layer_names(boards.before, original.padstack.layer_set), layer_names(boards.after, pad.padstack.layer_set)));
        }
        if !near(placed.pos, pad.pos) {
            found.push(Property::new(format!("{label} moved inside the footprint by"), "", length((pad.pos - placed.pos).euclidean_norm())));
        } else if turned(placed.padstack.orientation.degrees(), pad.padstack.orientation.degrees(), 180.0) {
            found.push(Property::new(format!("{label} rotated inside the footprint"), "", ""));
        }
        if original.pin_function != pad.pin_function || original.pin_type != pad.pin_type {
            let pin = |pad: &Pad| format!("{} {}", pad.pin_function, pad.pin_type).trim().to_string();
            found.push(Property::new(format!("{label} pin"), pin(original), pin(pad)));
        }
        if original.padstack.solder_mask_margin != pad.padstack.solder_mask_margin || original.padstack.solder_paste_margin != pad.padstack.solder_paste_margin {
            found.push(Property::new(format!("{label} mask or paste margin"), "", ""));
        }
        if !found.is_empty() {
            parts.properties.extend(found);
            parts.child(Some((original.uuid, Some(pad_bbox(original, max_error)))), Some((pad.uuid, Some(pad_bbox(pad, max_error)))));
        }
    }
    for pad in added {
        parts.add(Property::new(format!("{} added", pad_label(pad)), "", ""));
        parts.child(None, Some((pad.uuid, Some(pad_bbox(pad, max_error)))));
    }
    for (pad, _) in old {
        parts.add(Property::new(format!("{} removed", pad_label(pad)), "", ""));
        parts.child(Some((pad.uuid, Some(pad_bbox(pad, max_error)))), None);
    }
}

fn text_differences(boards: &Boards, aligned: &Aligned, original: &Text, placed: &Text, now: &Text) -> Vec<(String, String, String)> {
    let mut found = Vec::new();
    let (a, b) = (&original.base, &now.base);
    if a.visible != b.visible {
        let word = |visible: bool| if visible { "shown" } else { "hidden" };
        found.push(("visibility".to_string(), word(a.visible).to_string(), word(b.visible).to_string()));
    }
    if !a.visible && !b.visible {
        return found;
    }
    if !near(placed.base.pos, b.pos) {
        found.push(("moved by".to_string(), String::new(), length((b.pos - placed.base.pos).euclidean_norm())));
    }
    if turned(placed.base.angle.degrees(), b.angle.degrees(), if b.keep_upright { 180.0 } else { 360.0 }) {
        found.push(("angle".to_string(), degrees(a.angle.degrees()), degrees(b.angle.degrees())));
    }
    if a.size != b.size || a.stroke_width != b.stroke_width {
        let size = |text: &Text| format!("{} / {}", length(text.base.size.y).trim_end_matches(" mm"), length(text.base.stroke_width));
        found.push(("size".to_string(), size(original), size(now)));
    }
    if !aligned.flipped && original.layer != now.layer {
        found.push(("layer".to_string(), layer_name(boards.before, original.layer), layer_name(boards.after, now.layer)));
    }
    if a.font_name != b.font_name || a.bold != b.bold || a.italic != b.italic || original.knockout != now.knockout {
        found.push(("style".to_string(), String::new(), String::new()));
    }
    if aligned.pure_shift && (a.h_align != b.h_align || a.v_align != b.v_align) {
        found.push(("justification".to_string(), String::new(), String::new()));
    }
    found
}

fn compare_fields(boards: &Boards, aligned: &Aligned, was: &Footprint, is: &Footprint, parts: &mut Parts) {
    let mut old: Vec<(usize, String)> = was.fields.iter().enumerate().map(|(at, field)| (at, field.name())).collect();
    for field in &is.fields {
        let name = field.name();
        let area = |board: &Board, footprint: &Footprint, text: &Text| text.base.visible.then(|| text_bbox(board, Some(footprint), text));
        let Some(at) = old.iter().position(|(_, known)| *known == name) else {
            parts.add(Property::new(format!("field {name} added"), "", field.text.base.text.clone()));
            parts.child(None, Some((field.text.uuid, area(boards.after, is, &field.text))));
            parts.whole = true;
            continue;
        };
        let (index, _) = old.remove(at);
        let original = &was.fields[index];
        let placed = &aligned.footprint.fields[index];
        let standard = matches!(field.id, FieldId::Reference | FieldId::Value);
        if !standard && original.text.base.text != field.text.base.text {
            parts.add(Property::new(format!("field {name}"), original.text.base.text.clone(), field.text.base.text.clone()));
            parts.whole = true;
        }
        let found = text_differences(boards, aligned, &original.text, &placed.text, &field.text);
        if !found.is_empty() {
            for (what, before, after) in found {
                parts.add(Property::new(format!("{} text {what}", name.to_lowercase()), before, after));
            }
            parts.child(Some((original.text.uuid, area(boards.before, was, &original.text))), Some((field.text.uuid, area(boards.after, is, &field.text))));
        }
    }
    for (at, name) in old {
        parts.add(Property::new(format!("field {name} removed"), was.fields[at].text.base.text.clone(), ""));
        parts.whole = true;
    }
}

fn same_drawing(aligned: &Aligned, placed: &Drawing, now: &Drawing) -> bool {
    if !aligned.flipped && placed.layer() != now.layer() {
        return false;
    }
    match (placed, now) {
        (Drawing::Shape(a), Drawing::Shape(b)) => {
            let polys = |shape: &crate::pcb::shape::Shape| shape.base.poly.iter().flatten().flat_map(|chain| chain.points.clone()).collect::<Vec<_>>();
            let (x, y) = (polys(a), polys(b));
            let ends = |from: &crate::pcb::shape::Shape, to: &crate::pcb::shape::Shape| near(from.base.start, to.base.start) && near(from.base.end, to.base.end);
            let swapped = aligned.flipped && near(a.base.start, b.base.end) && near(a.base.end, b.base.start);
            a.base.shape == b.base.shape
                && a.base.stroke.width == b.base.stroke.width
                && a.base.fill == b.base.fill
                && (ends(a, b) || swapped || (!aligned.pure_shift && a.base.shape == crate::pcb::shape::ShapeType::Rectangle && Box2I::by_corners(a.base.start, a.base.end) == Box2I::by_corners(b.base.start, b.base.end)))
                && x.len() == y.len()
                && x.iter().zip(&y).all(|(&p, &q)| near(p, q))
        }
        (Drawing::Text(a), Drawing::Text(b)) => a.base.text == b.base.text && a.base.visible == b.base.visible && near(a.base.pos, b.base.pos) && a.base.size == b.base.size,
        _ if aligned.pure_shift => placed == now,
        _ => placed.kicad_type() == now.kicad_type(),
    }
}

fn compare_drawings(boards: &Boards, aligned: &Aligned, was: &Footprint, is: &Footprint, parts: &mut Parts) {
    let mut old: HashMap<Kiid, (&Drawing, &Drawing)> = was.drawings.iter().zip(&aligned.footprint.drawings).map(|(a, b)| (a.uuid(), (a, b))).collect();
    let mut changed = 0usize;
    let mut added: Vec<&Drawing> = Vec::new();
    for drawing in &is.drawings {
        match old.remove(&drawing.uuid()) {
            Some((original, placed)) => {
                if !same_drawing(aligned, placed, drawing) {
                    changed += 1;
                    parts.child(Some((original.uuid(), drawing_bbox(boards.before, Some(was), original))), Some((drawing.uuid(), drawing_bbox(boards.after, Some(is), drawing))));
                }
            }
            None => added.push(drawing),
        }
    }
    let mut removed: Vec<(&Drawing, &Drawing)> = was.drawings.iter().filter_map(|d| old.get(&d.uuid()).copied()).collect();
    added.retain(|drawing| match removed.iter().position(|(_, placed)| same_drawing(aligned, placed, drawing)) {
        Some(at) => {
            removed.remove(at);
            false
        }
        None => true,
    });
    for drawing in &added {
        parts.child(None, Some((drawing.uuid(), drawing_bbox(boards.after, Some(is), drawing))));
    }
    for (original, _) in &removed {
        parts.child(Some((original.uuid(), drawing_bbox(boards.before, Some(was), original))), None);
    }
    let counted = [(changed, "changed"), (added.len(), "added"), (removed.len(), "removed")];
    let words: Vec<String> = counted.iter().filter(|(n, _)| *n > 0).map(|(n, word)| format!("{n} {word}")).collect();
    if !words.is_empty() {
        parts.add(Property::new("graphics", "", words.join(", ")));
    }
}

fn compare_rest(aligned: &Aligned, was: &Footprint, is: &Footprint, parts: &mut Parts) {
    let outlines = |footprint: &Footprint| footprint.zones.iter().flat_map(|zone| zone.outline.iter().flat_map(|chain| chain.points.clone())).collect::<Vec<_>>();
    let (a, b) = (outlines(&aligned.footprint), outlines(is));
    if was.zones.len() != is.zones.len() || a.len() != b.len() || !a.iter().zip(&b).all(|(&p, &q)| near(p, q)) {
        parts.add(Property::new("footprint zones", "", ""));
        parts.whole = true;
    }
    if was.variants != is.variants {
        parts.add(Property::new("variants", "", ""));
        parts.whole = true;
    }
}
