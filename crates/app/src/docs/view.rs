use std::path::PathBuf;

use kelvin_engine::project::book::{self, Link};
use rune::{Cursor, El, LinkPaint, Span, col, el, icon, row, spacer, text};
use rune_kit::{Markdown, MarkdownStyle};

use super::{At, Docs};
use crate::shell::chrome::{Cut, Weight, button, icon_button, scrolled};
use crate::shell::{State, icons};
use crate::theme::{radius, space, step, text as ty};

pub(crate) const BODY: &str = "docs-body";
const COLUMN_W: f32 = 720.0;
const SIDE_PAD: f32 = 48.0;
const TOP_PAD: f32 = 32.0;

pub(crate) fn heading_key(anchor: &str) -> String {
    format!("docs-h-{anchor}")
}

fn crumbs(s: &State, d: &Docs) -> El {
    let c = &s.theme.c;
    let mut trail: Vec<(String, Option<At>)> = vec![("Home".to_owned(), Some(At::Page(book::HOME.to_owned())))];
    match &d.at {
        At::Page(page) if page == book::HOME => {}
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
        let face = Cut::Tail.text(&title).font(if here { ty::BODY_MEDIUM } else { ty::BODY }).color(if here { c.ink } else { c.ink_muted }).max_lines(1).min_w(0.0);
        let crumb = match target.filter(|_| !here) {
            Some(target) => row().key(format!("docs-crumb-{at}")).h(space::ROW_H).px(step::S1H).items_center().radius(radius::ROW).hover(c.hover).press(c.pressed).cursor(Cursor::Pointer).focusable(true).role("link").label(title.clone()).on_press_tx(move |s: &mut State, tx| s.docs_go(target.clone(), tx)).child(face),
            None => row().key(format!("docs-crumb-{at}")).h(space::ROW_H).px(step::S1H).items_center().min_w(0.0).shrink().child(face),
        };
        let gap = (at > 0).then(|| text("›").font(ty::BODY).color(c.ink_muted).a11y_hidden());
        gap.into_iter().chain(std::iter::once(crumb))
    });
    row().role("navigation").label(s.tr("Where this page is")).items_center().min_w(0.0).shrink().children(items)
}

fn bar(s: &State, d: &Docs) -> El {
    let c = &s.theme.c;
    let back = icon_button(c, "docs-back".into(), &icons::BACK, space::ICON_BUTTON, false).label(s.tr("Back")).help(s.tr("Back to the page before")).disabled(d.back.is_empty()).on_press_tx(|s: &mut State, tx| s.docs_back(tx));
    let file = d.page().map(|page| Cut::Middle.text(page).font(ty::MONO).color(c.ink_muted).max_lines(1).min_w(0.0).shrink().selectable(true));
    let parent = d.page().filter(|page| page.starts_with(&format!("{}/", book::DOC_DIR))).map(str::to_owned);
    let new_page = button(&s.theme.kit, "docs-new", s.tr("New page"), Weight::Secondary).help(s.tr(if parent.is_some() { "Add a page under this one" } else { "Add a page to the index" })).on_press_tx(move |s: &mut State, tx| s.docs_begin_page(parent.clone(), tx));
    row().h(space::CONTROL + space::ROW_PAD).px(space::EDGE).gap(step::S2).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.rule).child(back).child(crumbs(s, d)).child(spacer()).children(file).child(new_page)
}

fn style(s: &State) -> MarkdownStyle {
    let c = &s.theme.c;
    MarkdownStyle::from_kit(&s.theme.kit).text(c.ink).muted(c.ink_muted).body_font(ty::MESSAGE)
}

fn exists(dir: &PathBuf, page: &str) -> bool {
    book::page_path(dir, page).exists()
}

fn markdown(s: &State, d: &Docs, words: &str, scale: f32) -> El {
    let c = &s.theme.c;
    let from = d.page().unwrap_or(book::HOME).to_owned();
    let keys = d.headings.iter().map(|heading| (heading.line, heading_key(&heading.anchor))).collect::<Vec<_>>();
    let (images, image_dir, image_from) = (d.images.clone(), d.dir.clone(), from.clone());
    let (look_dir, look_from, faint) = (d.dir.clone(), from.clone(), c.ink_muted);
    let (help_dir, help_from) = (d.dir.clone(), from);
    let (missing, design) = (s.tr("Not written yet: press to create it").to_owned(), s.tr("Show it in the design").to_owned());
    Markdown::new(words)
        .selectable(true)
        .tasks_read_only()
        .scroll_wide(true)
        .block_keys(keys)
        .images(move |src| match book::resolve(&image_from, src) {
            Link::File(file) | Link::Page { page: file, .. } => Some(images.file(book::page_path(&image_dir, &file), COLUMN_W, scale)),
            _ => None,
        })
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
        .render(&style(s))
        .key("docs-markdown")
        .min_w(0.0)
}

