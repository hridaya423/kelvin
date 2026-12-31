use kelvin_engine::project::book::{self, Entry};
use kelvin_engine::project::book_reorder::Shift;
use rune::{Color, Cursor, El, Key, col, el, row, spacer, text};
use rune_kit::TextInput;

use super::{At, Docs, NEW_PAGE, docs};
use crate::shell::chrome::{Cut, group_label, icon_button, scrolled, weighted};
use crate::shell::dock::files;
use crate::shell::keymap::{Action, alt_name};
use crate::shell::layers_panel::tab_button;
use crate::shell::{State, icons};
use crate::theme::{radius, space, step, text as ty};

const INDENT: f32 = 14.0;
const MOVER_W: f32 = 20.0;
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
        .on_press_tx(move |s: &mut State, tx| s.docs_go(target.clone(), tx))
        .children(number.map(|number| text(number).font(ty::FIGURE).color(c.ink_muted)))
        .child(weighted(title, ty::LABEL, ty::LABEL_STRONG, on, ink).grow(1.0).min_w(0.0))
        .children((on && d.movable.contains(&true)).then(|| movers(s, d)).into_iter().flatten())
}

fn movers(s: &State, d: &Docs) -> [El; 2] {
    let one = |shift: Shift, at: usize, key: &str, glyph: &'static rune::Icon, words: &str| {
        icon_button(&s.theme.c, key.into(), glyph, MOVER_W, false).label(s.tr(words)).help(s.tr(words)).help_keys([alt_name(), if at == 0 { "\u{2191}" } else { "\u{2193}" }]).disabled(!d.movable[at]).on_press(move |s: &mut State| s.docs_move(shift))
    };
    [one(Shift::Up, 0, "docs-move-up", &icons::MOVE_UP, "Move up in the index"), one(Shift::Down, 1, "docs-move-down", &icons::MOVE_DOWN, "Move down in the index")]
}

fn naming(s: &State, d: &Docs) -> Option<El> {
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
    Some(col().key("docs-naming").px(space::STRIP_PAD).py(space::STRIP_PAD).gap(step::S1).child(text(place).font(ty::LABEL).color(c.ink_muted).pl(space::ROW_PAD)).child(input).children(error))
}

fn pages(s: &State, d: &Docs) -> Vec<El> {
    let c = &s.theme.c;
    let pinned = |key: &str, title: &str, page: &str, present: bool| page_row(s, d, key.into(), title, None, 0, At::Page(page.to_owned()), present);
    let front = (d.book.is_empty() && d.dir.join(book::FRONT).exists()).then(|| pinned("docs-page-front", book::FRONT, book::FRONT, true));
    let home = (!d.book.lists(book::HOME)).then(|| pinned("docs-page-home", s.tr("Home"), book::HOME, d.book.home));
    let mut rows: Vec<El> = front.into_iter().chain(home).collect();
    for (at, entry) in d.book.entries.iter().enumerate() {
        rows.push(match entry {
            Entry::Part(title) => group_label(c, title).key(format!("docs-part-{at}")).mt(step::S2),
            Entry::Separator => el().key(format!("docs-rule-{at}")).h(0.5).mx(space::ROW_PAD).my(step::S1H).fill(c.rule),
            Entry::Chapter(chapter) => {
                let present = chapter.page.as_deref().is_some_and(|page| book::page_path(&d.dir, page).exists());
                let target = chapter.page.clone().map_or_else(|| At::Draft(chapter.title.clone()), At::Page);
                page_row(s, d, format!("docs-page-{at}"), &chapter.title, chapter.number.as_deref(), chapter.depth, target, present)
            }
        });
    }
    if !d.book.unlisted.is_empty() {
        rows.push(group_label(c, s.tr("Not in the index")).key("docs-unlisted-group").mt(step::S2));
        rows.extend(d.book.unlisted.iter().enumerate().map(|(at, page)| page_row(s, d, format!("docs-unlisted-{at}"), &d.title_of(page), None, 0, At::Page(page.clone()), true)));
    }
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
    let list = scrolled(col().key("docs-pages").grow(1.0).min_h(0.0).px(space::STRIP_PAD).pb(space::STRIP_PAD)).children(pages(s, d));
    let outline = outline(s, d).map(|outline| outline.max_h(room * OUTLINE_SHARE));
    col().key("sidebar-docs").h(room).min_h(0.0).min_w(0.0).child(header(s)).children(naming(s, d)).child(list).children(outline)
}
