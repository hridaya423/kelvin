// Port of KiCad 10.0.8 pcbnew/dialogs/panel_setup_teardrops.cpp.

use kelvin_engine::core::setup::TEARDROP_TARGETS;
use kelvin_engine::libeval::units::EdaUnits;
use rune::{El, TextEdit, col, text};
use rune_kit::{Checkbox, Kit};
use serde_json::{Map, Value, json};

use super::fields::{INPUT_W, Length, Number, input, labelled, units_label};
use super::{Body, body_mut};
use crate::shell::State;
use crate::theme::text as ty;

/// The ranges of `m_spLenPercent`, `m_spWidthPercent` and `m_spTeardropHDPercent`.
const LENGTH_PERCENT: (f64, f64) = (20.0, 100.0);
const WIDTH_PERCENT: (f64, f64) = (60.0, 100.0);
const FILTER_PERCENT: (f64, f64) = (0.0, 100.0);

/// Each target's heading, the dimension that its percentages refer to, and the label of its two-track option.
const TARGETS: [(&str, &str, &str); 3] = [
    ("Default Properties for Round Shapes", "d", "Allow teardrop to span two track segments"),
    ("Default Properties for Rectangular Shapes", "w", "Allow teardrop to span track segments"),
    ("Properties for Track-to-Track Teardrops", "w", "Allow teardrop to span track segments"),
];

pub struct Target {
    best_length: Number,
    max_length: Length,
    best_width: Number,
    max_width: Length,
    prefer_zone_connection: Option<bool>,
    filter: Number,
    allow_two_tracks: bool,
    curved_edges: bool,
}

pub struct Draft {
    pub targets: Vec<Target>,
}

fn draft(s: &mut State) -> &mut Draft {
    match body_mut(s) {
        Body::Teardrops(d) => d,
        _ => unreachable!("the current page is Teardrops"),
    }
}

impl Draft {
    pub fn load(value: &Value, units: EdaUnits) -> Draft {
        let targets = TEARDROP_TARGETS
            .iter()
            .map(|(name, _)| {
                let v = &value[*name];
                let ratio = |key: &str| v[key].as_f64().unwrap_or(0.0) * 100.0;
                Target {
                    best_length: Number::new(ratio("length_ratio"), LENGTH_PERCENT),
                    max_length: Length::new(v["max_length"].as_i64(), units),
                    best_width: Number::new(ratio("width_ratio"), WIDTH_PERCENT),
                    max_width: Length::new(v["max_width"].as_i64(), units),
                    prefer_zone_connection: v["prefer_zone_connection"].as_bool(),
                    filter: Number::new(ratio("width_to_size_filter_ratio"), FILTER_PERCENT),
                    allow_two_tracks: v["allow_two_tracks"].as_bool().unwrap_or(true),
                    curved_edges: v["curved_edges"].as_bool().unwrap_or(false),
                }
            })
            .collect();
        Draft { targets }
    }

    pub fn args(&self, units: EdaUnits) -> Result<Value, (String, String)> {
        let mut out = Map::new();
        for ((name, _), target) in TEARDROP_TARGETS.iter().zip(&self.targets) {
            let mut entry = json!({
                "max_length": target.max_length.get(units).unwrap_or(0),
                "max_width": target.max_width.get(units).unwrap_or(0),
                "length_ratio": target.best_length.get() / 100.0,
                "width_ratio": target.best_width.get() / 100.0,
                "width_to_size_filter_ratio": target.filter.get() / 100.0,
                "curved_edges": target.curved_edges,
                "allow_two_tracks": target.allow_two_tracks,
            });
            if let Some(prefer) = target.prefer_zone_connection {
                entry["prefer_zone_connection"] = json!(prefer);
            }
            out.insert((*name).to_owned(), entry);
        }
        Ok(Value::Object(out))
    }

    pub fn view(&self, s: &State, k: &Kit, units: EdaUnits) -> El {
        let c = &s.theme.c;
        let unit = units_label(units);
        let sections = self.targets.iter().zip(TARGETS).enumerate().map(|(i, (target, (heading, hint, two_tracks)))| {
            let percent = format!("%( {hint} )");
            let number = |key: &'static str, edit: &TextEdit, pick: fn(&mut Target) -> &mut TextEdit| {
                input(k, edit, format!("{}.{key}", TEARDROP_TARGETS[i].0), false, INPUT_W, move |s: &mut State| pick(&mut draft(s).targets[i]))
            };
            let check = |label: &'static str, on: bool, flip: fn(&mut Target)| {
                Checkbox::new(on).label(label).on_toggle(move |s: &mut State| flip(&mut draft(s).targets[i])).build(k)
            };
            col()
                .gap(8.0)
                .child(text(heading).font(ty::MICRO).color(c.ink_muted))
                .child(labelled(c, "Best length (L):", number("length_ratio", &target.best_length.edit, |t| &mut t.best_length.edit), Some(percent.as_str())))
                .child(labelled(c, "Maximum length (L):", number("max_length", &target.max_length.edit, |t| &mut t.max_length.edit), Some(unit)))
                .child(labelled(c, "Best width (W):", number("width_ratio", &target.best_width.edit, |t| &mut t.best_width.edit), Some(percent.as_str())))
                .child(labelled(c, "Maximum width (W):", number("max_width", &target.max_width.edit, |t| &mut t.max_width.edit), Some(unit)))
                .children(target.prefer_zone_connection.map(|on| {
                    check("Prefer zone connection", on, |t| t.prefer_zone_connection = t.prefer_zone_connection.map(|on| !on))
                }))
                .child(labelled(c, "Track width limit:", number("width_to_size_filter_ratio", &target.filter.edit, |t| &mut t.filter.edit), Some(percent.as_str())))
                .child(check(two_tracks, target.allow_two_tracks, |t| t.allow_two_tracks = !t.allow_two_tracks))
                .child(check("Curved edges", target.curved_edges, |t| t.curved_edges = !t.curved_edges))
        });
        col().gap(24.0).children(sections)
    }
}
