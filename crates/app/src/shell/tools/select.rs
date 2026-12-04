// Port of KiCad 10.0.8 common/tool/selection_tool.cpp (setModifiersState, the disambiguation timer and menu) and the
// main loops, SelectRectArea, SelectPolyArea, SelectMultiple and selectNet of pcbnew/tools/pcb_selection_tool.cpp and
// eeschema/tools/sch_selection_tool.cpp.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};

use kelvin_engine::core::PickGeometry;

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_render::Handle;
use rune::{Drag, El, Key, KeyEvent, LineCap, Mods, Phase, Shape, Tx, canvas};

use super::super::{State, View};
use super::{board, clarify, edit, editor, filter, per_point, screen, world};

pub(super) const DRAG_SLOP: f32 = 4.0;
const DISAMBIGUATION_DELAY: f64 = 0.5;
const BUSY_DELAY: f64 = 0.1;
const HEADLESS_PICK_WAIT: f64 = 0.5;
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

enum Stage {
    Warm(Receiver<()>),
    Guess(Receiver<board::Decided>, Arc<PickGeometry>, V2),
}

struct Pending {
    at: [f32; 2],
    mods: Modifiers,
    since: f64,
    stage: Stage,
}

struct CellDrag {
    table: usize,
    anchor: V2,
    base: HashSet<Kiid>,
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
    cells: Option<CellDrag>,
    area: Option<Modifiers>,
    pub lasso: Option<Lasso>,
    pub clarify: Option<clarify::Menu>,
    pub filter: filter::Filters,
    pub filter_open: bool,
    pub entered: Option<Kiid>,
    pub autostart: Option<super::sheet_draw::Kind>,
    pub cursor: rune::Cursor,
    pub hover: Option<super::hover::Hovered>,
    pub panning: bool,
    pub grip: Option<super::point_edit::Target>,
    pending: Option<Pending>,
}

impl Select {
    pub fn cancel(&mut self) {
        self.press = None;
        self.pending = None;
        self.cells = None;
        self.area = None;
        self.lasso = None;
        self.clarify = None;
    }

    pub fn at_rest(&self) -> bool {
        self.press.is_none() && self.pending.is_none() && self.cells.is_none() && self.area.is_none() && self.lasso.is_none() && self.clarify.is_none()
    }

    pub fn press_due(&self) -> Option<f64> {
        self.press.as_ref().map(|p| p.due)
    }

    pub fn busy(&self, now: f64) -> bool {
        self.pending.as_ref().is_some_and(|pending| now >= pending.since + BUSY_DELAY)
    }
}

const DRAG_SELECT: i32 = 0;
const DRAG_ANY: i32 = -2;

pub fn drag_moves(s: &mut State, start: [f32; 2]) -> bool {
    let setting = s.ui.common.input_mouse_left;
    if setting == DRAG_SELECT {
        return false;
    }
    if setting == DRAG_ANY {
        if let Some(id) = edit::unselected_under(s, start) {
            s.set_selection(HashSet::from([id]));
        }
    }
    edit::hovers(s, start) || !s.shown_selection().is_empty() && edit::grips(s, start)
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
            s.tools.select.pending = None;
            if s.tools.select.clarify.take().is_some() {
                s.emphasize();
                return;
            }
            s.tools.select.press = Some(Press { at: [d.x, d.y], due: tx.clock() + DISAMBIGUATION_DELAY, mods });
            tx.wake_at(tx.clock() + DISAMBIGUATION_DELAY);
            tx.live_only();
        }
        Phase::Move if s.tools.select.cells.is_some() => update_cells(s, world(s, [d.x, d.y])),
        Phase::Move if s.ui.marquee.is_some() => s.ui.marquee = Some([d.start_x, d.start_y, d.x, d.y]),
        Phase::Move if d.dx.hypot(d.dy) > DRAG_SLOP && s.tools.select.press.take().is_some() => {
            s.finish_board_rebuild();
            let start = [d.start_x, d.start_y];
            if !mods.any() && super::point_edit::begin(s, start) {
                super::moved(s, [d.x, d.y], tx);
            } else if begin_cells(s, start, mods) {
                update_cells(s, world(s, [d.x, d.y]));
            } else if !mods.any() && drag_moves(s, start) {
                edit::start(s, start, true);
                super::moved(s, [d.x, d.y], tx);
            } else {
                start_area(s, d, mods);
            }
        }
        Phase::Move => tx.live_only(),
        Phase::Up if s.tools.select.cells.take().is_some() => {
            s.stage_inspector();
            s.probe_other = true;
        }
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
                _ if pressed.is_some() && mods.highlight_net && toggle_cell(s, [d.x, d.y]) => {}
                _ if pressed.is_some() && mods.additive && extend_cells(s, [d.x, d.y]) => {}
                _ if pressed.is_some() && mods.highlight_net => s.highlight_net_at([d.x, d.y]),
                _ if pressed.is_some() => pick(s, [d.x, d.y], mods),
                _ => {}
            }
        }
    }
}

