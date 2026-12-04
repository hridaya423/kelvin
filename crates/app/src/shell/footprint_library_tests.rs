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
        return crate::test_skip::skipped();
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

#[test]
fn a_pinned_footprint_library_moves_to_the_top_of_the_tree_until_it_is_unpinned_and_the_menu_follows() {
    use super::keymap::Action;
    use super::palette::menu::Row;
    use super::palette::{Target, disabled};
    use kelvin_engine::library::LibraryKind;
    if !Path::new(PIC).is_dir() {
        return crate::test_skip::skipped();
    }
    let dir = std::env::temp_dir().join(format!("kelvin-fp-pin-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    copy_dir(Path::new(PIC), &dir);
    let mut s = State::blank();
    s.install(open::open(&dir.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Footprint);
    s.footprint_rows();
    let before = libraries(&s);
    let last = before.last().cloned().unwrap();
    assert_eq!(disabled(&s, &Target::Command(Action::LibraryPin)), Some("Select a library first."));
    let name = s.engine.as_ref().unwrap().libraries().footprint_library(&last).unwrap().infos[0].name.clone();
    s.open_library_footprint(format!("{last}:{name}"), false);
    assert_eq!(disabled(&s, &Target::Command(Action::LibraryUnpin)), Some("The library is not pinned."));
    s.run(Action::LibraryPin);
    assert_eq!(libraries(&s).first(), Some(&last), "a pinned library is listed first");
    assert_eq!(libraries(&s).len(), before.len());
    assert_eq!(disabled(&s, &Target::Command(Action::LibraryPin)), Some("The library is pinned already."));
    super::palette::menu::open_tree_menu(&mut s, [4.0, 4.0], None, Some((LibraryKind::Footprint, last.clone())));
    let labels: Vec<String> = s.palette.menu.as_ref().unwrap().rows.iter().filter_map(|row| if let Row::Item { label, .. } = row { Some(label.clone()) } else { None }).collect();
    assert!(labels.iter().any(|label| label == "Unpin Library") && !labels.iter().any(|label| label == "Pin Library"), "{labels:?}");
    s.run(Action::LibraryUnpin);
    assert_eq!(libraries(&s), before);
    s.run(Action::LibraryTreeSearch);
    assert!(s.footprint_editor.focus, "the search asks for the focus of the footprint filter");
    let _ = fs::remove_dir_all(&dir);
}
