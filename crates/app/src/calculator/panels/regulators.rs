// Port of KiCad 10.0.8 pcb_calculator/calculator_panels/panel_regulator.cpp.

use kelvin_engine::calc::regulator::round_to;
use kelvin_engine::core::Engine;
use kelvin_engine::settings::pcb_calculator_settings::PcbCalculatorSettings;
use rune::{El, col, el, row, text};
use serde_json::json;

use crate::calculator::form::{Body, ChoiceSpec, Event, FieldSpec, Form, Panel, Row, ask, number};
use crate::calculator::format::{double_from_string, g};
use crate::calculator::units::Units;
use crate::calculator::{Calculator, widgets};
use crate::shell::State;
use crate::theme::{radius, space, text as ty};

const RESISTOR_TOLERANCE: usize = 0;
const R1: [usize; 3] = [1, 2, 3];
const R2: [usize; 3] = [4, 5, 6];
const VOUT: [usize; 3] = [7, 8, 9];
const VREF: [usize; 3] = [10, 11, 12];
const IADJ_TYP: usize = 13;
const IADJ_MAX: usize = 14;
const TOLERANCE_MIN: usize = 15;
const TOLERANCE_MAX: usize = 16;
const COMMENT: usize = 17;
const TYPE: usize = 0;
const SOLVE: usize = 1;
const SOLVE_FOR: [&str; 3] = ["R1", "R2", "Vout"];
const TYPE_NAMES: [&str; 2] = ["FourTerminal", "ThreeTerminal"];
const CALCULATE: usize = 0;
const RESET: usize = 1;
const MESSAGE: usize = 0;
const FORMULAS: [&str; 2] = ["Vout = Vref * (R1 + R2) / R2", "Vout = Vref * (R1 + R2) / R1 + Iadj * R2"];
const LABEL_W: f32 = 132.0;
const CELL_W: f32 = 100.0;

const FIELDS: &[FieldSpec] = &[
    FieldSpec::input("Resistor tolerance:", "", Units::Fixed, "1").suffix("%"),
    FieldSpec::output("R1 min", "", Units::Fixed),
    FieldSpec::input("R1 typ", "", Units::Fixed, "0.240"),
    FieldSpec::output("R1 max", "", Units::Fixed),
    FieldSpec::output("R2 min", "", Units::Fixed),
    FieldSpec::input("R2 typ", "", Units::Fixed, "0.720"),
    FieldSpec::output("R2 max", "", Units::Fixed),
    FieldSpec::output("Vout min", "", Units::Fixed),
    FieldSpec::input("Vout typ", "", Units::Fixed, "5"),
    FieldSpec::output("Vout max", "", Units::Fixed),
    FieldSpec::input("Vref min", "", Units::Fixed, "1.20"),
    FieldSpec::input("Vref typ", "", Units::Fixed, "1.25"),
    FieldSpec::input("Vref max", "", Units::Fixed, "1.30"),
    FieldSpec::input("Iadj typ", "", Units::Fixed, "50"),
    FieldSpec::input("Iadj max", "", Units::Fixed, "100"),
    FieldSpec::output("Overall tolerance min", "", Units::Fixed),
    FieldSpec::output("Overall tolerance max", "", Units::Fixed),
    FieldSpec::output("Power Comment:", "", Units::Fixed),
];

const CHOICES: &[ChoiceSpec] = &[
    ChoiceSpec {
        label: "Type:",
        tip: "Type of the regulator.\nThere are 2 types:\n- regulators which have a dedicated sense pin for the voltage regulation.\n- 3 terminal pins.",
        options: &["Standard Type", "3 Terminal Type"],
        default: 1,
    },
    ChoiceSpec { label: "Solve for", tip: "", options: &["R1", "R2", "Vout"], default: 2 },
];

const TOP: &[Row] = &[Row::Choice(TYPE), Row::Note(|form| FORMULAS[form.choices[TYPE]].to_owned())];

fn round(value: f64, precision: f64) -> f64 {
    round_to(value, precision)
}

fn show_triplet(form: &mut Form, fields: [usize; 3], values: [f64; 3], scale: f64, precision: f64) {
    for (field, value) in fields.into_iter().zip(values) {
        form.set_text(field, g(round(value / scale, precision)));
    }
}

