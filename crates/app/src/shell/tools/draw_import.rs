// Port of KiCad 10.0.8 pcbnew/tools/drawing_tool.cpp (PlaceImportedGraphics: the dialog, then the imported items that
// follow the cursor until a click places them). The preview is what the command commits: `Engine::import_graphics_preview`.

use kelvin_engine::core::Call;
use kelvin_engine::geom::V2;
use kelvin_engine::pcb::shape::{FillType, ShapeType};
use rune::{El, Shape, canvas};
use serde_json::{Value, json};

use super::draw::{Draw, Kind, halo_stroke};
use super::{Active, editor, screen};
use crate::shell::State;

pub fn open_dialog(s: &mut State) -> bool {
    crate::shell::palette::open_form(s, "board.import_graphics");
    s.ui.palette_open = true;
    let layer = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone());
    if let (Some(form), Some(layer)) = (s.palette.form.as_mut(), layer) {
        form.fill("layer", &layer);
    }
    crate::shell::palette::form::check(s);
    true
}

pub fn begin(s: &mut State, args: Value) {
    let Some(engine) = s.engine.as_ref() else { return };
    let Ok(imported) = engine.import_graphics_preview(&args) else { return };
    let mut d = Draw::new(Kind::ImportGraphics);
    d.import = Some((args, imported));
    s.tools.active = Some(Active::Draw(d));
}

pub fn place(s: &mut State) {
    let Some(Active::Draw(d)) = &s.tools.active else { return };
    let (Some((args, _)), end) = (d.import.as_ref(), d.end) else { return };
    let mut args = args.clone();
    args["at"] = json!([end.x, end.y]);
    s.tools.active = None;
    s.engine_call(Call { command: Kind::ImportGraphics.command().into(), args });
    let added = std::mem::take(&mut s.last_added).into_iter().collect();
    s.set_selection(added);
}

pub fn overlay(s: &State, d: &Draw, mut out: Vec<El>) -> Vec<El> {
    if d.cursor.is_none() {
        return out;
    }
    let Some((args, imported)) = d.import.as_ref() else { return out };
    let Some(max_error) = s.engine.as_ref().map(|engine| engine.design().pcb().design.max_error) else { return out };
    let delta = d.end - imported.anchor;
    let layer = args["layer"].as_str().and_then(|name| s.doc.layers.iter().find(|row| row.name == name));
    let ink_layer = layer.map_or(s.doc.active_layer, |row| row.id);
    let c = &s.theme.c;
    let scale = super::canvas(s).points_per_nm as f32;
    let to_screen = |p: V2| screen(s, editor(s).mirror(s, p + delta));
    let halo = rune::Color { a: 0.7, ..c.ground };
    let ink = rune::Color { a: 0.85, ..s.layer_color(ink_layer) };
    let body = rune::Color { a: 0.3, ..s.layer_color(ink_layer) };
    let mut shape = Shape::new();
    for item in &imported.shapes {
        let base = &item.base;
        let width = (base.stroke.width as f32 * scale).max(1.0);
        let (points, closed) = match base.shape {
            ShapeType::Poly => (base.poly.iter().flatten().flat_map(|chain| chain.points.iter().copied()).collect::<Vec<_>>(), true),
            ShapeType::Bezier => (base.bezier_points(max_error), false),
            _ => (vec![base.start, base.end], false),
        };
        let points: Vec<[f32; 2]> = points.into_iter().map(to_screen).collect();
        if closed && base.fill != FillType::NoFill {
            shape = shape.fill(points.clone(), body);
        }
        shape = halo_stroke(shape, points, closed, width, ink, halo);
    }
    out.push(canvas(shape).key("draw").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
    out
}

pub fn scene(s: &mut State, state: &str) {
    if state == "form" {
        open_dialog(s);
        if let Some(form) = s.palette.form.as_mut() {
            form.fill("file", "logo.svg");
        }
        crate::shell::palette::form::check(s);
        return;
    }
    let Some(layer) = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()) else { return };
    begin(s, json!({ "layer": layer, "file": "logo.svg", "scale": 1.0, "group": true, "fix_discontinuities": true, "tolerance": 1_000_000 }));
    let centre = s.canvases[crate::shell::BOARD].center;
    let at = V2::new((centre[0] + 4.0e6) as i32, (centre[1] - 3.0e6) as i32);
    if let Some(Active::Draw(d)) = &mut s.tools.active {
        d.cursor = Some((at, None));
        d.end = at;
    }
    if state == "commit" {
        place(s);
    }
}
