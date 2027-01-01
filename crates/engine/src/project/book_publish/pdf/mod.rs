mod face;
mod file;
mod layout;
mod parse;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::book::{self, Book};
use super::{Outcome, Print, PublishError, Result, Volume, io_error};
use crate::plot::plotter::PlotImage;
use face::Face;
use file::Mark;
use layout::{BODY, BOTTOM, COLUMN, Flow, Goal, INK, Jump, LEFT, Op, Page, RULE, SOFT, TOP, Type, WIDTH, Which};
use parse::load_image;
pub(super) use parse::{Block, Run, parse};

const COVER: &str = "Doc/img/cover";
const LOGO: &str = "Doc/img/logo";
const PICTURES: [&str; 3] = ["png", "jpg", "jpeg"];
const PAGES_WITHOUT_CONTENTS: usize = 2;
const SMALL: Type = Type { size: 8.0, lead: 11.0, shade: SOFT, strong: false };

struct Chapter {
    page: String,
    title: String,
    number: String,
    depth: usize,
    blocks: Vec<Block>,
}

fn title_of(blocks: &[Block]) -> Option<String> {
    match blocks.first() {
        Some(Block::Heading { level: 1, runs, .. }) => Some(runs.iter().map(|run| run.text.as_str()).collect::<String>().trim().to_owned()).filter(|title| !title.is_empty()),
        _ => None,
    }
}

fn chapters(dir: &Path, book: &Book, pages: &[String], print: &Print) -> Result<Vec<Chapter>> {
    let mut made = Vec::new();
    for page in pages {
        let text = book::read_page(dir, page).map_err(PublishError::Book)?.unwrap_or_default();
        let mut blocks = parse(page, &text, dir, pages, print.draw);
        let listed = book.chapters().find(|chapter| chapter.page.as_deref() == Some(page.as_str()));
        let own = title_of(&blocks);
        if own.is_some() {
            blocks.remove(0);
        }
        let title = own.or_else(|| listed.map(|chapter| chapter.title.clone())).unwrap_or_else(|| book::title_of(&text, page));
        let number = listed.and_then(|chapter| chapter.number.as_deref()).unwrap_or_default().trim_end_matches('.').to_owned();
        made.push(Chapter { page: page.clone(), title, number, depth: listed.map_or(0, |chapter| chapter.depth), blocks });
    }
    Ok(made)
}

fn picture(dir: &Path, stem: &str) -> Option<PlotImage> {
    PICTURES.iter().find_map(|kind| load_image(&book::page_path(dir, &format!("{stem}.{kind}"))))
}

fn fitted(image: &PlotImage, wide: f32, tall: f32) -> (f32, f32) {
    let ratio = image.height as f32 / image.width as f32;
    let w = wide.min(tall / ratio);
    (w, w * ratio)
}

fn cover(flow: &mut Flow, dir: &Path, volume: &Volume, print: &Print) {
    flow.turn();
    let mut room = COLUMN;
    if let Some(logo) = picture(dir, LOGO) {
        let (w, h) = fitted(&logo, 130.0, 44.0);
        flow.picture(logo, LEFT + COLUMN - w, TOP, w, h);
        room -= w + 24.0;
    }
    let accent = flow.accent;
    flow.text(&[Run { text: volume.title.clone(), ..Run::default() }], Type { size: 36.0, lead: 45.0, shade: accent, strong: true }, LEFT, room);
    flow.y += 4.0;
    let under = if volume.title == volume.name { &print.labels.documentation } else { &volume.name };
    flow.text(&[Run { text: under.clone(), ..Run::default() }], Type { size: 14.0, lead: 20.0, shade: SOFT, strong: false }, LEFT, COLUMN);
    let mut y = BOTTOM - 16.0 * print.details.len() as f32;
    let line = y - 22.0;
    if let Some(image) = picture(dir, COVER) {
        let (top, bottom) = (flow.y + 36.0, line - 36.0);
        let (w, h) = fitted(&image, COLUMN, bottom - top);
        flow.picture(image, LEFT + (COLUMN - w) / 2.0, top + (bottom - top - h) / 2.0, w, h);
    }
    if !print.details.is_empty() {
        flow.page().over.push(Op::Fill { x: LEFT, y: line, w: COLUMN, h: 1.0, shade: print.accent.into() });
    }
    for (name, value) in print.details {
        flow.write(name, &Run::default(), Type { size: 9.0, shade: accent, ..SMALL }, LEFT, y);
        flow.write(value, &Run::default(), Type { size: 9.0, shade: INK, ..SMALL }, LEFT + 90.0, y);
        y += 16.0;
    }
}

