// Port of KiCad 10.0.8 pcb_calculator/calculator_panels/panel_transline.cpp.

use std::collections::BTreeMap;

use kelvin_engine::core::Engine;
use kelvin_engine::settings::pcb_calculator_settings::PcbCalculatorSettings;
use serde_json::{Map, Value, json};

use crate::calculator::form::{Alert, Event, Form, ask, number};
use crate::calculator::format::g;
use crate::calculator::units::Units;

pub const ANALYSE: usize = 0;
pub const SYNTHESIZE: usize = 1;
pub const RESET: usize = 2;
pub const SOLVE: usize = 0;

#[derive(Clone, Copy)]
pub enum Check {
    None,
    Negative,
    NonPositive,
}

#[derive(Clone, Copy)]
pub struct Fm {
    pub keyword: &'static str,
    pub key: &'static str,
    pub status: &'static str,
    pub check: Check,
}

pub const NONE: Fm = Fm { keyword: "", key: "", status: "", check: Check::None };

pub const fn fm(keyword: &'static str, key: &'static str) -> Fm {
    Fm { keyword, key, status: "", check: Check::None }
}

impl Fm {
    pub const fn status(self, status: &'static str) -> Fm {
        Fm { status, ..self }
    }

    pub const fn check(self, check: Check) -> Fm {
        Fm { check, ..self }
    }
}

pub struct Line {
    pub field: usize,
    pub key: &'static str,
    pub divisor: f64,
    pub suffix: &'static str,
}

pub const fn line(field: usize, key: &'static str, suffix: &'static str) -> Line {
    Line { field, key, divisor: 1.0, suffix }
}

pub struct Spec {
    pub slug: &'static str,
    pub model: &'static str,
    pub settings: &'static str,
    pub maps: &'static [Fm],
    pub analyse: &'static [(usize, &'static str)],
    pub synthesize: &'static [(usize, &'static str, Option<usize>)],
    pub results: &'static [Line],
    pub modes: &'static [(usize, &'static str)],
    pub solve: &'static [&'static str],
}

const MICRON: f64 = 1e-6;

fn spec(form: &Form) -> &'static Spec {
    super::transline_models::SPECS.iter().find(|s| s.slug == form.panel.slug).expect("a transmission line panel has a spec")
}

pub fn on(form: &mut Form, engine: &Engine, event: Event) {
    match event {
        Event::Press(ANALYSE) => run(form, engine, false),
        Event::Press(SYNTHESIZE) => run(form, engine, true),
        Event::Press(RESET) => form.reset(),
        _ => {}
    }
}

fn inputs(form: &Form, spec: &Spec) -> Value {
    let mut map = Map::new();
    for (field, fm) in spec.maps.iter().enumerate() {
        if !fm.key.is_empty() {
            map.insert(fm.key.to_owned(), json!(form.si(field)));
        }
    }
    Value::Object(map)
}

fn mark(form: &mut Form, spec: &Spec, statuses: &Value) {
    form.alerts.fill(Alert::None);
    for (field, fm) in spec.maps.iter().enumerate() {
        let bad = |value: f64, check: Check| match check {
            Check::None => false,
            Check::Negative => !value.is_finite() || value < 0.0,
            Check::NonPositive => !value.is_finite() || value <= 0.0,
        };
        if bad(form.si(field), fm.check) {
            form.alerts[field] = Alert::Warning;
        }
    }
    for entry in statuses.as_array().into_iter().flatten() {
        let level = match entry["status"].as_str() {
            Some("Warning") => Alert::Warning,
            Some("Error") => Alert::Error,
            _ => Alert::None,
        };
        let name = entry["param"].as_str().unwrap_or("");
        for (field, fm) in spec.maps.iter().enumerate() {
            if fm.status == name && level != Alert::None {
                form.alerts[field] = level;
            }
        }
    }
}

