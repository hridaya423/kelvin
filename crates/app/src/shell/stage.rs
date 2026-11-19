use std::collections::HashSet;

use kelvin_app::canvas::{self, Canvas, Insets};
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use rune::{Align, Cursor, Drag, El, LoopSpec, Phase, PointerEvent, Tx, col, el, text};
use serde_json::json;

use super::model::Selection;
use super::open::Opening;
use super::pcb::on_board;
use super::probe;
use super::sheets::is_sheet;
use super::{BOARD, GERBER, SHEET, State, View, gerbview, hierarchy, inspector, layers_panel, props, viewer3d};
use crate::theme::{motion, radius, space, text as ty};

const DRAG_SLOP: f32 = 4.0;
const HIT_SLOP_POINTS: f64 = 4.0;

pub fn canvases(s: &mut State) -> &mut [Canvas] {
    &mut s.canvases
}

fn index_of(view: View) -> usize {
    match view {
        View::Board | View::Board3d => BOARD,
        View::Schematic => SHEET,
        View::Gerber => GERBER,
    }
}

fn primary(s: &mut State, d: &Drag, tx: &mut Tx) {
    match d.phase {
        Phase::Down => {
            s.ui.marquee = None;
            tx.live_only();
        }
        Phase::Move if s.ui.marquee.is_some() || d.dx.hypot(d.dy) > DRAG_SLOP => s.ui.marquee = Some([d.start_x, d.start_y, d.x, d.y]),
        Phase::Move => tx.live_only(),
        Phase::Up => {
            let marquee = s.ui.marquee.take();
            if d.cancelled() {
                return;
            }
            let additive = tx.mods().shift;
            match marquee {
                Some(rect) => s.select_box(rect, additive),
                None => s.select_at([d.x, d.y], additive, d.clicks),
            }
        }
    }
}

fn world(canvas: &Canvas, point: [f32; 2]) -> V2 {
    let w = canvas.world_at([f64::from(point[0]), f64::from(point[1])]);
    V2::new(w[0].round() as i32, w[1].round() as i32)
}

