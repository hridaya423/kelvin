// Port of KiCad 10.0.8 eeschema/sim/sim_plot_tab.cpp (SIM_PLOT_TAB: the axes, a logarithmic frequency axis, a second y axis for a second unit, the grid) in Kelvin's look.

use rune::{Color, El, LineCap, Shape, canvas, el, oklch, row, text};

use super::{Run, Trace};
use crate::theme::{Colors, text as ty};

pub const LEFT: f32 = 62.0;
pub const RIGHT: f32 = 62.0;
const TOP: f32 = 10.0;
const BOTTOM: f32 = 30.0;
const MAX_POINTS: usize = 3000;
const TICKS: usize = 6;
const HUES: [f32; 8] = [250.0, 45.0, 150.0, 320.0, 95.0, 200.0, 20.0, 285.0];

pub fn trace_color(index: usize) -> Color {
    oklch(0.76, 0.13, HUES[index % HUES.len()])
}

#[derive(Clone, Copy, Debug)]
struct Axis {
    lo: f64,
    hi: f64,
    log: bool,
}

impl Axis {
    fn fit(values: impl Iterator<Item = f64> + Clone, log: bool) -> Axis {
        let usable = |v: &f64| v.is_finite() && (!log || *v > 0.0);
        let lo = values.clone().filter(usable).fold(f64::INFINITY, f64::min);
        let hi = values.filter(usable).fold(f64::NEG_INFINITY, f64::max);
        if !lo.is_finite() || !hi.is_finite() {
            return Axis { lo: if log { 1.0 } else { 0.0 }, hi: if log { 10.0 } else { 1.0 }, log };
        }
        if log {
            let (lo, hi) = (lo.log10().floor(), hi.log10().ceil());
            return Axis { lo: 10f64.powf(lo), hi: 10f64.powf(if hi > lo { hi } else { lo + 1.0 }), log };
        }
        if hi - lo < f64::EPSILON * hi.abs().max(1.0) {
            return Axis { lo: lo - 0.5, hi: hi + 0.5, log };
        }
        let ticks = nice_ticks(lo, hi);
        Axis { lo: ticks.first().copied().unwrap_or(lo).min(lo), hi: ticks.last().copied().unwrap_or(hi).max(hi), log }
    }

    fn at(self, v: f64) -> f32 {
        let (lo, hi, v) = if self.log { (self.lo.log10(), self.hi.log10(), v.max(f64::MIN_POSITIVE).log10()) } else { (self.lo, self.hi, v) };
        ((v - lo) / (hi - lo)) as f32
    }

    fn ticks(self) -> Vec<f64> {
        if !self.log {
            return nice_ticks(self.lo, self.hi);
        }
        let (first, last) = (self.lo.log10().round() as i32, self.hi.log10().round() as i32);
        let stride = ((last - first) as usize).div_ceil(8).max(1);
        (first..=last).step_by(stride).map(|k| 10f64.powi(k)).collect()
    }
}

fn nice_ticks(lo: f64, hi: f64) -> Vec<f64> {
    let span = hi - lo;
    if span <= 0.0 || !span.is_finite() {
        return vec![lo];
    }
    let raw = span / TICKS as f64;
    let magnitude = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * magnitude).find(|step| *step >= raw).unwrap_or(10.0 * magnitude);
    let first = (lo / step).ceil() as i64;
    let last = (hi / step).floor() as i64;
    (first..=last).map(|k| k as f64 * step).collect()
}

pub fn engineering(v: f64) -> String {
    const PREFIXES: [&str; 9] = ["f", "p", "n", "\u{b5}", "m", "", "k", "M", "G"];
    if v == 0.0 || !v.is_finite() {
        return "0".to_owned();
    }
    let exponent = ((v.abs().log10() / 3.0).floor() as i32).clamp(-5, 3);
    let scaled = v / 10f64.powi(3 * exponent);
    let digits = if scaled.abs() >= 100.0 { 0 } else if scaled.abs() >= 10.0 { 1 } else { 2 };
    let number = format!("{scaled:.digits$}");
    let number = if number.contains('.') { number.trim_end_matches('0').trim_end_matches('.').to_owned() } else { number };
    format!("{number}{}", PREFIXES[(exponent + 5) as usize])
}

