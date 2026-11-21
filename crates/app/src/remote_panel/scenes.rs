use super::Phase;
use crate::remote_symbols::scenes::configured;
use crate::shell::{State, View};

pub fn empty(s: &mut State) {
    s.set_view(View::Schematic);
    s.open_remote_panel();
}

pub fn providers(s: &mut State) {
    s.set_view(View::Schematic);
    let tokens = configured(s);
    s.open_remote_panel_with(tokens);
}

pub fn preparing(s: &mut State) {
    providers(s);
    s.remote_panel.as_mut().expect("open").phase = Phase::Preparing;
}

pub fn showing(s: &mut State) {
    providers(s);
    s.remote_panel.as_mut().expect("open").phase = Phase::Showing;
}

pub fn failed(s: &mut State) {
    providers(s);
    let panel = s.remote_panel.as_mut().expect("open");
    panel.notice = Some(("Could not connect to parts.example.test.".to_owned(), true));
}
