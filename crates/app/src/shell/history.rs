use rune::{Cursor, Drag, El, Tx, el, row, text};
use serde_json::json;

use super::{BoardChange, State};
use super::chrome::{caps, pill};
use super::keymap::Action;
use crate::theme::{motion, radius, text as ty};

const STEP: f32 = 14.0;
const MAX_TRACK: f32 = 320.0;

struct Entry {
    label: String,
    author: String,
}

fn entries(s: &State) -> Option<(Vec<Entry>, usize)> {
    let history = s.engine.as_ref()?.query("history", &json!({})).ok()?;
    let entries: Vec<Entry> = history["entries"]
        .as_array()?
        .iter()
        .map(|e| Entry {
            label: e["label"].as_str().unwrap_or_default().to_owned(),
            author: e["author"]["name"].as_str().unwrap_or("You").to_owned(),
        })
        .collect();
    let applied = history["applied"].as_u64().unwrap_or(0) as usize;
    (!entries.is_empty()).then_some((entries, applied))
}

impl State {
    pub(super) fn scrub_to(&mut self, applied: usize) {
        if self.plugin_locks_board() {
            return;
        }
        let Some(engine) = self.engine.as_mut() else { return };
        let mut diffs = Vec::new();
        loop {
            let now = engine.query("history", &json!({})).ok().and_then(|h| h["applied"].as_u64()).unwrap_or(0) as usize;
            let step = match now.cmp(&applied) {
                std::cmp::Ordering::Greater => engine.undo(),
                std::cmp::Ordering::Less => engine.redo(),
                std::cmp::Ordering::Equal => break,
            };
            let Some(step) = step else { break };
            diffs.push(step.diff);
        }
        if !diffs.is_empty() {
            let board = diffs.iter().fold(BoardChange::None, |change, diff| change.and(self.board_change(diff)));
            self.refresh(board);
        }
    }
}

fn scrub(n: usize, step: f32) -> impl Fn(&mut State, &mut Drag, &mut Tx) {
    move |s: &mut State, d: &mut Drag, _tx: &mut Tx| {
        let k = ((d.x / step).round().max(0.0) as usize).min(n);
        s.scrub_to(k);
    }
}

pub fn view(s: &State) -> Option<El> {
    let (entries, applied) = entries(s)?;
    let c = &s.theme.c;
    let n = entries.len();
    let step = (MAX_TRACK / n as f32).min(STEP);
    let track_w = step * n as f32;
    let dots = entries.iter().enumerate().map(|(i, _)| {
        let on = i < applied;
        let dot = el().size(6.0, 6.0).radius(radius::FULL).pin(Some(step * i as f32 + step / 2.0 - 3.0), Some(7.0), None, None);
        if on { dot.fill(c.ink_muted) } else { dot.border(1.0, c.ink_muted.alpha(0.6)) }
    });
    let knob = el().key("history-knob").pin(Some(step * applied as f32 - 1.0), Some(2.0), None, None).size(2.0, 16.0).radius(radius::FULL).fill(c.accent).motion(motion::FAST);
    let track = el()
        .key("history-track")
        .size(track_w, 20.0)
        .cursor(Cursor::Pointer)
        .help("Drag through the history")
        .on_drag(scrub(n, step))
        .child(el().pin(Some(0.0), Some(9.5), Some(0.0), None).h(1.0).fill(c.rule))
        .children(dots)
        .child(knob);
    let current = applied.checked_sub(1).map(|i| &entries[i]);
    let caption = current.map_or_else(|| "Opened".to_owned(), |e| format!("{} \u{b7} {}", e.label, e.author));
    Some(
        pill(c)
            .key("history")
            .pl(14.0)
            .pr(8.0)
            .gap(12.0)
            .transition(motion::fade(motion::MODERATE, motion::MODERATE_EXIT))
            .child(text("History").font(ty::LABEL_STRONG).color(c.ink))
            .child(track)
            .child(text(caption).font(ty::LABEL).color(c.ink_muted).max_w(220.0).truncate())
            .child(row().gap(4.0).child(caps(c, &s.keymap.caps(Action::Undo))).child(caps(c, &s.keymap.caps(Action::Redo)))),
    )
}
