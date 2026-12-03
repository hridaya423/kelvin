// Port of KiCad 10.0.8 pcbnew/tools/vertex_editor_pane.cpp (VERTEX_EDITOR_PANE: the pane that follows the selection and lists the corners of the selected zone or polygon in a grid of X and Y cells; each edited cell applies on its own).

use std::borrow::Cow;

use kelvin_engine::core::Call;
use rune::{Cursor, El, GrowthSpec, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, el, row, spacer, text, text_input};
use rune_kit::{Button, ButtonVariant, ControlSize};
use serde_json::json;

use super::chrome::surface;
use super::model::Units;
use super::palette::form::{exact_length, length_nm};
use super::{State, View};
use crate::theme::{motion, radius, space, text as ty};

const WIDTH: f32 = 300.0;
const HEIGHT: f32 = 380.0;
const ROW_H: f32 = 28.0;
const NUMBER_W: f32 = 44.0;
const EDIT: &str = "vertex-pane-edit";
const ROWS: &str = "vertex-pane-rows";

pub struct VertexPane {
    id: Option<String>,
    rows: Vec<[i64; 2]>,
    active: (usize, usize),
    cell: Option<(usize, usize)>,
    edit: TextEdit,
    status: Option<String>,
}

impl VertexPane {
    fn empty() -> Self {
        Self { id: None, rows: Vec::new(), active: (0, 0), cell: None, edit: TextEdit::new(""), status: None }
    }

    #[cfg(test)]
    pub(super) fn corners(&self) -> &[[i64; 2]] {
        &self.rows
    }

    #[cfg(test)]
    pub(super) fn editing(&self) -> bool {
        self.cell.is_some()
    }
}

fn open_pane(s: &mut State) -> &mut VertexPane {
    s.vertex_pane.as_mut().expect("the corner pane is open")
}

fn cell_key(row: usize, column: usize) -> String {
    format!("vertex-cell-{row}-{column}")
}

fn row_key(row: usize) -> String {
    format!("vertex-row-{row}")
}

fn unit_name(units: Units) -> &'static str {
    match units {
        Units::Mm => "mm",
        Units::Mil => "mil",
        Units::Inch => "in",
    }
}

impl State {
    pub(super) fn toggle_vertex_pane(&mut self) {
        if self.vertex_pane.take().is_some() {
            return;
        }
        self.vertex_pane = Some(Box::new(VertexPane::empty()));
        self.sync_vertex_pane();
    }

    pub(super) fn sync_vertex_pane(&mut self) -> bool {
        if self.vertex_pane.is_none() {
            return false;
        }
        if !matches!(self.ui.view, View::Board | View::Footprint) {
            self.vertex_pane = None;
            return true;
        }
        let selected = self.shown_selection();
        let listed = (selected.len() == 1)
            .then(|| self.engine.as_ref().and_then(|engine| engine.query("board_item.vertices", &json!({ "id": selected[0].to_string() })).ok()))
            .flatten();
        let (id, rows) = match listed {
            Some(listed) => {
                let corners = listed["vertices"].as_array().into_iter().flatten().filter_map(|vertex| Some([vertex[0].as_i64()?, vertex[1].as_i64()?])).collect();
                (Some(selected[0].to_string()), corners)
            }
            None => (None, Vec::new()),
        };
        let pane = open_pane(self);
        if pane.id == id && (pane.cell.is_some() || pane.rows == rows) {
            return false;
        }
        pane.cell = None;
        pane.active = (pane.active.0.min(rows.len().saturating_sub(1)), pane.active.1);
        pane.id = id;
        pane.rows = rows;
        pane.status = None;
        true
    }

    fn vertex_step(&mut self, rows: isize, columns: isize, tx: &mut Tx) {
        let pane = open_pane(self);
        if pane.rows.is_empty() {
            return;
        }
        let column = (pane.active.1 as isize + columns).clamp(0, 1) as usize;
        let row = (pane.active.0 as isize + rows).clamp(0, pane.rows.len() as isize - 1) as usize;
        pane.active = (row, column);
        tx.scroll_into_view(row_key(row));
        tx.focus_when_shown(cell_key(row, column), true);
    }

