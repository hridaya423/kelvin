// Port of KiCad 10.0.8 pcbnew/dialogs/panel_setup_rules.cpp, and of common/scintilla_tricks.cpp (SCINTILLA_TRICKS::onScintillaUpdateUI: the brace highlight of "()"; onCharHook: the keys of the completion list and Ctrl+/) and pcbnew/dialogs/panel_setup_rules_base.cpp (the line number margin).

use kelvin_engine::core::Engine;
use rune::{Color, Cursor, El, Key, ScrollSpec, Span, TextEdit, col, el, row, text, text_input};
use rune_kit::{Button, ButtonVariant, Kit};
use serde_json::{Value, json};

use super::rules_complete::{self, List, Names, Outcome};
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
    list: Option<List>,
    suppressed: bool,
    seen: usize,
}

const LIST_ROWS: usize = 8;
const LIST_W: f32 = 320.0;

fn names(s: &State) -> Names {
    let Some((_, board)) = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()) else { return Names::default() };
    let project = s.engine.as_ref().and_then(|engine| engine.project.as_ref()).map(|project| &project.file);
    let settings = kelvin_engine::pcb::net_settings::NetSettings::load(project, &board.legacy);
    let mut net_names: Vec<String> = (1..board.net_count() as i32).map(|code| board.net_name(code).to_owned()).filter(|name| !name.is_empty()).collect();
    net_names.sort();
    net_names.dedup();
    Names { net_classes: settings.net_classes.keys().cloned().collect(), net_names }
}

fn typed(s: &mut State) {
    let names = names(s);
    draft(s).typed(&names);
}

fn key(s: &mut State, ev: &rune::KeyEvent) -> bool {
    if ev.is_command(' ') && !ev.mods.shift && !ev.mods.alt {
        let names = names(s);
        draft(s).complete_now(&names);
        return true;
    }
    draft(s).key(ev)
}

fn draft(s: &mut State) -> &mut Draft {
    match body_mut(s) {
        Body::Rules(d) => d,
        _ => unreachable!("the current page is Custom Rules"),
    }
}

