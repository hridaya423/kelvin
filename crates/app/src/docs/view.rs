use std::path::PathBuf;

use kelvin_engine::project::book::{self, Link};
use rune::{Color, Cursor, El, LinkPaint, Span, col, icon, row, spacer, text};
use rune_kit::{Markdown, MarkdownStyle};

use super::{At, Docs};
use crate::shell::chrome::{Cut, Weight, button, icon_button, scrolled};
use crate::shell::{State, icons};
use crate::theme::{radius, space, step, text as ty};

pub(crate) const BODY: &str = "docs-body";
pub(super) const COLUMN_W: f32 = 720.0;
const SIDE_PAD: f32 = 48.0;
const TOP_PAD: f32 = 32.0;
const BAR_H: f32 = space::CONTROL + space::ROW_PAD;
const SPLIT_W: f32 = 900.0;
const NOTICE_H: f32 = 56.0;
const RENAME_W: f32 = 280.0;

pub(crate) fn heading_key(anchor: &str) -> String {
    format!("docs-h-{anchor}")
}

fn crumbs(s: &State, d: &Docs) -> El {
    let c = &s.theme.c;
    let mut trail: Vec<(String, Option<At>)> = vec![(d.title_of(book::HOME), Some(At::Page(book::HOME.to_owned())))];
    match &d.at {
        At::Page(page) if page == book::HOME => {}
        At::Page(page) if page == book::FRONT => trail = vec![(page.clone(), None)],
        At::Page(page) => {
            let listed = d.book.trail(page);
            if listed.is_empty() {
                trail.push((d.title_of(page), None));
            } else {
                trail.extend(listed.into_iter().map(|chapter| (chapter.title.clone(), chapter.page.clone().map(At::Page))));
            }
        }
        At::Draft(title) => trail.push((title.clone(), None)),
    }
    let last = trail.len() - 1;
    let items = trail.into_iter().enumerate().flat_map(|(at, (title, target))| {
        let here = at == last;
        if here && let Some(field) = rename_field(s, d) {
            let gap = (at > 0).then(|| text("›").font(ty::BODY).color(c.ink_muted).a11y_hidden());
            return gap.into_iter().chain(std::iter::once(field)).collect::<Vec<_>>();
        }
        let face = Cut::Tail.text(&title).font(if here { ty::BODY_MEDIUM } else { ty::BODY }).color(if here { c.ink } else { c.ink_muted }).max_lines(1).min_w(0.0);
        let crumb = match target.filter(|_| !here) {
            Some(target) => row().key(format!("docs-crumb-{at}")).h(space::ROW_H).px(step::S1H).items_center().radius(radius::ROW).hover(c.hover).press(c.pressed).cursor(Cursor::Pointer).focusable(true).role("link").label(title.clone()).on_press_tx(move |s: &mut State, tx| s.docs_go(target.clone(), tx)).child(face),
            None => row().key(format!("docs-crumb-{at}")).h(space::ROW_H).px(step::S1H).items_center().min_w(0.0).shrink().child(face),
        };
        let gap = (at > 0).then(|| text("›").font(ty::BODY).color(c.ink_muted).a11y_hidden());
        gap.into_iter().chain(std::iter::once(crumb)).collect::<Vec<_>>()
    });
    row().role("navigation").label(s.tr("Where this page is")).items_center().min_w(0.0).shrink().children(items)
}

fn rename_field(s: &State, d: &Docs) -> Option<El> {
    let c = &s.theme.c;
    let naming = d.renaming.as_ref()?;
    let input = rune_kit::TextInput::new(&naming.edit)
        .width(Some(RENAME_W))
        .label(s.tr("Page name"))
        .text_style(ty::BODY_MEDIUM)
        .height(space::ROW_H)
        .invalid(naming.error.is_some())
        .on_edit(|s: &mut State| &mut super::docs(s).renaming.get_or_insert_with(|| super::Naming { parent: None, edit: rune::TextEdit::new(""), error: None }).edit)
        .on_change(|s: &mut State, _| {
            if let Some(naming) = super::docs(s).renaming.as_mut() {
                naming.error = None;
            }
        })
        .on_submit(|s: &mut State, tx| s.docs_commit_rename(tx))
        .on_key(|s: &mut State, ev: &rune::KeyEvent, _| {
            let close = ev.key == rune::Key::Escape;
            if close {
                s.docs_cancel_rename();
            }
            close
        })
        .build(&s.theme.kit)
        .key(super::RENAME);
    let error = naming.error.as_ref().map(|message| Cut::Tail.text(message).font(ty::LABEL).color(c.error).max_lines(1).min_w(0.0).shrink());
    Some(row().key("docs-renaming").gap(step::S2).items_center().min_w(0.0).shrink().child(input).children(error))
}

