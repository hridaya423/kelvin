// Port of KiCad 10.0.8 common/confirm.cpp and common/kidialog.cpp.

use std::collections::HashMap;

use kelvin_engine::library::pattern::PatternMatch;
use kelvin_engine::sch::lib_symbol::str_num_cmp_ignore_case;
use rune::{Cursor, El, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, edit_access, el, icon, row, spacer, text, text_input};
use rune_kit::{Button, ButtonVariant, Checkbox, RadioGroup, RadioItem, glyphs};

use super::chrome::{Weight, button_caps_if, button_if};

use super::State;
use super::confirm_html::{self, Block};
use super::reorderable::Reorderable;
use crate::theme::{Colors, kit, radius, space, text as ty};

const CARD_W: f32 = 440.0;
const CARD_W_MANY_BUTTONS: f32 = 600.0;
const ICON_SIZE: f32 = 32.0;
const ENTRY_W: f32 = 300.0;
const LIST_ROWS: usize = 10;
const EXTRA_LINES: usize = 16;
const COLUMN_W: f32 = 220.0;
const ENTRY_W_WIDE: f32 = 700.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    Ok,
    Yes,
    No,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    None,
    Information,
    Question,
    Warning,
    Error,
}

pub struct Answer {
    pub reply: Reply,
    pub checked: bool,
    pub choice: Option<usize>,
    pub marked: Vec<usize>,
    pub text: Option<String>,
    pub enabled: Option<Vec<String>>,
}

struct Entry {
    label: String,
    edit: TextEdit,
    wide: bool,
}

struct List {
    headers: Vec<String>,
    items: Vec<Vec<String>>,
    filter: TextEdit,
    cursor: Option<usize>,
    sort: bool,
    marks: Option<Vec<bool>>,
    filter_shown: bool,
}

impl List {
    fn visible(&self) -> Vec<usize> {
        let pattern = PatternMatch::wildcard_anchored(&format!("*{}*", self.filter.text.to_lowercase()));
        let mut rows: Vec<usize> = (0..self.items.len()).filter(|&index| pattern.find(&self.items[index][0].to_lowercase()).is_some()).collect();
        if self.sort {
            rows.sort_by(|&a, &b| str_num_cmp_ignore_case(&self.items[a][0], &self.items[b][0]));
        }
        rows
    }
}

struct Details {
    label: &'static str,
    open: bool,
    on_select: std::rc::Rc<dyn Fn(&mut State, usize)>,
}

struct Check {
    label: &'static str,
    checked: bool,
    remember: Option<(String, u32)>,
}

pub struct Dialog {
    title: String,
    message: String,
    extra: Option<String>,
    icon: Icon,
    buttons: Vec<(Reply, String)>,
    default: Option<Reply>,
    check: Option<Check>,
    options: Vec<String>,
    selected: usize,
    entry: Option<Entry>,
    list: Option<List>,
    details: Option<Details>,
    reorder: Option<Reorderable>,
    html: Option<Vec<Block>>,
    cancel_means_cancel: bool,
    mark_required: bool,
    then: Box<dyn FnOnce(&mut State, Answer)>,
}

#[derive(Default)]
pub struct Confirm {
    open: Option<Box<Dialog>>,
    do_not_show_again: HashMap<(String, u32), Reply>,
    apply_to_all: bool,
    last_unsaved_changes: Option<Reply>,
}

impl Confirm {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn clear_do_not_show_again_dialogs(&mut self) {
        self.do_not_show_again.clear();
    }

    pub fn last_unsaved_changes_response(&self) -> Option<Reply> {
        self.last_unsaved_changes
    }
}

impl Dialog {
    pub fn new(title: &str, message: &str, then: impl FnOnce(&mut State, Answer) + 'static) -> Dialog {
        Dialog {
            title: title.to_string(),
            message: message.to_string(),
            extra: None,
            icon: Icon::None,
            buttons: vec![(Reply::Ok, "OK".to_string())],
            default: Some(Reply::Ok),
            check: None,
            options: Vec::new(),
            selected: 0,
            entry: None,
            list: None,
            details: None,
            reorder: None,
            html: None,
            cancel_means_cancel: true,
            mark_required: false,
            then: Box::new(then),
        }
    }

    pub fn of_kind(kind: Icon, message: &str, caption: &str, then: impl FnOnce(&mut State, Answer) + 'static) -> Dialog {
        let caption = match (caption, kind) {
            ("", Icon::Question) => "Question",
            ("", Icon::Warning) => "Warning",
            ("", Icon::Error) => "Error",
            ("", Icon::None | Icon::Information) => "Message",
            (caption, _) => caption,
        };
        Dialog { icon: kind, ..Dialog::new(caption, message, then) }
    }

    pub fn html(mut self, html: &str) -> Dialog {
        let blocks = confirm_html::parse(html);
        self.message = confirm_html::plain(&blocks);
        self.html = Some(blocks);
        self
    }

