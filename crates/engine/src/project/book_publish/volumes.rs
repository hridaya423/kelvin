use std::ops::Range;
use std::path::{Path, PathBuf};

use super::super::book::{self, Book, Chapter, Entry, Link};
use super::{Format, PublishError, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Split {
    Together,
    Apart,
}

#[derive(Clone, Debug)]
pub struct Section {
    pub title: String,
    pub number: Option<String>,
    pub pages: usize,
    entries: Range<usize>,
    home: bool,
}

pub struct Shelf {
    pub sections: Vec<Section>,
    dir: PathBuf,
    project: String,
    name: String,
    book: Book,
}

#[derive(Clone, Debug)]
pub struct Volume {
    pub title: String,
    pub name: String,
    pub project: String,
    pub section: Option<String>,
    pub(super) book: Book,
    pub(super) pages: Vec<String>,
}

fn safe(name: &str) -> String {
    let clean: String = name.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '-' } else { c }).collect();
    clean.trim().trim_end_matches('.').to_owned()
}

impl Volume {
    pub fn file_name(&self, format: Format) -> String {
        let project = &self.project;
        match (&self.section, format) {
            (Some(section), Format::Pdf) => format!("{project} - {section}.pdf"),
            (Some(section), Format::Html) => format!("{project} - {section}"),
            (None, Format::Pdf) => format!("{project}.pdf"),
            (None, Format::Html) => format!("{project}-docs"),
        }
    }
}

fn pages_of(dir: &Path, book: &Book) -> Vec<String> {
    let held = |page: &String| page != book::HOME || book.home || book.lists(page);
    book.reading_order().into_iter().filter(|page| held(page) && book::page_path(dir, page).exists()).collect()
}

fn renumbered(mut entries: Vec<Entry>) -> Vec<Entry> {
    let mut numbers = Vec::new();
    for entry in &mut entries {
        if let Entry::Chapter(chapter) = entry
            && chapter.number.is_some()
        {
            chapter.number = Some(book::next_number(&mut numbers, chapter.depth + 1));
        }
    }
    entries
}

impl Shelf {
    pub fn read(dir: &Path, project: &str, home: &str) -> Result<Shelf> {
        let book = book::read(dir).map_err(PublishError::Book)?;
        let mut sections = Vec::new();
        if book.home && !book.lists(book::HOME) {
            sections.push(Section { title: home.to_owned(), number: None, pages: 1, entries: 0..0, home: true });
        }
        let tops: Vec<usize> = (0..book.entries.len()).filter(|at| !matches!(&book.entries[*at], Entry::Chapter(chapter) if chapter.depth > 0)).collect();
        for (nth, at) in tops.iter().enumerate() {
            let Entry::Chapter(top) = &book.entries[*at] else { continue };
            let entries = *at..tops.get(nth + 1).copied().unwrap_or(book.entries.len());
            let written = |entry: &&Entry| matches!(entry, Entry::Chapter(Chapter { page: Some(page), .. }) if book::page_path(dir, page).exists());
            let pages = book.entries[entries.clone()].iter().filter(written).count();
            if pages > 0 {
                sections.push(Section { title: top.title.clone(), number: top.number.clone(), pages, entries, home: top.page.as_deref() == Some(book::HOME) });
            }
        }
        let front = book::read_page(dir, book::HOME).map_err(PublishError::Book)?.unwrap_or_default();
        let name = book::headings(&front).into_iter().find(|heading| heading.level == 1 && !heading.title.is_empty()).map_or_else(|| project.to_owned(), |heading| heading.title);
        Ok(Shelf { sections, dir: dir.to_path_buf(), project: project.to_owned(), name, book })
    }

    pub fn section_of(&self, entry: usize) -> Option<usize> {
        self.sections.iter().position(|section| section.entries.contains(&entry))
    }

    fn volume(&self, title: &str, section: Option<String>, book: Book, format: Format) -> Option<Volume> {
        let mut pages = pages_of(&self.dir, &book);
        if format == Format::Pdf && pages.iter().any(|page| !book.unlisted.contains(page)) {
            pages.retain(|page| !book.unlisted.contains(page));
        }
        (!pages.is_empty()).then(|| Volume { title: title.to_owned(), name: self.name.clone(), project: self.project.clone(), section, book, pages })
    }

    fn together(&self, chosen: &[bool]) -> Book {
        let (mut entries, mut part) = (Vec::new(), None);
        for (at, entry) in self.book.entries.iter().enumerate() {
            match entry {
                Entry::Part(_) => part = Some(entry.clone()),
                Entry::Chapter(_) if self.section_of(at).is_some_and(|section| chosen[section]) => entries.extend(part.take().into_iter().chain([entry.clone()])),
                _ => {}
            }
        }
        let home = self.sections.iter().zip(chosen).any(|(section, chosen)| section.home && *chosen);
        Book { entries: renumbered(entries), home, unlisted: Vec::new(), ..self.book.clone() }
    }

    fn alone(&self, section: &Section) -> Book {
        let mut entries = self.book.entries[section.entries.clone()].to_vec();
        for (at, entry) in entries.iter_mut().enumerate() {
            let Entry::Chapter(chapter) = entry else { continue };
            if at == 0 {
                chapter.number = None;
            } else {
                chapter.depth -= 1;
            }
        }
        Book { entries: renumbered(entries), home: section.home, unlisted: Vec::new(), ..self.book.clone() }
    }

    pub fn volumes(&self, chosen: &[bool], split: Split, format: Format) -> Vec<Volume> {
        let count = chosen.iter().filter(|chosen| **chosen).count();
        if count == self.sections.len() && (split == Split::Together || count < 2) {
            return self.volume(&self.name, None, self.book.clone(), format).into_iter().collect();
        }
        if split == Split::Together && count > 1 {
            return self.volume(&self.name, None, self.together(chosen), format).into_iter().collect();
        }
        let mut names: Vec<String> = Vec::new();
        let mut made = Vec::new();
        for (section, _) in self.sections.iter().zip(chosen).filter(|(_, chosen)| **chosen) {
            let plain = safe(&section.title);
            let taken = |name: &str| names.iter().any(|held| held.to_lowercase() == name.to_lowercase());
            let name = if taken(&plain) { (2..).map(|nth| format!("{plain} {nth}")).find(|name| !taken(name)).unwrap_or_default() } else { plain };
            names.push(name.clone());
            let title = if section.home { &self.name } else { &section.title };
            made.extend(self.volume(title, Some(name), self.alone(section), format));
        }
        made
    }

    fn title_of(&self, page: &str, text: &str) -> String {
        self.book.chapters().find(|chapter| chapter.page.as_deref() == Some(page)).map_or_else(|| book::title_of(text, page), |chapter| chapter.title.clone())
    }

    pub fn left_out(&self, volumes: &[Volume]) -> Vec<(String, String)> {
        let text = |page: &str| book::read_page(&self.dir, page).ok().flatten();
        let mut found = Vec::new();
        for volume in volumes {
            for from in &volume.pages {
                let Some(words) = text(from) else { continue };
                for link in book::links(&words) {
                    let Link::Page { page, .. } = book::resolve(from, &link) else { continue };
                    if page == book::FRONT || volume.pages.contains(&page) {
                        continue;
                    }
                    let Some(target) = text(&page) else { continue };
                    let pair = (self.title_of(from, &words), self.title_of(&page, &target));
                    if !found.contains(&pair) {
                        found.push(pair);
                    }
                }
            }
        }
        found
    }
}
