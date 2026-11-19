// Port of KiCad 10.0.8 pcb_calculator/calculator_panels/panel_cable_size.cpp.

use kelvin_engine::calc::cable_size::AWG_SIZES;
use kelvin_engine::core::Engine;
use kelvin_engine::settings::pcb_calculator_settings::PcbCalculatorSettings;
use serde_json::{Value, json};

use crate::calculator::form::{Body, ChoiceSpec, Event, FieldSpec, Form, Panel, Row, ask, number};
use crate::calculator::format::{double_from_string, g, to_double};
use crate::calculator::lists::{CABLE_CONDUCTORS, CABLE_TEMPERATURE_COEFFICIENTS};
use crate::calculator::units::Units;

const DIAMETER: usize = 0;
const AREA: usize = 1;
const RESISTIVITY: usize = 2;
const COEFFICIENT: usize = 3;
const LINEAR: usize = 4;
const FREQUENCY: usize = 5;
const AMPACITY: usize = 6;
const TEMPERATURE: usize = 7;
const CURRENT: usize = 8;
const LENGTH: usize = 9;
const RESISTANCE: usize = 10;
const DROP: usize = 11;
const POWER: usize = 12;
const SIZE: usize = 0;
const DENSITY: usize = 1;
const NO_SIZE: usize = usize::MAX;
const M2_TO_MM2: f64 = 1e6;
const STORED_DIAMETER: usize = 0;
const STORED_CURRENT: usize = 1;
const STORED_LENGTH: usize = 2;

const FIELDS: &[FieldSpec] = &[
    FieldSpec::input("Diameter:", "", Units::Length, ""),
    FieldSpec::input("Area:", "", Units::Fixed, "").suffix("mm\u{b2}"),
    FieldSpec::input("Conductor resistivity:", "Specific resistance in Ohm*m at 20 deg C", Units::Fixed, "1.72e-8").suffix("\u{3a9}\u{22c5}m"),
    FieldSpec::input("Temperature Coefficient:", "Thermal coefficient at 20 deg C", Units::Fixed, "3.93e-3"),
    FieldSpec::input("Linear resistance:", "", Units::LinearResistance, ""),
    FieldSpec::input("Frequency for 100% skin depth:", "", Units::Frequency, ""),
    FieldSpec::input("Ampacity:", "", Units::Fixed, "").suffix("A"),
    FieldSpec::input("Cable temperature:", "Off-Load max conductor temp. Reference: 20 deg C", Units::Fixed, "20").suffix("\u{b0}C"),
    FieldSpec::input("Current:", "", Units::Fixed, "1").suffix("A"),
    FieldSpec::input("Length:", "Length includes the return path", Units::CableLength, ""),
    FieldSpec::input("Resistance DC:", "DC Resistance of the conductor", Units::Fixed, "").suffix("\u{3a9}"),
    FieldSpec::input("Voltage drop:", "", Units::Voltage, ""),
    FieldSpec::input("Dissipated power:", "", Units::Power, ""),
];

const SIZES: &[&str] = &[
    "AWG0000", "AWG000", "AWG00", "AWG0", "AWG1", "AWG2", "AWG3", "AWG4", "AWG5", "AWG6", "AWG7", "AWG8", "AWG9", "AWG10", "AWG11", "AWG12", "AWG13", "AWG14", "AWG15", "AWG16", "AWG17", "AWG18", "AWG19",
    "AWG20", "AWG21", "AWG22", "AWG23", "AWG24", "AWG25", "AWG26", "AWG27", "AWG28", "AWG29", "AWG30",
];
const DENSITIES: &[&str] = &["3 A/mm\u{b2}", "4 A/mm\u{b2}", "5 A/mm\u{b2}", "6 A/mm\u{b2}", "7 A/mm\u{b2}", "8 A/mm\u{b2}", "9 A/mm\u{b2}", "10 A/mm\u{b2}", "11 A/mm\u{b2}", "12 A/mm\u{b2}"];

const CHOICES: &[ChoiceSpec] = &[ChoiceSpec { label: "Standard Size:", tip: "", options: SIZES, default: NO_SIZE }, ChoiceSpec { label: "Current density:", tip: "", options: DENSITIES, default: 0 }];