    pub fn message(mut self, message: &str) -> Dialog {
        self.message = message.to_string();
        self
    }

    pub fn hide_filter(mut self) -> Dialog {
        if let Some(list) = self.list.as_mut() {
            list.filter_shown = false;
        }
        self
    }

    pub fn extra(mut self, extra: &str) -> Dialog {
        if !extra.is_empty() {
            self.extra = Some(extra.to_string());
        }
        self
    }

    pub fn icon(mut self, icon: Icon) -> Dialog {
        self.icon = icon;
        self
    }

    pub fn buttons(mut self, buttons: &[(Reply, &str)], default: Option<Reply>) -> Dialog {
        self.buttons = buttons.iter().map(|(reply, label)| (*reply, label.to_string())).collect();
        self.default = default;
        self
    }

    pub fn show_check_box(mut self, label: &'static str, checked: bool) -> Dialog {
        self.check = Some(Check { label, checked, remember: None });
        self
    }

    pub fn do_not_show_checkbox(mut self, unique_id: &str, line: u32) -> Dialog {
        self.check = Some(Check { label: "Do not show again", checked: false, remember: Some((unique_id.to_string(), line)) });
        self
    }

    pub fn checklist(mut self, items: Vec<String>) -> Dialog {
        let marks = vec![true; items.len()];
        self.list = Some(List { headers: Vec::new(), items: items.into_iter().map(|item| vec![item]).collect(), filter: TextEdit::new(""), cursor: None, sort: false, marks: Some(marks), filter_shown: false });
        self.mark_required = true;
        self
    }

    pub fn items_list(title: &str, message: &str, details_label: &'static str, items: Vec<String>, on_select: impl Fn(&mut State, usize) + 'static, then: impl FnOnce(&mut State, Answer) + 'static) -> Dialog {
        let mut dialog = Dialog::new(title, message, then).buttons(&[(Reply::Ok, "OK"), (Reply::Cancel, "Cancel")], Some(Reply::Ok));
        dialog.list = Some(List { headers: Vec::new(), items: items.into_iter().map(|item| vec![item]).collect(), filter: TextEdit::new(""), cursor: None, sort: false, marks: None, filter_shown: false });
        dialog.details = Some(Details { label: details_label, open: false, on_select: std::rc::Rc::new(on_select) });
        dialog
    }

    pub fn cancel_means_cancel(mut self, cancel_means_cancel: bool) -> Dialog {
        self.cancel_means_cancel = cancel_means_cancel;
        self
    }

    fn nothing_marked(&self) -> bool {
        self.mark_required && matches!(&self.list, Some(List { marks: Some(marks), .. }) if !marks.iter().any(|marked| *marked))
    }

    fn escape_reply(&self) -> Option<Reply> {
        match self.buttons.as_slice() {
            [(reply, _)] => Some(*reply),
            buttons => buttons.iter().map(|(reply, _)| *reply).find(|reply| *reply == Reply::Cancel),
        }
    }
}

pub fn show(s: &mut State, dialog: Dialog) {
    if let Some(Check { remember: Some(key), .. }) = &dialog.check
        && let Some(&reply) = s.confirm.do_not_show_again.get(key)
    {
        (dialog.then)(s, Answer { reply, checked: false, choice: None, marked: Vec::new(), text: None, enabled: None });
        return;
    }
    s.confirm.open = Some(Box::new(dialog));
}

#[cfg(test)]
pub(crate) fn pick_list_row(s: &mut State, at: usize) {
    if let Some(list) = s.confirm.open.as_mut().and_then(|dialog| dialog.list.as_mut()) {
        list.cursor = Some(at);
    }
}

pub(crate) fn answer(s: &mut State, reply: Reply) {
    if reply != Reply::Cancel && s.confirm.open.as_ref().is_some_and(|dialog| dialog.nothing_marked()) {
        return;
    }
    let Some(dialog) = s.confirm.open.take() else { return };
    let dialog = *dialog;
    let checked = dialog.check.as_ref().is_some_and(|check| check.checked);
    if let Some(Check { remember: Some(key), checked: true, .. }) = &dialog.check
        && (!dialog.cancel_means_cancel || reply != Reply::Cancel)
    {
        s.confirm.do_not_show_again.insert(key.clone(), reply);
    }
    let choice = match &dialog.list {
        Some(list) => list.cursor.filter(|_| reply == Reply::Ok),
        None => (!dialog.options.is_empty() && reply == Reply::Ok).then_some(dialog.selected),
    };
    let marked = match &dialog.list {
        Some(List { marks: Some(marks), .. }) if reply != Reply::Cancel => (0..marks.len()).filter(|&index| marks[index]).collect(),
        _ => Vec::new(),
    };
    let text = dialog.entry.map(|entry| entry.edit.text.clone()).filter(|_| reply == Reply::Ok);
    let enabled = dialog.reorder.map(|lists| lists.enabled).filter(|_| reply == Reply::Ok);
    (dialog.then)(s, Answer { reply, checked, choice, marked, text, enabled });
}

