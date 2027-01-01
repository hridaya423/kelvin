use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use pulldown_cmark::{BlockQuoteKind, Event, Parser, Tag, TagEnd};

use super::book::{self, Book, Entry, Link};
use super::super::book_rename;
use super::{Draw, Labels, MARKDOWN, Outcome, Print, PublishError, Result, Volume, io_error, is_diagram};

const MADE_BY: &str = "<meta name=\"generator\" content=\"Kelvin\">";

pub(super) fn publish(dir: &Path, volume: &Volume, print: &Print, to: &Path) -> Result<Outcome> {
    let (labels, draw) = (print.labels, print.draw);
    let Volume { title, book, pages, .. } = volume;
    let site = Site { front: pages.iter().find(|page| *page == book::HOME).or(pages.first()).ok_or(PublishError::NoPages)?, pages };
    if to.exists() && !to.is_dir() {
        return Err(PublishError::NotAFolder(to.to_path_buf()));
    }
    if !free_for_the_site(to)? {
        return Err(PublishError::NotOurs(to.to_path_buf()));
    }
    let mut files = 1;
    let mut copies: Vec<(PathBuf, String)> = Vec::new();
    let mut drawn: Vec<Vec<u8>> = Vec::new();
    let (day, night) = (print.accent.on_paper().hex(), print.accent.at_night().hex());
    write(&to.join("style.css"), format!(":root {{ --accent: {day}; }}\n@media (prefers-color-scheme: dark) {{ :root {{ --accent: {night}; }} }}\n{CSS}").as_bytes())?;
    for page in pages {
        let text = book::read_page(dir, page).map_err(PublishError::Book)?.unwrap_or_default();
        let body = body(dir, page, &text, &site, labels, draw, &mut copies, &mut drawn);
        let nav = nav(book, dir, page, &site, labels);
        let name = book::title_of(&text, page);
        let document = document(title, &name, &|file| site.href(page, file), &nav, &body);
        write(&to.join(site.html_of(page)), document.as_bytes())?;
        files += 1;
    }
    for (at, png) in drawn.iter().enumerate() {
        write(&to.join(diagram_file(at)), png)?;
        files += 1;
    }
    for (from, site) in copies {
        let target = to.join(&site);
        if let Some(folder) = target.parent() {
            fs::create_dir_all(folder).map_err(io_error(folder))?;
        }
        fs::copy(&from, &target).map_err(io_error(&from))?;
        files += 1;
    }
    let kept: Vec<PathBuf> = pages.iter().map(|page| to.join(site.html_of(page))).collect();
    clear_old_pages(&to.join(book::DOC_DIR), &kept)?;
    Ok(Outcome { pages: pages.len(), files })
}

fn clear_old_pages(folder: &Path, kept: &[PathBuf]) -> Result<()> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(io_error(folder)(error)),
    };
    for entry in entries {
        let entry = entry.map_err(io_error(folder))?;
        let (path, kind) = (entry.path(), entry.file_type().map_err(io_error(folder))?);
        if kind.is_dir() {
            clear_old_pages(&path, kept)?;
        } else if kind.is_file() && path.extension().is_some_and(|extension| extension == "html") && !kept.contains(&path) && fs::read_to_string(&path).is_ok_and(|text| text.contains(MADE_BY)) {
            fs::remove_file(&path).map_err(io_error(&path))?;
        }
    }
    Ok(())
}

struct Site<'a> {
    front: &'a str,
    pages: &'a [String],
}

impl Site<'_> {
    fn html_of(&self, page: &str) -> String {
        if page == self.front {
            "index.html".to_owned()
        } else if let Some(folder) = page.strip_suffix("/README.md") {
            format!("{folder}/index.html")
        } else {
            format!("{}.html", page.strip_suffix(".md").unwrap_or(page))
        }
    }

    fn href(&self, from: &str, file: &str) -> String {
        book_rename::relative(&self.html_of(from), file).replace(' ', "%20")
    }
}

pub(super) fn free_for_the_site(to: &Path) -> Result<bool> {
    if fs::read_to_string(to.join("index.html")).is_ok_and(|index| index.contains(MADE_BY)) {
        return Ok(true);
    }
    match fs::read_dir(to) {
        Ok(entries) => Ok(entries.flatten().all(|entry| entry.file_name().to_string_lossy().starts_with('.'))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(io_error(to)(error)),
    }
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(io_error(folder))?;
    }
    crate::atomic_file::write(path, bytes).map_err(io_error(path))
}

