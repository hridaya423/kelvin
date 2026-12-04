use std::collections::{BTreeMap, HashMap};

use crate::font::strings::unescape_string;
use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::pcb::board::Board;
use crate::geom::shape::{Shape, ShapeRef};
use crate::geom::shape_compound::ShapeCompound;
use crate::pcb::text_polygons::text_effective_shape;
use crate::pcb::layer::{B_CU, B_MASK, B_SILKS, F_CU, F_MASK, F_SILKS, PcbLayerId};
use crate::pcb::pad::{Pad, PadAttrib, ZoneLayerOverride};
use crate::pcb::polyline::LineChain;
use crate::pcb::text::FieldId;
use crate::pcb::zone::{TeardropType, Zone};

use super::{Pass, Raw, Severity, TOMBSTONE_PAD_MM, listed, pad_name};

const GRID_NM: i64 = 5_000_000;
const LEGIBLE_NM: i32 = 300_000;

fn inside(chain: &LineChain, p: V2) -> bool {
    let points = &chain.points;
    let mut crossing = false;
    for (k, a) in points.iter().enumerate() {
        let b = points[(k + 1) % points.len()];
        if (a.y > p.y) != (b.y > p.y) {
            let x = f64::from(a.x) + (f64::from(p.y) - f64::from(a.y)) * (f64::from(b.x) - f64::from(a.x)) / (f64::from(b.y) - f64::from(a.y));
            if f64::from(p.x) < x {
                crossing = !crossing;
            }
        }
    }
    crossing
}

fn solid_on(zone: &Zone, pad: &Pad, layer: PcbLayerId) -> bool {
    pad.zone_layer_override(layer) != ZoneLayerOverride::ForceNoZoneConnection && zone.fills.get(&layer).is_some_and(|fill| fill.outlines.iter().any(|outline| inside(outline, pad.pos)))
}

fn pours(board: &Board) -> impl Iterator<Item = &Zone> {
    board.zones.iter().filter(|zone| !zone.is_rule_area && zone.net > 0 && zone.teardrop_type == TeardropType::None && zone.is_filled)
}

pub(super) fn thermal(board: &Board) -> Pass {
    let mut looked_at = 0;
    let mut found = Vec::new();
    let limit = (TOMBSTONE_PAD_MM * 1e6) as i32;
    for footprint in &board.footprints {
        let mut solid: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        for (p, pad) in footprint.pads.iter().enumerate() {
            for zone in pours(board).filter(|zone| zone.net == pad.net) {
                for &layer in zone.fills.keys().filter(|&&layer| pad.is_on_layer(layer)) {
                    if solid_on(zone, pad, layer) {
                        let name = board.layer_name(layer);
                        let layers = solid.entry(p).or_default();
                        if !layers.contains(&name) {
                            layers.push(name);
                        }
                    }
                }
            }
        }
        let leads = footprint.pads.len() >= 2;
        let through: Vec<usize> = footprint.pads.iter().enumerate().filter(|(_, pad)| leads && pad.attribute == PadAttrib::Pth && pad.net > 0).map(|(p, _)| p).collect();
        looked_at += through.len();
        let joined: Vec<usize> = through.iter().copied().filter(|p| solid.contains_key(p)).collect();
        if let Some(&first) = joined.first() {
            let mut names: Vec<String> = joined.iter().map(|&p| pad_name(footprint, p)).collect();
            names.dedup();
            let net = unescape_string(board.net_name(footprint.pads[first].net));
            found.push(Raw::new(
                Severity::Warning,
                footprint.pads[first].pos,
                vec![listed(&names, 3)],
                format!("{} the {net} pour solidly on {}; a thermal relief keeps them solderable by hand", if joined.len() == 1 { "1 through-hole pad joins".to_owned() } else { format!("{} through-hole pads join", joined.len()) }, solid[&first].join(", ")),
            ));
        }
        let small = footprint.pads.len() == 2
            && footprint.pads.iter().all(|pad| {
                let size = pad.padstack.copper_layer(if pad.is_on_layer(F_CU) { F_CU } else { B_CU }).shape.size;
                pad.attribute == PadAttrib::Smd && size.x <= limit && size.y <= limit
            });
        if small {
            looked_at += 1;
            let joined: Vec<usize> = (0..2).filter(|p| solid.contains_key(p)).collect();
            if let [one] = joined[..] {
                let other = 1 - one;
                let net = unescape_string(board.net_name(footprint.pads[one].net));
                found.push(Raw::new(
                    Severity::Info,
                    footprint.pads[one].pos,
                    vec![pad_name(footprint, one), pad_name(footprint, other)],
                    format!("{} joins the {net} pour solidly and {} does not; the pads heat unevenly and the part can tombstone", pad_name(footprint, one), pad_name(footprint, other)),
                ));
            }
        }
    }
    Pass { looked_at, found }
}

