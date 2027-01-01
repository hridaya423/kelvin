use std::collections::BTreeMap;

use pulldown_cmark::{Alignment, BlockQuoteKind};

use super::super::{Accent, Labels};
use super::face::Face;
use super::parse::{Block, Run};
use crate::font::layout::Placement;
use crate::font::{Angle, Glyph, TextStyle, get_font};
use crate::geom::V2;
use crate::plot::plotter::PlotImage;

pub(super) const WIDTH: f32 = 595.28;
pub(super) const HEIGHT: f32 = 841.89;
pub(super) const LEFT: f32 = 68.0;
pub(super) const COLUMN: f32 = WIDTH - 2.0 * LEFT;
pub(super) const TOP: f32 = 86.0;
pub(super) const BOTTOM: f32 = HEIGHT - 72.0;
const TALLEST_IMAGE: f32 = 380.0;
const PEN_UNITS: f32 = 10_000.0;
const PEN_SIZE: f32 = 0.72;
const ASCENT: f32 = 0.95;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shade(pub u8, pub u8, pub u8);

pub(super) const INK: Shade = Shade(28, 28, 31);
pub(super) const SOFT: Shade = Shade(104, 104, 112);
pub(super) const RULE: Shade = Shade(221, 221, 226);
pub(super) const WASH: Shade = Shade(246, 246, 248);

impl From<Accent> for Shade {
    fn from(Accent([red, green, blue]): Accent) -> Shade {
        Shade(red, green, blue)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Which {
    Text,
    Strong,
    Mono,
}

#[derive(Clone, Debug, PartialEq)]
pub(in super::super) enum Goal {
    Web(String),
    Place(String),
}

pub(super) enum Op {
    Text { x: f32, y: f32, size: f32, face: Which, shade: Shade, lean: bool, text: String },
    Fill { x: f32, y: f32, w: f32, h: f32, shade: Shade },
    Pen { points: Vec<(f32, f32)>, width: f32, shade: Shade },
    Image { image: usize, x: f32, y: f32, w: f32, h: f32 },
}

pub(super) struct Jump {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub goal: Goal,
}

#[derive(Default)]
pub(super) struct Page {
    pub chapter: String,
    pub under: Vec<Op>,
    pub over: Vec<Op>,
    pub links: Vec<Jump>,
}

#[derive(Clone, Copy)]
pub(super) struct Type {
    pub size: f32,
    pub lead: f32,
    pub shade: Shade,
    pub strong: bool,
}

pub(super) const BODY: Type = Type { size: 10.0, lead: 15.5, shade: INK, strong: false };
const CELL: Type = Type { size: 9.2, lead: 13.5, shade: INK, strong: false };
const HEAD_CELL: Type = Type { size: 8.6, lead: 13.0, shade: SOFT, strong: true };
const CAPTION: Type = Type { size: 8.6, lead: 12.5, shade: SOFT, strong: false };
const CODE: Type = Type { size: 8.6, lead: 12.8, shade: INK, strong: false };

struct Piece {
    x: f32,
    w: f32,
    run: Run,
}

struct Line {
    pieces: Vec<Piece>,
    w: f32,
}

pub(super) struct Flow<'a> {
    pub faces: &'a BTreeMap<Which, Face>,
    pub labels: &'a Labels,
    pub accent: Shade,
    pub pages: Vec<Page>,
    pub images: Vec<PlotImage>,
    pub places: BTreeMap<String, (usize, f32)>,
    pub y: f32,
    gap: f32,
    chapter: String,
}

fn heading(level: usize) -> (Type, f32, f32) {
    let of = |size: f32, lead: f32| Type { size, lead, shade: INK, strong: true };
    match level {
        1 => (of(19.0, 25.0), 26.0, 8.0),
        2 => (of(14.5, 20.0), 22.0, 6.0),
        3 => (of(11.6, 17.0), 16.0, 4.0),
        _ => (of(10.2, 15.5), 12.0, 3.0),
    }
}

fn tint(kind: BlockQuoteKind) -> (Shade, Shade) {
    match kind {
        BlockQuoteKind::Note => (Shade(52, 104, 178), Shade(240, 245, 252)),
        BlockQuoteKind::Tip => (Shade(38, 130, 78), Shade(239, 248, 242)),
        BlockQuoteKind::Important => (Shade(122, 78, 184), Shade(246, 242, 252)),
        BlockQuoteKind::Warning => (Shade(176, 112, 0), Shade(253, 247, 234)),
        BlockQuoteKind::Caution => (Shade(190, 48, 40), Shade(253, 241, 240)),
    }
}

fn plain(text: &str) -> Vec<Run> {
    vec![Run { text: text.to_owned(), ..Run::default() }]
}

impl<'a> Flow<'a> {
    pub fn new(faces: &'a BTreeMap<Which, Face>, labels: &'a Labels, accent: Shade) -> Flow<'a> {
        Flow { faces, labels, accent, pages: Vec::new(), images: Vec::new(), places: BTreeMap::new(), y: TOP, gap: 0.0, chapter: String::new() }
    }