fn selected_cells(s: &State) -> Option<usize> {
    let host = board::host(s).filter(|host| !host.footprint_editor)?;
    let mut table = None;
    for id in &s.selected {
        let (t, _) = board::cell_of(host.board, *id)?;
        if table.is_some_and(|known| known != t) {
            return None;
        }
        table = Some(t);
    }
    table
}

fn begin_cells(s: &mut State, start: [f32; 2], mods: Modifiers) -> bool {
    if s.ui.view != View::Board {
        return false;
    }
    let only_cells = s.selected.is_empty() || s.selected.iter().all(|id| board::host(s).is_some_and(|host| board::cell_of(host.board, *id).is_some()));
    if !only_cells {
        return false;
    }
    let anchor = world(s, start);
    let Some((table, _)) = board::cell_at(s, anchor, 0) else { return false };
    s.tools.select.cells = Some(CellDrag { table, anchor, base: s.selected.clone(), mods });
    true
}

fn update_cells(s: &mut State, at: V2) {
    let Some(drag) = s.tools.select.cells.as_ref() else { return };
    let Some(host) = board::host(s) else { return };
    let (inside, all) = (board::cells_between(host.board, drag.table, board::mirror(s, drag.anchor), board::mirror(s, at)), board::table_cell_ids(host.board, drag.table));
    let (mods, base) = (drag.mods, &drag.base);
    let mut selection: HashSet<Kiid> = s.selected.iter().copied().filter(|id| !all.contains(id)).collect();
    for id in all {
        let was = base.contains(&id);
        let take = if inside.contains(&id) { !mods.drag_subtractive && (!mods.exclusive_or || !was) } else { was && (mods.additive || mods.drag_subtractive || mods.exclusive_or) };
        if take {
            selection.insert(id);
        }
    }
    if selection != s.selected {
        s.set_selection(selection);
    }
}

fn extend_cells(s: &mut State, point: [f32; 2]) -> bool {
    let Some(table) = selected_cells(s) else { return false };
    let at = world(s, point);
    let Some(host) = board::host(s) else { return false };
    let Some((clicked_table, clicked)) = board::cell_at(s, at, 0) else { return false };
    if clicked_table != table {
        return false;
    }
    let first = s.selected.iter().filter_map(|id| board::cell_of(host.board, *id)).map(|(_, cell)| cell).min();
    let (Some(first), Some(clicked_box)) = (first, board::cell_box(host.board, table, clicked)) else { return false };
    let Some(first_box) = board::cell_box(host.board, table, first) else { return false };
    let found = board::cells_between(host.board, table, first_box.center(), clicked_box.center());
    s.set_selection(found.into_iter().collect());
    s.stage_inspector();
    true
}

