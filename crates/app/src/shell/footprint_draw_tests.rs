use std::path::Path;

use super::keymap::Action;
use super::{State, tools};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn drawings(s: &State) -> usize {
    s.footprint_editor.board.as_ref().map_or(0, |board| board.footprints[0].drawings.len())
}

#[test]
fn the_footprint_editor_draws_shapes_into_the_open_footprint_and_refuses_zones_and_undo_takes_them_out() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.show_footprint_editor();
    s.open_library_footprint("Package_SO:SOIC-8_3.9x4.9mm_P1.27mm".into(), true);
    let before = drawings(&s);
    assert!(before > 0, "the footprint has its own graphics");

    s.run(Action::DrawZone);
    assert!(!tools::drawing_tool(&s), "a footprint holds no filled zone tool here");
    s.run(Action::DrawRectangle);
    assert!(tools::drawing_tool(&s), "the rectangle tool starts in the footprint editor");
    s.run(Action::ClearSelection);

    tools::draw_scene(&mut s, "rectangle", "commit");
    tools::draw_scene(&mut s, "circle", "commit");
    assert_eq!(drawings(&s), before + 2);
    let board_drawings = s.engine.as_ref().unwrap().design().pcb().drawings.len();
    s.engine.as_mut().unwrap().undo().unwrap();
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(s.engine.as_ref().unwrap().design().pcb().drawings.len(), board_drawings, "the board gets nothing");
}

#[test]
fn the_footprint_editor_imports_vector_graphics_into_the_open_footprint_in_one_group() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.show_footprint_editor();
    s.open_library_footprint("Package_SO:SOIC-8_3.9x4.9mm_P1.27mm".into(), true);
    let before = drawings(&s);
    let svg = std::env::temp_dir().join(format!("kelvin-fp-import-{}.svg", std::process::id()));
    std::fs::write(&svg, r#"<svg xmlns="http://www.w3.org/2000/svg" width="4mm" height="3mm" viewBox="0 0 4 3"><rect x="0" y="0" width="4" height="3" fill="none" stroke="black" stroke-width="0.1"/><circle cx="2" cy="1.5" r="0.5" fill="none" stroke="black" stroke-width="0.1"/></svg>"#).unwrap();
    s.run(Action::ImportGraphics);
    let form = s.palette.form.as_mut().expect("the import dialog opens in the footprint editor");
    assert_eq!(form.document, s.footprint_editor.open);
    form.fill("file", &svg.to_string_lossy());
    form.choose("placement", "position");
    form.fill("x", "1");
    form.fill("y", "2");
    super::palette::form::check(&mut s);
    super::palette::form::apply(&mut s);
    let board = s.footprint_editor.board.as_ref().unwrap();
    assert_eq!(board.footprints[0].drawings.len(), before + 2);
    assert_eq!(board.footprints[0].groups.len(), 1, "the two shapes make one group");
    assert!(s.engine.as_ref().unwrap().design().pcb().groups.is_empty(), "the board gets nothing");
    std::fs::remove_file(&svg).unwrap();
}

