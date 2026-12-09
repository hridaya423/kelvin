use serde_json::json;

use super::super::super::keymap::Action;
use super::super::super::open;
use super::super::super::State;
use super::Checker;
use crate::test_ref::reference;

fn opened() -> State {
    let mut s = State::blank();
    s.install(open::open(&reference("kicad/demos/pic_programmer/pic_programmer.kicad_pro"), s.look(), None).unwrap());
    s
}

fn finish(s: &mut State) {
    let result = s.checks.running.as_ref().expect("a check runs").result.recv().expect("the check thread answers");
    s.finish_check(result);
}

#[test]
fn find_next_marker_cases() {
    let cases: &[(&str, fn())] = &[
        ("find_next_marker_walks_the_erc_markers_in_position_order_and_wraps", || {
    let mut s = opened();
    s.run(Action::RunErc);
    finish(&mut s);
    assert_eq!(s.checks.shown, Checker::Electrical);
    let sheets = s.sheets.as_ref().unwrap();
    let page: Vec<&str> = sheets.page_order().into_iter().map(|k| sheets.entries[k].path.as_str()).collect();
    let mut expected: Vec<(usize, i32, i32, u32)> = s
        .doc
        .violations
        .iter()
        .filter_map(|v| match &v.place {
            super::super::super::model::Place::Sheet(path) => page.iter().position(|p| p == path).map(|rank| (rank, v.at.x, v.at.y, v.id)),
            super::super::super::model::Place::Board { .. } => None,
        })
        .collect();
    assert!(expected.len() > 1, "the ERC of pic_programmer lists markers on the sheets");
    expected.sort_unstable();
    s.ui.selected_violation = None;
    for &(.., id) in &expected {
        s.run(Action::FindNextMarker);
        assert_eq!(s.ui.selected_violation, Some(id), "the markers come in the order of the sheet pages, then x, then y");
    }
    s.run(Action::FindNextMarker);
    assert_eq!(s.ui.selected_violation, Some(expected[0].3), "after the last marker the search wraps to the first");
}),
        ("a_fresh_find_next_marker_starts_on_the_current_sheet_as_kicad_does", || {
    use super::super::super::model::Place;
    let mut s = opened();
    s.run(Action::RunErc);
    finish(&mut s);
    let sheets = s.sheets.as_ref().unwrap();
    let on = |path: &str| -> Vec<(i32, i32, u32)> {
        let mut found: Vec<_> = s.doc.violations.iter().filter(|v| matches!(&v.place, Place::Sheet(p) if p == path)).map(|v| (v.at.x, v.at.y, v.id)).collect();
        found.sort_unstable();
        found
    };
    let (index, path) = sheets.entries.iter().enumerate().skip(1).map(|(index, entry)| (index, entry.path.clone())).find(|(_, path)| !on(path).is_empty()).expect("a sheet after the first one has markers");
    let first_here = on(&path)[0].2;
    s.go_to_sheet(index);
    s.ui.selected_violation = None;
    s.run(Action::FindNextMarker);
    assert_eq!(s.ui.selected_violation, Some(first_here), "a fresh search takes the first marker of the sheet on the screen");
}),
        ("find_next_marker_goes_on_after_the_last_found_marker_and_not_after_the_selection", || {
    let mut s = opened();
    s.run(Action::RunErc);
    finish(&mut s);
    let sheets = s.sheets.as_ref().unwrap();
    let page: Vec<&str> = sheets.page_order().into_iter().map(|k| sheets.entries[k].path.as_str()).collect();
    let mut order: Vec<(usize, i32, i32, u32)> = s
        .doc
        .violations
        .iter()
        .filter_map(|v| match &v.place {
            super::super::super::model::Place::Sheet(path) => page.iter().position(|p| p == path).map(|rank| (rank, v.at.x, v.at.y, v.id)),
            super::super::super::model::Place::Board { .. } => None,
        })
        .collect();
    order.sort_unstable();
    assert!(order.len() > 3);
    s.ui.selected_violation = None;
    s.run(Action::FindNextMarker);
    assert_eq!(s.ui.selected_violation, Some(order[0].3));
    s.ui.selected_violation = Some(order[2].3);
    s.run(Action::FindNextMarker);
    assert_eq!(s.ui.selected_violation, Some(order[1].3), "the walk follows the last found marker, as m_afterItem does in KiCad");
}),
    ];
    for (label, case) in cases {
        if let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(*case)) {
            let message = if let Some(text) = payload.downcast_ref::<String>() {
                text.clone()
            } else if let Some(text) = payload.downcast_ref::<&str>() {
                (*text).to_owned()
            } else {
                String::new()
            };
            panic!("{label}: {message}");
        }
    }
}
fn history_len(s: &State) -> usize {
    s.engine.as_ref().unwrap().query("history", &json!({})).unwrap()["entries"].as_array().unwrap().len()
}

