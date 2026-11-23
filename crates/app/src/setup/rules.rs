// Port of KiCad 10.0.8 pcbnew/dialogs/panel_setup_rules.cpp, and of common/scintilla_tricks.cpp (SCINTILLA_TRICKS::onScintillaUpdateUI: the brace highlight of "()") and pcbnew/dialogs/panel_setup_rules_base.cpp (the line number margin).

use kelvin_engine::core::Engine;
use rune::{Color, El, ScrollSpec, Span, TextEdit, col, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit};
use serde_json::{Value, json};

use super::{Body, body_mut};
use crate::shell::State;
use crate::theme::{radius, text as ty};

const EDITOR_H: f32 = 400.0;
const GUTTER_W: f32 = 44.0;

fn line_count(text: &str) -> usize {
    text.matches('\n').count() + 1
}

fn brace_match(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let (open, close, step) = match bytes.get(at)? {
        b'(' => (b'(', b')', 1isize),
        b')' => (b')', b'(', -1),
        _ => return None,
    };
    let mut depth = 1;
    let mut i = at as isize + step;
    while let Some(&c) = usize::try_from(i).ok().and_then(|i| bytes.get(i)) {
        depth += i32::from(c == open) - i32::from(c == close);
        if depth == 0 {
            return Some(i as usize);
        }
        i += step;
    }
    None
}

fn brace_spans(text: &str, caret: usize, light: (Color, Color), bad: Color) -> Vec<Span> {
    let is_brace = |at: usize| matches!(text.as_bytes().get(at), Some(b'(' | b')'));
    let Some(brace) = caret.checked_sub(1).filter(|&before| is_brace(before)).or_else(|| is_brace(caret).then_some(caret)) else { return Vec::new() };
    match brace_match(text, brace) {
        Some(other) => [brace, other].map(|at| Span::new(at, at + 1).color(light.0).bg(light.1, 0.0)).to_vec(),
        None => vec![Span::new(brace, brace + 1).color(bad)],
    }
}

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
                row()
                    .gap(8.0)
                    .child(col().key("rules-gutter").w(GUTTER_W).items_end().a11y_hidden().children((1..=line_count(&self.edit.text)).map(|n| text(n.to_string()).font(ty::MONO).color(c.ink_muted))))
                    .child(
                        col().grow(1.0).min_w(0.0).scroll_x().child(
                            text_input(&self.edit, ty::MONO)
                                .key("custom-rules")
                                .label("Custom rules")
                                .no_wrap()
                                .color(c.ink)
                                .caret(c.accent, c.accent_wash)
                                .spans(brace_spans(&self.edit.text, self.edit.focus, (c.ink, c.ink.alpha(0.2)), c.error))
                                .on_edit(|s: &mut State| &mut draft(s).edit),
                        ),
                    ),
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

#[cfg(test)]
mod tests {
    use super::*;

    const LIGHT: (Color, Color) = (Color::WHITE, Color::BLACK);

    #[test]
    fn the_brace_next_to_the_caret_lights_with_its_partner_and_an_unmatched_one_shows_bad() {
        let text = "(rule \"a\"\n\t(constraint (min 1mm)))";
        assert_eq!(brace_match(text, 0), Some(text.len() - 1));
        assert_eq!(brace_match(text, text.len() - 1), Some(0));
        let inner = text.find("(min").unwrap();
        assert_eq!(brace_match(text, inner), Some(text.find("1mm)").unwrap() + 3));
        let lit = brace_spans(text, 1, LIGHT, Color::BLACK);
        assert_eq!(lit.iter().map(|s| (s.start, s.end)).collect::<Vec<_>>(), [(0, 1), (text.len() as u32 - 1, text.len() as u32)]);
        assert_eq!(lit[0].color, Some(LIGHT.0));
        assert!(brace_spans(text, 3, LIGHT, Color::BLACK).is_empty(), "no brace beside the caret");
        let bad = brace_spans("(a", 0, LIGHT, Color::BLACK);
        assert_eq!(bad.len(), 1);
        assert_eq!(bad[0].color, Some(Color::BLACK));
    }

    #[test]
    fn the_gutter_has_one_number_for_each_line() {
        assert_eq!(line_count(""), 1);
        assert_eq!(line_count("a\nb\n"), 3);
    }
}
