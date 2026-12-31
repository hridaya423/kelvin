use std::fs;
use std::path::Path;

use pulldown_cmark::{Event, Options, Parser, Tag};

use super::book::{self, BookError, DOC_DIR, FRONT, HOME, Link, line_break};

pub(super) const SETTINGS: &str = "book.toml";

pub(super) fn insert_home(summary: &str, title: &str) -> String {
    let brk = line_break(summary);
    let mut lines: Vec<&str> = summary.lines().collect();
    let first = lines.iter().position(|line| !line.trim().is_empty()).unwrap_or(lines.len());
    let entry = format!("[{title}]({})", book::list_target(HOME));
    let titled = lines.get(first).is_some_and(|line| line.starts_with("# "));
    let at = if titled { first + 1 } else { first };
    if lines.get(at).is_some_and(|line| !line.trim().is_empty()) {
        lines.insert(at, "");
    }
    lines.insert(at, &entry);
    if titled {
        lines.insert(at, "");
    }
    let mut text = lines.join(brk);
    text.push_str(brk);
    text
}

fn settings(title: &str) -> String {
    let quoted: String = title.chars().map(|c| if c == '"' || c == '\\' { format!("\\{c}") } else if c.is_control() { format!("\\u{:04X}", c as u32) } else { c.to_string() }).collect();
    format!("[book]\ntitle = \"{quoted}\"\nsrc = \"{DOC_DIR}\"\n\n[build]\nuse-default-preprocessors = false\n\n[preprocessor.links]\n")
}

fn front_link(words: &str) -> String {
    format!("[{words}]({HOME})")
}

fn write_missing(dir: &Path, file: &str, text: &str) -> Result<(), BookError> {
    match book::write_new(&book::page_path(dir, file), text) {
        Err(BookError::Exists(_)) => Ok(()),
        done => done,
    }
}

pub fn create_book(dir: &Path, project: &str, home: &str, documentation: &str) -> Result<String, BookError> {
    write_missing(dir, SETTINGS, &settings(project))?;
    write_missing(dir, FRONT, &format!("# {project}\n\n{}\n", front_link(documentation)))?;
    if !book::read(dir)?.lists(HOME) {
        book::add_to_summary(dir, HOME, home)?;
    }
    write_missing(dir, HOME, &format!("# {project}\n"))?;
    Ok(HOME.to_owned())
}

pub fn front_leads_here(dir: &Path) -> Result<bool, BookError> {
    let text = book::read_page(dir, FRONT)?.unwrap_or_default();
    let inside = format!("{DOC_DIR}/");
    Ok(Parser::new_ext(&text, Options::ENABLE_TABLES).any(|event| match event {
        Event::Start(Tag::Link { dest_url, .. }) => match book::resolve(FRONT, &dest_url) {
            Link::Page { page, .. } => page.starts_with(&inside),
            Link::File(file) => file == DOC_DIR,
            _ => false,
        },
        _ => false,
    }))
}

pub fn link_front(dir: &Path, documentation: &str) -> Result<(), BookError> {
    let path = dir.join(FRONT);
    let text = fs::read_to_string(&path).map_err(|error| BookError::Io { path, error })?;
    let brk = line_break(&text);
    let gap = if text.ends_with('\n') { brk.to_owned() } else { brk.repeat(2) };
    book::save_page(dir, FRONT, &format!("{text}{gap}{}{brk}", front_link(documentation)), Some(&text))
}