    pub fn page(&mut self) -> &mut Page {
        if self.pages.is_empty() {
            self.pages.push(Page::default());
        }
        self.pages.last_mut().expect("a page is open")
    }

    pub fn turn(&mut self) {
        self.pages.push(Page { chapter: self.chapter.clone(), ..Page::default() });
        (self.y, self.gap) = (TOP, 0.0);
    }

    pub fn open(&mut self, chapter: &str, depth: usize) {
        self.chapter = chapter.to_owned();
        let share = if depth == 0 { 0.4 } else { 0.6 };
        if self.pages.is_empty() || self.y > TOP + share * (BOTTOM - TOP) {
            self.turn();
        } else if depth == 0 {
            let y = self.y + 28.0;
            self.page().over.push(Op::Fill { x: LEFT, y, w: COLUMN, h: 0.6, shade: RULE });
            self.y = y;
            self.space(30.0);
        } else {
            self.space(34.0);
        }
    }

    pub fn space(&mut self, gap: f32) {
        self.gap = self.gap.max(gap);
    }

    pub fn room(&mut self, height: f32) {
        if self.y > TOP && self.y + self.gap + height > BOTTOM {
            self.turn();
        } else if self.y > TOP {
            self.y += self.gap;
        }
        self.gap = 0.0;
    }

    pub fn place(&mut self, name: String) {
        let at = (self.pages.len().saturating_sub(1), self.y);
        self.places.insert(name, at);
    }

    fn face_of(run: &Run, style: Type) -> Which {
        if run.code { Which::Mono } else if run.strong || style.strong { Which::Strong } else { Which::Text }
    }

    fn size_of(run: &Run, style: Type) -> f32 {
        if run.code { style.size * 0.92 } else { style.size }
    }

    fn pen_width(text: &str, size: f32) -> f32 {
        let side = (size * PEN_SIZE * PEN_UNITS) as i32;
        let placement = Placement { size: V2::new(side, side), angle: Angle::ZERO, mirror: false, origin: V2::ZERO };
        get_font("", false, false, &[]).get_text_as_glyphs(None, text, &placement, V2::ZERO, TextStyle(0)).next.x as f32 / PEN_UNITS
    }

    pub fn width(&self, text: &str, run: &Run, style: Type) -> f32 {
        let size = Self::size_of(run, style);
        match self.faces.get(&Self::face_of(run, style)) {
            Some(face) if face.has(text) => face.width(text, size),
            _ => Self::pen_width(text, size),
        }
    }

    fn broken(&self, word: &str, run: &Run, style: Type, limit: f32) -> Vec<String> {
        let mut parts = vec![String::new()];
        for c in word.chars() {
            let last = parts.last_mut().expect("one part");
            last.push(c);
            if last.chars().count() > 1 && self.width(last, run, style) > limit {
                last.pop();
                let joint = last.rfind(['_', '-', '/']).map_or(last.len(), |at| at + 1);
                let mut rest = last.split_off(joint);
                rest.push(c);
                parts.push(rest);
            }
        }
        parts
    }

