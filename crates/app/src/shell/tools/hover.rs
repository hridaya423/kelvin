use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_render::pcb::ItemId as Painted;
use rune::{El, LineCap, Shape, canvas};

use super::select::ACCURACY_PIXELS;
use super::{board, per_point, screen, world};
use kelvin_app::canvas::Touch;
use crate::shell::sheets::{box_of, join};
use crate::shell::{SHEET, State, View};
use crate::theme::motion;

const PAD_POINTS: f32 = 3.0;
const HALO_EXTRA_POINTS: f32 = 6.0;

#[derive(Clone, Debug, PartialEq)]
enum Key {
    Board(Vec<Painted>),
    Sheet(Kiid),
}

#[derive(Clone, Debug)]
pub struct Hovered {
    key: Key,
    bounds: (V2, V2),
    segment: Option<(V2, V2, i32)>,
}

fn wanted(s: &State) -> bool {
    s.tools.active.is_none() && s.tools.select.at_rest() && s.agents.pending.is_none() && matches!(s.ui.view, View::Board | View::Footprint | View::Schematic)
}

fn area((lo, hi): (V2, V2)) -> f64 {
    f64::from(hi.x - lo.x) * f64::from(hi.y - lo.y)
}

fn board_target(s: &State, at: V2) -> Option<Hovered> {
    let host = board::host(s)?;
    let scene = &s.canvases[host.canvas].scene;
    let pixel = per_point(s);
    let (item, ..) = board::under(s, at, ACCURACY_PIXELS * pixel)
        .into_iter()
        .filter_map(|(handle, distance)| Some((host.pcb.item_of(handle)?, handle, distance)))
        .filter(|(item, ..)| !matches!(item, Painted::Zone(_) | Painted::FpZone(..) | Painted::BoardOutline))
        .min_by(|a, b| {
            let rank = |(_, handle, distance): &(Painted, _, f64)| ((distance / pixel) as i64, scene.bounds(*handle).map_or(f64::MAX, area));
            let (a, b) = (rank(a), rank(b));
            a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
        })?;
    let owner = match item {
        Painted::FpPad(..) if host.free_pads => None,
        Painted::Footprint(f) | Painted::FpPad(f, _) | Painted::FpDrawing(f, _) | Painted::FpField(f, _) | Painted::FpZone(f, _) | Painted::FpPoint(f, _) if !host.footprint_editor => Some(f),
        _ => None,
    };
    let items = owner.map_or_else(|| vec![item], |f| board::footprint_family(host.board, f));
    let bounds = items.iter().filter_map(|&item| box_of(scene, host.pcb.handles(item))).reduce(join)?;
    let segment = match (item, owner) {
        (Painted::Track(i), None) => match host.board.tracks.get(i) {
            Some(BoardTrack::Track(track)) if track.mid.is_none() => Some((track.start, track.end, track.width)),
            _ => None,
        },
        _ => None,
    };
    Some(Hovered { key: Key::Board(items), bounds, segment })
}

fn sheet_target(s: &State, at: V2) -> Option<Hovered> {
    let sheets = s.sheets.as_ref()?;
    let scene = &s.canvases[SHEET].scene;
    let pixel = per_point(s);
    let (index, ..) = scene
        .hit_test(at, (ACCURACY_PIXELS * pixel).round() as i32)
        .into_iter()
        .filter_map(|(handle, distance)| Some((sheets.item_of(handle)?, scene.bounds(handle).map_or(f64::MAX, area), (distance / pixel) as i64)))
        .min_by(|a, b| a.2.cmp(&b.2).then(a.1.total_cmp(&b.1)))?;
    let item = sheets.items.get(index)?;
    if sheets.groups.is_group(item.uuid) {
        return None;
    }
    let bounds = box_of(scene, item.handles.iter().filter(|h| !sheets.is_background(**h)))?;
    Some(Hovered { key: Key::Sheet(item.uuid), bounds, segment: None })
}

fn set(s: &mut State, next: Option<Hovered>) -> bool {
    let same = match (&s.tools.select.hover, &next) {
        (Some(a), Some(b)) => a.key == b.key,
        (None, None) => true,
        _ => false,
    };
    if !same {
        s.tools.select.hover = next;
    }
    !same
}

pub fn clear(s: &mut State) -> bool {
    set(s, None)
}

pub fn update(s: &mut State, point: [f32; 2]) -> bool {
    if !wanted(s) {
        return clear(s);
    }
    let at = world(s, point);
    let next = match s.ui.view {
        View::Schematic => sheet_target(s, at),
        _ => board_target(s, at),
    };
    set(s, next)
}

pub fn touched(s: &mut State, touch: Touch) -> bool {
    let cleared = clear(s);
    match touch {
        Touch::Zoom => cleared,
        Touch::PanStart | Touch::PanEnd => {
            s.tools.select.panning = touch == Touch::PanStart;
            true
        }
    }
}

pub fn overlay(s: &State) -> Option<El> {
    let hovered = s.tools.select.hover.as_ref()?;
    let c = &s.theme.c;
    let shape = match hovered.segment {
        Some((a, b, width)) => {
            let line = (width as f64 / per_point(s)) as f32 + HALO_EXTRA_POINTS;
            Shape::new().line(screen(s, a), screen(s, b), line, LineCap::Round, c.accent.alpha(0.42))
        }
        None => {
            let (lo, hi) = (screen(s, hovered.bounds.0), screen(s, hovered.bounds.1));
            let (x0, x1) = (lo[0].min(hi[0]) - PAD_POINTS, lo[0].max(hi[0]) + PAD_POINTS);
            let (y0, y1) = (lo[1].min(hi[1]) - PAD_POINTS, lo[1].max(hi[1]) + PAD_POINTS);
            Shape::new().stroke_with(vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]], true, 1.5, LineCap::Butt, c.accent.alpha(0.8))
        }
    };
    Some(canvas(shape).key("hover").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).transition(motion::at_once()))
}
