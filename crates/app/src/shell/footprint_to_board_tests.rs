use std::path::Path;

use kelvin_engine::core::Call;
use serde_json::json;

use super::{State, View, open};

use crate::test_ref::pic_project as pic_path;

fn loaded() -> (State, String) {
    let path = Path::new(pic_path());
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    let (id, name) = {
        let board = s.engine.as_ref().unwrap().design().pcb();
        let footprint = board.footprints.iter().find(|footprint| footprint.reference() == "U1").unwrap();
        (footprint.uuid.to_string(), format!("{}:{}", footprint.fpid.library, footprint.fpid.item))
    };
    s.engine_call(Call { command: "footprint.load_from_board".into(), args: json!({ "footprint": id }) });
    s.show_footprint_editor();
    s.open_library_footprint(name, true);
    (s, id)
}

fn first_pad_width(s: &State, id: &str) -> i32 {
    let footprint = s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|footprint| footprint.uuid.to_string() == id).unwrap();
    footprint.pads[0].size(kelvin_engine::pcb::layer::F_CU).x
}

#[test]
fn saving_a_footprint_loaded_from_the_board_updates_the_board_and_insert_adds_a_selected_copy() {
    let (mut s, id) = loaded();
    let before = first_pad_width(&s, &id);
    let document = s.footprint_editor.open.clone().unwrap();
    let pad = s.footprint_editor.board.as_ref().unwrap().footprints[0].pads[0].uuid.to_string();
    s.engine_call(Call { command: "footprint.set_pad_properties".into(), args: json!({ "selection": [pad], "size_x": before + 100_000 }) });
    assert_eq!(first_pad_width(&s, &id), before, "the board waits for the save");
    s.save_open_footprint();
    assert_eq!(first_pad_width(&s, &id), before + 100_000, "Save writes the footprint back to the board");
    let count = s.engine.as_ref().unwrap().design().pcb().footprints.len();
    assert_eq!(s.footprint_editor.open.as_deref(), Some(document.as_str()));
    s.save_footprint_to_board(true);
    assert_eq!(s.engine.as_ref().unwrap().design().pcb().footprints.len(), count + 1);
    assert_eq!(s.ui.view, View::Board);
    assert_eq!(s.shown_selection().len(), 1, "the inserted footprint is selected");
}

#[test]
fn export_dir_priority_cases() {
    let cases: &[(&str, fn())] = &[
        ("the_export_dialog_opens_in_the_folder_of_the_last_export_and_in_the_project_folder_before_any", || {
    let (mut s, _) = loaded();
    let project = s.engine.as_ref().unwrap().project.as_ref().unwrap().path.parent().map(std::path::Path::to_path_buf);
    s.ui.footprint_editor.system_last_import_export_path.clear();
    assert_eq!(s.footprint_export_directory(), project, "no export yet: the project folder");
    let file = std::path::Path::new("C:/kelvin-build/tmp-board/export-here/R.kicad_mod");
    s.remember_footprint_export_directory(file);
    assert_eq!(s.footprint_export_directory(), Some(std::path::PathBuf::from("C:/kelvin-build/tmp-board/export-here")), "the folder of the last export");
}),
        ("the_export_dialog_opens_in_the_folder_of_the_last_import_before_the_first_export", || {
    let (mut s, _) = loaded();
    s.ui.footprint_editor.system_last_import_export_path.clear();
    s.ui.footprint_editor.base.window.inner.mru_path.clear();
    s.remember_footprint_import_directory(Path::new("C:/kelvin-build/tmp-board/import-here/R.kicad_mod"));
    assert_eq!(s.footprint_export_directory(), Some(std::path::PathBuf::from("C:/kelvin-build/tmp-board/import-here")), "the folder of the last import");
    s.remember_footprint_export_directory(Path::new("C:/kelvin-build/tmp-board/export-here/R.kicad_mod"));
    assert_eq!(s.footprint_export_directory(), Some(std::path::PathBuf::from("C:/kelvin-build/tmp-board/export-here")), "a later export wins");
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

