// Port of KiCad 10.0.8 common/tool/selection_tool.cpp (setModifiersState, the disambiguation timer and menu) and the
// main loops, SelectRectArea, SelectPolyArea, SelectMultiple and selectNet of pcbnew/tools/pcb_selection_tool.cpp and
// eeschema/tools/sch_selection_tool.cpp.

use std::collections::HashSet;

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_render::Handle;
use rune::{Drag, El, Key, KeyEvent, LineCap, Mods, Phase, Shape, canvas};

use super::super::{State, View};
use super::{board, clarify, edit, editor, filter, per_point, screen, world};

pub(super) const DRAG_SLOP: f32 = 4.0;
const DISAMBIGUATION_DELAY: f64 = 0.5;
pub const ACCURACY_PIXELS: f64 = 5.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Rect,
    Lasso,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub additive: bool,
    pub subtractive: bool,
    pub exclusive_or: bool,
    pub highlight_net: bool,
    pub drag_additive: bool,
    pub drag_subtractive: bool,
    pub skip_heuristics: bool,
}

impl Modifiers {
    pub fn of(mods: Mods, ctrl_click_highlights: bool) -> Modifiers {
        let (shift, ctrl, alt) = (mods.shift, mods.cmd, mods.alt);
        Modifiers {
            subtractive: ctrl && shift,
            additive: !ctrl && shift,
            exclusive_or: ctrl && !shift && !ctrl_click_highlights,
            highlight_net: ctrl && !shift && ctrl_click_highlights,
            drag_additive: (ctrl || shift) && !alt,
            drag_subtractive: ctrl && shift && !alt,
            skip_heuristics: !cfg!(windows) && alt,
        }
    }

    pub fn any(self) -> bool {
        self.additive || self.subtractive || self.exclusive_or
    }
}

#[derive(Clone, Debug)]
pub struct Candidate {
    pub id: Kiid,
    pub label: String,
    pub handles: Vec<Handle>,
}

#[derive(Debug, Default)]
pub struct Picked {
    pub kept: Vec<Candidate>,
    pub more: Vec<Candidate>,
    pub rejected: Vec<filter::Row>,
}

struct Press {
    at: [f32; 2],
    due: f64,
    mods: Modifiers,
}

pub struct Lasso {
    pub points: Vec<V2>,
    pub pointer: Option<V2>,
    pub mods: Modifiers,
}

#[derive(Default)]
pub struct Select {
    pub mode: Mode,
    press: Option<Press>,
    area: Option<Modifiers>,
    pub lasso: Option<Lasso>,
    pub clarify: Option<clarify::Menu>,
    pub filter: filter::Filters,
    pub filter_open: bool,
}

impl Select {
    pub fn cancel(&mut self) {
        self.press = None;
        self.area = None;
        self.lasso = None;
        self.clarify = None;
    }

    pub fn press_due(&self) -> Option<f64> {
        self.press.as_ref().map(|p| p.due)
    }
}

pub fn primary(s: &mut State, d: &Drag, tx: &mut rune::Tx) {
    let mods = Modifiers::of(tx.mods(), s.ui.view == View::Board && s.ui.pcbnew.editing_ctrl_click_highlight);
    if s.tools.select.lasso.is_some() {
        lasso_drag(s, d, mods);
        return;
    }
    match d.phase {
        Phase::Down => {
            s.ui.marquee = None;
            if s.tools.select.clarify.take().is_some() {
                s.emphasize();
                return;
            }
            s.tools.select.press = Some(Press { at: [d.x, d.y], due: tx.clock() + DISAMBIGUATION_DELAY, mods });
            tx.wake_at(tx.clock() + DISAMBIGUATION_DELAY);
            tx.live_only();
        }
        Phase::Move if s.ui.marquee.is_some() => s.ui.marquee = Some([d.start_x, d.start_y, d.x, d.y]),
        Phase::Move if d.dx.hypot(d.dy) > DRAG_SLOP && s.tools.select.press.take().is_some() => {
            let start = [d.start_x, d.start_y];
            if !mods.any() && (edit::hovers(s, start) || !s.shown_selection().is_empty() && edit::grips(s, start)) {
                edit::start(s, start, true);
                super::moved(s, [d.x, d.y], tx);
            } else {
                start_area(s, d, mods);
            }
        }
        Phase::Move => tx.live_only(),
        Phase::Up => {
            let marquee = s.ui.marquee.take();
            let area = s.tools.select.area.take();
            let pressed = s.tools.select.press.take();
            if d.cancelled() {
                return;
            }
            match (marquee, area) {
                (Some(rect), Some(m)) => select_rect(s, rect, m),
                _ if d.clicks >= 2 => double_click(s, [d.x, d.y], mods),
                _ if pressed.is_some() && mods.highlight_net => s.highlight_net_at([d.x, d.y]),
                _ if pressed.is_some() => select_point(s, [d.x, d.y], mods),
                _ => {}
            }
        }
    }
}

