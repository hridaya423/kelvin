// Port of KiCad 10.0.8 pcbnew/tools/drawing_tool.cpp (DrawTable: the first corner and the cell grid that follows the
// cursor). The preview is the table that the engine commits: `Engine::table_preview` runs the builder of the command.

use kelvin_render::pcb::paint::{table_borders, textbox_polylines};
use rune::{El, LineCap, Shape, canvas};
use serde_json::{Value, json};

use super::draw::{Draw, halo_stroke, layer};
use super::{editor, screen};
use crate::shell::State;

pub fn args(grid: i64, d: &Draw) -> Option<Value> {
    let &start = d.points.first()?;
    Some(json!({ "start": [start.x, start.y], "end": [d.end.x, d.end.y], "grid": [grid, grid] }))
}

pub fn board_overlay(s: &State, d: &Draw, mut out: Vec<El>) -> Vec<El> {
    if d.cursor.is_none() {
        return out;
    }
    let Some((name, _)) = layer(s, d) else { return out };
    let Some(engine) = s.engine.as_ref() else { return out };
    let mut cache = d.table.borrow_mut();
    if cache.as_ref().is_none_or(|(cached, _)| *cached != name) {
        let args = json!({ "layer": name, "at": [0, 0] });
        *cache = engine.board_table_preview(d.kind().command(), &args).ok().map(|table| (name, table));
    }
    let Some((_, table)) = cache.as_ref() else { return out };
    let Some(first) = table.cells.first().map(|cell| cell.textbox.shape.start) else { return out };
    let shift = d.end - first;
    let scale = super::canvas(s).points_per_nm as f32;
    let to_screen = |p: kelvin_engine::geom::V2| screen(s, editor(s).mirror(s, p + shift));
    let ink = rune::Color { a: 0.9, ..s.layer_color(s.doc.active_layer) };
    let mut shape = Shape::new();
    for (a, b, stroke) in table_borders(table) {
        shape = shape.line(to_screen(a), to_screen(b), (stroke.width as f32 * scale).max(1.0), LineCap::Butt, ink);
    }
    for cell in &table.cells {
        let (lines, pen) = textbox_polylines(&cell.textbox);
        let pen = (pen as f32 * scale).max(1.0);
        for line in lines {
            shape = shape.stroke_with(line.into_iter().map(to_screen).collect::<Vec<_>>(), false, pen, LineCap::Round, ink);
        }
    }
    out.push(canvas(shape).key("draw").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
    out
}

pub fn overlay(s: &State, d: &Draw, mut out: Vec<El>) -> Vec<El> {
    let Some((name, width)) = layer(s, d) else { return out };
    let Some(mut args) = args(s.grid(), d) else { return out };
    args["layer"] = json!(name);
    let Some(engine) = s.engine.as_ref() else { return out };
    let Ok(table) = engine.table_preview(&args) else { return out };
    let c = &s.theme.c;
    let scale = super::canvas(s).points_per_nm as f32;
    let to_screen = |p: kelvin_engine::geom::V2| screen(s, editor(s).mirror(s, p));
    let halo = rune::Color { a: 0.7, ..c.ground };
    let ink = rune::Color { a: 0.8, ..s.layer_color(s.doc.active_layer) };
    let stroke = (width as f32 * scale).max(1.0);
    let mut shape = Shape::new();
    for cell in &table.cells {
        let (start, end) = (cell.textbox.shape.start, cell.textbox.shape.end);
        let corners = [start, kelvin_engine::geom::V2::new(end.x, start.y), end, kelvin_engine::geom::V2::new(start.x, end.y)].map(to_screen).to_vec();
        shape = halo_stroke(shape, corners, true, stroke, ink, halo);
    }
    out.push(canvas(shape).key("draw").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
    out
}
