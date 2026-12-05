use std::fs;
use std::path::{Path, PathBuf};

use super::{DocId, Engine};

fn copy_dir(source: &Path, target: &Path) {
    fs::create_dir_all(target).unwrap();
    for entry in fs::read_dir(source).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            copy_dir(&path, &target.join(entry.file_name()));
        } else {
            fs::copy(&path, target.join(entry.file_name())).unwrap();
        }
    }
}

fn pic_programmer(name: &str) -> PathBuf {
    let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad/demos/pic_programmer");
    let dir = std::env::temp_dir().join(format!("kelvin-save-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    copy_dir(&source, &dir);
    dir
}

const SHEETS: [&str; 2] = ["pic_programmer.kicad_sch", "pic_sockets.kicad_sch"];

#[test]
fn a_board_only_change_writes_the_board_and_leaves_every_older_format_sheet_untouched() {
    let dir = pic_programmer("board-only");
    let sheets: Vec<Vec<u8>> = SHEETS.iter().map(|sheet| fs::read(dir.join(sheet)).unwrap()).collect();
    let mut engine = Engine::open(&dir.join("pic_programmer.kicad_pro")).unwrap();
    engine.mark_unsaved(DocId::Board);
    let written = engine.save().unwrap();
    assert_eq!(written, [dir.join("pic_programmer.kicad_pcb")]);
    for (sheet, before) in SHEETS.iter().zip(&sheets) {
        assert_eq!(&fs::read(dir.join(sheet)).unwrap(), before, "{sheet} changed");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_change_to_one_older_format_sheet_writes_every_sheet_in_the_new_format_as_eeschema_does() {
    let dir = pic_programmer("one-sheet");
    let mut engine = Engine::open(&dir.join("pic_programmer.kicad_pro")).unwrap();
    engine.mark_unsaved(DocId::Screen(0));
    let mut written = engine.save().unwrap();
    written.sort();
    assert_eq!(written, SHEETS.iter().map(|sheet| dir.join(sheet)).collect::<Vec<_>>());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_unedited_older_format_schematic_is_upgraded_by_a_save_from_the_schematic_editor_only() {
    let dir = pic_programmer("from-schematic");
    let mut engine = Engine::open(&dir.join("pic_programmer.kicad_pro")).unwrap();
    assert!(engine.save_board_later(super::Editor::Board).unwrap().0.is_empty(), "pcbnew's save writes no sheet");
    assert!(!engine.save_drops_bus_aliases(super::Editor::Board).iter().any(|_| true));
    let (mut written, later) = engine.save_board_later(super::Editor::Schematic).unwrap();
    written.sort();
    assert_eq!(written, SHEETS.iter().map(|sheet| dir.join(sheet)).collect::<Vec<_>>(), "eeschema's save writes every sheet of an older format");
    later.unwrap().write().unwrap();
    for sheet in SHEETS {
        assert!(fs::read_to_string(dir.join(sheet)).unwrap().contains(&format!("(version {})", crate::sch::SEXPR_SCHEMATIC_FILE_VERSION)), "{sheet} is upgraded");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_schematic_save_writes_every_sheet_and_upgrades_an_older_subsheet_under_a_current_root() {
    let dir = pic_programmer("older-subsheet");
    let older = fs::read(dir.join(SHEETS[1])).unwrap();
    let mut engine = Engine::open(&dir.join("pic_programmer.kicad_pro")).unwrap();
    if let Some(later) = engine.save_board_later(super::Editor::Schematic).unwrap().1 {
        later.write().unwrap();
    }
    fs::write(dir.join(SHEETS[1]), &older).unwrap();
    let mut engine = Engine::open(&dir.join("pic_programmer.kicad_pro")).unwrap();
    let version = format!("(version {})", crate::sch::SEXPR_SCHEMATIC_FILE_VERSION);
    assert!(fs::read_to_string(dir.join(SHEETS[0])).unwrap().contains(&version) && !fs::read_to_string(dir.join(SHEETS[1])).unwrap().contains(&version));
    assert!(engine.save().unwrap().is_empty(), "nothing changed and pcbnew's save writes no sheet");
    let root = engine.design().schematic.as_ref().unwrap().top_levels[0].screen;
    engine.mark_unsaved(DocId::Screen(root));
    let mut written = engine.save().unwrap();
    written.sort();
    assert_eq!(written, SHEETS.iter().map(|sheet| dir.join(sheet)).collect::<Vec<_>>(), "a change to one sheet writes every sheet, as eeschema's SaveProject does");
    assert!(fs::read_to_string(dir.join(SHEETS[1])).unwrap().contains(&version), "the older subsheet is upgraded");
    let (mut written, later) = engine.save_board_later(super::Editor::Schematic).unwrap();
    if let Some(later) = later {
        later.write().unwrap();
    }
    written.sort();
    assert_eq!(written, SHEETS.iter().map(|sheet| dir.join(sheet)).collect::<Vec<_>>(), "eeschema's save writes every sheet with nothing changed, since its virtual root screen has no version");
    let _ = fs::remove_dir_all(&dir);
}
