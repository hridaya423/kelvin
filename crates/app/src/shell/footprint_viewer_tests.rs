use super::{State, View};

fn footprint(name: &str, pads: usize, tags: &str) -> String {
    let pads: String = (1..=pads).map(|n| format!("(pad \"{n}\" smd rect (at {} 0) (size 1 1) (layers \"F.Cu\" \"F.Mask\" \"F.Paste\"))\n", n as f64 - 2.0)).collect();
    format!("(footprint \"{name}\" (version 20241229) (generator \"pcbnew\") (layer \"F.Cu\") (descr \"{name} part\") (tags \"{tags}\")\n{pads})\n")
}

fn viewer_state(name: &str) -> (State, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("kelvin-footprint-viewer-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (library, parts) in [("Mini", vec![("R_Mini", 2, "resistor"), ("Q_Mini", 3, "transistor")]), ("Other", vec![("X_Other", 4, "socket")])] {
        let pretty = dir.join(format!("{library}.pretty"));
        std::fs::create_dir_all(&pretty).unwrap();
        for (part, pads, tags) in parts {
            std::fs::write(pretty.join(format!("{part}.kicad_mod")), footprint(part, pads, tags)).unwrap();
        }
    }
    std::fs::write(dir.join("p.kicad_pro"), "{ \"libraries\": { \"pinned_footprint_libs\": [\"Other\"] } }\n").unwrap();
    std::fs::write(
        dir.join("fp-lib-table"),
        "(fp_lib_table (version 7)\n(lib (name \"Mini\") (type \"KiCad\") (uri \"${KIPRJMOD}/Mini.pretty\") (options \"\") (descr \"\"))\n(lib (name \"Other\") (type \"KiCad\") (uri \"${KIPRJMOD}/Other.pretty\") (options \"\") (descr \"\")))\n",
    )
    .unwrap();
    std::fs::write(dir.join("p.kicad_pcb"), kelvin_engine::pcb::write_board(&kelvin_engine::pcb::board::Board::default())).unwrap();
    let mut s = State::blank();
    s.install(crate::shell::open::open(&dir.join("p.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Board);
    (s, dir)
}

fn libraries(s: &State) -> Vec<(String, bool)> {
    s.footprint_viewer.as_ref().unwrap().libraries.iter().map(|entry| (entry.name.clone(), entry.pinned)).collect()
}

fn footprints(s: &State) -> Vec<String> {
    s.footprint_viewer.as_ref().unwrap().footprints.iter().map(|entry| entry.name.clone()).collect()
}

#[test]
fn the_viewer_lists_pinned_libraries_first_and_the_footprints_of_the_first_library_with_the_first_one_shown() {
    let (mut s, dir) = viewer_state("lists");
    s.run(super::keymap::Action::ShowFootprintBrowser);
    let listed = libraries(&s);
    assert_eq!(listed[0], ("Other".to_owned(), true), "a pinned library comes first");
    assert!(listed[1..].iter().all(|(_, pinned)| !pinned) && listed.iter().any(|(name, _)| name == "Mini"), "the other libraries follow in name order");
    let viewer = s.footprint_viewer.as_ref().unwrap();
    assert_eq!((viewer.library.as_str(), viewer.footprint.as_str()), ("Other", "X_Other"));
    s.fpv_click_library("Mini");
    assert_eq!(footprints(&s), ["Q_Mini", "R_Mini"]);
    assert_eq!(s.footprint_viewer.as_ref().unwrap().footprint, "Q_Mini", "the first footprint of the library is shown");
    assert!(s.footprint_viewer.as_ref().unwrap().drawn, "the footprint is drawn in the preview");
    s.fpv_step_footprint(true);
    assert_eq!(s.footprint_viewer.as_ref().unwrap().footprint, "R_Mini");
    s.fpv_step_footprint(true);
    assert_eq!(s.footprint_viewer.as_ref().unwrap().footprint, "R_Mini", "the last footprint stays");
    s.fpv_close();
    s.ui.common.session_pinned_fp_libs = vec!["Mini".to_owned()];
    s.run(super::keymap::Action::ShowFootprintBrowser);
    let names: Vec<_> = libraries(&s).into_iter().filter(|(_, pinned)| *pinned).map(|(name, _)| name).collect();
    assert_eq!(names, ["Mini", "Other"], "a library pinned in the session settings of the common file is pinned too");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_filters_keep_the_matching_libraries_and_the_footprints_that_match_a_term_or_the_pad_count() {
    let (mut s, dir) = viewer_state("filters");
    s.open_footprint_viewer();
    s.fpv_click_library("Mini");
    s.footprint_viewer.as_mut().unwrap().footprint_filter = rune::TextEdit::new("transistor");
    s.fpv_recreate_footprints();
    assert_eq!(footprints(&s), ["Q_Mini"], "a keyword matches");
    s.footprint_viewer.as_mut().unwrap().footprint_filter = rune::TextEdit::new("2");
    s.fpv_recreate_footprints();
    assert_eq!(footprints(&s), ["R_Mini"], "a number matches the pad count");
    assert_eq!(s.footprint_viewer.as_ref().unwrap().footprint, "R_Mini");
    s.footprint_viewer.as_mut().unwrap().footprint_filter = rune::TextEdit::new("nothing");
    s.fpv_recreate_footprints();
    assert!(footprints(&s).is_empty() && s.footprint_viewer.as_ref().unwrap().footprint.is_empty() && !s.footprint_viewer.as_ref().unwrap().drawn);
    s.footprint_viewer.as_mut().unwrap().footprint_filter = rune::TextEdit::new("");
    s.footprint_viewer.as_mut().unwrap().library_filter = rune::TextEdit::new("oth");
    s.fpv_recreate_libraries();
    assert_eq!(libraries(&s), [("Other".to_owned(), true)]);
    let viewer = s.footprint_viewer.as_ref().unwrap();
    assert_eq!((viewer.library.as_str(), viewer.footprint.as_str()), ("Other", "X_Other"), "the library that the filter drops is replaced by the first one left");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn add_footprint_to_board_closes_the_viewer_and_places_the_footprint_on_the_board() {
    let (mut s, dir) = viewer_state("add");
    s.open_footprint_viewer();
    s.fpv_click_library("Mini");
    s.fpv_click_footprint("R_Mini");
    s.fpv_add_to_board();
    assert!(s.footprint_viewer.is_none() && s.ui.view == View::Board);
    let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
    assert_eq!(board.footprints.iter().map(|footprint| footprint.fpid.format()).collect::<Vec<_>>(), ["Mini:R_Mini"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_3d_tab_of_the_viewer_draws_the_library_model_of_the_footprint_with_its_body() {
    const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";
    if !std::path::Path::new(PIC).is_file() || !std::path::Path::new("D:/KiCad/share/kicad/3dmodels/Resistor_SMD.3dshapes/R_0603_1608Metric.step").is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(std::path::Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Board);
    s.open_footprint_viewer();
    s.fpv_click_library("Resistor_SMD");
    s.fpv_click_footprint("R_0603_1608Metric");
    s.fpv_show_3d(true);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(120);
    while !s.take_footprint_3d(1.0) && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let built = s.viewer3d.preview.built.as_ref().expect("the footprint builds without error");
    assert!(!built.lists.model_vertices.is_empty(), "the STEP model of R_0603_1608Metric is in the scene, not only the pads");
}
