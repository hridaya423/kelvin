use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use pulldown_cmark::{Event, Parser, Tag, TagEnd};

use crate::font::{self, Font, HAlign, Metrics, VAlign};
use crate::geom::box2::Box2I;
use crate::geom::eda_angle::EdaAngle;
use crate::geom::{V2, V2D};
use crate::plot::pdf::PdfPlotter;
use crate::plot::plotter::{PageSettings, PlotImage, Plotter, TextSpec};
use crate::plot::{FillT, RenderSettings};
use crate::settings::color4d::Color4d;

use super::book::{self, Book, Link};
use super::{Draw as Paint, Labels, MARKDOWN, Outcome, PublishError, Result, io_error, is_diagram};

const MM: i32 = 1_000_000;
const INCH: i32 = 25_400_000;
const SCREEN_DPI: i64 = 96;
const PAGE_W: i32 = 210 * MM;
const PAGE_H: i32 = 297 * MM;
const MARGIN: i32 = 20 * MM;
const TOP: i32 = 18 * MM;
const BOTTOM: i32 = 22 * MM;
const COLUMN: i32 = PAGE_W - 2 * MARGIN;
const TITLE: i32 = 8 * MM;
const CONTENTS: i32 = 4 * MM;
const CONTENTS_TOP: i32 = TOP + TITLE + 14 * MM + CONTENTS + 6 * MM;
const BODY: i32 = 13 * MM / 5;
const CODE: i32 = 12 * MM / 5;

const INK: Color4d = Color4d::new(0.1, 0.1, 0.1, 1.0);
const LINK: Color4d = Color4d::new(0.04, 0.35, 0.65, 1.0);
const WASH: Color4d = Color4d::new(0.95, 0.95, 0.95, 1.0);

#[derive(Clone, Debug, Default)]
pub(super) struct Run {
    pub(super) text: String,
    bold: bool,
    italic: bool,
    link: Option<Link>,
}

#[derive(Clone, Debug)]
pub(super) enum Block {
    Heading { level: usize, text: String },
    Paragraph { runs: Vec<Run> },
    Code { text: String },
    Rule,
    List { first: Option<u64>, items: Vec<Vec<Block>>, tasks: Vec<Option<bool>> },
    Quote { blocks: Vec<Block> },
    Table { rows: Vec<Vec<String>> },
    Image { image: PlotImage, wide: Option<i32> },
}

#[derive(Clone, Debug)]
struct Piece {
    x: i32,
    w: i32,
    text: String,
    bold: bool,
    italic: bool,
    link: Option<Link>,
}

enum Draw {
    Text { at: V2, size: i32, pieces: Vec<Piece> },
    Ink { from: V2, to: V2, width: i32 },
    Fill { at: V2, size: V2 },
    Dot { at: V2, r: i32, filled: bool },
    Image { at: V2, w: i32, h: i32, image: PlotImage },
    Link { from: V2, to: V2, url: String },
}

pub(super) struct Page {
    number: i32,
    name: String,
    parent: Option<(i32, String)>,
    draws: Vec<Draw>,
}

#[derive(Default)]
pub(super) struct Chapter {
    page: String,
    title: String,
    depth: usize,
    blocks: Vec<Block>,
    start: i32,
}

pub(super) fn publish(dir: &Path, title: &str, book: &Book, pages: &[String], labels: &Labels, draw: Paint, to: &Path) -> Result<Outcome> {
    if to.exists() && to.is_dir() {
        return Err(PublishError::NotAFile(to.to_path_buf()));
    }
    let font = font::get_font("", false, false, &[]);
    let mut chapters: Vec<Chapter> = Vec::new();
    for page in pages {
        let text = book::read_page(dir, page).map_err(PublishError::Book)?.unwrap_or_default();
        let depth = book.chapters().find(|chapter| chapter.page.as_deref() == Some(page.as_str())).map_or(0, |chapter| chapter.depth);
        let name = if page == book::HOME { labels.home.clone() } else { book::title_of(&text, page) };
        chapters.push(Chapter { page: page.clone(), title: name, depth, blocks: parse(page, &text, dir, labels, draw), start: 0 });
    }
    let front = front_pages(chapters.len());
    let mut laid: Vec<Page> = Vec::new();
    for chapter in &mut chapters {
        layout(chapter, &font, front + laid.len() as i32 + 1, &mut laid);
    }
    let starts: BTreeMap<String, i32> = chapters.iter().map(|chapter| (chapter.page.clone(), chapter.start)).collect();
    let mut every: Vec<Page> = contents_pages(title, &labels.contents, &chapters, &font).into_iter().chain(laid).collect();
    for number in front..every.len() as i32 {
        let digits = (number + 1).to_string();
        let wide = title_width(&font, &digits, BODY);
        every[number as usize].draws.push(Draw::Text {
            at: V2::new(PAGE_W / 2 - wide / 2, PAGE_H - BOTTOM + 8 * MM),
            size: BODY,
            pieces: vec![Piece { x: 0, w: wide, text: digits, bold: false, italic: false, link: None }],
        });
    }
    link_boxes(&mut every, &starts);
    let count = every.len();
    write(title, every, to)?;
    Ok(Outcome { pages: count, files: 1 })
}

