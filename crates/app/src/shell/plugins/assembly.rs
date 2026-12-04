use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use kelvin_engine::fab::ibom::{Line, Placed, lines};
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::item_bbox::footprint_bbox;
use rune::{Color, Cursor, El, Key, KeyEvent, LineCap, ScrollSpec, Shape, TextEdit, Tx, canvas, col, el, icon, row, spacer, text, text_input};
use rune_kit::glyphs;
use serde_json::{Value, json};

use super::super::chrome::{self, Weight, surface};
use super::super::tools::{editor, screen};
use super::super::{State, View, inspector};
use crate::theme::{Colors, motion, radius, space, text as ty};

const SEARCH: &str = "assembly-search";
const CHIPS_SHOWN: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Facing {
    Both,
    Front,
    Back,
}

impl Facing {
    fn shows(self, placed: &Placed) -> bool {
        match self {
            Facing::Both => true,
            Facing::Front => !placed.back,
            Facing::Back => placed.back,
        }
    }
}

pub struct Assembly {
    board: PathBuf,
    revision: u64,
    pub lines: Vec<Line>,
    pub query: TextEdit,
    pub facing: Facing,
    pub placed: BTreeSet<String>,
    pub chosen: usize,
    only: Option<String>,
    flipped_before: bool,
    unsaved: Option<String>,
}

fn record(board: &Path) -> Option<PathBuf> {
    (!board.as_os_str().is_empty()).then(|| board.with_extension("assembly.json"))
}

fn recorded(board: &Path) -> BTreeSet<String> {
    let found = record(board).and_then(|path| std::fs::read(path).ok()).and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    found.as_ref().and_then(|value| value["placed"].as_array()).map(|list| list.iter().filter_map(Value::as_str).map(String::from).collect()).unwrap_or_default()
}

impl Assembly {
    fn refs<'a>(&self, line: &'a Line) -> impl Iterator<Item = &'a Placed> + use<'a> {
        let facing = self.facing;
        line.placed.iter().filter(move |placed| facing.shows(placed))
    }

    fn matches(&self, line: &Line) -> bool {
        let typed = self.query.text.trim().to_lowercase();
        let holds = |text: &str| text.to_lowercase().contains(&typed);
        self.refs(line).next().is_some() && (typed.is_empty() || [&line.value, &line.footprint, &line.mpn, &line.lcsc].iter().any(|text| holds(text)) || self.refs(line).any(|placed| holds(&placed.reference)))
    }

    pub fn visible(&self) -> Vec<usize> {
        let typed = self.query.text.trim();
        let mut found: Vec<usize> = (0..self.lines.len()).filter(|&at| self.matches(&self.lines[at])).collect();
        found.sort_by_key(|&at| (self.lines[at].dnp, !self.refs(&self.lines[at]).any(|placed| placed.reference.eq_ignore_ascii_case(typed))));
        found
    }

    fn done(&self, line: &Line) -> (usize, usize) {
        let all = self.refs(line).count();
        (self.refs(line).filter(|placed| self.placed.contains(&placed.reference)).count(), all)
    }

    pub fn progress(&self) -> (usize, usize) {
        let counted = self.lines.iter().filter(|line| !line.dnp).map(|line| self.done(line)).filter(|(_, all)| *all > 0);
        counted.fold((0, 0), |(done, total), (placed, all)| (done + usize::from(placed == all), total + 1))
    }

    fn focus(&self) -> Vec<&Placed> {
        let Some(line) = self.lines.get(self.chosen) else { return Vec::new() };
        self.refs(line).filter(|placed| self.only.as_ref().is_none_or(|only| *only == placed.reference)).collect()
    }

    fn save(&mut self) {
        let Some(path) = record(&self.board) else { return };
        let text = format!("{}\n", json!({ "placed": self.placed }));
        self.unsaved = kelvin_engine::atomic_file::write(&path, text.as_bytes()).err().map(|error| format!("{}: {error}", path.display()));
    }

    fn mark(&mut self, references: &[String]) {
        let all = references.iter().all(|reference| self.placed.contains(reference));
        for reference in references {
            if all {
                self.placed.remove(reference);
            } else {
                self.placed.insert(reference.clone());
            }
        }
        self.save();
    }
}

