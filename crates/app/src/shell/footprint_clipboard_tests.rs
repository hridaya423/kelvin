use std::path::Path;

use super::clipboard::Clip;
use super::State;

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn pads(s: &State) -> usize {
    s.footprint_editor.board.as_ref().map_or(0, |board| board.footprints[0].pads.len())
}

#[test]
fn copy_cut_and_paste_work_on_the_items_of_the_open_footprint() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.show_footprint_editor();
    s.open_library_footprint("Package_SO:SOIC-8_3.9x4.9mm_P1.27mm".into(), true);
    let before = pads(&s);
    let first = s.footprint_editor.board.as_ref().and_then(|board| board.footprints[0].pads.first()).map(|pad| pad.uuid).unwrap();
    s.set_selection(std::iter::once(first).collect());
    let text = s.selection_text().expect("the selected pad copies");
    assert!(text.starts_with("(footprint \"clipboard:"), "{text}");
    s.paste_text(&text);
    assert_eq!(pads(&s), before + 1);
    assert_eq!(s.shown_selection().len(), 1, "the pasted pad is selected");
    assert_ne!(s.shown_selection()[0], first, "the pasted pad has a new id");
    s.request_clipboard(Clip::Cut);
    s.take_clipboard(&mut rune::Tx::default());
    assert_eq!(pads(&s), before, "a cut takes the selected pad out");
}

#[test]
fn copy_as_text_in_the_footprint_editor_takes_the_shown_text_of_the_selected_fields() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.show_footprint_editor();
    s.open_library_footprint("Package_SO:SOIC-8_3.9x4.9mm_P1.27mm".into(), true);
    let reference = s.footprint_editor.board.as_ref().map(|board| board.footprints[0].fields[0].text.uuid).unwrap();
    s.set_selection(std::iter::once(reference).collect());
    assert_eq!(s.selection_as_text().as_deref(), Some("REF**"));
}
