use super::sim;
use crate::shell::{State, View};

fn opened(s: &mut State) {
    s.set_view(View::Schematic);
    s.open_simulator();
}

pub fn open(s: &mut State) {
    opened(s);
}

pub fn run(s: &mut State) {
    opened(s);
    if s.simulator.is_some() {
        s.simulator_run();
    }
}

pub fn tran(s: &mut State) {
    opened(s);
    if s.simulator.is_some() {
        sim(s).command = rune::TextEdit::new(".tran 1u 10m");
        s.simulator_run();
    }
}

pub fn ac(s: &mut State) {
    opened(s);
    if s.simulator.is_some() {
        sim(s).command = rune::TextEdit::new(".ac dec 20 10 10meg");
        s.simulator_run();
    }
}

pub fn failed(s: &mut State) {
    opened(s);
    if s.simulator.is_some() {
        sim(s).command = rune::TextEdit::new(".bogus");
        s.simulator_run();
    }
}
