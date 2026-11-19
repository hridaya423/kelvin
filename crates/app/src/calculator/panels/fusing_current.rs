// Port of KiCad 10.0.8 pcb_calculator/calculator_panels/panel_fusing_current.cpp.

use kelvin_engine::core::Engine;
use kelvin_engine::settings::pcb_calculator_settings::PcbCalculatorSettings;
use serde_json::json;

use crate::calculator::form::{Body, ChoiceSpec, Event, FieldSpec, Form, Panel, Row, ask, number};
use crate::calculator::format::{f, to_double};
use crate::calculator::help;
use crate::calculator::units::Units;

const AMBIENT: usize = 0;
const MELTING: usize = 1;
const WIDTH: usize = 2;
const THICKNESS: usize = 3;
const CURRENT: usize = 4;
const TIME: usize = 5;
const SOLVE: usize = 0;
const CALCULATE: usize = 0;
const COMMENT: usize = 0;
const SOLVED: [usize; 4] = [WIDTH, THICKNESS, CURRENT, TIME];
const SOLVE_FOR: [&str; 4] = ["Width", "Thickness", "Current", "Time"];

const FIELDS: &[FieldSpec] = &[
    FieldSpec::input("Ambient temperature:", "", Units::Fixed, "25").suffix("\u{b0}C"),
    FieldSpec::output("Melting point:", "", Units::Fixed).suffix("\u{b0}C"),
    FieldSpec::input("Track width:", "", Units::Length, "0.100000"),
    FieldSpec::input("Track thickness:", "", Units::Thickness, "0.035000"),
    FieldSpec::input("Current:", "", Units::Fixed, "10.000000").suffix("A"),
    FieldSpec::input("Time to fuse:", "", Units::Fixed, "0.010000").suffix("s"),
];

const CHOICES: &[ChoiceSpec] = &[ChoiceSpec { label: "Solve for", tip: "", options: &["Track width", "Track thickness", "Current", "Time to fuse"], default: 2 }];

const ROWS: &[&[Row]] = &[
    &[
        Row::Section("Parameters"),
        Row::Field(AMBIENT),
        Row::Field(MELTING),
        Row::Radio { field: WIDTH, choice: SOLVE, option: 0 },
        Row::Radio { field: THICKNESS, choice: SOLVE, option: 1 },
        Row::Radio { field: CURRENT, choice: SOLVE, option: 2 },
        Row::Radio { field: TIME, choice: SOLVE, option: 3 },
        Row::Gap,
        Row::Button { label: "Calculate", id: CALCULATE },
        Row::Note(|form| form.note_text(COMMENT).to_owned()),
    ],
    &[Row::Section("Help"), Row::Help(help::fusing_current)],
];

fn calculate(form: &mut Form, engine: &Engine) {
    let strict = |field: usize, scale: f64| to_double(form.text(field)).map_or(f64::NAN, |v| v * scale);
    let width_scale = Units::Length.scale(form.fields[WIDTH].unit);
    let thickness_scale = Units::Thickness.scale(form.fields[THICKNESS].unit);
    let inputs = json!({
        "solve_for": SOLVE_FOR[form.choices[SOLVE]],
        "melting_temperature_c": strict(MELTING, 1.0),
        "ambient_temperature_c": strict(AMBIENT, 1.0),
        "width_m": strict(WIDTH, width_scale),
        "thickness_m": strict(THICKNESS, thickness_scale),
        "current_a": strict(CURRENT, 1.0),
        "time_s": strict(TIME, 1.0),
    });
    let solved = SOLVED[form.choices[SOLVE]];
    form.note(COMMENT, "");
    let Ok(out) = ask(engine, "calc.fusing_current", json!({ "inputs": inputs })) else {
        form.set_text(solved, "Error");
        return;
    };
    match solved {
        WIDTH => form.set_text(WIDTH, f(number(&out["width_m"]) / width_scale)),
        THICKNESS => form.set_text(THICKNESS, f(number(&out["thickness_m"]) / thickness_scale)),
        CURRENT => form.set_text(CURRENT, f(number(&out["current_a"]))),
        _ => form.set_text(TIME, f(number(&out["time_s"]))),
    }
    if out["underestimated_for_long_fusing_time"].as_bool() == Some(true) {
        form.note(COMMENT, "Current calculation is underestimated due to long fusing time.");
    }
}

fn on(form: &mut Form, engine: &Engine, event: Event) {
    if event == Event::Press(CALCULATE) {
        calculate(form, engine);
    }
}

fn load(form: &mut Form, _: &PcbCalculatorSettings) {
    form.set_text(MELTING, "1084");
}

fn save(_: &Form, _: &mut PcbCalculatorSettings) {}

pub static PANEL: Panel = Panel { slug: "fusing_current", title: "Fusing Current", fields: FIELDS, choices: CHOICES, body: Body::Rows(ROWS), on, load, save };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_inputs_give_the_adiabatic_current_and_a_bad_input_gives_error() {
        let engine = Engine::empty();
        let mut form = Form::new(&PANEL);
        (PANEL.load)(&mut form, &PcbCalculatorSettings::default());
        on(&mut form, &engine, Event::Press(CALCULATE));
        assert!((form.number(CURRENT) - 11.2192).abs() < 1e-3, "{}", form.text(CURRENT));
        form.set_text(WIDTH, "wide");
        on(&mut form, &engine, Event::Press(CALCULATE));
        assert_eq!(form.text(CURRENT), "Error");
    }
}
