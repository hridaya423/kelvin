// Port of KiCad 10.0.8 eeschema/dialogs/dialog_sim_command.cpp (the pages and the fields of the Simulation Analysis dialog, and the command that they write).

use std::collections::{BTreeMap, BTreeSet};

use rune::TextEdit;
use serde_json::{Value, json};

use super::{TITLE, sim};
use crate::shell::State;

const TEXTS: [&str; 19] = [
    "ac.points", "ac.start", "ac.stop", "sp.points", "sp.start", "sp.stop", "dc.start1", "dc.stop1", "dc.incr1", "dc.start2", "dc.stop2", "dc.incr2", "tran.step", "tran.final", "tran.initial", "tran.max_step", "noise.points", "noise.start", "noise.stop",
];

pub struct Form {
    pub new_tab: bool,
    pub title: String,
    pub types: Vec<(String, String)>,
    pub page: String,
    pub texts: BTreeMap<String, TextEdit>,
    pub flags: BTreeMap<String, bool>,
    pub choices: BTreeMap<String, String>,
    pub custom: TextEdit,
    pub filter: TextEdit,
    pub nets: Vec<String>,
    pub sources: BTreeMap<String, Vec<String>>,
    pub noise_sources: Vec<String>,
    pub signals: Vec<String>,
    pub selected: BTreeSet<String>,
    pub error: Option<String>,
    pub previous: String,
}

impl Form {
    fn load(reply: &Value, previous: &str, signals: Vec<String>) -> Form {
        let list = |value: &Value| -> Vec<String> { value.as_array().into_iter().flatten().filter_map(|item| item.as_str().map(str::to_owned)).collect() };
        let mut form = Form {
            new_tab: reply["new_tab"].as_bool().unwrap_or(false),
            title: reply["title"].as_str().unwrap_or(TITLE).to_owned(),
            types: reply["types"].as_array().into_iter().flatten().map(|kind| (kind["page"].as_str().unwrap_or_default().to_owned(), kind["label"].as_str().unwrap_or_default().to_owned())).collect(),
            page: reply["page"].as_str().unwrap_or("op").to_owned(),
            texts: BTreeMap::new(),
            flags: BTreeMap::new(),
            choices: BTreeMap::new(),
            custom: TextEdit::new(""),
            filter: TextEdit::new(""),
            nets: list(&reply["nets"]),
            sources: reply["sources"].as_object().into_iter().flatten().map(|(kind, names)| (kind.clone(), list(names))).collect(),
            noise_sources: list(&reply["noise_sources"]),
            signals,
            selected: BTreeSet::new(),
            error: None,
            previous: previous.to_owned(),
        };
        for (page, fields) in reply["fields"].as_object().into_iter().flatten() {
            for (name, value) in fields.as_object().into_iter().flatten() {
                let key = format!("{page}.{name}");
                match value {
                    Value::Bool(flag) => {
                        form.flags.insert(key, *flag);
                    }
                    Value::Array(_) => form.selected = list(value).into_iter().collect(),
                    Value::String(text) if key == "custom.text" => form.custom = TextEdit::new(text),
                    Value::String(text) if TEXTS.contains(&key.as_str()) => {
                        form.texts.insert(key, TextEdit::new(text));
                    }
                    Value::String(text) => {
                        form.choices.insert(key, text.clone());
                    }
                    _ => {}
                }
            }
        }
        form
    }

    pub fn text(&self, key: &str) -> &str {
        self.texts.get(key).map_or("", |edit| edit.text.as_str())
    }

    pub fn choice(&self, key: &str) -> &str {
        self.choices.get(key).map_or("", String::as_str)
    }

    pub fn flag(&self, key: &str) -> bool {
        self.flags.get(key).copied().unwrap_or(false)
    }