fn write(title: &str, pages: Vec<Page>, to: &Path) -> Result<()> {
    let mut plotter = PdfPlotter::new();
    plotter.set_render_settings(RenderSettings::default());
    plotter.base.creator = "Kelvin".to_owned();
    plotter.base.title = title.to_owned();
    plotter.set_color_mode(true);
    plotter.set_page_settings(PageSettings { size_mils: V2D::new(8268.0, 11693.0), type_name: "A4".to_owned(), portrait: true });
    plotter.set_viewport(V2::new(0, 0), 2540.0, 1.0, false);
    for (at, page) in pages.iter().enumerate() {
        if at == 0 {
            plotter.start_plot_named(&page.number.to_string(), &page.name);
        } else {
            plotter.close_page();
            let (parent_number, parent_name) = page.parent.as_ref().map_or((String::new(), String::new()), |(number, name)| (number.to_string(), name.clone()));
            plotter.start_page(&page.number.to_string(), &page.name, &parent_number, &parent_name);
        }
        for draw in &page.draws {
            draw_to(&mut plotter, draw);
        }
    }
    plotter.end_plot();
    let bytes = std::mem::take(&mut plotter.output);
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder).map_err(io_error(folder))?;
    }
    crate::atomic_file::write(to, &bytes).map_err(io_error(to))
}

fn draw_to(plotter: &mut PdfPlotter, draw: &Draw) {
    match draw {
        Draw::Text { at, size, pieces } => {
            for piece in pieces {
                let color = if piece.link.is_some() { &LINK } else { &INK };
                plotter.text(V2::new(at.x + piece.x, at.y), color, &piece.text, &TextSpec { orient: EdaAngle::degrees(0.0), size: V2::new(*size, *size), h_justify: HAlign::Left, v_justify: VAlign::Top, pen_width: 0, italic: piece.italic, bold: piece.bold, multiline: false, font: None, metrics: &Metrics::DEFAULT }, None);
            }
        }
        Draw::Ink { from, to, width } => {
            plotter.set_color(&INK);
            plotter.thick_segment(*from, *to, *width, None);
        }
        Draw::Fill { at, size } => {
            plotter.set_color(&WASH);
            plotter.rect(*at, V2::new(at.x + size.x, at.y + size.y), FillT::FilledShape, 0, 0);
        }
        Draw::Dot { at, r, filled } => {
            plotter.set_color(&INK);
            plotter.circle(*at, r * 2, if *filled { FillT::FilledShape } else { FillT::NoFill }, 3 * MM / 10);
        }
        Draw::Image { at, w, h, image } => {
            plotter.set_color(&INK);
            let scale = f64::from(*w) / f64::from(image.width.max(1));
            let center = V2::new(at.x + w / 2, at.y + h / 2);
            plotter.plot_image(image, center, scale);
        }
        Draw::Link { from, to, url } => {
            let area = Box2I::from_size(*from, V2::new(to.x - from.x, to.y - from.y));
            plotter.hyperlink_box(area, url);
        }
    }
}