fn bar(s: &State, d: &Docs, layer: &mut Vec<El>) -> El {
    let c = &s.theme.c;
    let back = icon_button(c, "docs-back".into(), &icons::BACK, space::ICON_BUTTON, false).label(s.tr("Back")).help(s.tr("Back to the page before")).disabled(d.back.is_empty()).on_press_tx(|s: &mut State, tx| s.docs_back(tx));
    let file = d.page().map(|page| Cut::Middle.text(page).font(ty::MONO).color(c.ink_muted).max_lines(1).min_w(0.0).shrink().selectable(true));
    let rename = (s.docs_can_rename() && d.renaming.is_none()).then(|| icon_button(c, "docs-rename".into(), &icons::RENAME, space::ICON_BUTTON, false).label(s.tr("Rename page")).help(s.tr("Rename the page and its file; links to it follow")).on_press_tx(|s: &mut State, tx| s.docs_begin_rename(tx)));
    row().h(BAR_H).px(space::EDGE).gap(step::S2).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.rule).child(back).child(crumbs(s, d)).child(spacer()).children(file).children(rename).children(super::compose::bar_actions(s, d, layer))
}

pub(super) const NOTICES: [&str; 5] = ["Note", "Tip", "Important", "Warning", "Caution"];

pub(crate) fn notice_looks(s: &State) -> [(&str, Color); 5] {
    let c = &s.theme.c;
    let colors = [c.ink_muted, c.ink_muted, c.accent, c.warning, c.error];
    std::array::from_fn(|at| (s.tr(NOTICES[at]), colors[at]))
}

fn style(s: &State, width: f32) -> MarkdownStyle {
    let c = &s.theme.c;
    MarkdownStyle::from_kit(&s.theme.kit).text(c.ink).muted(c.ink_muted).body_font(ty::MESSAGE).alerts(notice_looks(s)).text_width(width).table_scroll_bar(c.ink_muted.alpha(0.5), c.ink_muted).diagram_max_width(width).diagram_min_scale(0.0)
}

fn exists(dir: &PathBuf, page: &str) -> bool {
    book::page_path(dir, page).exists()
}

fn markdown(s: &State, d: &Docs, words: &str, width: f32, part: Option<usize>) -> El {
    let c = &s.theme.c;
    let from = d.page().unwrap_or(book::HOME).to_owned();
    let keys = d.headings.iter().filter(|_| part.is_none()).map(|heading| (heading.line, heading_key(&heading.anchor))).collect::<Vec<_>>();
    let pictures = d.pictures.clone();
    let (look_dir, look_from, faint) = (d.dir.clone(), from.clone(), c.ink_muted);
    let (help_dir, help_from) = (d.dir.clone(), from);
    let (missing, design) = (s.tr("Not written yet: press to create it").to_owned(), s.tr("Show it in the design").to_owned());
    let page = Markdown::new(words).on_task(|s: &mut State, _, at, done| s.docs_tick(at, done));
    let page = if part.is_some() || d.review.is_some() { page.tasks_read_only() } else { page };
    page.selectable(true)
        .scroll_wide(true)
        .block_keys(keys)
        .images(move |src| pictures.get(src).cloned())
        .link_style(move |target| match book::resolve(&look_from, target) {
            Link::Page { page, .. } if !exists(&look_dir, &page) => Some((Span { color: Some(faint), underline: Some(faint.alpha(0.5)), ..Span::new(0, 0) }, LinkPaint::new().color(faint))),
            _ => None,
        })
        .link_help(move |target| match book::resolve(&help_from, target) {
            Link::Page { page, .. } if !exists(&help_dir, &page) => Some(missing.clone()),
            Link::Design { .. } => Some(design.clone()),
            Link::External(url) => Some(url),
            _ => None,
        })
        .on_link_tx(|s: &mut State, target: &str, tx| s.docs_follow(target, tx))
        .render(&style(s, width))
        .key(part.map_or_else(|| "docs-markdown".to_owned(), |at| format!("docs-markdown-{at}")))
        .min_w(0.0)
}

