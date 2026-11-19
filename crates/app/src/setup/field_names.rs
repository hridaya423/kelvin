// Port of KiCad 10.0.8 eeschema/dialogs/panel_template_fieldnames.cpp for the project templates.

use rune::{Color, El, Icon, TextEdit, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, IconButton, IconButtonVariant, Kit};
use serde_json::{Value, json};

use super::fields::input;
use super::{Body, Dialog, body_mut};
use crate::shell::{State, icons};
use crate::theme::{radius, text as ty};

const NAME_W: f32 = 260.0;
const FLAG_W: f32 = 64.0;
const ROW_W: f32 = NAME_W + 2.0 * FLAG_W + 2.0 * 8.0 + 4.0;
const PROMPT_W: f32 = 440.0;
const EXTENDED: &str = "This may result in what appears to be duplicate field names but are actually unique names differing only by \
                        white space characters.  Removing the white space characters will have no effect on existing symbol field names.";

pub struct Row {
    name: TextEdit,
    visible: bool,
    url: bool,
    kept: bool,
}

pub struct Draft {
    rows: Vec<Row>,
    selected: Option<usize>,
    asking: Option<usize>,
}

/// `wxString::Trim` on both ends: the characters of C's `isspace`.
fn trimmed(name: &str) -> &str {
    name.trim_matches(|ch: char| ch.is_ascii_whitespace() || ch == '\x0b')
}

fn draft(s: &mut State) -> &mut Draft {
    match body_mut(s) {
        Body::FieldNames(d) => d,
        _ => unreachable!("the current page is Field Name Templates"),
    }
}

impl Draft {
    pub fn load(value: &Value) -> Draft {
        let rows: Vec<Row> = value["templates"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|entry| Row {
                name: TextEdit::new(entry["name"].as_str().unwrap_or_default()),
                visible: entry["visible"].as_bool().unwrap_or(false),
                url: entry["url"].as_bool().unwrap_or(false),
                kept: false,
            })
            .collect();
        let selected = (!rows.is_empty()).then_some(0);
        Draft { rows, selected, asking: None }
    }

    /// `TransferDataFromWindow`: the first name with white space at an end that the user has not answered for becomes
    /// the question, and OK waits for it.
    pub fn ask(&mut self) -> bool {
        self.asking = self.rows.iter().position(|r| !r.kept && !r.name.text.is_empty() && trimmed(&r.name.text) != r.name.text);
        self.asking.is_some()
    }

    pub fn args(&self) -> Value {
        let templates: Vec<Value> = self.rows.iter().map(|r| json!({ "name": r.name.text, "visible": r.visible, "url": r.url })).collect();
        json!({ "templates": templates })
    }

    pub fn view(&self, s: &State, k: &Kit) -> El {
        let c = &s.theme.c;
        let head = |label: &'static str, w: f32| row().w(w).child(text(label).font(ty::MICRO).color(c.ink_muted));
        let header = row().gap(8.0).px(2.0).child(head("Name", NAME_W).pl(10.0)).child(head("Visible", FLAG_W)).child(head("URL", FLAG_W));
        let rows = self.rows.iter().enumerate().map(|(i, r)| {
            let flag = |on: bool, label: &'static str, pick: fn(&mut Row) -> &mut bool| {
                row().w(FLAG_W).child(Checkbox::new(on).label(label).hide_label().on_toggle(move |s: &mut State| {
                    let d = draft(s);
                    d.selected = Some(i);
                    let value = pick(&mut d.rows[i]);
                    *value = !*value;
                }).build(k))
            };
            row()
                .key(format!("fieldname-{i}"))
                .w(ROW_W)
                .gap(8.0)
                .padding(2.0)
                .items_center()
                .radius(radius::ROW)
                .fill(if self.selected == Some(i) { c.active } else { Color::TRANSPARENT })
                .on_press(move |s: &mut State| draft(s).selected = Some(i))
                .child(input(k, &r.name, format!("templates[{i}].name"), false, NAME_W, move |s: &mut State| {
                    let d = draft(s);
                    d.selected = Some(i);
                    &mut d.rows[i].name
                }))
                .child(flag(r.visible, "Visible", |r| &mut r.visible))
                .child(flag(r.url, "URL", |r| &mut r.url))
        });
        let empty = self.rows.is_empty().then(|| text("The project has no field name templates.").font(ty::BODY).color(c.ink_muted));
        let at = self.selected.filter(|&i| i < self.rows.len());
        let button = |glyph: &'static Icon, label: &'static str, enabled: bool, press: fn(&mut Draft)| {
            IconButton::new(glyph).variant(IconButtonVariant::Ghost).label(label).disabled(!enabled).on_press(move |s: &mut State| press(draft(s))).build(k)
        };
        col()
            .gap(8.0)
            .child(text("Project Field Name Templates").font(ty::LABEL_STRONG).color(c.ink))
            .children((!self.rows.is_empty()).then_some(header))
            .children(rows)
            .children(empty)
            .child(
                row()
                    .pt(4.0)
                    .gap(4.0)
                    .child(button(&icons::ADD, "Add Field", true, add))
                    .child(button(&icons::MOVE_UP, "Move up", at.is_some_and(|i| i > 0), move_up))
                    .child(button(&icons::MOVE_DOWN, "Move down", at.is_some_and(|i| i + 1 < self.rows.len()), move_down))
                    .child(button(&icons::REMOVE, "Delete Field", at.is_some(), delete)),
            )
    }
}

