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

#[test]
fn the_delete_tool_removes_the_one_item_under_each_click_and_stays_active() {
    use kelvin_engine::geom::V2;
    use kelvin_engine::sch::screen::SchItem;
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.canvases[super::SHEET].set_viewport([1400.0, 900.0]);
    s.fit(View::Schematic, false);
    let wires = |s: &State| -> Vec<Kiid> {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        s.sheets.as_ref().unwrap().screen(schematic).items.iter().filter_map(|item| match item {
            SchItem::Line(line) => Some(line.uuid),
            _ => None,
        }).collect()
    };
    s.run(super::keymap::Action::DeleteTool);
    assert!(matches!(s.tools.active, Some(Active::Delete)));
    let before = wires(&s);
    let centers: Vec<V2> = {
        let sheets = s.sheets.as_ref().unwrap();
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = sheets.screen(schematic);
        (0..screen.items.len())
            .filter(|&at| matches!(screen.items[at], SchItem::Line(_)))
            .filter_map(|at| sheets.bounds_of(&s.canvases[super::SHEET].scene, at))
            .map(|(low, high)| V2 { x: (low.x + high.x) / 2, y: (low.y + high.y) / 2 })
            .collect()
    };
    let deleted = centers.iter().any(|&middle| {
        let point = super::tools::screen(&s, middle);
        super::tools::delete_at_for_tests(&mut s, point)
    });
    assert!(deleted, "one click on a lone wire deletes it");
    let after = wires(&s);
    assert_eq!(after.len(), before.len() - 1);
    assert!(matches!(s.tools.active, Some(Active::Delete)), "the tool waits for the next click");
}
