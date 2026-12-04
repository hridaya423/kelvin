use std::path::Path;

use super::{State, View, chooser, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

#[test]
fn the_footprint_chooser_lists_the_libraries_and_a_click_opens_one_to_show_its_footprints() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return crate::test_skip::skipped();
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
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    chooser::open_footprints(&mut s);
    s.chooser.as_mut().unwrap().filter = rune::TextEdit::new("MELF_MM");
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

#[test]
fn expand_all_and_collapse_all_open_and_close_every_library_of_the_footprint_chooser() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    chooser::open_footprints(&mut s);
    let libraries = s.chooser.as_ref().unwrap().hits.len();
    s.run(super::keymap::Action::ExpandAll);
    assert_eq!(s.chooser.as_ref().unwrap().hits.len(), libraries, "the libraries load beside the interface and the list waits");
    let jobs = s.background_jobs.jobs();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].name, "Loading footprint libraries");
    s.finish_library_load();
    assert!(s.background_jobs.jobs().is_empty(), "the job ends with the load");
    let open_all = s.chooser.as_ref().unwrap();
    assert!(open_all.hits.len() > libraries, "the footprints follow their libraries");
    let loaded = open_all.hits.iter().filter(|hit| hit.lib_id.is_empty()).count();
    assert_eq!(open_all.expanded.len(), loaded, "every library that loads is open");
    s.run(super::keymap::Action::CollapseAll);
    let closed = s.chooser.as_ref().unwrap();
    assert_eq!(closed.hits.len(), libraries, "Collapse All lists the libraries only");
    assert!(closed.expanded.is_empty());
}

#[test]
fn a_right_click_on_a_row_of_the_footprint_chooser_offers_expand_all_and_collapse_all() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    chooser::open_footprints(&mut s);
    super::palette::menu::open_tree_menu(&mut s, [100.0, 100.0], None, None);
    let labels: Vec<String> = s.palette.menu.as_ref().unwrap().rows.iter().filter_map(|row| if let super::palette::menu::Row::Item { label, .. } = row { Some(label.clone()) } else { None }).collect();
    assert_eq!(labels, ["Expand All", "Collapse All"]);
}

#[test]
fn the_footprint_chooser_lists_recently_used_footprints_first_preselects_the_latest_and_says_no_footprint_selected_otherwise() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    chooser::open_footprints(&mut s);
    assert_eq!(s.chooser.as_ref().unwrap().footprint_status, "No footprint selected", "nothing is preselected without a history");
    assert!(s.chooser.as_ref().unwrap().hits.iter().all(|hit| hit.name != "Recently Used"));

    for lib_id in ["Resistor_SMD:R_0603_1608Metric", "Resistor_SMD:R_0805_2012Metric", "Resistor_SMD:R_0603_1608Metric"] {
        chooser::open_footprints(&mut s);
        let at = s.chooser.as_ref().unwrap().hits.iter().position(|hit| hit.name == "Resistor_SMD").unwrap();
        chooser::pick(&mut s, Some(at));
        let at = s.chooser.as_ref().unwrap().hits.iter().position(|hit| hit.lib_id == lib_id).expect("the footprint is listed");
        chooser::pick(&mut s, Some(at));
        assert!(s.chooser.is_none());
    }
    assert_eq!(s.tools.footprint_history, ["Resistor_SMD:R_0603_1608Metric", "Resistor_SMD:R_0805_2012Metric"], "the latest choice moves to the front without a duplicate");

    chooser::open_footprints(&mut s);
    let opened = s.chooser.as_ref().unwrap();
    assert_eq!(opened.hits[0].name, "Recently Used");
    assert_eq!(opened.hits[1].lib_id, "Resistor_SMD:R_0603_1608Metric");
    assert_eq!(opened.hits[2].lib_id, "Resistor_SMD:R_0805_2012Metric");
    assert_eq!(opened.cursor, 1, "the first recent footprint is preselected");
    assert_eq!(opened.footprint_status, "");
    assert!(opened.drawn, "the preview draws the preselected footprint");
}