pub fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(dialog) = s.confirm.open.as_ref() else { return false };
    let reply = match ev.key {
        Key::Escape => dialog.escape_reply(),
        Key::Enter => dialog.default.or_else(|| dialog.buttons.first().map(|(reply, _)| *reply)),
        Key::Up | Key::Down if dialog.list.is_some() => {
            step_list(s, if ev.key == Key::Down { 1 } else { -1 });
            None
        }
        _ => None,
    };
    if let Some(reply) = reply {
        tx.instant();
        answer(s, reply);
    }
    true
}

pub fn is_ok(s: &mut State, message: &str, then: impl FnOnce(&mut State, bool) + 'static) {
    show(
        s,
        Dialog::new("Confirmation", message, move |s, a| then(s, a.reply == Reply::Ok))
            .icon(Icon::Question)
            .buttons(&[(Reply::Ok, "Yes"), (Reply::Cancel, "No")], Some(Reply::Ok)),
    );
}

pub fn display_error(s: &mut State, text: &str) {
    show(s, Dialog::new("Error", text, |_, _| {}).icon(Icon::Error));
}

pub fn display_error_message(s: &mut State, text: &str, extra_info: &str) {
    show(s, Dialog::new("Error", text, |_, _| {}).icon(Icon::Error).extra(extra_info));
}

pub(crate) fn destructive(label: &str) -> bool {
    ["delete", "remove", "discard", "clear", "erase", "revert", "overwrite"].iter().any(|word| label.to_lowercase().contains(word))
}

pub fn display_save_error(s: &mut State, message: &str) {
    show(
        s,
        Dialog::new("Error", message, |s, a| {
            if a.reply == Reply::Yes {
                s.run(super::keymap::Action::SaveAs);
            }
        })
        .icon(Icon::Error)
        .buttons(&[(Reply::Cancel, "Close"), (Reply::Yes, "Save As\u{2026}")], Some(Reply::Yes)),
    );
}

pub fn html_message_box(s: &mut State, title: &str, text: &str) {
    show(s, Dialog::new(title, "", |_, _| {}).html(text));
}

pub fn html_lines(lines: &str) -> String {
    lines.lines().map(|line| format!("<p>{}</p>", confirm_html::escape(line))).collect()
}

pub fn apply_layout_html(output: &serde_json::Value) -> String {
    let count = |name: &str| output[name].as_u64().unwrap_or(0);
    let mut html = format!("<p>Applied design block layout to {} of {} group(s).</p>", count("applied"), count("groups"));
    if count("skipped") > 0 {
        html += &format!("<p>Skipped {} selected item(s) that are not groups linked to a design block.</p>", count("skipped"));
    }
    let failures = output["failures"].as_array().map(Vec::as_slice).unwrap_or_default();
    if !failures.is_empty() {
        html += "<p>The following groups could not be processed:</p><ul>";
        for failure in failures {
            let name = failure["group"].as_str().filter(|name| !name.is_empty()).unwrap_or("(unnamed group)");
            html += &format!("<li><b>{}</b>: {}</li>", confirm_html::escape(name), confirm_html::escape(failure["reason"].as_str().unwrap_or_default()));
        }
        html += "</ul>";
    }
    if output["netless_copper"].as_bool().unwrap_or(false) {
        html += "<p>Copied copper has no net assigned. Assign nets to connect it.</p>";
    }
    html
}

pub fn display_info_message(s: &mut State, message: &str, extra_info: &str) {
    show(s, Dialog::new("Information", message, |_, _| {}).icon(Icon::Information).extra(extra_info));
}

pub fn ask_override_lock(s: &mut State, message: &str, then: impl FnOnce(&mut State, bool) + 'static) {
    show(
        s,
        Dialog::new("File Open Warning", message, move |s, a| then(s, a.reply == Reply::No))
            .icon(Icon::Error)
            .extra("Interleaved saves may produce very unexpected results.")
            .buttons(&[(Reply::Yes, "Cancel"), (Reply::No, "Open Anyway")], Some(Reply::Yes)),
    );
}

pub fn confirm_revert(s: &mut State, message: &str, then: impl FnOnce(&mut State, bool) + 'static) {
    show(
        s,
        Dialog::new("", message, move |s, a| then(s, a.reply == Reply::Ok))
            .icon(Icon::Warning)
            .extra("Your current changes will be permanently lost.")
            .buttons(&[(Reply::Ok, "Revert"), (Reply::Cancel, "Cancel")], Some(Reply::Ok)),
    );
}

