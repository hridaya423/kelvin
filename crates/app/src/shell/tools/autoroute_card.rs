use std::collections::VecDeque;

use kelvin_engine::geom::V2;
use rune::{El, col, el, row, spacer, text};
use rune_kit::glyphs;
use serde_json::Value;

use super::super::chrome::{icon_button, surface};
use super::super::{State, View};
use super::route::{hand_over, stop_autoroute};
use super::size_card::menu_row;
use crate::theme::{motion, space, text as ty};

const CARD_W: f32 = 320.0;

pub struct Failure {
    net: String,
    reason: String,
    at: V2,
}

pub struct AutorouteCard {
    routed: u64,
    failed: Vec<Failure>,
}

pub fn report(s: &mut State, routed: u64, failed: &[Value]) {
    let failed: Vec<Failure> = failed
        .iter()
        .filter_map(|entry| {
            let at = V2::new(i32::try_from(entry["at"][0].as_i64()?).ok()?, i32::try_from(entry["at"][1].as_i64()?).ok()?);
            Some(Failure { net: entry["net"].as_str().unwrap_or_default().to_owned(), reason: entry["reason"].as_str().unwrap_or_default().to_owned(), at })
        })
        .collect();
    s.tools.autoroute_card = (!failed.is_empty()).then_some(AutorouteCard { routed, failed });
}

pub fn close(s: &mut State) {
    s.tools.autoroute_card = None;
}

pub fn reach(s: &mut State, index: usize) {
    let Some(at) = s.tools.autoroute_card.as_ref().and_then(|card| card.failed.get(index)).map(|failure| failure.at) else { return };
    let canvas = &mut s.canvases[super::super::BOARD];
    canvas.fly_to(([f64::from(at.x), f64::from(at.y)], canvas.points_per_nm), motion::MODERATE);
    if s.tools.active.is_none() {
        hand_over(s, VecDeque::from([at]));
    }
}

fn label(failure: &Failure) -> String {
    let reason = if failure.reason.is_empty() { "no route found" } else { failure.reason.as_str() };
    if failure.net.is_empty() { reason.to_owned() } else { format!("{} · {reason}", failure.net) }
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
                .child(text(format!("Autoroute: {done} of {total} connections")).font(ty::LABEL_STRONG).color(c.ink))
                .child(spacer())
                .child(icon_button(c, "autoroute-stop".into(), &glyphs::CLOSE, 24.0, false).help("Stop (Esc)").on_press(|s: &mut State| {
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
    let rows = card.failed.iter().enumerate().map(|(i, failure)| menu_row(s, format!("autoroute-failed-{i}"), label(failure), false, move |s: &mut State| reach(s, i)));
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
                .child(icon_button(c, "autoroute-close".into(), &glyphs::CLOSE, 24.0, false).help("Close").on_press(|s: &mut State| close(s))),
        )
        .child(el().h(1.0).mx(space::ROW_PAD).my(4.0).fill(c.rule))
        .child(col().children(rows));
    Some(row().key("autoroute-row").pin(Some(0.0), Some(space::TOOL_STRIP_TOP + 44.0), Some(0.0), None).justify_center().child(panel))
}

#[cfg(test)]
pub fn summary(s: &State) -> Option<(String, Vec<String>)> {
    let card = s.tools.autoroute_card.as_ref()?;
    Some((format!("Autoroute: {} routed, {} failed", card.routed, card.failed.len()), card.failed.iter().map(label).collect()))
}
