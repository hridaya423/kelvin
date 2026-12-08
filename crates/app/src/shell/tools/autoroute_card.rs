use std::collections::VecDeque;

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board_connected_item::ItemRef;
use rune::{Color, Cursor, El, ScrollSpec, Shape, canvas, col, el, row, spacer, text};
use rune_kit::glyphs;
use serde_json::Value;

use super::super::chrome::{Weight, button, icon_button, surface};
use super::super::layers_panel::check_row;
use super::super::{State, View};
use super::draw::{circle, halo_stroke};
use super::route::{hand_over, route_again, stop_autoroute};
use super::{editor, screen};
use crate::theme::{motion, radius, space, text as ty};

const CARD_W: f32 = 320.0;
const LIST_ROWS: f32 = 8.0;
const NECK_RING: f32 = 9.0;
const NECK_DOT: f32 = 2.0;

pub struct Failure {
    net: String,
    reason: String,
    at: V2,
    to: Option<V2>,
    neck: Option<Neck>,
    joined: bool,
}

struct Neck {
    at: V2,
    layer: Option<String>,
    short_um: i64,
    blocker: Option<String>,
}

pub struct AutorouteCard {
    routed: u64,
    failed: Vec<Failure>,
    items: Vec<Kiid>,
    moves: bool,
    depth: usize,
}

impl Failure {
    fn open_neck(&self) -> Option<&Neck> {
        self.neck.as_ref().filter(|_| !self.joined)
    }
}

fn point(value: &Value) -> Option<V2> {
    Some(V2::new(i32::try_from(value[0].as_i64()?).ok()?, i32::try_from(value[1].as_i64()?).ok()?))
}

fn neck(value: &Value) -> Option<Neck> {
    Some(Neck {
        at: point(&value["at"])?,
        layer: value["layer"].as_str().map(str::to_owned),
        short_um: (value["short_nm"].as_i64()?.max(0) + 999) / 1000,
        blocker: value["blocker_net"].as_str().filter(|net| !net.is_empty()).map(str::to_owned),
    })
}

pub fn report(s: &mut State, routed: u64, failed: &[Value]) {
    let failed: Vec<Failure> = failed
        .iter()
        .filter_map(|entry| Some(Failure { net: entry["net"].as_str().unwrap_or_default().to_owned(), reason: entry["reason"].as_str().unwrap_or_default().to_owned(), at: point(&entry["at"])?, to: point(&entry["to"]), neck: neck(&entry["neck"]), joined: false }))
        .collect();
    let depth = s.engine.as_ref().map_or(0, |engine| engine.undo_depth());
    s.tools.autoroute_card = (!failed.is_empty()).then_some(AutorouteCard { routed, failed, items: Vec::new(), moves: false, depth });
}

pub fn follow_board(s: &mut State) {
    let depth = s.engine.as_ref().map_or(0, |engine| engine.undo_depth());
    if s.tools.autoroute_card.as_ref().is_some_and(|card| depth < card.depth) {
        return close(s);
    }
    let Some(card) = s.tools.autoroute_card.as_mut() else { return };
    let Some(design) = s.engine.as_ref().map(|engine| engine.design()) else { return };
    let Some((connectivity, board)) = design.connectivity().zip(design.board.as_ref().map(|(_, board)| &**board)) else { return };
    for failure in card.failed.iter_mut().filter(|failure| failure.neck.is_some()) {
        let pad_at = |at: V2| {
            board.footprints.iter().enumerate().find_map(|(footprint, held)| {
                let pad = held.pads.iter().position(|pad| pad.pos == at && usize::try_from(pad.net).ok().and_then(|net| board.nets.get(net)) == Some(&failure.net))?;
                Some(ItemRef::Pad { footprint: footprint as u32, pad: pad as u32 })
            })
        };
        let joined = match (pad_at(failure.at), failure.to.and_then(pad_at)) {
            (Some(from), Some(to)) => connectivity.connected_items_clean(board, from, false, false).contains(&to),
            _ => !connectivity.unconnected_edges().iter().any(|edge| edge.source_pos == failure.at || edge.target_pos == failure.at),
        };
        failure.joined = joined;
    }
}

