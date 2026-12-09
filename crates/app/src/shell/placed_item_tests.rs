use std::path::Path;

use rune::Tx;

use super::palette::form;
use super::{State, open};

use crate::test_ref::pic_project as pic_path;

#[test]
fn a_barcode_placed_by_its_form_is_selected_and_its_hidden_layer_is_shown() {
    let path = Path::new(pic_path());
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

