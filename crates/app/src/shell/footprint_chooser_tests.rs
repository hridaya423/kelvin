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

fn wait_for_3d(s: &mut State) {
    let started = std::time::Instant::now();
    while s.viewer3d.preview.building() {
        assert!(started.elapsed().as_secs() < 120, "the 3D view of the footprint was not built in time");
        s.take_footprint_3d(0.0);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[test]
fn the_3d_tab_builds_the_footprint_with_its_model_on_a_board_of_its_own_and_follows_the_cursor() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    chooser::open_footprints(&mut s);
    s.chooser.as_mut().unwrap().filter = rune::TextEdit::new("TO-92_Inline");
    chooser::search_again(&mut s);
    assert!(!s.viewer3d.preview.building(), "the footprint tab builds no 3D view");
    chooser::show_3d(&mut s, true);
    assert!(s.viewer3d.preview.building() && s.chooser.as_ref().unwrap().tab3d);
    wait_for_3d(&mut s);
    let first = s.chooser.as_ref().unwrap().hit().unwrap().lib_id.clone();
    let preview = &s.viewer3d.preview;
    assert_eq!(preview.lib_id, first);
    assert!(preview.failed.is_none() && preview.built.as_ref().is_some_and(|built| !built.lists.vertices.is_empty()), "{:?}", preview.failed);
    let generation = preview.generation;

    s.chooser.as_mut().unwrap().cursor = 1;
    chooser::search_again(&mut s);
    s.chooser.as_mut().unwrap().cursor = 1;
    chooser::show_3d(&mut s, true);
    wait_for_3d(&mut s);
    let second = s.chooser.as_ref().unwrap().hit().unwrap().lib_id.clone();
    assert_ne!(first, second);
    assert_eq!(s.viewer3d.preview.lib_id, second, "a new row builds its own view");
    assert!(s.viewer3d.preview.generation > generation);

    chooser::show_3d(&mut s, false);
    assert!(!s.chooser.as_ref().unwrap().tab3d && !s.viewer3d.preview.building(), "the footprint tab starts no build");
}
