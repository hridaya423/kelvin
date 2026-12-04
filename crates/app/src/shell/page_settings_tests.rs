use std::path::Path;

use serde_json::json;

use super::palette::form::{self, Input};
use super::{State, View, open};
use crate::dialogs::page_settings::{BOARD, SCHEMATIC};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn project(view: View) -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(view);
    Some(s)
}

fn fill(s: &mut State, name: &str, text: &str) {
    assert!(s.palette.form.as_mut().unwrap().fill(name, text), "{name} is a text field");
    form::check(s);
}

fn choose(s: &mut State, name: &str, value: &str) {
    s.palette.form.as_mut().unwrap().choose(name, value);
    form::check(s);
}

fn toggle(s: &mut State, name: &str) {
    let field = s.palette.form.as_mut().unwrap().fields.iter_mut().find(|f| f.def.name == name).unwrap();
    field.input = Input::Toggle(Some(true));
    form::check(s);
}

fn screen_titles(s: &State) -> Vec<String> {
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    schematic.screens.iter().map(|loaded| loaded.screen.title_block.title.clone()).collect()
}

#[test]
fn the_schematic_page_settings_open_with_the_sheet_and_ok_sets_the_paper_the_title_block_and_the_other_sheets() {
    let Some(mut s) = project(View::Schematic) else { return crate::test_skip::skipped() };
    crate::dialogs::open(&mut s, &SCHEMATIC);
    let opened = s.palette.form.as_ref().unwrap().values();
    let (kind, portrait) = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let page = &s.sheets.as_ref().unwrap().screen(schematic).page;
        (page.kind.name(), page.portrait)
    };
    assert_eq!((opened["paper"].as_str(), opened["orientation"].as_str()), (Some(kind), Some(if portrait { "portrait" } else { "landscape" })));

    choose(&mut s, "paper", "A3");
    choose(&mut s, "orientation", "portrait");
    fill(&mut s, "title", "Filter");
    fill(&mut s, "comment2", "checked");
    toggle(&mut s, "export_title");
    form::apply(&mut s);

    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    let screen = s.sheets.as_ref().unwrap().screen(schematic);
    assert_eq!((screen.page.kind.name(), screen.page.portrait), ("A3", true));
    assert_eq!((screen.title_block.title.as_str(), screen.title_block.comments[1].as_str()), ("Filter", "checked"));
    assert!(screen_titles(&s).iter().all(|title| title == "Filter"), "Export to other sheets copied the title to every sheet");
    s.engine.as_mut().unwrap().undo().unwrap();
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    assert_ne!(s.sheets.as_ref().unwrap().screen(schematic).title_block.title, "Filter", "the dialog is one undo step");
}