fn row_key(at: usize) -> String {
    format!("assembly-line{at}")
}

impl State {
    pub fn open_assembly(&mut self, tx: &mut Tx) {
        self.show_assembly();
        tx.focus_when_shown(SEARCH, true);
    }

    pub(super) fn show_assembly(&mut self) {
        self.close_plugin();
        self.set_view(View::Board);
        let Some(engine) = self.engine.as_ref() else { return };
        let Some((path, board)) = engine.design().board.as_ref() else {
            self.toast("No board", "The assembly view reads the board of the project.", false);
            return;
        };
        let assembly = Assembly {
            board: path.clone(),
            revision: engine.revision(),
            lines: lines(board, path),
            query: TextEdit::new(""),
            facing: Facing::Both,
            placed: recorded(path),
            chosen: usize::MAX,
            only: None,
            flipped_before: self.appearance.flipped,
            unsaved: None,
        };
        self.native.assembly = Some(assembly);
        self.ui.panels = true;
    }

    pub fn close_assembly(&mut self) {
        let Some(assembly) = self.native.assembly.take() else { return };
        if self.appearance.flipped != assembly.flipped_before {
            self.flip_board();
        }
        self.set_selection(HashSet::new());
    }

    pub(super) fn reread_assembly(&mut self) -> bool {
        let Some(engine) = self.engine.as_ref() else { return false };
        let Some((path, board)) = engine.design().board.as_ref() else { return false };
        let revision = engine.revision();
        let Some(assembly) = self.native.assembly.as_mut().filter(|assembly| assembly.revision != revision) else { return false };
        assembly.revision = revision;
        assembly.lines = lines(board, path);
        assembly.chosen = usize::MAX;
        true
    }

    pub fn choose_line(&mut self, at: usize, only: Option<String>) {
        let Some(assembly) = self.native.assembly.as_mut() else { return };
        assembly.chosen = at;
        assembly.only = only;
        let found: Vec<Kiid> = assembly.focus().iter().map(|placed| placed.footprint).collect();
        let area = self.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).and_then(|(_, board)| {
            let boxes = board.footprints.iter().filter(|footprint| found.contains(&footprint.uuid)).filter_map(|footprint| footprint_bbox(board, footprint, false));
            boxes.reduce(|mut all, next| {
                all.merge(&next);
                all
            })
        });
        self.set_selection(found.into_iter().collect());
        let Some(area) = area else { return };
        let reach = (area.width().max(area.height()) / 2).clamp(6_000_000, 60_000_000) as i32;
        let area = area.inflated_by(reach);
        let ends = [area.origin(), area.end()].map(|corner| editor(self).mirror(self, corner));
        self.zoom_to_area(V2::new(ends[0].x.min(ends[1].x), ends[0].y), V2::new(ends[0].x.max(ends[1].x), ends[1].y));
    }

    pub fn mark_line(&mut self, at: usize) {
        let Some(assembly) = self.native.assembly.as_mut() else { return };
        let Some(line) = assembly.lines.get(at) else { return };
        let only = assembly.only.clone().filter(|_| assembly.chosen == at);
        let references: Vec<String> = assembly.refs(line).map(|placed| placed.reference.clone()).filter(|reference| only.as_ref().is_none_or(|only| only == reference)).collect();
        assembly.mark(&references);
    }

    fn mark_reference(&mut self, reference: String) {
        if let Some(assembly) = self.native.assembly.as_mut() {
            assembly.mark(&[reference]);
        }
    }

    pub fn face_assembly(&mut self, facing: Facing) {
        let Some(assembly) = self.native.assembly.as_mut() else { return };
        assembly.facing = facing;
        let flipped = match facing {
            Facing::Back => true,
            Facing::Front => false,
            Facing::Both => assembly.flipped_before,
        };
        let chosen = assembly.chosen;
        if self.appearance.flipped != flipped {
            self.flip_board();
        }
        if chosen != usize::MAX {
            self.choose_line(chosen, None);
        }
    }

    fn step_line(&mut self, forward: bool, tx: &mut Tx) {
        let Some(assembly) = self.native.assembly.as_ref() else { return };
        let visible = assembly.visible();
        if visible.is_empty() {
            return;
        }
        let next = match visible.iter().position(|&at| at == assembly.chosen) {
            Some(now) if forward => (now + 1).min(visible.len() - 1),
            Some(now) => now.saturating_sub(1),
            None => 0,
        };
        self.choose_line(visible[next], None);
        tx.scroll_into_view(row_key(visible[next]));
    }

    pub(super) fn typed(&mut self) {
        let Some(assembly) = self.native.assembly.as_ref() else { return };
        let typed = assembly.query.text.trim().to_string();
        let Some(&first) = assembly.visible().first().filter(|_| !typed.is_empty()) else { return };
        let exact = assembly.refs(&assembly.lines[first]).find(|placed| placed.reference.eq_ignore_ascii_case(&typed)).map(|placed| placed.reference.clone());
        if let Some(exact) = exact {
            self.choose_line(first, Some(exact));
        }
    }
}