struct Label {
    reference: String,
    layer: PcbLayerId,
    bbox: Box2I,
    strokes: Shape,
}

fn cells(bbox: &Box2I) -> impl Iterator<Item = (i64, i64)> {
    let (lo, hi) = (bbox.origin(), bbox.end());
    let (x0, x1) = (i64::from(lo.x.min(hi.x)).div_euclid(GRID_NM), i64::from(lo.x.max(hi.x)).div_euclid(GRID_NM));
    let (y0, y1) = (i64::from(lo.y.min(hi.y)).div_euclid(GRID_NM), i64::from(lo.y.max(hi.y)).div_euclid(GRID_NM));
    (x0..=x1).flat_map(move |x| (y0..=y1).map(move |y| (x, y)))
}

struct Exposed {
    footprint: usize,
    pad: usize,
    silk: PcbLayerId,
    bbox: Box2I,
    shape: ShapeCompound,
}

pub(super) fn silk(board: &Board) -> Pass {
    let labels: Vec<Label> = board
        .footprints
        .iter()
        .filter_map(|footprint| {
            let text = &footprint.field(FieldId::Reference).text;
            (text.base.visible && matches!(text.layer, F_SILKS | B_SILKS) && !text.base.text.is_empty() && text.base.size.y >= LEGIBLE_NM).then(|| {
                let strokes = text_effective_shape(board, Some(footprint), text, board.design.max_error);
                Label { reference: footprint.reference().to_owned(), layer: text.layer, bbox: strokes.as_ref().bbox(0), strokes }
            })
        })
        .collect();
    let mut exposed: Vec<Exposed> = Vec::new();
    let mut pads: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (f, footprint) in board.footprints.iter().enumerate() {
        for (p, pad) in footprint.pads.iter().enumerate() {
            for (copper, mask, silk) in [(F_CU, F_MASK, F_SILKS), (B_CU, B_MASK, B_SILKS)] {
                if !(pad.is_on_layer(copper) && pad.is_on_layer(mask)) {
                    continue;
                }
                let shapes = pad.build_effective_shapes(board.design.max_error);
                let Some(shape) = shapes.layers.get(&copper).or_else(|| shapes.layers.values().next()).cloned() else { continue };
                let bbox = shape.bbox(0);
                for cell in cells(&bbox) {
                    pads.entry(cell).or_default().push(exposed.len());
                }
                exposed.push(Exposed { footprint: f, pad: p, silk, bbox, shape });
            }
        }
    }
    let mut by_cell: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (k, label) in labels.iter().enumerate() {
        for cell in cells(&label.bbox) {
            by_cell.entry(cell).or_default().push(k);
        }
    }
    let mut found = Vec::new();
    let mut paired = std::collections::BTreeSet::new();
    for (k, label) in labels.iter().enumerate() {
        let mut covered: Vec<String> = Vec::new();
        let mut first_at = None;
        let mine = label.strokes.as_ref();
        for cell in cells(&label.bbox) {
            for &e in pads.get(&cell).into_iter().flatten() {
                let pad = &exposed[e];
                if pad.silk != label.layer || !label.bbox.intersects(&pad.bbox) || !mine.collide(&ShapeRef::Compound(&pad.shape), 0, None, None) {
                    continue;
                }
                let name = pad_name(&board.footprints[pad.footprint], pad.pad);
                if !covered.contains(&name) {
                    first_at.get_or_insert(board.footprints[pad.footprint].pads[pad.pad].pos);
                    covered.push(name);
                }
            }
            for &other in by_cell.get(&cell).into_iter().flatten() {
                let them = &labels[other];
                if other == k || them.layer != label.layer || !label.bbox.intersects(&them.bbox) || paired.contains(&(k.min(other), k.max(other))) {
                    continue;
                }
                if mine.collide(&them.strokes.as_ref(), 0, None, None) {
                    paired.insert((k.min(other), k.max(other)));
                    let at = label.bbox.centre();
                    found.push(Raw::new(Severity::Warning, at, vec![label.reference.clone(), them.reference.clone()], format!("the silkscreen references {} and {} overlap on {}", label.reference, them.reference, board.layer_name(label.layer))));
                }
            }
        }
        if let Some(at) = first_at {
            covered.sort();
            found.push(Raw::new(
                Severity::Warning,
                at,
                vec![label.reference.clone(), listed(&covered, 3)],
                format!("{}'s silkscreen reference on {} covers {}; the fab clips silk on pads and the label is lost", label.reference, board.layer_name(label.layer), super::count(covered.len(), "exposed pad")),
            ));
        }
    }
    Pass { looked_at: labels.len(), found }
}