pub fn offer_again(s: &mut State, items: Vec<Kiid>, moves: bool) {
    if let Some(card) = s.tools.autoroute_card.as_mut() {
        card.items = items;
        card.moves = moves;
    }
}

pub fn toggle_moves(s: &mut State) {
    if let Some(card) = s.tools.autoroute_card.as_mut() {
        card.moves = !card.moves;
    }
}

pub fn again(s: &mut State) {
    let Some(card) = &s.tools.autoroute_card else { return };
    let (items, moves) = (card.items.clone(), card.moves);
    route_again(s, items, moves);
}

#[cfg(test)]
pub fn moves(s: &State) -> Option<bool> {
    s.tools.autoroute_card.as_ref().filter(|card| !card.items.is_empty()).map(|card| card.moves)
}

pub fn close(s: &mut State) {
    s.tools.autoroute_card = None;
}

pub fn reach(s: &mut State, index: usize) {
    let Some((at, narrow)) = s.tools.autoroute_card.as_ref().and_then(|card| card.failed.get(index)).map(|failure| (failure.at, failure.open_neck().map(|neck| neck.at))) else { return };
    let seen = editor(s).mirror(s, narrow.unwrap_or(at));
    let canvas = &mut s.canvases[super::super::BOARD];
    canvas.fly_to(([f64::from(seen.x), f64::from(seen.y)], canvas.points_per_nm), motion::MODERATE);
    if s.tools.active.is_none() {
        hand_over(s, VecDeque::from([at]));
    }
}

fn why(failure: &Failure) -> String {
    match failure.open_neck() {
        Some(neck) => {
            let place = neck.layer.as_ref().map_or_else(|| "for a via".to_owned(), |layer| format!("on {layer}"));
            let by = neck.blocker.as_ref().map(|net| format!(" by {net}")).unwrap_or_default();
            format!("no room {place}{by} ({} µm)", neck.short_um)
        }
        None if failure.reason.is_empty() => "no route found".to_owned(),
        None => failure.reason.clone(),
    }
}

#[cfg(test)]
fn label(failure: &Failure) -> String {
    if failure.net.is_empty() { why(failure) } else { format!("{} · {}", failure.net, why(failure)) }
}

fn failure_row(s: &State, index: usize, failure: &Failure) -> El {
    let c = &s.theme.c;
    row()
        .key(format!("autoroute-failed-{index}"))
        .h(space::ROW_H)
        .px(space::ROW_PAD)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .cursor(Cursor::Pointer)
        .role("menuitem")
        .hover(c.hover)
        .press(c.pressed)
        .motion(motion::FAST)
        .help(failure.reason.clone())
        .on_press(move |s: &mut State| reach(s, index))
        .children((!failure.net.is_empty()).then(|| text(failure.net.clone()).font(ty::MONO).color(c.ink)))
        .child(text(why(failure)).font(ty::FIGURE).color(c.ink_muted).truncate())
}

pub fn necks(s: &State) -> Vec<(V2, String)> {
    let Some(card) = s.tools.autoroute_card.as_ref().filter(|_| s.ui.view == View::Board) else { return Vec::new() };
    card.failed.iter().filter_map(Failure::open_neck).map(|neck| (neck.at, format!("{} µm too narrow", neck.short_um))).collect()
}

pub fn overlay(s: &State) -> Vec<El> {
    let necks = necks(s);
    if necks.is_empty() {
        return Vec::new();
    }
    let c = &s.theme.c;
    let halo = Color { a: 0.7, ..c.ground };
    let mut shape = Shape::new();
    let mut labels = Vec::new();
    for (i, (at, short)) in necks.into_iter().enumerate() {
        let at = screen(s, editor(s).mirror(s, at));
        shape = shape.fill(circle(at, NECK_DOT), c.warning);
        shape = halo_stroke(shape, circle(at, NECK_RING), true, 1.5, c.warning, halo);
        labels.push(
            row()
                .key(format!("autoroute-neck-{i}"))
                .pin(Some(at[0] + NECK_RING + 4.0), Some(at[1] - 9.0), None, None)
                .px(crate::theme::step::S1H)
                .py(crate::theme::step::HALF)
                .radius(radius::KEYCAP)
                .fill(c.raised)
                .border(0.5, c.edge)
                .child(text(short).font(ty::FIGURE).color(c.ink)),
        );
    }
    let mut out = vec![canvas(shape).key("autoroute-necks").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))];
    out.extend(labels);
    out
}

