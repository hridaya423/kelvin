use std::path::Path;

use kelvin_engine::geom::V2;

use super::clipboard::Clip;
use super::keymap::Action;
use super::tools::Active;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";
const STEP: i32 = 10_000_000;

fn loaded() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    Some(s)
}

fn position(s: &State, reference: &str) -> V2 {
    let board = s.engine.as_ref().unwrap().design().pcb();
    board.footprints.iter().find(|f| f.reference() == reference).unwrap().pos
}

fn select(s: &mut State, references: &[&str]) {
    let board = s.engine.as_ref().unwrap().design().pcb();
    let ids = board.footprints.iter().filter(|f| references.contains(&f.reference())).map(|f| f.uuid).collect();
    s.set_selection(ids);
}

fn point(s: &State, at: V2) -> [f32; 2] {
    super::tools::screen(s, at)
}

fn move_cursor(s: &mut State, at: V2) {
    let target = point(s, at);
    super::tools::moved(s, target, &mut rune::Tx::default());
}

fn status(s: &State) -> String {
    super::tools::status(s).unwrap_or_default()
}

fn start_individually(s: &mut State) {
    select(s, &["U1", "U2"]);
    let at = position(s, "U1");
    s.ui.pointer = Some(point(s, at));
    s.run(Action::MoveIndividually);
    assert!(status(s).contains("item 1 of 2"), "{}", status(s));
}

fn current(s: &State) -> &'static str {
    ["U1", "U2"].into_iter().find(|r| s.shown_selection().len() == 1 && s.shown_selection().contains(&s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|f| f.reference() == *r).unwrap().uuid)).unwrap()
}

#[test]
fn move_individually_places_one_item_per_click_and_the_next_item_follows_the_cursor() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    start_individually(&mut s);
    let first = current(&s);
    let second = if first == "U1" { "U2" } else { "U1" };
    let (from_first, from_second) = (position(&s, first), position(&s, second));
    move_cursor(&mut s, from_first + V2::new(STEP, 0));
    super::tools::commit_move(&mut s);
    assert_ne!(position(&s, first), from_first, "the click places the first item");
    assert_eq!(position(&s, second), from_second, "the second item has not moved in the design yet");
    assert!(status(&s).contains("item 2 of 2"), "{}", status(&s));
    assert_eq!(current(&s), second, "the second item is the selection");
    super::tools::commit_move(&mut s);
    assert!(s.tools.active.is_none(), "the last click ends the tool");
    assert_ne!(position(&s, second), from_second, "the click places the second item at the cursor");
    s.run(Action::Undo);
    assert_eq!((position(&s, first), position(&s, second)), (from_first, from_second), "one undo takes back both items");
}

#[test]
fn the_skip_key_puts_the_current_item_back_where_it_started_and_takes_the_next() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    start_individually(&mut s);
    let first = current(&s);
    let second = if first == "U1" { "U2" } else { "U1" };
    let (from_first, from_second) = (position(&s, first), position(&s, second));
    move_cursor(&mut s, from_first + V2::new(STEP, 0));
    s.run(Action::Skip);
    assert_eq!(position(&s, first), from_first, "the skipped item stays");
    assert_eq!(current(&s), second);
    move_cursor(&mut s, from_second + V2::new(0, STEP));
    super::tools::commit_move(&mut s);
    assert!(s.tools.active.is_none());
    assert_eq!(position(&s, first), from_first);
    assert_ne!(position(&s, second), from_second);
    s.run(Action::Undo);
    assert_eq!(position(&s, second), from_second);
}

#[test]
fn escape_puts_back_the_items_that_were_already_placed() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    start_individually(&mut s);
    let first = current(&s);
    let from_first = position(&s, first);
    move_cursor(&mut s, from_first + V2::new(STEP, 0));
    super::tools::commit_move(&mut s);
    assert_ne!(position(&s, first), from_first);
    super::tools::cancel(&mut s);
    assert!(s.tools.active.is_none());
    assert_eq!(position(&s, first), from_first, "cancel reverts the placed item");
}

