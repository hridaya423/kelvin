use std::fs;
use std::path::Path;

use super::book::{self, BookError, Chapter, NESTED, indent_of, is_list_line, line_break};
use super::book_rename::{self, Moves};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shift {
    Up,
    Down,
    In,
    Out,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Before,
    After,
    FirstUnder,
    LastUnder,
}

fn needle_of(chapter: &Chapter) -> String {
    match chapter.page.as_deref() {
        Some(page) => format!("]({})", book::list_target(page)),
        None => format!("[{}]()", chapter.title),
    }
}

fn is_deeper(line: &str, indent: usize) -> bool {
    is_list_line(line) && indent_of(line) > indent
}

fn block_end(lines: &[String], at: usize, indent: usize) -> usize {
    let mut end = at + 1;
    while let Some(line) = lines.get(end) {
        if line.trim().is_empty() {
            let next = lines[end + 1..].iter().find(|line| !line.trim().is_empty());
            if next.is_some_and(|next| is_deeper(next, indent)) {
                end += 1;
                continue;
            }
        } else if is_deeper(line, indent) {
            end += 1;
            continue;
        }
        break;
    }
    end
}

fn line_of(lines: &[String], needle: &str) -> Option<usize> {
    lines.iter().position(|line| is_list_line(line) && line.contains(needle))
}

fn sibling_before(lines: &[String], at: usize) -> Option<usize> {
    let indent = indent_of(&lines[at]);
    let found = (0..at).rev().find(|i| !lines[*i].trim().is_empty() && !is_deeper(&lines[*i], indent))?;
    (is_list_line(&lines[found]) && indent_of(&lines[found]) == indent).then_some(found)
}

fn sibling_after(lines: &[String], at: usize) -> Option<usize> {
    let indent = indent_of(&lines[at]);
    let found = (at + 1..lines.len()).find(|i| !lines[*i].trim().is_empty() && !is_deeper(&lines[*i], indent))?;
    (is_list_line(&lines[found]) && indent_of(&lines[found]) == indent).then_some(found)
}

fn parent_of(lines: &[String], at: usize) -> Option<usize> {
    let indent = indent_of(&lines[at]);
    let found = (0..at).rev().find(|i| !lines[*i].trim().is_empty() && !(is_list_line(&lines[*i]) && indent_of(&lines[*i]) >= indent))?;
    is_list_line(&lines[found]).then_some(found)
}

fn put(summary: &str, mut lines: Vec<String>, at: usize, target: usize, place: Place) -> Option<String> {
    let old = indent_of(&lines[at]);
    let end = block_end(&lines, at, old);
    if (at..end).contains(&target) {
        return None;
    }
    let beside = lines[target][..indent_of(&lines[target])].to_owned();
    let target_end = block_end(&lines, target, beside.len());
    let (to, indent) = match place {
        Place::Before => (target, beside),
        Place::After => (target_end, beside),
        Place::FirstUnder | Place::LastUnder => {
            let child = lines[target + 1..target_end].iter().find(|line| !line.trim().is_empty());
            let indent = child.map_or_else(|| format!("{beside}{NESTED}"), |child| child[..indent_of(child)].to_owned());
            (if place == Place::FirstUnder { target + 1 } else { target_end }, indent)
        }
    };
    let to = if to >= end { to - (end - at) } else { to.min(at) };
    let block: Vec<String> = lines.drain(at..end).map(|line| if line.trim().is_empty() { line } else { format!("{indent}{}", &line[old..]) }).collect();
    lines.splice(to..to, block);
    let brk = line_break(summary);
    let mut out = lines.join(brk);
    if summary.ends_with('\n') {
        out.push_str(brk);
    }
    Some(out)
}

pub fn placed(summary: &str, needle: &str, target: &str, place: Place) -> Option<String> {
    let lines: Vec<String> = summary.lines().map(str::to_owned).collect();
    let (at, target) = (line_of(&lines, needle)?, line_of(&lines, target)?);
    put(summary, lines, at, target, place)
}