fn search_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match ev.key {
        Key::Down => s.step_line(true, tx),
        Key::Up => s.step_line(false, tx),
        Key::Enter => {
            let Some(assembly) = s.native.assembly.as_ref() else { return false };
            let visible = assembly.visible();
            let at = if visible.contains(&assembly.chosen) { Some(assembly.chosen) } else { visible.first().copied() };
            let Some(at) = at else { return true };
            if assembly.chosen != at {
                s.choose_line(at, None);
            }
            s.mark_line(at);
        }
        Key::Escape => {
            let Some(assembly) = s.native.assembly.as_mut() else { return false };
            if assembly.query.text.is_empty() {
                s.close_assembly();
                tx.focus("canvas0", false);
            } else {
                assembly.query = TextEdit::new("");
            }
        }
        _ => return false,
    }
    true
}

fn tick(key: String, state: (usize, usize), label: String, c: &Colors) -> El {
    let (done, all) = state;
    let full = done == all && all > 0;
    let mark = if full {
        Some(icon(&glyphs::CHECK).size(11.0).color(c.primary_ink))
    } else {
        (done > 0).then(|| el().w(7.0).h(1.5).fill(c.ink))
    };
    row()
        .key(key)
        .size(22.0, 22.0)
        .shrink_0()
        .items_center()
        .justify_center()
        .radius(radius::TIP)
        .cursor(Cursor::Pointer)
        .hover(c.hover)
        .press(c.pressed)
        .focusable(true)
        .role("checkbox")
        .label(format!("{label}: {}", if full { "placed" } else if done > 0 { "partly placed" } else { "not placed" }))
        .child(row().size(14.0, 14.0).items_center().justify_center().radius(3.0).fill(if full { c.primary } else { c.well }).border(1.0, if full { c.primary } else { c.ink_muted.alpha(0.5) }).children(mark))
}

fn listed(line: &Line, assembly: &Assembly) -> String {
    let refs: Vec<&str> = assembly.refs(line).map(|placed| placed.reference.as_str()).collect();
    refs.join(", ")
}

fn chips(at: usize, line: &Line, assembly: &Assembly, c: &Colors) -> El {
    let found: Vec<&Placed> = assembly.refs(line).collect();
    let more = found.len().saturating_sub(CHIPS_SHOWN);
    let chips = found.into_iter().take(CHIPS_SHOWN).map(|placed| {
        let done = assembly.placed.contains(&placed.reference);
        let focused = assembly.only.as_deref() == Some(placed.reference.as_str());
        let reference = placed.reference.clone();
        let ticked = placed.reference.clone();
        row()
            .key(format!("assembly-ref-{}", placed.reference))
            .h(22.0)
            .px(6.0)
            .gap(4.0)
            .items_center()
            .radius(radius::TIP)
            .fill(if focused { c.active } else { c.well })
            .hover(c.hover)
            .press(c.pressed)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .role("button")
            .label(format!("{}{}", placed.reference, if done { ", placed" } else { "" }))
            .help(if focused { "Press again to tick it" } else { "Show it on the board" })
            .on_press(move |s: &mut State| {
                let shown = s.native.assembly.as_ref().is_some_and(|assembly| assembly.only.as_deref() == Some(reference.as_str()));
                if shown { s.mark_reference(ticked.clone()) } else { s.choose_line(at, Some(reference.clone())) }
            })
            .children(done.then(|| icon(&glyphs::CHECK).size(10.0).color(c.ink_muted)))
            .child(text(placed.reference.clone()).font(ty::MONO).color(if done { c.ink_muted } else { c.ink }))
    });
    row().pl(30.0).pb(6.0).gap(4.0).flex_wrap().children(chips).children((more > 0).then(|| row().h(22.0).items_center().child(text(format!("and {more} more: search a reference")).font(ty::LABEL).color(c.ink_muted))))
}

