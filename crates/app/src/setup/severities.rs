// Port of KiCad 10.0.8 common/dialogs/panel_setup_severities.cpp.

use rune::{El, GrowthSpec, col, row, text};
use rune_kit::{Kit, SegmentedControl};
use serde_json::{Map, Value, json};

use super::{Body, body, body_mut};
use crate::shell::State;
use crate::theme::text as ty;

const SEVERITIES: [&str; 3] = ["error", "warning", "ignore"];
const LABELS: [&str; 3] = ["Error", "Warning", "Ignore"];
const PIN_MAP_LABELS: [&str; 2] = ["From Pin Conflicts Map", "Ignore"];
const ROW_H: f32 = 36.0;

pub struct Rule {
    pub heading: Option<String>,
    pub key: String,
    pub title: String,
    /// The chosen button: an index into `SEVERITIES`, or into `PIN_MAP_LABELS` for the pin map rule.
    pub choice: usize,
    pub pin_map: bool,
}

pub struct Draft {
    pub rules: Vec<Rule>,
}

fn draft(s: &mut State) -> &mut Draft {
    match body_mut(s) {
        Body::Severities(d) => d,
        _ => unreachable!("the current page is Violation Severity"),
    }
}

impl Draft {
    pub fn load(value: &Value) -> Draft {
        let rules = value["rules"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|rule| {
                let severity = rule["severity"].as_str().unwrap_or("error");
                let pin_map = rule["pin_map"].as_bool().unwrap_or(false);
                let choice = match (pin_map, severity) {
                    (true, "ignore") => 1,
                    (true, _) => 0,
                    (false, _) => SEVERITIES.iter().position(|s| *s == severity).unwrap_or(0),
                };
                Rule {
                    heading: rule["heading"].as_str().map(str::to_owned),
                    key: rule["key"].as_str().unwrap_or_default().to_owned(),
                    title: rule["title"].as_str().unwrap_or_default().to_owned(),
                    choice,
                    pin_map,
                }
            })
            .collect();
        Draft { rules }
    }

    /// `TransferDataFromWindow`: every rule, and the pin map rule as an error unless it is ignored.
    pub fn args(&self) -> Value {
        let severities: Map<String, Value> = self
            .rules
            .iter()
            .map(|rule| {
                let severity = match (rule.pin_map, rule.choice) {
                    (true, 1) => "ignore",
                    (true, _) => "error",
                    (false, choice) => SEVERITIES[choice],
                };
                (rule.key.clone(), json!(severity))
            })
            .collect();
        json!({ "severities": severities })
    }

    pub fn view(&self) -> El {
        col().key("severities").growth(GrowthSpec::default()).virtual_rows(
            self.rules.len(),
            ROW_H,
            |s: &State, i| match body(s) {
                Body::Severities(d) => d.rules[i].key.as_str().into(),
                _ => "".into(),
            },
            |s: &State, i| match (body(s), s.setup.as_ref()) {
                (Body::Severities(d), Some(dialog)) => rule_row(s, &dialog.kit, &d.rules[i], i),
                _ => col(),
            },
        )
    }
}

fn rule_row(s: &State, k: &Kit, rule: &Rule, index: usize) -> El {
    let c = &s.theme.c;
    let labels: &[&str] = if rule.pin_map { &PIN_MAP_LABELS } else { &LABELS };
    let choice = SegmentedControl::new(labels, Some(rule.choice))
        .label(rule.title.clone())
        .width(Some(if rule.pin_map { 260.0 } else { 232.0 }))
        .on_pick(move |s: &mut State, picked, _| draft(s).rules[index].choice = picked)
        .build(k);
    let heading = rule.heading.clone().map(|h| row().h(36.0).items_end().pb(6.0).child(text(h).font(ty::MICRO).color(c.ink_muted)));
    col().children(heading).child(
        row()
            .h(ROW_H)
            .gap(12.0)
            .items_center()
            .child(text(rule.title.clone()).font(ty::LABEL).color(c.ink).grow(1.0).min_w(0.0).max_lines(1).truncate())
            .child(choice),
    )
}
