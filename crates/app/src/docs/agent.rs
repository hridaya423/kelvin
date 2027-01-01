use std::fs;

use kelvin_engine::project::book::{self, BookError};
use kelvin_engine::project::book_changes::{self, Change};
use kelvin_engine::project::book_edit::{self, Done, Edit};
use rune::{El, col, row, text};
use rune_kit::glyphs;

use super::{At, Docs, docs};
use crate::shell::chrome::{Weight, button, icon_button};
use crate::shell::confirm::{self, Dialog, Reply};
use crate::shell::feedback::Kind;
use crate::shell::model::Proposal;
use crate::shell::{Page, State};
use crate::theme::{radius, space, step, text as ty};

const SELECTION_SAID: usize = 2000;
const RULES: &str = "The pages are Markdown files in Doc/, in mdBook's format: Doc/README.md is the first page and Doc/SUMMARY.md the index. A page with subpages is the README.md of their folder, as Doc/power/README.md with Doc/power/regulator.md, and any other page is a file such as Doc/tests.md; names are lower case with hyphens and no accents. kelvin.pages looks after the index, the folders and the links: kelvin.pages.list(), create({title, text, under}), move(page, {under, before or after}), rename(page, title) and delete(page). Use them, and do not write Doc/SUMMARY.md yourself. Delete a page only when the person asks for it. \
In a script, kelvin.read(path) gives a page and kelvin.write(path, text) replaces the whole text of a page that exists; the person reviews each change before it is written, so keep the words that need no change as they are. \
Pictures go in Doc/img/: the render tool saves one with save:\"Doc/img/name.png\" and view:\"schematic\" (sheet picks the page), \"board\" or \"3d\"; Doc/img/cover.png is on the cover of the PDF. A ```mermaid block shows as a diagram. A link to a part is [U3](../board.kicad_pcb#U3) with the name of the board file; every link is relative to its page. \
Take names and values from the design, and say so where the design does not tell something instead of guessing it. Write in the language of the pages, or of the person when there are none. Be brief in the chat; a page is as long as its reader needs. \
When the person asks to document the whole board and names no structure, use a first page that says what the board does, then power, connectors, assembly, tests and the bill of materials, and leave out what this board does not have.";

#[derive(Clone, Debug)]
pub struct Review {
    pub page: String,
    pub author: String,
    before: Option<String>,
    after: String,
    changes: Vec<Change>,
    pub(super) edit: Option<Done>,
    words: String,
}

pub enum Asked {
    Shown(Proposal),
    Elsewhere,
    Fails,
}

fn operation(target: &str) -> Option<String> {
    target.strip_prefix("kelvin.pages.").map(|name| format!("page_{name}"))
}

fn past(words: &str) -> String {
    [("Add ", "added "), ("Move ", "moved "), ("Rename ", "renamed "), ("Delete ", "deleted ")].into_iter().find_map(|(now, then)| words.strip_prefix(now).map(|rest| format!("{then}{rest}"))).unwrap_or_else(|| words.to_owned())
}

