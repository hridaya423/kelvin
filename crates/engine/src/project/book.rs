use std::fmt;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use super::book_rename::{self, Moves};
use super::book_start::insert_home;

pub const HOME: &str = "Doc/README.md";
pub const FRONT: &str = "README.md";
pub const DOC_DIR: &str = "Doc";
pub const SUMMARY: &str = "SUMMARY.md";
pub(super) const NESTED: &str = "    ";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Part(String),
    Separator,
    Chapter(Chapter),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chapter {
    pub title: String,
    pub page: Option<String>,
    pub depth: usize,
    pub number: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    pub title: Option<String>,
    pub summary: bool,
    pub home: bool,
    pub entries: Vec<Entry>,
    pub unlisted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heading {
    pub level: usize,
    pub title: String,
    pub line: usize,
    pub anchor: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    Anchor(String),
    Page { page: String, anchor: Option<String> },
    Design { file: String, item: Option<String> },
    File(String),
    External(String),
}

#[derive(Debug)]
pub enum BookError {
    Io { path: PathBuf, error: io::Error },
    Exists(PathBuf),
    NotListed(String),
    Changed(PathBuf),
    Refused(String),
}

impl fmt::Display for BookError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BookError::Io { path, error } => write!(f, "{}: {error}", path.display()),
            BookError::Exists(path) => write!(f, "{} already exists", path.display()),
            BookError::NotListed(title) => write!(f, "\"{title}\" is not in {DOC_DIR}/{SUMMARY}"),
            BookError::Changed(path) => write!(f, "{} changed on disk since it was opened", path.display()),
            BookError::Refused(words) => f.write_str(words),
        }
    }
}

impl std::error::Error for BookError {}

fn io_error(path: &Path) -> impl FnOnce(io::Error) -> BookError + '_ {
    move |error| BookError::Io { path: path.to_path_buf(), error }
}

pub fn summary_path(dir: &Path) -> PathBuf {
    dir.join(DOC_DIR).join(SUMMARY)
}

pub fn page_path(dir: &Path, page: &str) -> PathBuf {
    page.split('/').fold(dir.to_path_buf(), |path, part| path.join(part))
}

pub fn read(dir: &Path) -> Result<Book, BookError> {
    let summary = summary_path(dir);
    let mut book = match fs::read_to_string(&summary) {
        Ok(text) => Book { summary: true, ..parse_summary(&text) },
        Err(error) if error.kind() == io::ErrorKind::NotFound => Book::default(),
        Err(error) => return Err(BookError::Io { path: summary, error }),
    };
    let mut found = Vec::new();
    collect_pages(dir, &dir.join(DOC_DIR), &mut found)?;
    found.sort();
    book.home = found.iter().any(|page| page == HOME);
    book.unlisted = found.into_iter().filter(|page| page != HOME && !book.lists(page)).collect();
    Ok(book)
}

impl Book {
    pub fn chapters(&self) -> impl Iterator<Item = &Chapter> {
        self.entries.iter().filter_map(|entry| match entry {
            Entry::Chapter(chapter) => Some(chapter),
            _ => None,
        })
    }

    pub fn lists(&self, page: &str) -> bool {
        self.chapters().any(|chapter| chapter.page.as_deref() == Some(page))
    }

    pub fn is_empty(&self) -> bool {
        !self.summary && !self.home && self.unlisted.is_empty()
    }

    pub fn reading_order(&self) -> Vec<String> {
        let listed = self.chapters().filter_map(|chapter| chapter.page.clone());
        (!self.lists(HOME)).then(|| HOME.to_owned()).into_iter().chain(listed).chain(self.unlisted.iter().cloned()).collect()
    }

    pub fn trail(&self, page: &str) -> Vec<&Chapter> {
        self.trail_to(|chapter| chapter.page.as_deref() == Some(page))
    }

    pub(super) fn trail_to(&self, wanted: impl Fn(&Chapter) -> bool) -> Vec<&Chapter> {
        let chapters: Vec<&Chapter> = self.chapters().collect();
        let Some(at) = chapters.iter().position(|chapter| wanted(chapter)) else { return Vec::new() };
        let mut trail = vec![chapters[at]];
        for chapter in chapters[..at].iter().rev() {
            if chapter.depth < trail[0].depth {
                trail.insert(0, chapter);
            }
        }
        trail
    }