#[test]
fn the_schematic_page_settings_show_the_number_of_sheets_and_the_number_of_the_shown_sheet() {
    const HIERARCHY: &str = "D:/kelvin/shell/projects/complex_hierarchy/complex_hierarchy.kicad_pro";
    let path = Path::new(HIERARCHY);
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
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
fn the_board_page_settings_take_a_custom_size_and_the_date_button_writes_today() {
    let Some(mut s) = project(View::Board) else { return crate::test_skip::skipped() };
    crate::dialogs::open(&mut s, &BOARD);
    assert_eq!(s.palette.form.as_ref().unwrap().values()["paper"], json!(s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.page.type_name()));
    choose(&mut s, "paper", "User");
    fill(&mut s, "width", "100");
    fill(&mut s, "height", "2000mil");
    (BOARD.buttons[0].press)(&mut s);
    let date = s.palette.form.as_ref().unwrap().values()["date"].as_str().unwrap().to_owned();
    assert_eq!(date.len(), 10);
    form::apply(&mut s);
    let (_, board) = s.engine.as_ref().unwrap().design().board.as_ref().unwrap();
    assert_eq!((board.page.type_name(), board.page.portrait), ("User", false));
    assert!((board.page.width_mils - 3937.007874).abs() < 1e-3 && (board.page.height_mils - 2000.0).abs() < 1e-3);
    assert_eq!(board.title_block.date, date);
}

#[test]
fn the_preview_of_the_page_settings_follows_the_paper_and_the_orientation() {
    use super::PREVIEW;
    let Some(mut s) = project(View::Schematic) else { return crate::test_skip::skipped() };
    crate::dialogs::open(&mut s, &SCHEMATIC);
    choose(&mut s, "paper", "A4");
    choose(&mut s, "orientation", "landscape");
    let landscape = s.canvases[PREVIEW].destination();
    choose(&mut s, "orientation", "portrait");
    let portrait = s.canvases[PREVIEW].destination();
    assert!(portrait.1 < landscape.1, "a portrait page is fitted by its height in a wide well, so it needs a smaller zoom");
    choose(&mut s, "paper", "A0");
    assert!(s.canvases[PREVIEW].destination().1 < portrait.1 / 3.0, "A0 is four times the area of A4, so its fit zoom is less than a third of the A4 one");
}

#[test]
fn the_preview_draws_the_drawing_sheet_file_of_the_field_and_the_project_file_when_the_dialog_opens() {
    use super::PREVIEW;
    let Some(mut s) = project(View::Board) else { return crate::test_skip::skipped() };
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
    let Some(mut s) = project(View::Board) else { return crate::test_skip::skipped() };
    let outside = std::env::temp_dir().join(format!("kelvin-browse-sheet-{}.kicad_wks", std::process::id()));
    std::fs::write(&outside, kelvin_engine::project::drawing_sheet::EMPTY_DRAWING_SHEET).unwrap();
    let inside = std::path::absolute(PIC).unwrap().parent().unwrap().join(format!("kelvin-browse-inside-{}.kicad_wks", std::process::id()));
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
    let Some(mut s) = project(View::Board) else { return crate::test_skip::skipped() };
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
fn a_drawing_sheet_file_chosen_in_the_schematic_dialog_draws_the_sheet_of_the_editor() {
    let Some(mut s) = project(View::Schematic) else { return crate::test_skip::skipped() };
    let file = std::env::temp_dir().join(format!("kelvin-own-sch-sheet-{}.kicad_wks", std::process::id()));
    std::fs::write(&file, kelvin_engine::project::drawing_sheet::EMPTY_DRAWING_SHEET).unwrap();
    let before = s.sheets.as_ref().unwrap().drawing_sheet.items.len();
    assert!(before > 1);
    crate::dialogs::open(&mut s, &SCHEMATIC);
    fill(&mut s, "drawing_sheet", &file.to_string_lossy().replace('\\', "/"));
    form::apply(&mut s);
    assert_eq!(s.sheets.as_ref().unwrap().drawing_sheet.items.len(), 1, "the editor draws the empty sheet of the file");
    s.engine.as_mut().unwrap().undo().unwrap();
    s.rebuild_sheet();
    assert_eq!(s.sheets.as_ref().unwrap().drawing_sheet.items.len(), before, "the undo returns the sheet of the project");
    let _ = std::fs::remove_file(&file);
}

#[test]
fn embed_file_keeps_the_chosen_drawing_sheet_in_the_board_and_links_it_and_the_preview_and_undo_follow() {
    use super::PREVIEW;
    let Some(mut s) = project(View::Board) else { return crate::test_skip::skipped() };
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

#[test]
fn a_drawing_sheet_chosen_without_embed_file_clears_the_embedded_source() {
    let Some(mut s) = project(View::Board) else { return crate::test_skip::skipped() };
    let file = std::env::temp_dir().join(format!("kelvin-embed-off-{}.kicad_wks", std::process::id()));
    std::fs::write(&file, kelvin_engine::project::drawing_sheet::EMPTY_DRAWING_SHEET).unwrap();
    crate::dialogs::open(&mut s, &BOARD);
    toggle(&mut s, "embed_drawing_sheet");
    crate::dialogs::page_settings::chosen(&mut s, &file);
    s.palette.form.as_mut().unwrap().toggle("embed_drawing_sheet", false);
    crate::dialogs::page_settings::chosen(&mut s, &file);
    let values = s.palette.form.as_ref().unwrap().values();
    assert_eq!(values["drawing_sheet"], json!(file.to_string_lossy()));
    assert_eq!(values["drawing_sheet_source"], json!(""));
    let sent = (BOARD.args)(&values, s.palette.form.as_ref().unwrap());
    assert!(sent.contains_key("drawing_sheet") && !sent.contains_key("drawing_sheet_embed"));
    let _ = std::fs::remove_file(&file);
}