const ROWS: &[&[Row]] = &[
    &[
        Row::Section("Wire properties"),
        Row::Choice(SIZE),
        Row::Field(DIAMETER),
        Row::Field(AREA),
        Row::Pick { field: RESISTIVITY, list: CABLE_CONDUCTORS, title: "Electrical Resistivity in Ohm*m at 20 deg C" },
        Row::Pick { field: COEFFICIENT, list: CABLE_TEMPERATURE_COEFFICIENTS, title: "Temperature coefficient" },
        Row::Field(LINEAR),
        Row::Field(FREQUENCY),
        Row::Field(AMPACITY),
        Row::Gap,
        Row::Choice(DENSITY),
    ],
    &[
        Row::Section("Application"),
        Row::Field(TEMPERATURE),
        Row::Field(CURRENT),
        Row::Field(LENGTH),
        Row::Field(RESISTANCE),
        Row::Field(DROP),
        Row::Field(POWER),
    ],
];

fn density(form: &Form) -> f64 {
    3.0 + form.choices[DENSITY] as f64
}

fn drive(form: &mut Form, engine: &Engine, driver: Value, written: &[usize]) {
    let inputs = json!({
        "driver": driver,
        "resistivity_at_20c_ohm_m": double_from_string(form.text(RESISTIVITY)).abs(),
        "thermal_coefficient_per_c": double_from_string(form.text(COEFFICIENT)).abs(),
        "conductor_temperature_c": to_double(form.text(TEMPERATURE)).unwrap_or(20.0),
        "current_a": form.memory[STORED_CURRENT],
        "length_m": form.memory[STORED_LENGTH],
        "current_density_a_per_mm2": density(form),
    });
    let Ok(out) = ask(engine, "calc.cable_size", json!({ "inputs": inputs })) else { return };
    form.memory[STORED_DIAMETER] = number(&out["diameter_m"]);
    let outputs = [
        (DIAMETER, number(&out["diameter_m"])),
        (AREA, number(&out["area_m2"]) * M2_TO_MM2),
        (AMPACITY, number(&out["ampacity_a"])),
        (FREQUENCY, number(&out["max_frequency_hz"])),
        (LINEAR, number(&out["linear_resistance_ohm_per_m"])),
        (RESISTANCE, number(&out["resistance_dc_ohm"])),
        (DROP, number(&out["voltage_drop_v"])),
        (POWER, number(&out["dissipated_power_w"])),
    ];
    for (field, value) in outputs {
        if !written.contains(&field) {
            continue;
        }
        if field == AREA || field == AMPACITY || field == RESISTANCE {
            form.set_text(field, g(value));
        } else {
            form.put(field, value);
        }
    }
}

const ALL: [usize; 8] = [DIAMETER, AREA, AMPACITY, FREQUENCY, LINEAR, RESISTANCE, DROP, POWER];

fn all_but(field: usize) -> Vec<usize> {
    ALL.iter().copied().filter(|f| *f != field).collect()
}

fn on(form: &mut Form, engine: &Engine, event: Event) {
    let diameter = |form: &Form| json!({ "DiameterM": form.memory[STORED_DIAMETER] });
    match event {
        Event::Init => {
            let driver = diameter(form);
            drive(form, engine, driver, &ALL);
            form.set_text(CURRENT, g(form.memory[STORED_CURRENT]));
            form.put(LENGTH, form.memory[STORED_LENGTH]);
        }
        Event::Unit(_) | Event::Choice(DENSITY) | Event::Edit(RESISTIVITY | COEFFICIENT | TEMPERATURE) => {
            let driver = diameter(form);
            let skip = if event == Event::Edit(RESISTIVITY) { RESISTIVITY } else { usize::MAX };
            drive(form, engine, driver, &all_but(skip));
            form.put(LENGTH, form.memory[STORED_LENGTH]);
        }
        Event::Choice(SIZE) => {
            if let Some((_, radius)) = AWG_SIZES.get(form.choices[SIZE]) {
                drive(form, engine, json!({ "StandardSizeRadiusM": radius }), &ALL);
            }
        }
        Event::Edit(CURRENT | LENGTH) => {
            let field = if event == Event::Edit(CURRENT) { CURRENT } else { LENGTH };
            let Some(value) = to_double(form.text(field)) else { return };
            if field == CURRENT {
                form.memory[STORED_CURRENT] = value;
            } else {
                form.memory[STORED_LENGTH] = form.panel.fields[LENGTH].units.to_si(value, form.fields[LENGTH].unit);
            }
            let driver = diameter(form);
            drive(form, engine, driver, &[RESISTANCE, DROP, POWER]);
        }
        Event::Edit(field) => {
            let Some(value) = to_double(form.text(field)) else { return };
            let units = form.panel.fields[field].units;
            let si = units.to_si(value, form.fields[field].unit);
            let driver = match field {
                DIAMETER => json!({ "DiameterM": si }),
                AREA => json!({ "AreaM2": value / M2_TO_MM2 }),
                LINEAR => json!({ "LinearResistanceOhmPerM": si }),
                FREQUENCY => json!({ "MaxFrequencyHz": si }),
                AMPACITY => json!({ "AmpacityA": value }),
                RESISTANCE => json!({ "ResistanceDcOhm": value }),
                DROP => json!({ "VoltageDropV": si }),
                _ => json!({ "PowerW": si }),
            };
            form.choices[SIZE] = NO_SIZE;
            drive(form, engine, driver, &all_but(field));
        }
        Event::Press(_) | Event::Choice(_) => {}
    }
}

