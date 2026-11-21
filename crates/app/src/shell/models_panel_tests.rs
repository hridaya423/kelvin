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
    let Some(mut s) = board() else { return };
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
