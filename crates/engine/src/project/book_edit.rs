use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Deserialize;

use super::book::{self, Book, BookError, Chapter, DOC_DIR, Entry, FRONT, SUMMARY};
use super::book_rename::{self, Moves};
use super::book_reorder::{self, Place};
use super::book_start;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewPage {
    pub title: String,
    pub text: String,
    #[serde(default)]
    pub under: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Move {
    pub page: String,
    #[serde(default)]
    pub under: Option<String>,
    #[serde(default)]
    pub before: Option<String>,
    #[serde(default)]
    pub after: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rename {
    pub page: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delete {
    pub page: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    Create(NewPage),
    Move(Move),
    Rename(Rename),
    Delete(Delete),
}

impl Edit {
    pub fn asked(op: &str, args: serde_json::Value) -> Option<Result<Edit, String>> {
        let made = match op {
            "page_create" => serde_json::from_value(args).map(Edit::Create),
            "page_move" => serde_json::from_value(args).map(Edit::Move),
            "page_rename" => serde_json::from_value(args).map(Edit::Rename),
            "page_delete" => serde_json::from_value(args).map(Edit::Delete),
            _ => return None,
        };
        Some(made.map_err(|error| error.to_string()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Done {
    pub from: String,
    pub page: String,
    pub moves: Vec<Moves>,
    before: BTreeMap<String, String>,
    after: BTreeMap<String, String>,
}

fn refused(words: impl Into<String>) -> BookError {
    BookError::Refused(words.into())
}

fn named(page: &str) -> Result<String, BookError> {
    book::page_named(page).ok_or_else(|| refused(format!("{page:?} is not a page: name a file such as {DOC_DIR}/power.md")))
}

fn numbered(book: &Book, page: &str) -> Result<Chapter, BookError> {
    let page = named(page)?;
    let found = book.chapters().find(|chapter| chapter.page.as_ref() == Some(&page));
    found.filter(|chapter| chapter.number.is_some()).cloned().ok_or_else(|| refused(format!("{page} is not a numbered page of {DOC_DIR}/{SUMMARY}")))
}

fn create(dir: &Path, project: &str, new: &NewPage) -> Result<(String, String, Vec<Moves>), BookError> {
    let title = new.title.trim();
    if title.is_empty() {
        return Err(refused("the page needs a title"));
    }
    if book::read(dir)?.is_empty() {
        book_start::create_book(dir, project, "Home", "Documentation")?;
    }
    let parent = new.under.as_deref().map(|under| numbered(&book::read(dir)?, under)).transpose()?;
    let (page, moves) = book::create_page(dir, title, parent.as_ref().and_then(|parent| parent.page.as_deref()))?;
    let text = new.text.trim();
    let headed = book::headings(text).first().is_some_and(|heading| heading.level == 1);
    let text = if headed { format!("{text}\n") } else { format!("# {title}\n\n{text}\n") };
    book::save_page(dir, &page, &text, None)?;
    Ok((page.clone(), page, moves.into_iter().collect()))
}

fn shift(dir: &Path, to: &Move) -> Result<(String, String, Vec<Moves>), BookError> {
    let book = book::read(dir)?;
    let page = named(&to.page)?;
    let text = book::read_page(dir, &page)?;
    if !book::is_inner(&page) || text.is_none() && !book.lists(&page) {
        return Err(refused(format!("{page} is not a page that moves")));
    }
    let chapter = match book.chapters().find(|chapter| chapter.page.as_ref() == Some(&page)) {
        Some(_) => numbered(&book, &page)?,
        None => Chapter { title: book::title_of(&text.unwrap_or_default(), &page), page: Some(page.clone()), depth: 0, number: None },
    };
    let (target, place) = match (&to.under, &to.before, &to.after) {
        (Some(under), None, None) => (numbered(&book, under)?, Place::LastUnder),
        (None, Some(before), None) => (numbered(&book, before)?, Place::Before),
        (None, None, Some(after)) => (numbered(&book, after)?, Place::After),
        (None, None, None) => {
            let last = book.chapters().filter(|chapter| chapter.number.is_some() && chapter.depth == 0).last();
            (last.cloned().ok_or_else(|| refused("the index has no numbered page"))?, Place::After)
        }
        _ => return Err(refused("give one of under, before and after")),
    };
    if target.page.as_ref() == Some(&page) {
        return Ok((page.clone(), page, Vec::new()));
    }
    if target.page.as_deref().is_some_and(|target| book.trail(target).iter().any(|above| above.page.as_ref() == Some(&page))) {
        return Err(refused(format!("{page} cannot go under itself")));
    }
    let moves = book_reorder::place_chapter(dir, &chapter, &target, place)?;
    let now = moves.iter().fold(page.clone(), |page, moves| moves.of(&page));
    Ok((page, now, moves))
}

fn rename(dir: &Path, to: &Rename) -> Result<(String, String, Vec<Moves>), BookError> {
    let page = named(&to.page)?;
    let title = to.title.trim();
    if title.is_empty() || !book::is_inner(&page) || book::read_page(dir, &page)?.is_none() {
        return Err(refused(if title.is_empty() { "the page needs a title".to_owned() } else { format!("{page} is not a page that can be renamed") }));
    }
    let moves = book_rename::rename_page(dir, &page, title)?;
    Ok((page.clone(), moves.of(&page), vec![moves]))
}

fn delete(dir: &Path, gone: &Delete) -> Result<(String, String, Vec<Moves>), BookError> {
    let page = named(&gone.page)?;
    let book = book::read(dir)?;
    let present = book::page_path(dir, &page).is_file();
    if !book::is_inner(&page) || !present && !book.lists(&page) {
        return Err(refused(format!("{page} is not a page that can be deleted")));
    }
    if !book.children(&page).is_empty() {
        return Err(refused(format!("{page} has subpages: move or delete them first")));
    }
    if book.lists(&page) {
        book_reorder::drop_line(dir, &page)?;
    }
    if present {
        book_rename::remove_file(dir, &page)?;
    }
    Ok((page, book::HOME.to_owned(), Vec::new()))
}

pub fn linking(dir: &Path, page: &str) -> Result<Vec<String>, BookError> {
    let summary = format!("{DOC_DIR}/{SUMMARY}");
    let leads = |from: &str, text: &str| book::links(text).iter().any(|target| matches!(book::resolve(from, target), book::Link::Page { page: to, .. } if to == page));
    Ok(texts(dir)?.into_iter().filter(|(from, text)| *from != summary && from != page && leads(from, text)).map(|(from, _)| from).collect())
}

fn texts(dir: &Path) -> Result<BTreeMap<String, String>, BookError> {
    let book = book::read(dir)?;
    let listed = book.entries.iter().filter_map(|entry| if let Entry::Chapter(chapter) = entry { chapter.page.clone() } else { None });
    let summary = format!("{DOC_DIR}/{SUMMARY}");
    let every = listed.chain(book.unlisted.iter().cloned()).chain([book::HOME, FRONT, book_start::SETTINGS, &summary].map(str::to_owned));
    let mut held = BTreeMap::new();
    for page in every {
        if let Some(text) = book::read_page(dir, &page)? {
            held.insert(page, text);
        }
    }
    Ok(held)
}

pub fn apply(dir: &Path, project: &str, edit: &Edit) -> Result<Done, BookError> {
    let before = texts(dir)?;
    let (from, page, moves) = match edit {
        Edit::Create(new) => create(dir, project, new)?,
        Edit::Move(to) => shift(dir, to)?,
        Edit::Rename(to) => rename(dir, to)?,
        Edit::Delete(gone) => delete(dir, gone)?,
    };
    Ok(Done { from, page, moves, before, after: texts(dir)? })
}

fn mirror(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (kind, target) = (entry.file_type()?, to.join(entry.file_name()));
        if kind.is_dir() {
            mirror(&entry.path(), &target)?;
        } else if entry.path().extension().is_some_and(|extension| extension == "md") {
            fs::copy(entry.path(), target)?;
        } else {
            fs::write(target, "")?;
        }
    }
    Ok(())
}

pub fn preview(dir: &Path, project: &str, edit: &Edit) -> Result<Done, BookError> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let copy = std::env::temp_dir().join(format!("kelvin-pages-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let copied = || -> std::io::Result<()> {
        fs::create_dir_all(&copy)?;
        if dir.join(DOC_DIR).is_dir() {
            mirror(&dir.join(DOC_DIR), &copy.join(DOC_DIR))?;
        }
        for file in [FRONT, book_start::SETTINGS] {
            if dir.join(file).is_file() {
                fs::copy(dir.join(file), copy.join(file))?;
            }
        }
        Ok(())
    };
    let done = copied().map_err(|error| BookError::Io { path: copy.clone(), error }).and_then(|()| apply(&copy, project, edit));
    let cleared = fs::remove_dir_all(&copy).map_err(|error| BookError::Io { path: copy.clone(), error });
    done.and_then(|done| cleared.map(|()| done))
}

impl Done {
    fn now(&self, page: &str) -> String {
        self.moves.iter().fold(page.to_owned(), |page, moves| moves.of(&page))
    }

    pub fn text(&self) -> &str {
        self.after.get(&self.page).map_or("", String::as_str)
    }

    pub fn relinked(&self) -> usize {
        let summary = format!("{DOC_DIR}/{SUMMARY}");
        self.before.iter().filter(|(page, text)| **page != summary && **page != self.from && self.after.get(&self.now(page)) != Some(*text)).count()
    }

    fn matches(&self, dir: &Path, texts: &BTreeMap<String, String>) -> Result<bool, BookError> {
        for page in self.before.keys().chain(self.after.keys()).filter(|page| self.before.get(*page) != self.after.get(*page)) {
            if book::read_page(dir, page)?.as_ref() != texts.get(page) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn fits(&self, dir: &Path) -> Result<bool, BookError> {
        self.matches(dir, &self.before)
    }

    pub fn happened(&self, dir: &Path) -> Result<bool, BookError> {
        self.matches(dir, &self.after)
    }

    pub fn was(&self) -> &str {
        self.before.get(&self.from).map_or("", String::as_str)
    }

    pub fn undo(&self, dir: &Path) -> Result<(), BookError> {
        if !self.matches(dir, &self.after)? {
            return Err(BookError::Changed(book::page_path(dir, &self.page)));
        }
        let kept: Vec<String> = self.before.keys().map(|page| self.now(page)).collect();
        for page in self.after.keys().filter(|page| !kept.contains(page)) {
            book_rename::remove_file(dir, page)?;
        }
        for moves in self.moves.iter().rev() {
            book_rename::shift(dir, &moves.reversed())?;
        }
        for (page, text) in &self.before {
            match book::read_page(dir, page)? {
                None => book::write_new(&book::page_path(dir, page), text)?,
                Some(now) if now != *text => book::save_page(dir, page, text, None)?,
                Some(_) => {}
            }
        }
        Ok(())
    }
}
