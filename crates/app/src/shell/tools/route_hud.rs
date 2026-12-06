use std::cell::{Cell, RefCell};

use kelvin_engine::geom::V2;
use kelvin_engine::geom::box2::Box2I;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::footprint::Footprint;
use kelvin_engine::pcb::item_bbox::pad_bbox;
use kelvin_engine::pcb::impedance::{track_impedance, LineModel, NoImpedance, TrackImpedance};
use kelvin_engine::router::pns_kicad_iface::{PreviewItem, PreviewShape};
use kelvin_engine::router::router_tool::{RouteMeter, RouteNet};
use rune::{El, LineCap, Shape, canvas, col, el, row, text};

use super::super::State;
use super::super::chrome::surface;
use super::super::model::LayerId;
use super::box_grid::BoxGrid;
use super::{board, editor, measure, screen, world};
use crate::theme::{motion, radius, text as ty};

mod place;

use place::{Around, Rect, Spot, place};

const WIDTH: f32 = 204.0;
const PAD_Y: f32 = 7.0;
const GAP: f32 = 2.0;
const ROW: f32 = 16.0;
const SMALL_ROW: f32 = 14.0;
const RULE_ROW: f32 = 7.0;
const VIOLATION: i32 = -100;
const SMALLEST_CLEARANCE: f64 = 1.0;
const LOOK_BACK: f32 = 60.0;
const PADS_WITHIN: f32 = 480.0;
const MATCHED_NM: i64 = 500;
const SAME_LENGTH_NM: i64 = 1_000;
const FLOATING: &[&str] = &["identity", "search", "layers", "board-tools", "checks", "inspector", "history", "agent", "proposal", "toasts", "console-panel", "find-bar", "search-pane", "net-inspector", "design-blocks", "vertex-pane", "autoplace-progress", "agent-bar", "assembly", "plugin", "ghost-drc", "sync", "bom"];

#[derive(Default)]
pub struct Hud {
    meter: Option<RouteMeter>,
    impedance: Option<Result<TrackImpedance, NoImpedance>>,
    spot: Cell<Option<Spot>>,
    pads: RefCell<NearPads>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Neighbourhood {
    board: usize,
    revision: u64,
    flipped: bool,
    size: i64,
    cell: (i64, i64),
}

#[derive(Default)]
struct NearPads {
    around: Option<Neighbourhood>,
    pads: Vec<(usize, (V2, V2), i32)>,
    indexed: Option<(usize, u64)>,
    index: BoxGrid,
    #[cfg(test)]
    looked_at: usize,
}

fn corners(b: Box2I) -> ([i64; 2], [i64; 2]) {
    let (a, c) = (V2::new(b.left(), b.top()), V2::new(b.right(), b.bottom()));
    ([i64::from(a.x.min(c.x)), i64::from(a.y.min(c.y))], [i64::from(a.x.max(c.x)), i64::from(a.y.max(c.y))])
}

fn reach(board: &Board, footprint: &Footprint) -> Option<([i64; 2], [i64; 2])> {
    footprint.pads.iter().map(|pad| corners(pad_bbox(pad, board.design.max_error))).reduce(|(lo, hi), (a, b)| ([lo[0].min(a[0]), lo[1].min(a[1])], [hi[0].max(b[0]), hi[1].max(b[1])]))
}

impl NearPads {
    fn refresh(&mut self, board: &Board, around: Neighbourhood) {
        if self.around == Some(around) {
            return;
        }
        let (lo, hi) = ((around.cell.0 - 1) * around.size, (around.cell.0 + 2) * around.size);
        let (top, bottom) = ((around.cell.1 - 1) * around.size, (around.cell.1 + 2) * around.size);
        let side = |p: V2| if around.flipped { V2::new(-p.x, p.y) } else { p };
        self.pads.clear();
        if self.indexed != Some((around.board, around.revision)) {
            self.index = BoxGrid::of(board.footprints.iter().map(|footprint| reach(board, footprint)));
            self.indexed = Some((around.board, around.revision));
        }
        let across = if around.flipped { [-hi, -lo] } else { [lo, hi] };
        for f in self.index.near([across[0], top], [across[1], bottom]).into_iter().map(|f| f as usize) {
            for pad in &board.footprints[f].pads {
                #[cfg(test)]
                {
                    self.looked_at += 1;
                }
                let b = pad_bbox(pad, board.design.max_error);
                let (a, c) = (side(V2::new(b.left(), b.top())), side(V2::new(b.right(), b.bottom())));
                let (from, to) = (V2::new(a.x.min(c.x), a.y.min(c.y)), V2::new(a.x.max(c.x), a.y.max(c.y)));
                if i64::from(from.x) < hi && i64::from(to.x) >= lo && i64::from(from.y) < bottom && i64::from(to.y) >= top {
                    self.pads.push((f, (from, to), pad.net));
                }
            }
        }
        self.around = Some(around);
    }
}

impl Hud {
    pub fn shown(&self) -> bool {
        self.meter.is_some()
    }