fn link_boxes(pages: &mut [Page], starts: &BTreeMap<String, i32>) {
    for page in pages.iter_mut() {
        let mut boxes: Vec<Draw> = Vec::new();
        for draw in &page.draws {
            let Draw::Text { at, size, pieces } = draw else { continue };
            for piece in pieces {
                let Some(link) = &piece.link else { continue };
                let url = match link {
                    Link::Page { page, .. } => starts.get(page).map(|number| format!("#{number}")),
                    Link::External(url) => Some(url.clone()),
                    _ => None,
                };
                if let Some(url) = url {
                    boxes.push(Draw::Link { from: V2::new(at.x + piece.x, at.y), to: V2::new(at.x + piece.x + piece.w, at.y + size + MM / 2), url });
                }
            }
        }
        page.draws.extend(boxes);
    }
}

fn width(font: &Font, text: &str, size: i32, bold: bool, italic: bool) -> i32 {
    font.string_boundary_limits(text, V2::new(size, size), 0, bold, italic, &Metrics::DEFAULT).x
}

fn title_width(font: &Font, text: &str, size: i32) -> i32 {
    width(font, text, size, false, false)
}

fn space_width(font: &Font, size: i32) -> i32 {
    (width(font, "a a", size, false, false) - 2 * width(font, "a", size, false, false)).max(1)
}

fn heading_size(level: usize) -> i32 {
    [5_000_000, 3_800_000, 3_200_000, 2_900_000, 2_700_000, 2_700_000][level.clamp(1, 6) - 1]
}

pub(super) fn front_pages(chapters: usize) -> i32 {
    let mut pages = 1;
    let mut y = CONTENTS_TOP;
    for _ in 0..chapters {
        if y + pitch(BODY) > PAGE_H - BOTTOM {
            pages += 1;
            y = TOP;
        }
        y += pitch(BODY);
    }
    pages
}

fn pitch(size: i32) -> i32 {
    (f64::from(size) * 1.55) as i32
}

struct Word {
    text: String,
    bold: bool,
    italic: bool,
    link: Option<Link>,
    glued: bool,
}

fn words_of(runs: &[Run]) -> Vec<Word> {
    let mut words = Vec::new();
    let mut touching = false;
    for run in runs {
        for part in run.text.split_inclusive([' ', '\n']) {
            let text = part.trim_end_matches([' ', '\n']);
            if !text.is_empty() {
                words.push(Word { text: text.to_owned(), bold: run.bold, italic: run.italic, link: run.link.clone(), glued: touching });
            }
            touching = !part.ends_with([' ', '\n']);
        }
    }
    words
}

