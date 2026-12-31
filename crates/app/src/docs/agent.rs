use std::fs;

use kelvin_engine::project::book::{self, BookError};
use kelvin_engine::project::book_changes::{self, Change};
use rune::{El, col, row, text};

use super::{At, Docs, docs};
use crate::shell::chrome::{Weight, button};
use crate::shell::feedback::Kind;
use crate::shell::model::Proposal;
use crate::shell::{Page, State};
use crate::theme::{radius, step, text as ty};

const SELECTION_SAID: usize = 2000;

#[derive(Clone, Debug)]
pub struct Review {
    pub page: String,
    pub author: String,
    before: Option<String>,
    after: String,
    changes: Vec<Change>,
}

fn asked_page(args: &str) -> Option<(String, String)> {
    let args: serde_json::Value = serde_json::from_str(args).ok()?;
    let page = kelvin_engine::project::book::page_named(args["path"].as_str()?)?;
    Some((page, args["text"].as_str()?.to_owned()))
}

fn lines(changes: &[Change], pick: impl Fn(&Change) -> Option<&String>) -> usize {
    changes.iter().filter_map(pick).map(|text| text.lines().filter(|line| !line.trim().is_empty()).count()).sum()
}

impl Review {
    fn summary(&self) -> String {
        let added = lines(&self.changes, |change| if let Change::Added(text) = change { Some(text) } else { None });
        let removed = lines(&self.changes, |change| if let Change::Removed(text) = change { Some(text) } else { None });
        format!("{added} lines added, {removed} removed.")
    }
}

impl State {
    pub fn docs_context(&self) -> Option<String> {
        let d = self.docs.as_ref().filter(|_| self.page() == Some(Page::Docs))?;
        let place = match &d.at {
            At::Page(page) => format!("the page {page} (\"{}\")", d.title_of(page)),
            At::Draft(title) => format!("the page \"{title}\", which is in the index and has no file yet"),
        };
        let selected = d.draft.as_ref().map(|draft| {
            let (a, b) = draft.edit.range();
            draft.edit.text[a..b].chars().take(SELECTION_SAID).collect::<String>()
        });
        let selected = selected.filter(|words| !words.trim().is_empty()).map_or_else(String::new, |words| format!(" Selected text: {words:?}."));
        Some(format!("docs: the person has {place} open in the project's documentation.{selected} The pages are Markdown files in Doc/, with the index in Doc/SUMMARY.md (mdBook's format). In a script, kelvin.read(path) gives a page and kelvin.write(path, text) replaces the whole page; the person reviews each page before it is written, so keep the words that need no change as they are. Name a new page in Doc/SUMMARY.md too. A ```mermaid block shows as a diagram. A link to a part is [U3](../board.kicad_pcb#U3), relative to the page."))
    }

    pub fn docs_ready_to_ask(&mut self) -> Result<(), String> {
        if self.page() != Some(Page::Docs) || self.docs_save() {
            return Ok(());
        }
        Err(self.tr("The page is not saved. Choose which version to keep, then ask again.").to_owned())
    }

    pub fn docs_propose(&mut self, author: &str, args: &str) -> Option<Proposal> {
        let (page, after) = asked_page(args)?;
        if self.docs.is_none() {
            self.open_docs();
        }
        if self.docs.is_none() || !self.docs_keep_draft() {
            return None;
        }
        let d = docs(self);
        let before = book::read_page(&d.dir, &page).ok()?;
        let changes = book_changes::changes(before.as_deref().unwrap_or_default(), &after);
        let review = Review { page: page.clone(), author: author.to_owned(), before, after, changes };
        let title = format!("{} {page}", if review.before.is_some() { "Change" } else { "Add" });
        let proposal = Proposal { title, author: author.to_owned(), summary: review.summary(), commands: vec![page.clone()], files: 1 };
        d.naming = None;
        d.renaming = None;
        d.show(At::Page(page));
        d.review = Some(review);
        d.hold_pictures();
        Some(proposal)
    }

    pub fn docs_reviewing(&self) -> bool {
        self.docs.as_ref().or(self.docs_aside.as_ref()).is_some_and(|d| d.review.is_some())
    }

    pub fn docs_review_hidden(&self) -> bool {
        self.docs_reviewing() && self.docs.as_ref().filter(|_| self.page() == Some(Page::Docs)).is_none_or(|d| d.reviewed().is_none())
    }

    pub fn docs_show_review(&mut self) {
        self.manager.shown = false;
        if self.docs.is_none() {
            self.open_docs();
        }
        if let Some(d) = self.docs.as_mut()
            && let Some(page) = d.review.as_ref().map(|review| review.page.clone())
        {
            d.show(At::Page(page));
        }
    }