    fn lines(&self, runs: &[Run], style: Type, limit: f32) -> Vec<Line> {
        let mut words: Vec<(bool, Vec<(Run, f32)>)> = Vec::new();
        let (mut glued, mut breaks) = (false, Vec::new());
        for run in runs {
            if run.text == "\n" {
                breaks.push(words.len());
                glued = false;
                continue;
            }
            for part in run.text.split_inclusive([' ', '\n', '\t']) {
                let word = part.trim_end();
                if !word.is_empty() {
                    let pieces = if self.width(word, run, style) > limit { self.broken(word, run, style, limit) } else { vec![word.to_owned()] };
                    for (at, piece) in pieces.into_iter().enumerate() {
                        let w = self.width(&piece, run, style);
                        let held = (Run { text: piece, ..run.clone() }, w);
                        match words.last_mut().filter(|_| glued && at == 0) {
                            Some((_, word)) => word.push(held),
                            None => words.push((at == 0, vec![held])),
                        }
                    }
                }
                glued = part.len() == word.len() && (glued || !word.is_empty());
            }
        }
        let space = self.width("a a", &Run::default(), style) - self.width("aa", &Run::default(), style);
        let mut lines = vec![Line { pieces: Vec::new(), w: 0.0 }];
        for (at, (spaced, word)) in words.into_iter().enumerate() {
            let wide: f32 = word.iter().map(|(_, w)| w).sum();
            let line = lines.last_mut().expect("one line");
            let lead = if line.pieces.is_empty() || !spaced { 0.0 } else { space };
            if !line.pieces.is_empty() && line.w + lead + wide > limit + 0.01 || breaks.contains(&at) {
                lines.push(Line { pieces: Vec::new(), w: 0.0 });
            }
            let line = lines.last_mut().expect("one line");
            let mut x = line.w + if line.pieces.is_empty() { 0.0 } else { lead };
            for (nth, (run, w)) in word.into_iter().enumerate() {
                let known = |run: &Run| self.faces.get(&Self::face_of(run, style)).is_some_and(|face| face.has(&run.text));
                let same = |held: &Run| known(held) == known(&run) && Run { text: String::new(), ..held.clone() } == Run { text: String::new(), ..run.clone() };
                match line.pieces.last_mut().filter(|held| same(&held.run) && nth == 0 && lead > 0.0) {
                    Some(held) => {
                        held.run.text.push(' ');
                        held.run.text.push_str(&run.text);
                        held.w = x + w - held.x;
                    }
                    None => line.pieces.push(Piece { x, w, run }),
                }
                x += w;
            }
            line.w = x;
        }
        lines
    }

    pub fn write(&mut self, text: &str, run: &Run, style: Type, x: f32, baseline: f32) {
        let (face, size) = (Self::face_of(run, style), Self::size_of(run, style));
        let shade = if run.link.is_some() { self.accent } else { style.shade };
        if self.faces.get(&face).is_some_and(|face| face.has(text)) {
            self.page().over.push(Op::Text { x, y: baseline, size, face, shade, lean: run.lean, text: text.to_owned() });
            return;
        }
        let side = (size * PEN_SIZE * PEN_UNITS) as i32;
        let placement = Placement { size: V2::new(side, side), angle: Angle::ZERO, mirror: false, origin: V2::ZERO };
        let mut glyphs = Vec::new();
        get_font("", false, false, &[]).get_text_as_glyphs(Some(&mut glyphs), text, &placement, V2::ZERO, TextStyle(0));
        let strokes = glyphs.into_iter().filter_map(|glyph| if let Glyph::Stroke(glyph) = glyph { Some(glyph.strokes) } else { None }).flatten();
        for stroke in strokes {
            let points = stroke.iter().map(|point| (x + point.x as f32 / PEN_UNITS, baseline + point.y as f32 / PEN_UNITS)).collect();
            self.page().over.push(Op::Pen { points, width: size * if style.strong { 0.11 } else { 0.075 }, shade });
        }
    }

