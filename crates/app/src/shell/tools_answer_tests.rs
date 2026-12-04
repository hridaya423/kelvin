use kelvin_engine::core::Call;
use rune::{Key, KeyEvent, Mods};
use serde_json::json;

use super::focus_tests::frames;
use super::right_drag_tests::board;
use super::{State, View};

fn shown(rt: &rune::Runtime<State>, key: &str) -> bool {
    rt.elements().into_iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn text(letter: &str) -> KeyEvent {
    KeyEvent { key: Key::Text(letter.to_owned()), mods: Mods::default() }
}

fn command(letter: char, shift: bool) -> KeyEvent {
    KeyEvent { key: Key::Command(letter), mods: Mods { shift, ..super::test_keys::primary() } }
}

fn schematic() -> Option<(rune::Runtime<State>, (f32, f32))> {
    let (mut rt, at) = board()?;
    rt.update(|s: &mut State, _| s.set_view(View::Schematic));
    frames(&mut rt, 30);
    rt.pointer_move(at.0, at.1);
    frames(&mut rt, 2);
    Some((rt, at))
}

#[test]
fn the_wire_tool_shows_its_first_point_in_the_frame_of_the_key() {
    let Some((mut rt, _)) = schematic() else { return crate::test_skip::skipped() };
    assert!(!shown(&rt, "start-mark"));
    rt.key(text("w"));
    rt.frame(1.0 / 120.0);
    assert!(shown(&rt, "start-mark"), "the first point of the wire shows in the frame of W");
    assert!(shown(&rt, "draw-cursor"));
}

#[test]
fn the_line_and_the_circle_of_the_board_show_their_first_point_in_the_frame_of_the_key() {
    for (letter, name) in [('l', "line"), ('c', "circle")] {
        let Some((mut rt, _)) = board() else { return crate::test_skip::skipped() };
        let (x, y) = {
            let canvas = super::layout_tests::rect_of(&rt, &format!("canvas{}", super::BOARD));
            (canvas[0] + canvas[2] / 2.0, canvas[1] + canvas[3] / 2.0)
        };
        rt.pointer_move(x, y);
        frames(&mut rt, 2);
        rt.key(command(letter, true));
        rt.frame(1.0 / 120.0);
        assert!(shown(&rt, "start-mark"), "the {name} tool shows its first point in the frame of the key");
    }
}

#[test]
fn the_via_tool_shows_the_via_that_will_be_placed_in_the_frame_of_the_key() {
    let Some((mut rt, at)) = board() else { return crate::test_skip::skipped() };
    rt.pointer_move(at.0, at.1);
    frames(&mut rt, 2);
    rt.key(command('x', true));
    rt.frame(1.0 / 120.0);
    assert!(shown(&rt, "draw"), "the ring of the via shows while the engine places it");
}

#[test]
fn a_symbol_chosen_with_the_pointer_off_the_canvas_follows_the_last_place_of_the_pointer() {
    let Some((mut rt, at)) = schematic() else { return crate::test_skip::skipped() };
    rt.pointer_move(at.0 + 40.0, at.1 + 30.0);
    frames(&mut rt, 2);
    rt.update(|s: &mut State, _| {
        s.ui.pointer = None;
        super::tools::start_symbol_place_chosen(s, "Device:R".to_owned(), false, false, false, None);
    });
    rt.frame(1.0 / 120.0);
    assert!(shown(&rt, "draw-cursor"), "the tool has a place for the symbol although the canvas lost the hover");
}

#[test]
fn a_footprint_chosen_with_the_pointer_off_the_canvas_goes_to_the_last_place_of_the_pointer() {
    let Some((mut rt, at)) = board() else { return crate::test_skip::skipped() };
    let corner = (at.0 + 200.0, at.1 + 150.0);
    rt.pointer_move(corner.0, corner.1);
    frames(&mut rt, 2);
    let before = rt.state.engine.as_ref().unwrap().design().pcb().footprints.len();
    rt.update(|s: &mut State, _| {
        s.ui.pointer = None;
        super::tools::footprint_chosen(s, "Resistor_SMD:R_0603_1608Metric".to_owned());
    });
    frames(&mut rt, 2);
    let design = rt.state.engine.as_ref().unwrap().design();
    let placed = design.pcb().footprints.last().expect("a footprint is placed");
    assert_eq!(design.pcb().footprints.len(), before + 1);
    let canvas = &rt.state.canvases[super::BOARD];
    let world = canvas.world_at([f64::from(corner.0 - canvas_left(&rt)), f64::from(corner.1 - canvas_top(&rt))]);
    let reach = 5.0 * 1.0e6;
    assert!((f64::from(placed.pos.x) - world[0]).abs() < reach && (f64::from(placed.pos.y) - world[1]).abs() < reach, "the footprint is at {:?}, the pointer was at {world:?}", placed.pos);
}

fn canvas_left(rt: &rune::Runtime<State>) -> f32 {
    super::layout_tests::rect_of(rt, &format!("canvas{}", super::BOARD))[0]
}

fn canvas_top(rt: &rune::Runtime<State>) -> f32 {
    super::layout_tests::rect_of(rt, &format!("canvas{}", super::BOARD))[1]
}

#[test]
fn the_hint_sits_beside_the_pointer_for_the_first_three_uses_of_a_tool_then_stays_in_the_status_bar() {
    let Some((mut rt, _)) = schematic() else { return crate::test_skip::skipped() };
    for use_number in 1..=4 {
        rt.key(text("w"));
        frames(&mut rt, 2);
        assert_eq!(shown(&rt, "tool-hint"), use_number <= 3, "use {use_number} of the wire tool");
        for _ in 0..2 {
            rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
            frames(&mut rt, 2);
        }
        assert!(!shown(&rt, "tool-hint"), "the hint ends with the tool");
    }
}

#[test]
fn the_first_click_takes_the_hint_away() {
    let Some((mut rt, _)) = schematic() else { return crate::test_skip::skipped() };
    rt.key(text("w"));
    frames(&mut rt, 2);
    assert!(shown(&rt, "tool-hint"));
    rt.update(|s: &mut State, _| s.tools.hint.engage());
    frames(&mut rt, 2);
    assert!(!shown(&rt, "tool-hint"), "the status bar keeps the words");
}

#[test]
fn a_hint_never_covers_the_item_that_follows_the_pointer() {
    let Some((mut rt, _)) = schematic() else { return crate::test_skip::skipped() };
    rt.update(|s: &mut State, _| {
        super::tools::start_symbol_place_chosen(s, "Device:R".to_owned(), false, false, false, None);
    });
    frames(&mut rt, 3);
    assert!(!shown(&rt, "tool-hint"), "a placed symbol follows the pointer: its hint stays in the status bar");
}

#[test]
fn an_edit_with_its_result_at_the_pointer_gets_no_toast_and_an_edit_elsewhere_gets_one() {
    let Some((mut rt, _)) = schematic() else { return crate::test_skip::skipped() };
    let before = rt.state.ui.toasts.len();
    rt.update(|s: &mut State, _| {
        let document = super::palette::form::sheet_of(s).0.expect("a sheet is open");
        s.engine_call(Call { command: "wire.add".into(), args: json!({ "document": document, "points": [[50_800, 50_800], [76_200, 50_800]] }) });
    });
    frames(&mut rt, 4);
    assert_eq!(rt.state.ui.toasts.len(), before, "a wire shows where it was drawn: no toast, got {:?}", rt.state.ui.toasts.iter().map(|t| (t.title.clone(), t.detail.clone())).collect::<Vec<_>>());
    rt.update(|s: &mut State, _| {
        s.engine_call(Call { command: "schematic.annotate".into(), args: json!({ "reset": true, "scope": "all", "recursive": true }) });
    });
    frames(&mut rt, 20);
    assert_eq!(rt.state.ui.toasts.len(), before + 1, "an annotate has no place on screen: one toast");
}

#[test]
fn the_in_place_list_holds_the_canvas_commands_and_none_of_the_bulk_ones() {
    for command in ["wire.add", "symbol.place", "item.move", "item.rotate", "board.add_track", "board.add_via", "board_item.flip", "label.add", "sheet.add", "bus.add"] {
        assert!(super::words::answers_in_place(command), "{command} shows its result at the pointer");
    }
    for command in ["schematic.annotate", "board.update_from_schematic", "zone.fill", "board.cleanup_tracks_and_vias", "symbol.assign_footprints", "item.move_to_sheet", "board.import_netlist", "item.delete", "board_item.delete", "item.autoplace_fields"] {
        assert!(!super::words::answers_in_place(command), "{command} has no place on screen");
    }
}

fn pic() -> Option<State> {
    const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";
    if !std::path::Path::new(PIC).is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(super::open::open(std::path::Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[super::BOARD].set_viewport([1200.0, 800.0]);
    s.fit(View::Board, false);
    Some(s)
}

#[test]
fn the_palette_jump_to_a_part_keeps_the_context_and_the_jump_to_a_net_clears_the_old_selection() {
    let Some(mut s) = pic() else { return crate::test_skip::skipped() };
    let part = s.doc.components.iter().position(|c| c.footprint_id.is_some()).expect("a part with a footprint");
    s.travel_to_component(part, false);
    assert!(!s.selected.is_empty());
    let canvas = &s.canvases[super::BOARD];
    let across = canvas.viewport()[0].min(canvas.viewport()[1]) / canvas.points_per_nm;
    assert!(across >= 10.0e6, "the view is {across} nm across: a part with its surroundings, not a zoom into the part");
    let code = s.doc.nets.iter().find(|net| net.code > 0).map(|net| net.code).expect("a net");
    super::palette::go_to_net(&mut s, code);
    assert!(s.selected.is_empty(), "the inspector no longer shows the part of the old selection");
    assert_eq!(s.ui.view, View::Board);
}

#[test]
fn the_checks_panel_waits_as_a_pill_until_something_was_checked() {
    let Some((mut rt, _)) = board() else { return crate::test_skip::skipped() };
    assert!(!rt.state.ui.checks_open, "nothing was checked: the card stays closed");
    frames(&mut rt, 4);
    let right = super::layout_tests::rect_of(&rt, "checks");
    assert!(right[3] <= crate::theme::space::CONTROL + 1.0, "a pill, {} points high", right[3]);
    rt.update(|s: &mut State, _| s.ui.checks_open = true);
    frames(&mut rt, 4);
    let right = super::layout_tests::rect_of(&rt, "checks");
    assert!(right[3] > crate::theme::space::CONTROL + 1.0, "the card opens when a check runs");
}