pub fn running(s: &State) -> bool {
    s.tools.autoroute_run.is_some()
}

fn progress_view(s: &State, done: usize, total: usize) -> El {
    let c = &s.theme.c;
    let share = if total == 0 { 0.0 } else { (done as f32 / total as f32).clamp(0.0, 1.0) };
    let panel = surface(c)
        .key("autoroute-progress")
        .w(CARD_W)
        .padding(4.0)
        .role("status")
        .child(
            row()
                .h(space::ROW_H)
                .px(space::ROW_PAD)
                .items_center()
                .child(text(if total == 0 { "Autoroute: reading the board".to_owned() } else { format!("Autoroute: {done} of {total} connections") }).font(ty::LABEL_STRONG).color(c.ink))
                .child(spacer())
                .child(icon_button(c, "autoroute-stop".into(), &glyphs::CLOSE, 24.0, false).help("Stop (Esc)").label("Stop").on_press(|s: &mut State| {
                    stop_autoroute(s);
                })),
        )
        .child(el().h(2.0).mx(space::ROW_PAD).my(4.0).fill(c.rule).child(el().h(2.0).w((CARD_W - 2.0 * space::ROW_PAD - 8.0) * share).fill(c.ink)));
    row().key("autoroute-row").pin(Some(0.0), Some(space::TOOL_STRIP_TOP + 44.0), Some(0.0), None).justify_center().child(panel)
}

pub fn view(s: &State) -> Option<El> {
    if let Some(run) = s.tools.autoroute_run.as_ref().filter(|_| s.ui.view == View::Board) {
        let (done, total) = run.job.progress();
        return Some(progress_view(s, done, total));
    }
    let card = s.tools.autoroute_card.as_ref()?;
    if s.ui.view != View::Board {
        return None;
    }
    let c = &s.theme.c;
    let head = format!("Autoroute: {} routed, {} failed", card.routed, card.failed.len());
    let rows = card.failed.iter().enumerate().map(|(i, failure)| failure_row(s, i, failure));
    let another = (!card.items.is_empty()).then(|| {
        col()
            .key("autoroute-another")
            .child(el().h(1.0).mx(space::ROW_PAD).my(4.0).fill(c.rule))
            .child(check_row(s, "autoroute-moves", "May move existing tracks", card.moves, Vec::new(), toggle_moves))
            .child(row().px(space::ROW_PAD).py(4.0).justify_end().child(button(&s.theme.kit, "autoroute-again", "Route again", Weight::Secondary).on_press(again)))
    });
    let panel = surface(c)
        .key("autoroute-card")
        .w(CARD_W)
        .padding(4.0)
        .role("region")
        .transition(motion::fade(motion::FAST, motion::FAST_EXIT))
        .child(
            row()
                .h(space::ROW_H)
                .px(space::ROW_PAD)
                .items_center()
                .child(text(head).font(ty::LABEL_STRONG).color(c.ink))
                .child(spacer())
                .child(icon_button(c, "autoroute-close".into(), &glyphs::CLOSE, 24.0, false).help("Close").label("Close").on_press(|s: &mut State| close(s))),
        )
        .child(el().h(1.0).mx(space::ROW_PAD).my(4.0).fill(c.rule))
        .child(col().key("autoroute-failures").max_h(space::ROW_H * LIST_ROWS).scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(24.0).children(rows))
        .children(another);
    Some(row().key("autoroute-row").pin(Some(0.0), Some(space::TOOL_STRIP_TOP + 44.0), Some(0.0), None).justify_center().child(panel))
}

#[cfg(test)]
pub fn summary(s: &State) -> Option<(String, Vec<String>)> {
    let card = s.tools.autoroute_card.as_ref()?;
    Some((format!("Autoroute: {} routed, {} failed", card.routed, card.failed.len()), card.failed.iter().map(label).collect()))
}
