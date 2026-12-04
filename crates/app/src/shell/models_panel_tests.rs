use std::path::Path;

use super::keymap::Action;
use super::{State, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    Some(s)
}

#[test]
fn the_3d_models_panel_edits_the_models_of_the_footprint_and_ok_replaces_them_in_one_step() {
    use crate::shell::viewer3d::models_panel::Browse;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    super::inspector::scene(&mut s, "footprint", false);
    s.item_action(super::model::ItemAction::FootprintProperties);
    let ids = s.palette.form.as_ref().expect("the footprint form is open").ids.clone();
    s.open_footprint_models(&ids);
    assert!(s.palette.form.is_none(), "the panel takes the place of the form");
    s.footprint_models_chosen(Browse::Add, "${KICAD10_3DMODEL_DIR}/Resistor_THT.3dshapes/R_Axial_DIN0207.wrl");
    let panel = s.viewer3d.models_panel.as_mut().expect("the panel is open");
    let last = panel.rows.len() - 1;
    panel.rows[last].scale[0] = rune::TextEdit::new("2".to_owned());
    panel.rows[last].show = false;
    let id = ids[0].clone();
    let models_of = |s: &State| s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().find(|footprint| footprint.uuid.to_string() == id).unwrap().models.clone();
    let before = models_of(&s).len();
    s.footprint_models_ok();
    assert!(s.viewer3d.models_panel.is_none());
    let models = models_of(&s);
    assert_eq!(models.len(), before + 1, "the new model joins the list");
    let added = models.last().unwrap();
    assert_eq!((added.filename.as_str(), added.scale, added.show), ("${KICAD10_3DMODEL_DIR}/Resistor_THT.3dshapes/R_Axial_DIN0207.wrl", [2.0, 1.0, 1.0], false));
    s.run(Action::Undo);
    assert_eq!(models_of(&s).len(), before, "one undo step gives the old list back");
}

fn wait_for_preview(s: &mut State) {
    let started = std::time::Instant::now();
    s.take_footprint_3d(0.0);
    while s.viewer3d.preview.building() {
        assert!(started.elapsed().as_secs() < 120, "the preview of the models was not built in time");
        std::thread::sleep(std::time::Duration::from_millis(20));
        s.take_footprint_3d(0.0);
    }
}

#[test]
fn the_3d_models_panel_previews_the_footprint_with_the_models_of_its_rows_and_follows_each_edit() {
    use crate::shell::viewer3d::models_panel::Browse;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    super::inspector::scene(&mut s, "footprint", false);
    s.item_action(super::model::ItemAction::FootprintProperties);
    let ids = s.palette.form.as_ref().expect("the footprint form is open").ids.clone();
    s.open_footprint_models(&ids);
    wait_for_preview(&mut s);
    let preview = &s.viewer3d.preview;
    assert!(preview.failed.is_none() && preview.built.is_some(), "{:?}", preview.failed);
    let vertices = |s: &State| s.viewer3d.preview.built.as_ref().unwrap().lists.model_vertices.len();
    let (first, generation) = (vertices(&s), s.viewer3d.preview.generation);
    s.footprint_models_chosen(Browse::Add, "${KICAD10_3DMODEL_DIR}/Resistor_THT.3dshapes/R_Axial_DIN0207_L6.3mm_D2.5mm_P10.16mm_Horizontal.step");
    wait_for_preview(&mut s);
    assert!(s.viewer3d.preview.generation > generation, "a new model builds the view again");
    assert!(vertices(&s) > first, "the added model is drawn");
    let generation = s.viewer3d.preview.generation;
    let panel = s.viewer3d.models_panel.as_mut().unwrap();
    let last = panel.rows.len() - 1;
    panel.rows[last].scale[0] = rune::TextEdit::new("x".to_owned());
    wait_for_preview(&mut s);
    assert_eq!(s.viewer3d.preview.generation, generation, "a value that is not a number builds nothing");
    s.close_footprint_models();
}

#[test]
fn a_model_file_that_the_chooser_returns_is_shortened_with_the_path_variables_as_the_dialog_does() {
    let Some(s) = board() else { return crate::test_skip::skipped() };
    let project = std::path::absolute(PIC).unwrap();
    let project_dir = project.parent().unwrap();
    assert_eq!(s.shorten_model_path(&project_dir.join("shapes").join("r.step").to_string_lossy()), "${KIPRJMOD}/shapes/r.step", "a file below the project folder takes the project variable");
    let (outside, shortened) = if cfg!(windows) { (r"Z:\elsewhere\part.wrl", "Z:/elsewhere/part.wrl") } else { ("/Volumes/elsewhere/part.wrl", "/Volumes/elsewhere/part.wrl") };
    assert_eq!(s.shorten_model_path(outside), shortened, "a file outside every search path stays as it is, with forward slashes");
    assert_eq!(s.shorten_model_path("${KICAD10_3DMODEL_DIR}/a.wrl"), "${KICAD10_3DMODEL_DIR}/a.wrl");
}

