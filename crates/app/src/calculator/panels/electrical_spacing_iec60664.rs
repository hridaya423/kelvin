// Port of KiCad 10.0.8 pcb_calculator/calculator_panels/panel_electrical_spacing_iec60664.cpp.

use kelvin_engine::core::Engine;
use kelvin_engine::settings::pcb_calculator_settings::PcbCalculatorSettings;
use serde_json::json;

use crate::calculator::form::{Body, ChoiceSpec, Event, FieldSpec, Form, Panel, Row, ask, number};
use crate::calculator::format::{g, to_double};
use crate::calculator::help;
use crate::calculator::units::Units;

const RATED: usize = 0;
const IMPULSE: usize = 1;
const RMS: usize = 2;
const TRANSIENT: usize = 3;
const PEAK: usize = 4;
const ALTITUDE: usize = 5;
const CLEARANCE: usize = 6;
const CREEPAGE: usize = 7;
const GROOVE: usize = 8;
const OVC: usize = 0;
const INSULATION: usize = 1;
const POLLUTION: usize = 2;
const MATERIAL: usize = 3;
const PCB: usize = 4;
const OVC_NAMES: [&str; 4] = ["OvI", "OvII", "OvIII", "OvIV"];
const POLLUTION_NAMES: [&str; 4] = ["Pd1", "Pd2", "Pd3", "Pd4"];
const MATERIAL_NAMES: [&str; 4] = ["MgI", "MgII", "MgIIIa", "MgIIIb"];
const INSULATION_NAMES: [&str; 3] = ["Functional", "Basic", "Reinforced"];

const FIELDS: &[FieldSpec] = &[
    FieldSpec::input("Rated Voltage (RMS or DC):", "Voltage of the mains supply", Units::Fixed, "").suffix("V"),
    FieldSpec::output(
        "Impulse voltage:",
        "Given the rated voltage and the overvoltage category, a device should withstand this value without a breakdown of insulation. This impulse voltage is a standard 1.2/50\u{b5}s wave",
        Units::Fixed,
    )
    .suffix("kV"),
    FieldSpec::input("RMS Voltage:", "Expected RMS voltage.", Units::Fixed, "").suffix("V"),
    FieldSpec::input(
        "Transient overvoltage:",
        "Transient overvoltages due to:\n\n- Atmospheric disturbances transmitted by the mains supply (eg: a lightning strike)\n- Switching loads in the main supplys\n- External circuits\n- Internal generation\n\nEvents that last for a few milliseconds or less.",
        Units::Fixed,
        "",
    )
    .suffix("kV"),
    FieldSpec::input(
        "Recurring peak voltage:",
        "- Steady-state voltage value\n- Temporary overvoltage\n- Recurring peak voltage\n\nEvents of relatively long duration.",
        Units::Fixed,
        "",
    )
    .suffix("kV"),
    FieldSpec::input(
        "Max altitude:",
        "Coating and potting allows for clearance and creepage distances reduction. Not supported by the calculator.\n\nA coating that could easily delaminate in the lifespan of the product (such as a soldermask) should not be considered for a reduction.",
        Units::Fixed,
        "",
    )
    .suffix("m"),
    FieldSpec::output("Clearance:", "", Units::Fixed).suffix("mm"),
    FieldSpec::output("Creepage:", "", Units::Fixed).suffix("mm"),
    FieldSpec::output("Min groove width:", "A groove which width is smaller has no effect on the path considered for creepage", Units::Fixed).suffix("mm"),
];