    fn put(&mut self, line: Line, style: Type, x: f32) {
        let baseline = self.y + (style.lead - style.size * 1.2) / 2.0 + style.size * ASCENT;
        for Piece { x: at, w, run } in line.pieces {
            let left = x + at;
            if run.code {
                self.page().under.push(Op::Fill { x: left - 1.5, y: baseline - style.size * 0.86, w: w + 3.0, h: style.size * 1.16, shade: Shade(238, 238, 241) });
            }
            self.write(&run.text, &run, style, left, baseline);
            if run.struck {
                let y = baseline - style.size * 0.28;
                self.page().over.push(Op::Pen { points: vec![(left, y), (left + w, y)], width: 0.6, shade: style.shade });
            }
            if let Some(goal) = run.link {
                let (y, h) = (self.y, style.lead);
                self.page().links.push(Jump { x: left, y, w, h, goal });
            }
        }
        self.y += style.lead;
    }

    pub fn text(&mut self, runs: &[Run], style: Type, x: f32, limit: f32) {
        for line in self.lines(runs, style, limit) {
            self.room(style.lead);
            self.put(line, style, x);
        }
    }

    pub fn title(&mut self, number: &str, title: &str, style: Type) {
        let run = Run::default();
        let indent = if number.is_empty() { 0.0 } else { self.width(number, &run, style) + style.size * 0.55 };
        self.room(style.lead);
        let baseline = self.y + (style.lead - style.size * 1.2) / 2.0 + style.size * ASCENT;
        self.write(number, &run, Type { shade: self.accent, ..style }, LEFT, baseline);
        self.text(&plain(title), style, LEFT + indent, COLUMN - indent);
    }

    fn behind(&mut self, from: (usize, f32), x: f32, w: f32, shade: Shade) {
        let last = self.pages.len() - 1;
        let end = self.y;
        for at in from.0..=last {
            let top = if at == from.0 { from.1 } else { TOP - 4.0 };
            let bottom = if at == last { end } else { BOTTOM + 2.0 };
            if bottom > top {
                self.pages[at].under.insert(0, Op::Fill { x, y: top, w, h: bottom - top, shade });
            }
        }
    }

    pub fn blocks(&mut self, blocks: &[Block], style: Type, x: f32, limit: f32, page: Option<&str>) {
        for (at, block) in blocks.iter().enumerate() {
            self.block(block, &blocks[at + 1..], style, x, limit, page);
        }
    }

    fn opening(blocks: &[Block], limit: f32) -> f32 {
        match blocks.first() {
            Some(Block::Heading { level, .. }) => {
                let (kind, before, after) = heading(*level);
                before.max(after) + kind.lead + Self::opening(&blocks[1..], limit)
            }
            Some(Block::Image { image, wide, caption }) => 12.0 + Self::image_size(image, *wide, limit).1 + Self::caption_room(caption),
            Some(Block::Table { .. } | Block::Code { .. } | Block::Quote { .. }) => 80.0,
            _ => 44.0,
        }
    }

    fn image_size(image: &PlotImage, wide: f32, limit: f32) -> (f32, f32) {
        let ratio = image.height as f32 / image.width as f32;
        let w = wide.min(limit).min(TALLEST_IMAGE / ratio);
        (w, w * ratio)
    }

    fn caption_room(caption: &str) -> f32 {
        if caption.is_empty() { 0.0 } else { CAPTION.lead + 6.0 }
    }

