// Port of KiCad 10.0.8 pcb_calculator/calculator_panels/panel_rf_attenuators.cpp.

use kelvin_engine::core::Engine;
use kelvin_engine::settings::pcb_calculator_settings::PcbCalculatorSettings;
use serde_json::json;

use crate::calculator::form::{Body, ChoiceSpec, Event, FieldSpec, Form, Panel, Row, ask, number};
use crate::calculator::format::{double_from_string, f, g};
use crate::calculator::help;
use crate::calculator::units::Units;

const ATTENUATION: usize = 0;
const ZIN: usize = 1;
const ZOUT: usize = 2;
const R1: usize = 3;
const R2: usize = 4;
const R3: usize = 5;
const TOPOLOGY: usize = 0;
const CALCULATE: usize = 0;
const MESSAGE: usize = 0;
const NAMES: [&str; 4] = ["Pi", "Tee", "Bridge", "Splitter"];
const BRIDGE: usize = 2;
const SPLITTER: usize = 3;

const FIELDS: &[FieldSpec] = &[
    FieldSpec::input("Attenuation (a):", "", Units::Fixed, "").suffix("dB"),
    FieldSpec::input("Zin:", "", Units::Fixed, "").suffix("\u{3a9}"),
    FieldSpec::input("Zout:", "", Units::Fixed, "").suffix("\u{3a9}"),
    FieldSpec::output("R1:", "", Units::Fixed).suffix("\u{3a9}"),
    FieldSpec::output("R2:", "", Units::Fixed).suffix("\u{3a9}"),
    FieldSpec::output("R3:", "", Units::Fixed).suffix("\u{3a9}"),
];

const CHOICES: &[ChoiceSpec] = &[ChoiceSpec { label: "Attenuators", tip: "", options: &["Pi", "Tee", "Bridged tee", "Resistive splitter"], default: 0 }];

const ROWS: &[&[Row]] = &[
    &[
        Row::Choice(TOPOLOGY),
        Row::Gap,
        Row::Section("Parameters"),
        Row::Field(ATTENUATION),
        Row::Field(ZIN),
        Row::Field(ZOUT),
        Row::Gap,
        Row::Button { label: "Calculate", id: CALCULATE },
        Row::Gap,
        Row::Section("Values"),
        Row::Field(R1),
        Row::Field(R2),
        Row::Field(R3),
        Row::Note(|form| form.note_text(MESSAGE).to_owned()),
    ],
    &[Row::Section("Formula"), Row::Text(|form| help::attenuator(form.choices[TOPOLOGY]))],
];

fn memory(form: &Form, topology: usize, slot: usize) -> f64 {
    form.memory[topology * 3 + slot]
}

fn set_topology(form: &mut Form, topology: usize) {
    form.choices[TOPOLOGY] = topology;
    form.set_text(ATTENUATION, g(memory(form, topology, 0)));
    form.set_text(ZIN, if topology == BRIDGE || topology == SPLITTER { String::new() } else { g(memory(form, topology, 1)) });
    form.set_text(ZOUT, g(memory(form, topology, 2)));
    for field in [R1, R2, R3] {
        form.set_text(field, "");
    }
    form.note(MESSAGE, "");
    form.disabled[ATTENUATION] = topology == SPLITTER;
    form.disabled[ZIN] = topology == BRIDGE || topology == SPLITTER;
    form.disabled[R3] = topology == BRIDGE;
}

