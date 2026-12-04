use std::path::Path;

use super::dialog_tests::project_copy;
use super::keymap::Action;
use super::palette::form::{self, Outcome};
use super::{State, View};

fn import_file(s: &mut State, file: &Path) -> String {
    s.run(Action::OpenNonKicadBoard);
    s.palette.form.as_mut().expect("File > Import > Non-KiCad Board File opens its form").export.as_mut().unwrap().path = rune::TextEdit::new(file.to_string_lossy().as_ref());
    form::check(s);
    form::apply(s);
    if s.palette.form.as_ref().is_some_and(|form| form.dialog.is_some_and(|dialog| dialog.command == "board.import_layers")) {
        form::apply(s);
    }
    match s.palette.form.as_ref() {
        Some(form) => match &form.outcome {
            Outcome::Failed(message) | Outcome::Ready(message) => message.clone(),
            _ => String::new(),
        },
        None => s.ui.toasts.last().map(|toast| toast.detail.clone()).unwrap_or_default(),
    }
}

#[test]
fn the_menu_entry_of_the_non_kicad_board_runs_a_form_and_replaces_the_board_of_the_project_in_two_formats() {
    let eagle = Path::new("D:/kelvin/ref/kicad/qa/data/pcbnew/plugins/eagle/Adafruit-AHT20-PCB/Adafruit AHT20 Temperature & Humidity.brd");
    let cadstar = Path::new("D:/kelvin/ref/kicad/qa/data/pcbnew/plugins/cadstar/route_offset/minimal_route_offset_curved_track.cpa");
    let Some((directory, mut s)) = project_copy("board-form").filter(|_| eagle.is_file() && cadstar.is_file()) else { return crate::test_skip::skipped() };
    s.set_view(View::Board);
    assert_eq!(s.keymap.binding(Action::OpenNonKicadBoard).id, "pcbnew.EditorControl.openNonKicadBoard");
    s.run(Action::OpenNonKicadBoard);
    let opened = s.palette.form.as_ref().expect("the entry opens a form");
    assert_eq!((opened.name, opened.title), ("project.import_board", "Import Non-KiCad Board File"));
    s.palette.form = None;

    let missing = import_file(&mut s, &directory.join("missing.brd"));
    assert!(missing.starts_with("No loader can read the specified file"), "{missing}");
    let own = import_file(&mut s, &directory.join("pic_programmer.kicad_pcb"));
    assert!(own.starts_with("Imported into pic_programmer.kicad_pro"), "a KiCad board has a loader, as in the reference tool: {own}");

    let board_file = directory.join("pic_programmer.kicad_pcb");
    let mut seen = vec![std::fs::read_to_string(&board_file).unwrap()];
    for source in [eagle, cadstar] {
        let (each, mut s) = project_copy("board-each").unwrap();
        let wrote = import_file(&mut s, source);
        assert!(wrote.starts_with("Imported into pic_programmer.kicad_pro"), "{source:?}: {wrote}");
        assert!(s.pending.is_some(), "the project reloads after the import");
        let text = std::fs::read_to_string(each.join("pic_programmer.kicad_pcb")).unwrap();
        assert!(text.starts_with("(kicad_pcb"), "{source:?}");
        assert!(!seen.contains(&text), "{source:?} replaces the board");
        seen.push(text);
        let _ = std::fs::remove_dir_all(&each);
    }
    let _ = std::fs::remove_dir_all(&directory);
}

const ALTIUM: &str = "D:/kelvin/ref/kicad/qa/data/pcbnew/plugins/altium/eDP_adapter_dvt1_source/eDP_adapter_dvt1.PcbDoc";

fn rows(s: &State) -> Vec<(String, String)> {
    let form = s.palette.form.as_ref().expect("the layer dialog is open");
    form.fields.iter().filter_map(|field| Some((field.source.as_ref()?.label.clone(), match &field.input { form::Input::Text(edit) => edit.text.clone(), _ => String::new() }))).collect()
}

