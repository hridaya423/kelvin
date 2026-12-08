use std::path::{Path, PathBuf};

use rune::{Cursor, El, col, el, icon, row, spacer, text};
use rune_kit::glyphs;
use serde_json::{Value, json};

use crate::shell::State;
use crate::shell::chrome::surface;
use crate::theme::{motion, radius, size, step, text as ty};

pub const REPOSITORY: &str = "https://github.com/hridaya423/kelvin";
pub const SPONSOR: &str = "https://github.com/sponsors/hridaya423";
const FIRST_AT: u64 = 5;
const LATER: u64 = 10;
const WIDTH: f32 = 320.0;

#[derive(Default)]
pub struct Support {
    pub due: Option<(u64, PathBuf)>,
}

pub fn count_start(dir: &Path) -> Support {
    let held = crate::update_notice::section(dir, "support");
    let number = |key: &str| held.get(key).and_then(Value::as_u64);
    let opens = number("opens").unwrap_or(0).saturating_add(1);
    crate::update_notice::remember_in(dir, "support", "opens", json!(opens));
    let never = held.get("never").and_then(Value::as_bool) == Some(true);
    let due = !never && opens >= number("next").unwrap_or(FIRST_AT);
    Support { due: due.then(|| (opens, dir.to_path_buf())) }
}

impl State {
    pub fn count_start_for_support(&mut self) {
        if crate::dialogs::session_only() || self.start_wizard.is_some() {
            return;
        }
        if let Some(dir) = kelvin_engine::project::user_settings_dir() {
            self.support = count_start(&dir);
        }
    }

    pub fn support_later(&mut self) {
        if let Some((opens, dir)) = self.support.due.take() {
            crate::update_notice::remember_in(&dir, "support", "next", json!(opens.saturating_add(LATER)));
        }
    }

    pub fn support_never(&mut self) {
        if let Some((_, dir)) = self.support.due.take() {
            crate::update_notice::remember_in(&dir, "support", "never", json!(true));
        }
    }

    pub fn support_visit(&mut self, page: &'static str) {
        if !crate::remote_symbols::open_in_browser(page) {
            self.toast("Kelvin", format!("The page could not be opened: {page}"), false);
        }
        self.support_never();
    }
}

fn shown(s: &State) -> bool {
    s.support.due.is_some() && !crate::shell::modal_open(s) && s.intro.is_none() && s.manager.prompt.is_none() && (crate::project_manager::welcome_shown(s) || s.engine.is_some())
}

fn link(s: &State, key: &'static str, label: &'static str, strong: bool) -> El {
    let c = &s.theme.c;
    row().key(key)
        .h(step::S6 + step::S1)
        .px(step::S2)
        .items_center()
        .radius(radius::ROW)
        .hover(c.hover)
        .press(c.pressed)
        .press_scale(motion::PRESS_SCALE)
        .motion(motion::FAST)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
        .focus_ring(2.0, 2.0, c.accent)
        .child(text(label).font(ty::LABEL_STRONG).color(if strong { c.ink } else { c.ink_muted }))
}

pub fn card(s: &State) -> Option<El> {
    if !shown(s) {
        return None;
    }
    let c = &s.theme.c;
    let close = el()
        .key("support-close")
        .size(step::S5, step::S5)
        .center()
        .radius(radius::KEYCAP)
        .hover(c.hover)
        .press(c.pressed)
        .cursor(Cursor::Pointer)
        .role("button")
        .label("Close and remind me later")
        .focus_ring(2.0, 1.0, c.accent)
        .on_press(|s: &mut State| s.support_later())
        .child(icon(&glyphs::CLOSE, step::S3).color(c.ink_muted));
    let primary = link(s, "support-star", "Star on GitHub", true).fill(c.active).on_press(|s: &mut State| s.support_visit(REPOSITORY));
    let sponsor = link(s, "support-sponsor", "Sponsor", true).border(0.5, c.edge).on_press(|s: &mut State| s.support_visit(SPONSOR));
    Some(
        surface(c)
            .key("support-card")
            .w(WIDTH)
            .px(step::S3)
            .py(step::S3)
            .gap(step::S2)
            .role("status")
            .transition(motion::rise(motion::MODERATE, motion::MODERATE_EXIT, size::DOT))
            .child(row().px(step::S1).gap(step::S2).items_center().child(text("Enjoying Kelvin?").font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(close))
            .child(col().px(step::S1).child(text("One person builds it. A star on GitHub or a sponsorship helps it keep going.").font(ty::LABEL).color(c.ink_muted).wrap()))
            .child(row().gap(step::S2).pt(step::S1).child(primary).child(sponsor))
            .child(
                row().gap(step::S1)
                    .child(link(s, "support-later", "Remind me later", false).on_press(|s: &mut State| s.support_later()))
                    .child(link(s, "support-never", "Never show again", false).on_press(|s: &mut State| s.support_never())),
            ),
    )
}

pub fn scene(s: &mut State) {
    crate::project_manager::welcome::scene(s, false);
    s.support = Support { due: Some((FIRST_AT, std::env::temp_dir().join("kelvin-support-scene"))) };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kelvin-support-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn start(dir: &Path) -> State {
        let mut s = State::blank();
        s.support = count_start(dir);
        s
    }

    fn quiet_starts(dir: &Path, from: u64, to: u64) {
        for number in from..=to {
            assert!(start(dir).support.due.is_none(), "start {number}");
        }
    }

    #[test]
    fn the_fifth_start_asks_remind_later_waits_ten_more_and_never_is_for_good() {
        let dir = scratch("count");
        crate::preferences::appearance::save(&dir, crate::theme::Appearance::Cold).unwrap();
        quiet_starts(&dir, 1, 4);
        let mut s = start(&dir);
        assert!(s.support.due.is_some(), "start 5");
        s.support_later();
        assert!(s.support.due.is_none());
        quiet_starts(&dir, 6, 14);
        let mut s = start(&dir);
        assert!(s.support.due.is_some(), "start 15");
        s.support_never();
        quiet_starts(&dir, 16, 40);
        assert_eq!(crate::preferences::appearance::load(&dir), crate::theme::Appearance::Cold, "the other settings of kelvin.json stay");
    }

    #[test]
    fn an_unanswered_card_comes_back_at_the_next_start() {
        let dir = scratch("unanswered");
        quiet_starts(&dir, 1, 4);
        assert!(start(&dir).support.due.is_some());
        assert!(start(&dir).support.due.is_some());
    }

    #[test]
    fn a_broken_settings_file_does_not_stop_the_start() {
        let dir = scratch("broken");
        for text in ["", "not json", "[]", r#"{"support":5}"#, r#"{"support":{"opens":"many","next":null}}"#] {
            std::fs::write(dir.join("kelvin.json"), text).unwrap();
            assert!(start(&dir).support.due.is_none(), "{text}");
            assert_eq!(crate::update_notice::section(&dir, "support")["opens"], 1, "{text}");
        }
    }

    #[test]
    fn a_session_only_run_counts_nothing() {
        let mut s = State::blank();
        s.count_start_for_support();
        assert!(s.support.due.is_none());
    }
}