pub fn unsaved_changes(s: &mut State, message: &str, apply_to_all: bool, then: impl FnOnce(&mut State, Reply, bool) + 'static) {
    let mut dialog = Dialog::new("Save Changes?", message, move |s, a| {
        if a.reply != Reply::Cancel || a.checked {
            s.confirm.apply_to_all = a.checked;
        }
        then(s, a.reply, a.checked);
    })
    .icon(Icon::Warning)
    .extra("If you don't save, all your changes will be permanently lost.")
    .buttons(&[(Reply::Yes, "Save"), (Reply::No, "Discard Changes"), (Reply::Cancel, "Cancel")], Some(Reply::Yes));
    if apply_to_all {
        dialog = dialog.show_check_box("Apply to all", s.confirm.apply_to_all);
    }
    show(s, dialog);
}

pub fn handle_unsaved_changes(s: &mut State, message: &str, save: impl FnOnce(&mut State) -> bool + 'static, proceed: impl FnOnce(&mut State) + 'static) {
    unsaved_changes(s, message, false, move |s, reply, _| {
        s.confirm.last_unsaved_changes = Some(reply);
        let go = match reply {
            Reply::Yes => save(s),
            Reply::No => true,
            Reply::Ok | Reply::Cancel => false,
        };
        if go {
            proceed(s);
        }
    });
}

pub fn ok_or_cancel(
    s: &mut State,
    warning: &str,
    message: &str,
    detailed_message: &str,
    ok_label: &str,
    cancel_label: &str,
    apply_to_all: bool,
    then: impl FnOnce(&mut State, Reply, bool) + 'static,
) {
    let ok = if ok_label.is_empty() { "OK" } else { ok_label };
    let cancel = if cancel_label.is_empty() { "Cancel" } else { cancel_label };
    let mut dialog = Dialog::new(warning, message, move |s, a| then(s, a.reply, a.checked))
        .icon(Icon::Warning)
        .extra(detailed_message)
        .buttons(&[(Reply::Ok, ok), (Reply::Cancel, cancel)], Some(Reply::Ok));
    if apply_to_all {
        dialog = dialog.show_check_box("Apply to all", true);
    }
    show(s, dialog);
}

pub fn ask_text(s: &mut State, field_label: &str, caption: &str, default_value: &str, extra_width: bool, then: impl FnOnce(&mut State, Option<String>) + 'static) {
    let mut dialog = Dialog::new(caption, "", move |s, a| then(s, a.text)).buttons(&[(Reply::Ok, "OK"), (Reply::Cancel, "Cancel")], Some(Reply::Ok));
    dialog.entry = Some(Entry { label: field_label.to_string(), edit: TextEdit::new(default_value), wide: extra_width });
    show(s, dialog);
}

pub fn ask_list(
    s: &mut State,
    title: &str,
    headers: &[&str],
    items: Vec<Vec<String>>,
    preselect_text: &str,
    sort_list: bool,
    then: impl FnOnce(&mut State, Option<usize>) + 'static,
) {
    show(s, list_dialog(title, headers, items, preselect_text, sort_list, then));
}

pub fn list_dialog(
    title: &str,
    headers: &[&str],
    items: Vec<Vec<String>>,
    preselect_text: &str,
    sort_list: bool,
    then: impl FnOnce(&mut State, Option<usize>) + 'static,
) -> Dialog {
    let mut dialog = Dialog::new(title, "", move |s, a| then(s, a.choice)).buttons(&[(Reply::Ok, "OK"), (Reply::Cancel, "Cancel")], Some(Reply::Ok));
    let cursor = (!preselect_text.is_empty()).then(|| items.iter().position(|item| item[0] == preselect_text)).flatten();
    dialog.list = Some(List { headers: headers.iter().map(|header| header.to_string()).collect(), items, filter: TextEdit::new(""), cursor, sort: sort_list, marks: None, filter_shown: true });
    dialog
}

pub fn select_many(s: &mut State, title: &str, headers: &[&str], items: Vec<Vec<String>>, then: impl FnOnce(&mut State, Option<Vec<usize>>) + 'static) {
    mark_many(s, title, "", headers, items, false, then);
}

pub fn mark_many(s: &mut State, title: &str, message: &str, headers: &[&str], items: Vec<Vec<String>>, marked: bool, then: impl FnOnce(&mut State, Option<Vec<usize>>) + 'static) {
    let mut dialog = Dialog::new(title, message, move |s, a| then(s, (a.reply == Reply::Ok).then_some(a.marked))).buttons(&[(Reply::Ok, "OK"), (Reply::Cancel, "Cancel")], Some(Reply::Ok));
    let marks = vec![marked; items.len()];
    dialog.list = Some(List { headers: headers.iter().map(|header| header.to_string()).collect(), items, filter: TextEdit::new(""), cursor: None, sort: false, marks: Some(marks), filter_shown: true });
    show(s, dialog);
}

pub(crate) fn mark_rows(s: &mut State, rows: Option<usize>, on: bool) {
    let Some(list) = s.confirm.open.as_mut().and_then(|dialog| dialog.list.as_mut()) else { return };
    let visible = list.visible();
    let Some(marks) = list.marks.as_mut() else { return };
    match rows {
        Some(index) => marks[index] = on,
        None => visible.into_iter().for_each(|index| marks[index] = on),
    }
}

