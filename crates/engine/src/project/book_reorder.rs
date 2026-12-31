use std::fs;
use std::path::Path;

use super::book::{self, BookError, Chapter, indent_of, is_list_line, line_break};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shift {
    Up,
    Down,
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

pub fn moved(summary: &str, needle: &str, shift: Shift) -> Option<String> {
    let brk = line_break(summary);
    let mut lines: Vec<String> = summary.lines().map(str::to_owned).collect();
    let at = lines.iter().position(|line| is_list_line(line) && line.contains(needle))?;
    let indent = indent_of(&lines[at]);
    let end = block_end(&lines, at, indent);
    let insert_at = match shift {
        Shift::Up => {
            let mut i = at;
            let anchor = loop {
                if i == 0 {
                    break None;
                }
                i -= 1;
                let line = &lines[i];
                if line.trim().is_empty() || is_deeper(line, indent) {
                    continue;
                }
                break (is_list_line(line) && indent_of(line) == indent).then_some(i);
            };
            anchor?
        }
        Shift::Down => {
            let mut i = end;
            let anchor = loop {
                let Some(line) = lines.get(i) else { break None };
                if line.trim().is_empty() || is_deeper(line, indent) {
                    i += 1;
                    continue;
                }
                let same = is_list_line(line) && indent_of(line) == indent;
                break same.then(|| block_end(&lines, i, indent_of(line)));
            };
            anchor? - (end - at)
        }
    };
    let block: Vec<String> = lines.drain(at..end).collect();
    for (offset, line) in block.into_iter().enumerate() {
        lines.insert(insert_at + offset, line);
    }
    let mut out = lines.join(brk);
    if summary.ends_with('\n') {
        out.push_str(brk);
    }
    Some(out)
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

pub fn move_chapter(dir: &Path, chapter: &Chapter, shift: Shift) -> Result<bool, BookError> {
    let summary = summary_text(dir)?;
    let Some(after) = moved(&summary, &needle_of(chapter), shift) else { return Ok(false) };
    let path = book::summary_path(dir);
    crate::atomic_file::write(&path, after.as_bytes()).map_err(|error| BookError::Io { path, error })?;
    Ok(true)
}