const CHOICES: &[ChoiceSpec] = &[
    ChoiceSpec {
        label: "Overvoltage category:",
        tip: "OVC I: Equipment with no direct connection to mains supply\n\nOVC II: Energy-consuming equipment to be supplied from the fixed installation. (eg: appliances, portable tools, household loads). OVCIII applies if there are reliability and availability requirements\n\nOVC III :  Equipment in fixed installations with reliability and availability requirements. (eg: electrical switches, equipment for industrial use)\n\nOVC IV: Equipment at the origin of the installation (eg: electricity meters, primary overcurrent protection devices)",
        options: &["OVC I", "OVC II", "OVC III", "OVC IV"],
        default: 0,
    },
    ChoiceSpec {
        label: "Type of insulation:",
        tip: "Functional: insulation is necessary only for the functioning of the equipment\n\nBasic: Insulation of hazardous-live parts.\n\nReinforced: Single insulation that provides a degree of protection equivalent to a double insulation. ( which is two separate basic insulations, in case one of them fails  ).",
        options: &["Functional", "Basic", "Reinforced"],
        default: 0,
    },
    ChoiceSpec {
        label: "Pollution Degree:",
        tip: "PD1: No pollution or only dry, non-conductive pollution occurs\n\nPD2: Only non-conductive pollution occurs . Condensation may occur.\n\nPD3: Conductive pollution occurs, or non-conductive pollution occurs which becomes conductive due to expected condensation.\n\nPD4: Continuous conductivity occurs due to conductive dust, rain, ...",
        options: &["PD1", "PD2", "PD3", "PD4"],
        default: 0,
    },
    ChoiceSpec {
        label: "Material group:",
        tip: "Materials with a high comparative tracking index (CTI) are better at providing isolation.\n\nMaterial group I: 600 <= CTI\nMaterial group II: 400 <= CTI < 600\nMaterial group IIIa: 175 <= CTI < 400\nMaterial group IIIb: 100 <= CTI < 175",
        options: &["I", "II", "IIIa", "IIIb"],
        default: 0,
    },
    ChoiceSpec { label: "PCB material:", tip: "Printed wiring material can benefit of a creepage distance reduction for RMS voltages lower than 1000V", options: &["Off", "On"], default: 0 },
];

const ROWS: &[&[Row]] = &[
    &[
        Row::Section("Determine the transient impulse voltage to withstand"),
        Row::Field(RATED),
        Row::Choice(OVC),
        Row::Field(IMPULSE),
        Row::Gap,
        Row::Section("Compute the clearance and creepage distances"),
        Row::Field(RMS),
        Row::Field(TRANSIENT),
        Row::Field(PEAK),
        Row::Choice(INSULATION),
        Row::Choice(POLLUTION),
        Row::Choice(MATERIAL),
        Row::Check(PCB),
        Row::Field(ALTITUDE),
        Row::Gap,
        Row::Field(CLEARANCE),
        Row::Field(CREEPAGE),
        Row::Field(GROOVE),
    ],
    &[Row::Section("Help"), Row::Help(help::iec60664)],
];

fn strict(form: &Form, field: usize) -> Option<f64> {
    to_double(form.text(field))
}

fn show(form: &mut Form, field: usize, value: Option<f64>, scale: f64) {
    match value.filter(|v| *v >= 0.0) {
        Some(v) => form.set_text(field, g(v * scale)),
        None => form.set_text(field, "Error"),
    }
}

fn impulse(form: &mut Form, engine: &Engine) {
    let Some(rated) = strict(form, RATED) else { return };
    let inputs = json!({ "overvoltage_category": OVC_NAMES[form.choices[OVC]], "rated_voltage_v": rated });
    let out = ask(engine, "calc.spacing_iec60664", json!({ "inputs": inputs })).ok();
    let volts = out.and_then(|o| o["rated_impulse_withstand_voltage_v"].as_f64());
    show(form, IMPULSE, volts, 1e-3);
}