    #[cfg(test)]
    pub fn meter(&self) -> Option<&RouteMeter> {
        self.meter.as_ref()
    }

    pub fn refresh(&mut self, s: &mut State) {
        self.meter = s.engine.as_mut().and_then(|engine| engine.route_meter());
        let Some(meter) = &self.meter else {
            self.spot.set(None);
            self.impedance = None;
            return;
        };
        let board = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref());
        self.impedance = board.map(|(_, board)| track_impedance(board, meter.layer, meter.width, meter.pair_gap, meter.head_end));
    }
}

fn heading(points: &[[f32; 2]]) -> [f32; 2] {
    let Some(&end) = points.last() else { return [0.0, 0.0] };
    let mut walked = 0.0;
    let mut previous = end;
    for &point in points.iter().rev().skip(1) {
        let step = (previous[0] - point[0]).hypot(previous[1] - point[1]);
        if step > 0.0 && walked + step >= LOOK_BACK {
            let t = (LOOK_BACK - walked) / step;
            return [end[0] - (previous[0] + (point[0] - previous[0]) * t), end[1] - (previous[1] + (point[1] - previous[1]) * t)];
        }
        walked += step;
        previous = point;
    }
    [end[0] - previous[0], end[1] - previous[1]]
}

fn on_screen(s: &State, p: V2) -> [f32; 2] {
    screen(s, editor(s).mirror(s, p))
}

fn spanned(a: [f32; 2], b: [f32; 2]) -> Rect {
    [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])]
}

fn around(s: &State, hud: &Hud, meter: &RouteMeter, cursor: V2, items: &[PreviewItem]) -> Around {
    let scale = super::canvas(s).points_per_nm as f32;
    let mut around = Around { cursor: on_screen(s, cursor), viewport: super::canvas(s).viewport().map(|v| v as f32), ..Around::default() };
    for item in items {
        match &item.shape {
            PreviewShape::Chain { points, width } => {
                let points: Vec<[f32; 2]> = points.iter().map(|&p| on_screen(s, p)).collect();
                if item.head {
                    around.heading = heading(&points);
                }
                around.track.push((points, *width as f32 * scale / 2.0));
            }
            PreviewShape::Via { center, diameter, .. } => {
                let (at, half) = (on_screen(s, *center), *diameter as f32 * scale / 2.0);
                around.vias.push([at[0] - half, at[1] - half, at[0] + half, at[1] + half]);
            }
            PreviewShape::Solid { .. } => {}
        }
    }
    around.panels = FLOATING.iter().filter_map(|key| rune::memo::layout(key)).filter(|r| r[2] > 0.0 && r[3] > 0.0).map(|[x, y, w, h]| [x, y, x + w, y + h]).collect();
    let Some(host) = board::host(s) else { return around };
    let [x, y] = around.cursor;
    let (a, b) = (world(s, [x - PADS_WITHIN, y - PADS_WITHIN]), world(s, [x + PADS_WITHIN, y + PADS_WITHIN]));
    let (lo, hi) = (V2::new(a.x.min(b.x), a.y.min(b.y)), V2::new(a.x.max(b.x), a.y.max(b.y)));
    let near = |(from, to): (V2, V2)| from.x <= hi.x && to.x >= lo.x && from.y <= hi.y && to.y >= lo.y;
    let size = (f64::from(PADS_WITHIN) / super::canvas(s).points_per_nm).ceil().max(1.0) as i64;
    let middle = world(s, [x, y]);
    let neighbourhood = Neighbourhood {
        board: std::ptr::from_ref(host.board) as usize,
        revision: s.engine.as_ref().map_or(0, |engine| engine.revision()),
        flipped: editor(s).mirror(s, V2::new(1, 0)).x < 0,
        size,
        cell: (i64::from(middle.x).div_euclid(size), i64::from(middle.y).div_euclid(size)),
    };
    let mut pads = hud.pads.borrow_mut();
    pads.refresh(host.board, neighbourhood);
    let view = super::canvas(s);
    for &(_, bounds, net) in pads.pads.iter().filter(|&&(f, bounds, _)| near(bounds) && board::footprint_shown(&host, f)) {
        let rect = spanned(super::screen_on(view, bounds.0), super::screen_on(view, bounds.1));
        let routed = meter.nets.iter().any(|routed| routed.code > 0 && routed.code == net);
        if routed { around.targets.push(rect) } else { around.pads.push(rect) }
    }
    around
}

