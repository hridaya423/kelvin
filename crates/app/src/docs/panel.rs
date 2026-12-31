use kelvin_engine::project::book::{self, Entry};
use rune::{Color, Cursor, El, Key, col, row, spacer, text};
use rune_kit::TextInput;

use super::tree::{self, Held, INDENT};
use super::{At, Docs, NEW_PAGE, docs};
use crate::shell::chrome::{Cut, group_label, icon_button, scrolled, weighted};
use crate::shell::dock::files;
use crate::shell::keymap::Action;
use crate::shell::layers_panel::tab_button;
use crate::shell::{State, icons};
use crate::theme::{radius, space, step, text as ty};

const ADD_W: f32 = 20.0;
const OUTLINE_SHARE: f32 = 0.4;
const OUTLINE_DEEPEST: usize = 3;

pub fn header(s: &State) -> El {
    let c = &s.theme.c;
    let covered = files::chosen(s);
    let name = s.tr("Pages");
    let title = if files::offered(s) { tab_button(s, name, !covered, |s| files::choose(s, false)) } else { text(name).font(ty::LABEL_STRONG).color(c.ink).pl(space::ROW_PAD) };
    let count = s.docs.as_ref().map(|d| text((usize::from(!d.book.lists(book::HOME)) + d.book.chapters().filter(|chapter| chapter.page.is_some()).count() + d.book.unlisted.len()).to_string()).font(ty::FIGURE).color(c.ink));
    let add = (!covered).then(|| {
        icon_button(c, "docs-add".into(), &icons::ADD, space::ROW_H, false).label(s.tr("New page")).help(s.tr("Add a page to the index")).on_press_tx(|s: &mut State, tx| s.docs_begin_page(None, tx))
    });
    let hide = if covered {
        files::hide(s)
    } else {
        icon_button(c, "docs-hide".into(), &icons::PANEL_HIDE, space::ROW_H, false).label(s.tr("Hide the sidebar")).help(s.tr("Hide the sidebar")).help_keys(s.keymap.caps(Action::ToggleLeftDock)).on_press(|s: &mut State| s.run(Action::ToggleLeftDock))
    };
    row().h(space::CONTROL).px(space::STRIP_PAD).gap(step::HALF).items_center().children(files::tab(s)).child(title).children(count).child(spacer()).children(add).child(hide)
}

fn page_row(s: &State, d: &Docs, key: String, title: &str, number: Option<&str>, depth: usize, target: At, present: bool) -> El {
    let c = &s.theme.c;
    let on = d.at == target;
    let ink = if present { c.ink } else { c.ink_muted };
    let words = if present { title.to_owned() } else { s.tr_with("%s, not written yet", &[title]) };
    row().key(key)
        .h(space::ROW_H)
        .pl(space::ROW_PAD + depth as f32 * INDENT)
        .pr(space::ROW_PAD)
        .gap(step::S2)
        .items_center()
        .radius(radius::ROW)
        .fill(if on { c.active } else { Color::TRANSPARENT })
        .hover(c.hover)
        .press(c.pressed)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("link")
        .focus_selected(on)
        .label(words.clone())
        .help(words)
        .on_press_tx(move |s: &mut State, tx| {
            if !std::mem::take(&mut docs(s).dragged) {
                s.docs_go(target.clone(), tx);
            }
        })
        .children(number.map(|number| text(number).font(ty::FIGURE).color(c.ink_muted)))
        .child(weighted(title, ty::LABEL, ty::LABEL_STRONG, on, ink).grow(1.0).min_w(0.0))
}

pub(super) fn entry_key(at: usize) -> String {
    format!("docs-page-{at}")
}

fn add_under(s: &State, at: usize, title: &str, on: bool) -> El {
    let add = icon_button(&s.theme.c, format!("docs-add-under-{at}"), &icons::ADD, ADD_W, false).label(s.tr_with("Add a page under %s", &[title])).help(s.tr("Add a page under this one")).on_press_tx(move |s: &mut State, tx| s.docs_pick(tree::DocsPick::Subpage(at), tx));
    if on { add } else { add.group_opacity(0.0, 1.0) }
}

fn naming(s: &State, d: &Docs, depth: usize) -> Option<El> {
    let c = &s.theme.c;
    let naming = d.naming.as_ref()?;
    let place = match naming.parent.as_deref() {
        Some(parent) => s.tr_with("Under %s", &[&d.title_of(parent)]),
        None => s.tr_with("At the end of %s", &[&format!("{}/{}", book::DOC_DIR, book::SUMMARY)]),
    };
    let input = TextInput::new(&naming.edit)
        .width(None)
        .label(s.tr("New page name"))
        .placeholder(s.tr("Name, then Enter"))
        .text_style(ty::LABEL)
        .height(space::ROW_H)
        .invalid(naming.error.is_some())
        .on_edit(|s: &mut State| &mut docs(s).naming.get_or_insert_with(|| super::Naming { parent: None, edit: rune::TextEdit::new(""), error: None }).edit)
        .on_change(|s: &mut State, _| {
            if let Some(naming) = docs(s).naming.as_mut() {
                naming.error = None;
            }
        })
        .on_submit(|s: &mut State, tx| s.docs_commit_page(tx))
        .on_key(|s: &mut State, ev: &rune::KeyEvent, _| {
            let close = ev.key == Key::Escape;
            if close {
                s.docs_cancel_page();
            }
            close
        })
        .build(&s.theme.kit)
        .key(NEW_PAGE);
    let error = naming.error.as_ref().map(|message| text(message).font(ty::LABEL).color(c.error).wrap().w_full());
    Some(col().key("docs-naming").pl(space::STRIP_PAD + depth as f32 * INDENT).pr(space::STRIP_PAD).py(space::STRIP_PAD).gap(step::S1).child(text(place).font(ty::LABEL).color(c.ink_muted).pl(space::ROW_PAD)).child(input).children(error))
}

