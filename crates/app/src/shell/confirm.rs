// Port of KiCad 10.0.8 common/confirm.cpp and common/kidialog.cpp.

use std::collections::HashMap;

use rune::{Key, KeyEvent, TextEdit, Tx, col, edit_access, el, row, spacer, text, text_input};
use rune_kit::{Button, ButtonVariant, Checkbox, RadioGroup, RadioItem};

use super::State;
use crate::theme::{Colors, kit, radius, space, text as ty};

const CARD_W: f32 = 440.0;
const CARD_W_MANY_BUTTONS: f32 = 600.0;
const ICON_SIZE: f32 = 32.0;
const ENTRY_W: f32 = 300.0;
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
    pub text: Option<String>,
}

struct Entry {
    label: String,
    edit: TextEdit,
    wide: bool,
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
    cancel_means_cancel: bool,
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
            cancel_means_cancel: true,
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

    pub fn cancel_means_cancel(mut self, cancel_means_cancel: bool) -> Dialog {
        self.cancel_means_cancel = cancel_means_cancel;
        self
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
        (dialog.then)(s, Answer { reply, checked: false, choice: None, text: None });
        return;
    }
    s.confirm.open = Some(Box::new(dialog));
}

pub(crate) fn answer(s: &mut State, reply: Reply) {
    let Some(dialog) = s.confirm.open.take() else { return };
    let dialog = *dialog;
    let checked = dialog.check.as_ref().is_some_and(|check| check.checked);
    if let Some(Check { remember: Some(key), checked: true, .. }) = &dialog.check
        && (!dialog.cancel_means_cancel || reply != Reply::Cancel)
    {
        s.confirm.do_not_show_again.insert(key.clone(), reply);
    }
    let choice = (!dialog.options.is_empty() && reply == Reply::Ok).then_some(dialog.selected);
    let text = dialog.entry.map(|entry| entry.edit.text.clone()).filter(|_| reply == Reply::Ok);
    (dialog.then)(s, Answer { reply, checked, choice, text });
}

pub fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(dialog) = s.confirm.open.as_ref() else { return false };
    let reply = match ev.key {
        Key::Escape => dialog.escape_reply(),
        Key::Enter => dialog.default.or_else(|| dialog.buttons.first().map(|(reply, _)| *reply)),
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
}

pub fn shown_texts(s: &State) -> Option<Shown> {
    let dialog = s.confirm.open.as_ref()?;
    Some(Shown {
        title: s.tr(&dialog.title).to_owned(),
        message: s.tr(&dialog.message).to_owned(),
        extra: dialog.extra.as_deref().map(|extra| s.tr(extra).to_owned()),
        buttons: dialog.buttons.iter().map(|(_, label)| s.tr(label).to_owned()).collect(),
    })
}

pub fn view(s: &State) -> Option<rune::El> {
    let dialog = s.confirm.open.as_ref()?;
    let c = &s.theme.c;
    let k = &kit(c);
    let shown = shown_texts(s)?;
    let mut body = col().grow(1.0).gap(6.0);
    if dialog.entry.is_none() {
        body = body.child(text(shown.message).font(ty::BODY).color(c.ink).wrap());
    }
    if let Some(entry) = &dialog.entry {
        if !entry.label.is_empty() {
            body = body.child(text(s.tr(&entry.label).to_owned()).font(ty::LABEL).color(c.ink_muted));
        }
        let width = if entry.wide { ENTRY_W_WIDE } else { ENTRY_W };
        body = body.child(row().w(width).h(space::CONTROL).px(8.0).items_center().radius(radius::ROW).fill(c.well).child(
            text_input(&entry.edit, ty::BODY)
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
        body = body.child(text(extra).font(ty::LABEL).color(c.ink_muted).wrap());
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
        let variant = if dialog.default == Some(reply) { ButtonVariant::Submit } else { ButtonVariant::Ghost };
        Button::new(label).variant(variant).on_press(move |s: &mut State| answer(s, reply)).build(k).key(format!("confirm-{reply:?}"))
    });
    let title = (!shown.title.is_empty()).then(|| text(shown.title.clone()).font(ty::BODY_STRONG).color(c.ink));
    let card = col()
        .key("confirm-card")
        .w(if dialog.entry.as_ref().is_some_and(|entry| entry.wide) { ENTRY_W_WIDE + 40.0 } else if dialog.buttons.len() > 3 { CARD_W_MANY_BUTTONS } else { CARD_W })
        .padding(20.0)
        .gap(16.0)
        .fill(c.overlay)
        .radius(radius::PANEL)
        .border(0.5, c.edge)
        .shadow(16.0, 48.0, c.shadow)
        .role("alertdialog")
        .label(shown.title)
        .children(title)
        .child(row().gap(space::ROW_PAD + 4.0).items_start().children(glyph(c, dialog.icon)).child(body))
        .child(row().gap(8.0).child(spacer()).children(buttons));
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
        "error" => display_error_message(s, "The file could not be saved.", "The disk is full or the file is read only."),
        "override-lock" => ask_override_lock(s, "The board file is open in another instance (user 'pcb' on 'workshop').", ignore),
        "revert" => confirm_revert(s, "Revert \"pic_programmer.kicad_pcb\" to the last saved state?", ignore),
        "unsaved" => unsaved_changes(s, "Save changes to \"pic_programmer.kicad_pcb\" before closing?", true, |_, _, _| {}),
        "text-entry" => ask_text(s, "Footprint name:", "Create Microwave Footprint", "MS", false, |_, _| {}),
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