fn step_list(s: &mut State, delta: isize) {
    let Some(list) = s.confirm.open.as_mut().and_then(|dialog| dialog.list.as_mut()) else { return };
    let rows = list.visible();
    if rows.is_empty() {
        return;
    }
    let at = list.cursor.and_then(|cursor| rows.iter().position(|&row| row == cursor));
    let next = match at {
        Some(at) => (at as isize + delta).clamp(0, rows.len() as isize - 1) as usize,
        None => 0,
    };
    list.cursor = Some(rows[next]);
}

pub(crate) fn select_list(s: &mut State, index: usize) {
    let Some(dialog) = s.confirm.open.as_mut() else { return };
    if let Some(list) = dialog.list.as_mut() {
        list.cursor = Some(index);
    }
    if let Some(on_select) = dialog.details.as_ref().map(|details| details.on_select.clone()) {
        on_select(s, index);
    }
}

pub(crate) fn toggle_details(s: &mut State) {
    if let Some(details) = s.confirm.open.as_mut().and_then(|dialog| dialog.details.as_mut()) {
        details.open = !details.open;
    }
}

fn list_view(s: &State, list: &List) -> El {
    let c = &s.theme.c;
    let input = text_input(&list.filter, ty::BODY).color(c.ink)
        .key("confirm-list-filter")
        .label("Filter")
        .single_line()
        .autofocus()
        .grow(1.0)
        .min_w(0.0)
        .placeholder("Filter", c.ink_muted)
        .caret(c.accent, c.accent_wash)
        .on_edit(edit_access(|s: &mut State| &mut s.confirm.open.as_mut().and_then(|dialog| dialog.list.as_mut()).expect("the list is open while its filter shows").filter))
        .on_input_change(|s: &mut State, _| {
            if let Some(list) = s.confirm.open.as_mut().and_then(|dialog| dialog.list.as_mut()) {
                list.cursor = None;
            }
        })
        .on_input_key(|s: &mut State, ev, tx| match ev.key {
            Key::Down | Key::Up => {
                step_list(s, if ev.key == Key::Down { 1 } else { -1 });
                true
            }
            Key::Enter => {
                tx.instant();
                answer(s, Reply::Ok);
                true
            }
            Key::Escape => {
                tx.instant();
                answer(s, Reply::Cancel);
                true
            }
            _ => false,
        });
    let filter = row().h(space::CONTROL).px(8.0).items_center().radius(radius::ROW).fill(c.well).child(input);
    let second = list.headers.len() == 2;
    let cells = |cells: &[String], strong: bool| {
        row().gap(8.0).children(cells.iter().take(list.headers.len().clamp(1, 2)).enumerate().map(|(column, cell)| {
            let font = if strong { ty::LABEL_STRONG } else { ty::LABEL };
            let width = el().min_w(0.0).child(text(cell.clone()).font(font).color(if strong { c.ink_muted } else { c.ink }).truncate());
            if !second { width.grow(1.0) } else if column == 0 { width.w(COLUMN_W) } else { width.grow(1.0) }
        }))
    };
    let header = cells(&list.headers.iter().map(|header| s.tr(header).to_owned()).collect::<Vec<_>>(), true).px(8.0);
    let rows = list.visible();
    let count = rows.len();
    let marks = list.marks.as_deref();
    let kit = kit(c);
    let body = col().key("confirm-list-rows").gap(2.0).children(rows.into_iter().map(|index| {
        let lit = list.cursor == Some(index);
        let marked = marks.map(|marks| marks[index]);
        let row = match marked {
            Some(marked) => row().gap(8.0).items_center().child(Checkbox::new(marked).label(list.items[index][0].clone()).on_toggle(move |s: &mut State| mark_rows(s, Some(index), !marked)).build(&kit).key(format!("confirm-mark-{index}"))),
            None => cells(&list.items[index], false),
        };
        row
            .key(format!("confirm-list-{index}"))
            .h(space::ROW_H)
            .px(8.0)
            .items_center()
            .radius(radius::ROW)
            .cursor(Cursor::Pointer)
            .fill(if lit { c.accent_wash } else { rune::Color::TRANSPARENT })
            .on_press(move |s: &mut State| select_list(s, index))
            .on_double_press(move |s: &mut State| {
                select_list(s, index);
                if s.confirm.open.as_ref().is_some_and(|dialog| dialog.details.is_none()) {
                    answer(s, Reply::Ok);
                }
            })
    }));
    let body = if count > LIST_ROWS { body.max_h((space::ROW_H + 2.0) * LIST_ROWS as f32).scroll(ScrollSpec { stick_bottom: false }) } else { body };
    let tools = marks.map(|marks| {
        let selected = marks.iter().filter(|marked| **marked).count();
        let pill = |key: &'static str, label: &'static str, on: bool| Button::new(s.tr(label).to_owned()).variant(ButtonVariant::Ghost).on_press(move |s: &mut State| mark_rows(s, None, on)).build(&kit).key(key);
        row().gap(8.0).items_center().child(pill("confirm-mark-all", "Select All", true)).child(pill("confirm-mark-none", "Select None", false)).child(spacer()).child(text(format!("{selected} selected")).font(ty::LABEL).color(c.ink_muted))
    });
    col().gap(8.0).w_full().children(list.filter_shown.then_some(filter)).children(tools).child(if marks.is_some() || list.headers.is_empty() { el() } else { header }).child(body)
}