#[test]
fn the_available_paths_list_the_project_folder_first_and_choosing_one_sets_the_folder_of_the_chooser() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    super::inspector::scene(&mut s, "footprint", false);
    s.item_action(super::model::ItemAction::FootprintProperties);
    let ids = s.palette.form.as_ref().expect("the footprint form is open").ids.clone();
    s.open_footprint_models(&ids);
    let directories = s.available_model_directories();
    let project_dir = std::path::absolute(PIC).unwrap().parent().unwrap().to_string_lossy().replace('\\', "/");
    assert_eq!(directories.first().map(|directory| directory.replace('\\', "/")), Some(project_dir), "the project folder comes first");
    assert!(directories.len() > 1, "the stock model folder follows: {directories:?}");
    let mut sorted = directories[1..].to_vec();
    sorted.sort();
    assert_eq!(sorted, directories[1..], "the others are in the order of their names");
    s.viewer3d.models_panel.as_mut().unwrap().set_directory(&directories[1]);
    assert_eq!(s.viewer3d.models_panel.as_ref().unwrap().directory(), directories[1]);
    assert!(s.configure_paths.is_none());
    s.open_configure_paths();
    assert!(s.configure_paths.is_some(), "Configure Paths opens above the panel");
}

#[test]
fn the_select_3d_model_dialog_lists_the_model_files_of_a_folder_tree_filters_them_and_returns_the_shortened_name() {
    use crate::shell::viewer3d::models_panel::Browse;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let dir = std::env::temp_dir().join(format!("kelvin-select-model-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::create_dir_all(dir.join(".hidden")).unwrap();
    for name in ["b.wrl", "A.STEP", "notes.txt", "sub/d.igs", ".hidden/e.wrl"] {
        std::fs::write(dir.join(name), "x").unwrap();
    }
    super::inspector::scene(&mut s, "footprint", false);
    s.item_action(super::model::ItemAction::FootprintProperties);
    let ids = s.palette.form.as_ref().expect("the footprint form is open").ids.clone();
    s.open_footprint_models(&ids);
    let rows = |s: &State| s.viewer3d.models_panel.as_ref().unwrap().select.as_ref().unwrap().rows.iter().map(|row| (row.name.clone(), row.depth)).collect::<Vec<_>>();
    let before = s.viewer3d.models_panel.as_ref().unwrap().rows.len();
    s.viewer3d.models_panel.as_mut().unwrap().set_directory(&dir.to_string_lossy());
    s.viewer3d.models_panel.as_mut().unwrap().request_browse(Browse::Add);
    let mut tx = rune::Tx::default();
    assert!(s.take_models_browse(&mut tx), "Add 3D model opens the dialog and not the native chooser");
    assert_eq!(rows(&s), [("sub".to_owned(), 0), ("A.STEP".to_owned(), 0), ("b.wrl".to_owned(), 0)], "folders come first, then the supported files by name; hidden entries and other types stay out");
    s.select_model_press(&dir.join("sub"));
    assert_eq!(rows(&s).last().map(|row| row.1), Some(0));
    assert!(rows(&s).contains(&("d.igs".to_owned(), 1)), "a folder opens in place");
    s.select_model_filter("VRML 1.0/2.0 (*.wrl;*.wrz)");
    assert_eq!(rows(&s), [("sub".to_owned(), 0), ("b.wrl".to_owned(), 0)]);
    s.select_model_filter("All Files (*.*)");
    assert!(rows(&s).iter().any(|(name, _)| name == "notes.txt"));
    s.select_model_press(&dir.join("A.STEP"));
    s.select_model_step(true);
    assert_eq!(s.viewer3d.models_panel.as_ref().unwrap().select.as_ref().unwrap().selected, Some(dir.join("b.wrl")), "Down moves to the next file");
    s.select_model_ok();
    let panel = s.viewer3d.models_panel.as_ref().unwrap();
    assert!(panel.select.is_none() && panel.rows.len() == before + 1);
    assert_eq!(panel.directory(), dir.to_string_lossy(), "the folder of the file is the start folder of the next dialog");
    assert!(panel.rows.last().unwrap().filename.text.ends_with("b.wrl"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_select_3d_model_dialog_embeds_the_model_in_the_footprint_when_embed_model_is_checked_and_ok_writes_it() {
    use crate::shell::viewer3d::models_panel::Browse;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let dir = std::env::temp_dir().join(format!("kelvin-embed-model-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("part.wrl"), "#VRML V2.0 utf8\n").unwrap();
    super::inspector::scene(&mut s, "footprint", false);
    s.item_action(super::model::ItemAction::FootprintProperties);
    let ids = s.palette.form.as_ref().expect("the footprint form is open").ids.clone();
    s.open_footprint_models(&ids);
    s.viewer3d.models_panel.as_mut().unwrap().set_directory(&dir.to_string_lossy());
    s.viewer3d.models_panel.as_mut().unwrap().request_browse(Browse::Add);
    let mut tx = rune::Tx::default();
    assert!(s.take_models_browse(&mut tx));
    s.select_model_press(&dir.join("part.wrl"));
    s.select_model_embed();
    s.select_model_ok();
    assert_eq!(s.viewer3d.models_panel.as_ref().unwrap().rows.last().unwrap().filename.text, "kicad-embed://part.wrl", "the row names the embedded copy");
    let id = ids[0].clone();
    let footprint = |s: &State| s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().find(|footprint| footprint.uuid.to_string() == id).unwrap().clone();
    assert!(!footprint(&s).embedded_files.contains_key("part.wrl"), "nothing is written before OK");
    s.footprint_models_ok();
    let written = footprint(&s);
    assert!(written.embedded_files.contains_key("part.wrl"), "OK embeds the file in the footprint");
    assert_eq!(written.models.last().unwrap().filename, "kicad-embed://part.wrl");
    let _ = std::fs::remove_dir_all(dir);
}
