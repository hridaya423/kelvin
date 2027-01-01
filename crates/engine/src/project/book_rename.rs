use std::fs;
use std::path::Path;

use pulldown_cmark::{Event, Options, Parser, Tag};

use super::book::{self, Book, BookError, Chapter, DOC_DIR, FRONT, HOME, Link};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moves {
    page: (String, String),
    folder: Option<(String, String)>,
}

impl Moves {
    pub(super) fn retargeted(&self, summary: &str) -> String {
        let page = summary.replace(&format!("]({})", book::list_target(&self.page.0)), &format!("]({})", book::list_target(&self.page.1)));
        match &self.folder {
            Some((old, new)) => page.replace(&format!("]({}/", book::list_target(old)), &format!("]({}/", book::list_target(new))),
            None => page,
        }
    }

    pub fn reversed(&self) -> Moves {
        let turned = |(old, new): &(String, String)| (new.clone(), old.clone());
        Moves { page: turned(&self.page), folder: self.folder.as_ref().map(turned) }
    }

    pub fn of(&self, path: &str) -> String {
        if path == self.page.0 {
            return self.page.1.clone();
        }
        if let Some((old, new)) = &self.folder
            && let Some(rest) = path.strip_prefix(&format!("{old}/"))
        {
            return format!("{new}/{rest}");
        }
        path.to_owned()
    }
}

fn folder_of(page: &str) -> &str {
    page.rsplit_once('/').map_or("", |(folder, _)| folder)
}

pub fn relative(from: &str, to: &str) -> String {
    let from: Vec<&str> = folder_of(from).split('/').filter(|part| !part.is_empty()).collect();
    let to_parts: Vec<&str> = to.split('/').collect();
    let shared = from.iter().zip(&to_parts).take_while(|(a, b)| a == b).count();
    let ups = std::iter::repeat_n("..", from.len() - shared);
    ups.chain(to_parts[shared..].iter().copied()).collect::<Vec<_>>().join("/")
}

fn target_span(text: &str, range: std::ops::Range<usize>, target: &str) -> Option<std::ops::Range<usize>> {
    let slice = &text[range.clone()];
    let mut from = 0;
    while let Some(at) = slice[from..].find("](") {
        let start = from + at + 2;
        let rest = &slice[start..];
        let start = if rest.starts_with('<') { start + 1 } else { start };
        if slice[start..].starts_with(target) {
            return Some(range.start + start..range.start + start + target.len());
        }
        from = start;
    }
    None
}

fn relinked(text: &str, old_page: &str, new_page: &str, moves: &Moves) -> String {
    let retarget = |target: &str| {
        let path = match book::resolve(old_page, target) {
            Link::Page { page: file, .. } | Link::File(file) | Link::Design { file, .. } => file,
            _ => return None,
        };
        let moved = moves.of(&path);
        let written = target.split('#').next().unwrap_or_default().to_owned();
        let wanted = relative(new_page, &moved).replace(' ', "%20");
        let stays = moved == path && old_page == new_page;
        (!stays && !written.is_empty() && wanted != written).then_some((written, wanted))
    };
    let events = Parser::new_ext(text, Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS).into_offset_iter();
    let defined = events.reference_definitions().iter().filter_map(|(_, link)| {
        let (written, wanted) = retarget(&link.dest)?;
        let at = link.span.start + text[link.span.clone()].find("]:")? + 2;
        let at = at + text[at..link.span.end].find(&written)?;
        Some((at..at + written.len(), wanted))
    });
    let mut edits: Vec<_> = defined.collect();
    for (event, range) in events {
        let Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) = event else { continue };
        let Some((written, wanted)) = retarget(&dest_url) else { continue };
        let Some(span) = target_span(text, range, &written) else { continue };
        edits.push((span, wanted));
    }
    edits.sort_by_key(|(span, _)| span.start);
    let mut out = text.to_owned();
    for (span, wanted) in edits.into_iter().rev() {
        out.replace_range(span, &wanted);
    }
    out
}

