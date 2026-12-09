use std::path::Path;

use super::State;

use crate::test_ref::pic_project as pic_path;

use crate::test_ref::installed_pic as board;



#[test]
fn a_model_file_that_the_chooser_returns_is_shortened_with_the_path_variables_as_the_dialog_does() {
    let s = board();
    let project_dir = Path::new(pic_path()).parent().unwrap();
    assert_eq!(s.shorten_model_path(&project_dir.join("shapes").join("r.step").to_string_lossy()), "${KIPRJMOD}/shapes/r.step", "a file below the project folder takes the project variable");
    let (outside, shortened) = if cfg!(windows) { (r"Z:\elsewhere\part.wrl", "Z:/elsewhere/part.wrl") } else { ("/Volumes/elsewhere/part.wrl", "/Volumes/elsewhere/part.wrl") };
    assert_eq!(s.shorten_model_path(outside), shortened, "a file outside every search path stays as it is, with forward slashes");
    assert_eq!(s.shorten_model_path("${KICAD10_3DMODEL_DIR}/a.wrl"), "${KICAD10_3DMODEL_DIR}/a.wrl");
}


#[test]
fn the_select_3d_model_dialog_embeds_the_model_in_the_footprint_when_embed_model_is_checked_and_ok_writes_it() {
    use crate::shell::viewer3d::models_panel::Browse;
    let mut s = board();
    let dir = crate::test_ref::scratch("embed-model");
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
