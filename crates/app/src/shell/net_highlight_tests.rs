use std::path::Path;

use super::{State, View, open};

use crate::test_ref::pic_project as pic_path;

fn wait_for_connectivity(s: &mut State) {
    let started = std::time::Instant::now();
    while s.connecting.is_some() {
        assert!(started.elapsed().as_secs() < 60, "the connectivity was not built in time");
        s.take_connected();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

pub(super) fn opened() -> State {
    let mut s = State::blank();
    s.install(open::open(Path::new(pic_path()), s.look(), None).unwrap());
    s.set_view(View::Board);
    wait_for_connectivity(&mut s);
    s
}