    pub fn children(&self, page: &str) -> Vec<&Chapter> {
        let chapters: Vec<&Chapter> = self.chapters().collect();
        let Some(at) = chapters.iter().position(|chapter| chapter.page.as_deref() == Some(page)) else { return Vec::new() };
        let depth = chapters[at].depth;
        chapters[at + 1..].iter().take_while(|chapter| chapter.depth > depth).filter(|chapter| chapter.depth == depth + 1).copied().collect()
    }
}

pub fn is_inner(page: &str) -> bool {
    page.strip_prefix(DOC_DIR).and_then(|rest| rest.strip_prefix('/')).is_some_and(|rest| rest != SUMMARY && page != HOME)
}

pub fn page_named(path: &str) -> Option<String> {
    let page = normalize(&path.replace('\\', "/"))?;
    if page.eq_ignore_ascii_case(FRONT) {
        return Some(FRONT.to_owned());
    }
    let (folder, rest) = page.split_once('/')?;
    (folder.eq_ignore_ascii_case(DOC_DIR) && rest.to_ascii_lowercase().ends_with(".md")).then(|| format!("{DOC_DIR}/{rest}"))
}

pub(super) fn subpage_folder(page: &str) -> &str {
    page.strip_suffix("/README.md").or_else(|| page.strip_suffix(".md")).unwrap_or(page)
}