fn retitled_summary(summary: &str, old_target: &str, new_target: &str, title: &str) -> String {
    let needle = format!("]({old_target})");
    summary
        .split_inclusive('\n')
        .map(|line| match line.find(&needle) {
            Some(close) => match line[..close].rfind('[') {
                Some(open) => format!("{}[{title}]({new_target}){}", &line[..open], &line[close + needle.len()..]),
                None => line.to_owned(),
            },
            None => line.to_owned(),
        })
        .collect()
}

fn retitled_page(text: &str, old_title: &str, title: &str) -> String {
    let Some(heading) = book::headings(text).into_iter().find(|heading| heading.level == 1) else { return text.to_owned() };
    if heading.title != old_title {
        return text.to_owned();
    }
    let end = text[heading.line..].find('\n').map_or(text.len(), |at| heading.line + at);
    let line = &text[heading.line..end];
    let hashes = line.len() - line.trim_start_matches('#').len();
    format!("{}{} {title}{}", &text[..heading.line], &line[..hashes], &text[end..])
}

fn all_pages(dir: &Path) -> Result<Vec<String>, BookError> {
    let found = book::read(dir)?;
    let mut pages: Vec<String> = found.chapters().filter_map(|chapter| chapter.page.clone()).chain(found.unlisted.iter().cloned()).filter(|page| book::page_path(dir, page).exists()).collect();
    pages.extend([FRONT, HOME].map(str::to_owned));
    pages.sort();
    pages.dedup();
    Ok(pages)
}

pub fn rename_page(dir: &Path, page: &str, title: &str) -> Result<Moves, BookError> {
    let found = book::read(dir)?;
    let old_title = found.chapters().find(|chapter| chapter.page.as_deref() == Some(page)).map(|chapter| chapter.title.clone()).unwrap_or_else(|| book::read_page(dir, page).ok().flatten().map(|text| book::title_of(&text, page)).unwrap_or_default());
    let old_folder = book::subpage_folder(page).to_owned();
    let new_folder = format!("{}/{}", folder_of(&old_folder), book::file_name_of(title));
    let new_page = format!("{new_folder}{}", &page[old_folder.len()..]);
    let folder_moves = book::page_path(dir, &old_folder).is_dir() && old_folder != new_folder;
    for (taken, moves) in [(&new_page, new_page != page), (&new_folder, folder_moves)] {
        if moves && book::page_path(dir, taken).exists() {
            return Err(BookError::Exists(book::page_path(dir, taken)));
        }
    }
    let moves = Moves { page: (page.to_owned(), new_page.clone()), folder: folder_moves.then(|| (old_folder, new_folder)) };
    let summary = read_summary(dir)?;
    let after = summary.as_deref().map(|summary| {
        let named = retitled_summary(summary, &book::list_target(page), &book::list_target(&new_page), title);
        moves.retargeted(&named)
    });
    carry(dir, &moves, Some((&old_title, title)))?;
    if let Some(after) = after.filter(|after| summary.as_ref() != Some(after)) {
        write_summary(dir, &after)?;
    }
    Ok(moves)
}

pub(super) fn folder_for_subpages(dir: &Path, before: &Book, parent: &str) -> Option<Moves> {
    let first = before.children(parent).iter().all(|child| child.page.is_none());
    let lead = format!("{}/README.md", book::subpage_folder(parent));
    if !first || !book::is_inner(parent) || lead == parent || book::page_path(dir, &lead).exists() {
        return None;
    }
    Some(Moves { page: (parent.to_owned(), lead), folder: None })
}

pub(super) fn parent_in<'a>(book: &'a Book, page: &str) -> Option<&'a Chapter> {
    let trail = book.trail(page);
    trail.len().checked_sub(2).map(|at| trail[at])
}