pub fn halos(s: &State, hud: &Hud) -> Vec<El> {
    let Some(meter) = &hud.meter else { return Vec::new() };
    if meter.near.is_empty() {
        return Vec::new();
    }
    let c = &s.theme.c;
    let mut glow = Shape::new();
    let mut ring = Shape::new();
    let readable = f64::from(meter.clearance) * super::canvas(s).points_per_nm >= SMALLEST_CLEARANCE;
    for near in meter.near.iter().filter(|near| readable || near.gap < VIOLATION) {
        let closeness = 1.0 - (near.gap.max(0) as f32 / meter.near_reach.max(1) as f32).min(1.0);
        let (color, soft, sharp, width) = if near.gap < VIOLATION {
            (c.error, 0.28, 0.95, 1.5)
        } else {
            (c.accent, 0.05 + 0.14 * closeness, 0.18 + 0.6 * closeness, 1.0)
        };
        for outline in &near.keep_out {
            let points: Vec<[f32; 2]> = outline.iter().map(|&p| screen(s, editor(s).mirror(s, p))).collect();
            glow = glow.stroke_with(points.clone(), true, 5.0, LineCap::Round, color.alpha(soft));
            ring = ring.stroke_with(points, true, width, LineCap::Round, color.alpha(sharp));
        }
    }
    [("route-halo-glow", glow), ("route-halo-ring", ring)]
        .into_iter()
        .map(|(key, shape)| canvas(shape).key(key).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).transition(motion::at_once()))
        .collect()
}

pub struct Lines {
    pub layer: String,
    pub length: String,
    pub size: String,
    pub impedance: Option<String>,
    pub model: String,
    pub total: Option<String>,
    pub pair: Option<PairLines>,
}

pub struct PairLines {
    pub nets: [String; 2],
    pub skew: String,
}

fn short(net: &RouteNet) -> &str {
    net.name.rsplit('/').next().filter(|name| !name.is_empty()).unwrap_or(&net.name)
}

pub fn lines(s: &State, hud: &Hud) -> Option<Lines> {
    let meter = hud.meter.as_ref()?;
    let board = &s.engine.as_ref()?.design().board.as_ref()?.1;
    let units = measure::units(s);
    let length = |nm: i64| measure::dimension_label("", nm as f64, units, true);
    let size = match meter.pair_gap {
        None => format!("{} wide", length(i64::from(meter.width))),
        Some(gap) => format!("{} wide, {} gap", measure::dimension_label("", f64::from(meter.width), units, false), length(i64::from(gap))),
    };
    let (impedance, model) = match &hud.impedance {
        Some(Ok(z)) => {
            let kind = if meter.pair_gap.is_some() { " diff" } else { "" };
            let name = match z.model {
                LineModel::Microstrip => "Microstrip over",
                LineModel::BuriedMicrostrip => "Buried microstrip over",
                LineModel::Stripline => "Stripline between",
            };
            let planes: Vec<String> = z.references.iter().map(|&layer| board.layer_name(layer).to_string()).collect();
            let assumed = if !z.stackup_from_board { ", default stackup" } else if z.planes_assumed { ", plane assumed" } else { "" };
            (Some(format!("\u{2248} {:.0} \u{3a9}{kind}", z.ohms)), format!("{name} {}{assumed}", planes.join(" and ")))
        }
        Some(Err(NoImpedance::NoPlaneHere)) => (None, "No plane under the head".to_owned()),
        Some(Err(NoImpedance::LayerOutsideStackup)) | None => (None, "No reference layer for impedance".to_owned()),
    };
    let (total, pair) = match meter.nets.as_slice() {
        [p, n] => {
            let skew = meter.skew.unwrap_or(0);
            let words = if skew.abs() < MATCHED_NM { "P and N matched".to_owned() } else { format!("{} longer by {}", short(if skew > 0 { p } else { n }), length(skew.abs())) };
            (None, Some(PairLines { nets: [format!("P {}", length(p.length)), format!("N {}", length(n.length))], skew: words }))
        }
        nets => (nets.first().filter(|net| (net.length - meter.length).abs() > SAME_LENGTH_NM).map(|net| format!("Whole net {}", length(net.length))), None),
    };
    Some(Lines { layer: board.layer_name(meter.layer).to_string(), length: length(meter.length), size, impedance, model, total, pair })
}