fn line_row(at: usize, assembly: &Assembly, c: &Colors) -> El {
    let line = &assembly.lines[at];
    let chosen = assembly.chosen == at;
    let (done, all) = assembly.done(line);
    let finished = done == all;
    let value = if line.value.is_empty() { "No value".to_string() } else { line.value.clone() };
    let ink = if finished || line.dnp { c.ink_muted } else { c.ink };
    let tag = line.dnp.then(|| text("DNP").font(ty::MICRO).color(c.warning));
    let head = row()
        .gap(8.0)
        .items_center()
        .child(tick(format!("assembly-tick{at}"), (done, all), value.clone(), c).on_press(move |s: &mut State| s.mark_line(at)))
        .child(
            col().min_w(0.0)
                .grow(1.0)
                .child(row().gap(6.0).items_center().child(text(value.clone()).font(ty::BODY_MEDIUM).color(ink).truncate()).children(tag).child(spacer()).child(text(format!("\u{d7}{all}")).font(ty::FIGURE).color(c.ink_muted).shrink_0()))
                .child(text(listed(line, assembly)).font(ty::MONO).color(c.ink_muted).truncate())
                .child(text(line.footprint.clone()).font(ty::LABEL).color(c.ink_muted).truncate().help_when_truncated(line.footprint.clone())),
        );
    col()
        .key(row_key(at))
        .px(4.0)
        .radius(radius::ROW)
        .fill(if chosen { c.accent_wash } else { Color::TRANSPARENT })
        .child(
            head.py(4.0)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(format!("{value}, {all} parts, {done} placed"))
                .on_press(move |s: &mut State| s.choose_line(at, None)),
        )
        .children(chosen.then(|| chips(at, line, assembly, c)))
}

fn facing(assembly: &Assembly, c: &Colors) -> El {
    let choices = [(Facing::Both, "Both sides"), (Facing::Front, "Front"), (Facing::Back, "Back")];
    row().key("assembly-facing").gap(2.0).role("radiogroup").label("Side").children(choices.into_iter().map(|(side, words)| {
        let on = assembly.facing == side;
        row()
            .key(format!("assembly-facing-{words}"))
            .h(22.0)
            .px(8.0)
            .items_center()
            .radius(radius::TIP)
            .fill(if on { c.active } else { Color::TRANSPARENT })
            .hover(c.hover)
            .press(c.pressed)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .role("radio")
            .label(format!("{words}{}", if on { ", chosen" } else { "" }))
            .on_press(move |s: &mut State| s.face_assembly(side))
            .child(text(words).font(ty::LABEL).color(if on { c.ink } else { c.ink_muted }))
    }))
}

