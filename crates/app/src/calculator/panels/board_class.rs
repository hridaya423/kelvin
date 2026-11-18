// Port of KiCad 10.0.8 pcb_calculator/calculator_panels/panel_board_class.cpp.

use kelvin_engine::core::Engine;
use kelvin_engine::settings::pcb_calculator_settings::PcbCalculatorSettings;
use rune::{El, col, row, text};
use serde_json::{Value, json};

use crate::calculator::form::{Body, ChoiceSpec, Event, Form, Panel, Row, ask, number};
use crate::calculator::format::g;
use crate::calculator::units::Units;
use crate::calculator::{Calculator, widgets};
use crate::shell::State;
use crate::theme::{radius, space, text as ty};

const UNIT: usize = 0;
const CLASS_COUNT: usize = 6;
const ROW_KEYS: [&str; 5] = ["min_line_width_m", "min_clearance_m", "min_via_diameter_over_hole_m", "min_plated_pad_diameter_over_hole_m", "min_unplated_pad_diameter_over_hole_m"];
const ROW_LABELS: [&str; 5] = ["Lines width", "Minimum clearance", "Via: (diameter - drill)", "Plated Pad: (diameter - drill)", "NP Pad: (diameter - drill)"];
const LABEL_W: f32 = 220.0;
const CELL_W: f32 = 84.0;
const NO_VALUE: &str = "--";

const CHOICES: &[ChoiceSpec] = &[ChoiceSpec { label: "Unit:", tip: "", options: &["mm", "um", "cm", "mil", "inch"], default: 0 }];

const TOP: &[Row] = &[Row::Choice(UNIT)];

fn update(form: &mut Form, engine: &Engine) {
    let scale = Units::Length.scale(form.choices[UNIT]);
    let out = ask(engine, "calc.board_class", json!({})).unwrap_or_default();
    form.notes.clear();
    for key in ROW_KEYS {
        for class in 0..CLASS_COUNT {
            let value: &Value = &out["classes"][class][key];
            form.notes.push(if value.is_null() { NO_VALUE.to_owned() } else { g(number(value) / scale) });
        }
    }
}

fn on(form: &mut Form, engine: &Engine, event: Event) {
    if matches!(event, Event::Init | Event::Choice(_)) {
        update(form, engine);
    }
}

fn load(form: &mut Form, s: &PcbCalculatorSettings) {
    form.choices[UNIT] = usize::try_from(s.board_class_units).unwrap_or(0).min(Units::Length.labels().len() - 1);
}

fn save(form: &Form, s: &mut PcbCalculatorSettings) {
    s.board_class_units = form.choices[UNIT] as i32;
}

fn cell(s: &State, content: String, width: f32, strong: bool) -> El {
    let c = &s.theme.c;
    row().w(width)
        .h(space::ROW_H)
        .px(8.0)
        .items_center()
        .child(text(content).font(if strong { ty::LABEL_STRONG } else { ty::FIGURE }).color(if strong { c.ink_muted } else { c.ink }).truncate())
}

fn view(s: &State, calculator: &Calculator, form: &Form) -> El {
    let c = &s.theme.c;
    let card = || col().gap(2.0).padding(16.0).fill(c.panel).radius(radius::PANEL).border(0.5, c.edge);
    let mut header = row().child(cell(s, String::new(), LABEL_W, true));
    for class in 1..=CLASS_COUNT {
        header = header.child(cell(s, format!("Class {class}"), CELL_W, true));
    }
    let mut table = card().child(widgets::section("Note: Values are minimal values", c)).child(header);
    for (index, label) in ROW_LABELS.iter().enumerate() {
        let mut line = row().child(cell(s, (*label).to_owned(), LABEL_W, true));
        for class in 0..CLASS_COUNT {
            line = line.child(cell(s, form.note_text(index * CLASS_COUNT + class).to_owned(), CELL_W, false));
        }
        table = table.child(line);
    }
    col().gap(space::EDGE * 2.0).child(card().child(widgets::rows(s, calculator, form, TOP))).child(table)
}

pub static PANEL: Panel = Panel { slug: "board_class", title: "Board Classes", fields: &[], choices: CHOICES, body: Body::Custom(view), on, load, save };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_classes_follow_the_ipc_table_and_the_unit_rescales_them() {
        let engine = Engine::empty();
        let mut form = Form::new(&PANEL);
        on(&mut form, &engine, Event::Init);
        assert_eq!(form.note_text(0), "0.8");
        assert_eq!(form.note_text(CLASS_COUNT * 2), NO_VALUE);
        assert_eq!(form.note_text(CLASS_COUNT * 2 + 2), "0.45");
        form.choices[UNIT] = 2;
        on(&mut form, &engine, Event::Choice(UNIT));
        assert_eq!(form.note_text(0), "0.08");
    }
}
