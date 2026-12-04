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
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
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

#[test]
fn a_bitmap_on_the_clipboard_pastes_as_a_reference_image_that_follows_the_pointer() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let images = |s: &State| s.engine.as_ref().unwrap().design().pcb().drawings.iter().filter(|drawing| matches!(drawing, kelvin_engine::pcb::item::Drawing::ReferenceImage(_))).count();
    let before = images(&s);
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
    png.extend(40u32.to_be_bytes());
    png.extend(20u32.to_be_bytes());
    png.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    s.ui.pointer = Some([700.0, 400.0]);
    s.paste_content("", Some(kelvin_engine::sch::items::base64_encode(&png)));
    assert_eq!(images(&s), before + 1, "the bitmap becomes a reference image");
    assert!(matches!(s.tools.active, Some(Active::Move(_))), "the image follows the pointer");
    edit::moved(&mut s, [820.0, 470.0], Mods::default());
    edit::commit(&mut s);
    assert_eq!(images(&s), before + 1, "the click places the image once");
    s.history_apply(false).unwrap();
    assert_eq!(images(&s), before, "one undo takes it back");
    s.paste_content("", None);
    assert_eq!(images(&s), before, "an empty clipboard pastes nothing");
}

#[test]
fn paste_special_asks_what_happens_to_the_references_and_pastes_the_clipboard_that_way() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let before = count(&s);
    select_footprints(&mut s, &["U1"]);
    let reference = pasted_origin(&s, "U1");
    let text = s.selection_text_at(Some(reference)).expect("the selection copies");
    s.open_paste_special(&text, None);
    let form = s.palette.form.as_mut().expect("the dialog opens");
    assert_eq!(form.dialog.map(|dialog| dialog.title), Some("Paste Special"));
    assert!(form.fields.iter().any(|field| field.def.name == "clear_nets"));
    form.preset_choice("mode", "remove");
    super::super::palette::form::apply(&mut s);
    assert!(s.palette.form.is_none());
    assert_eq!(count(&s), before + 1);
    let engine = s.engine.as_ref().unwrap();
    assert_eq!(engine.design().pcb().footprints.last().unwrap().reference(), "REF**", "the references are cleared");
}

#[test]
fn duplicate_copies_the_selection_in_place_the_copy_follows_the_pointer_and_a_click_places_it_and_escape_takes_it_back() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let before = count(&s);
    select_footprints(&mut s, &["U1"]);
    let original = s.shown_selection();
    let home = pasted_origin(&s, "U1");
    s.ui.pointer = Some([700.0, 400.0]);
    s.run(super::super::keymap::Action::Command("common.Interactive.duplicate"));
    assert_eq!(count(&s), before + 1, "the duplicate exists at once");
    assert!(matches!(&s.tools.active, Some(Active::Move(m)) if m.duplicating()), "the copy follows the pointer");
    assert_ne!(s.shown_selection(), original, "the copy is selected");
    assert_eq!(super::status(&s).as_deref(), Some("Duplicate · click to place the copy · Esc cancels the duplicate"));

    let target = [820.0, 470.0];
    edit::moved(&mut s, target, Mods::default());
    edit::commit(&mut s);
    assert_eq!(count(&s), before + 1, "the click places the copy once");
    assert!(s.tools.active.is_none());
    let (x, y) = pasted_position(&s);
    let (start, end) = (world(&s, [700.0, 400.0]), world(&s, target));
    let (wanted_x, wanted_y) = (home.x + end.x - start.x, home.y + end.y - start.y);
    assert!((x - wanted_x).abs() < 2_000_000 && (y - wanted_y).abs() < 2_000_000, "the copy moved by the pointer offset: {x} {y} against {wanted_x} {wanted_y}");
    s.history_apply(false).unwrap();
    assert_eq!(count(&s), before, "one undo takes the whole duplicate back");

    select_footprints(&mut s, &["U1"]);
    let original = s.shown_selection();
    s.run(super::super::keymap::Action::Command("common.Interactive.duplicate"));
    assert_eq!(count(&s), before + 1);
    super::cancel(&mut s);
    assert_eq!(count(&s), before, "Esc takes the duplicate back");
    assert_eq!(s.shown_selection(), original, "and selects the original again");
}

#[test]
fn duplicate_in_the_schematic_editor_copies_the_symbol_and_the_copy_follows_the_pointer() {
    use kelvin_engine::sch::screen::SchItem;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.set_view(View::Schematic);
    let symbols = |s: &State| {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        s.sheets.as_ref().unwrap().screen(schematic).items.iter().filter(|item| matches!(item, SchItem::Symbol(symbol) if !symbol.prefix.starts_with('#'))).count()
    };
    let first = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        s.sheets.as_ref().unwrap().screen(schematic).items.iter().find(|item| matches!(item, SchItem::Symbol(symbol) if !symbol.prefix.starts_with('#'))).map(SchItem::uuid).unwrap()
    };
    let before = symbols(&s);
    s.set_selection(std::collections::HashSet::from([first]));
    s.ui.pointer = Some([700.0, 400.0]);
    s.run(super::super::keymap::Action::Command("common.Interactive.duplicate"));
    assert_eq!(symbols(&s), before + 1, "the copy exists at once");
    assert!(matches!(s.tools.active, Some(Active::Move(_))), "the copy follows the pointer");
    edit::moved(&mut s, [820.0, 470.0], Mods::default());
    edit::commit(&mut s);
    assert_eq!(symbols(&s), before + 1, "the click places the copy once");
    s.history_apply(false).unwrap();
    assert_eq!(symbols(&s), before, "one undo takes the duplicate back");
}