fn wrap(font: &Font, runs: &[Run], column: i32, size: i32) -> Vec<Vec<Piece>> {
    let words = words_of(runs);
    let wide: Vec<i32> = words.iter().map(|word| width(font, &word.text, size, word.bold, word.italic)).collect();
    let space = space_width(font, size);
    let mut lines: Vec<Vec<Piece>> = Vec::new();
    let mut line: Vec<Piece> = Vec::new();
    let mut end = 0;
    for (at, word) in words.into_iter().enumerate() {
        let w = wide[at];
        let mut x = if line.is_empty() || word.glued { end } else { end + space };
        if !word.glued && !line.is_empty() && x + w > column {
            lines.push(std::mem::take(&mut line));
            x = 0;
        }
        line.push(Piece { x, w, text: word.text, bold: word.bold, italic: word.italic, link: word.link });
        end = x + w;
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

pub(super) fn contents_pages(title: &str, contents: &str, chapters: &[Chapter], font: &Font) -> Vec<Page> {
    let mut pages: Vec<Page> = Vec::new();
    let mut y = 0;
    let mut number = 0;
    let open = |pages: &mut Vec<Page>, number: i32, y: &mut i32| {
        pages.push(Page { number: number + 1, name: if number == 0 { title.to_owned() } else { String::new() }, parent: if number == 0 { None } else { Some((1, title.to_owned())) }, draws: Vec::new() });
        *y = TOP;
    };
    open(&mut pages, number, &mut y);
    pages[0].draws.push(Draw::Text { at: V2::new(MARGIN, y), size: TITLE, pieces: vec![Piece { x: 0, w: 0, text: title.to_owned(), bold: false, italic: false, link: None }] });
    y += TITLE + 14 * MM;
    pages[0].draws.push(Draw::Text { at: V2::new(MARGIN, y), size: CONTENTS, pieces: vec![Piece { x: 0, w: 0, text: contents.to_owned(), bold: true, italic: false, link: None }] });
    y = CONTENTS_TOP;
    for chapter in chapters {
        if y + pitch(BODY) > PAGE_H - BOTTOM {
            number += 1;
            open(&mut pages, number, &mut y);
        }
        let indent = MARGIN + chapter.depth as i32 * (5 * MM / 2);
        let page_number = chapter.start.to_string();
        let number_w = title_width(font, &page_number, BODY);
        let number_x = PAGE_W - MARGIN - number_w;
        let page = pages.last_mut().expect("a contents page");
        page.draws.push(Draw::Text {
            at: V2::new(indent, y),
            size: BODY,
            pieces: vec![
                Piece { x: 0, w: 0, text: chapter.title.clone(), bold: false, italic: false, link: None },
                Piece { x: number_x - indent, w: number_w, text: page_number, bold: false, italic: false, link: None },
            ],
        });
        page.draws.push(Draw::Link { from: V2::new(MARGIN, y), to: V2::new(PAGE_W - MARGIN, y + BODY + MM / 2), url: format!("#{}", chapter.start) });
        y += pitch(BODY);
    }
    pages
}

pub(super) fn parse(from: &str, text: &str, dir: &Path, labels: &Labels, draw: Paint) -> Vec<Block> {
    struct List {
        first: Option<u64>,
        items: Vec<Vec<Block>>,
        tasks: Vec<Option<bool>>,
        item: Option<Vec<Block>>,
        task: Option<bool>,
    }
    enum Frame {
        Quote(Vec<Block>),
        List(List),
    }
    struct Builder<'a> {
        dir: &'a Path,
        from: String,
        blocks: Vec<Block>,
        stack: Vec<Frame>,
        runs: Vec<Run>,
        bold: usize,
        italic: usize,
        link: Vec<Link>,
        heading: Option<(usize, String)>,
        code: Option<String>,
        rows: Option<Vec<Vec<String>>>,
        row: Vec<String>,
        cell: String,
        in_cell: bool,
        images: Vec<PlotImage>,
        in_image: bool,
    }
    impl Builder<'_> {
        fn target(&mut self) -> Option<&mut Vec<Block>> {
            match self.stack.last_mut() {
                None => Some(&mut self.blocks),
                Some(Frame::Quote(blocks)) => Some(blocks),
                Some(Frame::List(list)) => list.item.as_mut(),
            }
        }

        fn flush(&mut self) {
            let runs = std::mem::take(&mut self.runs);
            let words = runs.iter().any(|run| !run.text.trim().is_empty()).then_some(Block::Paragraph { runs });
            let images = std::mem::take(&mut self.images).into_iter().map(|image| Block::Image { image, wide: None });
            let made: Vec<Block> = words.into_iter().chain(images).collect();
            if let Some(target) = self.target() {
                target.extend(made);
            }
        }
    }
    let mut diagram = false;
    let mut b = Builder { dir, from: from.to_owned(), blocks: Vec::new(), stack: Vec::new(), runs: Vec::new(), bold: 0, italic: 0, link: Vec::new(), heading: None, code: None, rows: None, row: Vec::new(), cell: String::new(), in_cell: false, images: Vec::new(), in_image: false };
    for event in Parser::new_ext(text, MARKDOWN) {
        match event {
            Event::Start(Tag::Paragraph) => b.runs.clear(),
            Event::End(TagEnd::Paragraph) => b.flush(),
            Event::Start(Tag::Heading { level, .. }) => {
                b.flush();
                b.heading = Some((level as usize, String::new()));
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some((level, text)) = b.heading.take()
                    && !text.trim().is_empty()
                    && let Some(target) = b.target()
                {
                    target.push(Block::Heading { level, text: text.trim().to_owned() });
                }
            }
            Event::Start(Tag::BlockQuote(kind)) => {
                b.flush();
                let title = kind.map(|kind| Block::Paragraph { runs: vec![Run { text: labels.alert(kind).to_owned(), bold: true, ..Run::default() }] });
                b.stack.push(Frame::Quote(title.into_iter().collect()));
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                if let Some(Frame::Quote(blocks)) = b.stack.pop()
                    && let Some(target) = b.target()
                {
                    target.push(Block::Quote { blocks });
                }
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                b.flush();
                diagram = is_diagram(&kind);
                b.code = Some(String::new());
            }
            Event::End(TagEnd::CodeBlock) => {
                let text = b.code.take().unwrap_or_default();
                let drawn = if diagram { draw(&text) } else { None };
                let drawn = drawn.and_then(|drawn| Some((crate::sch::wx_image::load_for_plot(&drawn.png)?, drawn.width)));
                if let Some((image, width)) = drawn {
                    let wide = (i64::from(width) * i64::from(INCH) / SCREEN_DPI) as i32;
                    if let Some(target) = b.target() {
                        target.push(Block::Image { image, wide: Some(wide) });
                    }
                } else if !text.trim().is_empty() {
                    if let Some(target) = b.target() {
                        target.push(Block::Code { text });
                    }
                }
            }
            Event::Start(Tag::List(start)) => {
                b.flush();
                b.stack.push(Frame::List(List { first: start, items: Vec::new(), tasks: Vec::new(), item: None, task: None }));
            }
            Event::End(TagEnd::List(_)) => {
                if let Some(Frame::List(mut list)) = b.stack.pop() {
                    if let Some(item) = list.item.take() {
                        list.items.push(item);
                        list.tasks.push(list.task.take());
                    }
                    if let Some(target) = b.target() {
                        target.push(Block::List { first: list.first, items: list.items, tasks: list.tasks });
                    }
                }
            }
            Event::Start(Tag::Item) => {
                if let Some(Frame::List(list)) = b.stack.last_mut()
                    && list.item.is_none()
                {
                    list.item = Some(Vec::new());
                }
            }
            Event::End(TagEnd::Item) => {
                b.flush();
                if let Some(Frame::List(list)) = b.stack.last_mut() {
                    if let Some(item) = list.item.take() {
                        list.items.push(item);
                        list.tasks.push(list.task.take());
                    }
                }
            }
            Event::TaskListMarker(checked) => {
                if let Some(Frame::List(list)) = b.stack.last_mut() {
                    list.task = Some(checked);
                }
            }
            Event::Rule => {
                if let Some(target) = b.target() {
                    target.push(Block::Rule);
                }
            }
            Event::Start(Tag::Emphasis) => b.italic += 1,
            Event::End(TagEnd::Emphasis) => b.italic = b.italic.saturating_sub(1),
            Event::Start(Tag::Strong) => b.bold += 1,
            Event::End(TagEnd::Strong) => b.bold = b.bold.saturating_sub(1),
            Event::Start(Tag::Link { dest_url, .. }) => b.link.push(book::resolve(&b.from, &dest_url)),
            Event::End(TagEnd::Link) => {
                b.link.pop();
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                b.in_image = true;
                if let Link::File(file) = book::resolve(&b.from, &dest_url) {
                    if let Some(image) = load_image(&book::page_path(b.dir, &file)) {
                        b.images.push(image);
                    }
                }
            }
            Event::End(TagEnd::Image) => b.in_image = false,
            Event::SoftBreak | Event::HardBreak => b.runs.push(Run { text: " ".into(), ..Run::default() }),
            Event::Text(words) => {
                if b.in_image {
                } else if let Some((_, text)) = b.heading.as_mut() {
                    text.push_str(&words);
                } else if let Some(made) = b.code.as_mut() {
                    made.push_str(&words);
                } else if b.rows.is_some() && b.in_cell {
                    b.cell.push_str(&words);
                } else if b.rows.is_none() {
                    b.runs.push(Run { text: words.to_string(), bold: b.bold > 0, italic: b.italic > 0, link: b.link.last().cloned() });
                }
            }
            Event::Code(words) => {
                if let Some((_, text)) = b.heading.as_mut() {
                    text.push_str(&words);
                } else if let Some(made) = b.code.as_mut() {
                    made.push_str(&words);
                } else if b.rows.is_some() && b.in_cell {
                    b.cell.push_str(&words);
                } else {
                    b.runs.push(Run { text: words.to_string(), bold: false, italic: false, link: b.link.last().cloned() });
                }
            }
            Event::Start(Tag::Table(_)) => {
                b.flush();
                b.rows = Some(Vec::new());
            }
            Event::End(TagEnd::Table) => {
                let rows = b.rows.take().unwrap_or_default();
                if !rows.is_empty() {
                    if let Some(target) = b.target() {
                        target.push(Block::Table { rows });
                    }
                }
            }
            Event::Start(Tag::TableHead) | Event::Start(Tag::TableRow) => b.row.clear(),
            Event::End(TagEnd::TableHead) | Event::End(TagEnd::TableRow) => {
                if let Some(rows) = b.rows.as_mut() {
                    rows.push(std::mem::take(&mut b.row));
                }
            }
            Event::Start(Tag::TableCell) => b.in_cell = true,
            Event::End(TagEnd::TableCell) => {
                b.in_cell = false;
                b.row.push(std::mem::take(&mut b.cell));
            }
            _ => {}
        }
    }
    b.blocks
}