    pub fn docs_settle_review(&mut self, accept: bool) -> bool {
        let Some(d) = self.docs.as_mut().or(self.docs_aside.as_mut()) else { return true };
        let Some(review) = d.review.take() else { return true };
        if !accept {
            d.load();
            return true;
        }
        if !matches!(book::read_page(&d.dir, &review.page), Ok(now) if now == review.before) {
            d.load();
            let words = format!("{} changed after the agent read it. Ask again.", review.page);
            self.say(Kind::Refusal { near: None }, "Nothing was written", words);
            return false;
        }
        d.written.retain(|held| held.page != review.page);
        d.written.push(review);
        true
    }

    pub fn docs_catch_up(&mut self) {
        let Some(d) = self.docs.as_mut().filter(|d| d.review.is_none()) else { return };
        d.reload_book();
        let Some(page) = d.page().map(str::to_owned) else { return };
        match (book::read_page(&d.dir, &page), d.draft.as_mut()) {
            (Ok(now), Some(draft)) if now.as_deref() != Some(&draft.opened) => {
                draft.changed_on_disk = true;
            }
            (Ok(now), None) if now != d.text => d.load(),
            _ => {}
        }
    }

    pub fn docs_undo_written(&mut self) {
        if !self.docs_keep_draft() {
            return;
        }
        let d = docs(self);
        let Some(at) = d.written.iter().position(|held| Some(held.page.as_str()) == d.page()) else { return };
        let held = d.written.remove(at);
        let undone = match &held.before {
            Some(before) => book::save_page(&d.dir, &held.page, before, Some(&held.after)),
            None => match book::read_page(&d.dir, &held.page) {
                Ok(now) if now.as_deref() == Some(&held.after) => {
                    let path = book::page_path(&d.dir, &held.page);
                    fs::remove_file(&path).map_err(|error| BookError::Io { path, error })
                }
                Ok(_) => Err(BookError::Changed(book::page_path(&d.dir, &held.page))),
                Err(error) => Err(error),
            },
        };
        d.reload_book();
        d.load();
        d.error = undone.err().map(|error| error.to_string());
    }

    pub fn docs_keep_written(&mut self) {
        let d = docs(self);
        let page = d.page().map(str::to_owned);
        d.written.retain(|held| Some(&held.page) != page.as_ref());
    }
}

impl Docs {
    pub(super) fn discarded(&mut self, page: String, typed: String, after: String) {
        self.written.retain(|held| held.page != page);
        self.written.push(Review { page, author: String::new(), before: Some(typed), after, changes: Vec::new() });
    }

    pub(super) fn reviewed(&self) -> Option<&Review> {
        self.review.as_ref().filter(|review| Some(review.page.as_str()) == self.page())
    }
}

impl Review {
    pub(super) fn proposed(&self) -> &str {
        &self.after
    }
}

pub(super) fn written(s: &State, d: &Docs) -> Option<El> {
    let c = &s.theme.c;
    let held = d.written.iter().find(|held| Some(held.page.as_str()) == d.page())?;
    let own = held.author.is_empty();
    let (undo, undo_help, keep, keep_help) = if own { ("Bring back", "Put your discarded text back into the page", "Dismiss", "Hide this line") } else { ("Undo", "Put the page back as it was before", "Keep", "Keep the change and hide this line") };
    let words = if own { s.tr("You discarded your changes.").to_owned() } else if held.before.is_some() { s.tr_with("%s changed this page.", &[&held.author]) } else { s.tr_with("%s wrote this page.", &[&held.author]) };
    Some(row().key("docs-written").gap(step::S2).items_center().mb(step::S3).px(step::S2H).py(step::S1H).radius(radius::ROW).fill(c.well)
        .child(text(words).font(ty::LABEL).color(c.ink).grow(1.0).min_w(0.0).wrap())
        .child(button(&s.theme.kit, "docs-undo-written", s.tr(undo), Weight::Secondary).help(s.tr(undo_help)).on_press(|s: &mut State| s.docs_undo_written()))
        .child(button(&s.theme.kit, "docs-keep-written", s.tr(keep), Weight::Secondary).help(s.tr(keep_help)).on_press(|s: &mut State| s.docs_keep_written())))
}

pub(super) fn changed(s: &State, review: &Review, part: impl Fn(&str, usize) -> El) -> El {
    let (c, states) = (&s.theme.c, &s.theme.kit.c);
    let marked = |name: &str, bar: rune::Color, wash: rune::Color, body: El| {
        row().w_full().radius(radius::ROW).fill(wash).label(s.tr(name)).role("group")
            .child(rune::el().w(step::HALF).fill(bar))
            .child(col().grow(1.0).min_w(0.0).px(step::S3).py(step::S2).gap(step::S1).child(text(s.tr(name)).font(ty::MICRO).color(c.ink_muted)).child(body))
    };
    let rows = review.changes.iter().enumerate().map(|(at, change)| {
        let row = match change {
            Change::Same(words) => part(words, at),
            Change::Removed(words) => marked("Removed", states.danger.icon, states.danger.bg, part(words, at).opacity(0.7)),
            Change::Added(words) => marked("Added", states.success.icon, states.success.bg, part(words, at)),
        };
        row.key(format!("docs-change-{at}"))
    });
    col().key("docs-changes").w_full().gap(step::S3).children(rows)
}