pub(super) fn counted(count: usize, one: &str, many: &str) -> String {
    if count == 1 { format!("1 {one}") } else { format!("{count} {many}") }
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
            _ if d.book.is_empty() => "Docs open, and the project has no documentation yet".to_owned(),
            At::Page(page) if d.text.is_some() => format!("the page {page} (\"{}\") open in the project's documentation", d.title_of(page)),
            At::Page(page) => format!("the page {page} open in the project's documentation, and it has no file yet"),
            At::Draft(title) => format!("the page \"{title}\" open in the project's documentation; it is in the index and has no file yet"),
        };
        let selected = d.draft.as_ref().map(|draft| {
            let (a, b) = draft.edit.range();
            draft.edit.text[a..b].chars().take(SELECTION_SAID).collect::<String>()
        });
        let selected = selected.filter(|words| !words.trim().is_empty()).map_or_else(String::new, |words| format!(" Selected text: {words:?}."));
        Some(format!("docs: the person has {place}.{selected} {RULES}"))
    }

    pub fn docs_prompt(&mut self, prompt: &str, again: fn(&mut State)) -> Option<String> {
        if self.docs_offer_book(again) {
            return None;
        }
        if let Err(problem) = self.docs_ready_to_ask() {
            self.agent_bar.problem = Some(problem);
            return None;
        }
        Some(self.docs_context().map_or_else(|| prompt.to_owned(), |context| format!("[{context}]\n\n{prompt}")))
    }

    pub fn docs_offer_book(&mut self, then: fn(&mut State)) -> bool {
        let shown = self.page() == Some(Page::Docs);
        let Some(d) = self.docs.as_mut().filter(|d| shown && d.book.is_empty() && !d.asked_for_book) else { return false };
        d.asked_for_book = true;
        let (title, words) = (self.tr("Create the documentation first?").to_owned(), self.tr("This project has no documentation yet. Kelvin can write its first page, its index and book.toml, so that the agent adds to them.").to_owned());
        let dialog = Dialog::new(&title, &words, move |s: &mut State, answer| match answer.reply {
            Reply::Yes => match s.docs_make_book() {
                Ok(page) => {
                    let d = docs(s);
                    d.reload_book();
                    d.show(At::Page(page));
                    then(s);
                }
                Err(error) => docs(s).error = Some(error.to_string()),
            },
            Reply::No => then(s),
            _ => docs(s).asked_for_book = false,
        });
        confirm::show(self, dialog.buttons(&[(Reply::Yes, "Create and Ask"), (Reply::No, "Only Ask"), (Reply::Cancel, "Cancel")], Some(Reply::Yes)));
        true
    }

    pub fn docs_ready_to_ask(&mut self) -> Result<(), String> {
        if self.page() != Some(Page::Docs) || self.docs_save() {
            return Ok(());
        }
        Err(self.tr("The page is not saved. Choose which version to keep, then ask again.").to_owned())
    }

    pub fn docs_propose(&mut self, author: &str, target: &str, args: &str) -> Asked {
        let edit = operation(target).and_then(|op| Edit::asked(&op, serde_json::from_str(args).unwrap_or_default()));
        if edit.is_none() && asked_page(args).is_none_or(|_| target != "kelvin.write") {
            return Asked::Elsewhere;
        }
        if self.docs.is_none() {
            self.open_docs();
        }
        if self.docs.is_none() || !self.docs_keep_draft() {
            return Asked::Elsewhere;
        }
        self.docs_catch_up();
        let d = docs(self);
        let review = match edit {
            Some(Err(_)) => return Asked::Fails,
            Some(Ok(edit)) => match book_edit::preview(&d.dir, &d.project, &edit) {
                Ok(done) => d.review_of_edit(author, &edit, done),
                Err(_) => return Asked::Fails,
            },
            None => {
                let Some((page, after)) = asked_page(args) else { return Asked::Elsewhere };
                let Ok(before) = book::read_page(&d.dir, &page) else { return Asked::Fails };
                let changes = book_changes::changes(before.as_deref().unwrap_or_default(), &after);
                Review { page, author: author.to_owned(), before, after, changes, edit: None, words: String::new() }
            }
        };
        let title = if review.edit.is_some() { review.words.clone() } else { format!("{} {}", if review.before.is_some() { "Change" } else { "Add" }, review.page) };
        let summary = match &review.edit {
            Some(done) if !matches!(review.changes.as_slice(), [Change::Added(_)]) => d.effects(done),
            _ => review.summary(),
        };
        let proposal = Proposal { title, author: author.to_owned(), summary, commands: vec![review.page.clone()], files: 1 };
        d.naming = None;
        d.renaming = None;
        d.show(At::Page(review.page.clone()));
        d.review = Some(review);
        d.hold_pictures();
        Asked::Shown(proposal)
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
        let fits = match &review.edit {
            Some(done) => matches!(done.fits(&d.dir), Ok(true)),
            None => matches!(book::read_page(&d.dir, &review.page), Ok(now) if now == review.before),
        };
        if !fits {
            d.load();
            let words = format!("{} changed after the agent read it. Ask again.", review.page);
            self.say(Kind::Refusal { near: None }, "Nothing was written", words);
            return false;
        }
        d.landing.clone_from(&review.edit);
        d.keep_for_undo(review);
        true
    }

    pub fn docs_catch_up(&mut self) {
        let Some(d) = self.docs.as_mut().filter(|d| d.review.is_none()) else { return };
        d.land();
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
        let Some(at) = d.written.iter().rposition(|held| Some(held.page.as_str()) == d.page()) else { return };
        let held = d.written.remove(at);
        if let Some(done) = &held.edit {
            let undone = done.undo(&d.dir);
            if undone.is_ok() {
                done.moves.iter().rev().for_each(|moves| d.follow(&moves.reversed()));
                let page = if book::page_path(&d.dir, &done.from).exists() { done.from.as_str() } else { book::HOME };
                d.at = At::Page(page.to_owned());
            }
            d.reload_book();
            d.load();
            d.error = undone.err().map(|error| error.to_string());
            return;
        }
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
        if let Some(at) = d.written.iter().rposition(|held| Some(held.page.as_str()) == d.page()) {
            d.written.remove(at);
        }
    }
}

impl Docs {
    pub(super) fn forget_discarded(&mut self) {
        self.written.retain(|held| !held.author.is_empty() || held.edit.is_some());
    }

    pub(super) fn discarded(&mut self, page: String, typed: String, after: String) {
        self.keep_for_undo(Review { page, author: String::new(), before: Some(typed), after, changes: Vec::new(), edit: None, words: String::new() });
    }