fn contents(flow: &mut Flow, chapters: &[Chapter], shown: &dyn Fn(&str) -> usize) {
    flow.turn();
    let labels = flow.labels;
    flow.text(&[Run { text: labels.contents.clone(), ..Run::default() }], Type { size: 22.0, lead: 30.0, shade: INK, strong: true }, LEFT, COLUMN);
    flow.space(14.0);
    for chapter in chapters {
        let style = if chapter.depth == 0 { Type { strong: true, ..BODY } } else { BODY };
        flow.space(if chapter.depth == 0 { 9.0 } else { 2.0 });
        flow.room(BODY.lead);
        let (run, baseline) = (Run::default(), flow.y + 11.0);
        let indent = LEFT + 18.0 * chapter.depth as f32;
        let title_x = indent + if chapter.number.is_empty() { 0.0 } else { 26.0 + 6.0 * chapter.depth as f32 };
        flow.write(&chapter.number, &run, Type { shade: flow.accent, ..style }, indent, baseline);
        let number = shown(&chapter.page).to_string();
        let number_w = flow.width(&number, &run, BODY);
        let mut title = chapter.title.clone();
        while flow.width(&title, &run, style) > LEFT + COLUMN - number_w - 14.0 - title_x && title.chars().count() > 2 {
            title = title.trim_end_matches('\u{2026}').to_owned();
            title.pop();
            title.push('\u{2026}');
        }
        flow.write(&title, &run, style, title_x, baseline);
        flow.write(&number, &run, Type { shade: SOFT, ..BODY }, LEFT + COLUMN - number_w, baseline);
        let (from, to) = (title_x + flow.width(&title, &run, style) + 8.0, LEFT + COLUMN - number_w - 8.0);
        let (y, goal) = (flow.y, Goal::Place(chapter.page.clone()));
        let page = flow.page();
        if to > from {
            page.over.push(Op::Fill { x: from, y: baseline - 2.0, w: to - from, h: 0.4, shade: RULE });
        }
        page.links.push(Jump { x: LEFT, y, w: COLUMN, h: BODY.lead, goal });
        flow.y += BODY.lead;
    }
}

fn furnish(flow: &mut Flow, title: &str, front: usize) {
    let last = flow.pages.len();
    for at in 1..last {
        let held: Vec<Page> = flow.pages.drain(at + 1..).collect();
        let run = Run::default();
        let number = (at + 1).to_string();
        let number_w = flow.width(&number, &run, SMALL);
        flow.write(&number, &run, SMALL, (WIDTH - number_w) / 2.0, BOTTOM + 34.0);
        if at >= front {
            let chapter = flow.page().chapter.clone();
            let chapter_w = flow.width(&chapter, &run, SMALL);
            flow.write(title, &run, SMALL, LEFT, TOP - 40.0);
            flow.write(&chapter, &run, SMALL, LEFT + COLUMN - chapter_w, TOP - 40.0);
            flow.page().over.push(Op::Fill { x: LEFT, y: TOP - 33.0, w: COLUMN, h: 0.5, shade: RULE });
        }
        flow.pages.extend(held);
    }
}

fn made(dir: &Path, volume: &Volume, print: &Print) -> Result<(Vec<u8>, usize)> {
    let Volume { title, book, pages, .. } = volume;
    let faces: BTreeMap<Which, Face> = [(Which::Text, print.faces.text), (Which::Strong, print.faces.strong), (Which::Mono, print.faces.mono)].into_iter().filter_map(|(which, data)| Some((which, Face::new(data)?))).collect();
    let chapters = chapters(dir, book, pages, print)?;
    let accent = print.accent.on_paper().into();
    let mut flow = Flow::new(&faces, print.labels, accent);
    cover(&mut flow, dir, volume, print);
    let listed = chapters.len() > PAGES_WITHOUT_CONTENTS;
    let front = if listed {
        let mut trial = Flow::new(&faces, print.labels, accent);
        contents(&mut trial, &chapters, &|_| 0);
        1 + trial.pages.len()
    } else {
        1
    };
    let mut body = Flow::new(&faces, print.labels, accent);
    let mut marks = Vec::new();
    for chapter in &chapters {
        body.open(&chapter.title, chapter.depth);
        let size = if chapter.depth == 0 { Type { size: 23.0, lead: 30.0, shade: INK, strong: true } } else { Type { size: 18.0, lead: 24.0, shade: INK, strong: true } };
        body.room(size.lead + 60.0);
        marks.push(Mark { title: chapter.title.clone(), depth: chapter.depth, place: (front + body.pages.len() - 1, body.y) });
        body.place(chapter.page.clone());
        body.title(&chapter.number, &chapter.title, size);
        body.space(12.0);
        body.blocks(&chapter.blocks, BODY, LEFT, COLUMN, Some(&chapter.page));
    }
    let places: BTreeMap<String, (usize, f32)> = body.places.iter().map(|(name, (page, y))| (name.clone(), (front + page, *y))).collect();
    if listed {
        contents(&mut flow, &chapters, &|page| places.get(page).map_or(0, |(at, _)| at + 1));
    }
    let shift = flow.images.len();
    flow.images.append(&mut body.images);
    for mut page in body.pages {
        for op in &mut page.over {
            if let Op::Image { image, .. } = op {
                *image += shift;
            }
        }
        flow.pages.push(page);
    }
    furnish(&mut flow, &volume.name, front);
    let count = flow.pages.len();
    Ok((file::written(title, &flow.pages, &flow.images, &faces, &marks, &places), count))
}

pub(super) fn publish(dir: &Path, volume: &Volume, print: &Print, to: &Path) -> Result<Outcome> {
    if to.is_dir() {
        return Err(PublishError::NotAFile(to.to_path_buf()));
    }
    let (bytes, count) = made(dir, volume, print)?;
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder).map_err(io_error(folder))?;
    }
    crate::atomic_file::write(to, &bytes).map_err(io_error(to))?;
    Ok(Outcome { pages: count, files: 1 })
}
