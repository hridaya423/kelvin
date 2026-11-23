// Port of KiCad 10.0.8 pcbnew/tools/multichannel_tool.cpp (MULTICHANNEL_TOOL::repeatLayout: without exactly one placement rule area selected, selectItemInteractively asks "Select a reference Rule Area to copy from..." and UpdatePickedItem runs the action again with the picked area selected).

use kelvin_engine::kiid::Kiid;
use rune::{Drag, Phase};
use serde_json::json;

use super::select::{self, ACCURACY_PIXELS, Modifiers};
use super::{Active, editor, per_point, world};
use crate::shell::State;
use crate::shell::keymap::Action;

pub const PROMPT: &str = "Select a reference Rule Area to copy from... · Esc cancels";

pub fn start(s: &mut State) {
    if s.tools.active.is_some() {
        return;
    }
    s.tools.select.cancel();
    s.tools.active = Some(Active::PickArea);
}

pub fn primary(s: &mut State, d: &Drag) {
    if matches!(d.phase, Phase::Up) && !d.cancelled() && d.dx.hypot(d.dy) <= select::DRAG_SLOP {
        click(s, [d.x, d.y]);
    }
}

fn areas(s: &State) -> Vec<Kiid> {
    let Some(engine) = s.engine.as_ref() else { return Vec::new() };
    let Ok(listed) = engine.query("board.multichannel_areas", &json!({})) else { return Vec::new() };
    listed["areas"].as_array().into_iter().flatten().filter_map(|area| Kiid::parse(area["id"].as_str()?)).collect()
}

pub fn click(s: &mut State, point: [f32; 2]) {
    let picked = editor(s).point(s, world(s, point), ACCURACY_PIXELS * per_point(s), Modifiers::default());
    let areas = areas(s);
    let Some(id) = picked.kept.iter().chain(&picked.more).map(|candidate| candidate.id).find(|id| areas.contains(id)) else { return };
    s.tools.active = None;
    s.set_selection([id].into_iter().collect());
    s.run(Action::Command("pcbnew.Multichannel.repeatLayout"));
}
