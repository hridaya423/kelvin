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
    let Some((directory, mut s)) = project_copy("board-form").filter(|_| eagle.is_file() && cadstar.is_file()) else { return };
    s.set_view(View::Board);
    assert_eq!(s.keymap.binding(Action::OpenNonKicadBoard).id, "pcbnew.EditorControl.openNonKicadBoard");
    s.run(Action::OpenNonKicadBoard);
    let opened = s.palette.form.as_ref().expect("the entry opens a form");
    assert_eq!((opened.name, opened.title), ("project.import_board", "Import Non-KiCad Board File"));
    s.palette.form = None;

    let missing = import_file(&mut s, &directory.join("missing.brd"));
    assert!(missing.starts_with("No loader can read the specified file"), "{missing}");
    let own = import_file(&mut s, &directory.join("pic_programmer.kicad_pcb"));
    assert!(own.starts_with("No loader can read the specified file"), "{own}");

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