pub fn moved(summary: &str, needle: &str, shift: Shift) -> Option<String> {
    let lines: Vec<String> = summary.lines().map(str::to_owned).collect();
    let at = line_of(&lines, needle)?;
    let (target, place) = match shift {
        Shift::Up => (sibling_before(&lines, at)?, Place::Before),
        Shift::Down => (sibling_after(&lines, at)?, Place::After),
        Shift::In => (sibling_before(&lines, at)?, Place::LastUnder),
        Shift::Out => (parent_of(&lines, at)?, Place::After),
    };
    put(summary, lines, at, target, place)
}

pub fn without(summary: &str, needle: &str) -> Option<String> {
    let mut lines: Vec<&str> = summary.lines().collect();
    let at = lines.iter().position(|line| line.contains(needle))?;
    lines.remove(at);
    let blank = |at: usize| lines.get(at).is_none_or(|line| line.trim().is_empty());
    if at > 0 && blank(at - 1) && blank(at) && at < lines.len() {
        lines.remove(at);
    }
    let brk = line_break(summary);
    let mut out = lines.join(brk);
    if summary.ends_with('\n') {
        out.push_str(brk);
    }
    Some(out)
}

pub(super) fn drop_line(dir: &Path, page: &str) -> Result<(), BookError> {
    let left = without(&summary_text(dir)?, &format!("]({})", book::list_target(page))).ok_or_else(|| BookError::NotListed(page.to_owned()))?;
    book_rename::write_summary(dir, &left)
}

fn summary_text(dir: &Path) -> Result<String, BookError> {
    let path = book::summary_path(dir);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(BookError::NotListed(String::new())),
        Err(error) => Err(BookError::Io { path, error }),
    }
}

pub fn can_move(dir: &Path, chapter: &Chapter, shift: Shift) -> bool {
    summary_text(dir).is_ok_and(|summary| moved(&summary, &needle_of(chapter), shift).is_some())
}

fn commit(dir: &Path, before: &str, after: &str, chapter: &Chapter) -> Result<Vec<Moves>, BookError> {
    if after == before {
        return Ok(Vec::new());
    }
    let (old, new) = (book::parse_summary(before), book::parse_summary(after));
    let page = chapter.page.as_deref().unwrap_or_default();
    let moved = book_rename::moves_between(dir, &old, &new, page)?;
    let parent = moved.as_ref().and_then(|_| book_rename::parent_in(&new, page)).and_then(|parent| parent.page.as_deref());
    let opened = parent.and_then(|parent| book_rename::folder_for_subpages(dir, &old, parent));
    let mut summary = after.to_owned();
    let every: Vec<Moves> = opened.into_iter().chain(moved).collect();
    for moves in &every {
        book_rename::carry(dir, moves, None)?;
        summary = moves.retargeted(&summary);
    }
    book_rename::write_summary(dir, &summary)?;
    Ok(every)
}

pub fn move_chapter(dir: &Path, chapter: &Chapter, shift: Shift) -> Result<Vec<Moves>, BookError> {
    let summary = summary_text(dir)?;
    match moved(&summary, &needle_of(chapter), shift) {
        Some(after) => commit(dir, &summary, &after, chapter),
        None => Ok(Vec::new()),
    }
}

pub fn place_chapter(dir: &Path, chapter: &Chapter, target: &Chapter, place: Place) -> Result<Vec<Moves>, BookError> {
    let summary = summary_text(dir)?;
    let listed = match chapter.page.as_deref().filter(|page| !book::parse_summary(&summary).lists(page)) {
        Some(page) => book::insert_in_summary(&summary, &chapter.title, page, None),
        None => summary.clone(),
    };
    let after = placed(&listed, &needle_of(chapter), &needle_of(target), place).ok_or_else(|| BookError::NotListed(chapter.title.clone()))?;
    commit(dir, &summary, &after, chapter)
}
