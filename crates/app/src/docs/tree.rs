use kelvin_engine::project::book::{Chapter, Entry};
use kelvin_engine::project::book_reorder::{self, Place, Shift};
use rune::{Drag, El, Phase, Tx, el, text};

use super::{Docs, docs};
use crate::shell::State;
use crate::shell::chrome::ellipsis;
use crate::shell::keymap::alt_name;
use crate::shell::palette::menu::{Menu, Pick, Row};
use crate::theme::{radius, space, step, text as ty};

pub(super) const INDENT: f32 = 14.0;
const DRAGGED: f32 = 6.0;
const EDGE_SHARE: f32 = 0.3;
const RULE_H: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    Entry(usize),
    Loose(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub target: usize,
    pub place: Place,
    line: f32,
    depth: usize,
}

#[derive(Clone, Debug)]
pub struct Lifted {
    pub held: Held,
    title: String,
    at: [f32; 2],
    pub spot: Option<Spot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocsPick {
    Subpage(usize),
    Move(usize, Shift),
    Format(super::Format),
    Delete(Held),
    Publish(usize),
}

pub(super) fn entry_height(entry: &Entry) -> f32 {
    match entry {
        Entry::Part(_) => step::S2 + space::ROW_H,
        Entry::Separator => RULE_H + 2.0 * step::S1H,
        Entry::Chapter(_) => space::ROW_H,
    }
}

pub(super) fn rule() -> El {
    el().h(RULE_H).mx(space::ROW_PAD).my(step::S1H)
}

fn tops(d: &Docs, pinned: usize) -> Vec<f32> {
    let mut top = pinned as f32 * space::ROW_H;
    let place = |entry| {
        let own = top;
        top += entry_height(entry);
        own
    };
    d.book.entries.iter().map(place).collect()
}

fn numbered(d: &Docs, at: usize) -> Option<&Chapter> {
    match d.book.entries.get(at) {
        Some(Entry::Chapter(chapter)) if chapter.number.is_some() => Some(chapter),
        _ => None,
    }
}

fn spot_at(d: &Docs, held: Held, tops: &[f32], [x, y]: [f32; 2]) -> Option<Spot> {
    let rows: Vec<usize> = (0..tops.len()).filter(|at| numbered(d, *at).is_some()).collect();
    let over = rows.iter().rev().find(|at| tops[**at] <= y).or(rows.first()).copied()?;
    let depth = numbered(d, over)?.depth;
    let share = (y - tops[over]) / space::ROW_H;
    let below = numbered(d, over + 1).map_or(0, |next| next.depth);
    let spot = if share < EDGE_SHARE {
        Spot { target: over, place: Place::Before, line: tops[over], depth }
    } else if share <= 1.0 - EDGE_SHARE {
        Spot { target: over, place: Place::LastUnder, line: tops[over], depth: depth + 1 }
    } else if below > depth {
        Spot { target: over, place: Place::FirstUnder, line: tops[over] + space::ROW_H, depth: depth + 1 }
    } else {
        let wanted = (((x - space::ROW_PAD) / INDENT).floor().max(0.0) as usize).clamp(below, depth);
        let target = (0..=over).rev().find(|at| numbered(d, *at).is_some_and(|chapter| chapter.depth <= wanted))?;
        Spot { target, place: Place::After, line: tops[over] + space::ROW_H, depth: wanted }
    };
    let Held::Entry(from) = held else { return Some(spot) };
    let own = numbered(d, from)?.depth;
    let end = (from + 1..tops.len()).find(|at| numbered(d, *at).is_none_or(|chapter| chapter.depth <= own)).unwrap_or(tops.len());
    (!(from..end).contains(&spot.target)).then_some(spot)
}

fn page_of(d: &Docs, held: Held) -> Option<String> {
    match held {
        Held::Entry(at) => match d.book.entries.get(at) {
            Some(Entry::Chapter(chapter)) => chapter.page.clone().filter(|page| kelvin_engine::project::book::is_inner(page)),
            _ => None,
        },
        Held::Loose(at) => d.book.unlisted.get(at).cloned(),
    }
}

fn chapter_of(d: &Docs, held: Held) -> Option<Chapter> {
    match held {
        Held::Entry(at) => numbered(d, at).cloned(),
        Held::Loose(at) => d.book.unlisted.get(at).map(|page| Chapter { title: d.title_of(page), page: Some(page.clone()), depth: 0, number: None }),
    }
}

pub(super) fn draggable(row: El, d: &Docs, held: Held, top: f32, pinned: usize) -> El {
    if d.naming.is_some() || d.review.is_some() || chapter_of(d, held).is_none() {
        return row;
    }
    let lifted = d.lifted.as_ref().is_some_and(|lifted| lifted.held == held);
    row.opacity(if lifted { 0.4 } else { 1.0 })
        .on_key(|s: &mut State, _, _| {
            docs(s).dragged = false;
            false
        })
        .on_drag(move |s: &mut State, drag: &mut Drag, tx: &mut Tx| {
            let d = docs(s);
            d.dragged = drag.phase != Phase::Down && (d.dragged || drag.dx.abs().max(drag.dy.abs()) > DRAGGED);
            tx.instant();
            if drag.phase == Phase::Up {
                let spot = d.lifted.take().and_then(|lifted| lifted.spot);
                if let Some(spot) = spot.filter(|_| !drag.cancelled()) {
                    s.docs_place(held, spot.target, spot.place);
                }
                return;
            }
            let at = [drag.x, top + drag.y];
            d.lifted = chapter_of(d, held).filter(|_| d.dragged).map(|chapter| Lifted { held, title: chapter.title, at, spot: spot_at(d, held, &tops(d, pinned), at) });
            if let Some(spot) = d.lifted.as_ref().and_then(|lifted| lifted.spot) {
                tx.scroll_into_view(super::panel::entry_key(spot.target));
            }
        })
}

pub(super) fn takes_under(d: &Docs, at: usize) -> bool {
    d.lifted.as_ref().and_then(|lifted| lifted.spot).is_some_and(|spot| spot.target == at && spot.place == Place::LastUnder)
}

pub(super) fn overlay(s: &State, d: &Docs) -> Vec<El> {
    let c = &s.theme.c;
    let Some(lifted) = d.lifted.as_ref() else { return Vec::new() };
    let line = lifted.spot.filter(|spot| spot.place != Place::LastUnder).map(|spot| {
        let left = space::ROW_PAD + spot.depth as f32 * INDENT;
        el().key("docs-drop-line").pin(Some(left), Some(spot.line - step::HAIR), Some(space::ROW_PAD), None).h(step::HALF).radius(step::HAIR).fill(c.accent).a11y_hidden()
    });
    let ghost = rune::row().key("docs-drag-ghost").absolute(lifted.at[0] + step::S2, lifted.at[1] - space::ROW_H / 2.0).h(space::ROW_H).px(space::ROW_PAD).items_center().radius(radius::ROW).fill(c.raised).border(0.5, c.edge).a11y_hidden()
        .child(text(lifted.title.clone()).font(ty::LABEL_STRONG).color(c.ink).max_lines(1));
    line.into_iter().chain(std::iter::once(ghost)).collect()
}

impl Docs {
    pub(super) fn holds_subpages(&self, page: &str) -> bool {
        self.book.chapters().any(|chapter| chapter.number.is_some() && chapter.page.as_deref() == Some(page))
    }
}

impl State {
    pub fn docs_place(&mut self, held: Held, target: usize, place: Place) {
        if !self.docs_keep_draft() {
            return;
        }
        let d = docs(self);
        let (Some(chapter), Some(target)) = (chapter_of(d, held), numbered(d, target)) else { return };
        let placed = book_reorder::place_chapter(&d.dir, &chapter, target, place);
        d.reordered(placed);
    }

