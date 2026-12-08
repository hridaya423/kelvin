use std::path::PathBuf;

use kelvin_engine::project::paths::installed_stock_data_path;
use rune::{El, Player, PlayerState, SurfaceFit, Tx, Waker, el, text};

use crate::shell::State;
use crate::theme::{Appearance, motion, text as ty};

pub const FILM_VAR: &str = "KELVIN_INTRO_FILM";
pub const FILM_FOLDER: &str = "intro";
pub const FILM: &str = "kelvin-intro.mp4";
const START_LIMIT: f64 = 1.6;
const HINT_EDGE: f32 = 20.0;

pub struct Intro {
    pub player: Player,
    pub since: Option<f64>,
}

pub fn film() -> Option<PathBuf> {
    let named = std::env::var_os(FILM_VAR).map(PathBuf::from);
    named.or_else(|| installed_stock_data_path().map(|stock| stock.join(FILM_FOLDER).join(FILM))).filter(|path| path.is_file())
}

impl State {
    pub fn start_intro(&mut self) {
        if let Some(path) = film() {
            let player = Player::file(path);
            player.set_muted(true);
            player.play();
            self.intro = Some(Intro { player, since: None });
        }
    }

    pub fn end_intro(&mut self) -> bool {
        match self.intro.take() {
            Some(intro) => {
                intro.player.pause();
                true
            }
            None => false,
        }
    }
}

pub fn wake(s: &State, waker: Waker) {
    if let Some(intro) = &s.intro {
        intro.player.set_waker(waker);
    }
}

pub fn poll(s: &mut State, now: f64, tx: &mut Tx) {
    let Some(intro) = s.intro.as_mut() else { return };
    let since = *intro.since.get_or_insert(now);
    match intro.player.state() {
        PlayerState::Ended | PlayerState::Failed(_) => {
            tx.animated();
            s.end_intro();
        }
        PlayerState::Loading if now - since >= START_LIMIT => {
            s.end_intro();
        }
        PlayerState::Loading => tx.wake_at(since + START_LIMIT),
        _ => {}
    }
}

pub fn view(s: &State, reduced_motion: bool) -> Option<El> {
    let intro = s.intro.as_ref().filter(|_| !reduced_motion)?;
    let porcelain = Appearance::Porcelain.colors();
    let hint = text("Press any key to skip").font(ty::LABEL).color(porcelain.ink_muted);
    Some(
        el().key("intro")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(porcelain.well)
            .role("button")
            .label("Skip the intro film")
            .transition(motion::hand_over())
            .modal(false, |s: &mut State| {
                s.end_intro();
            })
            .no_focus_ring()
            .on_press(|s: &mut State| {
                s.end_intro();
            })
            .child(el().key("intro-film").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).video(&intro.player, SurfaceFit::Fill))
            .child(el().key("intro-hint").pin(None, None, Some(HINT_EDGE), Some(HINT_EDGE)).child(hint)),
    )
}
