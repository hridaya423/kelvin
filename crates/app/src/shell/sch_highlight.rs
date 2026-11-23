// Port of KiCad 10.0.8 eeschema/tools/sch_editor_control.cpp (highlightNet, HighlightNet, ClearHighlight).

use kelvin_engine::sch::common::unescape_string;
use serde_json::json;

use super::{SHEET, State, net_navigator};

const HIT_SLOP_POINTS: f64 = 4.0;

pub fn highlight_net_under_pointer(s: &mut State) {
    let Some(point) = s.ui.pointer else { return };
    highlight_net_at(s, point);
}

pub fn highlight_net_at(s: &mut State, point: [f32; 2]) {
    let Some(name) = connection_name_at(s, point) else { return };
    set_connection(s, name);
}

pub fn hover_net_at(s: &mut State, point: [f32; 2]) {
    let Some(name) = connection_name_at(s, point) else { return };
    if s.sheets.as_ref().is_some_and(|sheets| sheets.highlighted != name) {
        set_connection(s, name);
    }
}

fn connection_name_at(s: &State, point: [f32; 2]) -> Option<String> {
    let canvas = &s.canvases[SHEET];
    let world = canvas.world_at([f64::from(point[0]), f64::from(point[1])]);
    let at = [world[0].round() as i64, world[1].round() as i64];
    let slop = (HIT_SLOP_POINTS / canvas.points_per_nm).round() as i64;
    let (engine, sheets) = (s.engine.as_ref()?, s.sheets.as_ref()?);
    let reply = engine.query("schematic.connection_at", &json!({ "sheet": sheets.current, "at": at, "slop": slop })).ok()?;
    Some(reply["net"].as_str().unwrap_or_default().to_owned())
}

pub fn clear(s: &mut State) {
    set_connection(s, String::new());
}

pub fn set_connection(s: &mut State, name: String) {
    let (Some(engine), Some(sheets)) = (s.engine.as_ref(), s.sheets.as_mut()) else { return };
    let Some(schematic) = engine.design().schematic.as_ref() else { return };
    if name.is_empty() || name != sheets.highlighted {
        sheets.bus_members = false;
    } else {
        sheets.bus_members = !sheets.bus_members;
    }
    sheets.highlight(schematic, engine.project.as_ref(), name);
    s.rebuild_sheet();
    let unescaped = unescape_string(name_of(s));
    let code = s.doc.nets.iter().find(|net| net.code > 0 && (net.name == name_of(s) || net.name == unescaped)).map(|net| net.code);
    if code != s.net && (code.is_none() || s.ui.pcbnew.base.params.cross_probing_auto_highlight) {
        s.set_net(code);
    }
    net_navigator::refresh(s);
}

fn name_of(s: &State) -> &str {
    s.sheets.as_ref().map_or("", |sheets| sheets.highlighted.as_str())
}

pub fn scene(s: &mut State, twice: bool) {
    s.set_view(super::View::Schematic);
    let name = s.engine.as_ref().and_then(|engine| engine.query("schematic.net_navigator", &json!({ "filter": "DATA" })).ok()).and_then(|reply| reply["nets"][0]["net"].as_str().map(str::to_owned));
    let Some(name) = name else { return };
    set_connection(s, name.clone());
    if twice {
        set_connection(s, name);
    }
}