    fn block(&mut self, block: &Block, after: &[Block], style: Type, x: f32, limit: f32, page: Option<&str>) {
        match block {
            Block::Heading { level, runs, anchor } => {
                let (kind, before, below) = heading(*level);
                self.space(before);
                self.room(kind.lead + Self::opening(after, limit));
                if let (Some(page), Some(anchor)) = (page, anchor) {
                    self.place(format!("{page}#{anchor}"));
                }
                self.text(runs, kind, x, limit);
                self.space(below);
            }
            Block::Paragraph { runs } => {
                self.text(runs, style, x, limit);
                self.space(8.0);
            }
            Block::Code { text } => self.code(text, x, limit),
            Block::Rule => {
                self.space(14.0);
                self.room(1.0);
                let y = self.y;
                self.page().over.push(Op::Fill { x, y, w: limit, h: 0.6, shade: RULE });
                self.y += 1.0;
                self.space(14.0);
            }
            Block::List { first, items } => {
                let tight = items.iter().all(|(_, blocks)| blocks.len() <= 1);
                for (at, (task, blocks)) in items.iter().enumerate() {
                    self.room(style.lead);
                    let baseline = self.y + (style.lead - style.size * 1.2) / 2.0 + style.size * ASCENT;
                    let indent = if first.is_some() { 20.0 } else { 15.0 };
                    match (task, first) {
                        (Some(done), _) => self.tick(*done, x, baseline),
                        (None, Some(first)) => {
                            let number = format!("{}.", first + at as u64);
                            let run = Run::default();
                            let w = self.width(&number, &run, style);
                            self.write(&number, &run, Type { shade: SOFT, ..style }, x + 15.0 - w, baseline);
                        }
                        (None, None) => self.page().over.push(Op::Pen { points: vec![(x + 4.5, baseline - style.size * 0.33); 2], width: 3.2, shade: SOFT }),
                    }
                    self.blocks(blocks, style, x + indent, limit - indent, None);
                    self.gap = if tight { 2.5 } else { 7.0 };
                }
                self.space(9.0);
            }
            Block::Quote { kind, blocks } => self.quote(*kind, blocks, style, x, limit),
            Block::Table { aligns, rows } => self.table(aligns, rows, x, limit),
            Block::Image { image, wide, caption } => {
                let (w, h) = Self::image_size(image, *wide, limit);
                self.space(12.0);
                self.room(h + Self::caption_room(caption));
                let (at, y) = (self.images.len(), self.y);
                self.images.push(image.clone());
                self.page().over.push(Op::Image { image: at, x: x + (limit - w) / 2.0, y, w, h });
                self.y += h;
                if !caption.is_empty() {
                    self.y += 6.0;
                    for line in self.lines(&plain(caption), CAPTION, limit) {
                        let left = x + (limit - line.w) / 2.0;
                        self.room(CAPTION.lead);
                        self.put(line, CAPTION, left);
                    }
                }
                self.space(14.0);
            }
        }
    }

    fn tick(&mut self, done: bool, x: f32, baseline: f32) {
        let (left, top, side) = (x + 0.5, baseline - 7.8, 8.4);
        let accent = self.accent;
        let page = self.page();
        if done {
            page.over.push(Op::Fill { x: left, y: top, w: side, h: side, shade: accent });
            page.over.push(Op::Pen { points: vec![(left + 2.0, top + 4.4), (left + 3.7, top + 6.1), (left + 6.5, top + 2.5)], width: 1.1, shade: Shade(255, 255, 255) });
        } else {
            page.over.push(Op::Pen { points: vec![(left, top), (left + side, top), (left + side, top + side), (left, top + side), (left, top)], width: 0.8, shade: SOFT });
        }
    }

    fn code(&mut self, text: &str, x: f32, limit: f32) {
        const PAD: f32 = 10.0;
        let run = Run { code: true, ..Run::default() };
        let lines: Vec<String> = text.trim_end().lines().flat_map(|line| {
            let line = line.replace('\t', "    ");
            if line.is_empty() { vec![line] } else { self.broken(&line, &run, CODE, limit - 2.0 * PAD) }
        }).collect();
        self.space(10.0);
        self.room(2.0 * PAD + CODE.lead * lines.len().min(3) as f32);
        let from = (self.pages.len() - 1, self.y);
        self.y += PAD;
        for line in lines {
            self.room(CODE.lead);
            let baseline = self.y + CODE.size;
            self.write(&line, &run, CODE, x + PAD, baseline);
            self.y += CODE.lead;
        }
        self.y += PAD - 2.0;
        self.behind(from, x, limit, WASH);
        self.space(12.0);
    }

    fn quote(&mut self, kind: Option<BlockQuoteKind>, blocks: &[Block], style: Type, x: f32, limit: f32) {
        self.space(10.0);
        self.room(2.0 * style.lead + 12.0);
        let from = (self.pages.len() - 1, self.y);
        let Some(kind) = kind else {
            self.blocks(blocks, Type { shade: SOFT, ..style }, x + 14.0, limit - 14.0, None);
            self.behind(from, x, 2.0, RULE);
            self.gap = 12.0;
            return;
        };
        let (ink, wash) = tint(kind);
        self.y += 9.0;
        let title = self.labels.alert(kind).to_owned();
        self.text(&plain(&title), Type { shade: ink, strong: true, size: 9.4, lead: 15.0 }, x + 15.0, limit - 27.0);
        self.blocks(blocks, style, x + 15.0, limit - 27.0, None);
        self.gap = 0.0;
        self.y += 9.0;
        self.behind(from, x, 3.0, ink);
        self.behind(from, x, limit, wash);
        self.space(13.0);
    }