fn collect_pages(dir: &Path, folder: &Path, found: &mut Vec<String>) -> Result<(), BookError> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(BookError::Io { path: folder.to_path_buf(), error }),
    };
    for entry in entries {
        let entry = entry.map_err(io_error(folder))?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let kind = entry.file_type().map_err(io_error(&path))?;
        if kind.is_dir() {
            collect_pages(dir, &path, found)?;
        } else if name.ends_with(".md") && !(name == SUMMARY && path.parent() == Some(&dir.join(DOC_DIR))) {
            if let Ok(relative) = path.strip_prefix(dir) {
                found.push(relative.components().map(|part| part.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"));
            }
        }
    }
    Ok(())
}

pub(super) fn next_number(numbers: &mut Vec<u32>, depth: usize) -> String {
    numbers.truncate(depth);
    numbers.resize(depth, 0);
    numbers[depth - 1] += 1;
    numbers.iter().map(|n| format!("{n}.")).collect()
}

pub fn parse_summary(text: &str) -> Book {
    let mut book = Book::default();
    let mut depth = 0usize;
    let mut linked = Vec::new();
    let mut numbers: Vec<u32> = Vec::new();
    let mut link: Option<(String, String)> = None;
    let mut heading: Option<String> = None;
    for event in Parser::new_ext(text, Options::empty()) {
        match event {
            Event::Start(Tag::Heading { .. }) => heading = Some(String::new()),
            Event::End(TagEnd::Heading(_)) => {
                let title = heading.take().unwrap_or_default().trim().to_owned();
                if book.title.is_none() && book.entries.is_empty() {
                    book.title = Some(title);
                } else {
                    book.entries.push(Entry::Part(title));
                }
            }
            Event::Rule => book.entries.push(Entry::Separator),
            Event::Start(Tag::List(_)) => depth += 1,
            Event::End(TagEnd::List(_)) => depth = depth.saturating_sub(1),
            Event::Start(Tag::Item) => linked.push(false),
            Event::End(TagEnd::Item) => {
                linked.pop();
            }
            Event::Start(Tag::Link { dest_url, .. }) if link.is_none() && !linked.last().copied().unwrap_or(false) => link = Some((dest_url.to_string(), String::new())),
            Event::Text(words) | Event::Code(words) => {
                if let Some((_, title)) = link.as_mut() {
                    title.push_str(&words);
                } else if let Some(title) = heading.as_mut() {
                    title.push_str(&words);
                }
            }
            Event::End(TagEnd::Link) => {
                let Some((target, title)) = link.take() else { continue };
                if let Some(last) = linked.last_mut() {
                    *last = true;
                }
                let number = (depth > 0).then(|| next_number(&mut numbers, depth));
                let target = target.trim();
                let page = (!target.is_empty()).then(|| normalize(&format!("{DOC_DIR}/{target}")).unwrap_or_else(|| target.to_owned()));
                book.entries.push(Entry::Chapter(Chapter { title: title.trim().to_owned(), page, depth: depth.saturating_sub(1), number }));
            }
            _ => {}
        }
    }
    book
}

pub fn headings(text: &str) -> Vec<Heading> {
    let mut found: Vec<Heading> = Vec::new();
    let mut bases: Vec<String> = Vec::new();
    let mut nested = 0usize;
    let mut open: Option<(usize, usize, String)> = None;
    for (event, range) in Parser::new_ext(text, Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH).into_offset_iter() {
        match event {
            Event::Start(Tag::BlockQuote(_) | Tag::List(_)) => nested += 1,
            Event::End(TagEnd::BlockQuote(_) | TagEnd::List(_)) => nested = nested.saturating_sub(1),
            Event::Start(Tag::Heading { level, .. }) if nested == 0 => {
                let line = text[..range.start].rfind('\n').map_or(0, |at| at + 1);
                open = Some((level as usize, line, String::new()));
            }
            Event::Text(words) | Event::Code(words) => {
                if let Some((_, _, title)) = open.as_mut() {
                    title.push_str(&words);
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some((level, line, title)) = open.take() {
                    let title = title.trim().to_owned();
                    let base = anchor_of(&title);
                    let repeats = bases.iter().filter(|seen| **seen == base).count();
                    bases.push(base.clone());
                    let anchor = if repeats == 0 { base } else { format!("{base}-{repeats}") };
                    found.push(Heading { level, title, line, anchor });
                }
            }
            _ => {}
        }
    }
    found
}

pub fn links(text: &str) -> Vec<String> {
    Parser::new_ext(text, Options::ENABLE_TABLES).filter_map(|event| if let Event::Start(Tag::Link { dest_url, .. }) = event { Some(dest_url.to_string()) } else { None }).collect()
}

pub fn images(text: &str) -> Vec<String> {
    Parser::new_ext(text, Options::ENABLE_TABLES).filter_map(|event| if let Event::Start(Tag::Image { dest_url, .. }) = event { Some(dest_url.to_string()) } else { None }).collect()
}

pub fn title_of(text: &str, page: &str) -> String {
    headings(text).into_iter().find(|heading| heading.level == 1).map(|heading| heading.title).filter(|title| !title.is_empty()).unwrap_or_else(|| {
        let own = subpage_folder(page);
        own.rsplit('/').next().unwrap_or(own).to_owned()
    })
}

pub fn anchor_of(title: &str) -> String {
    title.trim().to_lowercase().chars().filter_map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { Some(c) } else if c == ' ' { Some('-') } else { None }).collect()
}

fn normalize(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in Path::new(path).components() {
        match part {
            Component::Normal(name) => parts.push(name.to_str()?),
            Component::ParentDir => {
                parts.pop()?;
            }
            Component::CurDir => {}
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(parts.join("/"))
}

fn decoded(target: &str) -> String {
    let bytes = target.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = |i: usize| bytes.get(i).and_then(|b| (*b as char).to_digit(16));
        if bytes[at] == b'%'
            && let (Some(high), Some(low)) = (hex(at + 1), hex(at + 2))
        {
            out.push((high * 16 + low) as u8);
            at += 3;
            continue;
        }
        out.push(bytes[at]);
        at += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| target.to_owned())
}

pub fn resolve(from: &str, target: &str) -> Link {
    let target = target.trim();
    if let Some(anchor) = target.strip_prefix('#') {
        return Link::Anchor(decoded(anchor));
    }
    let scheme = target.split_once(':').is_some_and(|(scheme, _)| !scheme.is_empty() && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) && scheme.len() > 1);
    if scheme || target.starts_with("//") {
        return Link::External(target.to_owned());
    }
    let (path, anchor) = match target.split_once('#') {
        Some((path, anchor)) => (path, Some(decoded(anchor)).filter(|anchor| !anchor.is_empty())),
        None => (target, None),
    };
    let base = from.rsplit_once('/').map_or("", |(folder, _)| folder);
    let joined = if base.is_empty() { decoded(path) } else { format!("{base}/{}", decoded(path)) };
    let Some(page) = normalize(&joined) else { return Link::External(target.to_owned()) };
    if page.ends_with(".md") {
        Link::Page { page, anchor }
    } else if page.ends_with(".kicad_pcb") || page.ends_with(".kicad_sch") {
        Link::Design { file: page, item: anchor }
    } else {
        Link::File(page)
    }
}

fn plain_letter(c: char) -> Option<&'static str> {
    const FOLDS: [(&str, &str); 17] = [
        ("àáâãäåā", "a"), ("æ", "ae"), ("çćč", "c"), ("ď", "d"), ("èéêëēěę", "e"), ("ìíîïī", "i"), ("łľ", "l"), ("ñńň", "n"), ("òóôõöøō", "o"),
        ("œ", "oe"), ("řŕ", "r"), ("śš", "s"), ("ß", "ss"), ("ť", "t"), ("ùúûüūů", "u"), ("ýÿ", "y"), ("žźż", "z"),
    ];
    FOLDS.iter().find(|(from, _)| from.contains(c)).map(|(_, to)| *to)
}