pub fn ask_reorderable(s: &mut State, title: &str, all_items: &[String], enabled_items: &[String], then: impl FnOnce(&mut State, Option<Vec<String>>) + 'static) {
    let mut dialog = Dialog::new(title, "", move |s, a| then(s, a.enabled)).buttons(&[(Reply::Ok, "OK"), (Reply::Cancel, "Cancel")], Some(Reply::Ok));
    dialog.reorder = Some(Reorderable::new(all_items, enabled_items));
    show(s, dialog);
}

fn reorder(s: &mut State, change: fn(&mut Reorderable) -> bool) {
    if let Some(lists) = s.confirm.open.as_mut().and_then(|dialog| dialog.reorder.as_mut()) {
        change(lists);
    }
}

fn reorder_view(s: &State, lists: &Reorderable) -> El {
    let c = &s.theme.c;
    let k = &kit(c);
    let column = |title: &str, items: &[String], selected: isize, enabled: bool| {
        let rows = items.iter().enumerate().map(|(index, item)| {
            let lit = selected == index as isize;
            row()
                .key(format!("confirm-{}-{index}", if enabled { "enabled" } else { "available" }))
                .h(space::ROW_H)
                .px(8.0)
                .items_center()
                .radius(radius::ROW)
                .cursor(Cursor::Pointer)
                .fill(if lit { c.accent_wash } else { rune::Color::TRANSPARENT })
                .on_press(move |s: &mut State| {
                    if let Some(lists) = s.confirm.open.as_mut().and_then(|dialog| dialog.reorder.as_mut()) {
                        if enabled {
                            lists.selected_enabled = index as isize;
                        } else {
                            lists.selected_available = index as isize;
                        }
                    }
                })
                .child(el().grow(1.0).min_w(0.0).child(text(item.clone()).font(ty::LABEL).color(c.ink).truncate()))
        });
        let body = col().gap(2.0).children(rows);
        let body = if items.len() > LIST_ROWS { body.max_h((space::ROW_H + 2.0) * LIST_ROWS as f32).scroll(ScrollSpec { stick_bottom: false }) } else { body };
        col().grow(1.0).min_w(0.0).gap(6.0).child(text(s.tr(title).to_owned()).font(ty::LABEL_STRONG).color(c.ink_muted)).child(body.min_h(space::ROW_H * 6.0))
    };
    let button = |label: &'static str, on: bool, press: fn(&mut State)| {
        Button::new(label).variant(ButtonVariant::Ghost).disabled(!on).on_press(press).build(k).key(format!("confirm-reorder-{label}"))
    };
    let buttons = col()
        .gap(6.0)
        .justify_center()
        .child(button("Add", lists.can_add(), |s| reorder(s, Reorderable::on_add_item)))
        .child(button("Remove", lists.can_remove(), |s| reorder(s, Reorderable::on_remove_item)))
        .child(button("Up", lists.can_remove(), |s| reorder(s, Reorderable::on_move_up)))
        .child(button("Down", lists.can_remove(), |s| reorder(s, Reorderable::on_move_down)));
    row()
        .gap(12.0)
        .w_full()
        .child(column("Available", &lists.available, lists.selected_available, false))
        .child(buttons)
        .child(column("Enabled", &lists.enabled, lists.selected_enabled, true))
}

pub fn select_single_option(s: &mut State, title: &str, message: &str, options: &[&str], then: impl FnOnce(&mut State, Option<usize>) + 'static) {
    let mut dialog =
        Dialog::new(title, message, move |s, a| then(s, a.choice)).buttons(&[(Reply::Ok, "OK"), (Reply::Cancel, "Cancel")], Some(Reply::Ok));
    dialog.options = options.iter().map(|option| option.to_string()).collect();
    show(s, dialog);
}

fn glyph(c: &Colors, icon: Icon) -> Option<rune::El> {
    let (mark, color) = match icon {
        Icon::None => return None,
        Icon::Information => ("i", c.accent),
        Icon::Question => ("?", c.accent),
        Icon::Warning => ("!", c.warning),
        Icon::Error => ("\u{d7}", c.error),
    };
    Some(row().w(ICON_SIZE).h(ICON_SIZE).radius(ICON_SIZE / 2.0).fill(color).items_center().justify_center().child(text(mark).font(ty::BODY_STRONG).color(c.ground)))
}

