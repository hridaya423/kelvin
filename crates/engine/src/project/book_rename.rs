use std::fs;
use std::path::Path;

use pulldown_cmark::{Event, Options, Parser, Tag};

use super::book::{self, BookError, DOC_DIR, FRONT, HOME, Link, SUMMARY};

struct Moves {
    page: (String, String),
    folder: Option<(String, String)>,
}

impl Moves {
    fn of(&self, path: &str) -> String {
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
    let mut edits = Vec::new();
    for (event, range) in Parser::new_ext(text, Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS).into_offset_iter() {
        let target = match event {
            Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) => dest_url,
            _ => continue,
        };
        let path = match book::resolve(old_page, &target) {
            Link::Page { page, .. } | Link::File(page) => page,
            _ => continue,
        };
        let moved = moves.of(&path);
        if moved == path && old_page == new_page {
            continue;
        }
        let written = target.split('#').next().unwrap_or_default();
        let wanted = relative(new_page, &moved).replace(' ', "%20");
        if wanted == written {
            continue;
        }
        let Some(span) = target_span(text, range, written) else { continue };
        edits.push((span, wanted));
    }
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

pub fn rename_page(dir: &Path, page: &str, title: &str) -> Result<String, BookError> {
    let doc = format!("{DOC_DIR}/");
    let found = book::read(dir)?;
    let old_title = found.chapters().find(|chapter| chapter.page.as_deref() == Some(page)).map(|chapter| chapter.title.clone()).unwrap_or_else(|| book::read_page(dir, page).ok().flatten().map(|text| book::title_of(&text, page)).unwrap_or_default());
    let folder = folder_of(page);
    let new_page = format!("{folder}/{}.md", book::file_name_of(title));
    if new_page != page && book::page_path(dir, &new_page).exists() {
        return Err(BookError::Exists(book::page_path(dir, &new_page)));
    }
    let old_folder = page.strip_suffix(".md").unwrap_or(page).to_owned();
    let new_folder = new_page.strip_suffix(".md").unwrap_or(&new_page).to_owned();
    let folder_moves = book::page_path(dir, &old_folder).is_dir() && old_folder != new_folder;
    if folder_moves && book::page_path(dir, &new_folder).exists() {
        return Err(BookError::Exists(book::page_path(dir, &new_folder)));
    }
    let moves = Moves { page: (page.to_owned(), new_page.clone()), folder: folder_moves.then(|| (old_folder.clone(), new_folder.clone())) };
    let mut writes = Vec::new();
    for other in all_pages(dir)? {
        let Some(text) = book::read_page(dir, &other)? else { continue };
        let moved = moves.of(&other);
        let mut changed = relinked(&text, &other, &moved, &moves);
        if other == page {
            changed = retitled_page(&changed, &old_title, title);
        }
        if changed != text {
            writes.push((moved, changed));
        }
    }
    let summary_file = book::summary_path(dir);
    let summary = match fs::read_to_string(&summary_file) {
        Ok(summary) => Some(summary),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(BookError::Io { path: summary_file, error }),
    };
    let summary = summary.map(|summary| {
        let mut out = retitled_summary(&summary, &relative(&format!("{doc}{SUMMARY}"), page).replace(' ', "%20"), &relative(&format!("{doc}{SUMMARY}"), &new_page).replace(' ', "%20"), title);
        if let Some((old, new)) = &moves.folder {
            let (old_target, new_target) = (relative(&format!("{doc}{SUMMARY}"), old), relative(&format!("{doc}{SUMMARY}"), new));
            out = out.replace(&format!("]({old_target}/"), &format!("]({new_target}/"));
        }
        (summary, out)
    });
    let io = |path: &Path| {
        let path = path.to_path_buf();
        move |error| BookError::Io { path, error }
    };
    if new_page != page {
        fs::rename(book::page_path(dir, page), book::page_path(dir, &new_page)).map_err(io(&book::page_path(dir, page)))?;
    }
    if folder_moves {
        fs::rename(book::page_path(dir, &old_folder), book::page_path(dir, &new_folder)).map_err(io(&book::page_path(dir, &old_folder)))?;
    }
    for (target, text) in writes {
        let path = book::page_path(dir, &target);
        crate::atomic_file::write(&path, text.as_bytes()).map_err(io(&path))?;
    }
    if let Some((before, after)) = summary
        && before != after
    {
        crate::atomic_file::write(&summary_file, after.as_bytes()).map_err(io(&summary_file))?;
    }
    Ok(new_page)
}