    pub fn fields(&self) -> Value {
        let page = self.page.as_str();
        let mut fields = serde_json::Map::new();
        let own = |key: &&String| key.starts_with(page) && key[page.len()..].starts_with('.');
        for key in self.texts.keys().filter(own) {
            fields.insert(key[page.len() + 1..].to_owned(), json!(self.text(key)));
        }
        for (key, value) in self.choices.iter().filter(|(key, _)| own(key)) {
            fields.insert(key[page.len() + 1..].to_owned(), json!(value));
        }
        for (key, value) in self.flags.iter().filter(|(key, _)| own(key)) {
            fields.insert(key[page.len() + 1..].to_owned(), json!(value));
        }
        match page {
            "fft" => {
                fields.insert("signals".to_owned(), json!(self.signals.iter().filter(|signal| self.selected.contains(*signal)).collect::<Vec<_>>()));
            }
            "custom" => {
                fields.insert("text".to_owned(), json!(self.custom.text));
            }
            _ => {}
        }
        Value::Object(fields)
    }
}

impl State {
    pub fn simulator_analysis_open(&mut self, new_tab: bool) {
        let simulator = sim(self);
        let current = simulator.run.as_ref().map_or(simulator.command.text.trim(), |run| run.command.as_str()).to_owned();
        let command = if new_tab || current.is_empty() { "*".to_owned() } else { current.clone() };
        let signals = simulator.run.as_ref().map(|run| run.signals.clone()).unwrap_or_default();
        let reply = self.engine.as_ref().map(|engine| engine.query("sim.command_form", &json!({ "command": command })));
        match reply {
            Some(Ok(reply)) => sim(self).analysis = Some(Box::new(Form::load(&reply, if new_tab { "" } else { &current }, signals))),
            Some(Err(error)) => self.toast(TITLE, error.to_string(), false),
            None => {}
        }
    }

    fn analysis_mut(&mut self) -> Option<&mut Form> {
        sim(self).analysis.as_deref_mut()
    }

    pub fn simulator_analysis_page(&mut self, page: &str) {
        if let Some(form) = self.analysis_mut() {
            form.page = page.to_owned();
            form.error = None;
        }
    }

    pub fn simulator_analysis_choose(&mut self, key: &str, value: &str) {
        if let Some(form) = self.analysis_mut() {
            form.choices.insert(key.to_owned(), value.to_owned());
        }
    }

    pub fn simulator_analysis_flip(&mut self, key: &str) {
        if let Some(form) = self.analysis_mut() {
            let flag = form.flag(key);
            form.flags.insert(key.to_owned(), !flag);
        }
    }

    pub fn simulator_analysis_signal(&mut self, signal: &str) {
        if let Some(form) = self.analysis_mut() {
            if !form.selected.remove(signal) {
                form.selected.insert(signal.to_owned());
            }
        }
    }

    pub fn simulator_analysis_swap(&mut self) {
        let Some(form) = self.analysis_mut() else { return };
        for name in ["start", "stop", "incr"] {
            let (first, second) = (format!("dc.{name}1"), format!("dc.{name}2"));
            let (a, b) = (form.text(&first).to_owned(), form.text(&second).to_owned());
            form.texts.insert(first, TextEdit::new(&b));
            form.texts.insert(second, TextEdit::new(&a));
        }
        for name in ["type", "source"] {
            let (first, second) = (format!("dc.{name}1"), format!("dc.{name}2"));
            let (a, b) = (form.choice(&first).to_owned(), form.choice(&second).to_owned());
            form.choices.insert(first, b);
            form.choices.insert(second, a);
        }
    }

    pub fn simulator_analysis_cancel(&mut self) {
        sim(self).analysis = None;
    }

    pub fn simulator_analysis_apply(&mut self) {
        let Some(form) = sim(self).analysis.as_deref() else { return };
        let arguments = json!({ "page": form.page, "fields": form.fields(), "previous": form.previous });
        let new_tab = form.new_tab;
        let Some(reply) = self.engine.as_ref().map(|engine| engine.query("sim.command_build", &arguments)) else { return };
        match reply {
            Err(error) => {
                let message = match error {
                    kelvin_engine::core::CommandError::Argument { reason, .. } => reason,
                    other => other.to_string(),
                };
                if let Some(form) = self.analysis_mut() {
                    form.error = Some(message);
                }
            }
            Ok(reply) => {
                let command = reply["command"].as_str().unwrap_or_default().to_owned();
                sim(self).analysis = None;
                if new_tab {
                    self.simulator_new_tab();
                }
                sim(self).command = TextEdit::new(&command);
                self.simulator_run();
            }
        }
    }
}