fn diagram_file(at: usize) -> String {
    format!("kelvin-diagrams/{}.png", at + 1)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn document(site: &str, name: &str, href: &dyn Fn(&str) -> String, nav: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n{MADE_BY}\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{name}</title>\n<link rel=\"stylesheet\" href=\"{sheet}\">\n</head>\n<body>\n<nav class=\"sidebar\">\n<h1><a href=\"{home}\">{site}</a></h1>\n{entries}</nav>\n<main>\n{body}\n</main>\n</body>\n</html>\n",
        name = escape(name),
        sheet = escape(&href("style.css")),
        home = escape(&href("index.html")),
        site = escape(site),
        entries = nav,
        body = body
    )
}

struct Nav<'a> {
    site: &'a Site<'a>,
    from: String,
    out: String,
    depth: usize,
    li: bool,
}

impl Nav<'_> {
    fn close_li(&mut self) {
        if self.li {
            self.out.push_str("</li>\n");
            self.li = false;
        }
    }

    fn close_to(&mut self, level: usize) {
        while self.depth > level {
            self.close_li();
            self.out.push_str("</ul>\n");
            self.depth -= 1;
        }
    }

    fn link(&mut self, page: &str, name: &str, present: bool, want: usize) {
        if self.depth > want {
            self.close_to(want);
        }
        if self.depth < want {
            self.out.push_str("<ul>\n");
            self.depth += 1;
        } else {
            self.close_li();
        }
        if present {
            let here = page == self.from;
            let class = if here { " class=\"here\"" } else { "" };
            let target = self.site.href(&self.from, &self.site.html_of(page));
            let _ = write!(self.out, "<li><a{class} href=\"{target}\">{}</a>", escape(name));
        } else {
            let _ = write!(self.out, "<li><span class=\"draft\">{}</span>", escape(name));
        }
        self.li = true;
    }

    fn part(&mut self, title: &str) {
        self.close_to(0);
        let _ = write!(self.out, "<h3 class=\"part\">{}</h3>\n", escape(title));
    }

    fn rule(&mut self) {
        self.close_to(0);
        self.out.push_str("<hr>\n");
    }

    fn finish(mut self) -> String {
        self.close_to(0);
        self.out
    }
}

fn nav(book: &Book, dir: &Path, from: &str, site: &Site, labels: &Labels) -> String {
    let mut nav = Nav { site, from: from.to_owned(), out: String::new(), depth: 0, li: false };
    if book.home && !book.lists(book::HOME) {
        nav.link(book::HOME, &labels.home, true, 1);
    }
    for entry in &book.entries {
        match entry {
            Entry::Part(title) => nav.part(title),
            Entry::Separator => nav.rule(),
            Entry::Chapter(chapter) => {
                let present = chapter.page.as_deref().is_some_and(|page| book::page_path(dir, page).exists());
                nav.link(chapter.page.as_deref().unwrap_or(""), &chapter.title, present, chapter.depth + 1);
            }
        }
    }
    if !book.unlisted.is_empty() {
        nav.part(&labels.unlisted);
        for page in &book.unlisted {
            let name = fs::read_to_string(book::page_path(dir, page)).map(|text| book::title_of(&text, page)).unwrap_or_else(|_| page.clone());
            nav.link(page, &name, true, 1);
        }
    }
    nav.finish()
}

fn class_of(kind: BlockQuoteKind) -> &'static str {
    match kind {
        BlockQuoteKind::Note => "note",
        BlockQuoteKind::Tip => "tip",
        BlockQuoteKind::Important => "important",
        BlockQuoteKind::Warning => "warning",
        BlockQuoteKind::Caution => "caution",
    }
}

struct Body<'a> {
    dir: &'a Path,
    site: &'a Site<'a>,
    from: String,
    out: String,
    anchors: Vec<String>,
    at: usize,
    nested: usize,
    in_head: bool,
    cell_at: usize,
    align: Vec<pulldown_cmark::Alignment>,
    image: Option<String>,
    image_text: String,
    link_ends: Vec<&'static str>,
    copies: &'a mut Vec<(PathBuf, String)>,
    drawn: &'a mut Vec<Vec<u8>>,
    diagram: Option<String>,
}