fn load_image(path: &Path) -> Option<PlotImage> {
    let data = fs::read(path).ok()?;
    crate::sch::wx_image::load_for_plot(&data)
}

struct Laying<'a> {
    font: &'a Font,
    pages: &'a mut Vec<Page>,
    number: i32,
    y: i32,
    start: i32,
    title: String,
}

impl Laying<'_> {
    fn bottom(&self) -> i32 {
        PAGE_H - BOTTOM
    }

    fn page(&mut self) -> &mut Page {
        self.pages.last_mut().expect("a page is open")
    }

    fn turn(&mut self) {
        self.number += 1;
        let (number, start, title) = (self.number, self.start, self.title.clone());
        self.pages.push(Page { number, name: String::new(), parent: Some((start, title)), draws: Vec::new() });
        self.y = TOP;
    }

    fn room(&self, height: i32) -> bool {
        self.y + height <= self.bottom()
    }

    fn text(&mut self, x: i32, size: i32, lines: Vec<Vec<Piece>>) {
        for line in lines {
            if !self.room(size + MM) {
                self.turn();
            }
            let y = self.y;
            self.page().draws.push(Draw::Text { at: V2::new(x, y), size, pieces: line });
            self.y += pitch(size);
        }
    }
}

fn layout(chapter: &mut Chapter, font: &Font, number: i32, pages: &mut Vec<Page>) {
    chapter.start = number;
    pages.push(Page { number, name: chapter.title.clone(), parent: None, draws: Vec::new() });
    let mut laying = Laying { font, pages, number, y: TOP, start: number, title: chapter.title.clone() };
    place_blocks(&chapter.blocks, &mut laying, MARGIN);
}