fn start_area(s: &mut State, d: &Drag, mods: Modifiers) {
    if !mods.drag_additive && !mods.drag_subtractive && !s.selected.is_empty() {
        s.set_selection(HashSet::new());
    }
    match s.tools.select.mode {
        Mode::Rect => {
            s.tools.select.area = Some(mods);
            s.ui.marquee = Some([d.start_x, d.start_y, d.x, d.y]);
        }
        Mode::Lasso => {
            let points = vec![world(s, [d.start_x, d.start_y]), world(s, [d.x, d.y])];
            s.tools.select.lasso = Some(Lasso { points, pointer: None, mods });
        }
    }
}

fn lasso_drag(s: &mut State, d: &Drag, mods: Modifiers) {
    let at = world(s, [d.x, d.y]);
    let Some(lasso) = s.tools.select.lasso.as_mut() else { return };
    lasso.pointer = Some(at);
    match d.phase {
        Phase::Down => {}
        Phase::Move if d.dx.hypot(d.dy) > DRAG_SLOP => lasso.points.push(at),
        Phase::Move => {}
        Phase::Up if d.clicks >= 2 => {
            let lasso = s.tools.select.lasso.take().expect("the lasso runs");
            let m = Modifiers { subtractive: lasso.mods.subtractive || mods.subtractive, exclusive_or: lasso.mods.exclusive_or, ..lasso.mods };
            select_poly(s, &lasso.points, m);
        }
        Phase::Up => lasso.points.push(at),
    }
}

pub fn lasso_key(s: &mut State, ev: &KeyEvent) -> bool {
    if !ev.is_command('z') && !matches!(ev.key, Key::Backspace | Key::Delete) {
        return false;
    }
    if let Some(lasso) = s.tools.select.lasso.as_mut() {
        lasso.points.pop();
    }
    true
}

pub fn moved(s: &mut State, point: [f32; 2]) -> bool {
    if s.tools.select.lasso.is_none() {
        return false;
    }
    let at = world(s, point);
    if let Some(lasso) = s.tools.select.lasso.as_mut() {
        lasso.pointer = Some(at);
    }
    true
}

pub fn poll(s: &mut State, now: f64) -> bool {
    let due = s.tools.select.press.as_ref().is_some_and(|p| now >= p.due);
    if !due {
        return false;
    }
    let press = s.tools.select.press.take().expect("the press is due");
    if s.shown_selection().len() >= 2 && !press.mods.any() {
        return false;
    }
    select_point(s, press.at, Modifiers { skip_heuristics: true, ..press.mods });
    true
}

pub fn secondary(s: &mut State, point: [f32; 2]) {
    s.tools.select.press = None;
    if s.shown_selection().is_empty() {
        select_point(s, point, Modifiers::default());
    }
}

fn double_click(s: &mut State, point: [f32; 2], mods: Modifiers) {
    if s.shown_selection().is_empty() {
        select_point(s, point, mods);
    }
    if s.selected_group().is_some() {
        s.enter_group();
        return;
    }
    let shown = s.shown_selection();
    let sheet = match (shown.as_slice(), &s.sheets, s.engine.as_ref().and_then(|e| e.design().schematic.as_ref())) {
        ([id], Some(sheets), Some(schematic)) if s.ui.view == View::Schematic && super::super::sheets::is_sheet(schematic, sheets, *id) => sheets.child(*id),
        _ => None,
    };
    match sheet {
        Some(index) => s.go_to_sheet(index),
        None if !shown.is_empty() => s.ui.inspector_open = true,
        None => {}
    }
}

pub fn select_point(s: &mut State, point: [f32; 2], mods: Modifiers) {
    select_point_where(s, point, mods, |_, _| true);
}

pub fn select_point_where(s: &mut State, point: [f32; 2], mods: Modifiers, keep: impl Fn(&State, &Candidate) -> bool) {
    select_point_trimmed(s, point, mods, keep, |_, _, _| {});
}