fn run(form: &mut Form, engine: &Engine, synthesize: bool) {
    let spec = spec(form);
    let radio = form.choices.get(SOLVE).copied().unwrap_or(0);
    let mut args = json!({ "model": spec.model, "action": if synthesize { "synthesize" } else { "analyse" }, "inputs": inputs(form, spec) });
    if synthesize && let Some(solve) = spec.solve.get(radio) {
        args["solve_for"] = json!(solve);
    }
    let Ok(out) = ask(engine, "calc.transline", args) else { return };
    let result = &out["result"];
    if synthesize {
        for (field, key, only) in spec.synthesize {
            if only.is_none_or(|option| option == radio) {
                form.put(*field, number(&result[*key]));
            }
        }
    } else {
        for (field, key) in spec.analyse {
            form.put(*field, number(&result[*key]));
        }
    }
    for line in spec.results {
        form.set_text(line.field, format!("{} {}", g(number(&result[line.key]) / line.divisor), line.suffix));
    }
    for (field, key) in spec.modes {
        form.set_text(*field, result[*key].as_str().unwrap_or(""));
    }
    mark(form, spec, &result["statuses"]);
}

pub const fn microns(field: usize, key: &'static str) -> Line {
    Line { field, key, divisor: MICRON, suffix: "\u{b5}m" }
}

type Maps<'a> = (&'a BTreeMap<String, f64>, &'a BTreeMap<String, i32>);

fn stored<'a>(s: &'a PcbCalculatorSettings, name: &str) -> Maps<'a> {
    match name {
        "MicroStrip" => (&s.trans_line_micro_strip_values, &s.trans_line_micro_strip_units),
        "CoPlanar" => (&s.trans_line_co_planar_values, &s.trans_line_co_planar_units),
        "GrCoPlanar" => (&s.trans_line_gr_co_planar_values, &s.trans_line_gr_co_planar_units),
        "RectWaveGuide" => (&s.trans_line_rect_wave_guide_values, &s.trans_line_rect_wave_guide_units),
        "Coax" => (&s.trans_line_coax_values, &s.trans_line_coax_units),
        "Coupled_MicroStrip" => (&s.trans_line_coupled_micro_strip_values, &s.trans_line_coupled_micro_strip_units),
        "StripLine" => (&s.trans_line_strip_line_values, &s.trans_line_strip_line_units),
        _ => (&s.trans_line_twisted_pair_values, &s.trans_line_twisted_pair_units),
    }
}

fn stored_mut<'a>(s: &'a mut PcbCalculatorSettings, name: &str) -> (&'a mut BTreeMap<String, f64>, &'a mut BTreeMap<String, i32>) {
    match name {
        "MicroStrip" => (&mut s.trans_line_micro_strip_values, &mut s.trans_line_micro_strip_units),
        "CoPlanar" => (&mut s.trans_line_co_planar_values, &mut s.trans_line_co_planar_units),
        "GrCoPlanar" => (&mut s.trans_line_gr_co_planar_values, &mut s.trans_line_gr_co_planar_units),
        "RectWaveGuide" => (&mut s.trans_line_rect_wave_guide_values, &mut s.trans_line_rect_wave_guide_units),
        "Coax" => (&mut s.trans_line_coax_values, &mut s.trans_line_coax_units),
        "Coupled_MicroStrip" => (&mut s.trans_line_coupled_micro_strip_values, &mut s.trans_line_coupled_micro_strip_units),
        "StripLine" => (&mut s.trans_line_strip_line_values, &mut s.trans_line_strip_line_units),
        _ => (&mut s.trans_line_twisted_pair_values, &mut s.trans_line_twisted_pair_units),
    }
}

pub fn load(form: &mut Form, s: &PcbCalculatorSettings) {
    let spec = spec(form);
    let (values, units) = stored(s, spec.settings);
    if values.is_empty() {
        return;
    }
    for (field, fm) in spec.maps.iter().enumerate() {
        if let (Some(value), Some(unit)) = (values.get(fm.keyword), units.get(fm.keyword)) {
            form.set_text(field, g(*value));
            let count = form.panel.fields[field].units.labels().len();
            form.fields[field].unit = usize::try_from(*unit).unwrap_or(0).min(count.saturating_sub(1));
        }
    }
}

pub fn save(form: &Form, s: &mut PcbCalculatorSettings) {
    let spec = spec(form);
    let (values, units) = stored_mut(s, spec.settings);
    for (field, fm) in spec.maps.iter().enumerate() {
        if fm.keyword.is_empty() {
            continue;
        }
        let value = form.number(field);
        values.insert(fm.keyword.to_owned(), if value.is_finite() { value } else { 0.0 });
        units.insert(fm.keyword.to_owned(), form.fields[field].unit as i32);
    }
}