    pub fn docs_page_menu(&mut self, held: Held, at: [f32; 2]) {
        let Some(d) = self.docs.as_ref() else { return };
        let item = |words: &str, keys: &[&str], pick: DocsPick, off: Option<&'static str>| Row::Item { label: ellipsis(self.tr(words)), keys: keys.iter().map(|key| (*key).to_owned()).collect(), pick: Pick::Docs(pick), disabled: off, checked: None };
        let mut rows = Vec::new();
        if let Held::Entry(entry) = held
            && let Some(chapter) = numbered(d, entry)
        {
            if chapter.page.is_some() {
                rows.extend([item("New Subpage...", &[], DocsPick::Subpage(entry), None), Row::Separator]);
            }
            if chapter.depth == 0 {
                rows.extend([item("Publish This Section...", &[], DocsPick::Publish(entry), None), Row::Separator]);
            }
            let (alt, shift) = (alt_name(), if cfg!(target_os = "macos") { "\u{21e7}" } else { "Shift" });
            let moves: [(&str, &[&str], Shift, &'static str); 4] = [
                ("Move Up", &[alt, "\u{2191}"], Shift::Up, "It is the first page of its level."),
                ("Move Down", &[alt, "\u{2193}"], Shift::Down, "It is the last page of its level."),
                ("Move Under the Page Above", &[alt, shift, "\u{2192}"], Shift::In, "No page of its level is above it."),
                ("Move Out One Level", &[alt, shift, "\u{2190}"], Shift::Out, "It is not under another page."),
            ];
            rows.extend(moves.map(|(words, keys, shift, why)| item(words, keys, DocsPick::Move(entry, shift), if d.review.is_some() { Some("Finish reviewing the agent's edits first.") } else { (!book_reorder::can_move(&d.dir, chapter, shift)).then_some(why) })));
        }
        if let Some(page) = page_of(d, held) {
            let why = if d.review.is_some() { Some("Finish reviewing the agent's edits first.") } else if d.book.children(&page).is_empty() { None } else { Some("Move or delete its subpages first.") };
            rows.extend([Row::Separator, item("Delete Page...", &[], DocsPick::Delete(held), why)]);
        }
        if rows.first() == Some(&Row::Separator) {
            rows.remove(0);
        }
        if rows.is_empty() {
            return;
        }
        self.palette.menu = Some(Menu { at, rows, open: None, open_sub: None, clear: None, anchor: None });
    }

    pub fn docs_pick(&mut self, pick: DocsPick, tx: &mut Tx) {
        let Some(d) = self.docs.as_ref() else { return };
        match pick {
            DocsPick::Subpage(entry) => {
                let parent = numbered(d, entry).and_then(|chapter| chapter.page.clone());
                self.docs_begin_page(parent, tx);
            }
            DocsPick::Delete(held) => {
                if let Some(page) = page_of(d, held) {
                    self.docs_ask_delete(&page);
                }
            }
            DocsPick::Publish(entry) => self.docs_open_publish(Some(entry)),
            DocsPick::Format(format) => self.docs_format(format, tx),
            DocsPick::Move(entry, shift) => {
                if let Some(chapter) = numbered(d, entry).cloned() {
                    self.docs_move(&chapter, shift);
                }
            }
        }
    }
}
