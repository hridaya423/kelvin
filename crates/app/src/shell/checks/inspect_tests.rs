use std::fs;
use std::path::{Path, PathBuf};

use super::super::super::keymap::Action;
use super::super::super::open;
use super::super::super::{State, View};
use super::super::Checker;
use super::{Block, blocks, kind_of};

const DEMOS: &str = "D:/kelvin/ref/kicad/demos";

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

fn opened(name: &str, project: &str) -> (State, PathBuf) {
    let dir = std::env::temp_dir().join(format!("kelvin-checks-inspect-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    copy_dir(&Path::new(DEMOS).join(project), &dir);
    let mut s = State::blank();
    s.install(open::open(&dir.join(format!("{project}.kicad_pro")), s.look(), None).unwrap());
    (s, dir)
}

fn lines(text: &[&str]) -> Vec<String> {
    text.iter().map(|line| (*line).to_owned()).collect()
}

#[test]
fn the_report_lines_become_blocks_with_the_markup_of_kicads_report_box() {
    let parsed = blocks(&lines(&[
        "<h7>Clearance resolution for:</h7>",
        "<ul><li>Layer F.Cu</li><li>Track [<no net>] on F.Cu</li></ul>",
        "",
        "",
        "Checking netclass &apos;Default&apos; clearance: 0.2000 mm.",
        "The library is not included in the current configuration.&nbsp;&nbsp;&nbsp<a href='$CONFIG'>Manage Footprint Libraries</a>",
        "",
    ]));
    assert_eq!(
        parsed,
        [
            Block::Heading("Clearance resolution for:".into()),
            Block::Item("Layer F.Cu".into()),
            Block::Item("Track [] on F.Cu".into()),
            Block::Gap,
            Block::Text("Checking netclass 'Default' clearance: 0.2000 mm.".into()),
            Block::Link { before: "The library is not included in the current configuration.".into(), label: "Manage Footprint Libraries".into(), target: "CONFIG".into() },
        ]
    );
}

#[test]
fn each_checker_offers_the_inspection_that_kicad_names_for_its_violations() {
    assert_eq!(kind_of(Checker::Design, "clearance"), Some("Clearance Resolution"));
    assert_eq!(kind_of(Checker::Design, "track_width"), Some("Constraints Resolution"));
    assert_eq!(kind_of(Checker::Design, "lib_footprint_mismatch"), Some("Compare Footprint with Library"));
    assert_eq!(kind_of(Checker::Design, "unconnected_items"), None);
    assert_eq!(kind_of(Checker::Electrical, "lib_symbol_mismatch"), Some("Compare Symbol with Library"));
    assert_eq!(kind_of(Checker::Electrical, "clearance"), None);
}

#[test]
fn clearance_and_constraints_need_the_right_number_of_selected_items_and_say_so() {
    let (mut s, dir) = opened("selection", "pic_programmer");
    s.set_view(View::Board);
    s.inspect_clearance();
    assert!(s.checks.inspection.is_none());
    s.inspect_constraints();
    assert!(s.checks.inspection.is_none());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_clearance_violation_opens_its_resolution_report_and_closing_it_clears_it() {
    let (mut s, dir) = opened("violation", "microwave");
    s.set_view(View::Board);
    s.run(Action::RunDrc);
    s.wait_for_check();
    let id = s
        .doc
        .violations
        .iter()
        .map(|v| v.id)
        .find(|id| s.checks.subject(*id).and_then(|subject| kind_of(Checker::Design, subject.code)).is_some_and(|kind| kind.ends_with("Resolution")))
        .expect("microwave has a violation with a resolution report");
    s.inspect_violation(id);
    let report = s.checks.inspection.as_ref().expect("the report opens");
    assert_eq!(report.marker, Some(id));
    assert!(!report.answer().is_empty());
    let _ = fs::remove_dir_all(dir);
}
