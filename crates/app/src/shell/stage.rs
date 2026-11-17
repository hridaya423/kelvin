use std::collections::HashSet;

use kelvin_app::canvas::{self, Canvas, FIT_MARGIN};
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use rune::{Align, Cursor, Drag, El, LoopSpec, Phase, PointerEvent, Tx, col, el, text};
use serde_json::json;

use super::model::Selection;
use super::open::Opening;
use super::probe::zoom_fit_cross_probe_bbox;
use super::sheets::is_sheet;
use super::{BOARD, SHEET, State, View, props};
use crate::theme::{motion, radius, space, text as ty};

const DRAG_SLOP: f32 = 4.0;
const HIT_SLOP_POINTS: f64 = 4.0;

pub fn canvases(s: &mut State) -> &mut [Canvas] {
    &mut s.canvases
}

fn index_of(view: View) -> usize {
    match view {
        View::Board => BOARD,
        View::Schematic => SHEET,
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
        let (Some(sheets), Some(engine)) = (&self.sheets, &self.engine) else { return };
        if self.ui.view != View::Schematic || self.agents.pending.is_some() {
            return;
        }
        let canvas = &self.canvases[SHEET];
        let slop = (HIT_SLOP_POINTS / canvas.points_per_nm).round() as i32;
        let hit = sheets.item_at(&canvas.scene, world(canvas, point), slop);
        let entered = match (hit, engine.design().schematic.as_ref()) {
            (Some(id), Some(schematic)) if clicks >= 2 && is_sheet(schematic, sheets, id) => sheets.child(id),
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
    }

    fn select_box(&mut self, rect: [f32; 4], additive: bool) {
        let Some(sheets) = &self.sheets else { return };
        if self.ui.view != View::Schematic || self.agents.pending.is_some() {
            return;
        }
        let canvas = &self.canvases[SHEET];
        let (a, b) = (world(canvas, [rect[0], rect[1]]), world(canvas, [rect[2], rect[3]]));
        let (lo, hi) = (V2::new(a.x.min(b.x), a.y.min(b.y)), V2::new(a.x.max(b.x), a.y.max(b.y)));
        let touching = rect[2] < rect[0];
        let mut ids = if additive { self.selected.clone() } else { HashSet::new() };
        ids.extend(sheets.items_in(&canvas.scene, lo, hi, touching));
        self.set_selection(ids);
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
    }

    /// The selected items that the current view shows.
    pub fn shown_selection(&self) -> Vec<Kiid> {
        match (self.ui.view, &self.sheets) {
            (View::Schematic, Some(sheets)) => sheets.items.iter().map(|i| i.uuid).filter(|id| self.selected.contains(id)).collect(),
            _ => self.doc.components.iter().filter_map(|c| c.footprint_id).filter(|id| self.selected.contains(id)).collect(),
        }
    }

    fn describe_selection(&self) -> Option<Selection> {
        let engine = self.engine.as_ref()?;
        let shown = self.shown_selection();
        let first = *shown.first()?;
        let groups = match (self.ui.view, &self.sheets, &engine.design().schematic) {
            (View::Schematic, Some(sheets), Some(schematic)) => props::groups(&props::screen_items(sheets.screen(schematic), &shown), true),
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

    fn selection_bounds(&self) -> Option<(V2, V2)> {
        match (self.ui.view, &self.sheets) {
            (View::Schematic, Some(sheets)) => sheets.bounds(&self.canvases[SHEET].scene, &self.selected),
            _ => None,
        }
    }

    /// Frames the selection, or the whole page when nothing on this view is selected.
    pub fn zoom_to_selection(&mut self, animate: bool) {
        match self.selection_bounds() {
            Some((lo, hi)) => self.frame(index_of(self.ui.view), lo, hi, animate),
            None => self.zoom_fit(animate),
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
        let canvas = &mut self.canvases[index_of(self.ui.view)];
        let viewport = canvas.viewport();
        let screen = [viewport[0] / canvas.points_per_nm, viewport[1] / canvas.points_per_nm];
        let scale = zoom_fit_cross_probe_bbox(lo, hi, screen).map_or(canvas.points_per_nm, |ratio| canvas.points_per_nm / ratio);
        let target = ([(f64::from(lo.x) + f64::from(hi.x)) / 2.0, (f64::from(lo.y) + f64::from(hi.y)) / 2.0], scale);
        if animate { canvas.fly_to(target, motion::SLOW) } else { canvas.jump_to(target) }
    }

    pub fn zoom_fit(&mut self, animate: bool) {
        let index = index_of(self.ui.view);
        if let (View::Schematic, Some(sheets)) = (self.ui.view, &self.sheets) {
            let page = sheets.page_size;
            self.frame(index, V2::ZERO, page, animate);
        }
    }

    fn frame(&mut self, index: usize, lo: V2, hi: V2, animate: bool) {
        let canvas = &mut self.canvases[index];
        if animate && canvas.viewport()[0] > 0.0 {
            let target = canvas.framing(lo, hi, FIT_MARGIN);
            canvas.fly_to(target, motion::SLOW);
        } else {
            canvas.fit(lo, hi);
        }
    }
}

fn slot(index: usize) -> El {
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

fn notice(s: &State, key: &str, title: String, detail: String, busy: bool) -> El {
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
        (Opening::Ready, View::Schematic) if s.sheets.is_some() => slot(SHEET),
        (Opening::Ready, View::Schematic) => notice(s, "notice", "This project has no schematic".into(), "Open its board with the switch at the top left.".into(), false),
        (Opening::Ready, View::Board) if s.board_drawn() => slot(BOARD),
        (Opening::Ready, View::Board) => notice(
            s,
            "notice",
            if s.doc.layers.is_empty() { "This project has no board".into() } else { "This build does not draw boards yet".into() },
            "The layers, nets and parts still come from the project. The schematic shows on the other view.".into(),
            false,
        ),
        (Opening::Loading { path, .. }, _) => notice(s, "notice", format!("Opening {}", file_name(path)), "The schematic and board load in the background.".into(), true),
        (Opening::Failed { path, message }, _) => notice(s, "notice", format!("{} did not open", file_name(path)), message.clone(), false),
        (Opening::Empty, _) => notice(s, "notice", "No project is open".into(), "Start Kelvin with a project: kelvin-app path/to/project.kicad_pro".into(), false),
    };
    let centered = !matches!(&s.opening, Opening::Ready) || !matches!((s.ui.view, s.sheets.is_some(), s.board_drawn()), (View::Schematic, true, _) | (View::Board, _, true));
    let area = if centered { area.center().child(content) } else { area.child(content) };
    area.children(s.ui.marquee.map(|m| marquee(s, m)))
}