fn place_blocks(blocks: &[Block], laying: &mut Laying, x: i32) {
    for block in blocks {
        match block {
            Block::Heading { level, text } => {
                let size = heading_size(*level);
                let column = COLUMN - (x - MARGIN);
                let lines = wrap(laying.font, &[Run { text: text.clone(), bold: true, ..Run::default() }], column, size);
                let height = lines.len() as i32 * pitch(size);
                if !laying.room(height + 8 * MM) {
                    laying.turn();
                } else if laying.y > TOP {
                    laying.y += if *level <= 2 { 6 * MM } else { 4 * MM };
                }
                laying.text(x, size, lines);
                laying.y += 2 * MM;
            }
            Block::Paragraph { runs } => {
                let column = COLUMN - (x - MARGIN);
                let lines = wrap(laying.font, runs, column, BODY);
                laying.text(x, BODY, lines);
                laying.y += 2 * MM;
            }
            Block::Code { text } => {
                let lines: Vec<&str> = text.lines().collect();
                let height = lines.len() as i32 * pitch(CODE) + 4 * MM;
                if !laying.room(height) {
                    laying.turn();
                }
                let top = laying.y;
                let size = V2::new(COLUMN - (x - MARGIN) + 4 * MM, height);
                laying.page().draws.push(Draw::Fill { at: V2::new(x - 2 * MM, top), size });
                let made: Vec<Vec<Piece>> = lines.into_iter().map(|line| vec![Piece { x: 0, w: 0, text: line.to_owned(), bold: false, italic: false, link: None }]).collect();
                laying.y += 2 * MM;
                laying.text(x, CODE, made);
                laying.y += 2 * MM;
            }
            Block::Rule => {
                if !laying.room(2 * MM) {
                    laying.turn();
                }
                let y = laying.y + MM;
                let from = V2::new(x, y);
                let to = V2::new(x + COLUMN - (x - MARGIN), y);
                laying.page().draws.push(Draw::Ink { from, to, width: MM / 4 });
                laying.y += 4 * MM;
            }
            Block::List { first, items, tasks } => {
                for (at, item) in items.iter().enumerate() {
                    let marker_x = x + MM;
                    let text_x = x + 6 * MM;
                    if !laying.room(BODY + MM) {
                        laying.turn();
                    }
                    let y = laying.y;
                    match (first, tasks.get(at).copied().flatten()) {
                        (None, None) => laying.page().draws.push(Draw::Dot { at: V2::new(marker_x + MM, y + BODY / 2 + MM / 2), r: MM / 2, filled: true }),
                        (Some(first), None) => {
                            let words = format!("{}.", first + at as u64);
                            laying.page().draws.push(Draw::Text { at: V2::new(marker_x, y), size: BODY, pieces: vec![Piece { x: 0, w: 0, text: words, bold: false, italic: false, link: None }] });
                        }
                        (_, Some(checked)) => laying.page().draws.push(Draw::Dot { at: V2::new(marker_x + MM, y + BODY / 2 + MM / 2), r: 4 * MM / 5, filled: checked }),
                    }
                    place_blocks(item, laying, text_x);
                }
                laying.y += 2 * MM;
            }
            Block::Quote { blocks } => {
                let bar = x - 3 * MM;
                let top = laying.y;
                let page = laying.pages.len();
                place_blocks(blocks, laying, x + 3 * MM);
                if page == laying.pages.len() {
                    let end = laying.y;
                    laying.page().draws.push(Draw::Ink { from: V2::new(bar, top), to: V2::new(bar, end), width: MM / 2 });
                }
                laying.y += 2 * MM;
            }
            Block::Table { rows } => table(rows, laying, x),
            Block::Image { image, wide } => {
                let wide = (COLUMN - (x - MARGIN)).min(wide.unwrap_or(150 * MM));
                let tall = if image.width > 0 { (i64::from(wide) * i64::from(image.height) / i64::from(image.width.max(1))) as i32 } else { 0 };
                if !laying.room(tall) {
                    laying.turn();
                }
                let tall = tall.min(laying.bottom() - laying.y).max(0);
                let at = V2::new(x, laying.y);
                laying.page().draws.push(Draw::Image { at, w: wide, h: tall, image: image.clone() });
                laying.y += tall + 3 * MM;
            }
        }
    }
}

