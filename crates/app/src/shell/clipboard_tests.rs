use std::path::Path;

use super::clipboard::Clip;
use super::{State, open, select_footprints};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    Some(s)
}

fn footprints(s: &State) -> usize {
    s.engine.as_ref().unwrap().design().pcb().footprints.len()
}

#[test]
fn a_copied_footprint_pastes_as_a_new_selected_footprint_and_a_cut_removes_the_original() {
    let Some(mut s) = board() else { return };
    let before = footprints(&s);
    select_footprints(&mut s, &["U1"]);
    let text = s.selection_text().expect("the selection copies");
    assert!(text.starts_with("(footprint"), "{text}");
    s.paste_text(&text);
    assert_eq!(footprints(&s), before + 1);
    assert_eq!(s.shown_selection().len(), 1, "the pasted footprint is selected");
    s.request_clipboard(Clip::Cut);
    s.take_clipboard(&mut rune::Tx::default());
    assert_eq!(footprints(&s), before);
}

#[test]
fn an_empty_selection_copies_nothing() {
    let Some(mut s) = board() else { return };
    assert!(s.selection_text().is_none());
}

#[test]
fn export_drawing_to_clipboard_renders_the_whole_page_within_the_limits_of_kicad() {
    use super::sheet_image::image_size;
    use kelvin_engine::geom::V2;
    assert_eq!(image_size(V2 { x: 297_000_000, y: 210_000_000 }), (3508, 2480), "A4 at 300 pixels per inch");
    assert_eq!(image_size(V2 { x: 1_189_000_000, y: 841_000_000 }), (5600, 3961), "A0 stops at 5,600 pixels");
    let Some(mut s) = board() else { return };
    s.set_view(super::View::Schematic);
    s.run(super::keymap::Action::DrawSheetOnClipboard);
    assert_eq!(s.clipboard, Some(Clip::SheetImage));
    let png = s.sheet_image_png().expect("the sheet renders");
    let page = s.sheets.as_ref().unwrap().page_size;
    let size = image_size(page);
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!((u32::from_be_bytes(png[16..20].try_into().unwrap()), u32::from_be_bytes(png[20..24].try_into().unwrap())), size);
}

#[test]
fn copy_as_text_in_the_board_editor_takes_the_shown_text_of_the_selected_texts_and_fields() {
    use super::keymap::Action;
    use serde_json::json;
    let Some(mut s) = board() else { return };
    s.set_view(super::View::Board);
    s.engine_apply(kelvin_engine::core::Call { command: "board.add_text".into(), args: json!({ "layer": "F.SilkS", "at": [10_000_000, 10_000_000], "text": " Hello board " }) }).expect("the text is added");
    let text = s.last_added[0];
    let reference = s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|footprint| footprint.reference() == "U1").map(|footprint| footprint.fields[0].text.uuid).expect("U1 has a reference field");
    s.set_selection([text, reference].into_iter().collect());
    let copied = s.selection_as_text().expect("the texts copy");
    let mut lines: Vec<&str> = copied.lines().collect();
    lines.sort_unstable();
    assert_eq!(lines, ["Hello board", "U1"]);
    s.run(Action::CopyAsText);
    assert_eq!(s.clipboard, Some(Clip::CopyAsText), "the action asks for the clipboard in the board editor");
}