#[test]
fn the_layer_dialog_of_an_altium_import_lists_the_layers_guesses_each_and_imports_the_board_with_the_chosen_mapping() {
    let altium = Path::new(ALTIUM);
    let Some((directory, mut s)) = project_copy("board-layers").filter(|_| altium.is_file()) else { return crate::test_skip::skipped() };
    s.set_view(View::Board);
    s.run(Action::OpenNonKicadBoard);
    s.palette.form.as_mut().unwrap().export.as_mut().unwrap().path = rune::TextEdit::new(altium.to_string_lossy().as_ref());
    form::check(&mut s);
    form::apply(&mut s);
    let dialog = s.palette.form.as_ref().and_then(|form| form.dialog).expect("Import opens the layer dialog before it reads the board");
    assert_eq!(dialog.title, "Edit Mapping of Imported Layers");
    let listed = rows(&s);
    let top = listed.iter().find(|(name, _)| name.starts_with("Top Layer")).expect("the top layer is listed");
    assert_eq!(top, &("Top Layer *".to_owned(), "F.Cu".to_owned()), "a copper layer is required and guessed");
    let optional = listed.iter().find(|(name, mapped)| !name.ends_with('*') && !mapped.is_empty() && mapped != "User.9").expect("an optional layer has a guess").0.clone();

    let unmatched = |s: &mut State, name: &str, to: &str| {
        let form = s.palette.form.as_mut().unwrap();
        let field = form.fields.iter().position(|field| field.source.as_ref().is_some_and(|source| source.label == name)).unwrap();
        let arg = form.fields[field].def.name;
        form.fill(arg, to);
        form::check(s);
    };
    unmatched(&mut s, "Top Layer *", "");
    form::apply(&mut s);
    assert!(s.palette.form.as_ref().is_some_and(|form| form.dialog.is_some()), "a required layer that is not matched keeps the dialog open");
    (crate::dialogs::pcb::IMPORTED_LAYERS.buttons[0].press)(&mut s);
    assert_eq!(rows(&s).iter().find(|(name, _)| name.starts_with("Top Layer")).map(|(_, mapped)| mapped.as_str()), Some("F.Cu"), "Auto-Match Layers restores the guess");

    unmatched(&mut s, &optional, "User.9");
    form::apply(&mut s);
    assert!(s.pending.is_some(), "the project reloads after the import");
    let text = std::fs::read_to_string(directory.join("pic_programmer.kicad_pcb")).unwrap();
    assert!(text.contains("\"User.9\""), "the layer that took {optional} is enabled");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_layer_dialog_starts_with_the_saved_keep_names_choice_and_the_advanced_setting_skips_it() {
    let altium = Path::new(ALTIUM);
    let Some((directory, mut s)) = project_copy("board-layers-keep").filter(|_| altium.is_file()) else { return crate::test_skip::skipped() };
    s.set_view(View::Board);
    s.ui.pcbnew.import_keep_kicad_layer_names = true;
    s.run(Action::OpenNonKicadBoard);
    s.palette.form.as_mut().unwrap().export.as_mut().unwrap().path = rune::TextEdit::new(altium.to_string_lossy().as_ref());
    form::check(&mut s);
    form::apply(&mut s);
    let form = s.palette.form.as_ref().expect("Import opens the layer dialog");
    assert_eq!(form.values().get("keep_kicad_layer_names"), Some(&serde_json::Value::Bool(true)), "the saved choice is the start value");
    s.palette.form = None;
    s.palette.import_layers = None;

    s.ui.advanced.import_skip_layer_mapping = true;
    s.run(Action::OpenNonKicadBoard);
    s.palette.form.as_mut().unwrap().export.as_mut().unwrap().path = rune::TextEdit::new(altium.to_string_lossy().as_ref());
    form::check(&mut s);
    form::apply(&mut s);
    assert!(s.pending.is_some(), "with ImportSkipLayerMapping the board imports at once with the guess of the importer");
    let _ = std::fs::remove_dir_all(&directory);
}
