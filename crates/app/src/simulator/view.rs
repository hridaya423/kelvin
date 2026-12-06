// Port of KiCad 10.0.8 eeschema/sim/simulator_frame_base.cpp: the simulator frame in Kelvin's look.

use std::borrow::Cow;

use rune::{Cursor, Drag, El, GrowthSpec, Key, KeyEvent, Phase, ScrollSpec, Tx, WheelEvent, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, TextInput};

use super::analysis_view;
use crate::shell::keymap::Action;
use super::tuner::{ESeries, TunerField};
use super::plot::{self, plot, shown_color};
use kelvin_engine::sim::spice_value::{PFX_NONE, SpiceValue, SpiceValueFormat};

use super::{Bottom, NOT_FOUND, Panel, Run, Simulator, TITLE, Trace, Tuner, default_cursor_format, format, format_slot, sim};
use crate::shell::State;
use crate::shell::chrome::{caps, surface};
use crate::theme::{Colors, motion, radius, space, text as ty};

const WIDTH: f32 = 1180.0;
const HEIGHT: f32 = 720.0;
const HEADER_H: f32 = space::DIALOG_HEADER_H;
const FOOTER_H: f32 = space::DIALOG_FOOTER_H;
const TOOLBAR_H: f32 = 52.0;
const SIDE_W: f32 = 240.0;
pub const DOCK_W: f32 = 520.0;
const DOCK_PLOT_MAX: f32 = 240.0;
const DOCK_PLOT_MIN: f32 = 170.0;
const DOCK_CONSOLE_FROM: f32 = 620.0;
const DOCK_BOTTOM_MIN: f32 = 64.0;
const DOCK_BOTTOM_MAX: f32 = 240.0;
const DOCK_SIGNALS_MIN: f32 = 152.0;
const TABS_H: f32 = 28.0;
const STRIP_H: f32 = 32.0;
const LINE_H: f32 = ROW_H - 8.0;
const POINT_H: f32 = ROW_H - 4.0;
const BOTTOM_H: f32 = 170.0;
const VIEW_H: f32 = 32.0;
const EXPORT_H: f32 = 28.0;
const ROW_H: f32 = 24.0;

const LIBRARY_HINT: &str = if cfg!(windows) {
    "Path of the ngspice library, such as C:/Spice64/bin/ngspice.dll"
} else if cfg!(target_os = "macos") {
    "Path of the ngspice library, such as /opt/homebrew/lib/libngspice.dylib"
} else {
    "Path of the ngspice library, such as /usr/lib/x86_64-linux-gnu/libngspice.so.0"
};

fn bottom_lines(s: &State) -> &[String] {
    let Some(simulator) = s.simulator.as_ref() else { return &[] };
    let Some(run) = simulator.run.as_ref() else { return &[] };
    match simulator.bottom {
        Bottom::Console => &run.log,
        Bottom::Netlist => &run.netlist,
        Bottom::Cursors | Bottom::Measurements | Bottom::UserSignals => &[],
    }
}

fn line_key(s: &State, i: usize) -> Cow<'_, str> {
    let tab = s.simulator.as_ref().map_or(0, |simulator| simulator.bottom as usize);
    Cow::Owned(format!("sim-line-{tab}-{i}"))
}

fn line_row(s: &State, i: usize) -> El {
    let c = &s.theme.c;
    let line = bottom_lines(s).get(i).cloned().unwrap_or_default();
    row().h(ROW_H - 8.0).px(8.0).items_center().child(text(line).font(ty::FIGURE).color(c.ink_muted).truncate())
}

const SWEEP_SWATCH_W: f32 = 16.0;

fn signal_row(c: &Colors, dark: bool, run: &Run, chosen: &[String], selected: &[String], signal: &str) -> El {
    let at = chosen.iter().position(|name| name == signal);
    let drawn = at.is_some();
    let sweeps: Vec<usize> = run.traces.iter().enumerate().filter(|(_, trace)| trace.signal == signal).map(|(index, _)| index).collect();
    let swatch = match (at, sweeps.as_slice()) {
        (Some(_), [_, _, ..]) => row().w(SWEEP_SWATCH_W).h(10.0).children(sweeps.iter().map(|&index| el().w(SWEEP_SWATCH_W / sweeps.len() as f32).h(10.0).fill(shown_color(c, dark, index)))),
        _ => el().w(10.0).h(10.0).radius(radius::FULL).fill(at.map_or(c.rule, |at| shown_color(c, dark, sweeps.first().copied().unwrap_or(at)))),
    };
    let (name, menu_name) = (signal.to_owned(), signal.to_owned());
    let selected_row = selected.iter().any(|name| name == signal);
    let line = row().key(format!("sim-signal-{signal}"))
        .h(ROW_H)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .cursor(Cursor::Pointer)
        .hover(c.hover).press(c.pressed)
        .motion(motion::FAST)
        .role("button")
        .label(format!("{} {signal}", if drawn { "Remove" } else { "Plot" }))
        .on_press_tx(move |s: &mut State, tx| s.simulator_signal_press(&name, tx.mods()))
        .on_secondary_press(move |s: &mut State, at, _| s.simulator_signal_menu(&menu_name, [at.x, at.y]))
        .child(swatch)
        .child(text(signal.to_owned()).font(if drawn { ty::LABEL_STRONG } else { ty::LABEL }).color(if drawn { c.ink } else { c.ink_muted }).truncate().min_w(0.0).shrink());
    if selected_row { line.fill(c.active) } else { line }
}

fn signals(s: &State, c: &Colors, w: f32, bordered: bool, rows: Option<usize>) -> El {
    let Some(simulator) = s.simulator.as_ref() else { return el() };
    let head = row().h(32.0).px(16.0).items_center().child(text("Signals").font(ty::LABEL_STRONG).color(c.ink));
    let body = match simulator.run.as_ref() {
        Some(run) if !run.signals.is_empty() => col().px(8.0).gap(0.0).children(run.signals.iter().map(|signal| signal_row(c, simulator.look.dark, run, &simulator.chosen, &simulator.selected_signals, signal))),
        Some(run) if !run.points.is_empty() => col().px(16.0).child(text("An operating point has no trace to plot. Its values are in the plot area and on the schematic.").font(ty::LABEL).color(c.ink_muted).wrap()),
        Some(_) => col().px(16.0).child(text("This analysis offers no signal.").font(ty::LABEL).color(c.ink_muted).wrap()),
        None => col().px(16.0).child(text("Run the simulation to list its signals.").font(ty::LABEL).color(c.ink_muted).wrap()),
    };
    let list = col().min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(body);
    let list = match rows {
        Some(rows) => list.h(rows as f32 * ROW_H),
        None => list.grow(1.0),
    };
    col().w(w).shrink().border_sides([0.0, 0.0, 0.0, if bordered { 0.5 } else { 0.0 }], c.rule).child(head).child(list)
}

