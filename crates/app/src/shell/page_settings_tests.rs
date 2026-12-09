use std::path::Path;

use serde_json::json;

use super::palette::form::{self, Input};
use super::{State, View, open};
use crate::dialogs::page_settings::{BOARD, SCHEMATIC};

use crate::test_ref::pic_project as pic_path;

fn project(view: View) -> State {
    let path = Path::new(pic_path());
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(view);
    s
}

fn fill(s: &mut State, name: &str, text: &str) {
    assert!(s.palette.form.as_mut().unwrap().fill(name, text), "{name} is a text field");
    form::check(s);
}

fn toggle(s: &mut State, name: &str) {
    let field = s.palette.form.as_mut().unwrap().fields.iter_mut().find(|f| f.def.name == name).unwrap();
    field.input = Input::Toggle(Some(true));
    form::check(s);
}

#[test]
fn the_schematic_page_settings_show_the_number_of_sheets_and_the_number_of_the_shown_sheet() {
    fn hierarchy_path() -> &'static str {
        crate::test_ref::demo("complex_hierarchy/complex_hierarchy.kicad_pro")
    }
    let path = Path::new(hierarchy_path());
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    let sheets = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy.len();
    assert!(sheets > 1);
    s.go_to_sheet(1);
    crate::dialogs::open(&mut s, &SCHEMATIC);
    let values = s.palette.form.as_ref().unwrap().values();
    assert_eq!(values["sheet_count"], json!(sheets.to_string()));
    let virtual_page = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy[1].virtual_page_number;
    assert_eq!(values["sheet_number"], json!(virtual_page.to_string()));
    let sent = (SCHEMATIC.args)(&values, s.palette.form.as_ref().unwrap());
    assert!(!sent.contains_key("sheet_count") && !sent.contains_key("sheet_number"), "the read-only values are not sent");
}

#[test]
fn the_preview_draws_the_drawing_sheet_file_of_the_field_and_the_project_file_when_the_dialog_opens() {
    use super::PREVIEW;
    let mut s = project(View::Board);
    let file = std::env::temp_dir().join(format!("kelvin-preview-sheet-{}.kicad_wks", std::process::id()));
    std::fs::write(&file, kelvin_engine::project::drawing_sheet::EMPTY_DRAWING_SHEET).unwrap();
    crate::dialogs::open(&mut s, &BOARD);
    let default_sheet = s.canvases[PREVIEW].scene.primitive_count();
    fill(&mut s, "drawing_sheet", &file.to_string_lossy().replace('\\', "/"));
    let own_sheet = s.canvases[PREVIEW].scene.primitive_count();
    assert!(own_sheet < default_sheet, "the preview draws the file of the field: {own_sheet} primitives against {default_sheet} of the default sheet");
    form::apply(&mut s);
    crate::dialogs::open(&mut s, &BOARD);
    assert_eq!(s.canvases[PREVIEW].scene.primitive_count(), own_sheet, "a dialog opened later previews the file that the project names");
    let _ = std::fs::remove_file(&file);
}

#[test]
fn the_browse_choice_of_a_drawing_sheet_file_is_shortened_like_kicad_and_a_bad_file_is_refused() {
    let mut s = project(View::Board);
    let outside = std::env::temp_dir().join(format!("kelvin-browse-sheet-{}.kicad_wks", std::process::id()));
    std::fs::write(&outside, kelvin_engine::project::drawing_sheet::EMPTY_DRAWING_SHEET).unwrap();
    let inside = Path::new(pic_path()).parent().unwrap().join(format!("kelvin-browse-inside-{}.kicad_wks", std::process::id()));
    std::fs::write(&inside, kelvin_engine::project::drawing_sheet::EMPTY_DRAWING_SHEET).unwrap();
    let broken = std::env::temp_dir().join(format!("kelvin-browse-broken-{}.kicad_wks", std::process::id()));
    std::fs::write(&broken, "(kicad_wks (version").unwrap();
    crate::dialogs::open(&mut s, &BOARD);
    let field = |s: &State| s.palette.form.as_ref().unwrap().values()["drawing_sheet"].clone();
    crate::dialogs::page_settings::chosen(&mut s, &inside);
    assert_eq!(field(&s), json!(inside.file_name().unwrap().to_string_lossy()), "a file in the project folder becomes a project-relative name");
    crate::dialogs::page_settings::chosen(&mut s, &outside);
    assert_eq!(field(&s), json!(outside.to_string_lossy()), "a file elsewhere keeps its full path when no path variable holds it");
    let before = field(&s);
    crate::dialogs::page_settings::chosen(&mut s, &broken);
    assert_eq!(field(&s), before, "a file that does not load leaves the field as it was");
    assert_eq!(s.ui.toasts.last().map(|toast| toast.title.as_str()), Some("Error loading drawing sheet"));
    for file in [&outside, &inside, &broken] {
        let _ = std::fs::remove_file(file);
    }
}

