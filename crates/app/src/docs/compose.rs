use rune::{El, Key, col, row, text};
use rune_kit::TextArea;

use super::edit::SOURCE;
use super::{Docs, Draft, Format, docs};
use crate::shell::State;
use crate::shell::chrome::{Weight, button};
use crate::theme::{radius, space, step, text as ty};

const LINE_H: f32 = 17.5;
const SOURCE_PAD: f32 = 16.0;
pub(super) const PALETTE_ROOM: f32 = space::CONTROL + 2.0 * space::EDGE;

pub(super) fn source(s: &State, draft: &Draft, height: f32) -> El {
    let rows = (((height - 2.0 * SOURCE_PAD - PALETTE_ROOM) / LINE_H).floor() as usize).max(4);
    let mut kit = s.theme.kit.clone();
    kit.ty.ui = ty::MONO;
    let area = TextArea::new(&draft.edit)
        .width(None)
        .label(s.tr("Page source"))
        .placeholder(s.tr("Write in Markdown"))
        .auto_grow(rows, rows)
        .on_edit(|s: &mut State| &mut docs(s).draft.get_or_insert_with(|| Draft::of(String::new())).edit)
        .on_change(|s: &mut State, _| s.docs_changed())
        .on_key(|s: &mut State, ev: &rune::KeyEvent, tx| match ev.key {
            Key::Escape => {
                s.docs_done();
                tx.focus_when_shown("docs-edit", true);
                true
            }
            Key::Command('b') if !ev.mods.shift => {
                s.docs_format(Format::Bold, tx);
                true
            }
            Key::Command('i') if !ev.mods.shift => {
                s.docs_format(Format::Italic, tx);
                true
            }
            _ => false,
        })
        .build(&kit)
        .key(SOURCE);
    col().key("docs-source-pane").grow(1.0).min_w(0.0).padding(SOURCE_PAD).child(area)
}

pub(super) fn changed_on_disk(s: &State, d: &Docs) -> Option<El> {
    let c = &s.theme.c;
    let draft = d.draft.as_ref().filter(|draft| draft.changed_on_disk)?;
    let page = d.page().unwrap_or_default();
    let words = s.tr_with("%s changed on disk after you opened it. Saving now would replace that version.", &[page]);
    let words = if draft.dirty() { words } else { s.tr_with("%s changed on disk after you opened it.", &[page]) };
    Some(
        row().key("docs-changed-on-disk").gap(step::S2).items_center().mx(SOURCE_PAD).mt(step::S2).px(step::S2H).py(step::S1H).radius(radius::ROW).fill(c.well)
            .child(text(words).font(ty::LABEL).color(c.warning).grow(1.0).min_w(0.0).wrap())
            .child(button(&s.theme.kit, "docs-take-disk", s.tr("Load the file"), Weight::Secondary).help(s.tr("Drop your changes and show the file as it is on disk")).on_press(|s: &mut State| s.docs_take_disk()))
            .child(button(&s.theme.kit, "docs-keep-mine", s.tr("Keep my version"), Weight::Danger).help(s.tr("Replace the file on disk with your version")).on_press(|s: &mut State| s.docs_keep_mine())),
    )
}

pub(super) fn bar_actions(s: &State, d: &Docs, layer: &mut Vec<El>) -> Vec<El> {
    let c = &s.theme.c;
    let kit = &s.theme.kit;
    let Some(draft) = d.draft.as_ref() else { return vec![super::publish::button_with_menu(s, d.publishing, layer)] };
    let state = text(s.tr(if draft.dirty() { "Unsaved changes" } else { "Saved" })).font(ty::LABEL).color(if draft.dirty() { c.ink } else { c.ink_muted });
    let save = draft.dirty().then(|| button(kit, "docs-save", s.tr("Save"), Weight::Primary).help(s.tr("Save the page")).help_keys(s.keymap.caps(crate::shell::keymap::Action::Save)).on_press(|s: &mut State| {
        s.docs_save();
    }));
    let discard = draft.changed().then(|| button(kit, "docs-discard", s.tr("Discard"), Weight::Secondary).help(s.tr("Leave the editor with the page as it was before you pressed Edit")).on_press_tx(|s: &mut State, tx| {
        s.docs_discard();
        tx.focus_when_shown("docs-edit", true);
    }));
    std::iter::once(state).chain(discard).chain(save).collect()
}