fn toolbar(s: &State, c: &Colors, compact: bool) -> El {
    let Some(simulator) = s.simulator.as_ref() else { return el() };
    let k = &simulator.kit;
    let command = TextInput::new(&simulator.command)
        .width(None)
        .label("Simulation command")
        .placeholder("Simulation command, such as .tran 1u 10m; empty runs the schematic's directive")
        .on_edit(|s: &mut State| &mut sim(s).command)
        .on_key(|s: &mut State, ev: &KeyEvent, _: &mut Tx| {
            let enter = ev.key == Key::Enter;
            if enter {
                s.simulator_run();
            }
            enter
        })
        .build(k)
        .key("sim-command")
        .grow(1.0)
        .min_w(0.0);
    let command = if compact { command } else { command.autofocus() };
    let run = if simulator.running.is_some() {
        Button::new("Stop Simulation").variant(ButtonVariant::Danger).control_size(ControlSize::Regular).on_press(|s: &mut State| s.simulator_stop()).build(k).key("sim-stop")
    } else {
        Button::new("Run Simulation").variant(ButtonVariant::Submit).control_size(ControlSize::Regular).on_press(|s: &mut State| s.simulator_run()).build(k).key("sim-run")
    };
    let analysis = simulator.run.as_ref().filter(|_| !compact).map(|run| text(run.analysis.clone()).font(ty::LABEL).color(c.ink_muted));
    let edit = Button::new("Edit analysis").control_size(ControlSize::Regular).on_press(|s: &mut State| s.simulator_analysis_open(false)).build(k).key("sim-analysis-edit");
    row().h(TOOLBAR_H).px(16.0).gap(12.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.rule).child(command).children(analysis).child(edit).child(run)
}

fn analysis_tabs(s: &State, c: &Colors) -> El {
    let Some(simulator) = s.simulator.as_ref() else { return el() };
    let many = simulator.tabs.len() > 1;
    let tab = |at: usize| {
        let on = at == simulator.active;
        let name = if on { super::tabs::label(&simulator.command.text, simulator.run.as_ref(), at + 1) } else { super::tabs::label(&simulator.tabs[at].command, simulator.tabs[at].run.as_ref(), at + 1) };
        let label = text(name.clone()).font(if on { ty::LABEL_STRONG } else { ty::LABEL }).color(c.ink);
        let close = many.then(|| pill(c, &format!("tab-close-{at}"), "\u{d7}", false, move |s: &mut State| s.simulator_close_tab(at)).w(22.0).px(0.0).justify_center());
        row().key(format!("sim-tab-{at}"))
            .h(24.0)
            .pl(10.0)
            .pr(if many { 2.0 } else { 10.0 })
            .gap(2.0)
            .items_center()
            .radius(radius::ROW)
            .cursor(Cursor::Pointer)
            .hover(c.hover).press(c.pressed)
            .motion(motion::FAST)
            .role("tab")
            .label(format!("Analysis tab {name}"))
            .fill(if on { c.accent_wash } else { rune::Color::TRANSPARENT })
            .on_press_tx(move |s: &mut State, tx| {
            tx.instant();
            s.simulator_select_tab(at);
        })
            .child(label)
            .children(close)
    };
    row().h(STRIP_H)
        .px(12.0)
        .gap(4.0)
        .items_center()
        .border_sides([0.0, 0.0, 0.5, 0.0], c.rule)
        .children((0..simulator.tabs.len()).map(tab))
        .child(pill(c, "tab-new", "+", false, |s: &mut State| s.simulator_analysis_open(true)).w(24.0).px(0.0).justify_center())
        .child(spacer())
        .child(pill(c, "workbook-open", "Open workbook", false, |s: &mut State| s.simulator_open_workbook()))
        .child(pill(c, "workbook-save", "Save workbook", false, |s: &mut State| s.simulator_save_workbook()))
        .child(pill(c, "workbook-save-as", "Save as\u{2026}", false, |s: &mut State| s.run(Action::SimSaveWorkbookAs)))
}

fn tabs(s: &State, c: &Colors) -> El {
    let Some(simulator) = s.simulator.as_ref() else { return el() };
    let shown: Vec<Bottom> = [Bottom::Console, Bottom::Netlist, Bottom::Measurements, Bottom::UserSignals, Bottom::Cursors]
        .into_iter()
        .filter(|b| match b {
            Bottom::Cursors => simulator.cursors.iter().any(Option::is_some),
            _ => true,
        })
        .collect();
    row().h(28.0).px(12.0).gap(4.0).items_center().border_sides([0.5, 0.0, 0.0, 0.0], c.rule).children(shown.into_iter().map(|bottom| {
        let on = simulator.bottom == bottom;
        el().key(format!("sim-bottom-{}", bottom as usize))
            .h(22.0)
            .px(10.0)
            .items_center()
            .radius(radius::ROW)
            .cursor(Cursor::Pointer)
            .press(c.pressed)
            .fill(if on { c.accent_wash } else { rune::Color::TRANSPARENT })
            .on_press(move |s: &mut State| s.simulator_bottom(bottom))
            .child(text(bottom.label()).font(if on { ty::LABEL_STRONG } else { ty::LABEL }).color(c.ink))
    }))
}

fn point_rows(c: &Colors, points: &[(String, String)], h: f32) -> El {
    let rows = ((h / POINT_H).floor().max(1.0)) * POINT_H;
    col().h(rows).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(col().px(12.0).children(points.iter().map(|(signal, value)| {
        row().h(POINT_H).gap(12.0).items_center().child(text(signal.clone()).font(ty::FIGURE).color(c.ink).w(180.0).shrink()).child(text(value.clone()).font(ty::FIGURE).color(c.ink_muted))
    })))
}

