use std::cell::RefCell;
use std::rc::Rc;

use rune::{Cursor, Drag, El, Tx, el, row, text};
use serde_json::json;

use kelvin_engine::core::{Applied, Engine};

use super::engine_away::{Preview, Returned};
use super::State;
use super::chrome::{caps, pill};
use super::keymap::Action;
use crate::theme::{motion, radius, text as ty};

const STEP: f32 = 14.0;
const MAX_TRACK: f32 = 320.0;

struct Entry {
    label: String,
    author: String,
}

type Kept = Rc<(Vec<Entry>, usize)>;

thread_local! {
    static KEPT: RefCell<Option<((usize, u64, usize), Kept)>> = const { RefCell::new(None) };
    static BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(super) fn built() -> usize {
    BUILT.with(std::cell::Cell::get)
}

fn entries(s: &State) -> Option<Kept> {
    let engine = s.engine.as_ref()?;
    let key = (std::ptr::from_ref(engine) as usize, engine.revision(), engine.undo_depth());
    let kept = KEPT.with(|kept| kept.borrow().as_ref().filter(|(at, _)| *at == key).map(|(_, entries)| entries.clone()));
    let kept = match kept {
        Some(kept) => kept,
        None => {
            BUILT.with(|built| built.set(built.get() + 1));
            let history = engine.query("history", &json!({})).ok()?;
            let entries: Vec<Entry> = history["entries"]
                .as_array()?
                .iter()
                .map(|e| Entry {
                    label: e["label"].as_str().unwrap_or_default().to_owned(),
                    author: e["author"]["name"].as_str().unwrap_or("You").to_owned(),
                })
                .collect();
            let applied = history["applied"].as_u64().unwrap_or(0) as usize;
            let kept: Kept = Rc::new((entries, applied));
            KEPT.with(|slot| *slot.borrow_mut() = Some((key, kept.clone())));
            kept
        }
    };
    (!kept.0.is_empty()).then_some(kept)
}

impl State {
    pub(super) fn scrub_to(&mut self, applied: usize) {
        if self.plugin_locks_board() {
            return;
        }
        let Some(depth) = self.engine.as_ref().map(Engine::undo_depth) else { return };
        if depth == applied {
            return;
        }
        if self.may_go_away() && self.history_ready().is_ok() {
            self.send_away(Preview::None, None, move |engine| Returned::Scrubbed(walk_to(engine, applied)));
            return;
        }
        let Some(engine) = self.engine.as_mut() else { return };
        if let Some(step) = walk_to(engine, applied) {
            let board = self.board_change(&step.diff);
            self.refresh(board);
        }
    }
}

fn walk_to(engine: &mut Engine, applied: usize) -> Option<Applied> {
    let mut all: Option<Applied> = None;
    loop {
        let step = match engine.undo_depth().cmp(&applied) {
            std::cmp::Ordering::Greater => engine.undo(),
            std::cmp::Ordering::Less => engine.redo(),
            std::cmp::Ordering::Equal => break,
        };
        let Some(step) = step else { break };
        match all.as_mut() {
            Some(all) => {
                all.revision = step.revision;
                all.description = step.description;
                all.diff.added.extend(step.diff.added);
                all.diff.removed.extend(step.diff.removed);
                all.diff.modified.extend(step.diff.modified);
            }
            None => all = Some(step),
        }
    }
    all
}

fn scrub(n: usize, step: f32) -> impl Fn(&mut State, &mut Drag, &mut Tx) {
    move |s: &mut State, d: &mut Drag, _tx: &mut Tx| {
        let k = ((d.x / step).round().max(0.0) as usize).min(n);
        s.scrub_to(k);
    }
}

pub fn view(s: &State) -> Option<El> {
    let kept = entries(s)?;
    let (entries, applied) = (&kept.0, kept.1);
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
            .pl(crate::theme::step::S3H)
            .pr(8.0)
            .gap(12.0)
            .transition(motion::fade(motion::MODERATE, motion::MODERATE_EXIT))
            .child(text("History").font(ty::LABEL_STRONG).color(c.ink))
            .child(track)
            .child(text(caption).font(ty::LABEL).color(c.ink_muted).max_w(220.0).truncate())
            .child(row().gap(4.0).child(caps(c, &s.keymap.caps(Action::Undo))).child(caps(c, &s.keymap.caps(Action::Redo)))),
    )
}
