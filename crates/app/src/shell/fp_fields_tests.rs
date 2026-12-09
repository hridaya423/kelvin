use std::path::Path;

use rune::Tx;

use super::{State, open};

use crate::test_ref::pic_project as pic_path;

fn editor() -> State {
    let path = Path::new(pic_path());
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    s.open_fp_fields();
    s
}


fn fields(s: &State) -> Vec<(String, String)> {
    s.footprint_editor.board.as_ref().unwrap().footprints[0].fields.iter().map(|field| (field.name(), field.text.base.text.clone())).collect()
}


#[test]
fn fp_fields_validation_cases() {
    let cases: &[(&str, fn())] = &[
        ("a_mandatory_field_is_not_deleted_and_its_name_does_not_open_and_cancel_changes_nothing", || {
    let mut s = editor();
    let before = fields(&s);
    let mut tx = Tx::default();
    s.fp_fields_begin(0, 0, None, &mut tx);
    assert!(s.fp_fields.as_ref().unwrap().cell.is_none(), "a mandatory name stays");
    s.fp_fields_delete();
    assert!(s.fp_fields.as_ref().unwrap().status.as_ref().is_some_and(|(text, error)| *error && text.contains("mandatory")));
    assert_eq!(s.fp_fields.as_ref().unwrap().rows.len(), before.len());
    s.fp_fields_begin(1, 5, Some("9"), &mut tx);
    s.fp_fields_commit(0, 0, &mut tx);
    assert!(!s.fp_fields_apply(), "a thickness that the text size cannot take is refused");
    assert!(s.fp_fields.as_ref().unwrap().status.as_ref().is_some_and(|(text, _)| text.contains("thickness")));
    s.close_fp_fields();
    assert_eq!(fields(&s), before);
}),
        ("a_reference_with_a_space_is_refused_with_the_message_of_the_field_validator_and_the_table_stays_open", || {
    let mut s = editor();
    let before = fields(&s);
    let mut tx = Tx::default();
    s.fp_fields_begin(0, 1, Some("R 1"), &mut tx);
    s.fp_fields_commit(0, 0, &mut tx);
    assert!(!s.fp_fields_apply());
    assert!(s.fp_fields.as_ref().unwrap().status.as_ref().is_some_and(|(text, error)| *error && text.contains("The reference designator cannot contain space character(s).")));
    s.close_fp_fields();
    assert_eq!(fields(&s), before);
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

