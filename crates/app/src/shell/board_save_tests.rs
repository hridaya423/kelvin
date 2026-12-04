use std::path::PathBuf;

use kelvin_engine::core::DocId;

use super::keymap::Action;
use super::plot_board_tests::board_copy;
use super::{State, open};

fn folder(tag: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("kelvin-board-save-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    directory
}

fn board_text(s: &State) -> String {
    s.engine.as_ref().unwrap().design().render(DocId::Board)
}

#[test]
fn save_a_copy_writes_the_board_and_a_project_and_keeps_the_open_board() {
    let Some((directory, mut s)) = board_copy("save-copy") else { return crate::test_skip::skipped() };
    s.run(Action::SaveCopy);
    assert!(s.take_save_board(&mut rune::Tx::default()), "the file dialog is requested");
    assert!(!s.take_save_board(&mut rune::Tx::default()), "once");
    let target = folder("copy-target");
    s.save_board_to(&target.join("copy"), true);
    assert_eq!(std::fs::read_to_string(target.join("copy.kicad_pcb")).unwrap(), kelvin_engine::richio::text_mode(&board_text(&s)));
    assert!(target.join("copy.kicad_pro").is_file());
    let open_board = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().0.clone();
    assert_eq!(open_board, directory.join("pic_programmer.kicad_pcb"), "the open board keeps its file");
    let _ = std::fs::remove_dir_all(&directory);
    let _ = std::fs::remove_dir_all(&target);
}

#[test]
fn save_as_writes_the_board_with_its_changes_and_opens_the_new_file() {
    let Some((directory, mut s)) = board_copy("save-as") else { return crate::test_skip::skipped() };
    s.run(Action::SaveAs);
    assert!(s.take_save_board(&mut rune::Tx::default()), "the file dialog is requested");
    let target = folder("as-target");
    let first = s.engine.as_ref().unwrap().design().pcb().footprints[0].reference().to_owned();
    s.save_board_to(&target.join("moved"), false);
    let pending = s.pending.take().expect("the new project opens");
    assert_eq!(pending, target.join("moved.kicad_pro"));
    s.install(open::open(&pending, s.look(), None).unwrap());
    let board = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().0.clone();
    assert_eq!(board, target.join("moved.kicad_pcb"));
    assert_eq!(s.engine.as_ref().unwrap().design().pcb().footprints[0].reference(), first.as_str());
    let _ = std::fs::remove_dir_all(&directory);
    let _ = std::fs::remove_dir_all(&target);
}

#[test]
fn save_as_in_the_schematic_editor_writes_every_sheet_and_a_project_and_keeps_the_open_one() {
    let Some((directory, mut s)) = board_copy("sch-save-as") else { return crate::test_skip::skipped() };
    s.set_view(super::View::Schematic);
    s.run(Action::SaveAs);
    assert!(s.take_save_board(&mut rune::Tx::default()), "the file dialog is requested");
    let target = folder("sch-as-target");
    s.save_schematic_to(&target.join("moved"));
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    for loaded in &schematic.screens {
        let name = if loaded.file.file_name().unwrap() == "pic_programmer.kicad_sch" { "moved.kicad_sch".into() } else { loaded.file.file_name().unwrap().to_owned() };
        assert!(target.join(&name).is_file(), "{name:?}");
    }
    assert!(target.join("moved.kicad_pro").is_file());
    assert_eq!(schematic.screens[schematic.top_levels[0].screen].file, directory.join("pic_programmer.kicad_sch"), "the open schematic keeps its file");
    assert!(directory.join("pic_programmer.kicad_sch").is_file());
    let _ = std::fs::remove_dir_all(&directory);
    let _ = std::fs::remove_dir_all(&target);
}