fn unit_of(title: &str) -> &str {
    title.split_once('(').and_then(|(_, rest)| rest.split_once(')')).map_or("", |(unit, _)| unit)
}

pub(crate) struct CursorLine {
    pub(crate) label: String,
    pub(crate) value: String,
    format: Option<(usize, String)>,
}

fn shown(value: f64, format: &str, unit: &str) -> String {
    if value.is_nan() {
        return "--".to_owned();
    }
    let mut format = SpiceValueFormat::from_string(format);
    format.update_units(unit);
    SpiceValue::new(value, PFX_NONE).to_formatted_string(&format)
}

fn quantity_label(title: &str) -> String {
    title.split(" (").next().unwrap_or(title).to_owned()
}

struct Placed<'r> {
    number: usize,
    x: f64,
    trace: &'r Trace,
}

fn placed<'r>(run: &'r Run, cursors: &[Option<f64>], signals: &[Option<String>]) -> Vec<Placed<'r>> {
    cursors
        .iter()
        .enumerate()
        .filter_map(|(index, at)| {
            let signal = signals.get(index)?.as_ref()?;
            Some(Placed { number: index + 1, x: (*at)?, trace: run.traces.iter().find(|trace| &trace.signal == signal)? })
        })
        .collect()
}

pub(crate) fn updated_formats(run: &Run, cursors: &[Option<f64>], signals: &[Option<String>], formats: &[[String; 2]]) -> Vec<[String; 2]> {
    let mut updated = formats.to_vec();
    let x_unit = unit_of(&run.titles.x);
    let y_unit = |trace: &Trace| unit_of(&run.titles.y[trace.axis.min(2)]);
    let mut update = |slot: usize, units: [&str; 2]| {
        if let Some(format) = updated.get_mut(slot) {
            for axis in 0..2 {
                let mut parsed = SpiceValueFormat::from_string(&format[axis]);
                parsed.update_units(units[axis]);
                format[axis] = parsed.to_format_string();
            }
        }
    };
    let cursors = placed(run, cursors, signals);
    for cursor in &cursors {
        update(format_slot(cursor.number), [x_unit, y_unit(cursor.trace)]);
    }
    if let (Some(first), Some(second)) = (cursors.iter().find(|c| c.number == 1), cursors.iter().find(|c| c.number == 2))
        && y_unit(first.trace) == y_unit(second.trace)
    {
        update(2, [x_unit, y_unit(first.trace)]);
    }
    updated
}

pub(crate) fn cursor_rows(run: &Run, cursors: &[Option<f64>], signals: &[Option<String>], formats: &[[String; 2]]) -> Vec<CursorLine> {
    let mut rows = Vec::new();
    let x_unit = unit_of(&run.titles.x);
    let x_label = quantity_label(&run.titles.x);
    let y_unit = |trace: &Trace| unit_of(&run.titles.y[trace.axis.min(2)]);
    let y_label = |trace: &Trace| quantity_label(&run.titles.y[trace.axis.min(2)]);
    let format_of = |slot: usize, axis: usize| formats.get(slot).map_or_else(|| default_cursor_format()[axis].clone(), |slot| slot[axis].clone());
    let line = |label: String, value: String, axis: usize, kind: String| CursorLine { label, value, format: Some((axis, kind)) };
    let cursors = placed(run, cursors, signals);
    for cursor in &cursors {
        let slot = format_slot(cursor.number);
        rows.push(line(format!("Cursor {}", cursor.number), shown(cursor.x, &format_of(slot, 0), x_unit), 0, x_label.clone()));
        let value = plot::value_at(cursor.trace, cursor.x).map_or_else(|| "outside the data".to_owned(), |y| shown(y, &format_of(slot, 1), y_unit(cursor.trace)));
        rows.push(line(format!("  {}", cursor.trace.name()), value, 1, y_label(cursor.trace)));
    }
    if let (Some(first), Some(second)) = (cursors.iter().find(|c| c.number == 1), cursors.iter().find(|c| c.number == 2))
        && y_unit(first.trace) == y_unit(second.trace)
    {
        rows.push(line("Difference".to_owned(), shown(second.x - first.x, &format_of(2, 0), x_unit), 0, x_label));
        if let (Some(a), Some(b)) = (plot::value_at(first.trace, first.x), plot::value_at(second.trace, second.x)) {
            let (one, two) = (first.trace.name(), second.trace.name());
            let signal = if one == two { format!("{two}[2 - 1]") } else { format!("{two} - {one}") };
            rows.push(line(format!("  {signal}"), shown(b - a, &format_of(2, 1), y_unit(first.trace)), 1, y_label(first.trace)));
        }
    }
    rows
}

fn cursor_table(c: &Colors, lines: Vec<CursorLine>, h: f32) -> El {
    let rows = ((h / POINT_H).floor().max(1.0)) * POINT_H;
    col().h(rows).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(col().px(12.0).children(lines.into_iter().enumerate().map(|(at, line)| {
        let CursorLine { label, value, format } = line;
        let mut shown = row().key(format!("sim-cursor-row-{at}")).h(POINT_H).gap(12.0).items_center().child(text(label).font(ty::FIGURE).color(c.ink).w(180.0).shrink()).child(text(value).font(ty::FIGURE).color(c.ink_muted));
        if let Some((axis, kind)) = format {
            shown = shown.on_secondary_press(move |s: &mut State, point, _| s.simulator_cursor_menu(axis, &kind, [point.x, point.y]));
        }
        shown
    })))
}

const FUNCTIONS: [&str; 8] = ["MAX", "MIN", "PP", "AVG", "RMS", "MAX_AT", "MIN_AT", "INTEG"];
pub const SPICE_FUNCTIONS: [&str; 33] = [
    "sqrt(x)", "sin(x)", "cos(x)", "tan(x)", "sinh(x)", "cosh(x)", "tanh(x)", "asin(x)", "acos(x)", "atan(x)", "asinh(x)", "acosh(x)", "atanh(x)", "arctan(x)", "exp(x)", "ln(x)", "log(x)", "abs(x)", "nint(x)", "int(x)", "floor(x)",
    "ceil(x)", "pow(x, y)", "pwr(x, y)", "min(x, y)", "max(x, y)", "sgn(x)", "ternary_fcn(x, y, z)", "gauss(nom, rvar, sigma)", "agauss(nom, avar, sigma)", "unif(nom, rvar)", "aunif(nom, avar)", "limit(nom, avar)",
];