impl Draft {
    pub fn load(value: &Value) -> Draft {
        let edit = TextEdit::new(value["text"].as_str().unwrap_or_default());
        let seen = edit.text.len();
        Draft { edit, messages: Vec::new(), list: None, suppressed: false, seen }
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

    fn show(&mut self, outcome: Outcome) {
        self.list = match outcome {
            Outcome::List(list) => Some(list),
            Outcome::OpenQuote => {
                self.edit.insert("\"");
                None
            }
            Outcome::Nothing => None,
        };
        self.seen = self.edit.text.len();
    }

    fn typed(&mut self, names: &Names) {
        let caret = self.edit.range().1;
        let one_char = self.edit.text[..caret].chars().next_back().filter(|c| self.edit.text.len() == self.seen + c.len_utf8());
        let shorter = self.edit.text.len() < self.seen;
        if let Some(c) = one_char {
            if c.is_alphabetic() && self.suppressed {
                self.list = None;
                self.seen = self.edit.text.len();
                return;
            }
            if !c.is_alphabetic() {
                self.suppressed = false;
            }
            self.show(rules_complete::complete(&self.edit.text, caret, names));
        } else if shorter && self.list.is_some() {
            self.show(rules_complete::complete(&self.edit.text, caret, names));
        } else {
            self.list = None;
            self.seen = self.edit.text.len();
        }
    }

    pub(super) fn complete_at_end(&mut self, names: &Names) {
        let end = self.edit.text.len();
        self.edit.set_caret(end);
        self.complete_now(names);
    }

    fn complete_now(&mut self, names: &Names) {
        self.suppressed = false;
        let caret = self.edit.range().1;
        self.show(rules_complete::complete(&self.edit.text, caret, names));
    }

    fn accept(&mut self) {
        if let Some(list) = self.list.take() {
            rules_complete::accept(&mut self.edit, &list);
            self.seen = self.edit.text.len();
        }
    }

    fn key(&mut self, ev: &rune::KeyEvent) -> bool {
        if let Some(list) = self.list.as_mut() {
            match ev.key {
                Key::Escape => {
                    self.list = None;
                    self.suppressed = true;
                    return true;
                }
                Key::Enter | Key::Tab => {
                    self.accept();
                    return true;
                }
                Key::Down => {
                    list.selected = (list.selected + 1).min(list.items.len() - 1);
                    return true;
                }
                Key::Up => {
                    list.selected = list.selected.saturating_sub(1);
                    return true;
                }
                _ => {}
            }
        }
        if ev.mods.ctrl && ev.key == Key::Command('/') {
            rules_complete::toggle_comment(&mut self.edit);
            self.list = None;
            self.seen = self.edit.text.len();
            return true;
        }
        false
    }

    fn popup(&self, c: &crate::theme::Colors) -> Option<El> {
        let list = self.list.as_ref()?;
        let first = list.selected.saturating_sub(LIST_ROWS - 1).min(list.items.len().saturating_sub(LIST_ROWS));
        let rows = list.items.iter().enumerate().skip(first).take(LIST_ROWS).map(|(at, item)| {
            let chosen = at == list.selected;
            el().key(format!("rules-complete-{at}"))
                .h(22.0)
                .px(10.0)
                .items_center()
                .cursor(Cursor::Pointer)
                .role("option")
                .label(item.clone())
                .fill(if chosen { c.accent_wash } else { Color::TRANSPARENT })
                .on_press(move |s: &mut State| {
                    let d = draft(s);
                    if let Some(list) = d.list.as_mut() {
                        list.selected = at;
                    }
                    d.accept();
                })
                .child(text(item.clone()).font(ty::MONO).color(c.ink).max_lines(1).truncate())
        });
        Some(col().key("rules-complete").w(LIST_W).padding(4.0).radius(radius::TIP).fill(c.well).border(1.0, c.edge).pin(None, None, Some(16.0), Some(12.0)).children(rows))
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
                                .on_edit(|s: &mut State| &mut draft(s).edit)
                                .on_input_change(|s: &mut State, _| typed(s))
                                .on_input_key(|s: &mut State, ev, _| key(s, ev)),
                        ),
                    ),
            );
        let messages = self.messages.iter().map(|(error, message)| text(message.clone()).font(ty::LABEL).color(if *error { c.error } else { c.ink_muted }));
        col()
            .gap(12.0)
            .child(el().w_full().h(EDITOR_H).child(editor).children(self.popup(c)))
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

    fn type_text(draft: &mut Draft, text: &str) {
        for c in text.chars() {
            draft.edit.insert(&c.to_string());
            draft.typed(&Names::default());
        }
    }

    fn items(draft: &Draft) -> Vec<&str> {
        draft.list.iter().flat_map(|list| list.items.iter().map(String::as_str)).collect()
    }

    #[test]
    fn typing_opens_the_list_and_enter_accepts_the_chosen_token() {
        let mut draft = Draft::load(&json!({ "text": "" }));
        type_text(&mut draft, "(rule \"a\"\n\t(constraint hol");
        assert_eq!(items(&draft), ["hole_clearance", "hole_size", "hole_to_hole", "physical_hole_clearance"]);
        assert!(draft.key(&rune::KeyEvent { key: Key::Down, mods: Default::default() }));
        assert_eq!(draft.list.as_ref().map(|list| list.selected), Some(1));
        assert!(draft.key(&rune::KeyEvent { key: Key::Enter, mods: Default::default() }));
        assert!(draft.edit.text.ends_with("(constraint hole_size"), "{}", draft.edit.text);
        assert!(draft.list.is_none());
        assert!(!draft.key(&rune::KeyEvent { key: Key::Enter, mods: Default::default() }), "no list, so the key belongs to the editor");
    }

    #[test]
    fn a_condition_opens_its_quote_and_a_property_name_lists_the_functions() {
        let mut draft = Draft::load(&json!({ "text": "" }));
        type_text(&mut draft, "(rule \"a\"\n\t(condition ");
        assert!(draft.edit.text.ends_with("(condition \""), "{}", draft.edit.text);
        type_text(&mut draft, "A.hasNetc");
        assert_eq!(items(&draft), ["hasNetclass('x')"]);
    }

    #[test]
    fn escape_closes_the_list_and_no_letter_opens_it_again_until_a_character_that_is_not_a_letter() {
        let mut draft = Draft::load(&json!({ "text": "" }));
        type_text(&mut draft, "(rule \"a\"\n\t(constraint c");
        assert!(draft.list.is_some());
        assert!(draft.key(&rune::KeyEvent { key: Key::Escape, mods: Default::default() }));
        assert!(draft.list.is_none());
        type_text(&mut draft, "l");
        assert!(draft.list.is_none(), "the next letter does not open the list again");
        type_text(&mut draft, " (");
        assert_eq!(items(&draft), ["max", "min", "opt"]);
    }

    #[test]
    fn deleting_a_letter_updates_an_open_list_and_a_paste_does_not_open_one() {
        let mut draft = Draft::load(&json!({ "text": "" }));
        type_text(&mut draft, "(rule \"a\"\n\t(constraint hol");
        let end = draft.edit.text.len();
        draft.edit.set_selection(end - 2, end);
        draft.edit.insert("");
        draft.typed(&Names::default());
        assert!(items(&draft).contains(&"hole_size") && items(&draft).len() > 4, "{:?}", items(&draft));
        let mut pasted = Draft::load(&json!({ "text": "(rule \"a\"\n\t(constraint " }));
        pasted.edit.set_caret(pasted.edit.text.len());
        pasted.edit.insert("hole");
        pasted.typed(&Names::default());
        assert!(pasted.list.is_none());
    }

    #[test]
    fn the_gutter_has_one_number_for_each_line() {
        assert_eq!(line_count(""), 1);
        assert_eq!(line_count("a\nb\n"), 3);
    }
}