impl Body<'_> {
    fn text(&mut self, words: &str) {
        if let Some(source) = self.diagram.as_mut() {
            source.push_str(words);
        } else if self.image.is_some() {
            self.image_text.push_str(words);
        } else {
            self.out.push_str(&escape(words));
        }
    }

    fn link_target(&mut self, dest: &str) -> Option<String> {
        match book::resolve(&self.from, dest) {
            Link::Anchor(anchor) => Some(format!("#{anchor}")),
            Link::Page { page, anchor } => self.site.pages.contains(&page).then(|| match anchor {
                Some(anchor) => format!("{}#{anchor}", self.site.href(&self.from, &self.site.html_of(&page))),
                None => self.site.href(&self.from, &self.site.html_of(&page)),
            }),
            Link::External(url) => Some(url),
            Link::File(file) => self.file_target(&file),
            Link::Design { .. } => None,
        }
    }

    fn file_target(&mut self, file: &str) -> Option<String> {
        let source = book::page_path(self.dir, file);
        if !source.is_file() {
            return None;
        }
        if !self.copies.iter().any(|(from, _)| from == &source) {
            self.copies.push((source, file.to_owned()));
        }
        Some(self.site.href(&self.from, file))
    }
}

fn body(dir: &Path, from: &str, text: &str, site: &Site, labels: &Labels, draw: Draw, copies: &mut Vec<(PathBuf, String)>, drawn: &mut Vec<Vec<u8>>) -> String {
    let anchors = book::headings(text).into_iter().map(|heading| heading.anchor).collect();
    let mut b = Body { dir, site, from: from.to_owned(), out: String::new(), anchors, at: 0, nested: 0, in_head: false, cell_at: 0, align: Vec::new(), image: None, image_text: String::new(), link_ends: Vec::new(), copies, drawn, diagram: None };
    for event in Parser::new_ext(text, MARKDOWN) {
        match event {
            Event::Start(Tag::Paragraph) => b.out.push_str("<p>"),
            Event::End(TagEnd::Paragraph) => b.out.push_str("</p>\n"),
            Event::Start(Tag::Heading { level, .. }) => {
                b.nested += 1;
                let id = if b.nested == 1 && b.at < b.anchors.len() {
                    b.at += 1;
                    format!(" id=\"{}\"", escape(&b.anchors[b.at - 1]))
                } else {
                    String::new()
                };
                let _ = write!(b.out, "<h{}{}>", level as usize, id);
            }
            Event::End(TagEnd::Heading(level)) => {
                b.nested = b.nested.saturating_sub(1);
                let _ = write!(b.out, "</h{}>\n", level as usize);
            }
            Event::Start(Tag::BlockQuote(kind)) => {
                b.nested += 1;
                match kind {
                    Some(kind) => {
                        let _ = write!(b.out, "<blockquote class=\"{}\"><p class=\"alert\">{}</p>\n", class_of(kind), escape(labels.alert(kind)));
                    }
                    None => b.out.push_str("<blockquote>"),
                }
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                b.nested = b.nested.saturating_sub(1);
                b.out.push_str("</blockquote>\n");
            }
            Event::Start(Tag::CodeBlock(kind)) if is_diagram(&kind) => {
                b.nested += 1;
                b.diagram = Some(String::new());
            }
            Event::End(TagEnd::CodeBlock) if b.diagram.is_some() => {
                b.nested = b.nested.saturating_sub(1);
                let source = b.diagram.take().unwrap_or_default();
                match draw(&source) {
                    Some(diagram) => {
                        let src = b.site.href(&b.from, &diagram_file(b.drawn.len()));
                        let _ = write!(b.out, "<p class=\"diagram\"><img src=\"{src}\" width=\"{}\" alt=\"{}\"></p>\n", diagram.width, escape(source.trim()));
                        b.drawn.push(diagram.png);
                    }
                    None => {
                        let _ = write!(b.out, "<pre><code class=\"language-mermaid\">{}</code></pre>\n", escape(&source));
                    }
                }
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                let language = match &kind {
                    pulldown_cmark::CodeBlockKind::Fenced(words) => words.split([' ', '\t']).next().unwrap_or_default(),
                    pulldown_cmark::CodeBlockKind::Indented => "",
                };
                b.nested += 1;
                let _ = write!(b.out, "<pre><code{}>", if language.is_empty() { String::new() } else { format!(" class=\"language-{}\"", escape(language)) });
            }
            Event::End(TagEnd::CodeBlock) => {
                b.nested = b.nested.saturating_sub(1);
                b.out.push_str("</code></pre>\n");
            }
            Event::Start(Tag::List(start)) => {
                b.nested += 1;
                match start {
                    Some(number) => {
                        let _ = write!(b.out, "<ol start=\"{number}\">");
                    }
                    None => b.out.push_str("<ul>"),
                }
            }
            Event::End(TagEnd::List(ordered)) => {
                b.nested = b.nested.saturating_sub(1);
                b.out.push_str(if ordered { "</ol>\n" } else { "</ul>\n" });
            }
            Event::Start(Tag::Item) => b.out.push_str("<li>"),
            Event::End(TagEnd::Item) => b.out.push_str("</li>\n"),
            Event::TaskListMarker(checked) => {
                let _ = write!(b.out, "<input type=\"checkbox\" disabled{}> ", if checked { " checked" } else { "" });
            }
            Event::Rule => b.out.push_str("<hr>\n"),
            Event::Start(Tag::Emphasis) => b.out.push_str("<em>"),
            Event::End(TagEnd::Emphasis) => b.out.push_str("</em>"),
            Event::Start(Tag::Strong) => b.out.push_str("<strong>"),
            Event::End(TagEnd::Strong) => b.out.push_str("</strong>"),
            Event::Start(Tag::Strikethrough) => b.out.push_str("<del>"),
            Event::End(TagEnd::Strikethrough) => b.out.push_str("</del>"),
            Event::SoftBreak => b.out.push('\n'),
            Event::HardBreak => b.out.push_str("<br>\n"),
            Event::Text(words) => b.text(&words),
            Event::Code(words) => {
                let _ = write!(b.out, "<code>{}</code>", escape(&words));
            }
            Event::Start(Tag::Link { dest_url, title, .. }) => {
                let href = b.link_target(&dest_url);
                let to_a_page = matches!(book::resolve(&b.from, &dest_url), Link::Page { .. });
                b.link_ends.push(if href.is_some() { "</a>" } else if to_a_page { "" } else { "</code>" });
                match href {
                    Some(href) => {
                        let _ = write!(b.out, "<a href=\"{}\"{}>", escape(&href), if title.is_empty() { String::new() } else { format!(" title=\"{}\"", escape(&title)) });
                    }
                    None if to_a_page => {}
                    None => b.out.push_str("<code>"),
                }
            }
            Event::End(TagEnd::Link) => b.out.push_str(b.link_ends.pop().unwrap_or_default()),
            Event::Start(Tag::Image { dest_url, .. }) => {
                b.image = Some(dest_url.to_string());
                b.image_text.clear();
            }
            Event::End(TagEnd::Image) => {
                let dest = b.image.take().unwrap_or_default();
                let alt = std::mem::take(&mut b.image_text);
                let src = match book::resolve(&b.from, &dest) {
                    Link::File(file) | Link::Page { page: file, .. } => b.file_target(&file),
                    _ => None,
                };
                match src {
                    Some(src) => {
                        let _ = write!(b.out, "<img src=\"{}\" alt=\"{}\">", escape(&src), escape(&alt));
                    }
                    None => {
                        let _ = write!(b.out, "<img src=\"{}\" alt=\"{}\">", escape(&dest), escape(&alt));
                    }
                }
            }
            Event::Start(Tag::Table(alignments)) => {
                b.nested += 1;
                b.align = alignments;
                b.out.push_str("<table>");
            }
            Event::End(TagEnd::Table) => {
                b.nested = b.nested.saturating_sub(1);
                b.out.push_str("</table>\n");
            }
            Event::Start(Tag::TableHead) => {
                b.in_head = true;
                b.cell_at = 0;
                b.out.push_str("<thead><tr>");
            }
            Event::End(TagEnd::TableHead) => {
                b.in_head = false;
                b.out.push_str("</tr></thead><tbody>");
            }
            Event::Start(Tag::TableRow) => {
                b.cell_at = 0;
                b.out.push_str("<tr>");
            }
            Event::End(TagEnd::TableRow) => b.out.push_str("</tr>\n"),
            Event::Start(Tag::TableCell) => {
                let style = match b.align.get(b.cell_at) {
                    Some(pulldown_cmark::Alignment::Center) => " style=\"text-align:center\"",
                    Some(pulldown_cmark::Alignment::Right) => " style=\"text-align:right\"",
                    _ => "",
                };
                let _ = write!(b.out, "<{}{style}>", if b.in_head { "th" } else { "td" });
            }
            Event::End(TagEnd::TableCell) => {
                b.cell_at += 1;
                b.out.push_str(if b.in_head { "</th>" } else { "</td>" });
            }
            Event::Html(words) | Event::InlineHtml(words) => b.out.push_str(&words),
            _ => {}
        }
    }
    b.out
}