fn format_form(s: &State, c: &Colors) -> El {
    let Some(simulator) = s.simulator.as_ref() else { return el() };
    let Some(form) = simulator.format_form.as_ref() else { return el() };
    let k = &simulator.kit;
    let digits = TextInput::new(&form.digits)
        .width(Some(56.0))
        .label("Significant digits")
        .on_edit(|s: &mut State| &mut sim(s).format_form.as_mut().expect("the form is open while it shows").digits)
        .on_key(|s: &mut State, ev: &KeyEvent, _: &mut Tx| {
            let enter = ev.key == Key::Enter;
            if enter {
                s.simulator_format_apply();
            }
            enter
        })
        .build(k)
        .key("sim-format-digits");
    let ranges = row().gap(2.0).children((0..format::RANGES.len()).map(|choice| {
        let label = format::choice_label(choice, &form.units);
        pill(c, &format!("range-{choice}"), &label, form.range == Some(choice), move |s: &mut State| s.simulator_format_range(choice))
    }));
    let buttons = row()
        .gap(8.0)
        .child(Button::new("Cancel").control_size(ControlSize::Regular).on_press(|s: &mut State| s.simulator_format_cancel()).build(k).key("sim-format-cancel"))
        .child(Button::new("OK").variant(ButtonVariant::Submit).control_size(ControlSize::Regular).on_press(|s: &mut State| s.simulator_format_apply()).build(k).key("sim-format-ok"));
    col().grow(1.0)
        .min_h(0.0)
        .px(12.0)
        .pt(6.0)
        .gap(6.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(text(s.simulator_format_title()).font(ty::LABEL_STRONG).color(c.ink))
        .child(row().gap(8.0).items_center().child(text("Significant digits:").font(ty::LABEL).color(c.ink_muted)).child(digits))
        .child(row().gap(8.0).items_center().child(text("Range:").font(ty::LABEL).color(c.ink_muted)).child(ranges))
        .child(buttons)
}

fn expression_panel(s: &State, c: &Colors, h: f32) -> El {
    let Some(simulator) = s.simulator.as_ref() else { return el() };
    if simulator.format_form.is_some() && simulator.bottom == Bottom::Measurements {
        return format_form(s, c);
    }
    let k = &simulator.kit;
    let measuring = simulator.bottom == Bottom::Measurements;
    let (edit, label, placeholder) = if measuring {
        (&simulator.measure_input, "Measurement", "A measurement, such as RMS V(/out)")
    } else {
        (&simulator.signal_input, "User-defined signal", "An expression, such as V(/out) / V(/in)")
    };
    let input = TextInput::new(edit)
        .width(None)
        .label(label)
        .placeholder(placeholder)
        .on_edit(move |s: &mut State| if measuring { &mut sim(s).measure_input } else { &mut sim(s).signal_input })
        .on_key(move |s: &mut State, ev: &KeyEvent, _: &mut Tx| {
            let enter = ev.key == Key::Enter;
            if enter {
                if measuring { s.simulator_add_measurement() } else { s.simulator_add_user_signal() }
            }
            enter
        })
        .build(k)
        .key(if measuring { "sim-measure-input" } else { "sim-signal-input" })
        .grow(1.0)
        .min_w(0.0);
    let editing = !measuring && simulator.editing_signal.is_some();
    let add = Button::new(if editing { "Update" } else { "Add" })
        .variant(ButtonVariant::Submit)
        .control_size(ControlSize::Regular)
        .on_press(move |s: &mut State| if measuring { s.simulator_add_measurement() } else { s.simulator_add_user_signal() })
        .build(k)
        .key(if measuring { "sim-measure-add" } else { "sim-signal-add" });
    let help = (!measuring).then(|| pill(c, "signal-help", "Syntax help", simulator.syntax_help, |s: &mut State| s.simulator_toggle_syntax_help()));
    let chips = measuring.then(|| row().px(12.0).gap(2.0).children(FUNCTIONS.map(|function| pill(c, &format!("function-{function}"), function, false, move |s: &mut State| s.simulator_suggest_measurement(function)))));
    let completions = if measuring { Vec::new() } else { super::complete::completions(&simulator.signal_input.text, simulator.run.as_ref().map_or(&[][..], |run| run.signals.as_slice())) };
    let completion_row = (!completions.is_empty()).then(|| {
        row().px(12.0).gap(2.0).children(completions.into_iter().enumerate().map(|(at, completion)| {
            pill(c, &format!("signal-complete-{at}"), &completion.label, false, move |s: &mut State| s.simulator_complete_signal(completion.start, &completion.insert))
        }))
    });
    let mut lines: Vec<El> = Vec::new();
    if measuring {
        for (at, measurement) in simulator.measurements.iter().enumerate() {
            let result = simulator.run.as_ref().and_then(|run| run.measured.iter().find(|(expr, _, _)| *expr == measurement.expr)).map_or("not run yet", |(_, text, _)| text.as_str());
            let format = pill(c, &format!("measure-format-{at}"), "Format", false, move |s: &mut State| s.simulator_format_open(at));
            lines.push(expression_row(c, &format!("measure-{at}"), &measurement.expr, result, Some(format), move |s: &mut State| s.simulator_remove_measurement(at)).on_secondary_press(move |s: &mut State, point, _| s.simulator_measurement_menu(at, [point.x, point.y])));
        }
        for (at, (signal, fundamental)) in simulator.fourier.iter().enumerate() {
            lines.push(expression_row(c, &format!("fourier-{at}"), &format!("Fourier {signal} at {fundamental}"), "in the Output panel", None, move |s: &mut State| s.simulator_remove_fourier(at)));
        }
    } else {
        for (at, expression) in simulator.user_signals.iter().enumerate() {
            let edit = pill(c, &format!("signal-edit-{at}"), "Edit", simulator.editing_signal == Some(at), move |s: &mut State| s.simulator_edit_user_signal(at));
            lines.push(expression_row(c, &format!("signal-{at}"), expression, "", Some(edit), move |s: &mut State| s.simulator_remove_user_signal(at)));
        }
    }
    if !measuring && simulator.syntax_help {
        lines.clear();
        lines.push(row().h(ROW_H).px(12.0).items_center().child(text("SPICE functions:").font(ty::LABEL_STRONG).color(c.ink)));
        lines.extend(SPICE_FUNCTIONS.iter().map(|function| row().key(format!("sim-help-{function}")).h(ROW_H - 6.0).px(24.0).items_center().child(text((*function).to_owned()).font(ty::FIGURE).color(c.ink))));
    }
    let empty = lines.is_empty().then(|| row().h(ROW_H).px(12.0).items_center().child(text(if measuring { "A measurement shows its value here after each run." } else { "A user-defined signal is plotted with the other signals." }).font(ty::LABEL).color(c.ink_muted)));
    let used = 36.0 + if measuring || completion_row.is_some() { 26.0 } else { 0.0 };
    col().grow(1.0)
        .min_h(0.0)
        .gap(4.0)
        .child(row().h(32.0).px(12.0).pt(4.0).gap(8.0).items_center().child(input).child(add).children(help))
        .children(chips)
        .children(completion_row)
        .child(col().h((h - used).max(ROW_H)).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(24.0).children(empty).children(lines))
}

fn expression_row(c: &Colors, key: &str, expression: &str, result: &str, extra: Option<El>, remove: impl Fn(&mut State) + 'static) -> El {
    row().key(format!("sim-{key}"))
        .h(ROW_H)
        .px(12.0)
        .gap(12.0)
        .items_center()
        .child(text(expression.to_owned()).font(ty::FIGURE).color(c.ink).truncate().min_w(0.0).grow(1.0))
        .child(text(result.to_owned()).font(ty::FIGURE).color(c.ink_muted))
        .children(extra)
        .child(pill(c, &format!("{key}-remove"), "\u{d7}", false, remove).w(24.0).px(0.0).justify_center())
}

fn bottom_body(s: &State, c: &Colors, h: f32) -> El {
    let Some(simulator) = s.simulator.as_ref() else { return el() };
    if matches!(simulator.bottom, Bottom::Measurements | Bottom::UserSignals) {
        return expression_panel(s, c, h);
    }
    if simulator.bottom == Bottom::Cursors {
        if simulator.format_form.is_some() {
            return format_form(s, c);
        }
        let rows = simulator.run.as_ref().map(|run| cursor_rows(run, &simulator.cursors, &simulator.cursor_signals, &simulator.cursor_formats)).unwrap_or_default();
        return col().grow(1.0).min_h(0.0).child(cursor_table(c, rows, h));
    }
    let lines = bottom_lines(s);
    if lines.is_empty() {
        let note = if simulator.error.is_some() { "The run stopped before ngspice printed anything." } else { "Nothing to show yet." };
        return col().grow(1.0).center().child(text(note).font(ty::LABEL).color(c.ink_muted));
    }
    let rows = col().key("sim-lines").growth(GrowthSpec::default()).virtual_rows(lines.len(), ROW_H - 8.0, line_key, line_row);
    col().grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(rows)
}

fn zoom_pills(c: &Colors, simulator: &Simulator) -> El {
    let zoom = |key: &str, label: &str, action: Action| pill(c, key, label, false, move |s: &mut State| s.run(action));
    row().gap(4.0)
        .items_center()
        .child(zoom("zoom-x-in", "X +", Action::ZoomInHorizontally))
        .child(zoom("zoom-x-out", "X −", Action::ZoomOutHorizontally))
        .child(zoom("zoom-y-in", "Y +", Action::ZoomInVertically))
        .child(zoom("zoom-y-out", "Y −", Action::ZoomOutVertically))
        .children((!simulator.zoom_undo.is_empty()).then(|| zoom("zoom-undo", "Undo zoom", Action::ZoomUndo)))
        .children((!simulator.zoom_redo.is_empty()).then(|| zoom("zoom-redo", "Redo zoom", Action::ZoomRedo)))
}

pub(super) fn pill(c: &Colors, key: &str, label: &str, on: bool, press: impl Fn(&mut State) + 'static) -> El {
    el().key(format!("sim-view-{key}"))
        .h(22.0)
        .px(10.0)
        .items_center()
        .radius(radius::ROW)
        .cursor(Cursor::Pointer)
        .hover(c.hover).press(c.pressed)
        .motion(motion::FAST)
        .role("button")
        .label(format!("{label}, {}", if on { "on" } else { "off" }))
        .fill(if on { c.accent_wash } else { rune::Color::TRANSPARENT })
        .on_press(press)
        .child(text(label.to_owned()).font(if on { ty::LABEL_STRONG } else { ty::LABEL }).color(c.ink))
}

fn view_strip(s: &State, c: &Colors, compact: bool, console: bool) -> El {
    let Some(simulator) = s.simulator.as_ref() else { return el() };
    let look = simulator.shown_look();
    let plotted = simulator.run.as_ref().is_some_and(|run| !run.traces.is_empty());
    let action = |key: &'static str, label: &'static str, help: &'static str| {
        el().key(key)
            .h(22.0)
            .px(10.0)
            .items_center()
            .radius(radius::ROW)
            .cursor(Cursor::Pointer)
            .hover(c.hover).press(c.pressed)
            .motion(motion::FAST)
            .role("button")
            .label(help)
            .child(text(label).font(ty::LABEL).color(c.ink))
    };
    let csv = simulator.run.as_ref().and_then(|run| run.csv.clone());
    let copy = csv.clone().map(|csv| action("sim-copy-csv", "Copy CSV", "Copy the plotted values as CSV").on_press_tx(move |_: &mut State, tx| tx.copy(csv.clone())));
    let save_csv = csv.map(|_| action("sim-save-csv", "Save CSV", "Save the plotted values as a CSV file").on_press_tx(|s: &mut State, tx| s.simulator_export_csv(tx)));
    let images = plotted.then(|| {
        row().gap(4.0)
            .child(action("sim-save-png", "Save PNG", "Save the plot as an image").on_press_tx(|s: &mut State, tx| s.simulator_export_png(tx)))
            .child(action("sim-copy-image", "Copy image", "Copy the plot image to the clipboard").on_press_tx(|s: &mut State, tx| s.simulator_export_clipboard(tx)))
            .child(action("sim-to-schematic", "To schematic", "Put the plot image in the schematic").on_press(|s: &mut State| s.simulator_export_schematic()))
    });
    let cursors = row().gap(4.0)
        .children(plotted.then(|| row().gap(4.0).children((0..simulator.cursors.len()).map(|at| pill(c, &format!("cursor-{}", at + 1), &format!("Cursor {}", at + 1), simulator.cursor == at, move |s: &mut State| s.simulator_cursor_pick(at))))))
        .children(plotted.then(|| pill(c, "cursor-add", "+ Cursor", false, |s: &mut State| s.simulator_cursor_add())))
        .children((plotted && simulator.cursors.len() > 2).then(|| pill(c, "cursor-remove", "Remove last", false, |s: &mut State| s.simulator_cursor_remove_last())))
        .children(simulator.cursors.iter().any(Option::is_some).then(|| pill(c, "cursor-clear", "Clear", false, |s: &mut State| s.simulator_cursors_clear())))
        .children((plotted && (simulator.look.view_x.is_some() || simulator.look.view_y.iter().any(Option::is_some))).then(|| pill(c, "plot-fit", "Fit", false, |s: &mut State| s.simulator_plot_fit())));
    let view = row().h(VIEW_H)
        .px(12.0)
        .gap(4.0)
        .items_center()
        .children((!compact).then(|| pill(c, "side", "Signals", simulator.side, |s: &mut State| s.simulator_flip(Panel::Side))))
        .children(console.then(|| pill(c, "console", "Output panel", simulator.console, |s: &mut State| s.simulator_flip(Panel::Console))))
        .children(plotted.then(|| pill(c, "legend", "Legend", look.legend, |s: &mut State| s.simulator_flip(Panel::Legend))))
        .children(plotted.then(|| pill(c, "dotted", if compact { "Dotted" } else { "Dotted phase and current" }, look.dotted, |s: &mut State| s.simulator_flip(Panel::Dotted))))
        .children(plotted.then(|| pill(c, "dark", "Dark plot", look.dark, |s: &mut State| s.simulator_flip(Panel::Dark))))
        .child(spacer())
        .children((plotted && !compact).then(|| zoom_pills(c, simulator)));
    let export = row().h(EXPORT_H).px(12.0).gap(4.0).items_center().children(images).children(save_csv).children(copy).child(spacer()).child(cursors);
    col().child(view).child(export)
}

