// Port of KiCad 10.0.8 pcb_calculator/calculator_panels/panel_wavelength.cpp.

use kelvin_engine::core::Engine;
use kelvin_engine::settings::pcb_calculator_settings::PcbCalculatorSettings;
use serde_json::json;

use crate::calculator::form::{Body, Event, FieldSpec, Form, Panel, Row, ask, number};
use crate::calculator::format::{g, to_double};
use crate::calculator::lists::DIELECTRIC_CONSTANTS;
use crate::calculator::units::Units;

const FREQUENCY: usize = 0;
const PERIOD: usize = 1;
const VACUUM: usize = 2;
const MEDIUM: usize = 3;
const SPEED: usize = 4;
const PERMITTIVITY: usize = 5;
const PERMEABILITY: usize = 6;
const STORED_FREQUENCY: usize = 0;
const STORED_PERMITTIVITY: usize = 1;
const STORED_PERMEABILITY: usize = 2;

const FIELDS: &[FieldSpec] = &[
    FieldSpec::input("Frequency:", "", Units::Frequency, ""),
    FieldSpec::input("Period:", "", Units::Time, ""),
    FieldSpec::input("Wavelength in vacuum:", "", Units::CableLength, ""),
    FieldSpec::input("Wavelength in medium:", "", Units::CableLength, ""),
    FieldSpec::input("Speed in medium:", "", Units::Speed, ""),
    FieldSpec::input("er:", "relative permittivity (dielectric constant)", Units::Fixed, ""),
    FieldSpec::input("mur:", "relative permeability", Units::Fixed, ""),
];

const ROWS: &[&[Row]] = &[&[
    Row::Section("Parameters"),
    Row::Field(FREQUENCY),
    Row::Field(PERIOD),
    Row::Field(VACUUM),
    Row::Field(MEDIUM),
    Row::Field(SPEED),
    Row::Gap,
    Row::Pick { field: PERMITTIVITY, list: DIELECTRIC_CONSTANTS, title: "Relative Dielectric Constants" },
    Row::Field(PERMEABILITY),
]];

fn update(form: &mut Form, engine: &Engine, driver: serde_json::Value, edited: Option<usize>) {
    let inputs = json!({ "driver": driver, "relative_permittivity": form.memory[STORED_PERMITTIVITY], "relative_permeability": form.memory[STORED_PERMEABILITY] });
    let Ok(out) = ask(engine, "calc.wavelength", json!({ "inputs": inputs })) else { return };
    form.memory[STORED_FREQUENCY] = number(&out["frequency_hz"]);
    for (field, key) in [(FREQUENCY, "frequency_hz"), (PERIOD, "period_s"), (VACUUM, "wavelength_vacuum_m"), (MEDIUM, "wavelength_medium_m"), (SPEED, "speed_medium_m_per_s")] {
        if edited != Some(field) {
            form.put(field, number(&out[key]));
        }
    }
}

fn on(form: &mut Form, engine: &Engine, event: Event) {
    let frequency = |form: &Form| json!({ "FrequencyHz": form.memory[STORED_FREQUENCY] });
    match event {
        Event::Init | Event::Unit(_) => {
            let driver = frequency(form);
            update(form, engine, driver, None);
        }
        Event::Edit(field @ (FREQUENCY | PERIOD | VACUUM | MEDIUM)) => {
            let Some(value) = to_double(form.text(field)).filter(|v| *v > 0.0) else { return };
            let si = form.panel.fields[field].units.to_si(value, form.fields[field].unit);
            let driver = match field {
                FREQUENCY => json!({ "FrequencyHz": si }),
                PERIOD => json!({ "PeriodS": si }),
                VACUUM => json!({ "WavelengthVacuumM": si }),
                _ => json!({ "WavelengthMediumM": si }),
            };
            update(form, engine, driver, Some(field));
        }
        Event::Edit(field @ (PERMITTIVITY | PERMEABILITY)) => {
            let Some(value) = to_double(form.text(field)).filter(|v| *v >= 1.0) else { return };
            form.memory[if field == PERMITTIVITY { STORED_PERMITTIVITY } else { STORED_PERMEABILITY }] = value;
            let driver = frequency(form);
            update(form, engine, driver, None);
        }
        _ => {}
    }
}

fn load(form: &mut Form, s: &PcbCalculatorSettings) {
    form.memory = vec![s.wavelength_frequency, s.wavelength_permittivity, s.wavelength_permeability];
    form.set_text(PERMITTIVITY, g(s.wavelength_permittivity));
    form.set_text(PERMEABILITY, g(s.wavelength_permeability));
    let units = [(FREQUENCY, s.wavelength_frequency_unit), (PERIOD, s.wavelength_period_unit), (VACUUM, s.wavelength_wavelength_vacuum_unit), (MEDIUM, s.wavelength_wavelength_medium_unit), (SPEED, s.wavelength_speed_unit)];
    for (field, unit) in units {
        form.fields[field].unit = usize::try_from(unit).unwrap_or(0);
    }
}

fn save(form: &Form, s: &mut PcbCalculatorSettings) {
    let unit = |field: usize| form.fields[field].unit as i32;
    s.wavelength_frequency = form.memory[STORED_FREQUENCY];
    s.wavelength_permittivity = form.memory[STORED_PERMITTIVITY];
    s.wavelength_permeability = form.memory[STORED_PERMEABILITY];
    s.wavelength_frequency_unit = unit(FREQUENCY);
    s.wavelength_period_unit = unit(PERIOD);
    s.wavelength_wavelength_vacuum_unit = unit(VACUUM);
    s.wavelength_wavelength_medium_unit = unit(MEDIUM);
    s.wavelength_speed_unit = unit(SPEED);
}

pub static PANEL: Panel = Panel { slug: "wavelength", title: "Wavelength", fields: FIELDS, choices: &[], body: Body::Rows(ROWS), on, load, save };

#[cfg(test)]
mod tests {
    use super::*;
    use kelvin_engine::calc::wavelength::SPEED_LIGHT_M_PER_S;

    #[test]
    fn one_gigahertz_in_a_medium_of_permittivity_4_5_follows_the_codata_speed() {
        let engine = Engine::empty();
        let mut form = Form::new(&PANEL);
        (PANEL.load)(&mut form, &PcbCalculatorSettings::default());
        on(&mut form, &engine, Event::Init);
        assert_eq!(form.text(FREQUENCY), "1");
        assert_eq!(form.text(PERIOD), "1");
        let speed = SPEED_LIGHT_M_PER_S / 4.5f64.sqrt();
        assert!((form.number(SPEED) - speed).abs() / speed < 1e-5, "{}", form.text(SPEED));
        form.set_text(PERIOD, "2");
        on(&mut form, &engine, Event::Edit(PERIOD));
        assert_eq!(form.text(FREQUENCY), "0.5");
        assert_eq!(form.text(PERIOD), "2");
    }
}
