use std::path::{Path, PathBuf};

use super::keymap::Action;
use super::palette::form;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/symbol-editor/ui/pic_programmer/pic_programmer.kicad_pro";

fn project_with_changed_board(tag: &str) -> Option<(PathBuf, State)> {
    let source = Path::new(PIC).parent().filter(|source| source.is_dir())?;
    let directory = std::env::temp_dir().join(format!("kelvin-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    for entry in std::fs::read_dir(source).unwrap().flatten().filter(|entry| entry.path().is_file()) {
        std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
    }
    let board = directory.join("pic_programmer.kicad_pcb");
    let text = std::fs::read_to_string(&board).unwrap();
    let at = text.find("(property \"Reference\" \"C1\"").unwrap();
    let value = at + text[at..].find("(property \"Value\" \"100µF\"").unwrap();
    let changed = format!("{}(property \"Value\" \"220µF\"{}", &text[..value], &text[value + "(property \"Value\" \"100µF\"".len()..]);
    std::fs::write(&board, changed).unwrap();
    let mut s = State::blank();
    s.install(open::open(&directory.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    Some((directory, s))
}

fn value_of_c1(directory: &Path) -> String {
    let text = std::fs::read_to_string(directory.join("pic_programmer.kicad_sch")).unwrap();
    let at = text.find("(property \"Reference\" \"C1\"").unwrap();
    let from = at + text[at..].find("(property \"Value\" \"").unwrap() + "(property \"Value\" \"".len();
    text[from..from + text[from..].find('"').unwrap()].to_owned()
}

#[test]
fn update_schematic_from_pcb_with_values_off_leaves_the_value_and_with_values_on_writes_the_board_value_into_the_schematic_file() {
    let Some((directory, mut s)) = project_with_changed_board("update-pcb") else { return crate::test_skip::skipped() };
    assert_eq!(value_of_c1(&directory), "100µF");
    s.run(Action::UpdateSchematicFromPcb);
    s.palette.form.as_mut().expect("the dialog opens").toggle("values", false);
    (crate::dialogs::sch::UPDATE_FROM_PCB.buttons[0].press)(&mut s);
    assert!(!s.engine.as_ref().unwrap().can_undo(), "the dry run changes nothing");
    let rows = |s: &State| s.last_output["messages"].as_array().into_iter().flatten().filter_map(|row| row["message"].as_str().map(str::to_owned)).collect::<Vec<_>>();
    assert!(!rows(&s).iter().any(|row| row.contains("C1 value")), "{:?}", rows(&s));
    form::apply(&mut s);
    s.run(Action::SaveAll);
    assert_eq!(value_of_c1(&directory), "100µF", "the value is not in the update options, so it stays");

    s.run(Action::UpdateSchematicFromPcb);
    (crate::dialogs::sch::UPDATE_FROM_PCB.buttons[0].press)(&mut s);
    assert!(rows(&s).iter().any(|row| row.contains("Change C1 value from '100µF' to '220µF'")), "the dry run names the change: {:?} {:?}", rows(&s), s.last_output);
    form::apply(&mut s);
    assert!(s.engine.as_ref().unwrap().can_undo());
    s.run(Action::SaveAll);
    assert_eq!(value_of_c1(&directory), "220µF", "the written schematic holds the board's value");
    let _ = std::fs::remove_dir_all(&directory);
}
