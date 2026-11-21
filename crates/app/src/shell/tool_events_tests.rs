use kelvin_engine::kiid::Kiid;
use rune::Tx;

use super::tools::{Active, ToolEvent, dispatch};
use super::{State, View};

fn replay(s: &mut State, events: impl IntoIterator<Item = ToolEvent>) {
    for event in events {
        dispatch(s, event, &mut Tx::default());
    }
}

#[test]
fn recorded_escape_events_unwind_the_stack_in_the_order_of_the_tool_loops() {
    let mut s = State::blank();
    s.ui.view = View::Board;
    s.tools.active = Some(Active::Probe);
    s.set_selection([Kiid::random()].into_iter().collect());

    replay(&mut s, [ToolEvent::Moved([40.0, 25.0]), ToolEvent::Cancel]);
    assert_eq!(s.ui.pointer, Some([40.0, 25.0]));
    assert!(s.tools.active.is_none(), "the first Escape ends the tool");
    assert!(!s.selected.is_empty(), "and leaves the selection");

    replay(&mut s, [ToolEvent::Cancel]);
    assert!(s.selected.is_empty(), "the second Escape clears the selection");
}

#[test]
fn a_recorded_list_gives_the_same_state_as_the_entry_points_of_the_canvas() {
    let run = |through_dispatch: bool| {
        let mut s = State::blank();
        s.ui.view = View::Board;
        s.tools.active = Some(Active::Tune);
        let mut tx = Tx::default();
        if through_dispatch {
            replay(&mut s, [ToolEvent::Moved([7.0, 9.0]), ToolEvent::Cancel]);
        } else {
            super::tools::moved(&mut s, [7.0, 9.0], &mut tx);
            super::tools::cancel(&mut s);
        }
        (s.ui.pointer, s.tools.active.is_none(), s.selected.len())
    };
    assert_eq!(run(true), run(false));
}