    fn table(&mut self, aligns: &[Alignment], rows: &[Vec<Vec<Run>>], x: f32, limit: f32) {
        const PAD: f32 = 8.0;
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        if columns == 0 {
            return;
        }
        let style = |row: usize| if row == 0 { HEAD_CELL } else { CELL };
        let (mut least, mut natural) = (vec![2.0 * PAD; columns], vec![2.0 * PAD; columns]);
        for (at, row) in rows.iter().enumerate() {
            for (column, runs) in row.iter().enumerate() {
                let whole = self.lines(runs, style(at), f32::INFINITY).iter().map(|line| line.w).fold(0.0, f32::max);
                let words = runs.iter().flat_map(|run| run.text.split_whitespace().map(move |word| (run, word)));
                let word = words.map(|(run, word)| self.width(word, run, style(at))).fold(0.0, f32::max);
                natural[column] = natural[column].max(whole + 2.0 * PAD + 0.5);
                least[column] = least[column].max(word + 2.0 * PAD + 0.5);
            }
        }
        let (whole, tight): (f32, f32) = (natural.iter().sum(), least.iter().sum());
        let widths: Vec<f32> = if whole <= limit {
            natural.iter().map(|w| w * limit / whole).collect()
        } else if tight <= limit {
            let spare = (limit - tight) / (whole - tight).max(1.0);
            natural.iter().zip(&least).map(|(natural, least)| least + (natural - least) * spare).collect()
        } else {
            least.iter().map(|w| w * limit / tight).collect()
        };
        self.space(10.0);
        for at in 0..rows.len() {
            let before = self.pages.len();
            let height = self.row_height(&rows[at], style(at), &widths, PAD);
            self.room(if at == 0 { height + 30.0 } else { height });
            if at > 0 && self.pages.len() > before {
                self.table_row(&rows[0], HEAD_CELL, aligns, &widths, x, PAD);
            }
            self.table_row(&rows[at], style(at), aligns, &widths, x, PAD);
        }
        self.space(14.0);
    }

    fn row_height(&self, row: &[Vec<Run>], style: Type, widths: &[f32], pad: f32) -> f32 {
        let lines = row.iter().zip(widths).map(|(runs, w)| self.lines(runs, style, w - 2.0 * pad).len()).max().unwrap_or(1);
        lines as f32 * style.lead + 10.0
    }

    fn table_row(&mut self, row: &[Vec<Run>], style: Type, aligns: &[Alignment], widths: &[f32], x: f32, pad: f32) {
        let (top, height) = (self.y, self.row_height(row, style, widths, pad));
        let mut left = x;
        for (column, w) in widths.iter().enumerate() {
            if let Some(runs) = row.get(column) {
                self.y = top + 5.0;
                for line in self.lines(runs, style, w - 2.0 * pad) {
                    let free = w - 2.0 * pad - line.w;
                    let shift = match aligns.get(column) {
                        Some(Alignment::Right) => free,
                        Some(Alignment::Center) => free / 2.0,
                        _ => 0.0,
                    };
                    self.put(line, style, left + pad + shift);
                }
            }
            left += w;
        }
        self.y = top + height;
        let (y, head) = (self.y, style.strong);
        self.page().over.push(Op::Fill { x, y, w: left - x, h: if head { 1.0 } else { 0.5 }, shade: if head { SOFT } else { RULE } });
        self.y += 1.0;
    }

    pub fn picture(&mut self, image: PlotImage, x: f32, y: f32, w: f32, h: f32) {
        let at = self.images.len();
        self.images.push(image);
        self.page().over.push(Op::Image { image: at, x, y, w, h });
    }
}