pub(super) fn scene(s: &mut State) {
    let d = draft(s);
    for (name, visible, url) in [("Manufacturer", true, false), ("MPN", false, false), ("Supplier Link", false, true)] {
        d.rows.push(Row { name: TextEdit::new(name), visible, url, kept: false });
    }
    d.selected = Some(1);
}

pub(super) fn scene_space(s: &mut State) {
    scene(s);
    draft(s).rows[2].name = TextEdit::new("Supplier Link ");
}

/// `OnAddButtonClick`: an "Untitled Field", not visible, at the end.
fn add(d: &mut Draft) {
    d.rows.push(Row { name: TextEdit::new("Untitled Field"), visible: false, url: false, kept: false });
    d.selected = Some(d.rows.len() - 1);
}

fn move_up(d: &mut Draft) {
    if let Some(i) = d.selected.filter(|&i| i > 0 && i < d.rows.len()) {
        d.rows.swap(i, i - 1);
        d.selected = Some(i - 1);
    }
}

fn move_down(d: &mut Draft) {
    if let Some(i) = d.selected.filter(|&i| i + 1 < d.rows.len()) {
        d.rows.swap(i, i + 1);
        d.selected = Some(i + 1);
    }
}

/// `OnDeleteButtonClick`: the selected row; the selection stays at its index, or the row above at the end.
fn delete(d: &mut Draft) {
    if let Some(i) = d.selected.filter(|&i| i < d.rows.len()) {
        d.rows.remove(i);
        d.selected = if d.rows.is_empty() { None } else { Some(i.min(d.rows.len() - 1)) };
    }
}

/// "Remove White Space" trims the name, "Keep White Space" keeps it; then OK goes on.
fn answer(s: &mut State, remove: bool) {
    let d = draft(s);
    if let Some(at) = d.asking.take() {
        let row = &mut d.rows[at];
        if remove {
            row.name = TextEdit::new(trimmed(&row.name.text).to_owned());
        } else {
            row.kept = true;
        }
    }
    s.apply_setup();
}

/// KiCad's warning for a name with white space at an end. Closing it is "Keep White Space", as `wxID_CANCEL` is.
pub fn prompt(s: &State, d: &Dialog) -> Option<El> {
    let Body::FieldNames(draft) = &d.pages[d.current].body else { return None };
    let at = draft.asking?;
    let c = &s.theme.c;
    let k = &d.kit;
    let message = format!("The field name '{}' contains trailing and/or leading white space.", draft.rows[at].name.text);
    let card = col()
        .key("fieldname-space")
        .w(PROMPT_W)
        .padding(20.0)
        .gap(12.0)
        .fill(c.overlay)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .role("alertdialog")
        .label("Warning")
        .child(text("Warning").font(ty::BODY_STRONG).color(c.ink))
        .child(text(message).font(ty::BODY).color(c.ink).wrap())
        .child(text(EXTENDED).font(ty::LABEL).color(c.ink_muted).wrap())
        .child(
            row()
                .mt(8.0)
                .gap(8.0)
                .justify_end()
                .child(Button::new("Keep White Space").variant(ButtonVariant::Ghost).on_press(|s: &mut State| answer(s, false)).build(k))
                .child(Button::new("Remove White Space").variant(ButtonVariant::Submit).on_press(|s: &mut State| answer(s, true)).build(k)),
        );
    Some(
        el().key("fieldname-space-scrim")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(c.scrim)
            .modal_tx(false, |s: &mut State, tx| {
                tx.instant();
                answer(s, false);
            })
            .center()
            .child(card),
    )
}
