// Port of KiCad 10.0.8 pcbnew/dialogs/panel_setup_rules.cpp.

use kelvin_engine::core::Engine;
use rune::{El, ScrollSpec, TextEdit, col, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit};
use serde_json::{Value, json};

use super::{Body, body_mut};
use crate::shell::State;
use crate::theme::{radius, text as ty};

const EDITOR_H: f32 = 400.0;

pub struct Draft {
    edit: TextEdit,
    messages: Vec<(bool, String)>,
}

fn draft(s: &mut State) -> &mut Draft {
    match body_mut(s) {
        Body::Rules(d) => d,
        _ => unreachable!("the current page is Custom Rules"),
    }
}

impl Draft {
    pub fn load(value: &Value) -> Draft {
        Draft { edit: TextEdit::new(value["text"].as_str().unwrap_or_default()), messages: Vec::new() }
    }

    pub fn args(&self) -> Value {
        json!({ "text": self.edit.text })
    }

    pub fn compile(&mut self, engine: &Engine) {
        let Ok(result) = engine.query("custom_rules.check", &json!({ "text": self.edit.text })) else { return };
        self.messages = result["messages"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| (m["severity"] == "error", m["message"].as_str().unwrap_or_default().to_owned()))
            .collect();
    }

    pub fn view(&self, s: &State, k: &Kit) -> El {
        let c = &s.theme.c;
        let editor = col()
            .key("rules-editor")
            .w_full()
            .h(EDITOR_H)
            .padding(8.0)
            .radius(radius::TIP)
            .fill(c.well)
            .border(1.0, c.edge)
            .scroll(ScrollSpec { stick_bottom: false })
            .child(
                text_input(&self.edit, ty::MONO)
                    .key("custom-rules")
                    .label("Custom rules")
                    .w_full()
                    .color(c.ink)
                    .caret(c.accent, c.accent_wash)
                    .on_edit(|s: &mut State| &mut draft(s).edit),
            );
        let messages = self.messages.iter().map(|(error, message)| text(message.clone()).font(ty::LABEL).color(if *error { c.error } else { c.ink_muted }));
        col()
            .gap(12.0)
            .child(editor)
            .child(
                row()
                    .gap(8.0)
                    .child(Button::new("Check rule syntax").variant(ButtonVariant::Ghost).on_press(check).build(k))
                    .child(Button::new("Syntax help").variant(ButtonVariant::Ghost).on_press(syntax_help).build(k).key("rules-syntax-help")),
            )
            .children(messages)
    }
}

pub(super) fn syntax_help(s: &mut State) {
    s.open_syntax_help(crate::syntax_help::Document::DrcRules);
}

fn check(s: &mut State) {
    let (Some(engine), Some(d)) = (&s.engine, s.setup.as_mut()) else { return };
    if let Body::Rules(draft) = &mut d.pages[d.current].body {
        draft.compile(engine);
    }
}
