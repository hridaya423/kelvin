use kelvin_engine::geom::V2;
use kelvin_engine::pcb::impedance::{track_impedance, LineModel, TrackImpedance};
use kelvin_engine::pcb::layer::PcbLayerId;
use kelvin_engine::router::router_tool::RouteMeter;
use rune::{El, LineCap, Shape, canvas, col, el, row, text};

use super::super::State;
use super::super::chrome::surface;
use super::super::model::LayerId;
use super::measure;
use super::{editor, screen};
use crate::theme::{motion, radius, text as ty};

const WIDTH: f32 = 204.0;
const OFFSET: f32 = 18.0;
const EDGE: f32 = 8.0;
const VIOLATION: i32 = -100;
const SMALLEST_CLEARANCE: f64 = 1.0;
const BEHIND: f32 = -0.35;
const STAY: f32 = 0.5;
const LOOK_BACK: f32 = 60.0;
const SIDES: [[f32; 2]; 4] = [[-1.0, 1.0], [1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]];

#[derive(Default)]
pub struct Hud {
    meter: Option<RouteMeter>,
    impedance: Option<(PcbLayerId, i32, Option<i32>, Option<TrackImpedance>)>,
    side: Option<[f32; 2]>,
}

impl Hud {
    pub fn shown(&self) -> bool {
        self.meter.is_some()
    }

    #[cfg(test)]
    pub fn meter(&self) -> Option<&RouteMeter> {
        self.meter.as_ref()
    }

