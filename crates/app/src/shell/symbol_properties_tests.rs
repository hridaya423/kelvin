use std::path::Path;

use super::model::ItemAction;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

#[test]
fn the_symbol_dialogs_edit_library_symbol_button_opens_the_library_symbol_in_the_symbol_editor() {
    use kelvin_engine::sch::screen::SchItem;
    if !Path::new(PIC).is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    let (symbol, lib_id) = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        screen
            .items
            .iter()
            .find_map(|item| match item {
                SchItem::Symbol(symbol) if symbol.lib_id.is_valid() && !symbol.lib_id.lib_nickname.is_empty() => Some((symbol.uuid, symbol.lib_id.format())),
                _ => None,
            })
            .unwrap()
    };
    s.set_selection([symbol].into_iter().collect());
    assert!(s.doc.selection.as_ref().unwrap().actions.contains(&ItemAction::EditLibrarySymbol));
    s.item_action(ItemAction::EditLibrarySymbol);
    assert_eq!(s.ui.view, View::Symbol);
    assert_eq!(s.symbol_editor.open.as_deref(), Some(lib_id.as_str()));
}