    pub(super) fn keep_for_undo(&mut self, mut review: Review) {
        if let Some(done) = &review.edit {
            review.page.clone_from(&done.page);
        } else {
            self.written.retain(|held| held.edit.is_some() || held.page != review.page);
        }
        self.written.push(review);
    }

    pub(super) fn review_of_edit(&self, author: &str, edit: &Edit, done: Done) -> Review {
        let title = self.title_of(&done.from);
        let near = |page: &Option<String>| page.as_deref().and_then(book::page_named).map(|page| self.title_of(&page));
        let words = match edit {
            Edit::Create(new) => near(&new.under).map_or_else(|| format!("Add {}", new.title.trim()), |under| format!("Add {} under {under}", new.title.trim())),
            Edit::Move(to) => match (near(&to.under), near(&to.before), near(&to.after)) {
                (Some(under), ..) => format!("Move {title} under {under}"),
                (_, Some(before), _) => format!("Move {title} before {before}"),
                (.., Some(after)) => format!("Move {title} after {after}"),
                _ => format!("Move {title} to the end of the index"),
            },
            Edit::Rename(to) => format!("Rename {title} to {}", to.title.trim()),
            Edit::Delete(_) => format!("Delete {title}"),
        };
        let changes = match edit {
            Edit::Create(_) => vec![Change::Added(done.text().to_owned())],
            Edit::Delete(_) => vec![Change::Removed(done.was().to_owned())],
            _ => Vec::new(),
        };
        let page = done.from.clone();
        let after = done.text().to_owned();
        Review { page, author: author.to_owned(), before: None, after, changes, edit: Some(done), words }
    }

    fn effects(&self, done: &Done) -> String {
        if done.page == book::HOME {
            let left = book_edit::linking(&self.dir, &done.from).unwrap_or_default();
            return if left.is_empty() { "No page links to it.".to_owned() } else { format!("{} to it and would lead nowhere: {}.", counted(left.len(), "page links", "pages link"), left.join(", ")) };
        }
        let place = if done.page == done.from { "Its file stays where it is.".to_owned() } else { format!("{} becomes {}.", done.from, done.page) };
        match done.relinked() {
            0 => place,
            count => format!("{place} Links change in {}.", counted(count, "other page", "other pages")),
        }
    }

    pub(super) fn reviewed(&self) -> Option<&Review> {
        self.review.as_ref().filter(|review| Some(review.page.as_str()) == self.page())
    }
}

impl Review {
    pub(super) fn keeps_the_text(&self) -> bool {
        self.edit.is_some() && self.changes.is_empty()
    }

    pub(super) fn proposed(&self) -> &str {
        &self.after
    }
}

pub(super) fn written(s: &State, d: &Docs) -> Option<El> {
    let c = &s.theme.c;
    let held = d.written.iter().rfind(|held| Some(held.page.as_str()) == d.page())?;
    let own = held.author.is_empty();
    let words = if held.edit.is_some() { format!("{} {}.", if own { s.tr("You") } else { held.author.as_str() }, past(&held.words)) } else if own { s.tr("You discarded your changes.").to_owned() } else if held.before.is_some() { s.tr_with("%s changed this page.", &[&held.author]) } else { s.tr_with("%s wrote this page.", &[&held.author]) };
    let (undo, undo_help) = if own { ("Bring back", "Put your discarded text back into the page") } else { ("Undo", "Put the page back as it was before") };
    let hide = if own {
        icon_button(c, "docs-keep-written".into(), &glyphs::CLOSE, space::ROW_H, false).label(s.tr("Hide")).help(s.tr("Hide this line"))
    } else {
        button(&s.theme.kit, "docs-keep-written", s.tr("Keep"), Weight::Secondary).help(s.tr("Keep the change and hide this line"))
    };
    Some(row().key("docs-written").gap(step::S2).items_center().mb(step::S3).px(step::S2H).py(step::S1H).radius(radius::ROW).fill(c.well)
        .child(text(words).font(ty::LABEL).color(c.ink).grow(1.0).min_w(0.0).wrap())
        .child(button(&s.theme.kit, "docs-undo-written", s.tr(undo), Weight::Secondary).help(s.tr(undo_help)).on_press(|s: &mut State| s.docs_undo_written()))
        .child(hide.on_press(|s: &mut State| s.docs_keep_written())))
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

pub(super) fn plan(s: &State, d: &Docs, review: &Review) -> Option<El> {
    let c = &s.theme.c;
    let done = review.edit.as_ref()?;
    Some(col().key("docs-plan").w_full().gap(step::S1).mb(step::S3).px(step::S3).py(step::S2H).radius(radius::ROW).fill(c.well).border(1.0, c.accent)
        .child(text(review.words.clone()).font(ty::LABEL_STRONG).color(c.ink).wrap())
        .child(text(d.effects(done)).font(ty::LABEL).color(c.ink_muted).wrap()))
}