fn title_case(kind: &str) -> String {
    let words = kind.replace('_', " ");
    let mut chars = words.chars();
    chars.next().map(|f| f.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

impl State {
    fn select_at(&mut self, point: [f32; 2], additive: bool, clicks: u32) {
        if self.ui.view == View::Gerber {
            self.select_gerber_at(point);
            return;
        }
        let Some(engine) = &self.engine else { return };
        if self.agents.pending.is_some() {
            return;
        }
        let canvas = &self.canvases[index_of(self.ui.view)];
        let slop = (HIT_SLOP_POINTS / canvas.points_per_nm).round() as i32;
        let at = world(canvas, point);
        let hit = match (self.ui.view, &self.sheets, &self.pcb, &engine.design().board) {
            (View::Schematic, Some(sheets), _, _) => sheets.item_at(&canvas.scene, at, slop),
            (View::Board, _, Some(pcb), Some((_, board))) => pcb.item_at(&canvas.scene, board, at, slop),
            _ => return,
        };
        let entered = match (hit, engine.design().schematic.as_ref(), &self.sheets) {
            (Some(id), Some(schematic), Some(sheets)) if self.ui.view == View::Schematic && clicks >= 2 && is_sheet(schematic, sheets, id) => sheets.child(id),
            _ => None,
        };
        if let Some(index) = entered {
            self.go_to_sheet(index);
            return;
        }
        let mut ids = if additive { self.selected.clone() } else { HashSet::new() };
        if let Some(id) = hit {
            if additive && ids.contains(&id) {
                ids.remove(&id);
            } else {
                ids.insert(id);
            }
        }
        self.set_selection(ids);
        self.probe_other = true;
    }

    fn select_box(&mut self, rect: [f32; 4], additive: bool) {
        let Some(engine) = self.engine.as_ref().filter(|_| self.ui.view != View::Gerber) else { return };
        if self.agents.pending.is_some() {
            return;
        }
        let canvas = &self.canvases[index_of(self.ui.view)];
        let (a, b) = (world(canvas, [rect[0], rect[1]]), world(canvas, [rect[2], rect[3]]));
        let (lo, hi) = (V2::new(a.x.min(b.x), a.y.min(b.y)), V2::new(a.x.max(b.x), a.y.max(b.y)));
        let touching = rect[2] < rect[0];
        let found = match (self.ui.view, &self.sheets, &self.pcb, &engine.design().board) {
            (View::Schematic, Some(sheets), _, _) => sheets.items_in(&canvas.scene, lo, hi, touching),
            (View::Board, _, Some(pcb), Some((_, board))) => pcb.items_in(&canvas.scene, board, lo, hi, touching),
            _ => return,
        };
        let mut ids = if additive { self.selected.clone() } else { HashSet::new() };
        ids.extend(found);
        self.set_selection(ids);
        self.probe_other = true;
    }

    /// Selects `ids` and the other half of each component they touch, so a symbol and its footprint go together.
    pub fn set_selection(&mut self, mut ids: HashSet<Kiid>) {
        for component in &self.doc.components {
            let touched = component.footprint_id.is_some_and(|f| ids.contains(&f)) || component.symbols.iter().any(|r| ids.contains(&r.id));
            if touched {
                ids.extend(component.footprint_id);
                ids.extend(component.symbols.iter().map(|r| r.id));
            }
        }
        self.selected = ids;
        self.emphasize();
        self.doc.selection = self.describe_selection();
    }

    pub fn emphasize(&mut self) {
        if let Some(sheets) = &self.sheets {
            sheets.emphasize(&mut self.canvases[SHEET].scene, &self.selected);
        }
        if let (Some(pcb), Some((_, board))) = (self.pcb.as_mut(), self.engine.as_ref().and_then(|e| e.design().board.as_ref())) {
            pcb.emphasize(&mut self.canvases[BOARD].scene, board, &self.selected, self.net);
        }
    }

    pub fn set_net(&mut self, net: Option<i32>) {
        let changed = net != self.net;
        self.net = net;
        if changed {
            self.cross_probe_net();
        }
        self.emphasize();
    }

    /// `BOARD_EDITOR_CONTROL::HighlightNet`: highlights the net under the pointer, or clears the highlight when that net
    /// is already highlighted or no net is there.
    pub fn highlight_net_under_pointer(&mut self) {
        let (Some(point), Some(pcb), Some((_, board))) = (self.ui.pointer, &self.pcb, self.engine.as_ref().and_then(|e| e.design().board.as_ref())) else { return };
        let canvas = &self.canvases[BOARD];
        let slop = (HIT_SLOP_POINTS / canvas.points_per_nm).round() as i32;
        let net = pcb.net_at(&canvas.scene, board, world(canvas, point), slop);
        self.set_net(if net == self.net { None } else { net });
    }

    /// Highlights the net and frames its items on the board.
    pub fn travel_to_net(&mut self, code: i32) {
        if !self.board_drawn() {
            return;
        }
        self.set_view(View::Board);
        self.set_net(Some(code));
        let bounds = match (&self.pcb, self.engine.as_ref().and_then(|e| e.design().board.as_ref())) {
            (Some(pcb), Some((_, board))) => pcb.net_bounds(&self.canvases[BOARD].scene, board, code),
            _ => None,
        };
        if let Some((lo, hi)) = bounds {
            self.frame(BOARD, lo, hi, true);
        }
    }

    pub fn shown_selection(&self) -> Vec<Kiid> {
        let board = self.engine.as_ref().and_then(|e| e.design().board.as_ref());
        match (self.ui.view, &self.sheets, board) {
            (View::Schematic, Some(sheets), _) => sheets.items.iter().map(|i| i.uuid).filter(|id| self.selected.contains(id)).collect(),
            (View::Board, _, Some((_, board))) => on_board(board, &self.selected),
            _ => Vec::new(),
        }
    }

    fn describe_selection(&self) -> Option<Selection> {
        let engine = self.engine.as_ref()?;
        let shown = self.shown_selection();
        let first = *shown.first()?;
        let groups = match (self.ui.view, &self.sheets, &engine.design().schematic, &engine.design().board) {
            (View::Schematic, Some(sheets), Some(schematic), _) => props::groups(&props::screen_items(sheets.screen(schematic), &shown), true),
            (View::Board, _, _, Some((_, board))) => props::groups(&props::board_items(board, &self.selected), false),
            _ => Vec::new(),
        };
        if shown.len() > 1 {
            return Some(Selection { kind: String::new(), reference: format!("{} objects selected", shown.len()), value: String::new(), groups });
        }
        let item = engine.query("item", &json!({ "id": first.to_string() })).ok()?;
        let component = self.doc.components.iter().find(|c| c.footprint_id == Some(first) || c.symbols.iter().any(|r| r.id == first));
        let kind = title_case(item["kind"].as_str().unwrap_or_default());
        let (reference, value) = match component {
            Some(c) => (c.reference.clone(), c.value.clone()),
            None => (item["label"].as_str().unwrap_or_default().to_owned(), String::new()),
        };
        Some(Selection { kind, reference, value, groups })
    }

    pub fn selection_bounds(&self) -> Option<(V2, V2)> {
        let board = self.engine.as_ref().and_then(|e| e.design().board.as_ref());
        match (self.ui.view, &self.sheets, &self.pcb, board) {
            (View::Schematic, Some(sheets), _, _) => sheets.bounds(&self.canvases[SHEET].scene, &self.selected),
            (View::Board, _, Some(pcb), Some((_, board))) => pcb.bounds(&self.canvases[BOARD].scene, board, &self.selected),
            _ => None,
        }
    }

    /// Frames the selection, or the whole page when nothing on this view is selected.
    pub fn zoom_to_selection(&mut self, animate: bool) {
        match self.selection_bounds() {
            Some((lo, hi)) => self.frame(index_of(self.ui.view), lo, hi, animate),
            None => self.fit(self.ui.view, animate),
        }
    }

    /// Centres the selection and zooms as KiCad's cross-probe does, so a small part shows with the circuit around it.
    pub fn cross_probe(&mut self, animate: bool) {
        if let Some((lo, hi)) = self.selection_bounds() {
            self.probe_to(lo, hi, animate);
        }
    }

    pub fn probe_to(&mut self, lo: V2, hi: V2, animate: bool) {
        if hi.x <= lo.x || hi.y <= lo.y {
            return;
        }
        let insets = self.panel_insets(self.ui.view);
        let canvas = &mut self.canvases[index_of(self.ui.view)];
        let viewport = canvas.viewport();
        let screen = [viewport[0] / canvas.points_per_nm, viewport[1] / canvas.points_per_nm];
        let editor = if self.ui.view == View::Board { &probe::BOARD } else { &probe::SCHEMATIC };
        let scale = editor.ratio(lo, hi, screen).map_or(canvas.points_per_nm, |ratio| canvas.points_per_nm / ratio);
        let target = (canvas.centring(lo, hi, insets, scale), scale);
        if animate { canvas.fly_to(target, motion::SLOW) } else { canvas.jump_to(target) }
    }

    /// The parts of the canvas of `view` that the open panels cover.
    pub(super) fn panel_insets(&self, view: View) -> Insets {
        let edge = f64::from(space::EDGE);
        let (top, bottom) = (edge + f64::from(space::CONTROL), f64::from(space::STATUS_H));
        if !self.ui.panels {
            return [0.0, top, 0.0, bottom];
        }
        let (left_open, left_width) = match view {
            View::Board => (self.ui.layers_open, layers_panel::WIDTH),
            View::Schematic => (self.ui.hierarchy_open, hierarchy::WIDTH),
            View::Gerber => (self.ui.layers_open && self.gerbview.loaded() > 0, gerbview::WIDTH),
            View::Board3d => (false, 0.0),
        };
        let right_open = !matches!(view, View::Gerber | View::Board3d) && (self.ui.checks_open || (self.ui.inspector_open && self.doc.selection.is_some()));
        let side = |open: bool, width: f32| if open { edge + f64::from(width) } else { 0.0 };
        [side(left_open, left_width), top, side(right_open, inspector::WIDTH), bottom]
    }

    /// Frames the page of the schematic view, or the board outline of the board view.
    pub fn fit(&mut self, view: View, animate: bool) {
        let extent = match (view, &self.sheets, &self.pcb) {
            (View::Schematic, Some(sheets), _) => (V2::ZERO, sheets.page_size),
            (View::Board, _, Some(pcb)) => pcb.extent,
            (View::Gerber, _, _) => match self.gerber_bounds() {
                Some(bounds) => bounds,
                None => return,
            },
            _ => return,
        };
        self.frame(index_of(view), extent.0, extent.1, animate);
    }

    fn frame(&mut self, index: usize, lo: V2, hi: V2, animate: bool) {
        let insets = self.panel_insets([View::Board, View::Schematic, View::Gerber][index]);
        let canvas = &mut self.canvases[index];
        if animate && canvas.viewport()[0] > 0.0 {
            let target = canvas.framing(lo, hi, insets);
            canvas.fly_to(target, motion::SLOW);
        } else {
            canvas.fit(lo, hi, insets);
        }
    }
}

pub(super) fn slot(index: usize) -> El {
    canvas::slot(index, canvases, primary)
        .key(format!("canvas{index}"))
        .cursor(Cursor::Crosshair)
        .transition(motion::fade(motion::SLOW, motion::MODERATE_EXIT))
        .on_pointer_move_local(|s: &mut State, e: PointerEvent, tx: &mut Tx| {
            s.ui.pointer = Some([e.x, e.y]);
            tx.live_only();
        })
        .on_hover_change(|s: &mut State, inside, tx| {
            if !inside {
                s.ui.pointer = None;
            }
            tx.live_only();
        })
}

pub(super) fn notice(s: &State, key: &str, title: String, detail: String, busy: bool) -> El {
    let c = &s.theme.c;
    let title = text(title).font(ty::BODY_STRONG).color(c.ink);
    let title = if busy { title.looping(LoopSpec::opacity(1.6, 0.0, 0.55, 1.0)) } else { title };
    col().key(key.to_owned())
        .max_w(440.0)
        .gap(6.0)
        .items_center()
        .transition(motion::fade(motion::MODERATE, motion::FAST_EXIT))
        .child(title)
        .child(text(detail).font(ty::LABEL).color(c.ink_muted).wrap().align(Align::Center))
}

fn marquee(s: &State, rect: [f32; 4]) -> El {
    let c = &s.theme.c;
    let touching = rect[2] < rect[0];
    let (x, y) = (rect[0].min(rect[2]), rect[1].min(rect[3]));
    el().key("marquee")
        .pin(Some(x), Some(y), None, None)
        .size((rect[2] - rect[0]).abs(), (rect[3] - rect[1]).abs())
        .radius(radius::INSET / 2.0)
        .fill(c.accent.alpha(if touching { 0.04 } else { 0.08 }))
        .border(1.0, c.accent.alpha(if touching { 0.5 } else { 0.9 }))
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

pub fn view(s: &State) -> El {
    let area = el().key("canvas").pin(Some(0.0), Some(0.0), Some(0.0), Some(space::STATUS_H)).fill(s.theme.c.ground).clip_rounded(0.0);
    let content = match (&s.opening, s.ui.view) {
        (_, View::Gerber) => gerbview::stage(s),
        (Opening::Ready, View::Board3d) => viewer3d::stage(s),
        (Opening::Ready, View::Schematic) if s.sheets.is_some() => slot(SHEET),
        (Opening::Ready, View::Schematic) => notice(s, "notice", "This project has no schematic".into(), "Open its board with the switch at the top left.".into(), false),
        (Opening::Ready, View::Board) if s.board_drawn() => slot(BOARD),
        (Opening::Ready, View::Board) => notice(s, "notice", "This project has no board".into(), "Open its schematic with the switch at the top left.".into(), false),
        (Opening::Loading { path, .. }, _) => notice(s, "notice", format!("Opening {}", file_name(path)), "The schematic and board load in the background.".into(), true),
        (Opening::Failed { path, message }, _) => notice(s, "notice", format!("{} did not open", file_name(path)), message.clone(), false),
        (Opening::Empty, _) => notice(s, "notice", "No project is open".into(), "Start Kelvin with a project: kelvin-app path/to/project.kicad_pro".into(), false),
    };
    let centered = !matches!((&s.opening, s.ui.view), (_, View::Gerber) | (Opening::Ready, View::Board3d)) && (!matches!(&s.opening, Opening::Ready) || !matches!((s.ui.view, s.sheets.is_some(), s.board_drawn()), (View::Schematic, true, _) | (View::Board, _, true)));
    let area = if centered { area.center().child(content) } else { area.child(content) };
    area.children(s.ui.marquee.map(|m| marquee(s, m)))
}
