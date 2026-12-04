use std::path::Path;

use kelvin_engine::geom::V2;

use super::keymap::Action;
use super::tools::Active;
use super::{State, View, open};

const BOARD: &str = "D:/kelvin/ref/kicad/qa/data/pcbnew/issue17971/issue17971.kicad_pcb";

#[test]
fn dragging_a_track_of_a_tuning_pattern_with_the_move_tool_slides_the_pattern_in_one_undo_step() {
    let source = Path::new(BOARD);
    if !source.is_file() {
        return crate::test_skip::skipped();
    }
    let dir = std::env::temp_dir().join(format!("kelvin-tuning-move-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let copy = dir.join("issue17971.kicad_pcb");
    std::fs::copy(source, &copy).unwrap();
    let mut s = State::blank();
    s.install(open::open(&copy, s.look(), None).unwrap());
    s.ui.view = View::Board;
    let generator = s.engine.as_ref().unwrap().design().pcb().generators[0].clone();
    let before = generator.pattern.origin;
    s.set_selection([generator.members[0]].into_iter().collect());
    s.ui.pointer = Some(super::tools::screen(&s, before));
    s.run(Action::Move);
    assert!(matches!(s.tools.active, Some(Active::Move(_))), "the move tool runs");
    let point = super::tools::screen(&s, before + V2::new(0, 500_000));
    super::tools::moved(&mut s, point, &mut rune::Tx::default());
    assert!(super::tools::pattern_preview_shown(&s), "the drag shows the pattern at the cursor before the click");
    super::tools::commit_move(&mut s);
    let moved = &s.engine.as_ref().unwrap().design().pcb().generators[0];
    assert_eq!(moved.pattern.origin.x, before.x, "the pattern slides along its line");
    assert!(moved.pattern.origin.y > before.y, "the origin followed the drag: {} to {}", before.y, moved.pattern.origin.y);
    assert!(!moved.members.is_empty(), "the pattern was tuned again between the moved ends");
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(s.engine.as_ref().unwrap().design().pcb().generators[0].pattern.origin, before, "the drag is one undo step");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_click_on_a_track_of_a_tuning_pattern_selects_the_whole_pattern_as_kicads_selection_tool_does() {
    let source = Path::new(BOARD);
    if !source.is_file() {
        return crate::test_skip::skipped();
    }
    let dir = std::env::temp_dir().join(format!("kelvin-tuning-click-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let copy = dir.join("issue17971.kicad_pcb");
    std::fs::copy(source, &copy).unwrap();
    let mut s = State::blank();
    s.install(open::open(&copy, s.look(), None).unwrap());
    s.ui.view = View::Board;
    let (pattern, middle) = {
        let board = s.engine.as_ref().unwrap().design().pcb();
        let generator = &board.generators[0];
        let member = board.tracks.iter().find(|track| track.uuid() == generator.members[0]).unwrap();
        let kelvin_engine::pcb::track::BoardTrack::Track(track) = member else { panic!("a member is a segment") };
        (generator.uuid, V2::new((track.start.x + track.end.x) / 2, (track.start.y + track.end.y) / 2))
    };
    let point = super::tools::screen(&s, middle);
    super::tools::select::select_point(&mut s, point, super::tools::select::Modifiers::default());
    assert_eq!(s.selected.iter().copied().collect::<Vec<_>>(), vec![pattern], "the pattern is selected, not its track");
    let _ = std::fs::remove_dir_all(&dir);
}
