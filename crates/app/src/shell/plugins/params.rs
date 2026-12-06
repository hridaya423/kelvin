use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;

use kelvin_engine::sch::common::unescape_string;
use kelvin_plugins::{Failure, Image, Outcome, Param, ParamKind, SELECTION};
use rune::{Pixels, TextEdit};
use serde_json::{Map, Value};

use super::super::State;
use super::Native;
use super::ghost::result_lines;

const SUGGESTIONS: usize = 6;

pub struct Said {
    pub failure: Option<Failure>,
    pub summary: Vec<String>,
    pub lines: Vec<String>,
    pub cancelled: bool,
    pub files: Vec<PathBuf>,
    pub picture: Option<Pixels>,
}

impl Said {
    pub fn failed(failure: Failure) -> Said {
        Said { failure: Some(failure), summary: Vec::new(), lines: Vec::new(), cancelled: false, files: Vec::new(), picture: None }
    }

    pub fn cancelled() -> Said {
        Said { failure: None, summary: Vec::new(), lines: Vec::new(), cancelled: true, files: Vec::new(), picture: None }
    }

    pub fn of(ran: &Outcome) -> Said {
        if let Err(failure) = &ran.result {
            return Said::failed(failure.clone());
        }
        let files = ran.outputs.files.iter().map(|written| written.path.clone()).collect();
        let picture = ran.outputs.picture.as_deref().and_then(|png| Image::decode(png).ok()).map(|image| {
            let pixels = Pixels::new();
            pixels.set(image.size.0, image.size.1, image.rgba);
            pixels
        });
        let report = kelvin_plugins::outcome(ran);
        let summary: Vec<String> = report["result"]["summary"].as_array().into_iter().flatten().filter_map(|line| line.as_str()).map(str::to_string).collect();
        let lines = if summary.is_empty() { result_lines(&report) } else { Vec::new() };
        Said { failure: None, summary, lines, cancelled: false, files, picture }
    }
}

pub struct Field {
    pub param: Param,
    pub text: TextEdit,
    pub on: bool,
}

impl Field {
    fn new(param: &Param) -> Field {
        let default = param.default.as_ref().filter(|value| param.zero.is_empty() || value.as_f64() != Some(0.0));
        let text = match default {
            Some(Value::String(text)) if text == SELECTION => String::new(),
            Some(Value::String(text)) => text.clone(),
            Some(Value::Number(number)) => match number.as_f64() {
                Some(figure) if figure.fract() == 0.0 => format!("{figure}"),
                _ => number.to_string(),
            },
            _ if param.kind == ParamKind::Choice => param.choices.first().cloned().unwrap_or_default(),
            _ => String::new(),
        };
        Field { param: param.clone(), text: TextEdit::new(text), on: default.and_then(Value::as_bool).unwrap_or(false) }
    }
}

pub struct Panel {
    pub id: String,
    pub fields: Vec<Field>,
    pub said: Option<Said>,
    pub listing: Option<usize>,
    pub pick: usize,
    pub(super) looking: super::preview::Looking,
}

impl Panel {
    pub(super) fn of(native: &Native, id: &str, old: Option<&Panel>) -> Panel {
        let broken = native.broken.iter().find(|broken| broken.id == id).map(|broken| Said::failed(broken.failure.clone()));
        let params = native.plugin(id).map(|plugin| plugin.manifest.params.as_slice()).unwrap_or_default();
        let fields = params
            .iter()
            .map(|param| {
                let mut field = Field::new(param);
                if let Some(kept) = old.and_then(|panel| panel.fields.iter().find(|kept| kept.param.name == param.name && kept.param.kind == param.kind && kept.param.default == param.default)) {
                    field.text = TextEdit::new(kept.text.text.clone());
                    field.on = kept.on;
                }
                field
            })
            .collect();
        Panel { id: id.to_string(), fields, said: broken, listing: None, pick: 0, looking: Default::default() }
    }

    pub(super) fn fingerprint(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        for field in &self.fields {
            field.text.text.hash(&mut hasher);
            field.on.hash(&mut hasher);
        }
        hasher.finish()
    }

    pub fn values(&self) -> Map<String, Value> {
        self.fields
            .iter()
            .filter_map(|field| {
                let value = match field.param.kind {
                    ParamKind::Bool => Value::Bool(field.on),
                    _ if field.text.text.trim().is_empty() => return None,
                    _ => Value::String(field.text.text.trim().to_string()),
                };
                Some((field.param.name.clone(), value))
            })
            .collect()
    }
}

impl State {
    pub(super) fn plugin_values(&self, panel: &Panel) -> Map<String, Value> {
        let mut values = panel.values();
        for field in panel.fields.iter().filter(|field| field.param.kind == ParamKind::Net) {
            let Some(typed) = values.get(&field.param.name).and_then(Value::as_str) else { continue };
            if self.doc.nets.iter().any(|net| net.name == typed) {
                continue;
            }
            if let Some(net) = self.doc.nets.iter().find(|net| unescape_string(&net.name) == typed) {
                values.insert(field.param.name.clone(), Value::String(net.name.clone()));
            }
        }
        values
    }

    pub(super) fn plugin_suggestions(&self, at: usize) -> Vec<String> {
        let Some(field) = self.native.panel.as_ref().and_then(|panel| panel.fields.get(at)) else { return Vec::new() };
        let names: Box<dyn Iterator<Item = String> + '_> = match field.param.kind {
            ParamKind::Net => Box::new(self.doc.nets.iter().map(|net| unescape_string(&net.name))),
            ParamKind::Layer => Box::new(self.doc.layers.iter().map(|layer| layer.name.to_string())),
            _ => return Vec::new(),
        };
        let typed = field.text.text.to_lowercase();
        let mut found: Vec<String> = names.filter(|name| !name.is_empty() && name.to_lowercase().contains(&typed)).collect();
        if found.iter().any(|name| name.to_lowercase() == typed) {
            found = Vec::new();
        }
        found.sort_by_key(|name| (!name.to_lowercase().starts_with(&typed), name.len()));
        found.truncate(SUGGESTIONS);
        found
    }
}
