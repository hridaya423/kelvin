use rune::Tx;

use crate::shell::State;

fn open_on_footprint(s: &mut State, lib_id: &str) {
    s.show_footprint_editor();
    s.open_library_footprint(lib_id.into(), true);
    s.open_fp_fields();
}

pub fn cleanup(s: &mut State) {
    s.show_footprint_editor();
    s.open_library_footprint("Package_SO:SOIC-8_3.9x4.9mm_P1.27mm".into(), true);
    s.run(crate::shell::keymap::Action::CleanupGraphics);
}

pub fn edit_text_graphics(s: &mut State) {
    s.show_footprint_editor();
    s.open_library_footprint("Package_SO:SOIC-8_3.9x4.9mm_P1.27mm".into(), true);
    s.run(crate::shell::keymap::Action::EditTextAndGraphics);
}

pub fn open(s: &mut State) {
    open_on_footprint(s, "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm");
}

pub fn edited(s: &mut State) {
    open_on_footprint(s, "footprints:TO-92");
    if s.fp_fields.is_none() {
        return;
    }
    let mut tx = Tx::default();
    s.fp_fields_begin(1, 1, Some("TO-92 test"), &mut tx);
    s.fp_fields_commit(0, 0, &mut tx);
    s.fp_fields_add(&mut tx);
    s.fp_fields_commit(0, 1, &mut tx);
    s.fp_fields_begin(4, 1, Some("Acme"), &mut tx);
    s.fp_fields_commit(0, 0, &mut tx);
    s.fp_fields_begin(1, 2, None, &mut tx);
}

pub fn layers(s: &mut State) {
    open_on_footprint(s, "footprints:TO-92");
    if s.fp_fields.is_some() {
        s.fp_fields_begin(1, 7, None, &mut Tx::default());
    }
}

pub fn orientations(s: &mut State) {
    open_on_footprint(s, "footprints:TO-92");
    if s.fp_fields.is_some() {
        s.fp_fields_begin(1, 8, None, &mut Tx::default());
    }
}