fn solve(form: &mut Form, engine: &Engine) {
    form.note(MESSAGE, "");
    let value = |field: usize| double_from_string(form.text(field));
    let inputs = json!({
        "regulator_type": TYPE_NAMES[form.choices[TYPE]],
        "solve_for": SOLVE_FOR[form.choices[SOLVE]],
        "resistor_tolerance_percent": value(RESISTOR_TOLERANCE),
        "r1_ohm": value(R1[1]) * 1000.0,
        "r2_ohm": value(R2[1]) * 1000.0,
        "vref_min_v": value(VREF[0]),
        "vref_typ_v": value(VREF[1]),
        "vref_max_v": value(VREF[2]),
        "vout_typ_v": value(VOUT[1]),
        "iadj_typ_ua": value(IADJ_TYP),
        "iadj_max_ua": value(IADJ_MAX),
    });
    let out = match ask(engine, "calc.regulator", json!({ "inputs": inputs })) {
        Ok(out) => out,
        Err(error) => {
            form.note(MESSAGE, error);
            return;
        }
    };
    let get = |key: &str| number(&out[key]);
    show_triplet(form, R1, [get("r1_min_ohm"), get("r1_typ_ohm"), get("r1_max_ohm")], 1000.0, 0.001);
    show_triplet(form, R2, [get("r2_min_ohm"), get("r2_typ_ohm"), get("r2_max_ohm")], 1000.0, 0.001);
    show_triplet(form, VOUT, [get("vout_min_v"), get("vout_typ_v"), get("vout_max_v")], 1.0, 0.001);
    form.set_text(TOLERANCE_MIN, g(round(get("tolerance_total_min_percent"), 0.01)));
    form.set_text(TOLERANCE_MAX, g(round(get("tolerance_total_max_percent"), 0.01)));
    form.set_text(COMMENT, format!("{}V [{}V ... {}V]", g(round(get("vout_typ_v"), 0.01)), g(round(get("vout_min_v"), 0.01)), g(round(get("vout_max_v"), 0.01))));
}

fn on(form: &mut Form, engine: &Engine, event: Event) {
    match event {
        Event::Press(CALCULATE) => solve(form, engine),
        Event::Press(RESET) => {
            form.reset();
            form.note(MESSAGE, "");
        }
        _ => {}
    }
}

fn load(form: &mut Form, s: &PcbCalculatorSettings) {
    let texts = [
        (RESISTOR_TOLERANCE, &s.regulators_res_tol),
        (R1[1], &s.regulators_r1),
        (R2[1], &s.regulators_r2),
        (VREF[0], &s.regulators_vref_min),
        (VREF[1], &s.regulators_vref_typ),
        (VREF[2], &s.regulators_vref_max),
        (VOUT[1], &s.regulators_vout_typ),
        (IADJ_TYP, &s.regulators_iadj_typ),
        (IADJ_MAX, &s.regulators_iadj_max),
    ];
    for (field, value) in texts {
        form.set_text(field, value.clone());
    }
    form.choices[TYPE] = usize::try_from(s.regulators_type).unwrap_or(1).min(1);
    let last = usize::try_from(s.regulators_last_param).ok().filter(|p| *p < 3).unwrap_or(0);
    form.choices[SOLVE] = last;
}

fn save(form: &Form, s: &mut PcbCalculatorSettings) {
    s.regulators_res_tol = form.text(RESISTOR_TOLERANCE).to_owned();
    s.regulators_r1 = form.text(R1[1]).to_owned();
    s.regulators_r2 = form.text(R2[1]).to_owned();
    s.regulators_vref_min = form.text(VREF[0]).to_owned();
    s.regulators_vref_typ = form.text(VREF[1]).to_owned();
    s.regulators_vref_max = form.text(VREF[2]).to_owned();
    s.regulators_vout_typ = form.text(VOUT[1]).to_owned();
    s.regulators_iadj_typ = form.text(IADJ_TYP).to_owned();
    s.regulators_iadj_max = form.text(IADJ_MAX).to_owned();
    s.regulators_type = form.choices[TYPE] as i32;
    s.regulators_last_param = form.choices[SOLVE] as i32;
}

fn cell(s: &State, form: &Form, field: usize) -> El {
    let wrap = |inner: El| row().w(CELL_W).child(inner);
    if form.panel.fields[field].access == crate::calculator::form::Access::Input {
        wrap(widgets::input(s, form, field).w(CELL_W - 8.0))
    } else {
        wrap(widgets::output(s, form, field).w(CELL_W - 8.0))
    }
}

fn header(s: &State, labels: [&str; 3]) -> El {
    let c = &s.theme.c;
    let mut line = row().h(space::ROW_H).items_center().child(el().w(LABEL_W + 24.0));
    for label in labels {
        line = line.child(row().w(CELL_W).px(8.0).child(text(label.to_owned()).font(ty::MICRO).color(c.ink_muted)));
    }
    line
}

