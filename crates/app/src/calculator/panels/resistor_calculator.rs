// Port of KiCad 10.0.8 pcb_calculator/calculator_panels/panel_r_calculator.cpp.

use kelvin_engine::calc::resistor_combination::{MAX_TARGET_OHM, MIN_TARGET_OHM};
use kelvin_engine::core::Engine;
use kelvin_engine::settings::pcb_calculator_settings::PcbCalculatorSettings;
use serde_json::{Value, json};

use crate::calculator::form::{Body, ChoiceSpec, Event, FieldSpec, Form, Panel, Row, ask};
use crate::calculator::format::double_from_string;
use crate::calculator::help;
use crate::calculator::units::Units;

const REQUIRED: usize = 0;
const EXCLUDE_1: usize = 1;
const EXCLUDE_2: usize = 2;
const SOLUTIONS: [(usize, usize); 3] = [(3, 4), (5, 6), (7, 8)];
const SERIES: usize = 0;
const SERIES_NAMES: [&str; 5] = ["E1", "E3", "E6", "E12", "E24"];
const CALCULATE: usize = 0;
const COMMENT: usize = 0;
const NOT_WORTH_USING: &str = "Not worth using";

const FIELDS: &[FieldSpec] = &[
    FieldSpec::input("Required resistance:", "", Units::Fixed, "").suffix("kOhm"),
    FieldSpec::input("Exclude value 1:", "", Units::Fixed, "").suffix("kOhm"),
    FieldSpec::input("Exclude value 2:", "", Units::Fixed, "").suffix("kOhm"),
    FieldSpec::output("Simple solution:", "", Units::Fixed).wide(),
    FieldSpec::output("Approximation:", "", Units::Fixed).suffix("%"),
    FieldSpec::output("3R solution:", "", Units::Fixed).wide(),
    FieldSpec::output("Approximation:", "", Units::Fixed).suffix("%"),
    FieldSpec::output("4R solution:", "", Units::Fixed).wide(),
    FieldSpec::output("Approximation:", "", Units::Fixed).suffix("%"),
];

const CHOICES: &[ChoiceSpec] = &[ChoiceSpec { label: "E series:", tip: "", options: &SERIES_NAMES, default: 2 }];

const ROWS: &[&[Row]] = &[
    &[
        Row::Section("Inputs"),
        Row::Field(REQUIRED),
        Row::Field(EXCLUDE_1),
        Row::Field(EXCLUDE_2),
        Row::Choice(SERIES),
        Row::Gap,
        Row::Section("Solutions"),
        Row::Field(3),
        Row::Field(4),
        Row::Field(5),
        Row::Field(6),
        Row::Field(7),
        Row::Field(8),
        Row::Gap,
        Row::Button { label: "Calculate", id: CALCULATE },
        Row::Note(|form| form.note_text(COMMENT).to_owned()),
    ],
    &[Row::Section("Help"), Row::Help(help::resistor_calculator)],
];

fn show(form: &mut Form, (formula, error): (usize, usize), result: &Value) {
    if result.is_null() {
        form.set_text(formula, NOT_WORTH_USING);
        form.set_text(error, "");
    } else {
        form.set_text(formula, result["resistance"]["name"].as_str().unwrap_or(""));
        form.set_text(error, result["error_text"].as_str().unwrap_or(""));
    }
}

fn calculate(form: &mut Form, engine: &Engine) {
    form.note(COMMENT, "");
    let target = 1000.0 * double_from_string(form.text(REQUIRED));
    if target.is_nan() || !(MIN_TARGET_OHM..=MAX_TARGET_OHM).contains(&target) {
        form.note(COMMENT, format!("Incorrect required resistance value: {}", form.text(REQUIRED)));
        return;
    }
    let excluded: Vec<f64> = [EXCLUDE_1, EXCLUDE_2].iter().map(|field| 1000.0 * double_from_string(form.text(*field))).collect();
    let inputs = json!({ "target_ohm": target, "series": SERIES_NAMES[form.choices[SERIES]], "excluded_ohm": excluded });
    match ask(engine, "calc.resistor_combination", json!({ "inputs": inputs })) {
        Ok(out) => {
            show(form, SOLUTIONS[0], &out["two_resistors"]);
            show(form, SOLUTIONS[1], &out["three_resistors"]);
            show(form, SOLUTIONS[2], &out["four_resistors"]);
        }
        Err(error) => form.note(COMMENT, format!("Internal error: {error}")),
    }
}

fn on(form: &mut Form, engine: &Engine, event: Event) {
    if event == Event::Press(CALCULATE) {
        calculate(form, engine);
    }
}

fn load(_: &mut Form, _: &PcbCalculatorSettings) {}

fn save(_: &Form, _: &mut PcbCalculatorSettings) {}

pub static PANEL: Panel = Panel { slug: "resistor_calculator", title: "Resistor Calculator", fields: FIELDS, choices: CHOICES, body: Body::Rows(ROWS), on, load, save };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_off_the_series_gets_a_two_resistor_solution_and_a_bad_value_gets_a_note() {
        let engine = Engine::empty();
        let mut form = Form::new(&PANEL);
        form.set_text(REQUIRED, "3.5");
        on(&mut form, &engine, Event::Press(CALCULATE));
        assert_eq!(form.note_text(COMMENT), "");
        assert_eq!(form.text(SOLUTIONS[0].0), "220R + 3K3");
        assert_eq!(form.text(SOLUTIONS[0].1), "+0.57");
        form.set_text(REQUIRED, "0");
        on(&mut form, &engine, Event::Press(CALCULATE));
        assert_eq!(form.note_text(COMMENT), "Incorrect required resistance value: 0");
    }
}