const CSS: &str = r#"
:root { color-scheme: light dark; }
* { box-sizing: border-box; }
body { margin: 0; font: 16px/1.6 system-ui, sans-serif; color: #1a1a1a; background: #fff; }
.sidebar { position: fixed; top: 0; left: 0; bottom: 0; width: 280px; padding: 24px 16px; overflow-y: auto; border-right: 1px solid #ddd; background: #fafafa; }
.sidebar h1 { font-size: 18px; margin: 0 0 16px; }
.sidebar h1 a { color: inherit; text-decoration: none; }
.sidebar h3 { font-size: 13px; margin: 16px 0 4px; color: #777; text-transform: uppercase; letter-spacing: 0.05em; }
.sidebar ul { margin: 0; padding-left: 18px; list-style: none; }
.sidebar > ul { padding-left: 0; }
.sidebar li { margin: 2px 0; }
.sidebar a { color: #1a1a1a; text-decoration: none; }
.sidebar a:hover { text-decoration: underline; }
.sidebar a.here { font-weight: 600; }
.sidebar .draft, .sidebar .draft a { color: #999; }
main { margin-left: 280px; padding: 48px 32px; max-width: 780px; }
h1, h2, h3, h4, h5, h6 { line-height: 1.25; margin: 1.5em 0 0.5em; }
h1 { font-size: 28px; margin-top: 0; }
h2 { font-size: 22px; }
h3 { font-size: 18px; }
a { color: var(--accent); }
code { font: 14px ui-monospace, monospace; background: #f0f0f0; padding: 1px 4px; border-radius: 3px; }
pre { background: #f0f0f0; padding: 12px; border-radius: 6px; overflow-x: auto; }
pre code { background: none; padding: 0; }
blockquote { border-left: 3px solid #ccc; margin: 1em 0; padding: 0 16px; color: #555; }
.alert { font-weight: 600; margin-bottom: 0; color: #1a1a1a; }
.note { border-color: #0a5aa8; }
.tip { border-color: #2a8a4a; }
.important { border-color: #7a4ab8; }
.warning { border-color: #c07a00; }
.caution { border-color: #c0342b; }
hr { border: none; border-top: 1px solid #ddd; }
table { border-collapse: collapse; margin: 1em 0; }
th, td { border: 1px solid #ddd; padding: 6px 10px; text-align: left; }
th { background: #f5f5f5; }
img { max-width: 100%; }
.diagram { background: #fff; border: 1px solid #ddd; border-radius: 6px; padding: 12px; text-align: center; }
@media (max-width: 900px) {
  .sidebar { position: static; width: auto; border-right: none; }
  main { margin-left: 0; }
}
@media print {
  .sidebar { display: none; }
  main { margin: 0; }
}
@media (prefers-color-scheme: dark) {
  body { color: #e2e2e2; background: #1c1c1c; }
  .sidebar { background: #171717; border-color: #333; }
  .sidebar a { color: #e2e2e2; }
  code, pre, th { background: #2a2a2a; }
  th, td { border-color: #444; }
  blockquote { border-color: #555; color: #b0b0b0; }
  .alert { color: #e2e2e2; }
  .note { border-color: #7ab0e8; }
  .tip { border-color: #5cc07c; }
  .important { border-color: #b08ae8; }
  .warning { border-color: #e0a030; }
  .caution { border-color: #e8695f; }
  .sidebar .draft, .sidebar .draft a { color: #777; }
}
"#;