fn table(rows: &[Vec<String>], laying: &mut Laying, x: i32) {
    let font = laying.font;
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    if columns == 0 {
        return;
    }
    let width = COLUMN - (x - MARGIN);
    let gap = MM / 2;
    let pad = 2 * MM;
    let mut widths: Vec<i32> = (0..columns).map(|at| rows.iter().map(|row| title_width(font, row.get(at).map_or("", |cell| cell), BODY)).max().unwrap_or(0) + 2 * pad).collect();
    let total: i32 = widths.iter().sum();
    if total > width {
        let shrink = f64::from(width - gap * (columns as i32 - 1)) / f64::from(total);
        for wide in widths.iter_mut() {
            *wide = (*wide as f64 * shrink) as i32;
        }
    }
    for (index, row) in rows.iter().enumerate() {
        let bold = index == 0;
        let mut cells: Vec<Vec<Vec<Piece>>> = Vec::new();
        for at in 0..columns {
            let cell = row.get(at).cloned().unwrap_or_default();
            cells.push(wrap(font, &[Run { text: cell, bold, ..Run::default() }], widths[at] - 2 * pad, BODY));
        }
        let tall = cells.iter().map(Vec::len).max().unwrap_or(1) as i32 * pitch(BODY) + pad;
        if !laying.room(tall) {
            laying.turn();
        }
        let top = laying.y;
        for (at, lines) in cells.iter().enumerate() {
            for (line_at, line) in lines.iter().enumerate() {
                let y = top + line_at as i32 * pitch(BODY) + pad / 2;
                let pieces: Vec<Piece> = line.iter().map(|piece| Piece { x: piece.x + pad, w: piece.w, text: piece.text.clone(), bold: piece.bold, italic: piece.italic, link: piece.link.clone() }).collect();
                laying.page().draws.push(Draw::Text { at: V2::new(x + (0..at).map(|step| widths[step] + gap).sum::<i32>(), y), size: BODY, pieces });
            }
        }
        let line_y = top + tall;
        laying.page().draws.push(Draw::Ink { from: V2::new(x, line_y), to: V2::new(x + width, line_y), width: MM / 4 });
        laying.y = top + tall;
    }
    laying.y += 3 * MM;
}
