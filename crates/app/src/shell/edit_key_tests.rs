use std::path::Path;

use super::keymap::{Keymap, Preset};
use super::{State, View, open};

use crate::test_ref::pic_project as pic_path;

fn board() -> State {
    let mut s = State::blank();
    s.install(open::open(Path::new(pic_path()), s.look(), None).unwrap());
    s.keymap = Keymap::new(Preset::KiCad);
    s.set_view(View::Board);
    s
}







#[test]
fn autoplace_gated_replace_cases() {
    let cases: &[(&str, fn())] = &[
        ("rotate_and_field_edit_place_the_fields_again_only_while_the_option_automatically_place_symbol_fields_is_on", || {
    use kelvin_engine::core::Call;
    use kelvin_engine::sch::screen::SchItem;
    let mut s = board();
    s.set_view(View::Schematic);
    let document = super::palette::form::sheet_of(&s).0.expect("the sheet has a document");
    s.engine_call(Call { command: "symbol.place".into(), args: serde_json::json!({ "document": document, "lib_id": "Device:R", "at": [127_000_000, 127_000_000], "annotate": true }) });
    let id = *s.last_added.iter().next().expect("the symbol is placed");
    let fields = |s: &State| {
        let design = s.engine.as_ref().unwrap().design();
        let screen = s.sheets.as_ref().unwrap().screen(design.schematic.as_ref().unwrap());
        screen.items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.uuid == id => Some(symbol.fields.iter().map(|field| field.text.pos).collect::<Vec<_>>()),
            _ => None,
        })
    };
    let rotate = |s: &mut State| s.engine_call(Call { command: "item.rotate".into(), args: serde_json::json!({ "ids": [id.to_string()] }) });
    let initial = fields(&s).unwrap();
    rotate(&mut s);
    let placed_again = fields(&s).unwrap();
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(fields(&s).unwrap(), initial);
    s.ui.eeschema.autoplace_fields_enable = false;
    rotate(&mut s);
    assert_ne!(fields(&s).unwrap(), placed_again, "with the option off the fields turn with the symbol and are not placed again");
}),
        ("a_unit_change_places_the_fields_again_only_while_the_option_automatically_place_symbol_fields_is_on", || {
    use kelvin_engine::core::Call;
    use kelvin_engine::sch::screen::SchItem;
    let mut s = board();
    s.set_view(View::Schematic);
    let document = super::palette::form::sheet_of(&s).0.expect("the sheet has a document");
    s.engine_call(Call { command: "symbol.place".into(), args: serde_json::json!({ "document": document, "lib_id": "Amplifier_Operational:LM358", "at": [127_000_000, 127_000_000], "annotate": true }) });
    let added = s.last_added.clone();
    let id = {
        let design = s.engine.as_ref().unwrap().design();
        let screen = s.sheets.as_ref().unwrap().screen(design.schematic.as_ref().unwrap());
        screen.items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if added.contains(&symbol.uuid) => Some(symbol.uuid),
            _ => None,
        })
    }
    .expect("the symbol is placed");
    let fields = |s: &State| {
        let design = s.engine.as_ref().unwrap().design();
        let screen = s.sheets.as_ref().unwrap().screen(design.schematic.as_ref().unwrap());
        screen.items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.uuid == id => Some(symbol.fields.iter().map(|field| field.text.pos).collect::<Vec<_>>()),
            _ => None,
        })
    };
    let change = |s: &mut State| s.engine_call(Call { command: "symbol.set_unit".into(), args: serde_json::json!({ "id": id.to_string(), "unit": 3 }) });
    change(&mut s);
    let placed_again = fields(&s).unwrap();
    s.engine.as_mut().unwrap().undo().unwrap();
    s.ui.eeschema.autoplace_fields_enable = false;
    change(&mut s);
    assert_ne!(fields(&s).unwrap(), placed_again, "with the option off the fields stay where they were");
}),
    ];
    for (label, case) in cases {
        if let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(*case)) {
            let message = if let Some(text) = payload.downcast_ref::<String>() {
                text.clone()
            } else if let Some(text) = payload.downcast_ref::<&str>() {
                (*text).to_owned()
            } else {
                String::new()
            };
            panic!("{label}: {message}");
        }
    }
}