fn calculate(form: &mut Form, engine: &Engine) {
    let topology = form.choices[TOPOLOGY];
    form.memory[topology * 3] = double_from_string(form.text(ATTENUATION));
    form.memory[topology * 3 + 1] = double_from_string(form.text(ZIN));
    form.memory[topology * 3 + 2] = double_from_string(form.text(ZOUT));
    let inputs = json!({
        "topology": NAMES[topology],
        "attenuation_db": memory(form, topology, 0),
        "z_in_ohm": memory(form, topology, 1),
        "z_out_ohm": memory(form, topology, 2),
    });
    form.note(MESSAGE, "");
    let Ok(out) = ask(engine, "calc.attenuator", json!({ "inputs": inputs })) else { return };
    form.memory[topology * 3] = number(&out["attenuation_db"]);
    form.memory[topology * 3 + 1] = number(&out["z_in_ohm"]);
    if out["error"].as_bool() == Some(true) {
        form.note(MESSAGE, format!("Error! Attenuation more than {} dB", f(number(&out["minimum_attenuation_db"]))));
        form.set_text(R1, "--");
        form.set_text(R2, "--");
        form.set_text(R3, if topology == BRIDGE { "" } else { "--" });
        return;
    }
    for (field, key) in [(R1, "r1_ohm"), (R2, "r2_ohm"), (R3, "r3_ohm")] {
        match out[key].as_f64() {
            Some(value) => form.set_text(field, g(value)),
            None => form.set_text(field, ""),
        }
    }
}

fn on(form: &mut Form, engine: &Engine, event: Event) {
    match event {
        Event::Init => {
            let topology = form.choices[TOPOLOGY];
            set_topology(form, topology);
        }
        Event::Choice(TOPOLOGY) => {
            let topology = form.choices[TOPOLOGY];
            set_topology(form, topology);
        }
        Event::Press(CALCULATE) => calculate(form, engine),
        _ => {}
    }
}

fn load(form: &mut Form, s: &PcbCalculatorSettings) {
    form.memory = vec![
        s.attenuators_att_pi_attenuation,
        s.attenuators_att_pi_zin,
        s.attenuators_att_pi_zout,
        s.attenuators_att_tee_attenuation,
        s.attenuators_att_tee_zin,
        s.attenuators_att_tee_zout,
        s.attenuators_att_bridge_attenuation,
        s.attenuators_att_bridge_zin,
        s.attenuators_att_bridge_zout,
        s.attenuators_att_splitter_attenuation,
        s.attenuators_att_splitter_zin,
        s.attenuators_att_splitter_zout,
    ];
    form.choices[TOPOLOGY] = usize::try_from(s.attenuators_type).unwrap_or(0).min(SPLITTER);
}

fn save(form: &Form, s: &mut PcbCalculatorSettings) {
    let m = &form.memory;
    s.attenuators_att_pi_attenuation = m[0];
    s.attenuators_att_pi_zin = m[1];
    s.attenuators_att_pi_zout = m[2];
    s.attenuators_att_tee_attenuation = m[3];
    s.attenuators_att_tee_zin = m[4];
    s.attenuators_att_tee_zout = m[5];
    s.attenuators_att_bridge_attenuation = m[6];
    s.attenuators_att_bridge_zin = m[7];
    s.attenuators_att_bridge_zout = m[8];
    s.attenuators_att_splitter_attenuation = m[9];
    s.attenuators_att_splitter_zin = m[10];
    s.attenuators_att_splitter_zout = m[11];
    s.attenuators_type = form.choices[TOPOLOGY] as i32;
}

pub static PANEL: Panel = Panel { slug: "rf_attenuators", title: "RF Attenuators", fields: FIELDS, choices: CHOICES, body: Body::Rows(ROWS), on, load, save };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_pi_attenuator_gives_the_textbook_values_and_too_little_attenuation_errors() {
        let engine = Engine::empty();
        let mut form = Form::new(&PANEL);
        (PANEL.load)(&mut form, &PcbCalculatorSettings::default());
        on(&mut form, &engine, Event::Init);
        on(&mut form, &engine, Event::Press(CALCULATE));
        assert!((form.number(R1) - 150.48).abs() < 0.01, "{}", form.text(R1));
        assert!((form.number(R2) - 37.355).abs() < 0.01, "{}", form.text(R2));
        form.set_text(ZOUT, "500");
        form.set_text(ATTENUATION, "1");
        on(&mut form, &engine, Event::Press(CALCULATE));
        assert_eq!(form.text(R1), "--");
        assert!(form.note_text(MESSAGE).starts_with("Error! Attenuation more than"));
        form.choices[TOPOLOGY] = SPLITTER;
        on(&mut form, &engine, Event::Choice(TOPOLOGY));
        on(&mut form, &engine, Event::Press(CALCULATE));
        assert_eq!(form.text(R3), "16.6667");
    }
}