pub fn card(s: &State, hud: &Hud, cursor: V2, items: &[PreviewItem]) -> Option<El> {
    let lines = lines(s, hud)?;
    let meter = hud.meter.as_ref()?;
    let c = &s.theme.c;
    let figure = |words: String, color| el().child(text(words).font(ty::FIGURE).color(color));
    let strong = |words: String| el().child(text(words).font(ty::LABEL_STRONG.features("'tnum' 1")).color(c.ink));
    let between = |left: El, right: El| row().h(ROW).items_center().justify_between().gap(8.0).child(left).child(right);
    let swatch = el().w(8.0).h(8.0).radius(radius::MARK).fill(s.layer_color(LayerId(meter.layer.0 as u8))).a11y_hidden();
    let layer = row().items_center().gap(6.0).min_w(0.0).child(swatch).child(text(lines.layer).font(ty::LABEL_STRONG).color(c.ink).truncate());
    let ohms = lines.impedance.unwrap_or_default();
    let size = el().min_w(0.0).child(text(lines.size).font(ty::FIGURE).color(c.ink_muted).truncate());
    let one_line = |words: String, font, color| row().items_center().min_w(0.0).child(text(words).font(font).color(color).truncate());
    let mut rows: Vec<(f32, El)> = Vec::new();
    match lines.pair {
        Some(pair) => {
            let [p, n] = pair.nets;
            rows.push((ROW, between(layer, figure(ohms, c.ink))));
            rows.push((ROW, between(figure(p, c.ink), figure(n, c.ink))));
            rows.push((ROW, one_line(pair.skew, ty::LABEL_STRONG.features("'tnum' 1"), c.ink)));
            rows.push((ROW, between(size, el())));
        }
        None => {
            rows.push((ROW, between(layer, strong(lines.length))));
            rows.push((ROW, between(size, figure(ohms, c.ink))));
            if let Some(total) = lines.total {
                rows.push((ROW, one_line(total, ty::FIGURE, c.ink_muted)));
            }
        }
    }
    rows.push((SMALL_ROW, one_line(lines.model, ty::MICRO, c.ink_muted)));
    if let Some(hint) = super::hint::shown(s) {
        rows.push((RULE_ROW, col().justify_center().child(el().h(1.0).fill(c.rule).a11y_hidden())));
        rows.push((ROW, one_line(hint.to_string(), ty::LABEL, c.ink)));
    }
    let height = 2.0 * PAD_Y + rows.iter().map(|(h, _)| h).sum::<f32>() + GAP * rows.len().saturating_sub(1) as f32;
    let (spot, at) = place(&around(s, hud, meter, cursor, items), [WIDTH, height], hud.spot.get())?;
    hud.spot.set(Some(spot));
    let body = col().gap(GAP).children(rows.into_iter().map(|(h, content)| content.h(h)));
    let placed = surface(c).key("route-hud").pin(Some(at[0]), Some(at[1]), None, None).size(WIDTH, height).px(10.0).py(PAD_Y);
    Some(placed.transition(motion::at_once()).instant_changes().child(body))
}

#[cfg(test)]
#[path = "route_hud_tests.rs"]
mod tests;