pub fn select_point_trimmed(s: &mut State, point: [f32; 2], mods: Modifiers, keep: impl Fn(&State, &Candidate) -> bool, trim: impl Fn(&State, V2, &mut Vec<Candidate>)) {
    let at = world(s, point);
    let mut picked = editor(s).point(s, at, ACCURACY_PIXELS * per_point(s), mods);
    picked.kept.retain(|c| keep(s, c));
    trim(s, at, &mut picked.kept);
    if picked.kept.is_empty() && !picked.rejected.is_empty() {
        let (canvas, now) = (editor(s).canvas(), s.ui.now);
        s.tools.select.filter.flash(canvas, picked.rejected, now);
        if !mods.any() && !s.selected.is_empty() {
            apply(s, &[], mods);
        }
        return;
    }
    leave_group_for(s, at, &picked.kept);
    match picked.kept.len() {
        0 | 1 => {
            let ids: Vec<Kiid> = picked.kept.iter().map(|c| c.id).collect();
            apply(s, &ids, mods);
        }
        _ => s.tools.select.clarify = Some(clarify::Menu::new(point, picked, mods)),
    }
}

fn leave_group_for(s: &mut State, at: V2, kept: &[Candidate]) {
    let Some(sheets) = &s.sheets else { return };
    let Some(entered) = sheets.entered else { return };
    let outside = sheets.groups.boxes.get(&entered).is_some_and(|&(lo, hi)| at.x < lo.x || at.x > hi.x || at.y < lo.y || at.y > hi.y);
    if outside && !kept.iter().any(|c| sheets.groups.parent(c.id) == Some(entered)) {
        s.leave_group(false);
    }
}

pub fn apply(s: &mut State, ids: &[Kiid], mods: Modifiers) {
    let mut selection = if mods.any() { s.selected.clone() } else { HashSet::new() };
    for &id in ids {
        if mods.subtractive || (mods.exclusive_or && selection.contains(&id)) {
            selection.remove(&id);
            for component in s.doc.components.iter().filter(|c| c.footprint_id == Some(id) || c.symbols.iter().any(|r| r.id == id)) {
                if let Some(f) = component.footprint_id {
                    selection.remove(&f);
                }
                for symbol in &component.symbols {
                    selection.remove(&symbol.id);
                }
            }
        } else {
            selection.insert(id);
        }
    }
    let changed = s.selected != selection;
    s.set_selection(selection);
    if changed {
        s.stage_inspector();
    }
    s.probe_other = true;
}

fn select_rect(s: &mut State, rect: [f32; 4], mods: Modifiers) {
    let (a, b) = (world(s, [rect[0], rect[1]]), world(s, [rect[2], rect[3]]));
    let area = Area::Rect { lo: V2::new(a.x.min(b.x), a.y.min(b.y)), hi: V2::new(a.x.max(b.x), a.y.max(b.y)), touching: rect[2] < rect[0] };
    select_multiple(s, &area, mods);
}

pub fn select_poly(s: &mut State, points: &[V2], mods: Modifiers) {
    if points.len() < 3 {
        return;
    }
    select_multiple(s, &Area::Lasso { points: points.to_vec(), touching: !is_clockwise(points) }, mods);
}

fn select_multiple(s: &mut State, area: &Area, mods: Modifiers) {
    let ids = editor(s).area(s, area);
    let mut selection = s.selected.clone();
    for id in ids {
        if mods.subtractive || (mods.exclusive_or && selection.contains(&id)) {
            selection.remove(&id);
        } else {
            selection.insert(id);
        }
    }
    let changed = s.selected != selection;
    s.set_selection(selection);
    if changed {
        s.stage_inspector();
    }
    s.probe_other = true;
}

pub enum Area {
    Rect { lo: V2, hi: V2, touching: bool },
    Lasso { points: Vec<V2>, touching: bool },
}

impl Area {
    pub fn takes(&self, (lo, hi): (V2, V2)) -> bool {
        let corners = [lo, V2::new(hi.x, lo.y), hi, V2::new(lo.x, hi.y)];
        match self {
            Area::Rect { lo: a, hi: b, touching: false } => lo.x >= a.x && hi.x <= b.x && lo.y >= a.y && hi.y <= b.y,
            Area::Rect { lo: a, hi: b, touching: true } => lo.x <= b.x && hi.x >= a.x && lo.y <= b.y && hi.y >= a.y,
            Area::Lasso { points, touching: false } => corners.iter().all(|&c| inside(points, c)),
            Area::Lasso { points, touching: true } => {
                corners.iter().any(|&c| inside(points, c))
                    || points.iter().any(|p| p.x >= lo.x && p.x <= hi.x && p.y >= lo.y && p.y <= hi.y)
                    || edges(points).any(|(p, q)| (0..4).any(|k| crosses(p, q, corners[k], corners[(k + 1) % 4])))
            }
        }
    }
}