fn load(form: &mut Form, s: &PcbCalculatorSettings) {
    let units = [(DIAMETER, s.cable_size_diameter_unit), (LINEAR, s.cable_size_lin_res_unit), (FREQUENCY, s.cable_size_frequency_unit), (LENGTH, s.cable_size_length_unit)];
    for (field, unit) in units {
        form.fields[field].unit = usize::try_from(unit).unwrap_or(0);
    }
    let resistivity = &s.cable_size_conductor_material_resitivity;
    form.set_text(RESISTIVITY, if resistivity.is_empty() { "1.72e-8" } else { resistivity });
    let temperature = &s.cable_size_conductor_temperature;
    form.set_text(TEMPERATURE, if resistivity.is_empty() || temperature.is_empty() { "20" } else { temperature });
    let coefficient = &s.cable_size_conductor_thermal_coef;
    form.set_text(COEFFICIENT, if coefficient.is_empty() { "3.93e-3" } else { coefficient });
    let choice = s.cable_size_current_density_choice;
    form.choices[DENSITY] = if (3..=12).contains(&choice) { (choice - 3) as usize } else { 0 };
    form.memory = vec![0.001, 1.0, 1.0];
}

fn save(form: &Form, s: &mut PcbCalculatorSettings) {
    let unit = |field: usize| form.fields[field].unit as i32;
    s.cable_size_diameter_unit = unit(DIAMETER);
    s.cable_size_lin_res_unit = unit(LINEAR);
    s.cable_size_frequency_unit = unit(FREQUENCY);
    s.cable_size_length_unit = unit(LENGTH);
    s.cable_size_conductor_material_resitivity = g(double_from_string(form.text(RESISTIVITY)).abs());
    s.cable_size_conductor_temperature = form.text(TEMPERATURE).to_owned();
    s.cable_size_conductor_thermal_coef = form.text(COEFFICIENT).to_owned();
    s.cable_size_current_density_choice = density(form) as i32;
}

pub static PANEL: Panel = Panel { slug: "cable_size", title: "Cable Size", fields: FIELDS, choices: CHOICES, body: Body::Rows(ROWS), on, load, save };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standard_sizes_are_the_engines_and_a_one_millimetre_copper_wire_has_the_rho_over_area_resistance() {
        assert_eq!(SIZES, AWG_SIZES.map(|(name, _)| name));
        let engine = Engine::empty();
        let mut form = Form::new(&PANEL);
        (PANEL.load)(&mut form, &PcbCalculatorSettings::default());
        on(&mut form, &engine, Event::Init);
        assert!((form.number(LINEAR) - 0.0219).abs() < 1e-4, "{}", form.text(LINEAR));
        assert_eq!(form.text(AREA), "0.785398");
        form.set_text(DIAMETER, "2");
        on(&mut form, &engine, Event::Edit(DIAMETER));
        assert_eq!(form.choices[SIZE], NO_SIZE);
        assert_eq!(form.text(AREA), "3.14159");
    }
}
