use std::path::Path;

use super::keymap::Action;
use super::{FOOTPRINT, State, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";
const FIRST: &str = "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm";

fn editor() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.show_footprint_editor();
    s.canvases[FOOTPRINT].set_viewport([1000.0, 700.0]);
    s.set_footprint_autozoom_for_test(true);
    s.open_library_footprint(FIRST.into(), true);
    Some(s)
}

fn names(s: &State) -> Vec<String> {
    s.engine.as_ref().unwrap().libraries().footprint_library("Package_SO").unwrap().infos.iter().map(|info| format!("Package_SO:{}", info.name)).collect()
}

#[test]
fn next_and_previous_footprint_walk_the_list_of_the_library_and_stop_at_its_ends() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    let listed = names(&s);
    let at = listed.iter().position(|name| name == FIRST).expect("the footprint is listed");
    s.run(Action::NextFootprint);
    assert_eq!(s.footprint_editor.open.as_deref(), Some(listed[at + 1].as_str()), "next opens the following footprint");
    s.run(Action::PreviousFootprint);
    s.run(Action::PreviousFootprint);
    assert_eq!(s.footprint_editor.open.as_deref(), Some(listed[at - 1].as_str()));
    s.open_library_footprint(listed[0].clone(), true);
    s.run(Action::PreviousFootprint);
    assert_eq!(s.footprint_editor.open.as_deref(), Some(listed[0].as_str()), "the first footprint has no previous one");
    s.open_library_footprint(listed[listed.len() - 1].clone(), true);
    s.run(Action::NextFootprint);
    assert_eq!(s.footprint_editor.open.as_deref(), Some(listed[listed.len() - 1].as_str()), "the last footprint has no next one");
}

#[test]
fn automatic_zoom_decides_whether_the_next_footprint_is_fitted_or_keeps_the_zoom() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    assert_eq!(super::palette::menubar::checked(&s, Action::FootprintAutoZoom), Some(true), "on by default");
    let center = s.canvases[FOOTPRINT].center;
    s.canvases[FOOTPRINT].jump_to((center, 0.0002));
    s.run(Action::NextFootprint);
    assert_ne!(s.canvases[FOOTPRINT].destination().1, 0.0002, "the new footprint is fitted to the view");
    s.run(Action::FootprintAutoZoom);
    assert_eq!(super::palette::menubar::checked(&s, Action::FootprintAutoZoom), Some(false));
    let center = s.canvases[FOOTPRINT].center;
    s.canvases[FOOTPRINT].jump_to((center, 0.0002));
    s.run(Action::NextFootprint);
    assert_eq!(s.canvases[FOOTPRINT].destination().1, 0.0002, "the zoom stays");
    s.run(Action::FootprintAutoZoom);
}

#[test]
fn the_actions_outside_the_footprint_editor_say_what_to_open() {
    let mut s = State::blank();
    s.run(Action::NextFootprint);
    assert!(s.ui.toasts.last().is_some_and(|toast| toast.detail.contains("footprint editor")));
}

#[test]
fn view_as_png_of_the_footprint_editor_asks_for_a_file_and_writes_the_view_of_the_canvas() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    let hits = super::palette::menubar::groups(&s, "View as PNG");
    let target = hits.iter().flat_map(|group| &group.hits).map(|hit| &hit.target).next().expect("the Export menu lists View as PNG");
    assert!(matches!(target, super::palette::Target::Command(Action::FootprintExportView)), "the entry runs a command");
    s.run(Action::FootprintExportView);
    assert!(s.take_footprint_view_png(&mut rune::Tx::default()), "the file dialog is requested");
    assert!(!s.take_footprint_view_png(&mut rune::Tx::default()), "once");
    let file = std::env::temp_dir().join(format!("kelvin-fp-view-{}.png", std::process::id()));
    s.export_footprint_view_to(&file);
    let bytes = std::fs::read(&file).expect("the view is written");
    let _ = std::fs::remove_file(&file);
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
}