fn distances(form: &mut Form, engine: &Engine) {
    let values = [RMS, TRANSIENT, PEAK, ALTITUDE].map(|field| strict(form, field));
    let [Some(rms), Some(transient), Some(peak), Some(altitude)] = values else {
        for field in [GROOVE, CREEPAGE, CLEARANCE] {
            form.set_text(field, "Error");
        }
        return;
    };
    let inputs = json!({
        "pollution_degree": POLLUTION_NAMES[form.choices[POLLUTION]],
        "material_group": MATERIAL_NAMES[form.choices[MATERIAL]],
        "insulation_type": INSULATION_NAMES[form.choices[INSULATION]],
        "field": "Inhomogeneous",
        "altitude_m": altitude,
        "transient_overvoltage_kv": transient,
        "peak_voltage_kv": peak,
        "rms_voltage_v": rms,
        "pcb_material": form.choices[PCB] == 1,
    });
    let out = ask(engine, "calc.spacing_iec60664", json!({ "inputs": inputs })).ok();
    for (field, key) in [(GROOVE, "min_groove_width_mm"), (CREEPAGE, "creepage_mm"), (CLEARANCE, "clearance_mm")] {
        show(form, field, out.as_ref().and_then(|o| o[key].as_f64()), 1.0);
    }
}

fn on(form: &mut Form, engine: &Engine, _: Event) {
    impulse(form, engine);
    distances(form, engine);
}

fn load(form: &mut Form, s: &PcbCalculatorSettings) {
    form.set_text(RATED, g(s.electrical_iec60664_rated_voltage));
    form.set_text(RMS, g(s.electrical_iec60664_rmsvoltage));
    form.set_text(TRANSIENT, g(s.electrical_iec60664_transient_ov));
    form.set_text(PEAK, g(s.electrical_iec60664_peak_ov));
    form.set_text(ALTITUDE, g(s.electrical_iec60664_altitude));
    let choice = |value: i32, count: usize| usize::try_from(value).unwrap_or(0).min(count - 1);
    form.choices[OVC] = choice(s.electrical_iec60664_ovc, 4);
    form.choices[INSULATION] = choice(s.electrical_iec60664_insulation_type, 3);
    form.choices[POLLUTION] = choice(s.electrical_iec60664_pollution_degree, 4);
    form.choices[MATERIAL] = choice(s.electrical_iec60664_material_group, 4);
    form.choices[PCB] = usize::from(s.electrical_iec60664_pcb_material != 0);
}

fn save(form: &Form, s: &mut PcbCalculatorSettings) {
    s.electrical_iec60664_rated_voltage = form.number(RATED);
    s.electrical_iec60664_rmsvoltage = form.number(RMS);
    s.electrical_iec60664_transient_ov = form.number(TRANSIENT);
    s.electrical_iec60664_peak_ov = form.number(PEAK);
    s.electrical_iec60664_altitude = form.number(ALTITUDE);
    s.electrical_iec60664_ovc = form.choices[OVC] as i32;
    s.electrical_iec60664_insulation_type = form.choices[INSULATION] as i32;
    s.electrical_iec60664_pollution_degree = form.choices[POLLUTION] as i32;
    s.electrical_iec60664_material_group = form.choices[MATERIAL] as i32;
    s.electrical_iec60664_pcb_material = form.choices[PCB] as i32;
}

pub static PANEL: Panel = Panel { slug: "electrical_spacing_iec60664", title: "Electrical Spacing (IEC 60664)", fields: FIELDS, choices: CHOICES, body: Body::Rows(ROWS), on, load, save };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_match_the_standard_table_and_a_bad_voltage_gives_error() {
        let engine = Engine::empty();
        let mut form = Form::new(&PANEL);
        (PANEL.load)(&mut form, &PcbCalculatorSettings::default());
        on(&mut form, &engine, Event::Init);
        assert_eq!(form.text(IMPULSE), "1.5");
        assert_ne!(form.text(CLEARANCE), "Error");
        assert_ne!(form.text(CREEPAGE), "Error");
        form.set_text(RMS, "x");
        on(&mut form, &engine, Event::Edit(RMS));
        assert_eq!(form.text(CREEPAGE), "Error");
        assert_eq!(form.text(CLEARANCE), "Error");
    }
}