fn triplet_row(s: &State, form: &Form, title: &str, tip: &str, fields: [usize; 3], unit: &str, radio: Option<usize>) -> El {
    let c = &s.theme.c;
    let lead = match radio {
        Some(option) => widgets::radio(s, form, SOLVE, option),
        None => el().size(14.0, 14.0),
    };
    let mut line = row().h(space::ROW_H).gap(8.0).items_center().child(lead).child(widgets::label(title, tip, false, c).w(LABEL_W));
    for field in fields {
        line = line.child(cell(s, form, field));
    }
    line.child(text(unit.to_owned()).font(ty::LABEL).color(c.ink_muted))
}

fn view(s: &State, calculator: &Calculator, form: &Form) -> El {
    let c = &s.theme.c;
    let card = || col().gap(4.0).padding(16.0).fill(c.panel).radius(radius::PANEL).border(0.5, c.edge);
    let three_terminal = form.choices[TYPE] == 1;
    let mut grid = card().child(header(s, ["min", "typ", "max"]));
    grid = grid
        .child(triplet_row(s, form, "R1:", "", R1, "k\u{3a9}", Some(0)))
        .child(triplet_row(s, form, "R2:", "", R2, "k\u{3a9}", Some(1)))
        .child(triplet_row(s, form, "Vout:", "", VOUT, "V", Some(2)))
        .child(triplet_row(s, form, "Vref:", "The internal reference voltage of the regulator.\nShould not be 0.", VREF, "V", None));
    if three_terminal {
        let mut line = row().h(space::ROW_H).gap(8.0).items_center().child(el().size(14.0, 14.0)).child(widgets::label("Iadj:", "For 3 terminal regulators only, the  Adjust pin current.", false, c).w(LABEL_W));
        line = line.child(el().w(CELL_W)).child(cell(s, form, IADJ_TYP)).child(cell(s, form, IADJ_MAX)).child(text("uA".to_owned()).font(ty::LABEL).color(c.ink_muted));
        grid = grid.child(line);
    }
    let tolerance = row()
        .h(space::ROW_H)
        .gap(8.0)
        .items_center()
        .child(el().size(14.0, 14.0))
        .child(widgets::label("Overall tolerance:", "", false, c).w(LABEL_W))
        .child(cell(s, form, TOLERANCE_MIN))
        .child(el().w(CELL_W))
        .child(cell(s, form, TOLERANCE_MAX))
        .child(text("%".to_owned()).font(ty::LABEL).color(c.ink_muted));
    let message = form.note_text(MESSAGE);
    let comment = form.text(COMMENT).to_owned();
    let actions = row()
        .gap(8.0)
        .child(widgets::button(s, "Calculate", CALCULATE))
        .child(widgets::button(s, "Reset to Defaults", RESET))
        .child(widgets::copy_button(s, "Copy to Clipboard", comment));
    col().gap(space::EDGE * 2.0)
        .child(card().child(widgets::rows(s, calculator, form, TOP)))
        .child(grid.child(tolerance))
        .child(
            card()
                .child(widgets::field_row(s, calculator, form, RESISTOR_TOLERANCE, None, false))
                .child(widgets::field_row(s, calculator, form, COMMENT, None, false))
                .child(el().h(space::ROW_PAD))
                .child(actions)
                .children((!message.is_empty()).then(|| text(message.to_owned()).font(ty::LABEL).color(c.warning).wrap().py(6.0))),
        )
}

pub static PANEL: Panel = Panel { slug: "regulators", title: "Regulators", fields: FIELDS, choices: CHOICES, body: Body::Custom(view), on, load, save };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_divider_gives_five_volts_and_a_zero_vref_gives_a_message() {
        let engine = Engine::empty();
        let mut form = Form::new(&PANEL);
        (PANEL.load)(&mut form, &PcbCalculatorSettings::default());
        on(&mut form, &engine, Event::Press(CALCULATE));
        assert_eq!(form.text(VOUT[1]), "5.036");
        assert_eq!(form.text(R1[1]), "0.24");
        assert_eq!(form.note_text(MESSAGE), "");
        form.set_text(VREF[1], "0");
        on(&mut form, &engine, Event::Press(CALCULATE));
        assert_eq!(form.note_text(MESSAGE), "Vref set to 0 !");
        on(&mut form, &engine, Event::Press(RESET));
        assert_eq!(form.text(VREF[1]), "1.25");
        assert_eq!(form.text(VOUT[0]), "");
    }
}
