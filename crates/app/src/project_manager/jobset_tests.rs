use kelvin_engine::jobs::jobset::Jobset;

use super::{Pane, Prompt, jobset};
use crate::shell::State;

#[test]
fn opening_another_jobset_over_unsaved_changes_asks_first_and_cancel_keeps_the_edits() {
    let mut s = State::blank();
    jobset::scene_unsaved(&mut s);
    assert!(matches!(&s.manager.prompt, Some(Prompt::UnsavedJobset { file, next }) if file == "release.kicad_jobset" && next.ends_with("assembly.kicad_jobset")));
    assert!(s.manager.editor.as_ref().is_some_and(|editor| editor.dirty()));
    s.manager.prompt = None;
    assert!(s.manager.editor.as_ref().expect("still open").path.ends_with("release.kicad_jobset"));
}

#[test]
fn save_writes_the_open_file_then_opens_the_next_and_discard_opens_it_without_saving() {
    let mut s = State::blank();
    jobset::scene_unsaved(&mut s);
    let first = s.manager.editor.as_ref().unwrap().path.clone();
    let before = std::fs::read_to_string(&first).unwrap();
    jobset::open_after_unsaved(&mut s, false);
    assert!(s.manager.editor.as_ref().unwrap().path.ends_with("assembly.kicad_jobset") && s.manager.pane == Pane::Jobset);
    assert_eq!(std::fs::read_to_string(&first).unwrap(), before);
    jobset::scene_unsaved(&mut s);
    let first = s.manager.editor.as_ref().unwrap().path.clone();
    let count = Jobset::parse(&std::fs::read_to_string(&first).unwrap()).unwrap().jobs.len();
    jobset::open_after_unsaved(&mut s, true);
    assert!(s.manager.editor.as_ref().unwrap().path.ends_with("assembly.kicad_jobset"));
    assert_eq!(Jobset::parse(&std::fs::read_to_string(&first).unwrap()).unwrap().jobs.len(), count + 1);
}