pub fn edges(points: &[V2]) -> impl Iterator<Item = (V2, V2)> + '_ {
    (0..points.len()).map(move |k| (points[k], points[(k + 1) % points.len()]))
}

pub fn inside(points: &[V2], p: V2) -> bool {
    let (x, y) = (f64::from(p.x), f64::from(p.y));
    edges(points).fold(false, |inside, (a, b)| {
        let (ax, ay, bx, by) = (f64::from(a.x), f64::from(a.y), f64::from(b.x), f64::from(b.y));
        if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax { !inside } else { inside }
    })
}

pub fn crosses(a: V2, b: V2, c: V2, d: V2) -> bool {
    let side = |p: V2, q: V2, r: V2| (i128::from(q.x - p.x) * i128::from(r.y - p.y) - i128::from(q.y - p.y) * i128::from(r.x - p.x)).signum();
    side(a, b, c) * side(a, b, d) < 0 && side(c, d, a) * side(c, d, b) < 0
}

pub fn is_clockwise(points: &[V2]) -> bool {
    -0.5 * edges(points).map(|(i, j)| (f64::from(j.x) + f64::from(i.x)) * (f64::from(j.y) - f64::from(i.y))).sum::<f64>() > 0.0
}

pub fn select_net(s: &mut State) {
    if s.ui.view != View::Board {
        return;
    }
    if s.shown_selection().is_empty()
        && let Some(point) = s.ui.pointer
    {
        select_point(s, point, Modifiers::default());
    }
    let ids = board::net_items(s);
    let mut selection = s.selected.clone();
    selection.extend(ids);
    s.set_selection(selection);
}

fn symbol_part_is(s: &State, id: Kiid, kinds: &[&str]) -> bool {
    s.symbol_editor.parts.iter().find(|part| part.id == id).is_some_and(|part| kinds.contains(&super::super::palette::menu::symbol_kind(part)))
}

pub fn select_node(s: &mut State) {
    if s.ui.view == View::Symbol {
        if let Some(point) = s.ui.pointer {
            let before = s.selected.clone();
            select_point_where(s, point, Modifiers::default(), |s, c| symbol_part_is(s, c.id, &["pin"]));
            if s.shown_selection().is_empty() {
                s.set_selection(before);
            }
        }
        return;
    }
    if s.ui.view != View::Schematic {
        return;
    }
    if let Some(point) = s.ui.pointer {
        select_point_where(s, point, Modifiers::default(), |s, c| super::super::palette::menu::is_connected_item(s, c.id));
    }
}

pub fn select_connection(s: &mut State) {
    if s.ui.view == View::Symbol {
        const EXPANDABLE: &[&str] = &["pin", "shape"];
        if s.shown_selection().is_empty()
            && let Some(point) = s.ui.pointer
        {
            select_point_where(s, point, Modifiers::default(), |s, c| symbol_part_is(s, c.id, EXPANDABLE));
        }
        let kept: HashSet<Kiid> = s.shown_selection().into_iter().filter(|id| symbol_part_is(s, *id, EXPANDABLE)).collect();
        s.set_selection(kept);
        return;
    }
    let board = match s.ui.view {
        View::Schematic => false,
        View::Board => true,
        _ => return,
    };
    if s.shown_selection().is_empty()
        && let Some(point) = s.ui.pointer
    {
        select_point(s, point, Modifiers::default());
    }
    let ids: Vec<String> = s.shown_selection().iter().map(Kiid::to_string).collect();
    if ids.is_empty() {
        return;
    }
    let mut args = serde_json::json!({ "ids": ids });
    if board {
        args["pixel"] = serde_json::json!(per_point(s));
    } else if let Some(page) = super::super::palette::form::sheet_of(s).1 {
        args["page"] = serde_json::json!(page);
    }
    let (query, key) = if board { ("board.expand_connection", "ids") } else { ("schematic.expand_connection", "items") };
    let Some(Ok(answer)) = s.engine.as_ref().map(|engine| engine.query(query, &args)) else { return };
    let mut selection = s.selected.clone();
    selection.extend(answer[key].as_array().into_iter().flatten().filter_map(|id| Kiid::parse(id.as_str()?)));
    s.set_selection(selection);
}