fn toggle_cell(s: &mut State, point: [f32; 2]) -> bool {
    if selected_cells(s).is_none() {
        return false;
    }
    let at = world(s, point);
    let Some(host) = board::host(s) else { return false };
    let Some((table, cell)) = board::cell_at(s, at, 0) else { return false };
    let Some(id) = board::table_cell_ids(host.board, table).get(cell).copied() else { return false };
    if selected_cells(s) != Some(table) {
        return false;
    }
    let mut selection = s.selected.clone();
    if !selection.remove(&id) {
        selection.insert(id);
    }
    s.set_selection(selection);
    s.stage_inspector();
    true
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
    let hover_moved = super::hover::update(s, point);
    let grip = super::point_edit::hovered(s);
    let grip_changed = std::mem::replace(&mut s.tools.select.grip, grip) != grip;
    let hover = super::autostart::hover(s, point);
    let hover_changed = std::mem::replace(&mut s.tools.select.autostart, hover) != hover;
    if s.tools.select.lasso.is_none() {
        return hover_changed || grip_changed || hover_moved;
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

pub fn click(s: &mut State, point: [f32; 2], double: bool) {
    if double {
        double_click(s, point, Modifiers::default());
    } else {
        select_point(s, point, Modifiers::default());
    }
}

fn double_click(s: &mut State, point: [f32; 2], mods: Modifiers) {
    s.finish_board_rebuild();
    if s.shown_selection().is_empty() {
        select_point(s, point, mods);
    }
    if s.selected_group().is_some() {
        s.enter_group();
        return;
    }
    let shown = s.shown_selection();
    if let [id] = shown.as_slice()
        && let Some((_, name)) = lone_field(s, *id)
    {
        crate::dialogs::sch::field_properties::open_field(s, &name);
        return;
    }
    if let [id] = shown.as_slice()
        && let Some(name) = field_at(s, *id, world(s, point))
    {
        crate::dialogs::sch::field_properties::open_field(s, &name);
        return;
    }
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

pub fn lone_field(s: &State, id: Kiid) -> Option<(Kiid, String)> {
    use kelvin_engine::sch::screen::SchItem;
    let design = s.engine.as_ref()?.design();
    let screen = s.sheets.as_ref()?.screen(design.schematic.as_ref()?);
    screen.items.iter().find_map(|item| match item {
        SchItem::Symbol(symbol) => symbol.fields.iter().enumerate().find(|&(index, _)| kelvin_engine::sch::field::symbol_field_item_id(symbol.uuid, index) == id).map(|(_, field)| (symbol.uuid, field.display_name())),
        _ => None,
    })
}

fn field_at(s: &State, id: Kiid, at: V2) -> Option<String> {
    use kelvin_engine::sch::bounding_box::{field_shown_text, label_field_bbox, sheet_field_bbox, symbol_field_bbox};
    use kelvin_engine::sch::field::FieldParent;
    use kelvin_engine::sch::label::LabelKind;
    use kelvin_engine::sch::screen::SchItem;
    if s.ui.view != View::Schematic {
        return None;
    }
    let design = s.engine.as_ref()?.design();
    let sheets = s.sheets.as_ref()?;
    let screen = sheets.screen(design.schematic.as_ref()?);
    match screen.items.iter().find(|item| item.uuid() == id)? {
        SchItem::Symbol(symbol) => symbol.fields.iter().find(|field| field.text.visible && symbol_field_bbox(symbol, field, &field.text.text).contains(at)).map(|field| field.display_name()),
        SchItem::Sheet(sheet) => sheet
            .fields
            .iter()
            .find(|field| field.text.visible && sheet_field_bbox(sheet, field, &field_shown_text(field, &field.text.text)).contains(at))
            .map(|field| field.canonical_name(FieldParent::Sheet)),
        SchItem::Label(label) => {
            let parent = if label.kind == LabelKind::Global { FieldParent::GlobalLabel } else { FieldParent::Label };
            label
                .fields
                .iter()
                .find(|field| field.text.visible && !field.text.text.is_empty() && label_field_bbox(label, field, &field_shown_text(field, &field.text.text), &design.drawing).contains(at))
                .map(|field| field.canonical_name(parent))
        }
        _ => None,
    }
}

fn pick(s: &mut State, point: [f32; 2], mods: Modifiers) {
    let now = s.ui.now;
    pick_since(s, point, mods, now);
}

fn pick_since(s: &mut State, point: [f32; 2], mods: Modifiers, since: f64) {
    s.tools.select.pending = None;
    if cfg!(test) || s.ui.view != View::Board {
        select_point(s, point, mods);
        return;
    }
    let (at, accuracy) = (world(s, point), ACCURACY_PIXELS * per_point(s));
    let under = board::under(s, at, accuracy);
    if let Some(warmed) = board::warm_later(s, at, accuracy, &under) {
        s.tools.select.pending = Some(Pending { at: point, mods, since, stage: Stage::Warm(warmed) });
        return;
    }
    board::leave_group_outside(s, at);
    match board::gather_under(s, at, accuracy, mods, &under) {
        board::Gathered::Picked(picked) => choose(s, point, at, mods, picked, |_, _| true, |_, _, _| {}),
        board::Gathered::Guess(guess) => {
            let (decided, geometry) = board::guess_later(s, guess);
            s.tools.select.pending = Some(Pending { at: point, mods, since, stage: Stage::Guess(decided, geometry, at) });
        }
    }
}

fn wait<T>(done: &Receiver<T>, since: f64, now: f64) -> Result<T, TryRecvError> {
    match (rune::is_headless(), now >= since + HEADLESS_PICK_WAIT) {
        (true, false) => Err(TryRecvError::Empty),
        (true, true) => {
            let started = std::time::Instant::now();
            let found = done.recv().map_err(|_| TryRecvError::Disconnected);
            eprintln!("kelvin: headless pick wait {:.3} ms at {:.3} ms", started.elapsed().as_secs_f64() * 1000.0, now * 1000.0);
            found
        }
        (false, _) => done.try_recv(),
    }
}

pub fn take_pick(s: &mut State, tx: &mut Tx) -> bool {
    let Some(pending) = &s.tools.select.pending else { return false };
    let waited = match &pending.stage {
        Stage::Warm(warmed) => wait(warmed, pending.since, s.ui.now).map(|()| None),
        Stage::Guess(decided, ..) => wait(decided, pending.since, s.ui.now).map(Some),
    };
    if matches!(waited, Err(TryRecvError::Empty)) {
        let busy_at = pending.since + BUSY_DELAY;
        tx.wake_at(if rune::is_headless() || s.ui.now >= busy_at { s.ui.now + BUSY_DELAY } else { busy_at });
        return s.ui.now >= busy_at;
    }
    let Some(Pending { at, mods, stage, since }) = s.tools.select.pending.take() else { return false };
    let finished = match (waited, stage) {
        (Ok(Some(decided)), Stage::Guess(_, geometry, world)) => board::finish_later(s, &geometry, decided).map(|picked| (picked, world)),
        _ => None,
    };
    match finished {
        Some((picked, world)) => choose(s, at, world, mods, picked, |_, _| true, |_, _, _| {}),
        None => pick_since(s, at, mods, since),
    }
    true
}

pub fn select_point(s: &mut State, point: [f32; 2], mods: Modifiers) {
    select_point_where(s, point, mods, |_, _| true);
}

pub fn select_point_where(s: &mut State, point: [f32; 2], mods: Modifiers, keep: impl Fn(&State, &Candidate) -> bool) {
    select_point_trimmed(s, point, mods, keep, |_, _, _| {});
}

pub fn select_point_trimmed(s: &mut State, point: [f32; 2], mods: Modifiers, keep: impl Fn(&State, &Candidate) -> bool, trim: impl Fn(&State, V2, &mut Vec<Candidate>)) {
    let at = world(s, point);
    if matches!(s.ui.view, View::Board | View::Footprint) {
        board::leave_group_outside(s, at);
    }
    let picked = editor(s).point(s, at, ACCURACY_PIXELS * per_point(s), mods);
    choose(s, point, at, mods, picked, keep, trim);
}

fn choose(s: &mut State, point: [f32; 2], at: V2, mods: Modifiers, mut picked: Picked, keep: impl Fn(&State, &Candidate) -> bool, trim: impl Fn(&State, V2, &mut Vec<Candidate>)) {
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
            if let [id] = ids[..]
                && !mods.any()
                && super::autostart::start(s, point, id)
            {
                return;
            }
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
    selection.extend(answer["pins"].as_array().into_iter().flatten().filter_map(|pin| Kiid::parse(pin["uuid"].as_str()?)));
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

pub fn table_cells_scene(s: &mut State) {
    table_scene(s, |columns| vec![0, 1, columns, columns + 1]);
}

pub fn table_cell_point_editor_scene(s: &mut State) {
    table_scene(s, |columns| vec![columns + 1]);
}

fn table_scene(s: &mut State, picks: impl FnOnce(usize) -> Vec<usize>) {
    s.set_view(View::Board);
    let Some(layer) = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()) else { return };
    s.engine_call(kelvin_engine::core::Call { command: "board.add_table".into(), args: serde_json::json!({ "layer": layer, "start": [60_000_000, 120_000_000], "end": [150_000_000, 140_000_000] }) });
    let Some(host) = board::host(s) else { return };
    let Some(table) = host.board.drawings.iter().rposition(|drawing| matches!(drawing, kelvin_engine::pcb::item::Drawing::Table(_))) else { return };
    let cells = board::table_cell_ids(host.board, table);
    let columns = match &host.board.drawings[table] {
        kelvin_engine::pcb::item::Drawing::Table(found) => usize::try_from(found.col_count).unwrap_or(1).max(1),
        _ => 1,
    };
    let picked: HashSet<Kiid> = picks(columns).into_iter().filter_map(|k| cells.get(k).copied()).collect();
    s.set_selection(picked);
}

fn cells_overlay(s: &State) -> Vec<El> {
    let Some(host) = board::host(s).filter(|host| !host.footprint_editor && s.ui.view == View::Board) else { return Vec::new() };
    let c = &s.theme.c;
    let mut shape = Shape::new();
    let mut any = false;
    for id in &s.selected {
        let Some((table, cell)) = board::cell_of(host.board, *id) else { continue };
        let Some(b) = board::cell_box(host.board, table, cell) else { continue };
        let (lo, hi) = (b.origin(), b.end());
        let corners: Vec<[f32; 2]> = [lo, V2::new(hi.x, lo.y), hi, V2::new(lo.x, hi.y)].into_iter().map(|p| screen(s, p)).collect();
        shape = shape.fill(corners.clone(), c.accent.alpha(0.18)).stroke_with(corners, true, 1.5, LineCap::Round, c.accent);
        any = true;
    }
    if any { vec![canvas(shape).key("table-cells").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))] } else { Vec::new() }
}

pub fn overlay(s: &State) -> Vec<El> {
    let Some(lasso) = &s.tools.select.lasso else {
        let mut out = cells_overlay(s);
        out.extend(super::hover::overlay(s));
        out.extend(super::point_edit::overlay(s));
        return out;
    };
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
            return crate::test_skip::skipped();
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

    #[test]
    fn with_a_selection_a_click_in_the_empty_box_of_a_footprint_needs_a_direct_hit_unless_the_selection_is_of_that_footprint() {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        s.canvases[crate::shell::BOARD].set_viewport([1200.0, 800.0]);
        let none = Modifiers::default();
        let kept = |s: &State, at: V2| board::point(s, at, 1000.0, none).kept.into_iter().map(|c| c.id).collect::<Vec<_>>();
        let count = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.len();
        let uuid = |s: &State, f: usize| s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints[f].uuid;
        let mut found = None;
        'search: for f in 0..count {
            let Some((lo, hi)) = s.pcb.as_ref().unwrap().footprint_box(f, false) else { continue };
            let Some(other) = (0..count).find(|&g| g != f && !s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints[g].pads.is_empty()) else { continue };
            let steps = 20;
            for i in 0..=steps {
                for j in 0..=steps {
                    let at = V2::new(lo.x + (hi.x - lo.x) * i / steps, lo.y + (hi.y - lo.y) * j / steps);
                    s.set_selection(std::collections::HashSet::new());
                    if kept(&s, at) != [uuid(&s, f)] {
                        continue;
                    }
                    s.set_selection(std::collections::HashSet::from([uuid(&s, other)]));
                    if kept(&s, at).is_empty() {
                        found = Some((f, at));
                        break 'search;
                    }
                }
            }
        }
        s.set_selection(std::collections::HashSet::new());
        let (footprint, at) = found.expect("a footprint has a point in its hull where no part of it is hit");
        let (own, other, pad) = {
            let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
            let other = board.footprints.iter().enumerate().find(|(f, fp)| *f != footprint && fp.pads.first().is_some()).map(|(_, fp)| fp.uuid).unwrap();
            (board.footprints[footprint].uuid, other, board.footprints[footprint].pads.first().map(|pad| pad.uuid))
        };
        s.set_selection(std::collections::HashSet::from([other]));
        assert!(kept(&s, at).is_empty(), "a selection of another footprint: the click needs a direct hit");
        if let Some(pad) = pad {
            s.set_selection(std::collections::HashSet::from([pad]));
            assert_eq!(kept(&s, at), [own], "a selection of one footprint: its box still selects it");
        }
        s.set_selection(std::collections::HashSet::from([other]));
        assert_eq!(board::point(&s, at, 1000.0, Modifiers { additive: true, ..none }).kept.len(), 1, "an additive click does not need the hit");
    }

    #[test]
    fn a_click_in_the_box_of_a_footprint_but_outside_its_hull_does_not_hit_the_footprint() {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        s.canvases[crate::shell::BOARD].set_viewport([1200.0, 800.0]);
        let none = Modifiers::default();
        let mut outside = 0;
        let count = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.len();
        for f in 0..count {
            let (id, corners, hull) = {
                let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
                let (lo, hi) = s.pcb.as_ref().unwrap().footprint_box(f, false).unwrap_or_default();
                let corners = [V2::new(lo.x, lo.y), V2::new(hi.x, lo.y), V2::new(lo.x, hi.y), V2::new(hi.x, hi.y)];
                let hull: Vec<bool> = corners.iter().map(|&at| kelvin_engine::pcb::footprint_hull::hit_test_accurate(board, &board.footprints[f], at, 1000).unwrap_or(true)).collect();
                (board.footprints[f].uuid, corners, hull)
            };
            for (at, inside) in corners.into_iter().zip(hull) {
                if !inside {
                    outside += 1;
                    let picked = board::point(&s, at, 1000.0, none);
                    assert!(!picked.kept.iter().chain(&picked.more).any(|c| c.id == id), "a corner of the box outside the hull does not select the footprint");
                }
            }
        }
        assert!(outside > 0, "some footprint has a box corner outside its hull");
    }

    #[test]
    fn the_distance_of_a_footprint_is_the_distance_to_its_hull_and_nothing_beyond_the_slop() {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
        let slop = 1000.0;
        let mut inside = 0;
        let mut beyond = 0;
        for (f, footprint) in board.footprints.iter().enumerate() {
            let Some((lo, hi)) = s.pcb.as_ref().unwrap().footprint_box(f, false) else { continue };
            let Some(hull) = kelvin_engine::pcb::footprint_hull::bounding_hull(board, footprint) else { continue };
            let (stepx, stepy) = ((hi.x - lo.x) / 8 + 1, (hi.y - lo.y) / 8 + 1);
            let mut at = V2::new(lo.x, lo.y);
            while at.y <= hi.y {
                at.x = lo.x;
                while at.x <= hi.x {
                    let distance = board::footprint_hull_distance(s.pcb.as_ref().unwrap().geometry(), board, f, at, slop).unwrap();
                    if hull.collide_point(at, 0, None, None) {
                        assert_eq!(distance, 0.0, "a point inside the hull is at distance 0");
                        inside += 1;
                    } else if distance > slop {
                        assert_eq!(distance, f64::from(i32::MAX), "no collision within the slop keeps INT_MAX");
                        beyond += 1;
                    }
                    at.x += stepx;
                }
                at.y += stepy;
            }
        }
        assert!(inside > 0 && beyond > 0, "the grid has points inside and beyond ({inside}, {beyond})");
    }

    #[test]
    fn a_footprint_is_hit_in_a_rectangle_only_where_one_of_its_items_on_the_layer_lies() {
        use kelvin_engine::geom::box2::Box2I;
        use kelvin_engine::pcb::footprint_layers::hit_test_on_layer_rect;
        use kelvin_engine::pcb::layer::F_CU;
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
        let footprint = board.footprints.iter().find(|footprint| footprint.pads.iter().any(|pad| pad.padstack.layer_set.contains(F_CU))).expect("a footprint with a pad on F.Cu");
        let pad = footprint.pads.iter().find(|pad| pad.padstack.layer_set.contains(F_CU)).unwrap();
        let bbox = kelvin_engine::pcb::item_bbox::pad_bbox(pad, board.design.max_error);
        let middle = bbox.center();
        let near = bbox;
        let far = Box2I::by_corners(V2::new(middle.x + 500_000_000, middle.y), V2::new(middle.x + 500_001_000, middle.y + 1000));
        assert!(hit_test_on_layer_rect(board, footprint, near, F_CU), "a rectangle over a pad of the layer hits");
        assert!(!hit_test_on_layer_rect(board, footprint, far, F_CU), "a rectangle far away does not");
    }

    #[test]
    fn a_footprint_whose_layer_is_hidden_is_hit_only_where_an_item_on_a_visible_layer_is() {
        use kelvin_engine::pcb::layer::{B_ADHES, B_CU, Lset};
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        s.canvases[crate::shell::BOARD].set_viewport([1200.0, 800.0]);
        let none = Modifiers::default();
        let (id, at) = {
            let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
            let footprint = board.footprints.iter().find(|footprint| footprint.layer != B_CU && !footprint.pads.is_empty() && kelvin_engine::pcb::footprint_layers::layer_bounding_box(board, footprint, Lset::of(&[B_ADHES])).is_none()).expect("a front footprint with nothing on the back adhesive layer");
            (footprint.uuid, footprint.pads[0].pos)
        };
        let hit = |s: &State| {
            let picked = board::point(s, at, 1000.0, none);
            picked.kept.iter().chain(&picked.more).any(|c| c.id == id)
        };
        assert!(hit(&s), "with every layer visible a click on its pad finds the footprint");
        for row in &mut s.doc.layers {
            row.visible = i32::from(row.id.0) == B_ADHES.0;
        }
        assert!(!hit(&s), "with only the back adhesive layer visible no item of the footprint is on a visible layer: the footprint is not hit");
    }

    #[test]
    fn a_visibility_ratio_below_one_drops_the_candidates_that_an_opaque_item_above_hides() {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        s.canvases[crate::shell::BOARD].set_viewport([1200.0, 800.0]);
        let none = Modifiers::default();
        let total = |s: &State, at: V2| {
            let picked = board::point(s, at, 1000.0, none);
            picked.kept.len() + picked.more.len()
        };
        let points: Vec<V2> = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().flat_map(|f| f.pads.iter().map(|p| p.pos)).collect();
        let before: Vec<usize> = points.iter().map(|&at| total(&s, at)).collect();
        s.ui.advanced.pcb_selection_visibility_ratio = 0.9;
        let after: Vec<usize> = points.iter().map(|&at| total(&s, at)).collect();
        assert!(before.iter().zip(&after).all(|(b, a)| a <= b && (*b == 0 || *a >= 1)), "pruning only removes, and never the last candidate");
        assert!(before.iter().zip(&after).any(|(b, a)| a < b), "a pad with a track on the other side loses that track: {before:?} against {after:?}");
    }

    #[test]
    fn the_selection_tool_replaces_a_drawing_tool_and_a_point_selects_the_item_under_the_cursor() {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        s.canvases[crate::shell::BOARD].set_viewport([1200.0, 800.0]);
        s.run(Action::DrawLine);
        assert!(s.tools.active.is_some(), "a drawing tool is active");
        s.run(Action::SelectionTool);
        assert!(s.tools.active.is_none(), "the selection tool takes the place of the drawing tool");
        let centres: Vec<V2> = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().map(|f| f.pos).collect();
        let picked = centres.into_iter().any(|at| {
            let point = screen(&s, at);
            select_point(&mut s, point, Modifiers::default());
            s.selected.len() == 1
        });
        assert!(picked, "a point over one item selects that item and nothing else");
    }

    #[test]
    fn a_drag_in_a_table_selects_the_block_of_cells_shift_click_extends_it_and_merge_cells_runs_on_it() {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        let layer = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()).unwrap();
        s.engine_call(kelvin_engine::core::Call { command: "board.add_table".into(), args: serde_json::json!({ "layer": layer, "start": [0, 0], "end": [90_000_000, 20_000_000] }) });
        let table = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.drawings.iter().position(|d| matches!(d, kelvin_engine::pcb::item::Drawing::Table(_))).expect("the table is drawn");
        let cells = board::table_cell_ids(&s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1, table);
        let columns = match &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.drawings[table] {
            kelvin_engine::pcb::item::Drawing::Table(table) => table.col_count as usize,
            _ => 0,
        };
        assert!(columns >= 2 && cells.len() >= 2 * columns, "the table has at least two rows and two columns: {} cells in {columns} columns", cells.len());
        let centre = |s: &State, k: usize| board::cell_box(&s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1, table, k).unwrap().center();
        let none = Modifiers::default();

        s.set_selection(HashSet::new());
        let first = screen(&s, centre(&s, 0));
        assert!(begin_cells(&mut s, first, none), "a drag that starts in a cell takes the cell selection");
        let end = centre(&s, 1);
        update_cells(&mut s, end);
        s.tools.select.cells = None;
        assert_eq!(s.selected, [cells[0], cells[1]].into_iter().collect::<HashSet<_>>(), "the drag takes the cells between its ends");
        assert_eq!(s.shown_selection().len(), 2);

        let point = screen(&s, centre(&s, columns + 1));
        assert!(extend_cells(&mut s, point), "shift+click extends from the first cell to the clicked one");
        assert_eq!(s.selected, [cells[0], cells[1], cells[columns], cells[columns + 1]].into_iter().collect::<HashSet<_>>());

        s.set_selection(HashSet::new());
        let away = screen(&s, V2::new(-50_000_000, -50_000_000));
        assert!(!begin_cells(&mut s, away, none), "a drag outside a table is the usual box");

        s.set_selection([cells[0], cells[1]].into_iter().collect());
        let ids: Vec<String> = [cells[0], cells[1]].iter().map(ToString::to_string).collect();
        s.engine_call(kelvin_engine::core::Call { command: "board.table_merge_cells".into(), args: serde_json::json!({ "ids": ids }) });
        let merged = match &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.drawings[table] {
            kelvin_engine::pcb::item::Drawing::Table(table) => table.cells[0].col_span,
            _ => 0,
        };
        assert_eq!(merged, 2, "Merge Cells joins the two selected cells");
    }

    #[test]
    fn copy_and_paste_on_selected_cells_fill_the_block_that_the_paste_selection_starts() {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        let layer = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()).unwrap();
        s.engine_call(kelvin_engine::core::Call { command: "board.add_table".into(), args: serde_json::json!({ "layer": layer, "start": [0, 0], "end": [90_000_000, 20_000_000] }) });
        let table = |s: &State| match s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.drawings.iter().rev().find_map(|d| if let kelvin_engine::pcb::item::Drawing::Table(t) = d { Some(t.clone()) } else { None }) {
            Some(found) => found,
            None => panic!("the table is drawn"),
        };
        let found = table(&s);
        let texts: Vec<String> = (0..found.cells.len()).map(|k| format!("c{k}")).collect();
        s.engine_call(kelvin_engine::core::Call { command: "board.edit_table".into(), args: serde_json::json!({ "id": found.uuid.to_string(), "cells": texts }) });
        let found = table(&s);
        let columns = found.col_count as usize;
        let ids: Vec<Kiid> = found.cells.iter().map(|cell| cell.textbox.uuid).collect();
        s.set_selection(ids[..2].iter().copied().collect());
        let text = s.selection_text().expect("the cells copy as a table");
        s.set_selection(std::iter::once(ids[columns + 1]).collect());
        s.paste_text(&text);
        let after = table(&s);
        assert_eq!((after.cells[columns + 1].textbox.text.text.as_str(), after.cells[columns + 2].textbox.text.text.as_str()), ("c0", "c1"), "the cells go into the block of the selected cell");
        assert!(s.tools.active.is_none(), "a paste into cells does not follow the pointer");
    }

    fn ready(view: View) -> Option<State> {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return None;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.canvases[crate::shell::BOARD].set_viewport([1200.0, 800.0]);
        s.canvases[crate::shell::SHEET].set_viewport([1200.0, 800.0]);
        s.set_view(view);
        Some(s)
    }

    fn item_point(s: &State) -> [f32; 2] {
        if s.ui.view == View::Schematic {
            let sheets = s.sheets.as_ref().unwrap();
            let scene = &s.canvases[crate::shell::SHEET].scene;
            let item = sheets.items.iter().find(|item| sheets.item_of(item.handles[0]).is_some() && !sheets.groups.is_group(item.uuid)).unwrap();
            let (lo, hi) = crate::shell::sheets::box_of(scene, item.handles.iter()).unwrap();
            return screen(s, V2::new((lo.x + hi.x) / 2, (lo.y + hi.y) / 2));
        }
        let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
        screen(s, board.footprints.iter().find_map(|f| f.pads.first().map(|p| p.pos)).unwrap())
    }

    #[test]
    fn the_pointer_over_an_item_hovers_it_in_both_editors_and_leaving_it_clears_the_hover() {
        for view in [View::Board, View::Schematic] {
            let Some(mut s) = ready(view) else { return crate::test_skip::skipped() };
            let over = item_point(&s);
            let found = [[0.0, 0.0], [0.0, 3.0], [3.0, 0.0], [-3.0, 0.0], [0.0, -3.0]].into_iter().any(|[dx, dy]| {
                super::super::hover::update(&mut s, [over[0] + dx, over[1] + dy]);
                s.tools.select.hover.is_some()
            });
            assert!(found, "the item under the pointer is hovered in {view:?}");
            assert!(super::super::hover::overlay(&s).is_some(), "the hover has a look in {view:?}");
            assert!(super::super::hover::update(&mut s, [-5000.0, -5000.0]) && s.tools.select.hover.is_none(), "a pointer away from every item clears the hover in {view:?}");
        }
    }

    #[test]
    fn a_tool_that_starts_hides_the_hover_of_the_select_tool() {
        let Some(mut s) = ready(View::Board) else { return crate::test_skip::skipped() };
        let over = item_point(&s);
        super::super::hover::update(&mut s, over);
        assert!(s.tools.select.hover.is_some());
        s.tools.active = Some(super::super::Active::Delete);
        super::super::hover::update(&mut s, over);
        assert!(s.tools.select.hover.is_none(), "a running tool owns the canvas");
    }

    #[test]
    fn a_press_that_moves_under_the_slop_is_a_click_and_one_that_moves_over_it_starts_a_drag_in_both_editors() {
        for view in [View::Board, View::Schematic] {
            let Some(mut s) = ready(view) else { return crate::test_skip::skipped() };
            s.ui.common.input_mouse_left = DRAG_ANY;
            let at = item_point(&s);
            let drag = |phase, dx: f32| {
                let mut d = Drag::at_point(phase, at[0], at[1], 1200.0, 800.0, 1);
                d.x += dx;
                d.dx = dx;
                d
            };
            let started = |s: &State| s.tools.select.press_due().is_none();
            let mut tx = Tx::default();
            primary(&mut s, &drag(Phase::Down, 0.0), &mut tx);
            primary(&mut s, &drag(Phase::Move, DRAG_SLOP - 1.0), &mut tx);
            assert!(!started(&s), "a move of {} points is no drag in {view:?}", DRAG_SLOP - 1.0);
            primary(&mut s, &drag(Phase::Up, DRAG_SLOP - 1.0), &mut tx);
            assert!(s.tools.select.press_due().is_none() && s.tools.active.is_none() && s.ui.marquee.is_none(), "the release is a click in {view:?}");
            s.tools.select.cancel();
            s.set_selection(HashSet::new());

            primary(&mut s, &drag(Phase::Down, 0.0), &mut tx);
            primary(&mut s, &drag(Phase::Move, DRAG_SLOP + 2.0), &mut tx);
            assert!(started(&s), "a move of {} points starts a drag in {view:?}", DRAG_SLOP + 2.0);
        }
    }
}