    pub fn refresh(&mut self, s: &mut State, head: &[V2]) {
        self.meter = s.engine.as_mut().and_then(|engine| engine.route_meter());
        let Some(meter) = &self.meter else {
            self.side = None;
            return;
        };
        let drawn: Vec<[f32; 2]> = head.iter().map(|&p| screen(s, editor(s).mirror(s, p))).collect();
        self.side = Some(side(self.side, heading(&drawn)));
        let key = (meter.layer, meter.width, meter.pair_gap);
        if self.impedance.as_ref().is_some_and(|(layer, width, gap, _)| (*layer, *width, *gap) == key) {
            return;
        }
        let impedance = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).and_then(|(_, board)| track_impedance(board, key.0, key.1, key.2));
        self.impedance = Some((key.0, key.1, key.2, impedance));
    }

    fn impedance(&self) -> Option<&TrackImpedance> {
        self.impedance.as_ref().and_then(|(.., impedance)| impedance.as_ref())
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

fn side(held: Option<[f32; 2]>, heading: [f32; 2]) -> [f32; 2] {
    let length = heading[0].hypot(heading[1]);
    if length <= f32::EPSILON {
        return held.unwrap_or(SIDES[0]);
    }
    let cost = |side: [f32; 2]| {
        let facing = (side[0] * heading[0] + side[1] * heading[1]) / (length * std::f32::consts::SQRT_2);
        match facing {
            f if f > 0.0 => 1.5 * f - BEHIND,
            f if f < BEHIND => 2.0 * (BEHIND - f),
            f => f - BEHIND,
        }
    };
    let best = SIDES.into_iter().min_by(|a, b| cost(*a).total_cmp(&cost(*b))).unwrap_or(SIDES[0]);
    held.filter(|&held| cost(held) <= cost(best) + STAY).unwrap_or(best)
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
    pub skew: Option<String>,
}

pub fn lines(s: &State, hud: &Hud) -> Option<Lines> {
    let meter = hud.meter.as_ref()?;
    let board = &s.engine.as_ref()?.design().board.as_ref()?.1;
    let units = measure::units(s);
    let length = |nm: f64| measure::dimension_label("", nm, units, true);
    let size = match meter.pair_gap {
        None => format!("{} wide", length(f64::from(meter.width))),
        Some(gap) => format!("{} / {} gap", measure::dimension_label("", f64::from(meter.width), units, false), length(f64::from(gap))),
    };
    let impedance = hud.impedance().map(|z| {
        let kind = if meter.pair_gap.is_some() { " diff" } else { "" };
        format!("\u{2248} {:.0} \u{3a9}{kind}", z.ohms)
    });
    let model = match hud.impedance() {
        Some(z) => {
            let name = match z.model {
                LineModel::Microstrip => "Microstrip over",
                LineModel::Stripline => "Stripline between",
            };
            let planes: Vec<String> = z.references.iter().map(|&layer| board.layer_name(layer).to_string()).collect();
            let assumed = if z.stackup_from_board { "" } else { ", default stackup" };
            format!("{name} {}{assumed}", planes.join(" and "))
        }
        None => "No reference layer for impedance".to_owned(),
    };
    Some(Lines {
        layer: board.layer_name(meter.layer).to_string(),
        length: length(meter.length as f64),
        size,
        impedance,
        model,
        skew: meter.skew.map(|skew| format!("skew {}", length(skew.abs() as f64))),
    })
}

pub fn card(s: &State, hud: &Hud, cursor: V2) -> Option<El> {
    let lines = lines(s, hud)?;
    let meter = hud.meter.as_ref()?;
    let c = &s.theme.c;
    let hint = super::hint::shown(s);
    let height = if lines.skew.is_some() { 86.0 } else { 68.0 } + if hint.is_some() { 24.0 } else { 0.0 };
    let at = screen(s, editor(s).mirror(s, cursor));
    let viewport = super::canvas(s).viewport().map(|v| v as f32);
    let side = hud.side.unwrap_or(SIDES[0]);
    let axis = |axis: usize, extent: f32| {
        let place = |forward: bool| if forward { at[axis] + OFFSET } else { at[axis] - OFFSET - extent };
        let fits = |p: f32| p >= EDGE && p + extent <= viewport[axis] - EDGE;
        let wanted = place(side[axis] > 0.0);
        let other = place(side[axis] <= 0.0);
        (if fits(wanted) || !fits(other) { wanted } else { other }).clamp(EDGE, (viewport[axis] - extent - EDGE).max(EDGE))
    };
    let (x, y) = (axis(0, WIDTH), axis(1, height));
    let swatch = el().w(8.0).h(8.0).radius(radius::MARK).fill(s.layer_color(LayerId(meter.layer.0 as u8))).a11y_hidden();
    let between = |left: El, right: El| row().items_center().justify_between().gap(8.0).child(left).child(right);
    let head = between(
        row().items_center().gap(6.0).min_w(0.0).child(swatch).child(text(lines.layer).font(ty::LABEL_STRONG).color(c.ink).truncate()),
        el().child(text(lines.length).font(ty::LABEL_STRONG.features("'tnum' 1")).color(c.ink)),
    );
    let size = el().min_w(0.0).child(text(lines.size).font(ty::FIGURE).color(c.ink_muted).truncate());
    let impedance = el().child(text(lines.impedance.unwrap_or_default()).font(ty::FIGURE).color(c.ink));
    let mut body = col().gap(2.0).child(head);
    body = match lines.skew {
        Some(skew) => body.child(size).child(between(el().child(text(skew).font(ty::FIGURE).color(c.ink_muted)), impedance)),
        None => body.child(between(size, impedance)),
    };
    body = body.child(text(lines.model).font(ty::MICRO).color(c.ink_muted).truncate());
    if let Some(hint) = hint {
        body = body.child(el().h(1.0).my(3.0).fill(c.rule).a11y_hidden()).child(text(hint).font(ty::LABEL).color(c.ink).truncate());
    }
    let placed = surface(c).key("route-hud").pin(Some(x), Some(y), None, None).w(WIDTH).px(10.0).py(7.0);
    Some(placed.transition(motion::at_once()).instant_changes().child(body))
}

#[cfg(test)]
#[path = "route_hud_tests.rs"]
mod tests;
