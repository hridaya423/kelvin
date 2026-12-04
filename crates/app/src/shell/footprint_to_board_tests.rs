use std::path::Path;

use kelvin_engine::core::Call;
use serde_json::json;

use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn loaded() -> Option<(State, String)> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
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
    Some((s, id))
}

fn first_pad_width(s: &State, id: &str) -> i32 {
    let footprint = s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|footprint| footprint.uuid.to_string() == id).unwrap();
    footprint.pads[0].size(kelvin_engine::pcb::layer::F_CU).x
}

#[test]
fn saving_a_footprint_loaded_from_the_board_updates_the_board_and_insert_adds_a_selected_copy() {
    let Some((mut s, id)) = loaded() else { return crate::test_skip::skipped() };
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
fn the_export_action_asks_for_a_file_in_the_footprint_editor_only() {
    use super::keymap::Action;
    let Some((mut s, _)) = loaded() else { return crate::test_skip::skipped() };
    s.run(Action::ExportFootprint);
    assert!(s.footprint_editor.export_requested);
    assert!(s.take_footprint_export(&mut rune::Tx::default()), "the dialog is requested");
    assert!(!s.footprint_editor.export_requested);
    s.set_view(View::Board);
    s.run(Action::ExportFootprint);
    assert!(!s.footprint_editor.export_requested, "the board view has no footprint to export");
}

#[test]
fn the_export_dialog_opens_in_the_folder_of_the_last_export_and_in_the_project_folder_before_any() {
    let Some((mut s, _)) = loaded() else { return crate::test_skip::skipped() };
    let project = s.engine.as_ref().unwrap().project.as_ref().unwrap().path.parent().map(std::path::Path::to_path_buf);
    s.ui.footprint_editor.system_last_import_export_path.clear();
    assert_eq!(s.footprint_export_directory(), project, "no export yet: the project folder");
    let file = std::path::Path::new("C:/kelvin-build/tmp-board/export-here/R.kicad_mod");
    s.remember_footprint_export_directory(file);
    assert_eq!(s.footprint_export_directory(), Some(std::path::PathBuf::from("C:/kelvin-build/tmp-board/export-here")), "the folder of the last export");
}

#[test]
fn the_export_dialog_opens_in_the_folder_of_the_last_import_before_the_first_export() {
    let Some((mut s, _)) = loaded() else { return crate::test_skip::skipped() };
    s.ui.footprint_editor.system_last_import_export_path.clear();
    s.ui.footprint_editor.base.window.inner.mru_path.clear();
    s.remember_footprint_import_directory(Path::new("C:/kelvin-build/tmp-board/import-here/R.kicad_mod"));
    assert_eq!(s.footprint_export_directory(), Some(std::path::PathBuf::from("C:/kelvin-build/tmp-board/import-here")), "the folder of the last import");
    s.remember_footprint_export_directory(Path::new("C:/kelvin-build/tmp-board/export-here/R.kicad_mod"));
    assert_eq!(s.footprint_export_directory(), Some(std::path::PathBuf::from("C:/kelvin-build/tmp-board/export-here")), "a later export wins");
}

#[test]
fn the_cleanup_graphics_dialog_of_the_footprint_editor_offers_the_pad_merge_and_cleans_the_open_footprint() {
    use super::keymap::Action;
    use super::palette::form::{self, Input};
    let Some((mut s, _)) = loaded() else { return crate::test_skip::skipped() };
    let document = s.footprint_editor.open.clone().expect("the footprint is open");
    let line = |n: u32| format!("(fp_line (start 40 40) (end 45 40) (layer \"F.SilkS\") (stroke (width 0.2) (type default)) (uuid \"dddddddd-0000-4000-8000-0000000002{n:02}\"))");
    s.engine_apply(Call { command: "footprint_item.add".into(), args: json!({ "document": document, "text": format!("{} {}", line(1), line(2)) }) }).unwrap();
    let shapes = |s: &State| s.engine.as_ref().unwrap().design().footprint(s.engine.as_ref().unwrap().design().document(&document).unwrap()).drawings.len();
    let before = shapes(&s);

    s.run(Action::CleanupGraphics);
    let form = s.palette.form.as_ref().expect("the dialog opens in the footprint editor");
    assert_eq!(form.name, "footprint.cleanup_graphics");
    let values = form.values();
    let shown = |name: &str| (form.dialog.unwrap().shown)(&values, name);
    assert!(shown("merge_pads") && !shown("fix_board_outlines") && !shown("tolerance"), "the footprint editor offers the pad merge and no board outline");
    let form = s.palette.form.as_mut().unwrap();
    form.fields.iter_mut().find(|field| field.def.name == "delete_redundant").unwrap().input = Input::Toggle(Some(true));
    form::check(&mut s);
    (crate::dialogs::pcb::CLEANUP_GRAPHICS.buttons[0].press)(&mut s);
    let messages = &s.palette.form.as_ref().unwrap().messages;
    assert!(messages.iter().any(|(_, message)| message == "Remove duplicated graphic"), "{messages:?}");
    form::apply(&mut s);
    assert_eq!(shapes(&s), before - 1, "Update removes the duplicate from the open footprint");
}

#[test]
fn the_text_and_graphics_dialog_of_the_footprint_editor_edits_the_open_footprint_and_hides_the_board_scope() {
    use super::keymap::Action;
    use super::palette::form;
    let Some((mut s, _)) = loaded() else { return crate::test_skip::skipped() };
    let document = s.footprint_editor.open.clone().expect("the footprint is open");
    s.run(Action::EditTextAndGraphics);
    let form = s.palette.form.as_ref().expect("the dialog opens in the footprint editor");
    let values = form.values();
    assert_eq!(values.get("document").and_then(|value| value.as_str()), Some(document.as_str()));
    let shown = |name: &str| (form.dialog.unwrap().shown)(&values, name);
    assert!(shown("references") && shown("footprint_text") && !shown("board_text") && !shown("filter_reference") && !shown("document"));
    s.palette.form.as_mut().unwrap().fill("text_height", "1.7");
    form::check(&mut s);
    form::apply(&mut s);
    let engine = s.engine.as_ref().unwrap();
    let footprint = engine.design().footprint(engine.design().document(&document).unwrap());
    let reference = footprint.fields.iter().find(|field| field.id == kelvin_engine::pcb::text::FieldId::Reference).unwrap();
    assert_eq!(reference.text.base.size.y, 1_700_000, "the reference of the open footprint takes the text height");
}