const TUNER_LINE_H: f32 = 32.0;
const TUNER_H: f32 = 2.0 * TUNER_LINE_H + 8.0;

fn tuner_height(s: &State) -> f32 {
    s.simulator.as_ref().map_or(0.0, |simulator| simulator.tuners.len() as f32 * TUNER_H)
}

fn tuner_input(k: &Kit, tuner: &Tuner, field: TunerField, width: f32) -> El {
    let (edit, name, label) = match field {
        TunerField::Value => (&tuner.value_edit, "value", "Value"),
        TunerField::Min => (&tuner.min_edit, "min", "Minimum"),
        TunerField::Max => (&tuner.max_edit, "max", "Maximum"),
        TunerField::Steps => (&tuner.steps_edit, "steps", "Steps"),
    };
    let (reference, submit) = (tuner.reference.clone(), tuner.reference.clone());
    TextInput::new(edit)
        .width(Some(width))
        .label(label)
        .on_edit(move |s: &mut State| {
            let tuner = sim(s).tuners.iter_mut().find(|tuner| tuner.reference == reference).expect("the tuner is open while it shows");
            match field {
                TunerField::Value => &mut tuner.value_edit,
                TunerField::Min => &mut tuner.min_edit,
                TunerField::Max => &mut tuner.max_edit,
                TunerField::Steps => &mut tuner.steps_edit,
            }
        })
        .on_key(move |s: &mut State, ev: &KeyEvent, _: &mut Tx| {
            let enter = ev.key == Key::Enter;
            if enter {
                s.simulator_tuner_edit(&submit, field);
            }
            enter
        })
        .build(k)
        .key(format!("sim-tuner-{name}-{}", tuner.reference))
}

