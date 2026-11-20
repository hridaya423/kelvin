// Port of KiCad 10.0.8 eeschema/tools/sch_editor_control.cpp (SimProbe: a click on a wire or a pin adds the signal to the simulator; SimTune: a click on a symbol adds its tuner).

use rune::{Drag, Phase};
use serde_json::json;

use super::select::{self, ACCURACY_PIXELS, Modifiers};
use super::{Active, editor, per_point, world};
use crate::shell::{State, View};

pub fn start(s: &mut State, tool: Active) {
    if s.simulator.is_some() && matches!(s.ui.view, View::Schematic) {
        s.tools.select.cancel();
        s.tools.active = Some(tool);
    }
}

pub fn primary(s: &mut State, d: &Drag, tune: bool) {
    if matches!(d.phase, Phase::Up) && !d.cancelled() && d.dx.hypot(d.dy) <= select::DRAG_SLOP {
        if tune { tune_click(s, [d.x, d.y]) } else { click(s, [d.x, d.y]) }
    }
}

pub fn click(s: &mut State, point: [f32; 2]) {
    let at = world(s, point);
    let threshold = (ACCURACY_PIXELS * per_point(s)).round() as i64;
    let Some(reply) = s.engine.as_ref().and_then(|engine| engine.query("sim.probe", &json!({ "x": at.x, "y": at.y, "threshold": threshold })).ok()) else { return };
    if let Some(signal) = reply["signal"].as_str() {
        s.simulator_probe(signal);
    }
}

pub fn tune_click(s: &mut State, point: [f32; 2]) {
    let at = world(s, point);
    let picked = editor(s).point(s, at, ACCURACY_PIXELS * per_point(s), Modifiers::default());
    let found = picked.kept.iter().find_map(|candidate| s.doc.components.iter().find(|component| component.symbols.iter().any(|symbol| symbol.id == candidate.id)).map(|component| (component.reference.clone(), candidate.id)));
    if let Some((reference, id)) = found {
        s.simulator_tune(&reference, Some(id));
    }
}