pub struct Shown {
    pub title: String,
    pub message: String,
    pub extra: Option<String>,
    pub buttons: Vec<String>,
    pub default: Option<Reply>,
}

pub fn shown_texts(s: &State) -> Option<Shown> {
    let dialog = s.confirm.open.as_ref()?;
    Some(Shown {
        title: s.tr(&dialog.title).to_owned(),
        message: s.tr(&dialog.message).to_owned(),
        extra: dialog.extra.as_deref().map(|extra| s.tr(extra).to_owned()),
        buttons: dialog.buttons.iter().map(|(_, label)| s.tr(label).to_owned()).collect(),
        default: dialog.default,
    })
}

pub fn view(s: &State) -> Option<rune::El> {
    let dialog = s.confirm.open.as_ref()?;
    let c = &s.theme.c;
    let k = &kit(c);
    let shown = shown_texts(s)?;
    let mut body = col().grow(1.0).min_w(0.0).gap(6.0);
    if let Some(blocks) = &dialog.html {
        body = body.child(confirm_html::view(c, blocks));
    } else if !shown.message.is_empty() {
        body = body.child(text(shown.message).font(ty::BODY).color(c.ink).wrap_anywhere());
    }
    if let Some(list) = &dialog.list {
        match &dialog.details {
            Some(details) => {
                let chevron = icon(if details.open { &glyphs::CHEVRON_DOWN } else { &glyphs::CARET_RIGHT }, 12.0).color(c.ink_muted);
                let toggle = row().key("confirm-details").h(space::ROW_H).gap(6.0).items_center().cursor(Cursor::Pointer).role("button").label(details.label).on_press(|s: &mut State| toggle_details(s)).child(chevron).child(text(s.tr(details.label).to_owned()).font(ty::LABEL_STRONG).color(c.ink));
                body = body.child(toggle);
                if details.open {
                    body = body.child(list_view(s, list));
                }
            }
            None => body = body.child(list_view(s, list)),
        }
    }
    if let Some(lists) = &dialog.reorder {
        body = body.child(reorder_view(s, lists));
    }
    if let Some(entry) = &dialog.entry {
        if !entry.label.is_empty() {
            body = body.child(text(s.tr(&entry.label).to_owned()).font(ty::LABEL).color(c.ink_muted));
        }
        let width = if entry.wide { ENTRY_W_WIDE } else { ENTRY_W };
        body = body.child(row().w(width).h(space::CONTROL).px(8.0).items_center().radius(radius::ROW).fill(c.well).child(
            text_input(&entry.edit, ty::BODY).color(c.ink)
                .key("confirm-entry")
                .label(entry.label.clone())
                .single_line()
                .autofocus()
                .grow(1.0)
                .min_w(0.0)
                .caret(c.accent, c.accent_wash)
                .on_edit(edit_access(|s: &mut State| &mut s.confirm.open.as_mut().and_then(|dialog| dialog.entry.as_mut()).expect("the entry is open while its input shows").edit))
                .on_input_key(|s: &mut State, ev, tx| match ev.key {
                    Key::Enter => {
                        tx.instant();
                        answer(s, Reply::Ok);
                        true
                    }
                    Key::Escape => {
                        tx.instant();
                        answer(s, Reply::Cancel);
                        true
                    }
                    _ => false,
                }),
        ));
    }
    if let Some(extra) = shown.extra {
        let long = extra.lines().count() > EXTRA_LINES;
        let block = col().child(text(extra).font(ty::LABEL).color(c.ink_muted).wrap_anywhere());
        body = body.child(if long { block.max_h(space::ROW_H * LIST_ROWS as f32).scroll(ScrollSpec { stick_bottom: false }).key("confirm-extra") } else { block });
    }
    if !dialog.options.is_empty() {
        let mut group = RadioGroup::new();
        for (index, option) in dialog.options.iter().enumerate() {
            group = group.item(RadioItem::new(option.clone(), index == dialog.selected).on_select(move |s: &mut State| {
                if let Some(dialog) = s.confirm.open.as_mut() {
                    dialog.selected = index;
                }
            }));
        }
        body = body.child(group.build(k).key("confirm-options"));
    }
    if let Some(check) = &dialog.check {
        body = body.child(
            Checkbox::new(check.checked)
                .label(check.label)
                .on_toggle(|s: &mut State| {
                    if let Some(Check { checked, .. }) = s.confirm.open.as_mut().and_then(|dialog| dialog.check.as_mut()) {
                        *checked = !*checked;
                    }
                })
                .build(k)
                .key("confirm-check"),
        );
    }
    let buttons = dialog.buttons.iter().zip(shown.buttons).map(|((reply, _), label)| {
        let reply = *reply;
        let key = format!("confirm-{reply:?}");
        let enabled = reply == Reply::Cancel || !dialog.nothing_marked();
        let button = if dialog.default == Some(reply) && destructive(&label) {
            button_if(k, key, &label, Weight::Primary, enabled)
        } else if dialog.default == Some(reply) {
            button_caps_if(k, c, key, &label, vec!["Enter".to_owned()], Weight::Primary, enabled).default_button()
        } else {
            button_if(k, key, &label, Weight::Secondary, enabled)
        };
        button.on_press(move |s: &mut State| answer(s, reply))
    });
    let heading = if shown.title.is_empty() {
        match dialog.icon {
            Icon::Error => "Error",
            Icon::Warning => "Warning",
            Icon::Information => "Information",
            Icon::Question => "Question",
            Icon::None => "Confirm",
        }
        .to_owned()
    } else {
        shown.title.clone()
    };
    let header = row().h(space::DIALOG_HEADER_H).px(space::DIALOG_PAD).items_center().child(text(heading).font(ty::BODY_STRONG).color(c.ink));
    let footer = row().h(space::DIALOG_FOOTER_H).px(space::DIALOG_PAD).gap(space::BUTTON_GAP).items_center().border_sides([0.5, 0.0, 0.0, 0.0], c.rule).child(spacer()).children(buttons);
    let card = col()
        .key("confirm-card")
        .w(if dialog.entry.as_ref().is_some_and(|entry| entry.wide) { ENTRY_W_WIDE + 40.0 } else if dialog.buttons.len() > 3 || dialog.list.is_some() || dialog.reorder.is_some() { CARD_W_MANY_BUTTONS } else { CARD_W })
        .fill(c.overlay)
        .radius(radius::PANEL)
        .border(0.5, c.edge)
        .shadow(16.0, 48.0, c.shadow)
        .clip_rounded(radius::PANEL)
        .role("alertdialog")
        .label(shown.title)
        .child(header)
        .child(el().h(0.5).fill(c.rule))
        .child(row().gap(space::ROW_PAD + 4.0).items_start().px(space::DIALOG_PAD).py(space::DIALOG_PAD).children(glyph(c, dialog.icon)).child(body))
        .child(footer);
    let escape = dialog.escape_reply();
    Some(
        el().key("confirm-scrim")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(c.scrim)
            .modal_tx(false, move |s: &mut State, tx| {
                if let Some(reply) = escape {
                    tx.instant();
                    answer(s, reply);
                }
            })
            .center()
            .child(card),
    )
}