fn missing(s: &State, d: &Docs) -> El {
    let c = &s.theme.c;
    let (title, detail, action) = match &d.at {
        At::Page(page) if page == book::HOME && !d.book.is_empty() => (s.tr("These pages have no first page yet").to_owned(), book::HOME.to_owned(), s.tr("Create page").to_owned()),
        At::Page(page) if page == book::HOME => (s.tr("This project has no documentation yet").to_owned(), s.tr("Kelvin writes the first page, Doc/README.md, the index, Doc/SUMMARY.md, and book.toml for mdBook. Files that exist stay as they are.").to_owned(), s.tr("Create documentation").to_owned()),
        At::Page(page) => (s.tr_with("%s is not written yet", &[&d.title_of(page)]), page.clone(), s.tr("Create page").to_owned()),
        At::Draft(title) => (s.tr_with("%s is not written yet", &[title]), s.tr_with("A draft in %s", &[&format!("{}/{}", book::DOC_DIR, book::SUMMARY)]), s.tr("Create page").to_owned()),
    };
    col().key("docs-missing").gap(step::S2).items_start()
        .child(text(title).font(ty::HEADING).color(c.ink).wrap())
        .child(text(detail).font(ty::LABEL).color(c.ink_muted).wrap())
        .child(button(&s.theme.kit, "docs-create", &action, Weight::Primary).mt(step::S2).on_press_tx(|s: &mut State, tx| s.docs_create_here(tx)))
}

fn strip(s: &State, key: &str, words: &str, actions: Vec<El>) -> El {
    let c = &s.theme.c;
    row().key(key.to_owned()).gap(step::S2).items_center().mb(step::S3).px(step::S2H).py(step::S1H).radius(radius::ROW).fill(c.well)
        .child(text(words).font(ty::LABEL).color(c.ink).grow(1.0).min_w(0.0).wrap())
        .children(actions)
}

fn notice(s: &State, d: &Docs) -> Option<El> {
    let page = d.page().filter(|_| d.text.is_some())?;
    let act = |key: &str, words: &str| button(&s.theme.kit, key, s.tr(words), Weight::Secondary);
    if page == book::FRONT && d.book.is_empty() {
        let create = act("docs-create-book", "Create documentation").on_press_tx(|s: &mut State, tx| s.docs_create_book(tx));
        return Some(strip(s, "docs-front", s.tr("This is the project's README.md. The documentation goes in its own folder, Doc/."), vec![create]));
    }
    if (page == book::HOME || book::is_inner(page)) && !d.book.lists(page) {
        let words = s.tr_with("This page is not in %s.", &[&format!("{}/{}", book::DOC_DIR, book::SUMMARY)]);
        return Some(strip(s, "docs-unlisted", &words, vec![act("docs-add-to-index", "Add to index").on_press(|s: &mut State| s.docs_add_to_index())]));
    }
    (page == book::HOME && d.offer_link).then(|| {
        let later = act("docs-link-later", "Not now").on_press(|s: &mut State| super::docs(s).offer_link = false);
        let link = act("docs-link-front", "Add the link").on_press(|s: &mut State| s.docs_link_front());
        strip(s, "docs-offer-link", s.tr("The project's README.md has no link to this documentation. Add one at its end?"), vec![later, link])
    })
}

fn link_row(s: &State, key: String, title: String, number: Option<String>, target: At) -> El {
    let c = &s.theme.c;
    row().key(key).h(space::ROW_H).px(space::ROW_PAD).gap(step::S2).items_center().radius(radius::ROW).hover(c.hover).press(c.pressed).cursor(Cursor::Pointer).focusable(true).role("link").label(title.clone())
        .children(number.map(|number| text(number).font(ty::FIGURE).color(c.ink_muted)))
        .child(Cut::Tail.text(&title).font(ty::BODY).color(c.ink).max_lines(1).min_w(0.0))
        .on_press_tx(move |s: &mut State, tx| s.docs_go(target.clone(), tx))
}

fn subpages(s: &State, d: &Docs) -> Option<El> {
    let c = &s.theme.c;
    let children = d.book.children(d.page()?);
    if children.is_empty() {
        return None;
    }
    let rows = children.into_iter().enumerate().map(|(at, chapter)| {
        let target = chapter.page.clone().map_or_else(|| At::Draft(chapter.title.clone()), At::Page);
        link_row(s, format!("docs-sub-{at}"), chapter.title.clone(), chapter.number.clone(), target)
    });
    Some(col().key("docs-subpages").mt(step::S4).pt(step::S2).border_sides([0.5, 0.0, 0.0, 0.0], c.rule).child(text(s.tr("Pages under this one")).font(ty::LABEL).color(c.ink_muted).h(space::ROW_H)).children(rows))
}