fn decimated(trace: &Trace) -> impl Iterator<Item = (f64, f64)> + '_ {
    let stride = trace.x.len().div_ceil(MAX_POINTS).max(1);
    trace.x.iter().zip(&trace.y).step_by(stride).map(|(x, y)| (*x, *y))
}

pub fn unit_label(unit: &str) -> &str {
    if unit.is_empty() { "" } else { unit }
}

fn place(label: String, c: &Colors, x: f32, y: f32, w: f32, right: bool) -> El {
    let face = text(label).font(ty::FIGURE).color(c.ink_muted);
    let holder = row().w(w).h(16.0).pin(Some(x), Some(y), None, None);
    if right { holder.justify_end().child(face) } else { holder.child(face) }
}

pub fn plot(c: &Colors, run: &Run, w: f32, h: f32) -> El {
    let (x0, y0, x1, y1) = (LEFT, TOP, w - RIGHT, h - BOTTOM);
    let (pw, ph) = (x1 - x0, y1 - y0);
    let units: Vec<&str> = run.traces.iter().map(|t| t.unit.as_str()).fold(Vec::new(), |mut seen, unit| {
        if !seen.contains(&unit) {
            seen.push(unit);
        }
        seen
    });
    let log_x = run.x_axis.to_lowercase().contains("freq");
    let x_axis = Axis::fit(run.traces.iter().flat_map(decimated).map(|(x, _)| x), log_x);
    let side = |index: usize| index.min(1);
    let y_axes: Vec<Axis> = (0..units.len().min(2))
        .map(|slot| Axis::fit(run.traces.iter().filter(|t| side(units.iter().position(|u| *u == t.unit).unwrap_or(0)) == slot).flat_map(decimated).map(|(_, y)| y), false))
        .collect();
    let mut shape = Shape::new().view_box(w, h);
    let corner = |u: f32, v: f32| [x0 + u * pw, y1 - v * ph];
    if let Some(axis) = y_axes.first() {
        for tick in axis.ticks() {
            let v = axis.at(tick);
            shape = shape.line(corner(0.0, v), corner(1.0, v), 1.0, LineCap::Butt, c.rule);
        }
    }
    for tick in x_axis.ticks() {
        let u = x_axis.at(tick);
        shape = shape.line(corner(u, 0.0), corner(u, 1.0), 1.0, LineCap::Butt, c.rule);
    }
    shape = shape.stroke_with(vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]], true, 1.0, LineCap::Butt, c.edge);
    let mut labels: Vec<El> = Vec::new();
    for (slot, axis) in y_axes.iter().enumerate() {
        let unit = units.iter().filter(|u| side(units.iter().position(|v| v == *u).unwrap_or(0)) == slot).copied().next().unwrap_or("");
        for tick in axis.ticks() {
            let y = y1 - axis.at(tick) * ph;
            let label = format!("{}{}", engineering(tick), if slot == 0 { "" } else { unit_label(unit) });
            labels.push(if slot == 0 { place(label, c, 0.0, y - 8.0, LEFT - 6.0, true) } else { place(label, c, x1 + 6.0, y - 8.0, RIGHT - 6.0, false) });
        }
    }
    for tick in x_axis.ticks() {
        let x = x0 + x_axis.at(tick) * pw;
        labels.push(place(engineering(tick), c, x - 30.0, y1 + 6.0, 60.0, false).justify_center());
    }
    for (index, trace) in run.traces.iter().enumerate() {
        let slot = side(units.iter().position(|u| *u == trace.unit).unwrap_or(0));
        let Some(y_axis) = y_axes.get(slot) else { continue };
        let points: Vec<[f32; 2]> = decimated(trace)
            .filter(|(x, y)| x.is_finite() && y.is_finite() && (!log_x || *x > 0.0))
            .map(|(x, y)| corner(x_axis.at(x).clamp(-0.05, 1.05), y_axis.at(y).clamp(-0.05, 1.05)))
            .collect();
        shape = shape.stroke_with(points, false, 1.5, LineCap::Round, trace_color(index));
    }
    el().w(w).h(h).child(canvas(shape).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))).children(labels)
}