    pub(super) fn vertex_begin(&mut self, row: usize, column: usize, typed: Option<&str>, tx: &mut Tx) {
        let units = self.doc.cursor.units;
        let pane = open_pane(self);
        if row >= pane.rows.len() {
            return;
        }
        pane.active = (row, column);
        let mut edit = TextEdit::new(typed.map_or_else(|| exact_length(pane.rows[row][column], units), str::to_owned).as_str());
        if typed.is_none() {
            edit.set_selection(0, edit.text.len());
        }
        edit.focused = true;
        pane.edit = edit;
        pane.cell = Some((row, column));
        pane.status = None;
        tx.focus_when_shown(EDIT, true);
    }

    pub(super) fn vertex_commit(&mut self, rows: isize, columns: isize, tx: &mut Tx) {
        let units = self.doc.cursor.units;
        let pane = open_pane(self);
        let Some((row, column)) = pane.cell.take() else { return };
        match length_nm(pane.edit.text.trim(), units) {
            None => pane.status = Some("The text is not a length.".to_owned()),
            Some(nm) if nm != pane.rows[row][column] => {
                let mut corners = pane.rows.clone();
                corners[row][column] = nm;
                let call = Call { command: "board_item.set_vertices".into(), args: json!({ "id": pane.id, "vertices": corners }) };
                match self.engine_apply(call) {
                    Ok(_) => open_pane(self).rows = corners,
                    Err(reason) => open_pane(self).status = Some(reason),
                }
            }
            Some(_) => {}
        }
        self.vertex_step(rows, columns, tx);
    }

    fn vertex_cancel(&mut self, tx: &mut Tx) {
        let pane = open_pane(self);
        if let Some((row, column)) = pane.cell.take() {
            tx.focus_when_shown(cell_key(row, column), true);
        }
    }
}

fn typed_text(ev: &KeyEvent) -> Option<&str> {
    match &ev.key {
        Key::Text(t) if !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt => Some(t.as_str()),
        _ => None,
    }
}

fn cell_keys(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Up => s.vertex_step(-1, 0, tx),
        Key::Down => s.vertex_step(1, 0, tx),
        Key::Left => s.vertex_step(0, -1, tx),
        Key::Right => s.vertex_step(0, 1, tx),
        Key::Enter | Key::Function(2) => {
            let (row, column) = open_pane(s).active;
            s.vertex_begin(row, column, None, tx);
        }
        _ => match typed_text(ev) {
            Some(" ") => {
                let (row, column) = open_pane(s).active;
                s.vertex_begin(row, column, None, tx);
            }
            Some(typed) => {
                let (row, column) = open_pane(s).active;
                s.vertex_begin(row, column, Some(typed), tx);
            }
            None => return false,
        },
    }
    true
}

fn sized(e: El, column: usize) -> El {
    if column == 0 { e.w(NUMBER_W).shrink() } else { e.grow(1.0).min_w(80.0) }
}