fn steps_arrow(c: &Colors, reference: &str, glyph: &str, delta: i32) -> El {
    let target = reference.to_owned();
    pill(c, &format!("tuner-steps-{delta}-{reference}"), glyph, false, move |s: &mut State| s.simulator_tuner_steps(&target, delta)).w(24.0).px(0.0).justify_center()
}

fn tuner_slider(c: &Colors, tuner: &Tuner, track_w: f32) -> El {
    let reference = tuner.reference.clone();
    let slide = reference.clone();
    let fill = track_w * tuner.slider_percent().clamp(0, 100) as f32 / 100.0;
    el().key(format!("sim-tuner-slider-{reference}"))
        .size(track_w, TUNER_LINE_H)
        .cursor(Cursor::Pointer)
        .help(format!("Tune {reference}"))
        .on_drag(move |s: &mut State, d: &mut Drag, _| {
            if d.phase == Phase::Up && d.cancelled() {
                return;
            }
            s.simulator_tuner_slide(&slide, ((d.x / d.w).clamp(0.0, 1.0) * 100.0).round() as i32, d.phase == Phase::Up);
        })
        .child(el().pin(Some(0.0), Some(TUNER_LINE_H / 2.0 - 2.0), Some(0.0), None).h(4.0).radius(radius::FULL).fill(c.ink.alpha(0.1)))
        .child(el().pin(Some(0.0), Some(TUNER_LINE_H / 2.0 - 2.0), None, None).w(fill).h(4.0).radius(radius::FULL).fill(c.ink_muted))
        .child(el().pin(Some(fill - 5.0), Some(TUNER_LINE_H / 2.0 - 5.0), None, None).size(10.0, 10.0).radius(radius::FULL).fill(c.ink))
}