fn pages(s: &State, d: &Docs) -> Vec<El> {
    let c = &s.theme.c;
    let pinned = |key: &str, title: &str, page: &str, present: bool| page_row(s, d, key.into(), title, None, 0, At::Page(page.to_owned()), present);
    let front = (d.book.is_empty() && d.dir.join(book::FRONT).exists()).then(|| pinned("docs-page-front", book::FRONT, book::FRONT, true));
    let home = (!d.book.lists(book::HOME)).then(|| pinned("docs-page-home", s.tr("Home"), book::HOME, d.book.home));
    let mut rows: Vec<El> = front.into_iter().chain(home).collect();
    let pinned = rows.len();
    let mut top = pinned as f32 * space::ROW_H;
    let parent = d.naming.as_ref().and_then(|naming| naming.parent.as_deref());
    let mut naming_under = None;
    for (at, entry) in d.book.entries.iter().enumerate() {
        let depth = if let Entry::Chapter(chapter) = entry { chapter.depth } else { 0 };
        if naming_under.is_some_and(|under| depth <= under) {
            rows.extend(naming_under.take().and_then(|under| naming(s, d, under + 1)));
        }
        rows.push(match entry {
            Entry::Part(title) => group_label(c, title).key(format!("docs-part-{at}")).mt(step::S2),
            Entry::Separator => tree::rule().key(format!("docs-rule-{at}")).fill(c.rule),
            Entry::Chapter(chapter) => {
                let present = chapter.page.as_deref().is_some_and(|page| book::page_path(&d.dir, page).exists());
                let target = chapter.page.clone().map_or_else(|| At::Draft(chapter.title.clone()), At::Page);
                let on = d.at == target;
                let row = page_row(s, d, entry_key(at), &chapter.title, chapter.number.as_deref(), chapter.depth, target, present);
                let row = row.on_secondary_press(move |s: &mut State, point, _| s.docs_page_menu(Held::Entry(at), [point.x, point.y]));
                if chapter.number.is_none() {
                    row
                } else {
                    if parent.is_some() && chapter.page.as_deref() == parent {
                        naming_under = Some(chapter.depth);
                    }
                    let row = if tree::takes_under(d, at) { row.fill(c.accent_wash).border(1.0, c.accent) } else { row };
                    let row = row.hover_group().children(chapter.page.is_some().then(|| add_under(s, at, &chapter.title, on)));
                    tree::draggable(row, d, Held::Entry(at), top, pinned)
                }
            }
        });
        top += tree::entry_height(entry);
    }
    rows.extend(naming_under.and_then(|under| naming(s, d, under + 1)));
    if !d.book.unlisted.is_empty() {
        rows.push(group_label(c, s.tr("Not in the index")).key("docs-unlisted-group").mt(step::S2));
        top += step::S2 + space::ROW_H;
        rows.extend(d.book.unlisted.iter().enumerate().map(|(at, page)| {
            let row = page_row(s, d, format!("docs-unlisted-{at}"), &d.title_of(page), None, 0, At::Page(page.clone()), true).on_secondary_press(move |s: &mut State, point, _| s.docs_page_menu(Held::Loose(at), [point.x, point.y]));
            tree::draggable(row, d, Held::Loose(at), top + at as f32 * space::ROW_H, pinned)
        }));
    }
    rows.extend(tree::overlay(s, d));
    rows
}

fn outline(s: &State, d: &Docs) -> Option<El> {
    let c = &s.theme.c;
    let shallowest = d.headings.iter().map(|heading| heading.level).min()?;
    let rows = d.headings.iter().filter(|heading| heading.level <= OUTLINE_DEEPEST).enumerate().map(|(at, heading)| {
        let anchor = heading.anchor.clone();
        let depth = heading.level - shallowest;
        row().key(format!("docs-outline-{at}"))
            .h(space::ROW_H)
            .pl(space::ROW_PAD + depth as f32 * INDENT)
            .pr(space::ROW_PAD)
            .items_center()
            .radius(radius::ROW)
            .hover(c.hover)
            .press(c.pressed)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .role("link")
            .label(heading.title.clone())
            .on_press_tx(move |_: &mut State, tx| State::docs_reveal(&anchor, tx))
            .child(Cut::Tail.text(&heading.title).font(ty::LABEL).color(if depth == 0 { c.ink } else { c.ink_muted }).max_lines(1).min_w(0.0))
    });
    Some(col().key("docs-outline").px(space::STRIP_PAD).border_sides([0.5, 0.0, 0.0, 0.0], c.rule).child(group_label(c, s.tr("On this page"))).child(scrolled(col().key("docs-outline-list").min_h(0.0).pb(space::STRIP_PAD)).children(rows)))
}

pub fn sidebar(s: &State, room: f32) -> El {
    let Some(d) = s.docs.as_ref() else { return col() };
    let list = scrolled(col().key("docs-pages").grow(1.0).min_h(0.0).px(space::STRIP_PAD).pb(space::STRIP_PAD)).child(col().key("docs-tree").w_full().children(pages(s, d)));
    let at_the_end = d.naming.as_ref().is_some_and(|naming| naming.parent.is_none());
    let outline = outline(s, d).map(|outline| outline.max_h(room * OUTLINE_SHARE));
    col().key("sidebar-docs").h(room).min_h(0.0).min_w(0.0).child(header(s)).children(at_the_end.then(|| naming(s, d, 0)).flatten()).child(list).children(outline)
}
