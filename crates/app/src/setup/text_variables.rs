// Port of KiCad 10.0.8 common/dialogs/panel_text_variables.cpp.

use rune::{El, TextEdit, col, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit};
use serde_json::{Map, Value, json};

use super::fields::input;
use super::{Body, Fault, body_mut};
use crate::shell::{State, icons};
use crate::theme::text as ty;

const NAME_W: f32 = 200.0;
const VALUE_W: f32 = 340.0;

pub struct Draft {
    pub rows: Vec<(TextEdit, TextEdit)>,
}

fn draft(s: &mut State) -> &mut Draft {
    match body_mut(s) {
        Body::TextVariables(d) => d,
        _ => unreachable!("the current page is Text Variables"),
    }
}

impl Draft {
    pub fn load(value: &Value) -> Draft {
        let rows = value["variables"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, value)| (TextEdit::new(name), TextEdit::new(value.as_str().unwrap_or_default())))
            .collect();
        Draft { rows }
    }

    /// `TransferDataFromWindow`: an empty name stops the page; a later row with the same name wins.
    pub fn args(&self) -> Result<Value, (String, String)> {
        let mut variables = Map::new();
        for (index, (name, value)) in self.rows.iter().enumerate() {
            if name.text.is_empty() {
                return Err((format!("variables[{index}].name"), "Variable name cannot be empty.".into()));
            }
            variables.insert(name.text.clone(), json!(value.text));
        }
        Ok(json!({ "variables": variables }))
    }

    pub fn view(&self, s: &State, k: &Kit, fault: Option<&Fault>) -> El {
        let c = &s.theme.c;
        let header = row()
            .gap(8.0)
            .child(text("Variable Name").font(ty::MICRO).color(c.ink_muted).w(NAME_W))
            .child(text("Text Substitution").font(ty::MICRO).color(c.ink_muted).w(VALUE_W));
        let rows = self.rows.iter().enumerate().map(|(i, (name, value))| {
            let invalid = fault.is_some_and(|f| f.field == format!("variables[{i}].name"));
            row()
                .key(format!("textvar-{i}"))
                .gap(8.0)
                .items_center()
                .child(input(k, name, format!("variables[{i}].name"), invalid, NAME_W, move |s: &mut State| &mut draft(s).rows[i].0))
                .child(input(k, value, format!("variables[{i}].value"), false, VALUE_W, move |s: &mut State| &mut draft(s).rows[i].1))
                .child(
                    IconButton::new(&icons::REMOVE)
                        .variant(IconButtonVariant::Ghost)
                        .label("Delete Text Variable")
                        .on_press(move |s: &mut State| {
                            draft(s).rows.remove(i);
                        })
                        .build(k),
                )
        });
        let empty = self.rows.is_empty().then(|| text("The project has no text variables.").font(ty::BODY).color(c.ink_muted));
        col()
            .gap(8.0)
            .children((!self.rows.is_empty()).then_some(header))
            .children(rows)
            .children(empty)
            .child(
                row().pt(4.0).child(
                    Button::new("Add Text Variable")
                        .icon(&icons::ADD)
                        .variant(ButtonVariant::Ghost)
                        .on_press(|s: &mut State| draft(s).rows.push((TextEdit::new(""), TextEdit::new(""))))
                        .build(k),
                ),
            )
    }
}
