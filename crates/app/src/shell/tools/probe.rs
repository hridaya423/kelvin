// Port of KiCad 10.0.8 eeschema/tools/sch_editor_control.cpp (SimProbe: a click on a wire or a pin adds the signal to the simulator).

use rune::{Drag, Phase};
use serde_json::json;

use super::super::State;
use super::select::{self, ACCURACY_PIXELS};
use super::{Active, per_point, world};

pub fn start(s: &mut State) {
    if s.simulator.is_some() && matches!(s.ui.view, super::super::View::Schematic) {
        s.tools.select.cancel();
        s.tools.active = Some(Active::Probe);
    }
}

pub fn primary(s: &mut State, d: &Drag) {
    if matches!(d.phase, Phase::Up) && !d.cancelled() && d.dx.hypot(d.dy) <= select::DRAG_SLOP {
        click(s, [d.x, d.y]);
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
