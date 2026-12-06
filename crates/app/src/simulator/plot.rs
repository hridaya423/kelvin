// Port of KiCad 10.0.8 eeschema/sim/sim_plot_tab.cpp (SIM_PLOT_TAB: the axes, a logarithmic frequency axis, a second y axis for a second unit, the grid) in Kelvin's look.

use rune::{Color, El, LineCap, Shape, canvas, col, el, row, text};

use super::{Run, Trace};
use crate::theme::{Colors, radius, text as ty};

const MAX_POINTS: usize = 3000;
const TICKS: usize = 6;
const DASH: [f32; 2] = [3.0, 4.0];
pub(super) const THIRD_AXIS_MARGIN: f32 = 160.0;
const THIRD_AXIS_OFFSET: f32 = 80.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Margins {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Default for Margins {
    fn default() -> Margins {
        Margins { top: 30.0, right: 70.0, bottom: 45.0, left: 70.0 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pub margins: Margins,
    pub dark: bool,
    pub docked: bool,
    pub legend: bool,
    pub dotted: bool,
    pub hide_grid: bool,
    pub fixed: [Option<(f64, f64)>; 3],
    pub view_x: Option<(f64, f64)>,
    pub view_y: [Option<(f64, f64)>; 3],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ZoomView {
    pub view_x: Option<(f64, f64)>,
    pub view_y: [Option<(f64, f64)>; 3],
}

impl Look {
    pub fn zoom_view(&self) -> ZoomView {
        ZoomView { view_x: self.view_x, view_y: self.view_y }
    }
}

pub fn trace_color(index: usize) -> Color {
    crate::theme::plot::trace(index)
}

pub fn shown_color(c: &Colors, dark_well: bool, index: usize) -> Color {
    if c.appearance == crate::theme::Appearance::Porcelain && !dark_well { crate::theme::plot::trace_on_light_ground(index) } else { trace_color(index) }
}

pub fn trace_hex(index: usize) -> String {
    let c = trace_color(index);
    let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", byte(c.r), byte(c.g), byte(c.b))
}

#[derive(Clone, Copy, Debug)]
pub struct Axis {
    lo: f64,
    hi: f64,
    log: bool,
}

impl Axis {
    fn fit(values: Vec<f64>, log: bool) -> Axis {
        let usable = |v: &f64| v.is_finite() && (!log || *v > 0.0);
        let lo = values.iter().copied().filter(usable).fold(f64::INFINITY, f64::min);
        let hi = values.iter().copied().filter(usable).fold(f64::NEG_INFINITY, f64::max);
        if !lo.is_finite() || !hi.is_finite() {
            return Axis { lo: if log { 1.0 } else { 0.0 }, hi: if log { 10.0 } else { 1.0 }, log };
        }
        if log {
            return if hi > lo { Axis { lo, hi, log } } else { Axis { lo: lo / 10.0, hi: hi * 10.0, log } };
        }
        if hi - lo < f64::EPSILON * hi.abs().max(1.0) {
            return Axis { lo: lo - 0.5, hi: hi + 0.5, log };
        }
        let step = nice_step(hi - lo);
        Axis { lo: (lo / step).floor() * step, hi: (hi / step).ceil() * step, log }
    }

    fn at(self, v: f64) -> f32 {
        let (lo, hi, v) = if self.log { (self.lo.log10(), self.hi.log10(), v.max(f64::MIN_POSITIVE).log10()) } else { (self.lo, self.hi, v) };
        ((v - lo) / (hi - lo)) as f32
    }

    fn ticks(self) -> Vec<f64> {
        if !self.log {
            return nice_ticks(self.lo, self.hi);
        }
        let (first, last) = ((self.lo.log10() - 1e-9).ceil() as i32, (self.hi.log10() + 1e-9).floor() as i32);
        let stride = (last - first).max(0).div_euclid(8) as usize + 1;
        (first..=last).step_by(stride).map(|k| 10f64.powi(k)).collect()
    }
}

fn nice_step(span: f64) -> f64 {
    let raw = span / TICKS as f64;
    let magnitude = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * magnitude).find(|step| *step >= raw).unwrap_or(10.0 * magnitude)
}

fn nice_ticks(lo: f64, hi: f64) -> Vec<f64> {
    let span = hi - lo;
    if span <= 0.0 || !span.is_finite() {
        return vec![lo];
    }
    let step = nice_step(span);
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

pub(super) fn dashed(points: &[[f32; 2]]) -> Vec<Vec<[f32; 2]>> {
    let [on, off] = DASH;
    let mut pieces = Vec::new();
    let mut current: Vec<[f32; 2]> = points.first().copied().into_iter().collect();
    let (mut drawing, mut left) = (true, on);
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = (dx * dx + dy * dy).sqrt();
        let mut at = 0.0;
        while length - at > left {
            at += left;
            current.push([a[0] + dx * at / length, a[1] + dy * at / length]);
            if drawing {
                pieces.push(std::mem::take(&mut current));
            }
            drawing = !drawing;
            left = if drawing { on } else { off };
        }
        left -= length - at;
        if drawing {
            current.push(b);
        }
    }
    if drawing && current.len() > 1 {
        pieces.push(current);
    }
    pieces
}

fn legend(c: &Colors, dark: bool, run: &Run, top: f32, right: f32) -> El {
    let width = run.traces.iter().map(|t| t.name().chars().count()).max().unwrap_or(0) as f32 * 7.0 + 44.0;
    let rows = run.traces.iter().enumerate().map(|(index, trace)| {
        let swatch = el().w(16.0).h(3.0).radius(radius::FULL).fill(shown_color(c, dark, index));
        row().h(18.0).gap(8.0).items_center().child(swatch).child(text(trace.name()).font(ty::FIGURE).color(c.ink))
    });
    col().w(width).px(8.0).py(4.0).fill(c.raised).radius(radius::TIP).border(0.5, c.edge).pin(None, Some(top), Some(right), None).children(rows)
}

fn clip_segment(from: [f32; 2], to: [f32; 2]) -> Option<([f32; 2], [f32; 2])> {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let (mut enter, mut leave) = (0.0f32, 1.0f32);
    for (p, q) in [(-dx, from[0]), (dx, 1.0 - from[0]), (-dy, from[1]), (dy, 1.0 - from[1])] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
            continue;
        }
        let t = q / p;
        if p < 0.0 { enter = enter.max(t) } else { leave = leave.min(t) }
    }
    (enter <= leave).then(|| ([from[0] + enter * dx, from[1] + enter * dy], [from[0] + leave * dx, from[1] + leave * dy]))
}

fn clipped(points: &[[f32; 2]]) -> Vec<Vec<[f32; 2]>> {
    let mut pieces: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut open = false;
    for pair in points.windows(2) {
        let Some((a, b)) = clip_segment(pair[0], pair[1]) else {
            open = false;
            continue;
        };
        match pieces.last_mut().filter(|_| open && a == pair[0]) {
            Some(piece) => piece.push(b),
            None => pieces.push(vec![a, b]),
        }
        open = b == pair[1];
    }
    pieces
}

pub fn x_axis_of(run: &Run, look: Look) -> Axis {
    let log = run.x_axis.to_lowercase().contains("freq");
    look.view_x.map_or_else(|| Axis::fit(run.traces.iter().flat_map(decimated).map(|(x, _)| x).collect(), log), |(lo, hi)| Axis { lo, hi, log })
}

pub fn axes(run: &Run, look: Look) -> (Axis, [Option<Axis>; 3]) {
    let y_axes = [0, 1, 2].map(|slot| {
        let values: Vec<f64> = run.traces.iter().filter(|t| t.axis == slot).flat_map(decimated).map(|(_, y)| y).collect();
        (!values.is_empty()).then(|| look.fixed[slot].or(look.view_y[slot]).map_or_else(|| Axis::fit(values, false), |(lo, hi)| Axis { lo, hi, log: false }))
    });
    (x_axis_of(run, look), y_axes)
}

impl Axis {
    pub fn zoomed(self, at: f64, factor: f64) -> (f64, f64) {
        let (lo, hi) = if self.log { (self.lo.log10(), self.hi.log10()) } else { (self.lo, self.hi) };
        let span = (hi - lo) / factor;
        let start = lo + at * (hi - lo) - at * span;
        if self.log { (10f64.powf(start), 10f64.powf(start + span)) } else { (start, start + span) }
    }

    pub fn panned(self, fraction: f64) -> (f64, f64) {
        let (lo, hi) = if self.log { (self.lo.log10(), self.hi.log10()) } else { (self.lo, self.hi) };
        let shift = fraction * (hi - lo);
        if self.log { (10f64.powf(lo + shift), 10f64.powf(hi + shift)) } else { (lo + shift, hi + shift) }
    }
}

impl Axis {
    pub fn at_pixel(self, margins: Margins, w: f32, px: f32) -> f64 {
        self.at_fraction(f64::from(((px - margins.left) / (w - margins.left - margins.right)).clamp(0.0, 1.0)))
    }

    pub fn at_fraction(self, u: f64) -> f64 {
        if self.log { 10f64.powf(self.lo.log10() + u * (self.hi.log10() - self.lo.log10())) } else { self.lo + u * (self.hi - self.lo) }
    }
}

pub fn value_at(trace: &Trace, x: f64) -> Option<f64> {
    trace.x.windows(2).zip(trace.y.windows(2)).find_map(|(xs, ys)| {
        let (low, high) = (xs[0].min(xs[1]), xs[0].max(xs[1]));
        (x >= low && x <= high && xs[0] != xs[1]).then(|| ys[0] + (ys[1] - ys[0]) * (x - xs[0]) / (xs[1] - xs[0]))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Right,
    Center,
}

pub struct Stroke {
    pub points: Vec<[f32; 2]>,
    pub closed: bool,
    pub width: f32,
    pub cap: LineCap,
    pub color: Color,
}

pub struct Label {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub align: Align,
}

pub struct Drawing {
    pub well: Option<[f32; 4]>,
    pub strokes: Vec<Stroke>,
    pub labels: Vec<Label>,
}

pub fn drawing(c: &Colors, run: &Run, look: Look, cursors: &[Option<f64>], w: f32, h: f32) -> Drawing {
    let Margins { top, mut right, bottom, left } = look.margins;
    let (x_axis, y_axes) = axes(run, look);
    if y_axes[2].is_some() {
        right = right.max(THIRD_AXIS_MARGIN);
    }
    let (x0, y0, x1, y1) = (left, top, w - right, h - bottom);
    let (pw, ph) = (x1 - x0, y1 - y0);
    let log_x = run.x_axis.to_lowercase().contains("freq");
    let (grid, frame) = if look.dark { (crate::theme::plot::dark_grid(), crate::theme::plot::dark_frame()) } else { (c.rule, c.edge) };
    let corner = |u: f32, v: f32| [x0 + u * pw, y1 - v * ph];
    let line = |from: [f32; 2], to: [f32; 2], color: Color| Stroke { points: vec![from, to], closed: false, width: 1.0, cap: LineCap::Butt, color };
    let mut strokes = Vec::new();
    if let Some(axis) = y_axes[0].or(y_axes[1]).filter(|_| !look.hide_grid) {
        for tick in axis.ticks() {
            let v = axis.at(tick);
            strokes.push(line(corner(0.0, v), corner(1.0, v), grid));
        }
    }
    for tick in x_axis.ticks().into_iter().filter(|_| !look.hide_grid) {
        let u = x_axis.at(tick);
        strokes.push(line(corner(u, 0.0), corner(u, 1.0), grid));
    }
    strokes.push(Stroke { points: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]], closed: true, width: 1.0, cap: LineCap::Butt, color: frame });
    let mut labels: Vec<Label> = Vec::new();
    let mut label = |text: String, x: f32, y: f32, w: f32, align: Align| labels.push(Label { text, x, y, w, align });
    for (slot, axis) in y_axes.iter().enumerate() {
        let Some(axis) = axis else { continue };
        for tick in axis.ticks() {
            let y = y1 - axis.at(tick) * ph;
            let text = engineering(tick);
            match slot {
                0 => label(text, 0.0, y - 8.0, left - 6.0, Align::Right),
                1 => label(text, x1 + 6.0, y - 8.0, right - 6.0, Align::Left),
                _ => label(text, x1 + THIRD_AXIS_OFFSET + 6.0, y - 8.0, right - THIRD_AXIS_OFFSET - 6.0, Align::Left),
            }
        }
        let title = run.titles.y[slot].clone();
        match slot {
            0 => label(title, 0.0, 0.0, left + 120.0, Align::Left),
            1 if y_axes[2].is_some() => label(title, x1 - 120.0, 0.0, 120.0 + THIRD_AXIS_OFFSET, Align::Right),
            1 => label(title, x1 - 120.0, 0.0, 120.0 + right, Align::Right),
            _ => label(title, x1 + THIRD_AXIS_OFFSET, 0.0, right - THIRD_AXIS_OFFSET, Align::Right),
        }
    }
    for tick in x_axis.ticks() {
        let x = x0 + x_axis.at(tick) * pw;
        label(engineering(tick), x - 30.0, y1 + 6.0, 60.0, Align::Center);
    }
    label(run.titles.x.clone(), x0, y1 + 24.0, pw, Align::Center);
    for (index, trace) in run.traces.iter().enumerate() {
        let Some(y_axis) = y_axes[trace.axis.min(2)] else { continue };
        let unit: Vec<[f32; 2]> = decimated(trace).filter(|(x, y)| x.is_finite() && y.is_finite() && (!log_x || *x > 0.0)).map(|(x, y)| [x_axis.at(x), y_axis.at(y)]).collect();
        let color = shown_color(c, look.dark, index);
        for piece in clipped(&unit) {
            let points: Vec<[f32; 2]> = piece.into_iter().map(|[u, v]| corner(u, v)).collect();
            let pieces = if look.dotted && trace.axis == 1 { dashed(&points) } else { vec![points] };
            for points in pieces {
                strokes.push(Stroke { points, closed: false, width: 1.5, cap: LineCap::Round, color });
            }
        }
    }
    for (number, at) in cursors.iter().enumerate().filter_map(|(number, at)| Some((number, (*at)?))) {
        let u = x_axis.at(at);
        if (0.0..=1.0).contains(&u) {
            strokes.push(line(corner(u, 0.0), corner(u, 1.0), frame));
            label((number + 1).to_string(), x0 + u * pw + 3.0, y0 + 2.0, 12.0, Align::Left);
        }
    }
    Drawing { well: look.dark.then_some([x0, y0, x1, y1]), strokes, labels }
}

pub fn plot(c: &Colors, run: &Run, look: Look, cursors: &[Option<f64>], w: f32, h: f32) -> El {
    let Drawing { well, strokes, labels } = drawing(c, run, look, cursors, w, h);
    let mut shape = Shape::new().view_box(w, h);
    for stroke in strokes {
        shape = shape.stroke_with(stroke.points, stroke.closed, stroke.width, stroke.cap, stroke.color);
    }
    let labels = labels.into_iter().map(|label| {
        let face = text(label.text).font(ty::FIGURE).color(c.ink_muted);
        let holder = row().w(label.w).h(16.0).pin(Some(label.x), Some(label.y), None, None);
        match label.align {
            Align::Left => holder.child(face),
            Align::Right => holder.justify_end().child(face),
            Align::Center => holder.child(face).justify_center(),
        }
    });
    let well = well.map(|[x0, y0, x1, y1]| el().pin(Some(x0), Some(y0), Some(w - x1), Some(h - y1)).fill(crate::theme::plot::well()));
    let key = look.legend.then(|| legend(c, look.dark, run, look.margins.top + 8.0, look.margins.right + 8.0));
    el().w(w).h(h).children(well).child(canvas(shape).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))).children(labels).children(key)
}