fn missing(s: &State, d: &Docs) -> El {
    let c = &s.theme.c;
    let (title, detail, action) = match &d.at {
        At::Page(page) if page == book::HOME => (s.tr("This project has no README.md").to_owned(), s.tr("The README is the first page here and on the project's git server.").to_owned(), s.tr("Create README.md").to_owned()),
        At::Page(page) => (s.tr_with("%s is not written yet", &[&d.title_of(page)]), page.clone(), s.tr("Create page").to_owned()),
        At::Draft(title) => (s.tr_with("%s is not written yet", &[title]), s.tr_with("A draft in %s", &[&format!("{}/{}", book::DOC_DIR, book::SUMMARY)]), s.tr("Create page").to_owned()),
    };
    col().key("docs-missing").gap(step::S2).items_start()
        .child(text(title).font(ty::HEADING).color(c.ink).wrap())
        .child(text(detail).font(ty::LABEL).color(c.ink_muted).wrap())
        .child(button(&s.theme.kit, "docs-create", &action, Weight::Primary).mt(step::S2).on_press_tx(|s: &mut State, tx| s.docs_create_here(tx)))
}

fn unlisted(s: &State, d: &Docs) -> Option<El> {
    let c = &s.theme.c;
    let page = d.page()?;
    let shows = d.text.is_some() && page.starts_with(&format!("{}/", book::DOC_DIR)) && !d.book.lists(page);
    shows.then(|| {
        row().key("docs-unlisted").gap(step::S2).items_center().mb(step::S3).px(step::S2H).py(step::S1H).radius(radius::ROW).fill(c.well)
            .child(text(s.tr_with("This page is not in %s.", &[&format!("{}/{}", book::DOC_DIR, book::SUMMARY)])).font(ty::LABEL).color(c.ink).grow(1.0).min_w(0.0).wrap())
            .child(button(&s.theme.kit, "docs-add-to-index", s.tr("Add to index"), Weight::Secondary).on_press(|s: &mut State| s.docs_add_to_index()))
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

fn turn(s: &State, d: &Docs) -> Option<El> {
    let c = &s.theme.c;
    let page = d.page()?;
    let order = d.book.reading_order();
    let at = order.iter().position(|of| of == page)?;
    let side = |offset: isize, word: &str, glyph: &'static rune::Icon| {
        let target = at.checked_add_signed(offset).and_then(|index| order.get(index)).cloned()?;
        let title = d.title_of(&target);
        let words = word.to_owned();
        Some(col().key(format!("docs-turn-{word}")).w_frac(0.5).shrink().min_w(0.0).px(step::S3).py(step::S2).radius(radius::ROW).border(0.5, c.edge).hover(c.hover).press(c.pressed).cursor(Cursor::Pointer).focusable(true).role("link").label(format!("{word}: {title}"))
            .child(if offset < 0 {
                row().gap(step::S1).items_center().child(icon(glyph, 12.0).color(c.ink_muted)).child(text(words).font(ty::LABEL).color(c.ink_muted))
            } else {
                row().gap(step::S1).items_center().child(text(words).font(ty::LABEL).color(c.ink_muted)).child(icon(glyph, 12.0).color(c.ink_muted))
            })
            .child(Cut::Tail.text(&title).font(ty::BODY_MEDIUM).color(c.ink).max_lines(1).min_w(0.0))
            .on_press_tx(move |s: &mut State, tx| s.docs_go(At::Page(target.clone()), tx)))
        .map(|side| if offset < 0 { side.items_start() } else { side.items_end() })
    };
    let before = side(-1, s.tr("Previous"), &icons::BACK);
    let after = side(1, s.tr("Next"), &icons::FORWARD);
    (before.is_some() || after.is_some()).then(|| row().key("docs-turn").mt(step::S4).gap(step::S2).children(before.or_else(|| Some(el().w_frac(0.5).shrink()))).children(after.or_else(|| Some(el().w_frac(0.5).shrink()))))
}

pub fn page(s: &State, d: &Docs, [x, y, width, height]: [f32; 4], scale: f32) -> El {
    let c = &s.theme.c;
    let column = (width - 2.0 * SIDE_PAD).clamp(0.0, COLUMN_W);
    let error = d.error.as_ref().map(|message| text(message).font(ty::LABEL).color(c.error).wrap().mb(step::S3));
    let content = match &d.text {
        Some(words) => markdown(s, d, words, scale),
        None => missing(s, d),
    };
    let reading = col().key("docs-column").w(column).pt(TOP_PAD).pb(TOP_PAD).children(error).children(unlisted(s, d)).child(content).children(subpages(s, d)).children(turn(s, d));
    col()
        .key("docs-page")
        .role("region")
        .label(s.tr("Docs"))
        .absolute(x, y)
        .size(width, height)
        .fill(c.panel)
        .child(bar(s, d))
        .child(scrolled(col().key(BODY).grow(1.0).min_h(0.0).min_w(0.0).items_center()).child(reading))
}