fn tuner_card(c: &Colors, k: &Kit, tuner: &Tuner, w: f32) -> El {
    let reference = tuner.reference.clone();
    let modes = [("Single Run", false), ("Multi Run", true)].map(|(label, multi)| {
        let target = reference.clone();
        pill(c, &format!("tuner-mode-{multi}-{reference}"), label, tuner.multi == multi, move |s: &mut State| s.simulator_tuner_mode(&target, multi))
    });
    let series = ESeries::ALL.map(|series| {
        let target = reference.clone();
        pill(c, &format!("tuner-{}-{reference}", series.label()), series.label(), tuner.e_series == Some(series), move |s: &mut State| s.simulator_tuner_series(&target, series))
    });
    let remove = reference.clone();
    let head = row()
        .h(TUNER_LINE_H)
        .gap(4.0)
        .items_center()
        .child(text(format!("Tune {reference}")).font(ty::LABEL_STRONG).color(c.ink).w(72.0))
        .children(modes)
        .child(spacer())
        .children(series)
        .child(pill(c, &format!("tuner-remove-{remove}"), "\u{d7}", false, move |s: &mut State| s.simulator_tuner_remove(&remove)).w(24.0).px(0.0).justify_center());
    let range = row().h(TUNER_LINE_H).gap(8.0).items_center().child(tuner_input(k, tuner, TunerField::Min, 64.0));
    let range = if tuner.multi {
        range
            .child(text("to").font(ty::LABEL).color(c.ink_muted))
            .child(tuner_input(k, tuner, TunerField::Max, 64.0))
            .child(text("Steps").font(ty::LABEL).color(c.ink_muted))
            .child(tuner_input(k, tuner, TunerField::Steps, 48.0))
            .child(steps_arrow(c, &reference, "\u{25b2}", 1))
            .child(steps_arrow(c, &reference, "\u{25bc}", -1))
    } else {
        let save = reference.clone();
        range
            .child(tuner_slider(c, tuner, w - 32.0 - 64.0 - 64.0 - 72.0 - 92.0 - 4.0 * 8.0))
            .child(tuner_input(k, tuner, TunerField::Max, 64.0))
            .child(tuner_input(k, tuner, TunerField::Value, 72.0))
            .child(pill(c, &format!("tuner-save-{save}"), "Save value", false, move |s: &mut State| s.simulator_tuner_save(&save)).w(92.0))
    };
    col().key(format!("sim-tuner-{reference}")).h(TUNER_H).px(16.0).py(4.0).child(head).child(range)
}

fn tuners(s: &State, c: &Colors, w: f32) -> Option<El> {
    let simulator = s.simulator.as_ref().filter(|simulator| !simulator.tuners.is_empty())?;
    Some(col().border_sides([0.5, 0.0, 0.0, 0.0], c.rule).children(simulator.tuners.iter().map(|tuner| tuner_card(c, &simulator.kit, tuner, w))))
}

fn plot_area(s: &State, c: &Colors, w: f32, h: f32) -> El {
    let Some(simulator) = s.simulator.as_ref() else { return el() };
    if let Some(problem) = simulator.missing.as_ref() {
        return missing(s, c, problem, w, h);
    }
    if let Some(message) = simulator.error.as_ref() {
        return col().w(w).h(h).center().gap(4.0).px(24.0).child(text("The simulation did not run").font(ty::BODY_STRONG).color(c.ink)).child(text(message.clone()).font(ty::LABEL).color(c.ink_muted).wrap());
    }
    match simulator.run.as_ref() {
        Some(run) if !run.traces.is_empty() => {
            let look = simulator.shown_look();
            let axis = plot::x_axis_of(run, look);
            let (width, margins) = (w, look.margins);
            plot(c, run, look, &simulator.cursors, w, h).key("sim-plot").cursor(Cursor::Crosshair).on_wheel(move |s: &mut State, e: WheelEvent, tx: &mut Tx| {
                s.simulator_plot_wheel(&e, w, h);
                tx.live_only();
                true
            }).on_drag(move |s: &mut State, d: &mut Drag, _| {
                if d.phase == Phase::Up && d.cancelled() {
                    return;
                }
                s.simulator_cursor_set(axis.at_pixel(margins, width, d.x));
            })
        }
        Some(run) if run.traces.is_empty() && !run.points.is_empty() => col()
            .w(w)
            .h(h)
            .child(row().h(48.0).px(12.0).items_center().gap(12.0).child(text("Operating point").font(ty::BODY_STRONG).color(c.ink)).child(text("The values are also on the schematic.").font(ty::LABEL).color(c.ink_muted)))
            .child(point_rows(c, &run.points, h - 48.0)),
        Some(run) if !run.problems.is_empty() => col()
            .w(w)
            .h(h)
            .center()
            .gap(4.0)
            .px(24.0)
            .child(text("Nothing could be plotted").font(ty::BODY_STRONG).color(c.ink))
            .children(run.problems.iter().map(|problem| text(problem.clone()).font(ty::LABEL).color(c.ink_muted).wrap())),
        Some(_) => col().w(w).h(h).center().gap(4.0).child(text("No signal is plotted").font(ty::BODY_STRONG).color(c.ink)).child(text("Click a signal in the list to plot it.").font(ty::LABEL).color(c.ink_muted)),
        None => col().w(w).h(h).center().gap(4.0).child(text("Run the simulation").font(ty::BODY_STRONG).color(c.ink)).child(text("Press Run Simulation, or Enter in the command field.").font(ty::LABEL).color(c.ink_muted)),
    }
}

fn missing(s: &State, c: &Colors, problem: &str, w: f32, h: f32) -> El {
    let Some(simulator) = s.simulator.as_ref() else { return el() };
    let k = &simulator.kit;
    let reason = (problem != NOT_FOUND).then(|| text(problem.to_owned()).font(ty::LABEL).color(c.error).wrap());
    let path = TextInput::new(&simulator.path_input)
        .width(None)
        .label("Path of the ngspice library")
        .placeholder(LIBRARY_HINT)
        .on_edit(|s: &mut State| &mut sim(s).path_input)
        .on_key(|s: &mut State, ev: &KeyEvent, _: &mut Tx| {
            let enter = ev.key == Key::Enter;
            if enter {
                s.simulator_use_path();
            }
            enter
        })
        .build(k)
        .key("sim-ngspice-path")
        .grow(1.0)
        .min_w(0.0);
    let apply = Button::new("Use this path").variant(ButtonVariant::Submit).control_size(ControlSize::Regular).on_press(|s: &mut State| s.simulator_use_path()).build(k).key("sim-ngspice-use");
    col().w(w)
        .h(h)
        .center()
        .gap(8.0)
        .px(48.0)
        .child(text("The simulator library is missing").font(ty::BODY_STRONG).color(c.ink))
        .child(text("Kelvin runs simulations with the ngspice shared library and did not find it. Enter the path of the library. Kelvin also looks in its own folder, in a folder named ngspice beside it, in the folder of KiCad, and in the folders of the PATH.").font(ty::LABEL).color(c.ink_muted).wrap().max_w(520.0))
        .children(reason)
        .child(row().gap(8.0).items_center().w(520.0).child(path).child(apply))
}