pub fn scene(s: &mut State, kind: &str) {
    let ignore = |_: &mut State, _: bool| {};
    match kind {
        "is-ok" => is_ok(s, "Delete the selected 3 items?", ignore),
        "error" => display_save_error(s, &super::words::save_failure("pic_programmer.kicad_pcb: Access is denied. (os error 5)", false)),
        "override-lock" => ask_override_lock(s, "The board file is open in another instance (user 'pcb' on 'workshop').", ignore),
        "revert" => confirm_revert(s, "Revert \"pic_programmer.kicad_pcb\" to the last saved state?", ignore),
        "unsaved" => unsaved_changes(s, "Save changes to \"pic_programmer.kicad_pcb\" before closing?", true, |_, _, _| {}),
        "text-entry" => ask_text(s, "Footprint name:", "Create Microwave Footprint", "MS", false, |_, _| {}),
        "list" => ask_list(
            s,
            "Add Dielectric Layer",
            &["Layer", "Material"],
            ["prepreg 1080", "core 0.2", "FR4 1.6", "prepreg 2116", "core 0.5"].iter().map(|name| vec![name.to_string(), "FR4".to_string()]).collect(),
            "",
            true,
            |_, _| {},
        ),
        "reorder" => {
            let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
            ask_reorderable(s, "Select Columns", &names(&["Name", "Description", "Value", "Footprint", "Datasheet"]), &names(&["Name", "Description"]), |_, _| {});
        }
        "html-message" => html_message_box(
            s,
            "Apply Design Block Layout",
            "<p>Applied design block layout to 1 of 2 group(s).</p><p>Skipped 1 selected item(s) that are not groups linked to a design block.</p><p>The following groups could not be processed:</p><ul><li><b>Left channel</b>: design block has no saved PCB layout</li><li><b>(unnamed group)</b>: group is empty</li></ul>",
        ),
        "select" => select_single_option(s, "Choose a layer", "Move the selection to:", &["F.Cu", "In1.Cu", "In2.Cu", "B.Cu"], |_, _| {}),
        "do-not-show" => show(
            s,
            Dialog::of_kind(Icon::Warning, "The footprint is locked. Move it anyway?", "", |_, _| {})
                .buttons(&[(Reply::Ok, "Move"), (Reply::Cancel, "Cancel")], Some(Reply::Ok))
                .do_not_show_checkbox("move_locked", 1),
        ),
        _ => {}
    }
}

#[cfg(test)]
#[path = "confirm_tests.rs"]
mod tests;
