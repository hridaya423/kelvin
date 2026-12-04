use std::collections::HashMap;

use kelvin_engine::geom::V2;
use rune::{El, text};

use super::{Active, canvas};
use crate::shell::State;
use crate::shell::chrome;
use crate::theme::text as ty;

const NEAR_USES: u8 = 3;
const CLAUSES: usize = 2;
const OFFSET: [f32; 2] = [20.0, 28.0];
const EDGE: f32 = 8.0;
const CHAR_WIDTH: f32 = 6.5;
const PAD: f32 = 20.0;
const HEIGHT: f32 = 28.0;

#[derive(Default)]
pub struct Hint {
    running: Option<String>,
    uses: HashMap<String, u8>,
    engaged: bool,
}

impl Hint {
    pub fn engage(&mut self) {
        self.engaged = true;
    }
}

fn split(s: &State) -> Option<(String, String)> {
    let line = super::status(s)?;
    let (name, rest) = line.split_once(" \u{b7} ")?;
    Some((name.to_owned(), rest.to_owned()))
}

fn leaves_the_item_free(s: &State) -> bool {
    match &s.tools.active {
        Some(Active::SheetDraw(d)) => !d.has_ghost(),
        Some(Active::Move(_) | Active::PointEdit(_)) | None => false,
        Some(_) => true,
    }
}

pub fn watch(s: &mut State) -> bool {
    if s.tools.active.is_some() {
        super::hover::clear(s);
    }
    let now = if s.tools.active.is_some() { split(s).map(|(name, _)| name) } else { None };
    if now == s.tools.hint.running {
        return false;
    }
    let started = now.is_some() && s.tools.hint.running.is_none();
    let hint = &mut s.tools.hint;
    hint.engaged = false;
    if let Some(name) = &now {
        *hint.uses.entry(name.clone()).or_default() += 1;
    }
    hint.running = now;
    if started && s.ui.pointer.is_none() {
        let point = s.ui.pointer_held.unwrap_or_else(|| {
            let viewport = super::canvas(s).viewport();
            [viewport[0] as f32 / 2.0, viewport[1] as f32 / 2.0]
        });
        super::dispatch(s, super::ToolEvent::Moved(point), &mut rune::Tx::default());
    }
    true
}

pub fn shown(s: &State) -> Option<String> {
    let hint = &s.tools.hint;
    let name = hint.running.as_ref()?;
    if hint.engaged || hint.uses.get(name).copied().unwrap_or(0) > NEAR_USES || !leaves_the_item_free(s) {
        return None;
    }
    let (_, rest) = split(s)?;
    let clauses: Vec<&str> = rest.split("; ").take(CLAUSES).collect();
    Some(clauses.join(" \u{b7} "))
}

fn first_point(s: &State) -> Option<V2> {
    match &s.tools.active {
        Some(Active::SheetDraw(d)) => d.first_point(),
        Some(Active::Draw(d)) => d.first_corner(),
        Some(Active::Route(r)) => r.start_point(),
        _ => None,
    }
}

pub fn place(s: &State, point: [f32; 2], size: [f32; 2], viewport: [f64; 2]) -> [f32; 2] {
    let from = first_point(s).map(|at| super::screen(s, super::editor(s).mirror(s, at)));
    let (right, below) = from.map_or((true, true), |from| (point[0] >= from[0], point[1] >= from[1]));
    let x = if right { point[0] + OFFSET[0] } else { point[0] - OFFSET[0] - size[0] };
    let y = if below { point[1] + OFFSET[1] } else { point[1] - OFFSET[1] - size[1] };
    let room = [(viewport[0] as f32 - size[0] - EDGE).max(EDGE), (viewport[1] as f32 - size[1] - EDGE).max(EDGE)];
    [x.clamp(EDGE, room[0]), y.clamp(EDGE, room[1])]
}

pub fn view(s: &State) -> Option<El> {
    if matches!(&s.tools.active, Some(Active::Route(r)) if r.hud_shown()) {
        return None;
    }
    let words = shown(s)?;
    let point = s.ui.pointer.or(s.ui.pointer_held)?;
    let size = [words.chars().count() as f32 * CHAR_WIDTH + PAD, HEIGHT];
    let [x, y] = place(s, point, size, canvas(s).viewport());
    let c = &s.theme.c;
    Some(chrome::pill(c).key("tool-hint").px(10.0).pin(Some(x), Some(y), None, None).child(text(words).font(ty::LABEL).color(c.ink)))
}