#[cfg(test)]
mod tests {
    use super::{Axis, Trace, value_at};

    #[test]
    fn a_logarithmic_axis_ends_on_the_data_and_ticks_the_decades_inside_it() {
        let axis = Axis::fit(vec![1.0, 10.0, 1.0e6], true);
        assert_eq!((axis.lo, axis.hi), (1.0, 1.0e6));
        assert_eq!(axis.ticks().last(), Some(&1.0e6));
        let partial = Axis::fit(vec![3.0, 4.5e5], true);
        assert_eq!(partial.ticks(), vec![10.0, 100.0, 1.0e3, 1.0e4, 1.0e5]);
    }

    #[test]
    fn a_trace_is_cut_at_the_frame_and_keeps_its_slope() {
        let pieces = super::clipped(&[[-1.0, 0.0], [0.5, 0.5], [2.0, 1.0], [2.0, 3.0], [0.25, 0.25]]);
        assert_eq!(pieces.len(), 2);
        assert!(pieces[0][0][0] == 0.0 && (pieces[0][0][1] - 1.0 / 3.0).abs() < 1e-6);
        assert_eq!(pieces[0].len(), 3);
        assert!(pieces[0][2][0] == 1.0 && (pieces[0][2][1] - 2.0 / 3.0).abs() < 1e-6);
        assert!((pieces[1][0][1] - 1.0).abs() < 1e-6 && pieces[1].last() == Some(&[0.25, 0.25]));
    }

    #[test]
    fn a_cursor_reads_a_trace_by_linear_interpolation_and_a_pixel_by_the_axis() {
        let trace = Trace { signal: "V(a)".into(), run: String::new(), axis: 0, x: vec![0.0, 1.0, 3.0], y: vec![0.0, 2.0, 6.0] };
        assert_eq!(value_at(&trace, 0.5), Some(1.0));
        assert_eq!(value_at(&trace, 2.0), Some(4.0));
        assert_eq!(value_at(&trace, 4.0), None);
        let log = Axis::fit(vec![10.0, 1.0e4], true);
        assert!((log.at_pixel(super::Margins::default(), 500.0, 70.0 + (500.0 - 70.0 - 70.0) / 3.0) / 100.0 - 1.0).abs() < 1e-4);
    }
}