pub(super) fn view(s: &State) -> Option<El> {
    let assembly = s.native.assembly.as_ref()?;
    let c = &s.theme.c;
    let (done, total) = assembly.progress();
    let head = row()
        .h(space::CONTROL + 8.0)
        .pl(12.0)
        .pr(4.0)
        .gap(8.0)
        .items_center()
        .child(col().min_w(0.0).shrink().child(text("Assembly").font(ty::BODY_STRONG).color(c.ink)).child(text(format!("{done} of {total} lines placed")).font(ty::FIGURE).color(c.ink_muted)))
        .child(spacer())
        .child(chrome::icon_button(c, "assembly-close".into(), &glyphs::CLOSE, space::ROW_H, false).focusable(true).role("button").label("Close the assembly view").help("Close").on_press(|s: &mut State| s.close_assembly()));
    let share = if total == 0 { 0.0 } else { done as f32 / total as f32 };
    let bar = row().mx(12.0).h(3.0).radius(1.5).fill(c.well).child(el().h(3.0).radius(1.5).fill(c.accent).w((inspector::WIDTH - 24.0) * share));
    let search = row().px(8.0).pt(8.0).child(
        text_input(&assembly.query, ty::BODY)
            .color(c.ink)
            .placeholder("Reference, value or footprint", c.ink_muted)
            .key(SEARCH)
            .label("Search parts")
            .single_line()
            .grow(1.0)
            .min_w(0.0)
            .px(space::ROW_PAD)
            .py(4.0)
            .radius(radius::TIP)
            .fill(c.well)
            .border(0.5, c.edge)
            .caret(c.accent, c.accent_wash)
            .on_edit(|s: &mut State| &mut s.native.assembly.as_mut().expect("the assembly view is shown").query)
            .on_input_change(|s: &mut State, _| s.typed())
            .on_input_key(search_key),
    );
    let visible = assembly.visible();
    let body: El = if visible.is_empty() {
        let why = if assembly.lines.is_empty() { "The board has no parts to place.".to_string() } else if assembly.query.text.trim().is_empty() { "No part is on this side.".to_string() } else { format!("No part matches \u{201c}{}\u{201d}.", assembly.query.text.trim()) };
        row().px(12.0).py(12.0).child(text(why).font(ty::LABEL).color(c.ink_muted).wrap().grow(1.0).min_w(0.0))
    } else {
        col().key("assembly-list").px(4.0).py(4.0).gap(1.0).shrink().min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(24.0).children(visible.into_iter().map(|at| line_row(at, assembly, c)))
    };
    let warning = assembly.unsaved.as_ref().map(|cause| row().px(12.0).py(6.0).child(text(format!("The ticks are not saved: {cause}")).font(ty::LABEL).color(c.error).wrap().grow(1.0).min_w(0.0)));
    let foot = row()
        .px(8.0)
        .py(8.0)
        .gap(8.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(row().pl(4.0).child(text("Enter ticks a line").font(ty::LABEL).color(c.ink_muted)))
        .child(spacer())
        .child(chrome::button(&s.theme.kit, "assembly-export", "Export HTML\u{2026}", Weight::Secondary).on_press_tx(|s: &mut State, tx| {
            s.close_assembly();
            s.open_plugin_form("ibom", tx);
        }));
    Some(
        surface(c)
            .key("assembly")
            .w(inspector::WIDTH)
            .shrink()
            .min_h(0.0)
            .clip_rounded(radius::PANEL)
            .transition(motion::fade(motion::MODERATE, motion::MODERATE_EXIT))
            .role("region")
            .label("Assembly")
            .child(head)
            .child(bar)
            .child(search)
            .child(row().px(8.0).pt(6.0).pb(4.0).border_sides([0.0, 0.0, 0.5, 0.0], c.rule).child(facing(assembly, c)))
            .child(body)
            .children(warning)
            .child(foot),
    )
}

pub(super) fn overlay(s: &State) -> Vec<El> {
    let Some(assembly) = s.native.assembly.as_ref().filter(|_| s.ui.view == View::Board) else { return Vec::new() };
    let mut shape = Shape::new();
    for placed in assembly.focus() {
        for &at in &placed.pin_one {
            let [x, y] = screen(s, editor(s).mirror(s, at));
            let ring: Vec<[f32; 2]> = (0..24)
                .map(|side| {
                    let angle = side as f32 / 24.0 * std::f32::consts::TAU;
                    [x + 7.0 * angle.cos(), y + 7.0 * angle.sin()]
                })
                .collect();
            shape = shape.stroke_with(ring.clone(), true, 3.5, LineCap::Round, s.theme.c.ground).stroke_with(ring, true, 1.75, LineCap::Round, s.theme.c.warning);
        }
    }
    vec![canvas(shape).key("assembly-pin-one").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))]
}