fn cell(s: &State, p: &VertexPane, at: usize, column: usize) -> El {
    let c = &s.theme.c;
    let axis = column - 1;
    if p.cell == Some((at, axis)) {
        let input = text_input(&p.edit, ty::FIGURE).color(c.ink)
            .key(EDIT)
            .label(if axis == 0 { "X" } else { "Y" })
            .single_line()
            .px(space::ROW_PAD)
            .py(3.0)
            .radius(radius::TIP)
            .fill(c.well)
            .border(1.0, c.accent)
            .caret(c.accent, c.accent_wash)
            .on_edit(|s: &mut State| &mut open_pane(s).edit)
            .on_input_key(|s: &mut State, ev, tx| {
                match ev.key {
                    Key::Enter => s.vertex_commit(1, 0, tx),
                    Key::Tab => s.vertex_commit(0, if ev.mods.shift { -1 } else { 1 }, tx),
                    Key::Escape => s.vertex_cancel(tx),
                    _ => return false,
                }
                true
            });
        return sized(input, column);
    }
    let shown = exact_length(p.rows[at][axis], s.doc.cursor.units);
    let active = p.active == (at, axis);
    let body = text(shown.clone()).font(ty::FIGURE).color(c.ink).truncate().help_when_truncated(shown.clone());
    sized(row().key(cell_key(at, axis)).h(ROW_H - 2.0).px(space::ROW_PAD).items_center().radius(radius::TIP).child(body), column)
        .fill(if active { c.active } else { rune::Color::TRANSPARENT })
        .hover(c.hover).press(c.pressed)
        .cursor(Cursor::Text)
        .motion(motion::FAST)
        .focusable(active)
        .role("button")
        .label(format!("{} of corner {}: {shown}", if axis == 0 { "X" } else { "Y" }, at + 1))
        .on_press_tx(move |s: &mut State, tx| {
            s.vertex_commit(0, 0, tx);
            if open_pane(s).active == (at, axis) {
                s.vertex_begin(at, axis, None, tx);
            } else {
                open_pane(s).active = (at, axis);
                tx.focus_when_shown(cell_key(at, axis), false);
            }
        })
        .on_key(cell_keys)
}

fn grid_row(s: &State, at: usize) -> El {
    let c = &s.theme.c;
    let Some(p) = s.vertex_pane.as_ref() else { return el() };
    if at >= p.rows.len() {
        return el();
    }
    let number = sized(row().h(ROW_H - 2.0).px(space::ROW_PAD).items_center().child(text(format!("{}", at + 1)).font(ty::FIGURE).color(c.ink_muted)), 0);
    row().h(ROW_H).items_center().px(8.0).border_sides([0.0, 0.0, 0.5, 0.0], c.rule).child(number).child(cell(s, p, at, 1)).child(cell(s, p, at, 2))
}

fn grid_key(_: &State, at: usize) -> Cow<'_, str> {
    Cow::Owned(row_key(at))
}

pub(super) fn overlay(s: &State) -> Option<El> {
    let p = s.vertex_pane.as_ref()?;
    let c = &s.theme.c;
    let k = crate::theme::kit(c);
    let unit = unit_name(s.doc.cursor.units);
    let head = |label: String, column: usize| sized(row().h(30.0).px(space::ROW_PAD).items_center().child(text(label).font(ty::LABEL_STRONG).color(c.ink)), column);
    let header = row().h(30.0).px(8.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.edge).child(head("#".into(), 0)).child(head(format!("X ({unit})"), 1)).child(head(format!("Y ({unit})"), 2));
    let body = if p.id.is_none() {
        col().grow(1.0).center().px(16.0).child(text("Select a zone or a polygon to edit its corners.").font(ty::LABEL).color(c.ink_muted).wrap())
    } else {
        let rows = col().key(ROWS).growth(GrowthSpec::default()).virtual_rows(p.rows.len(), ROW_H, grid_key, grid_row);
        col().grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(rows)
    };
    let close = Button::new("Close").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(|s: &mut State| s.toggle_vertex_pane()).build(&k).key("vertex-pane-close");
    let title = row().h(40.0).px(12.0).items_center().child(text("Edit Corners").font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(close);
    let status = p.status.as_ref().map(|message| row().px(12.0).py(6.0).border_sides([0.5, 0.0, 0.0, 0.0], c.rule).child(text(message.clone()).font(ty::LABEL).color(c.error).wrap()));
    let sheet = surface(c).key("vertex-pane").w(WIDTH).h(HEIGHT).role("dialog").label("Edit Corners").child(title).child(header).child(body).children(status);
    let beside_inspector = if s.ui.panels && s.ui.inspector_open { super::inspector::WIDTH + 8.0 } else { 0.0 };
    Some(el().key("vertex-pane-anchor").pin(None, Some(space::TOOL_STRIP_TOP + space::CONTROL + 8.0), Some(space::EDGE + beside_inspector), None).child(sheet))
}
