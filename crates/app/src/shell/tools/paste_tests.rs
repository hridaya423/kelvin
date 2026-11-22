use rune::Mods;

use super::super::{State, View, open, select_footprints};
use super::{Active, edit, world};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board() -> Option<State> {
    let path = std::path::Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    Some(s)
}

fn count(s: &State) -> usize {
    s.engine.as_ref().unwrap().design().pcb().footprints.len()
}

fn pasted_origin(s: &State, reference: &str) -> kelvin_engine::geom::V2 {
    let engine = s.engine.as_ref().unwrap();
    let footprint = engine.design().pcb().footprints.iter().find(|footprint| footprint.reference() == reference).unwrap();
    footprint.pos
}

fn pasted_position(s: &State) -> (i32, i32) {
    let engine = s.engine.as_ref().unwrap();
    let footprint = engine.design().pcb().footprints.last().unwrap();
    (footprint.pos.x, footprint.pos.y)
}

#[test]
fn pasted_items_follow_the_pointer_a_click_places_them_and_escape_takes_the_paste_back() {
    let Some(mut s) = board() else { return };
    let before = count(&s);
    select_footprints(&mut s, &["U1"]);
    let reference = pasted_origin(&s, "U1");
    let text = s.selection_text_at(Some(reference)).expect("the selection copies");
    s.ui.pointer = Some([700.0, 400.0]);
    s.paste_text(&text);
    assert_eq!(count(&s), before + 1);
    assert!(matches!(s.tools.active, Some(Active::Move(_))), "the pasted footprint follows the pointer");
    assert_eq!(s.shown_selection().len(), 1);

    let target = [820.0, 470.0];
    edit::moved(&mut s, target, Mods::default());
    edit::commit(&mut s);
    assert_eq!(count(&s), before + 1, "the click places the paste once");
    assert!(s.tools.active.is_none());
    let (x, y) = pasted_position(&s);
    let at = world(&s, target);
    assert!((x - at.x).abs() < 1_000_000 && (y - at.y).abs() < 1_000_000, "the footprint is where the click put it: {x} {y} against {at:?}");
    assert_eq!(s.shown_selection().len(), 1, "the placed footprint stays selected");
    s.history_apply(false).unwrap();
    assert_eq!(count(&s), before, "one undo takes the whole paste back");

    s.paste_text(&text);
    assert_eq!(count(&s), before + 1);
    super::cancel(&mut s);
    assert_eq!(count(&s), before, "Esc takes the paste back");
    assert!(s.tools.active.is_none());
}
