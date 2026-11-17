use kelvin_engine::core::Engine;
use kelvin_engine::settings::pcb_calculator_settings::PcbCalculatorSettings;
use rune::{El, TextEdit};
use serde_json::Value;

use super::format::{double_from_string, g};
use super::units::Units;
use crate::shell::State;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Input,
    Output,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Alert {
    None,
    Warning,
    Error,
}

#[derive(Clone, Copy)]
pub struct FieldSpec {
    pub label: &'static str,
    pub tip: &'static str,
    pub units: Units,
    pub suffix: &'static str,
    pub default: &'static str,
    pub wide: bool,
    pub access: Access,
}

impl FieldSpec {
    pub const fn input(label: &'static str, tip: &'static str, units: Units, default: &'static str) -> FieldSpec {
        FieldSpec { label, tip, units, suffix: "", default, wide: false, access: Access::Input }
    }

    pub const fn output(label: &'static str, tip: &'static str, units: Units) -> FieldSpec {
        FieldSpec { label, tip, units, suffix: "", default: "", wide: false, access: Access::Output }
    }

    pub const fn wide(self) -> FieldSpec {
        FieldSpec { wide: true, ..self }
    }

    pub const fn suffix(self, suffix: &'static str) -> FieldSpec {
        FieldSpec { suffix, ..self }
    }
}

pub struct ChoiceSpec {
    pub label: &'static str,
    pub tip: &'static str,
    pub options: &'static [&'static str],
    pub default: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    Init,
    Edit(usize),
    Unit(usize),
    Choice(usize),
    Press(usize),
}

#[derive(Clone, Copy)]
pub enum Row {
    Section(&'static str),
    Field(usize),
    Radio { field: usize, choice: usize, option: usize },
    Choice(usize),
    Check(usize),
    Pick { field: usize, list: super::lists::List, title: &'static str },
    Button { label: &'static str, id: usize },
    Note(fn(&Form) -> String),
    Text(fn(&Form) -> String),
    Help(fn() -> String),
    Gap,
}

pub enum Body {
    Rows(&'static [&'static [Row]]),
    Custom(fn(&State, &super::Calculator, &Form) -> El),
}

pub struct Panel {
    pub slug: &'static str,
    pub title: &'static str,
    pub fields: &'static [FieldSpec],
    pub choices: &'static [ChoiceSpec],
    pub body: Body,
    pub on: fn(&mut Form, &Engine, Event),
    pub load: fn(&mut Form, &PcbCalculatorSettings),
    pub save: fn(&Form, &mut PcbCalculatorSettings),
}

pub struct Field {
    pub edit: TextEdit,
    pub unit: usize,
}

pub struct Form {
    pub panel: &'static Panel,
    pub fields: Vec<Field>,
    pub choices: Vec<usize>,
    pub notes: Vec<String>,
    pub suffixes: Vec<Option<String>>,
    pub disabled: Vec<bool>,
    pub alerts: Vec<Alert>,
    pub memory: Vec<f64>,
    pub master: Option<usize>,
}

impl Form {
    pub fn new(panel: &'static Panel) -> Form {
        Form {
            panel,
            fields: panel.fields.iter().map(|f| Field { edit: TextEdit::new(f.default), unit: 0 }).collect(),
            choices: panel.choices.iter().map(|c| c.default).collect(),
            notes: Vec::new(),
            suffixes: vec![None; panel.fields.len()],
            disabled: vec![false; panel.fields.len()],
            alerts: vec![Alert::None; panel.fields.len()],
            memory: Vec::new(),
            master: None,
        }
    }

    pub fn text(&self, field: usize) -> &str {
        &self.fields[field].edit.text
    }

    pub fn set_text(&mut self, field: usize, text: impl Into<String>) {
        self.fields[field].edit.replace_text(text.into());
    }

    pub fn number(&self, field: usize) -> f64 {
        double_from_string(self.text(field))
    }

    pub fn si(&self, field: usize) -> f64 {
        self.panel.fields[field].units.to_si(self.number(field), self.fields[field].unit)
    }

    pub fn abs_si(&self, field: usize) -> f64 {
        self.si(field).abs()
    }

    pub fn put(&mut self, field: usize, si: f64) {
        let spec = &self.panel.fields[field];
        let shown = spec.units.from_si(si, self.fields[field].unit);
        self.set_text(field, g(shown));
    }

    pub fn put_text(&mut self, field: usize, text: &str) {
        self.set_text(field, text);
    }

    pub fn note(&mut self, index: usize, text: impl Into<String>) {
        if self.notes.len() <= index {
            self.notes.resize(index + 1, String::new());
        }
        self.notes[index] = text.into();
    }

    pub fn note_text(&self, index: usize) -> &str {
        self.notes.get(index).map_or("", String::as_str)
    }

    pub fn unit_label(&self, field: usize) -> String {
        let spec = &self.panel.fields[field];
        match (&self.suffixes[field], spec.units) {
            (Some(suffix), _) => suffix.clone(),
            (None, Units::Fixed) => spec.suffix.to_owned(),
            (None, units) => units.labels().get(self.fields[field].unit).copied().unwrap_or("").to_owned(),
        }
    }

    pub fn reset(&mut self) {
        for (field, spec) in self.fields.iter_mut().zip(self.panel.fields) {
            field.edit.replace_text(spec.default);
            field.unit = 0;
        }
        for (choice, spec) in self.choices.iter_mut().zip(self.panel.choices) {
            *choice = spec.default;
        }
    }
}

pub fn ask(engine: &Engine, name: &str, args: Value) -> Result<Value, String> {
    engine.query(name, &args).map_err(|error| error.to_string())
}

pub fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or(f64::NAN)
}
