use std::fs;
use std::path::Path;

use super::{State, View, open};

const PIC: &str = "D:/kelvin/ref/kicad/demos/pic_programmer";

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

fn libraries(s: &State) -> Vec<String> {
    s.footprint_editor.rows.iter().filter_map(|row| if let super::footprint_editor::TreeRow::Library { nickname, .. } = row { Some(nickname.clone()) } else { None }).collect()
}

#[test]
fn a_new_footprint_library_and_a_dropped_pretty_folder_join_the_project_table_and_the_tree() {
    if !Path::new(PIC).is_dir() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("kelvin-fp-libraries-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    copy_dir(Path::new(PIC), &dir);
    let mut s = State::blank();
    s.install(open::open(&dir.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Footprint);
    s.footprint_rows();
    let before = libraries(&s);
    assert!(!before.iter().any(|name| name == "fresh" || name == "dropped"));

    s.footprint_library_apply(true, &dir.join("fresh"), "project");
    assert!(dir.join("fresh.pretty").is_dir(), "the folder is made with the .pretty extension");
    assert!(libraries(&s).iter().any(|name| name == "fresh"), "the tree lists the new library at once");

    let dropped = dir.join("dropped.pretty");
    fs::create_dir_all(&dropped).unwrap();
    s.dropped_file(&dropped);
    assert!(libraries(&s).iter().any(|name| name == "dropped"), "a dropped .pretty folder is added without a question");
    let table = fs::read_to_string(dir.join("fp-lib-table")).unwrap();
    assert!(table.contains("${KIPRJMOD}/fresh.pretty") && table.contains("${KIPRJMOD}/dropped.pretty"), "{table}");

    let plain = dir.join("plain");
    fs::create_dir_all(&plain).unwrap();
    s.dropped_file(&plain);
    assert!(!libraries(&s).iter().any(|name| name == "plain"), "a folder without the .pretty extension is not a library drop");
    let _ = fs::remove_dir_all(&dir);
}