pub fn file_name_of(title: &str) -> String {
    let slug: String = title.trim().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c.to_string() } else { plain_letter(c).unwrap_or("-").to_owned() }).collect();
    let slug = slug.split('-').filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-");
    if slug.is_empty() { "page".to_owned() } else { slug }
}

pub(super) fn line_break(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

pub(super) fn write_new(path: &Path, text: &str) -> Result<(), BookError> {
    if path.exists() {
        return Err(BookError::Exists(path.to_path_buf()));
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(io_error(folder))?;
    }
    crate::atomic_file::write(path, text.as_bytes()).map_err(io_error(path))
}

fn free_page(dir: &Path, folder: &str, title: &str) -> String {
    let stem = file_name_of(title);
    (1..).map(|n| if n == 1 { format!("{folder}/{stem}.md") } else { format!("{folder}/{stem}-{n}.md") }).find(|page| !page_path(dir, page).exists()).unwrap_or_default()
}

pub(super) fn list_target(page: &str) -> String {
    page.strip_prefix(&format!("{DOC_DIR}/")).unwrap_or(page).replace(' ', "%20")
}

pub(super) fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

pub(super) fn is_list_line(line: &str) -> bool {
    let rest = line.trim_start();
    rest.starts_with("- ") || rest.starts_with("* ") || rest.starts_with("+ ")
}

pub fn insert_in_summary(summary: &str, title: &str, page: &str, parent: Option<&str>) -> String {
    let brk = line_break(summary);
    let mut lines: Vec<&str> = summary.lines().collect();
    let parent_line = parent.and_then(|parent| {
        let target = format!("]({})", list_target(parent));
        lines.iter().position(|line| is_list_line(line) && line.contains(&target))
    });
    let (at, indent) = match parent_line {
        Some(at) => {
            let base = indent_of(lines[at]);
            let end = lines[at + 1..].iter().position(|line| !line.trim().is_empty() && indent_of(line) <= base).map_or(lines.len(), |offset| at + 1 + offset);
            let end = (at + 1..end).rev().find(|i| !lines[*i].trim().is_empty()).map_or(at + 1, |i| i + 1);
            (end, format!("{}{NESTED}", &lines[at][..base]))
        }
        None => match lines.iter().rposition(|line| is_list_line(line) && indent_of(line) == 0) {
            Some(last) => {
                let end = lines[last + 1..].iter().position(|line| !line.trim().is_empty() && indent_of(line) == 0).map_or(lines.len(), |offset| last + 1 + offset);
                let end = (last + 1..end).rev().find(|i| !lines[*i].trim().is_empty()).map_or(last + 1, |i| i + 1);
                (end, String::new())
            }
            None => {
                while lines.last().is_some_and(|line| line.trim().is_empty()) {
                    lines.pop();
                }
                lines.push("");
                (lines.len(), String::new())
            }
        },
    };
    let entry = format!("{indent}- [{title}]({})", list_target(page));
    lines.insert(at, &entry);
    let mut text = lines.join(brk);
    text.push_str(brk);
    text
}

pub fn fill_draft(summary: &str, title: &str, page: &str) -> Option<String> {
    let draft = format!("[{title}]()");
    let at = summary.find(&draft)?;
    Some(format!("{}[{title}]({}){}", &summary[..at], list_target(page), &summary[at + draft.len()..]))
}

fn summary_text(dir: &Path) -> Result<String, BookError> {
    let path = summary_path(dir);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok("# Summary\n".to_owned()),
        Err(error) => Err(BookError::Io { path, error }),
    }
}

