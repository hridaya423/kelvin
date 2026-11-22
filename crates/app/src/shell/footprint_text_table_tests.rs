use std::path::Path;

use serde_json::json;

use super::keymap::Action;
use super::palette::form;
use super::{State, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn footprint_editor() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    Some(s)
}

fn drawings(s: &State) -> Vec<kelvin_engine::pcb::item::Drawing> {
    let engine = s.engine.as_ref().unwrap();
    let document = s.footprint_editor.open.clone().unwrap();
    let doc = engine.design().document(&document).unwrap();
    engine.design().footprint(doc).drawings.clone()
}

#[test]
fn the_footprint_editor_places_a_text_through_the_form_and_edits_a_table_of_the_footprint_in_its_dialog() {
    let Some(mut s) = footprint_editor() else { return };
    let before = drawings(&s).len();
    assert!(super::tools::draw_action(&mut s, Action::DrawText), "the editor takes the text tool");
    s.ui.palette_open = true;
    super::palette::open_form(&mut s, "board.add_text");
    let document = s.footprint_editor.open.clone().unwrap();
    let form = s.palette.form.as_mut().expect("the text form opens");
    assert!(form.fill("layer", "F.SilkS"));
    form.preset_point("at", [1_000_000, 2_000_000]);
    form.fill("text", "HELLO");
    form::check(&mut s);
    form::apply(&mut s);
    let after = drawings(&s);
    assert_eq!(after.len(), before + 1, "the text goes into the footprint (document {document})");
    assert!(after.iter().any(|drawing| matches!(drawing, kelvin_engine::pcb::item::Drawing::Text(text) if text.base.text == "HELLO")));

    s.engine_call(kelvin_engine::core::Call { command: "board.add_table".into(), args: json!({ "document": document, "layer": "F.SilkS", "start": [0, 6_000_000], "end": [30_000_000, 12_000_000] }) });
    let table = drawings(&s).into_iter().find_map(|drawing| if let kelvin_engine::pcb::item::Drawing::Table(table) = drawing { Some(table) } else { None }).expect("the table is in the footprint");
    s.set_selection(std::iter::once(table.uuid).collect());
    s.item_action(super::model::ItemAction::TableProperties);
    let open = s.palette.form.as_mut().expect("the table dialog opens for a table of the footprint");
    let draft = open.table.as_mut().expect("the grid is loaded");
    draft.cells[0] = rune::TextEdit::new("Ref");
    form::apply(&mut s);
    let edited = drawings(&s).into_iter().find_map(|drawing| if let kelvin_engine::pcb::item::Drawing::Table(table) = drawing { Some(table) } else { None }).unwrap();
    assert_eq!(edited.cells[0].textbox.text.text, "Ref");
}