fn turn(s: &State, d: &Docs, column: f32) -> Option<El> {
    let c = &s.theme.c;
    let order = d.book.reading_order();
    let at = d.page().and_then(|page| order.iter().position(|of| of == page));
    if order.len() < 2 || d.page() == Some(book::FRONT) {
        return None;
    }
    let side = |offset: isize, key: &str, word: &str| {
        let slot = row().w_frac(0.5).shrink().min_w(0.0);
        let slot = if offset < 0 { slot.justify_start() } else { slot.justify_end() };
        let Some(target) = at.and_then(|at| at.checked_add_signed(offset)).and_then(|index| order.get(index)).cloned() else { return slot };
        let title = d.title_of(&target);
        let arrow = icon(if offset < 0 { &icons::BACK } else { &icons::FORWARD }, 12.0).color(c.ink_muted);
        let words = Cut::Tail.text(&title).font(ty::LABEL).color(c.ink).max_lines(1).min_w(0.0).shrink();
        let link = row().key(format!("docs-turn-{key}")).h(space::ROW_H).min_w(0.0).shrink().px(space::ROW_PAD).gap(step::S1H).items_center().radius(radius::ROW).hover(c.hover).press(c.pressed).cursor(Cursor::Pointer).focusable(true).role("link").label(format!("{word}: {title}")).help(format!("{word}: {title}"))
            .on_press_tx(move |s: &mut State, tx| s.docs_go(At::Page(target.clone()), tx));
        slot.child(if offset < 0 { link.child(arrow).child(words) } else { link.child(words).child(arrow) })
    };
    let sides = row().w(column + 2.0 * space::ROW_PAD).h(space::CONTROL).gap(step::S2).items_center().child(side(-1, "previous", s.tr("Previous"))).child(side(1, "next", s.tr("Next")));
    Some(row().key("docs-turn").h(space::CONTROL).shrink().justify_center().child(sides))
}

fn reading(s: &State, d: &Docs, width: f32) -> El {
    let c = &s.theme.c;
    let column_w = (width - 2.0 * SIDE_PAD).clamp(0.0, COLUMN_W);
    let error = d.error.as_ref().map(|message| text(message).font(ty::LABEL).color(c.error).wrap().mb(step::S3));
    let words = d.draft.as_ref().map(|draft| draft.edit.text.as_str()).or(d.text.as_deref());
    let content = match (d.reviewed(), words) {
        (Some(review), Some(words)) if review.keeps_the_text() => markdown(s, d, words, column_w, None),
        (Some(review), _) => super::agent::changed(s, review, |words, at| markdown(s, d, words, column_w - 2.0 * step::S3, Some(at))),
        (None, Some(words)) => markdown(s, d, words, column_w, None),
        (None, None) => missing(s, d),
    };
    let editing = d.draft.is_some();
    let column = col().key("docs-column").w(column_w).pt(if editing { TOP_PAD } else { step::S3 }).pb(TOP_PAD + super::compose::PALETTE_ROOM).children(error).children((!editing).then(|| super::agent::written(s, d)).flatten()).children(d.reviewed().and_then(|review| super::agent::plan(s, d, review))).children((!editing).then(|| notice(s, d)).flatten()).child(content).children((!editing).then(|| subpages(s, d)).flatten());
    let body = scrolled(col().key(BODY).grow(1.0).min_h(0.0).min_w(0.0).items_center()).child(column);
    col().grow(1.0).min_h(0.0).min_w(0.0).children(if editing { None } else { turn(s, d, column_w) }).child(body)
}

pub fn page(s: &State, d: &Docs, [x, y, width, height]: [f32; 4]) -> El {
    let c = &s.theme.c;
    let mut layer = Vec::new();
    let bar = bar(s, d, &mut layer);
    let frame = col().key("docs-page").role("region").label(s.tr("Docs")).absolute(x, y).size(width, height).fill(c.panel).child(bar);
    let Some(draft) = d.draft.as_ref() else {
        return frame.child(reading(s, d, width)).children(layer);
    };
    let body_h = height - BAR_H;
    let split = width >= SPLIT_W;
    let writing = col().key("docs-writing").w(if split { (width / 2.0).floor() } else { width }).h(body_h).children(super::compose::changed_on_disk(s, d)).child(super::compose::source(s, draft, body_h - if draft.changed_on_disk { NOTICE_H } else { 0.0 }));
    let body = row().key("docs-editing").grow(1.0).min_h(0.0).child(writing);
    let body = if split { body.child(col().key("docs-preview").grow(1.0).min_w(0.0).h(body_h).border_sides([0.0, 0.0, 0.0, 0.5], c.rule).child(reading(s, d, width - (width / 2.0).floor()))) } else { body };
    frame.child(body)
}
