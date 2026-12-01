use std::collections::HashSet;

use kelvin_engine::core::DocId;

use super::State;
use super::engine_away::Returned;
use super::edit_tail_tests::key_of;
use super::right_drag_tests::board;

#[derive(Clone, Copy, Debug)]
enum Input {
    Key(&'static str),
    Click(f32, f32),
}

const INPUTS: [Input; 9] = [
    Input::Key("pcbnew.InteractiveEdit.rotateCcw"),
    Input::Key("pcbnew.InteractiveEdit.flip"),
    Input::Key("pcbnew.EditorControl.toggleLock"),
    Input::Key("common.Interactive.undo"),
    Input::Click(0.0, 0.0),
    Input::Key("common.Interactive.delete"),
    Input::Key("common.Interactive.undo"),
    Input::Key("common.Interactive.undo"),
    Input::Key("common.Interactive.redo"),
];

fn send(rt: &mut rune::Runtime<State>, input: Input, at: (f32, f32)) {
    match input {
        Input::Key(id) => {
            let event = key_of(&rt.state, id);
            rt.key(event);
        }
        Input::Click(dx, dy) => {
            let (x, y) = (at.0 + dx, at.1 + dy);
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
        }
    }
}

fn settle(rt: &mut rune::Runtime<State>) {
    let mut quiet = 0;
    for _ in 0..20_000 {
        rt.frame(1.0 / 120.0);
        if rt.state.away.is_some() {
            quiet = 0;
            std::thread::sleep(std::time::Duration::from_millis(1));
            continue;
        }
        quiet += 1;
        if quiet == 10 {
            rt.state.finish_board_rebuild();
            return;
        }
    }
    panic!("the engine came back");
}

fn editing(rt: &mut rune::Runtime<State>) {
    rt.state.first_frame = true;
    let footprint = rt.state.engine.as_ref().unwrap().design().pcb().footprints.iter().max_by_key(|f| f.pads.len()).unwrap().uuid;
    rt.state.set_selection(HashSet::from([footprint]));
    rt.frame(1.0 / 120.0);
}

fn board_text(rt: &rune::Runtime<State>) -> String {
    rt.state.engine.as_ref().unwrap().design().render(DocId::Board)
}

#[test]
fn a_command_that_runs_long_holds_a_key_until_it_ends_and_shows_the_progress_cursor_meanwhile() {
    let Some((mut rt, at)) = board() else { return };
    editing(&mut rt);
    rt.pointer_move(at.0, at.1);
    rt.frame(1.0 / 120.0);
    let shown = rt.cursor();
    let before = board_text(&rt);
    let (release, wait) = std::sync::mpsc::channel::<()>();
    rt.state.send_away(super::engine_away::Preview::None, None, move |_| {
        let _ = wait.recv();
        Returned::History(false, None)
    });
    let event = key_of(&rt.state, "pcbnew.InteractiveEdit.rotateCcw");
    rt.key(event);
    for _ in 0..6 {
        rt.frame(1.0 / 120.0);
    }
    assert!(rt.state.away.is_some() && rt.cursor() == shown, "the first 100 ms keep the cursor");
    for _ in 0..18 {
        rt.frame(1.0 / 120.0);
    }
    assert!(rt.state.away.is_some(), "the command still runs");
    assert_eq!(rt.cursor(), rune::Cursor::Progress, "a hold past 100 ms shows that the app is busy");
    release.send(()).unwrap();
    settle(&mut rt);
    assert_eq!(rt.cursor(), shown, "the cursor comes back with the engine");
    assert_ne!(board_text(&rt), before, "the key sent during the command rotated the footprint after it");
    assert_eq!(rt.state.engine.as_ref().unwrap().undo_depth(), 1, "one edit: the rotation");
}

#[test]
fn keys_and_clicks_sent_while_the_engine_is_away_wait_and_end_as_inputs_sent_one_at_a_time() {
    let (Some((mut burst, at)), Some((mut one, _))) = (board(), board()) else { return };
    editing(&mut burst);
    editing(&mut one);
    for input in INPUTS {
        send(&mut burst, input, at);
    }
    burst.frame(1.0 / 120.0);
    assert!(burst.state.away.is_some(), "the first key took the engine to its thread");
    settle(&mut burst);
    for input in INPUTS {
        send(&mut one, input, at);
        settle(&mut one);
    }
    assert_eq!(board_text(&burst), board_text(&one), "the board");
    assert_eq!(burst.state.selected, one.state.selected, "the selection");
    assert_eq!(burst.state.doc.components, one.state.doc.components, "the components");
    assert_eq!(burst.state.doc.nets, one.state.doc.nets, "the nets");
    let depth = |rt: &rune::Runtime<State>| rt.state.engine.as_ref().unwrap().undo_depth();
    assert_eq!(depth(&burst), depth(&one), "the undo depth");
    let toasts = |rt: &rune::Runtime<State>| rt.state.ui.toasts.iter().map(|t| (t.title.clone(), t.detail.clone())).collect::<Vec<_>>();
    assert_eq!(toasts(&burst), toasts(&one), "the toasts");
}

#[derive(Clone, Copy, Debug)]
enum Entry {
    Drag((f32, f32), (f32, f32)),
    Key(&'static str),
    Palette(&'static str),
    Click(f32, f32),
    Text(&'static str),
}

const ENTRIES: [Entry; 7] = [
    Entry::Drag((0.0, 0.0), (40.0, 25.0)),
    Entry::Key("pcbnew.InteractiveEdit.rotateCcw"),
    Entry::Palette("undo"),
    Entry::Click(400.0, 300.0),
    Entry::Click(40.0, 25.0),
    Entry::Key("common.Interactive.delete"),
    Entry::Palette("undo"),
];

fn selected_at(rt: &rune::Runtime<State>) -> (f32, f32) {
    let s = &rt.state;
    let footprint = s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|f| s.selected.contains(&f.uuid)).unwrap().pos;
    let at = super::tools::screen(s, footprint);
    let canvas = super::layout_tests::rect_of(rt, &format!("canvas{}", super::BOARD));
    (canvas[0] + at[0], canvas[1] + at[1])
}

fn enter(rt: &mut rune::Runtime<State>, entry: Entry, at: (f32, f32), from: (f32, f32)) {
    match entry {
        Entry::Drag((ox, oy), (dx, dy)) => {
            let from = (from.0 + ox, from.1 + oy);
            rt.pointer_move(from.0, from.1);
            rt.pointer_down(from.0, from.1);
            for step in 1..=6 {
                let f = step as f32 / 6.0;
                rt.pointer_move(from.0 + dx * f, from.1 + dy * f);
                rt.frame(1.0 / 120.0);
            }
            rt.pointer_up(from.0 + dx, from.1 + dy);
        }
        Entry::Key(id) => send(rt, Input::Key(id), at),
        Entry::Click(dx, dy) => send(rt, Input::Click(dx, dy), from),
        Entry::Text(text) => rt.key(rune::KeyEvent { key: rune::Key::Text(text.to_owned()), mods: rune::Mods::default() }),
        Entry::Palette(text) => {
            let open = key_of(&rt.state, "kelvin.Shell.palette");
            rt.key(open);
            for c in text.chars() {
                rt.key(rune::KeyEvent { key: rune::Key::Text(c.to_string()), mods: rune::Mods::default() });
            }
            rt.key(rune::KeyEvent { key: rune::Key::Enter, mods: rune::Mods::default() });
        }
    }
}

#[test]
fn drops_palette_picks_keys_and_clicks_sent_while_the_engine_is_away_end_as_inputs_sent_one_at_a_time() {
    let (Some((mut burst, at)), Some((mut one, _))) = (board(), board()) else { return };
    for rt in [&mut burst, &mut one] {
        editing(rt);
        rt.state.ui.common.input_mouse_left = -1;
    }
    let from = selected_at(&burst);
    for entry in ENTRIES {
        enter(&mut burst, entry, at, from);
    }
    let mut away = 0;
    for _ in 0..20_000 {
        burst.frame(1.0 / 120.0);
        if burst.state.away.is_some() {
            away += 1;
            std::thread::sleep(std::time::Duration::from_millis(1));
        } else if burst.state.next_step.is_none() && !burst.state.edit_tail_pending() {
            settle(&mut burst);
            break;
        }
    }
    assert!(away > 0, "the drop took the engine to its thread");
    for entry in ENTRIES {
        enter(&mut one, entry, at, from);
        settle(&mut one);
        settle(&mut one);
    }
    assert_eq!(board_text(&burst), board_text(&one), "the board");
    assert_eq!(burst.state.selected, one.state.selected, "the selection");
    assert_eq!(burst.state.doc.components, one.state.doc.components, "the components");
    let depth = |rt: &rune::Runtime<State>| rt.state.engine.as_ref().unwrap().undo_depth();
    assert_eq!(depth(&burst), depth(&one), "the undo depth");
    let toasts = |rt: &rune::Runtime<State>| rt.state.ui.toasts.iter().map(|t| (t.title.clone(), t.detail.clone())).collect::<Vec<_>>();
    assert!(depth(&one) >= 1 && toasts(&one).iter().any(|(title, _)| title == "Move items") && toasts(&one).iter().any(|(title, _)| title.starts_with("Delete")), "the drop and the delete ran: depth {}, {:?}", depth(&one), toasts(&one));
    assert_eq!(toasts(&burst), toasts(&one), "the toasts");
}

const SHEET_INPUTS: [Entry; 7] = [
    Entry::Text("r"),
    Entry::Text("x"),
    Entry::Key("common.Interactive.undo"),
    Entry::Click(0.0, 0.0),
    Entry::Key("common.Interactive.delete"),
    Entry::Key("common.Interactive.undo"),
    Entry::Key("common.Interactive.redo"),
];

fn sheet_editing(rt: &mut rune::Runtime<State>) -> (f32, f32) {
    rt.update(|s: &mut State, _| s.set_view(super::View::Schematic));
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    rt.state.first_frame = true;
    let symbol = rt.state.doc.components.iter().find_map(|c| c.symbols.first().map(|r| r.id)).unwrap();
    rt.state.set_selection(HashSet::from([symbol]));
    rt.frame(1.0 / 120.0);
    let canvas = super::layout_tests::rect_of(rt, &format!("canvas{}", super::SHEET));
    (canvas[0] + canvas[2] / 2.0, canvas[1] + canvas[3] / 2.0)
}

#[test]
fn schematic_keys_and_clicks_sent_while_the_engine_is_away_end_as_inputs_sent_one_at_a_time() {
    let (Some((mut burst, _)), Some((mut one, _))) = (board(), board()) else { return };
    let at = sheet_editing(&mut burst);
    sheet_editing(&mut one);
    for input in SHEET_INPUTS {
        enter(&mut burst, input, at, at);
    }
    burst.frame(1.0 / 120.0);
    assert!(burst.state.away.is_some(), "the rotate key took the engine to its thread on the schematic");
    settle(&mut burst);
    for input in SHEET_INPUTS {
        enter(&mut one, input, at, at);
        settle(&mut one);
    }
    let text = |rt: &rune::Runtime<State>| rt.state.engine.as_ref().unwrap().design().render(DocId::Screen(0));
    assert_eq!(text(&burst), text(&one), "the schematic");
    assert_eq!(burst.state.selected, one.state.selected, "the selection");
    assert_eq!(burst.state.doc.components, one.state.doc.components, "the components");
    let depth = |rt: &rune::Runtime<State>| rt.state.engine.as_ref().unwrap().undo_depth();
    assert_eq!(depth(&burst), depth(&one), "the undo depth");
    let toasts = |rt: &rune::Runtime<State>| rt.state.ui.toasts.iter().map(|t| (t.title.clone(), t.detail.clone())).collect::<Vec<_>>();
    assert_eq!(toasts(&burst), toasts(&one), "the toasts");
}
