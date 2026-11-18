// Port of KiCad 10.0.8 pcbnew/dialogs/panel_setup_rules.cpp.

use rune::{El, TextEdit, col, row, text};
use rune_kit::{Button, ButtonVariant, Kit, TextArea};
use serde_json::{Value, json};

use super::{Body, body_mut};
use crate::shell::State;
use crate::theme::text as ty;

const EDITOR_ROWS: usize = 18;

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

    pub fn view(&self, s: &State, k: &Kit) -> El {
        let c = &s.theme.c;
        let editor = TextArea::new(&self.edit).label("Custom rules").rows(EDITOR_ROWS).on_edit(|s: &mut State| &mut draft(s).edit).build(k);
        let messages = self.messages.iter().map(|(error, message)| text(message.clone()).font(ty::LABEL).color(if *error { c.error } else { c.ink_muted }));
        col()
            .gap(12.0)
            .child(editor)
            .child(row().child(Button::new("Check rule syntax").variant(ButtonVariant::Ghost).on_press(check).build(k)))
            .children(messages)
    }
}

/// `OnCompile`: the messages of the parser for the text in the editor.
fn check(s: &mut State) {
    let text = draft(s).edit.text.clone();
    let Some(engine) = &s.engine else { return };
    let Ok(result) = engine.query("custom_rules.check", &json!({ "text": text })) else { return };
    let messages: Vec<(bool, String)> = result["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| (m["severity"] == "error", m["message"].as_str().unwrap_or_default().to_owned()))
        .collect();
    let d = draft(s);
    d.messages = messages;
}
