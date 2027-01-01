use std::fs;
use std::path::Path;

use pulldown_cmark::{Alignment, BlockQuoteKind, Event, Parser, Tag, TagEnd};

use super::super::super::book::{self, Link};
use super::super::{Draw, MARKDOWN, is_diagram};
use super::layout::Goal;
use crate::plot::plotter::PlotImage;

const POINTS_PER_PIXEL: f32 = 0.75;

#[derive(Clone, Debug, Default, PartialEq)]
pub(in super::super) struct Run {
    pub text: String,
    pub strong: bool,
    pub lean: bool,
    pub struck: bool,
    pub code: bool,
    pub link: Option<Goal>,
}

#[derive(Clone, Debug)]
pub(in super::super) enum Block {
    Heading { level: usize, runs: Vec<Run>, anchor: Option<String> },
    Paragraph { runs: Vec<Run> },
    Code { text: String },
    Rule,
    List { first: Option<u64>, items: Vec<(Option<bool>, Vec<Block>)> },
    Quote { kind: Option<BlockQuoteKind>, blocks: Vec<Block> },
    Table { aligns: Vec<Alignment>, rows: Vec<Vec<Vec<Run>>> },
    Image { image: PlotImage, wide: f32, caption: String },
}

enum Frame {
    Quote(Option<BlockQuoteKind>, Vec<Block>),
    List(Option<u64>, Vec<(Option<bool>, Vec<Block>)>),
    Item(Option<bool>, Vec<Block>),
    Table(Vec<Alignment>, Vec<Vec<Vec<Run>>>),
}

#[derive(Default)]
struct Builder {
    blocks: Vec<Block>,
    stack: Vec<Frame>,
    runs: Vec<Run>,
    strong: usize,
    lean: usize,
    struck: usize,
    links: Vec<Option<Goal>>,
}

impl Builder {
    fn push(&mut self, block: Block) {
        let into = self.stack.iter_mut().rev().find_map(|frame| match frame {
            Frame::Quote(_, blocks) | Frame::Item(_, blocks) => Some(blocks),
            _ => None,
        });
        into.unwrap_or(&mut self.blocks).push(block);
    }

    fn flush(&mut self) {
        let runs = std::mem::take(&mut self.runs);
        if runs.iter().any(|run| !run.text.trim().is_empty()) {
            self.push(Block::Paragraph { runs });
        }
    }

    fn text(&mut self, text: &str, code: bool) {
        self.runs.push(Run { text: text.to_owned(), strong: self.strong > 0, lean: self.lean > 0, struck: self.struck > 0, code, link: self.links.last().cloned().flatten() });
    }
}

fn goal(from: &str, target: &str, pages: &[String]) -> Option<Goal> {
    match book::resolve(from, target) {
        Link::Anchor(anchor) => Some(Goal::Place(format!("{from}#{anchor}"))),
        Link::Page { page, anchor } => pages.contains(&page).then(|| Goal::Place(anchor.map_or_else(|| page.clone(), |anchor| format!("{page}#{anchor}")))),
        Link::External(url) => Some(Goal::Web(url)),
        Link::Design { .. } | Link::File(_) => None,
    }
}

pub(super) fn load_image(path: &Path) -> Option<PlotImage> {
    crate::sch::wx_image::load_for_plot(&fs::read(path).ok()?).filter(|image| image.width > 0 && image.height > 0)
}