pub fn select_same_sheet(s: &mut State) {
    if s.ui.view != View::Board {
        return;
    }
    let Some(engine) = s.engine.as_ref() else { return };
    let Some((_, board)) = engine.design().board.as_ref() else { return };
    let Some(footprint) = board.footprints.iter().find(|footprint| s.selected.contains(&footprint.uuid)).map(|footprint| footprint.uuid) else { return };
    let Ok(answer) = engine.query("board.select_sheet", &serde_json::json!({ "footprint": footprint.to_string() })) else { return };
    let ids: HashSet<Kiid> = answer["ids"].as_array().into_iter().flatten().filter_map(|id| Kiid::parse(id.as_str()?)).collect();
    if !ids.is_empty() {
        s.set_selection(ids);
    }
}

pub fn select_sheet_on_board(s: &mut State, path: &str) {
    let Some(engine) = s.engine.as_ref() else { return };
    if engine.design().board.is_none() {
        return;
    }
    let sheet = path[1..].find('/').map_or("/", |end| &path[end + 1..]);
    let Ok(answer) = engine.query("board.select_sheet", &serde_json::json!({ "sheet": sheet })) else { return };
    let ids: HashSet<Kiid> = answer["ids"].as_array().into_iter().flatten().filter_map(|id| Kiid::parse(id.as_str()?)).collect();
    s.set_view(View::Board);
    s.set_selection(ids);
}

pub fn overlay(s: &State) -> Vec<El> {
    let Some(lasso) = &s.tools.select.lasso else { return Vec::new() };
    let c = &s.theme.c;
    let mut points: Vec<V2> = lasso.points.clone();
    points.extend(lasso.pointer);
    let screen_points: Vec<[f32; 2]> = points.iter().map(|&p| screen(s, p)).collect();
    let touching = points.len() >= 3 && !is_clockwise(&points);
    let mut shape = Shape::new();
    if screen_points.len() >= 3 {
        shape = shape.fill(screen_points.clone(), c.accent.alpha(if touching { 0.04 } else { 0.08 }));
    }
    shape = shape.stroke_with(screen_points, true, 1.0, LineCap::Round, c.accent.alpha(if touching { 0.5 } else { 0.9 }));
    vec![canvas(shape).key("lasso").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::keymap::Action;

    const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

    #[test]
    fn the_selection_events_select_add_unselect_toggle_and_clear_and_an_overlap_opens_the_clarify_menu() {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        s.canvases[crate::shell::BOARD].set_viewport([1200.0, 800.0]);
        let ids: Vec<Kiid> = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().take(3).map(|f| f.uuid).collect();
        let none = Modifiers::default();
        apply(&mut s, &ids[..1], none);
        assert!(s.selected.contains(&ids[0]) && !s.selected.contains(&ids[1]), "select item");
        apply(&mut s, &ids[1..], Modifiers { additive: true, ..none });
        assert!(ids.iter().all(|id| s.selected.contains(id)), "select items adds to the selection");
        apply(&mut s, &ids[..1], Modifiers { subtractive: true, ..none });
        assert!(!s.selected.contains(&ids[0]) && s.selected.contains(&ids[1]) && s.selected.contains(&ids[2]), "unselect item");
        apply(&mut s, &ids[1..2], Modifiers { exclusive_or: true, ..none });
        assert!(!s.selected.contains(&ids[1]), "a toggle takes a selected item out");
        apply(&mut s, &ids[1..2], Modifiers { exclusive_or: true, ..none });
        assert!(s.selected.contains(&ids[1]), "a toggle puts an unselected item in");
        apply(&mut s, &ids[..1], none);
        assert!(s.selected.contains(&ids[0]) && !s.selected.contains(&ids[1]) && !s.selected.contains(&ids[2]), "a plain select replaces the selection");
        s.run(Action::ClearSelection);
        assert!(s.selected.is_empty(), "clear");

        let pads: Vec<V2> = {
            let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
            board.footprints.iter().flat_map(|f| f.pads.iter().map(|p| p.pos)).collect()
        };
        let opened = pads.into_iter().any(|at| {
            let point = screen(&s, at);
            select_point(&mut s, point, none);
            s.tools.select.clarify.take().is_some()
        });
        assert!(opened, "a pad that a track ends on offers the clarify menu");
    }
}
