// Port of KiCad 10.0.8 pcb_calculator/calculator_panels/panel_color_code.cpp.

use kelvin_engine::core::Engine;
use kelvin_engine::settings::pcb_calculator_settings::PcbCalculatorSettings;
use rune::{El, col, el, row, text};
use serde_json::json;

use crate::calculator::form::{Body, ChoiceSpec, Event, Form, Panel, Row, ask, number};
use crate::calculator::format::g;
use crate::calculator::{Calculator, widgets};
use crate::shell::State;
use crate::theme::{radius, space, text as ty};

const TOLERANCE: usize = 0;
const BANDS: [(&str, &str, &str); 12] = [
    ("Black", "Black", "#000000"),
    ("Brown", "Brown", "#8b4513"),
    ("Red", "Red", "#e02020"),
    ("Orange", "Orange", "#f08000"),
    ("Yellow", "Yellow", "#f0d000"),
    ("Green", "Green", "#20a020"),
    ("Blue", "Blue", "#2040e0"),
    ("Violet", "Violet", "#8030c0"),
    ("Grey", "Grey", "#808080"),
    ("White", "White", "#ffffff"),
    ("Gold", "Gold", "#cfb53b"),
    ("Silver", "Silver", "#c0c0c0"),
];
const MULTIPLIER_AT: usize = 0;
const TOLERANCE_AT: usize = 12;
const COLUMN_W: f32 = 132.0;

const CHOICES: &[ChoiceSpec] = &[ChoiceSpec { label: "Tolerance", tip: "", options: &["10% / 5%", "<= 2%"], default: 0 }];

const TOP: &[Row] = &[Row::Choice(TOLERANCE)];

fn on(form: &mut Form, engine: &Engine, event: Event) {
    if event != Event::Init {
        return;
    }
    form.notes.clear();
    for (name, _, _) in BANDS {
        let out = ask(engine, "calc.color_code", json!({ "bands": ["Brown", "Black", name] })).unwrap_or_default();
        let multiplier = number(&out["resistance_ohm"]) / 10.0;
        form.notes.push(if multiplier.is_finite() { format!("\u{d7}{}", g(multiplier)) } else { String::new() });
    }
    for (name, _, _) in BANDS {
        let out = ask(engine, "calc.color_code", json!({ "bands": ["Brown", "Black", "Black", name] })).unwrap_or_default();
        let tolerance = number(&out["tolerance_percent"]);
        form.notes.push(if tolerance.is_finite() { format!("\u{b1}{}%", g(tolerance)) } else { String::new() });
    }
}

fn load(form: &mut Form, s: &PcbCalculatorSettings) {
    form.choices[TOLERANCE] = usize::try_from(s.color_code_tolerance).unwrap_or(0).min(1);
}

fn save(form: &Form, s: &mut PcbCalculatorSettings) {
    s.color_code_tolerance = form.choices[TOLERANCE] as i32;
}

fn entry(s: &State, hex: &str, label: String) -> El {
    let c = &s.theme.c;
    row().h(space::ROW_H)
        .gap(8.0)
        .items_center()
        .child(el().size(28.0, 14.0).radius(radius::ROW).fill(rune::color::hex(hex).unwrap_or(rune::Color::TRANSPARENT)).border(0.5, c.edge))
        .child(text(label).font(ty::FIGURE).color(c.ink))
}

fn band(s: &State, title: &str, entries: Vec<(String, String)>) -> El {
    let c = &s.theme.c;
    let mut column = col().w(COLUMN_W).gap(2.0).child(row().h(space::ROW_H).items_center().child(text(title.to_owned()).font(ty::LABEL_STRONG).color(c.ink_muted)));
    for (hex, label) in entries {
        column = column.child(entry(s, &hex, label));
    }
    column
}

fn view(s: &State, calculator: &Calculator, form: &Form) -> El {
    let c = &s.theme.c;
    let card = || col().gap(8.0).padding(16.0).fill(c.panel).radius(radius::PANEL).border(0.5, c.edge);
    let digits = |named: bool| -> Vec<(String, String)> {
        BANDS[..10].iter().enumerate().map(|(digit, (name, _, hex))| ((*hex).to_owned(), if named { format!("{digit}  {name}") } else { digit.to_string() })).collect()
    };
    let multipliers = BANDS.iter().enumerate().map(|(index, (name, _, hex))| ((*hex).to_owned(), format!("{}  {name}", form.note_text(MULTIPLIER_AT + index)))).collect();
    let tolerances = BANDS
        .iter()
        .enumerate()
        .filter(|(index, _)| !form.note_text(TOLERANCE_AT + index).is_empty())
        .map(|(index, (name, _, hex))| ((*hex).to_owned(), format!("{}  {name}", form.note_text(TOLERANCE_AT + index))))
        .collect();
    let mut chart = row().gap(space::EDGE * 2.0).items_start();
    chart = chart.child(band(s, "1st Band", digits(true))).child(band(s, "2nd Band", digits(false))).child(band(s, "3rd Band", digits(false)));
    if form.choices[TOLERANCE] != 0 {
        chart = chart.child(band(s, "4th Band", digits(false)));
    }
    chart = chart.child(band(s, "Multiplier", multipliers)).child(band(s, "Tolerance", tolerances));
    col().gap(space::EDGE * 2.0).child(card().child(widgets::rows(s, calculator, form, TOP))).child(card().child(chart))
}

pub static PANEL: Panel = Panel { slug: "color_code", title: "Color Code", fields: &[], choices: CHOICES, body: Body::Custom(view), on, load, save };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chart_takes_multipliers_and_tolerances_from_the_engine() {
        let engine = Engine::empty();
        let mut form = Form::new(&PANEL);
        on(&mut form, &engine, Event::Init);
        assert_eq!(form.note_text(MULTIPLIER_AT + 2), "\u{d7}100");
        assert_eq!(form.note_text(MULTIPLIER_AT + 10), "\u{d7}0.1");
        assert_eq!(form.note_text(TOLERANCE_AT + 1), "\u{b1}1%");
        assert_eq!(form.note_text(TOLERANCE_AT + 3), "");
    }
}