fn write_summary(dir: &Path, text: &str) -> Result<(), BookError> {
    let path = summary_path(dir);
    let folder = dir.join(DOC_DIR);
    fs::create_dir_all(&folder).map_err(io_error(&folder))?;
    crate::atomic_file::write(&path, text.as_bytes()).map_err(io_error(&path))
}

fn create_under(dir: &Path, summary: &str, title: &str, parent: Option<&str>, list: impl Fn(&str, &str, Option<&str>) -> Option<String>) -> Result<(String, Option<Moves>), BookError> {
    let parent = parent.filter(|parent| is_inner(parent));
    let page = free_page(dir, parent.map_or(DOC_DIR, subpage_folder), title);
    let opened = match parent {
        Some(parent) => book_rename::folder_for_subpages(dir, &parse_summary(summary), parent),
        None => None,
    };
    let listed = opened.as_ref().map_or_else(|| summary.to_owned(), |moves| moves.retargeted(summary));
    let parent = parent.map(|parent| opened.as_ref().map_or_else(|| parent.to_owned(), |moves| moves.of(parent)));
    let after = list(&listed, &page, parent.as_deref()).ok_or_else(|| BookError::NotListed(title.to_owned()))?;
    if let Some(moves) = &opened {
        book_rename::carry(dir, moves, None)?;
    }
    write_new(&page_path(dir, &page), &format!("# {title}\n"))?;
    write_summary(dir, &after)?;
    Ok((page, opened))
}

pub fn create_page(dir: &Path, title: &str, parent: Option<&str>) -> Result<(String, Option<Moves>), BookError> {
    create_under(dir, &summary_text(dir)?, title, parent, |summary, page, parent| Some(insert_in_summary(summary, title, page, parent)))
}

pub fn create_draft(dir: &Path, title: &str) -> Result<(String, Option<Moves>), BookError> {
    let summary = summary_text(dir)?;
    let book = parse_summary(&summary);
    let trail = book.trail_to(|chapter| chapter.page.is_none() && chapter.title == title);
    let parent = trail.len().checked_sub(2).and_then(|at| trail[at].page.as_deref());
    create_under(dir, &summary, title, parent, |summary, page, _| fill_draft(summary, title, page))
}

pub fn create_listed(dir: &Path, page: &str, title: &str) -> Result<String, BookError> {
    write_new(&page_path(dir, page), &format!("# {title}\n"))?;
    Ok(page.to_owned())
}

pub fn add_to_summary(dir: &Path, page: &str, title: &str) -> Result<(), BookError> {
    let summary = summary_text(dir)?;
    let summary = if page == HOME { insert_home(&summary, title) } else { insert_in_summary(&summary, title, page, None) };
    write_summary(dir, &summary)
}

pub fn read_page(dir: &Path, page: &str) -> Result<Option<String>, BookError> {
    let path = page_path(dir, page);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(BookError::Io { path, error }),
    }
}

pub fn save_page(dir: &Path, page: &str, text: &str, opened: Option<&str>) -> Result<(), BookError> {
    let path = page_path(dir, page);
    if let Some(opened) = opened
        && read_page(dir, page)?.as_deref() != Some(opened)
    {
        return Err(BookError::Changed(path));
    }
    crate::atomic_file::write(&path, text.as_bytes()).map_err(io_error(&path))
}
