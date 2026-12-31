use rune::{El, Key, col, row, text};
use rune_kit::TextArea;

use super::edit::SOURCE;
use super::{Docs, Draft, Format, docs};
use crate::shell::chrome::{Weight, button, pill, tool_button};
use crate::shell::view_strip::separator;
use crate::shell::{State, icons};
use crate::theme::{radius, space, step, text as ty};

const LINE_H: f32 = 17.5;
const SOURCE_PAD: f32 = 16.0;
const PALETTE_ROOM: f32 = space::CONTROL + 2.0 * space::EDGE;

type Tool = (Format, &'static rune::Icon, &'static str, &'static str);

const TOOLS: [&[Tool]; 3] = [
    &[(Format::Heading, &icons::HEADING, "Heading", "Make the lines a heading, then a smaller one"), (Format::Bold, &icons::BOLD, "Bold", ""), (Format::Italic, &icons::ITALIC, "Italic", ""), (Format::Code, &icons::CODE, "Code", "")],
    &[(Format::Bullets, &icons::BULLETS, "Bulleted list", ""), (Format::Numbers, &icons::NUMBERS, "Numbered list", ""), (Format::Tasks, &icons::TASKS, "Task list", ""), (Format::Quote, &icons::QUOTE, "Quote", "")],
    &[(Format::Link, &icons::LINK, "Link", "A link to a page or a web address"), (Format::Part, &icons::PART, "Link to a part", "Selects the part on the board when pressed"), (Format::Table, &icons::TABLE, "Table", "")],
];

pub(super) fn palette(s: &State) -> El {
    let c = &s.theme.c;
    let mut items = Vec::new();
    for (group, tools) in TOOLS.iter().enumerate() {
        if group > 0 {
            items.push(separator(s, format!("docs-tools-gap-{group}")));
        }
        for &(format, glyph, name, help) in tools.iter() {
            let words = if help.is_empty() { s.tr(name).to_owned() } else { format!("{}: {}", s.tr(name), s.tr(help)) };
            items.push(tool_button(c, format!("docs-tool-{format:?}"), glyph, space::ICON_BUTTON, false).label(s.tr(name)).help(words).preserve_focus_on_press(true).on_press_tx(move |s: &mut State, tx| s.docs_format(format, tx)));
        }
    }
    pill(c).key("docs-tools").px(step::S1).gap(space::STRIP_GAP).children(items)
}

pub(super) fn source(s: &State, draft: &Draft, height: f32) -> El {
    let rows = (((height - 2.0 * SOURCE_PAD - PALETTE_ROOM) / LINE_H).floor() as usize).max(4);
    let area = TextArea::new(&draft.edit)
        .width(None)
        .label(s.tr("Page source"))
        .placeholder(s.tr("Write in Markdown"))
        .auto_grow(rows, rows)
        .on_edit(|s: &mut State| &mut docs(s).draft.get_or_insert_with(|| Draft { edit: rune::TextEdit::new(""), opened: String::new(), changed_on_disk: false }).edit)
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
        .build(&s.theme.kit)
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
    let Some(draft) = d.draft.as_ref() else {
        let parent = d.page().filter(|page| page.starts_with(&format!("{}/", kelvin_engine::project::book::DOC_DIR))).map(str::to_owned);
        let new_page = button(kit, "docs-new", s.tr("New page"), Weight::Secondary).help(s.tr(if parent.is_some() { "Add a page under this one" } else { "Add a page to the index" })).on_press_tx(move |s: &mut State, tx| s.docs_begin_page(parent.clone(), tx));
        let edit = d.text.is_some().then(|| button(kit, "docs-edit", s.tr("Edit"), Weight::Secondary).help(format!("{} ({})", s.tr("Edit this page"), if cfg!(target_os = "macos") { "⌘E" } else { "Ctrl+E" })).on_press_tx(|s: &mut State, tx| s.docs_edit(tx)));
        return [super::publish::button_with_menu(s, d.publishing, layer), new_page].into_iter().chain(edit).collect();
    };
    let state = text(s.tr(if draft.dirty() { "Unsaved changes" } else { "Saved" })).font(ty::LABEL).color(if draft.dirty() { c.ink } else { c.ink_muted });
    let save = draft.dirty().then(|| button(kit, "docs-save", s.tr("Save"), Weight::Primary).help(s.tr("Save the page")).help_keys(s.keymap.caps(crate::shell::keymap::Action::Save)).on_press(|s: &mut State| {
        s.docs_save();
    }));
    let done = button(kit, "docs-done", s.tr("Done"), Weight::Secondary).help(format!("{} (Esc)", s.tr("Save and show the page"))).on_press(|s: &mut State| s.docs_done());
    std::iter::once(state).chain(save).chain(std::iter::once(done)).collect()
}