fn footer(s: &State, c: &Colors) -> El {
    let Some(simulator) = s.simulator.as_ref() else { return el() };
    let line = match (&simulator.run, &simulator.error) {
        _ if simulator.running.is_some() => "Running the simulation…".to_owned(),
        _ if simulator.stopped => "The simulation was stopped.".to_owned(),
        (Some(run), None) => format!("{} · {} plotted", run.command, run.traces.len()),
        _ => String::new(),
    };
    row().h(FOOTER_H)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(text(line).font(ty::LABEL).color(c.ink_muted).truncate().min_w(0.0).shrink())
        .child(spacer())
        .child(Button::new("Close").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.close_simulator()).build(&simulator.kit))
}

pub fn dock(s: &State, room: f32) -> Option<El> {
    let simulator = s.simulator.as_ref().filter(|simulator| !simulator.expanded)?;
    let c = &s.theme.c;
    let plot_w = DOCK_W - 2.0 * space::EDGE;
    let head = row()
        .h(HEADER_H - 8.0)
        .px(16.0)
        .gap(4.0)
        .items_center()
        .child(text(TITLE).font(ty::BODY_STRONG).color(c.ink))
        .child(spacer())
        .child(pill(c, "tune", "Tune", s.tuning(), |s: &mut State| s.run(crate::shell::keymap::Action::SimTune)))
        .child(pill(c, "probe", "Probe", s.probing(), |s: &mut State| s.run(crate::shell::keymap::Action::SimProbe)))
        .child(pill(c, "expand", "Expand", false, |s: &mut State| s.simulator_expand(true)))
        .child(pill(c, "close", "Close", false, |s: &mut State| s.close_simulator()));
    if simulator.analysis.is_some() {
        let panel = analysis_view::panel(s, c, DOCK_W, room - (HEADER_H - 8.0) - TOOLBAR_H - STRIP_H);
        return Some(surface(c).key("simulator-dock").w(DOCK_W).h(room).clip_rounded(radius::PANEL).role("region").label(TITLE).child(head).child(toolbar(s, c, true)).child(analysis_tabs(s, c)).child(panel));
    }
    let console = simulator.console && room >= DOCK_CONSOLE_FROM;
    let plot_h = (room * 0.3).clamp(DOCK_PLOT_MIN, DOCK_PLOT_MAX);
    let tuner_rows = tuner_height(s);
    let spare = room - (HEADER_H - 8.0) - TOOLBAR_H - STRIP_H - plot_h - 2.0 * space::EDGE - VIEW_H - EXPORT_H - tuner_rows - TABS_H - DOCK_SIGNALS_MIN;
    let console_h = ((spare / LINE_H).floor() * LINE_H).clamp(DOCK_BOTTOM_MIN, DOCK_BOTTOM_MAX);
    let above = (HEADER_H - 8.0) + TOOLBAR_H + STRIP_H + plot_h + 2.0 * space::EDGE + VIEW_H + EXPORT_H + tuner_rows;
    let below = if console { TABS_H + console_h } else { 0.0 };
    let signal_rows = (((room - above - below - VIEW_H) / ROW_H).floor().max(1.0)) as usize;
    Some(
        surface(c)
            .key("simulator-dock")
            .w(DOCK_W)
            .h(room)
            .clip_rounded(radius::PANEL)
            .role("region")
            .label(TITLE)
            .child(head)
            .child(toolbar(s, c, true))
            .child(analysis_tabs(s, c))
            .child(col().padding(space::EDGE).child(plot_area(s, c, plot_w, plot_h)))
            .child(view_strip(s, c, true, room >= DOCK_CONSOLE_FROM))
            .children(tuners(s, c, DOCK_W))
            .child(signals(s, c, DOCK_W, false, Some(signal_rows)))
            .children(console.then(|| tabs(s, c)))
            .children(console.then(|| col().h(console_h).child(bottom_body(s, c, console_h)))),
    )
}

pub fn view(s: &State, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let room = h - HEADER_H - FOOTER_H - TOOLBAR_H - STRIP_H;
    let side = s.simulator.as_ref().is_none_or(|simulator| simulator.side);
    let console = s.simulator.as_ref().is_none_or(|simulator| simulator.console);
    let plot_w = w - if side { SIDE_W } else { 0.0 } - 2.0 * space::EDGE;
    let plot_h = room - VIEW_H - EXPORT_H - tuner_height(s) - if console { BOTTOM_H + 28.0 } else { 0.0 } - 2.0 * space::EDGE;
    let title = row().h(HEADER_H).px(16.0).gap(16.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(pill(c, "dock", "Dock", false, |s: &mut State| s.simulator_expand(false))).child(caps(c, &["Esc".into()]));
    let center = col()
        .grow(1.0)
        .min_w(0.0)
        .child(view_strip(s, c, false, true))
        .children(tuners(s, c, w - SIDE_W - 2.0 * space::EDGE))
        .child(col().padding(space::EDGE).child(plot_area(s, c, plot_w, plot_h)))
        .children(console.then(|| tabs(s, c)))
        .children(console.then(|| col().h(BOTTOM_H).child(bottom_body(s, c, BOTTOM_H))));
    let sheet = col()
        .key("simulator")
        .w(w)
        .h(h)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(TITLE)
        .child(title)
        .child(toolbar(s, c, false))
        .child(analysis_tabs(s, c))
        .child(if s.simulator.as_ref().is_some_and(|simulator| simulator.analysis.is_some()) { row().h(room).child(analysis_view::panel(s, c, w, room)) } else { row().h(room).child(center).children(side.then(|| signals(s, c, SIDE_W, true, None).h(room))) })
        .child(footer(s, c));
    el().key("simulator-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            if s.simulator.as_ref().is_some_and(|simulator| simulator.analysis.is_some()) {
                s.simulator_analysis_cancel();
            } else {
                s.close_simulator();
            }
        })
        .center()
        .child(sheet)
}
