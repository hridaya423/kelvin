use crate::shell::{State, View};

pub fn open(s: &mut State) {
    s.set_view(View::Board);
    s.open_board_statistics();
}

pub fn options(s: &mut State) {
    open(s);
    if s.board_statistics.is_some() {
        s.board_statistics_option(|o| o.exclude_footprints_without_pads = true);
        s.board_statistics_option(|o| o.subtract_holes_from_board = true);
    }
}
