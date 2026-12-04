use super::keymap::{Action, Scope};
use super::plot_board_tests::board_copy;
use super::State;

fn words(s: &State) -> String {
    s.find_bar.as_ref().map(|bar| match bar.status {
        super::find_bar::Status::Found { index, total } => format!("{index} of {total}"),
        super::find_bar::Status::NotFound => "not found".to_owned(),
        super::find_bar::Status::End => "no more".to_owned(),
        _ => String::new(),
    }).unwrap_or_default()
}

#[test]
fn common_interactive_findnext_and_findprevious_walk_the_hits_of_the_board_find_bar_and_wrap() {
    let Some((directory, mut s)) = board_copy("find-next") else { return crate::test_skip::skipped() };
    for (action, id) in [(Action::FindNext, "common.Interactive.findNext"), (Action::FindPrevious, "common.Interactive.findPrevious")] {
        let binding = s.keymap.binding(action);
        assert_eq!((binding.id, binding.scope), (id, Scope::Everywhere));
    }
    s.run(Action::Find);
    assert!(s.find_bar.is_some(), "Ctrl+F opens the find bar on a board");
    s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("R1");
    s.run(Action::FindNext);
    let total = s.last_output["hits"].as_array().map(Vec::len).expect("the search ran");
    assert!(total > 2, "{total}");
    assert_eq!(words(&s), format!("1 of {total}"));
    s.run(Action::FindNext);
    assert_eq!(words(&s), format!("2 of {total}"), "F3 steps to the next hit");
    s.run(Action::FindPrevious);
    assert_eq!(words(&s), format!("1 of {total}"), "Shift+F3 steps back");
    s.run(Action::FindPrevious);
    assert_eq!(words(&s), format!("{total} of {total}"), "the search wraps to the last hit");
    assert!(s.find.pcb.hit.is_some(), "the search remembers its hit");
    s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("no such text anywhere");
    s.run(Action::FindNext);
    assert_eq!(words(&s), "not found");
    let _ = std::fs::remove_dir_all(&directory);
}
