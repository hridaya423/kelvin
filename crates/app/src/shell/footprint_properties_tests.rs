use std::path::Path;

use kelvin_engine::pcb::footprint::StackupMode;
use serde_json::{Value, json};

use super::keymap::Action;
use super::palette::form;
use super::{State, open};
use crate::shell::viewer3d::models_panel::Browse;

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";
const MODEL: &str = "${KICAD10_3DMODEL_DIR}/Package_SO.3dshapes/SOIC-8_3.9x4.9mm_P1.27mm.wrl";

fn editor() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.show_footprint_editor();
    s.open_library_footprint("Package_SO:SOIC-8_3.9x4.9mm_P1.27mm".into(), true);
    s.run(Action::FootprintProperties);
    Some(s)
}

fn args(s: &State) -> Value {
    s.palette.form.as_ref().expect("the dialog is open").call().args
}

fn fill(s: &mut State, name: &str, text: &str) {
    assert!(s.palette.form.as_mut().unwrap().fill(name, text), "{name} is a text field");
    form::check(s);
}

fn footprint(s: &State) -> &kelvin_engine::pcb::footprint::Footprint {
    &s.footprint_editor.board.as_ref().unwrap().footprints[0]
}

#[test]
fn the_dialog_sets_the_name_the_custom_stackup_and_the_private_layers_from_check_lists_that_offer_no_technical_layer() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    let held = args(&s);
    assert_eq!(held["name"], json!("SOIC-8_3.9x4.9mm_P1.27mm"));
    assert_eq!(held["custom_layers"], Value::Null);
    assert_eq!(held["private_layers"], json!([]));

    let private: Vec<String> = s.palette.form.as_ref().unwrap().ticks("private_layers").into_iter().map(|(name, _)| name.to_owned()).collect();
    for forbidden in ["F.Cu", "In1.Cu", "B.Cu", "F.SilkS", "B.Fab", "F.CrtYd", "Edge.Cuts", "Margin"] {
        assert!(!private.iter().any(|name| name == forbidden), "{forbidden} is not offered as a private layer");
        assert!(!s.palette.form.as_mut().unwrap().tick("private_layers", forbidden, true), "{forbidden} cannot be ticked");
    }
    for allowed in ["Dwgs.User", "Cmts.User", "Eco1.User", "Eco2.User", "User.1", "User.45"] {
        assert!(private.iter().any(|name| name == allowed), "{allowed} is offered as a private layer: {private:?}");
    }
    let custom: Vec<String> = s.palette.form.as_ref().unwrap().ticks("user_layers").into_iter().map(|(name, _)| name.to_owned()).collect();
    assert_eq!(custom.len(), 45, "the custom layers are User.1 to User.45");
    assert!(custom.iter().all(|name| name.starts_with("User.")), "{custom:?}");

    fill(&mut s, "name", "SOIC-8_edited");
    assert!(s.palette.form.as_mut().unwrap().tick("private_layers", "Dwgs.User", true));
    assert!(s.palette.form.as_mut().unwrap().tick("private_layers", "User.2", true));
    s.palette.form.as_mut().unwrap().toggle("custom_stackup", true);
    form::check(&mut s);
    s.palette.form.as_mut().unwrap().choose("copper_layers", "4");
    assert!(s.palette.form.as_mut().unwrap().tick("user_layers", "User.1", true));
    form::apply(&mut s);
    assert!(s.palette.form.is_none());
    let edited = footprint(&s);
    assert_eq!(edited.fpid.item, "SOIC-8_edited");
    assert_eq!(edited.private_layers.count(), 2);
    assert_eq!(edited.stackup_mode, StackupMode::CustomLayers);
    assert_eq!(edited.stackup_layers.count(), 5);

    s.run(Action::FootprintProperties);
    let again = args(&s);
    assert_eq!(again["custom_layers"], json!({ "copper_layers": 4, "user_layers": ["User.1"] }));
    assert_eq!(again["private_layers"], json!(["Dwgs.User", "User.2"]));
    s.run(Action::Undo);
    assert_eq!(footprint(&s).fpid.item, "SOIC-8_3.9x4.9mm_P1.27mm", "one undo step gives the name back");
}

#[test]
fn the_3d_models_button_edits_the_models_of_the_open_footprint_in_one_undo_step() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    let before = footprint(&s).models.len();
    s.open_document_models();
    assert!(s.palette.form.is_none() && s.viewer3d.models_panel.is_some(), "the panel takes the place of the dialog");
    s.footprint_models_chosen(Browse::Add, MODEL);
    s.footprint_models_ok();
    assert!(s.viewer3d.models_panel.is_none());
    assert_eq!(footprint(&s).models.len(), before + 1);
    assert_eq!(footprint(&s).models.last().unwrap().filename, MODEL);
    s.run(Action::Undo);
    assert_eq!(footprint(&s).models.len(), before);
}

#[test]
fn the_embedded_files_button_manages_the_files_and_the_fonts_of_the_open_footprint_and_the_dialog_comes_back() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    fill(&mut s, "description", "typed before the page");
    let dir = std::env::temp_dir().join(format!("kelvin-fp-embedded-page-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("sheet.pdf"), b"datasheet bytes").unwrap();
    s.open_document_embedded_files();
    assert!(s.palette.form.is_none() && s.embedded_files.is_some(), "the page takes the place of the dialog");
    assert_eq!(s.embedded_fonts(), Some(false));
    s.embedded_files_add(&dir.join("sheet.pdf"));
    assert_eq!(s.embedded_file_list(), vec![("sheet.pdf".to_owned(), "Datasheet")]);
    s.embedded_files_set_fonts(true);
    assert_eq!(s.embedded_fonts(), Some(true));
    assert!(!footprint(&s).embedded_fonts && footprint(&s).embedded_files.is_empty(), "nothing reaches the footprint before OK");
    s.close_embedded_files_ok();
    assert!(footprint(&s).embedded_fonts && footprint(&s).embedded_files.contains_key("sheet.pdf"), "OK applies the staged changes");
    assert_eq!(args(&s)["description"], json!("typed before the page"), "the dialog comes back with its values");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_values_typed_in_the_dialog_survive_the_fields_and_3d_models_pages() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    fill(&mut s, "description", "typed before the pages");
    s.open_fp_fields();
    assert!(s.palette.form.is_none() && s.fp_fields.is_some(), "the Fields page takes the place of the dialog");
    s.close_fp_fields();
    assert_eq!(args(&s)["description"], json!("typed before the pages"), "the dialog comes back with its values");
    s.open_document_models();
    assert!(s.palette.form.is_none() && s.viewer3d.models_panel.is_some());
    s.close_footprint_models();
    assert_eq!(args(&s)["description"], json!("typed before the pages"));
    form::apply(&mut s);
    assert_eq!(footprint(&s).lib_description, "typed before the pages");
}