#[test]
fn refill_zones_before_performing_drc_decides_whether_the_run_fills_the_zones() {
    let mut s = opened();
    s.checks.refill_zones = false;
    s.run(Action::RunDrc);
    finish(&mut s);
    assert_eq!(history_len(&s), 0, "the run changes nothing without the option");
    s.checks.refill_zones = true;
    s.run(Action::RunDrc);
    finish(&mut s);
    assert_eq!(history_len(&s), 1, "the run fills the zones in one undoable step");
    assert!(s.engine.as_ref().unwrap().can_undo());
    s.run(Action::Undo);
    assert!(!s.engine.as_ref().unwrap().can_undo(), "the fill was the only step");
}

#[test]
fn cancelling_a_run_during_its_zone_refill_keeps_the_fills_of_the_board_and_adds_no_step() {
    let mut s = opened();
    s.checks.refill_zones = true;
    s.run(Action::RunDrc);
    s.run(Action::CancelCheck);
    finish(&mut s);
    assert_eq!(s.checks.finished().map(|(_, cancelled)| cancelled), Some(true));
    assert_eq!(history_len(&s), 0, "a cancelled refill is dropped, as KiCad reverts the commit");
    assert!(!s.engine.as_ref().unwrap().can_undo());
}



#[test]
fn the_zone_refill_of_a_run_happens_on_the_check_thread_and_a_changed_board_drops_it() {
    use kelvin_engine::core::Call;
    let mut s = opened();
    s.checks.refill_zones = true;
    s.run(Action::RunDrc);
    assert_eq!(history_len(&s), 0, "the call returns before the fill is made: the fill belongs to the check thread");
    finish(&mut s);
    assert_eq!(history_len(&s), 1, "the finished run puts the fills into the board as one step");

    s.run(Action::RunDrc);
    s.engine.as_mut().unwrap().apply_batch(&[Call { command: "zone.unfill".into(), args: json!({}) }]).unwrap();
    assert_eq!(history_len(&s), 2);
    finish(&mut s);
    assert_eq!(history_len(&s), 2, "an edit during the run makes the fills stale and they are not kept");
}

#[test]
fn a_panic_on_a_zone_fill_thread_of_the_check_ends_in_the_drc_not_run_toast() {
    let mut s = State::blank();
    let result = super::spawn("kelvin-drc", None, || {
        std::thread::scope(|scope| {
            std::thread::Builder::new().name("kelvin-zone-fill".into()).spawn_scoped(scope, || panic!("a zone fill fails")).expect("the test thread starts");
        });
        Err("the scope did not pass the panic on".into())
    });
    s.start_check(Checker::Design, std::sync::Arc::new(kelvin_engine::progress_reporter::ProgressReporter::new(1)), result);
    while s.checks.running.is_some() {
        s.ui.now += 1.0;
        s.take_check(&mut rune::Tx::default());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let toast = s.ui.toasts.last().expect("the run ends in a toast");
    assert_eq!((toast.title.as_str(), toast.detail.as_str()), ("DRC not run", "The check stopped before it finished."));
}
