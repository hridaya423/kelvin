// Port of KiCad 10.0.8 pcbnew/tools/pcb_control.cpp PCB_CONTROL::PlaceDesignBlock and PlaceLinkedDesignBlock: the boxes of the design block follow the pointer, one click puts a copy of the design block on the board, its anchor on the grid point, and the placed items are selected.

use kelvin_engine::core::{Call, DocId};
use kelvin_engine::geom::V2;
use rune::{Drag, El, LineCap, Mods, Phase, Shape, canvas};
use serde_json::{Value, json};

use super::grid::{self, Snapper};
use super::select::DRAG_SLOP;
use super::{Active, editor, screen, world};
use crate::shell::{State, View};

pub struct Block {
    pub id: String,
    linked: bool,
    layout: Option<Layout>,
    cursor: Option<V2>,
}

struct Layout {
    reference: V2,
    boxes: Vec<[i64; 4]>,
}

impl Layout {
    fn of(info: &Value) -> Option<Layout> {
        let [x, y] = info["reference"].as_array()?.as_slice() else { return None };
        let boxes = info["boxes"]
            .as_array()?
            .iter()
            .filter_map(|b| {
                let b = b.as_array()?;
                Some([b.first()?.as_i64()?, b.get(1)?.as_i64()?, b.get(2)?.as_i64()?, b.get(3)?.as_i64()?])
            })
            .collect();
        Some(Layout { reference: V2::new(x.as_i64()? as i32, y.as_i64()? as i32), boxes })
    }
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
    let layout = if linked { None } else { s.engine.as_ref().and_then(|engine| engine.query("design_block.layout", &json!({ "block": id })).ok()).and_then(|info| Layout::of(&info)) };
    s.tools.active = Some(Active::Block(Block { id, linked, layout, cursor: None }));
}

pub fn moved(s: &mut State, point: [f32; 2], mods: Mods) -> bool {
    let at = world(s, point);
    let (at, _) = grid::best_snap(s, at, mods, &mut Snapper::default(), &|_| true);
    let Some(Active::Block(block)) = s.tools.active.as_mut() else { return false };
    block.cursor = Some(at);
    true
}

pub fn overlay(s: &State, block: &Block) -> Vec<El> {
    let (Some(layout), Some(cursor)) = (&block.layout, block.cursor) else { return Vec::new() };
    let cursor = editor(s).mirror(s, cursor);
    let delta = (i64::from(cursor.x) - i64::from(layout.reference.x), i64::from(cursor.y) - i64::from(layout.reference.y));
    let color = s.theme.c.accent;
    let mut shape = Shape::new();
    for [x, y, width, height] in &layout.boxes {
        let corner = |dx: i64, dy: i64| screen(s, editor(s).mirror(s, V2::new((x + dx + delta.0) as i32, (y + dy + delta.1) as i32)));
        shape = shape.stroke_with(vec![corner(0, 0), corner(*width, 0), corner(*width, *height), corner(0, *height)], true, 1.5, LineCap::Butt, color);
    }
    vec![canvas(shape).key("block-ghost").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))]
}

pub fn primary(s: &mut State, d: &Drag, mods: Mods) {
    if !matches!(d.phase, Phase::Up) || d.cancelled() || d.dx.hypot(d.dy) > DRAG_SLOP {
        return;
    }
    let at = world(s, [d.x, d.y]);
    let (at, _) = grid::best_snap(s, at, mods, &mut Snapper::default(), &|_| true);
    place_at(s, editor(s).mirror(s, at));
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
    let placed = std::mem::take(&mut s.last_added);
    let held: std::collections::BTreeSet<_> = placed.iter().copied().collect();
    let grouped: std::collections::BTreeSet<_> = s
        .engine
        .as_ref()
        .map(|engine| engine.design().pcb().groups.iter().filter(|group| held.contains(&group.uuid)).flat_map(|group| group.members.iter().copied()).collect())
        .unwrap_or_default();
    s.set_selection(placed.into_iter().filter(|id| !grouped.contains(id)).collect());
}