pub(in super::super) fn parse(from: &str, text: &str, dir: &Path, pages: &[String], draw: Draw) -> Vec<Block> {
    let mut anchors = book::headings(text).into_iter().map(|heading| heading.anchor);
    let mut b = Builder::default();
    let mut code: Option<(bool, String)> = None;
    let mut picture: Option<(String, String)> = None;
    for event in Parser::new_ext(text, MARKDOWN) {
        match event {
            Event::Text(words) | Event::Code(words) if picture.is_some() => {
                if let Some((_, caption)) = picture.as_mut() {
                    caption.push_str(&words);
                }
            }
            Event::Text(words) => match code.as_mut() {
                Some((_, held)) => held.push_str(&words),
                None => b.text(&words, false),
            },
            Event::Code(words) => b.text(&words, true),
            Event::SoftBreak => b.text(" ", false),
            Event::HardBreak => b.text("\n", false),
            Event::Rule => b.push(Block::Rule),
            Event::TaskListMarker(done) => {
                if let Some(Frame::Item(task, _)) = b.stack.last_mut() {
                    *task = Some(done);
                }
            }
            Event::Start(tag) => match tag {
                Tag::Heading { .. } | Tag::Paragraph => b.flush(),
                Tag::BlockQuote(kind) => {
                    b.flush();
                    b.stack.push(Frame::Quote(kind, Vec::new()));
                }
                Tag::CodeBlock(kind) => {
                    b.flush();
                    code = Some((is_diagram(&kind), String::new()));
                }
                Tag::List(first) => {
                    b.flush();
                    b.stack.push(Frame::List(first, Vec::new()));
                }
                Tag::Item => b.stack.push(Frame::Item(None, Vec::new())),
                Tag::Table(aligns) => {
                    b.flush();
                    b.stack.push(Frame::Table(aligns, Vec::new()));
                }
                Tag::TableHead | Tag::TableRow => {
                    if let Some(Frame::Table(_, rows)) = b.stack.last_mut() {
                        rows.push(Vec::new());
                    }
                }
                Tag::TableCell => b.runs.clear(),
                Tag::Strong => b.strong += 1,
                Tag::Emphasis => b.lean += 1,
                Tag::Strikethrough => b.struck += 1,
                Tag::Link { dest_url, .. } => b.links.push(goal(from, &dest_url, pages)),
                Tag::Image { dest_url, .. } => picture = Some((dest_url.to_string(), String::new())),
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Paragraph => b.flush(),
                TagEnd::Heading(level) => {
                    let runs = std::mem::take(&mut b.runs);
                    let anchor = if b.stack.is_empty() { anchors.next() } else { None };
                    b.push(Block::Heading { level: level as usize, runs, anchor });
                }
                TagEnd::BlockQuote(_) => {
                    b.flush();
                    if let Some(Frame::Quote(kind, blocks)) = b.stack.pop() {
                        b.push(Block::Quote { kind, blocks });
                    }
                }
                TagEnd::CodeBlock => {
                    let (diagram, source) = code.take().unwrap_or_default();
                    let drawn = if diagram { draw(&source) } else { None };
                    match drawn.and_then(|drawn| Some((crate::sch::wx_image::load_for_plot(&drawn.png)?, drawn.width))) {
                        Some((image, width)) => b.push(Block::Image { image, wide: width as f32 * POINTS_PER_PIXEL, caption: String::new() }),
                        None => b.push(Block::Code { text: source }),
                    }
                }
                TagEnd::Item => {
                    b.flush();
                    if let Some(Frame::Item(task, blocks)) = b.stack.pop()
                        && let Some(Frame::List(_, items)) = b.stack.last_mut()
                    {
                        items.push((task, blocks));
                    }
                }
                TagEnd::List(_) => {
                    if let Some(Frame::List(first, items)) = b.stack.pop() {
                        b.push(Block::List { first, items });
                    }
                }
                TagEnd::TableCell => {
                    let runs = std::mem::take(&mut b.runs);
                    if let Some(Frame::Table(_, rows)) = b.stack.last_mut()
                        && let Some(row) = rows.last_mut()
                    {
                        row.push(runs);
                    }
                }
                TagEnd::Table => {
                    if let Some(Frame::Table(aligns, rows)) = b.stack.pop() {
                        b.push(Block::Table { aligns, rows });
                    }
                }
                TagEnd::Strong => b.strong = b.strong.saturating_sub(1),
                TagEnd::Emphasis => b.lean = b.lean.saturating_sub(1),
                TagEnd::Strikethrough => b.struck = b.struck.saturating_sub(1),
                TagEnd::Link => {
                    b.links.pop();
                }
                TagEnd::Image => {
                    let (target, caption) = picture.take().unwrap_or_default();
                    let image = match book::resolve(from, &target) {
                        Link::File(file) => load_image(&book::page_path(dir, &file)),
                        _ => None,
                    };
                    match image {
                        Some(image) => {
                            b.flush();
                            let wide = image.width as f32 * POINTS_PER_PIXEL;
                            b.push(Block::Image { image, wide, caption });
                        }
                        None => b.text(&caption, false),
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    b.flush();
    b.blocks
}
