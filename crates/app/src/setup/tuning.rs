// Port of KiCad 10.0.8 pcbnew/dialogs/panel_setup_tuning_patterns.cpp.

use kelvin_engine::core::setup::TUNING_KINDS;
use kelvin_engine::libeval::units::EdaUnits;
use rune::{El, TextEdit, col, text};
use rune_kit::{Checkbox, Kit, SegmentedControl};
use serde_json::{Map, Value, json};

use super::fields::{INPUT_W, Length, Number, input, labelled, units_label};
use super::{Body, body_mut};
use crate::shell::State;
use crate::theme::text as ty;

const HEADINGS: [&str; 3] =
    ["Default Properties for Single Track Tuning", "Default Properties for Differential Pairs", "Default Properties for Differential Pair Skews"];
const CORNERS: [&str; 2] = ["Chamfer", "Fillet"];

pub struct Kind {
    min_amplitude: Length,
    max_amplitude: Length,
    spacing: Length,
    fillet: bool,
    radius: Number,
    single_sided: bool,
}

pub struct Draft {
    pub kinds: Vec<Kind>,
}

fn draft(s: &mut State) -> &mut Draft {
    match body_mut(s) {
        Body::Tuning(d) => d,
        _ => unreachable!("the current page is Length-tuning Patterns"),
    }
}

impl Draft {
    pub fn load(value: &Value, units: EdaUnits) -> Draft {
        let kinds = TUNING_KINDS
            .iter()
            .map(|(name, _, _)| {
                let v = &value[*name];
                Kind {
                    min_amplitude: Length::new(v["min_amplitude"].as_i64(), units),
                    max_amplitude: Length::new(v["max_amplitude"].as_i64(), units),
                    spacing: Length::new(v["spacing"].as_i64(), units),
                    fillet: v["corner_style"] == "fillet",
                    radius: Number::new(v["corner_radius_percentage"].as_f64().unwrap_or(0.0), (f64::MIN, f64::MAX)),
                    single_sided: v["single_sided"].as_bool().unwrap_or(false),
                }
            })
            .collect();
        Draft { kinds }
    }

    pub fn args(&self, units: EdaUnits) -> Result<Value, (String, String)> {
        let out: Map<String, Value> = TUNING_KINDS
            .iter()
            .zip(&self.kinds)
            .map(|((name, _, _), kind)| {
                let entry = json!({
                    "min_amplitude": kind.min_amplitude.get(units).unwrap_or(0),
                    "max_amplitude": kind.max_amplitude.get(units).unwrap_or(0),
                    "spacing": kind.spacing.get(units).unwrap_or(0),
                    "corner_style": if kind.fillet { "fillet" } else { "chamfer" },
                    "corner_radius_percentage": kind.radius.get().round() as i64,
                    "single_sided": kind.single_sided,
                });
                ((*name).to_owned(), entry)
            })
            .collect();
        Ok(Value::Object(out))
    }

    pub fn view(&self, s: &State, k: &Kit, units: EdaUnits) -> El {
        let c = &s.theme.c;
        let unit = units_label(units);
        let sections = self.kinds.iter().zip(HEADINGS).enumerate().map(|(i, (kind, heading))| {
            let field = |key: &'static str, edit: &TextEdit, pick: fn(&mut Kind) -> &mut TextEdit| {
                input(k, edit, format!("{}.{key}", TUNING_KINDS[i].0), false, INPUT_W, move |s: &mut State| pick(&mut draft(s).kinds[i]))
            };
            let corner = SegmentedControl::new(&CORNERS, Some(usize::from(kind.fillet)))
                .label("Corner style")
                .width(Some(INPUT_W + 60.0))
                .on_pick(move |s: &mut State, picked, _| draft(s).kinds[i].fillet = picked == 1)
                .build(k);
            col()
                .gap(8.0)
                .child(text(heading).font(ty::MICRO).color(c.ink_muted))
                .child(labelled(c, "Minimum amplitude (A):", field("min_amplitude", &kind.min_amplitude.edit, |k| &mut k.min_amplitude.edit), Some(unit)))
                .child(labelled(c, "Maximum amplitude (A):", field("max_amplitude", &kind.max_amplitude.edit, |k| &mut k.max_amplitude.edit), Some(unit)))
                .child(labelled(c, "Spacing (s):", field("spacing", &kind.spacing.edit, |k| &mut k.spacing.edit), Some(unit)))
                .child(labelled(c, "Corner style:", corner, None))
                .child(labelled(c, "Radius (r):", field("corner_radius_percentage", &kind.radius.edit, |k| &mut k.radius.edit), Some("%")))
                .child(
                    Checkbox::new(kind.single_sided)
                        .label("Single-sided")
                        .on_toggle(move |s: &mut State| {
                            let kind = &mut draft(s).kinds[i];
                            kind.single_sided = !kind.single_sided;
                        })
                        .build(k),
                )
        });
        col().gap(24.0).children(sections)
    }
}