#[test]
fn a_drawing_sheet_file_chosen_in_the_dialog_is_the_drawing_sheet_of_the_project_after_ok_and_the_empty_choice_resets_it() {
    let mut s = project(View::Board);
    let file = std::env::temp_dir().join(format!("kelvin-own-sheet-{}.kicad_wks", std::process::id()));
    std::fs::write(&file, kelvin_engine::project::drawing_sheet::EMPTY_DRAWING_SHEET).unwrap();
    let name = file.to_string_lossy().replace('\\', "/");
    crate::dialogs::open(&mut s, &BOARD);
    assert_eq!(s.palette.form.as_ref().unwrap().values()["drawing_sheet"], json!(""));
    fill(&mut s, "drawing_sheet", &name);
    form::apply(&mut s);
    let project = s.engine.as_ref().unwrap().project.as_ref().unwrap();
    assert_eq!(project.file.board_drawing_sheet_file(), name);
    assert_eq!(project.board_drawing_sheet_file.as_deref(), Some(file.as_path()));
    crate::dialogs::open(&mut s, &BOARD);
    assert_eq!(s.palette.form.as_ref().unwrap().values()["drawing_sheet"], json!(name), "the dialog opens with the file of the project");
    fill(&mut s, "drawing_sheet", "");
    form::apply(&mut s);
    assert_eq!(s.engine.as_ref().unwrap().project.as_ref().unwrap().board_drawing_sheet_file, None);
    let _ = std::fs::remove_file(&file);
}

#[test]
fn embed_file_keeps_the_chosen_drawing_sheet_in_the_board_and_links_it_and_the_preview_and_undo_follow() {
    use super::PREVIEW;
    let mut s = project(View::Board);
    let file = std::env::temp_dir().join(format!("kelvin-embed-choice-{}.kicad_wks", std::process::id()));
    std::fs::write(&file, kelvin_engine::project::drawing_sheet::EMPTY_DRAWING_SHEET).unwrap();
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    let link = format!("kicad-embed://{name}");
    crate::dialogs::open(&mut s, &BOARD);
    let default_sheet = s.canvases[PREVIEW].scene.primitive_count();
    toggle(&mut s, "embed_drawing_sheet");
    crate::dialogs::page_settings::chosen(&mut s, &file);
    let values = s.palette.form.as_ref().unwrap().values();
    assert_eq!(values["drawing_sheet"], json!(link), "the field names the embedded copy");
    assert!(s.canvases[PREVIEW].scene.primitive_count() < default_sheet, "the preview draws the chosen file before OK");
    let sent = (BOARD.args)(&values, s.palette.form.as_ref().unwrap());
    assert_eq!(sent["drawing_sheet_embed"], json!(file.to_string_lossy().replace('\\', "/")));
    assert!(!sent.contains_key("drawing_sheet"));

    form::apply(&mut s);
    let engine = s.engine.as_ref().unwrap();
    assert!(engine.design().pcb().embedded_files.contains_key(&name), "the board file keeps a copy");
    let project = engine.project.as_ref().unwrap();
    assert_eq!(project.file.board_drawing_sheet_file(), link);
    assert!(project.board_drawing_sheet_file.as_ref().is_some_and(|path| path.is_file()));
    let own_sheet = s.canvases[PREVIEW].scene.primitive_count();

    std::fs::remove_file(&file).unwrap();
    crate::dialogs::open(&mut s, &BOARD);
    assert_eq!(s.palette.form.as_ref().unwrap().values()["drawing_sheet"], json!(link), "the dialog opens with the link");
    assert_eq!(s.canvases[PREVIEW].scene.primitive_count(), own_sheet, "the preview reads the embedded copy, the source file is gone");
    let sent = (BOARD.args)(&s.palette.form.as_ref().unwrap().values(), s.palette.form.as_ref().unwrap());
    assert_eq!(sent["drawing_sheet"], json!(link), "an unchanged link is sent as the link");
    assert!(!sent.contains_key("drawing_sheet_embed"));
    form::close(&mut s);

    s.engine.as_mut().unwrap().undo().unwrap();
    let engine = s.engine.as_ref().unwrap();
    assert!(!engine.design().pcb().embedded_files.contains_key(&name));
    assert_eq!(engine.project.as_ref().unwrap().file.board_drawing_sheet_file(), "");
}