pub(super) fn moves_between(dir: &Path, before: &Book, after: &Book, page: &str) -> Result<Option<Moves>, BookError> {
    let named = |chapter: Option<&Chapter>| chapter.map(|chapter| (chapter.title.clone(), chapter.page.clone()));
    let parent = parent_in(after, page);
    if !book::is_inner(page) || named(parent) == named(parent_in(before, page)) {
        return Ok(None);
    }
    let folder = match parent.map(|parent| parent.page.as_deref()) {
        None => DOC_DIR,
        Some(Some(parent)) if book::is_inner(parent) => book::subpage_folder(parent),
        Some(_) => return Ok(None),
    };
    let own = book::subpage_folder(page);
    let new_own = format!("{folder}/{}", own.rsplit('/').next().unwrap_or(own));
    let new_page = format!("{new_own}{}", &page[own.len()..]);
    if new_page == page {
        return Ok(None);
    }
    let into_itself = new_own.starts_with(&format!("{own}/"));
    let leads_its_folder = page.starts_with(&format!("{own}/"));
    if into_itself && leads_its_folder {
        return Ok(None);
    }
    let folder_moves = !into_itself && book::page_path(dir, own).is_dir();
    for taken in std::iter::once(&new_page).chain(folder_moves.then_some(&new_own)) {
        if book::page_path(dir, taken).exists() {
            return Err(BookError::Exists(book::page_path(dir, taken)));
        }
    }
    Ok(Some(Moves { page: (page.to_owned(), new_page), folder: folder_moves.then(|| (own.to_owned(), new_own)) }))
}

fn read_summary(dir: &Path) -> Result<Option<String>, BookError> {
    let path = book::summary_path(dir);
    match fs::read_to_string(&path) {
        Ok(summary) => Ok(Some(summary)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(BookError::Io { path, error }),
    }
}

pub(super) fn write_summary(dir: &Path, text: &str) -> Result<(), BookError> {
    let path = book::summary_path(dir);
    crate::atomic_file::write(&path, text.as_bytes()).map_err(|error| BookError::Io { path, error })
}

fn shift_file(dir: &Path, from: &str, to: &str) -> Result<(), BookError> {
    let (from, to) = (book::page_path(dir, from), book::page_path(dir, to));
    if from == to || !from.exists() {
        return Ok(());
    }
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder).map_err(|error| BookError::Io { path: folder.to_path_buf(), error })?;
    }
    fs::rename(&from, &to).map_err(|error| BookError::Io { path: from.clone(), error })?;
    clear_folder_of(dir, &from)
}

pub(super) fn remove_file(dir: &Path, page: &str) -> Result<(), BookError> {
    let path = book::page_path(dir, page);
    fs::remove_file(&path).map_err(|error| BookError::Io { path: path.clone(), error })?;
    clear_folder_of(dir, &path)
}

fn clear_folder_of(dir: &Path, file: &Path) -> Result<(), BookError> {
    let left = file.parent().filter(|folder| *folder != dir.join(DOC_DIR) && *folder != dir);
    if let Some(folder) = left
        && fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_none())
    {
        fs::remove_dir(folder).map_err(|error| BookError::Io { path: folder.to_path_buf(), error })?;
    }
    Ok(())
}

pub(super) fn shift(dir: &Path, moves: &Moves) -> Result<(), BookError> {
    if let Some((from, to)) = &moves.folder {
        shift_file(dir, from, to)?;
    }
    shift_file(dir, &moves.page.0, &moves.page.1)
}

pub(super) fn carry(dir: &Path, moves: &Moves, retitle: Option<(&str, &str)>) -> Result<(), BookError> {
    let mut writes = Vec::new();
    for other in all_pages(dir)? {
        let Some(text) = book::read_page(dir, &other)? else { continue };
        let moved = moves.of(&other);
        let mut changed = relinked(&text, &other, &moved, moves);
        if let Some((old, new)) = retitle.filter(|_| other == moves.page.0) {
            changed = retitled_page(&changed, old, new);
        }
        if changed != text {
            writes.push((moved, changed));
        }
    }
    shift(dir, moves)?;
    for (target, text) in writes {
        let path = book::page_path(dir, &target);
        crate::atomic_file::write(&path, text.as_bytes()).map_err(|error| BookError::Io { path, error })?;
    }
    Ok(())
}
