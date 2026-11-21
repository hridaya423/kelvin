use std::path::Path;

use rune::Tx;

use super::palette::form;
use super::{State, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

#[test]
fn a_barcode_placed_by_its_form_is_selected_and_its_hidden_layer_is_shown() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    let row = s.doc.layers.iter_mut().find(|row| row.name.contains("Silk")).expect("the board has a silkscreen layer");
    row.visible = false;
    let layer = row.name.clone();
    let layer = layer.as_str();
    s.open_symbol_form("board.add_barcode", &mut Tx::default());
    let form = s.palette.form.as_mut().expect("the form opens");
    form.fill("layer", layer);
    form.preset_point("at", [10_000_000, 10_000_000]);
    form.fill("text", "KELVIN");
    form::check(&mut s);
    form::apply(&mut s);
    let drawings = s.engine.as_ref().unwrap().design().pcb().drawings.iter().filter(|drawing| matches!(drawing, kelvin_engine::pcb::item::Drawing::Barcode(_))).count();
    assert_eq!(drawings, 1);
    assert_eq!(s.shown_selection().len(), 1, "the new barcode is the selection");
    assert!(s.doc.layers.iter().find(|row| row.name == layer).unwrap().visible, "KiCad shows the layer of the new barcode");
}

#[test]
fn a_text_and_a_text_box_placed_by_their_forms_are_selected() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.ui.view = super::View::Board;
    let layer = s.doc.layers.iter().find(|row| row.name.contains("Silk")).expect("the board has a silkscreen layer").name.clone();
    for (command, corner) in [("board.add_text", None), ("board.add_text_box", Some([30_000_000, 30_000_000]))] {
        s.open_symbol_form(command, &mut Tx::default());
        let form = s.palette.form.as_mut().expect("the form opens");
        form.fill("layer", &layer);
        form.fill("text", "KELVIN");
        match corner {
            None => form.preset_point("at", [10_000_000, 10_000_000]),
            Some(end) => {
                form.preset_point("start", [10_000_000, 10_000_000]);
                form.preset_point("end", end);
            }
        }
        form::check(&mut s);
        form::apply(&mut s);
        assert!(s.palette.form.is_none(), "{command} is placed");
        assert_eq!(s.shown_selection().len(), 1, "{command}: the new item is the selection");
    }
}
