use std::path::Path;

use super::{State, View, chooser, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

#[test]
fn the_footprint_chooser_lists_the_libraries_and_a_click_opens_one_to_show_its_footprints() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    chooser::open_footprints(&mut s);
    let libraries = s.chooser.as_ref().unwrap().hits.len();
    assert!(libraries > 1 && s.chooser.as_ref().unwrap().hits.iter().all(|hit| hit.lib_id.is_empty()), "an empty filter lists the libraries only");
    let at = s.chooser.as_ref().unwrap().hits.iter().position(|hit| hit.name == "Resistor_SMD").expect("the stock library is listed");
    chooser::pick(&mut s, Some(at));
    let opened = s.chooser.as_ref().unwrap();
    assert!(s.chooser.is_some(), "a library row opens the library and does not place anything");
    assert!(opened.hits.len() > libraries && opened.hits[at + 1].lib_id.starts_with("Resistor_SMD:"), "the footprints follow their library row");
    assert_eq!(opened.cursor, at);
    chooser::pick(&mut s, Some(at));
    assert_eq!(s.chooser.as_ref().unwrap().hits.len(), libraries, "a second click closes the library");
    chooser::pick(&mut s, Some(at));
    chooser::pick(&mut s, Some(at + 1));
    assert!(s.chooser.is_none(), "a footprint row places the footprint");
}