#[test]
fn move_individually_needs_more_than_one_selected_item() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    select(&mut s, &["U1"]);
    let at = position(&s, "U1");
    s.ui.pointer = Some(point(&s, at));
    s.run(Action::MoveIndividually);
    assert!(s.tools.active.is_none());
}

#[test]
fn move_with_reference_starts_the_move_at_the_picked_point() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    select(&mut s, &["U1"]);
    let from = position(&s, "U1");
    s.ui.pointer = Some(point(&s, from));
    s.run(Action::MoveWithReference);
    assert!(super::tools::picking_reference(&s), "the tool waits for the reference point");
    assert!(status(&s).contains("reference point for move"), "{}", status(&s));
    let reference = from + V2::new(5 * STEP, 0);
    s.ui.pointer = Some(point(&s, reference));
    super::tools::reference_click(&mut s, reference);
    assert!(matches!(s.tools.active, Some(Active::Move(_))), "the move runs after the pick");
    move_cursor(&mut s, reference + V2::new(0, 3 * STEP));
    super::tools::commit_move(&mut s);
    let moved = position(&s, "U1") - from;
    assert!(moved.x.abs() < STEP, "the footprint follows the cursor from the picked point: {moved:?}");
    assert!(moved.y > 2 * STEP && moved.y < 4 * STEP, "{moved:?}");
}

#[test]
fn copy_with_reference_puts_the_picked_point_at_the_origin_of_the_copied_text() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    select(&mut s, &["U1"]);
    let from = position(&s, "U1");
    s.ui.pointer = Some(point(&s, from));
    s.run(Action::CopyWithReference);
    assert!(super::tools::picking_reference(&s));
    let reference = from + V2::new(STEP, STEP);
    s.ui.pointer = Some(point(&s, reference));
    super::tools::reference_click(&mut s, reference);
    assert!(s.tools.active.is_none());
    let Some(Clip::CopyAt { at, .. }) = s.clipboard else { panic!("the copy waits with its reference point") };
    let plain = s.selection_text().unwrap();
    let referenced = s.selection_text_at(Some(at)).unwrap();
    assert_ne!(plain, referenced, "the reference point changes where the copied footprint sits");
}

#[test]
fn move_on_a_selected_footprint_text_moves_the_text_alone_and_one_undo_takes_it_back() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    let field = |s: &State| {
        let footprint = s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|f| f.reference() == "U1").unwrap().clone();
        (footprint.pos, footprint.fields[0].text.uuid, footprint.fields[0].text.base.pos)
    };
    let (footprint_at, id, from) = field(&s);
    s.set_selection([id].into_iter().collect());
    s.ui.pointer = Some(point(&s, from));
    s.run(Action::Move);
    assert!(matches!(s.tools.active, Some(Active::Move(_))), "the move tool starts on the selected text");
    move_cursor(&mut s, from + V2::new(STEP, 2 * STEP));
    super::tools::commit_move(&mut s);
    let (after_footprint, _, after) = field(&s);
    assert_eq!(after_footprint, footprint_at, "the footprint stays");
    let moved = after - from;
    assert!((moved.x - STEP).abs() < STEP / 4 && (moved.y - 2 * STEP).abs() < STEP / 4, "the text follows the cursor to the grid: {moved:?}");
    s.run(Action::Undo);
    assert_eq!(field(&s).2, from, "one undo takes the text back");
}

#[test]
fn a_selected_footprint_drags_its_own_texts_and_a_selected_text_drags_only_itself() {
    use super::tools::{Editor, editor};
    use std::collections::HashSet;
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    let (footprint, text) = {
        let footprint = s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|f| f.reference() == "U1").unwrap().clone();
        (footprint.uuid, footprint.fields[0].text.uuid)
    };
    s.set_selection([footprint].into_iter().collect());
    let whole: HashSet<_> = editor(&s).moving(&s).handles.into_iter().collect();
    s.set_selection([text].into_iter().collect());
    let alone: HashSet<_> = editor(&s).moving(&s).handles.into_iter().collect();
    assert!(!alone.is_empty(), "the text has something to draw while it moves");
    assert!(alone.is_subset(&whole), "the footprint carries its text along");
    assert!(whole.len() > alone.len(), "the footprint moves more than its text");
}
