mod html;
mod pdf;
#[cfg(test)]
mod tests;

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use pulldown_cmark::{BlockQuoteKind, CodeBlockKind, Options};

use super::book::{self, Book, BookError, DOC_DIR};

const MARKDOWN: Options = Options::ENABLE_TABLES.union(Options::ENABLE_TASKLISTS).union(Options::ENABLE_STRIKETHROUGH).union(Options::ENABLE_GFM);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Html,
    Pdf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagram {
    pub png: Vec<u8>,
    pub width: u32,
}

pub type Draw<'a> = &'a dyn Fn(&str) -> Option<Diagram>;

pub(super) fn is_diagram(kind: &CodeBlockKind) -> bool {
    matches!(kind, CodeBlockKind::Fenced(words) if words.split([' ', '\t', ',']).next() == Some("mermaid"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Labels {
    pub home: String,
    pub unlisted: String,
    pub contents: String,
    pub documentation: String,
    pub alerts: [String; 5],
}

#[derive(Clone, Copy)]
pub struct Faces {
    pub text: &'static [u8],
    pub strong: &'static [u8],
    pub mono: &'static [u8],
}

pub struct Print<'a> {
    pub labels: &'a Labels,
    pub draw: Draw<'a>,
    pub faces: Faces,
    pub details: &'a [(String, String)],
}

impl Labels {
    pub(super) fn alert(&self, kind: BlockQuoteKind) -> &str {
        &self.alerts[match kind {
            BlockQuoteKind::Note => 0,
            BlockQuoteKind::Tip => 1,
            BlockQuoteKind::Important => 2,
            BlockQuoteKind::Warning => 3,
            BlockQuoteKind::Caution => 4,
        }]
    }
}

#[derive(Debug)]
pub enum PublishError {
    Book(BookError),
    Io { path: PathBuf, error: io::Error },
    NotAFolder(PathBuf),
    NotAFile(PathBuf),
    IntoTheBook(PathBuf),
    NotOurs(PathBuf),
    NoPages,
}

impl fmt::Display for PublishError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PublishError::Book(error) => write!(f, "{error}"),
            PublishError::Io { path, error } => write!(f, "{}: {error}", path.display()),
            PublishError::NotAFolder(path) => write!(f, "{} is a file, not a folder", path.display()),
            PublishError::NotAFile(path) => write!(f, "{} is a folder, not a file", path.display()),
            PublishError::IntoTheBook(path) => write!(f, "publishing into {} would mix the site with the pages", path.display()),
            PublishError::NotOurs(path) => write!(f, "{} holds other files: choose an empty folder, or one with a site that Kelvin made", path.display()),
            PublishError::NoPages => write!(f, "{DOC_DIR}/ has no pages yet"),
        }
    }
}

impl std::error::Error for PublishError {}

pub(super) type Result<T> = std::result::Result<T, PublishError>;

pub(super) fn io_error(path: &Path) -> impl FnOnce(io::Error) -> PublishError + '_ {
    move |error| PublishError::Io { path: path.to_path_buf(), error }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    pub pages: usize,
    pub files: usize,
}

pub fn pages_of(dir: &Path, book: &Book) -> Vec<String> {
    book.reading_order().into_iter().filter(|page| book::page_path(dir, page).exists()).collect()
}

pub fn site_folder(chosen: &Path, name: &str) -> Result<PathBuf> {
    Ok(if html::free_for_the_site(chosen)? { chosen.to_path_buf() } else { chosen.join(name) })
}

pub fn publish(dir: &Path, title: &str, print: &Print, format: Format, to: &Path) -> Result<Outcome> {
    let book = book::read(dir).map_err(PublishError::Book)?;
    let pages = pages_of(dir, &book);
    if pages.is_empty() {
        return Err(PublishError::NoPages);
    }
    if format == Format::Html && (to == dir || to.starts_with(dir.join(DOC_DIR))) {
        return Err(PublishError::IntoTheBook(to.to_path_buf()));
    }
    match format {
        Format::Html => html::publish(dir, title, &book, &pages, print.labels, print.draw, to),
        Format::Pdf => pdf::publish(dir, title, &book, &pages, print, to),
    }
}
