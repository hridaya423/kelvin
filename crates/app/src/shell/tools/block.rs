// Port of KiCad 10.0.8 pcbnew/tools/pcb_control.cpp PCB_CONTROL::PlaceDesignBlock and PlaceLinkedDesignBlock: one click puts a copy of the design block on the board, its anchor on the grid point.

use kelvin_engine::core::{Call, DocId};
use kelvin_engine::geom::V2;
use rune::{Drag, Mods, Phase};
use serde_json::json;

use super::grid::{self, Snapper};
use super::select::DRAG_SLOP;
use super::{Active, world};
use crate::shell::{State, View};

pub struct Block {
    pub id: String,
    linked: bool,
}

impl Block {
    pub fn label(&self) -> String {
        if self.linked { "click to place another copy of the design block that the group links to".to_owned() } else { format!("click to place the design block {}", self.id) }
    }
}

pub fn start(s: &mut State, id: String, linked: bool) {
    if s.ui.view != View::Board || s.engine.as_ref().is_none_or(|engine| engine.design().board.is_none()) {
        return;
    }
    s.tools.select.cancel();
    s.tools.active = Some(Active::Block(Block { id, linked }));
}

pub fn primary(s: &mut State, d: &Drag, mods: Mods) {
    if !matches!(d.phase, Phase::Up) || d.cancelled() || d.dx.hypot(d.dy) > DRAG_SLOP {
        return;
    }
    let at = world(s, [d.x, d.y]);
    let (at, _) = grid::best_snap(s, at, mods, &mut Snapper::default(), &|_| true);
    place_at(s, at);
}

pub fn place_at(s: &mut State, at: V2) {
    let Some(Active::Block(block)) = s.tools.active.take() else { return };
    let Some(engine) = s.engine.as_ref() else { return };
    let point = json!([at.x, at.y]);
    let call = match block.linked {
        true => Call { command: "design_block.place_linked".into(), args: json!({ "group": block.id, "at": point }) },
        false => Call { command: "design_block.place".into(), args: json!({ "block": block.id, "document": engine.design().name(DocId::Board), "at": point }) },
    };
    s.engine_call(call);
}
