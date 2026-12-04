use std::path::Path;

use kelvin_engine::jobs::RPT_SEVERITY_WARNING;
use serde_json::{Value, json};

use super::super::super::keymap::Action;
use super::super::super::open;
use super::super::super::{State, View};
use super::{Checker, Section, Severity};

const PIC: &str = "D:/kelvin/ref/kicad/demos/pic_programmer/pic_programmer.kicad_pro";

fn opened() -> State {
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s
}

fn finish(s: &mut State) {
    let result = s.checks.running.as_ref().expect("a check runs").result.recv().expect("the check thread answers");
    s.finish_check(result);
}

fn texts(markers: &Value) -> Vec<String> {
    markers["pages"].as_array().unwrap().iter().flat_map(|page| page["markers"].as_array().unwrap()).map(|m| m["text"].as_str().unwrap().to_owned()).collect()
}

fn messages(s: &State) -> Vec<String> {
    s.doc.violations.iter().map(|v| v.message.clone()).collect()
}

#[test]
fn the_panel_lists_what_the_queries_list_and_steps_through_the_shown_page() {
    let mut s = opened();
    s.run(Action::RunDrc);
    assert!(s.checks.running.is_some());
    finish(&mut s);
    let engine = s.engine.as_ref().unwrap();
    assert_eq!(engine.query("history", &json!({})).unwrap()["entries"].as_array().unwrap().len(), 1);
    assert_eq!(messages(&s), texts(&engine.query("drc.markers", &json!({})).unwrap()));
    assert!(s.doc.violations.iter().all(|v| v.severity == Severity::Warning));

    let ids = s.checks.page_ids();
    assert!(ids.len() > 2);
    s.run(Action::NextMarker);
    assert_eq!(s.ui.selected_violation, Some(ids[0]));
    assert_eq!(s.ui.view, View::Board);
    s.run(Action::NextMarker);
    assert_eq!(s.ui.selected_violation, Some(ids[1]));
    s.run(Action::PrevMarker);
    s.run(Action::PrevMarker);
    assert_eq!(s.ui.selected_violation, Some(ids[0]));

    s.toggle_severity(RPT_SEVERITY_WARNING);
    assert!(s.doc.violations.is_empty() && s.checks.hides_markers());
    assert_eq!(s.ui.selected_violation, None);
    s.toggle_severity(RPT_SEVERITY_WARNING);
    s.show_page(Section::Ignored);
    assert_eq!(s.checks.rows.len(), s.checks.ignored().len());

    s.run(Action::RunErc);
    finish(&mut s);
    assert_eq!(s.checks.shown, Checker::Electrical);
    assert_eq!(messages(&s), texts(&s.engine.as_ref().unwrap().query("erc.markers", &json!({})).unwrap()));
    assert_eq!(s.checks.page(), Section::Violations);
}

#[test]
fn a_cancelled_check_keeps_what_it_found_and_says_so() {
    let mut s = opened();
    s.checks.refill_zones = false;
    s.run(Action::RunDrc);
    s.run(Action::CancelCheck);
    finish(&mut s);
    let (_, cancelled) = s.checks.finished().unwrap();
    assert!(cancelled);
    assert!(s.engine.as_ref().unwrap().query("history", &json!({})).unwrap()["entries"].as_array().unwrap().is_empty());
    s.run(Action::RunDrc);
    finish(&mut s);
    assert_eq!(s.checks.finished().map(|(_, cancelled)| cancelled), Some(false));
}

#[test]
fn find_next_marker_walks_the_erc_markers_in_position_order_and_wraps() {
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
}

fn history_len(s: &State) -> usize {
    s.engine.as_ref().unwrap().query("history", &json!({})).unwrap()["entries"].as_array().unwrap().len()
}

#[test]
fn the_selected_drc_marker_shows_its_path_and_an_unselected_one_does_not() {
    let mut s = State::blank();
    s.install(open::open(Path::new("D:/kelvin/ref/kicad/qa/data/pcbnew/issue24355/issue24355.kicad_pro"), s.look(), None).unwrap());
    s.run(Action::RunDrc);
    finish(&mut s);
    let with_path = s.checks.drc.as_ref().unwrap().markers.markers.iter().position(|m| m.drawn() && m.path.is_some()).expect("the board has a marker with a path");
    assert!(!s.pcb.as_ref().unwrap().path_shown());
    s.travel_to_violation(with_path as u32 + 1);
    assert!(s.pcb.as_ref().unwrap().path_shown());
    s.ui.selected_violation = None;
    s.sync_marker_path();
    assert!(!s.pcb.as_ref().unwrap().path_shown());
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
fn test_for_parity_between_pcb_and_schematic_decides_whether_the_parity_page_is_filled() {
    let mut s = opened();
    s.checks.refill_zones = false;
    s.checks.test_footprints = false;
    s.run(Action::RunDrc);
    finish(&mut s);
    assert!(!s.checks.drc.as_ref().unwrap().markers.footprint_tests_run);
    s.checks.test_footprints = true;
    s.run(Action::RunDrc);
    finish(&mut s);
    assert!(s.checks.drc.as_ref().unwrap().markers.footprint_tests_run);
    s.show_page(Section::Parity);
    let args = json!({ "parity": true, "severities": ["error", "warning"] });
    let query = s.engine.as_ref().unwrap().query("drc.markers", &args).unwrap();
    assert_eq!(s.checks.rows.len(), query["pages"][2]["markers"].as_array().unwrap().len());
}

#[test]
fn the_all_errors_options_start_from_the_saved_settings_and_change_what_the_run_lists() {
    let dir = std::env::temp_dir().join(format!("kelvin-show-all-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy("D:/kelvin/ref/kicad/qa/data/eeschema/issue24328/issue24328.kicad_sch", dir.join("issue24328.kicad_sch")).unwrap();
    let mut s = State::blank();
    s.install(open::open(&dir.join("issue24328.kicad_sch"), s.look(), None).unwrap());
    assert!(!s.ui.eeschema.erc_show_all_errors && !s.ui.pcbnew.drc_report_all_track_errors, "KiCad saves both options off");
    let not_driven = |s: &State| s.doc.violations.iter().filter(|v| v.message.contains("Input Power pin not driven")).count();
    s.run(Action::RunErc);
    finish(&mut s);
    let first_only = not_driven(&s);
    s.toggle_show_all_errors();
    assert!(s.ui.eeschema.erc_show_all_errors);
    s.run(Action::RunErc);
    finish(&mut s);
    assert!(not_driven(&s) > first_only, "{} markers with the option on, {first_only} with it off", not_driven(&s));
    s.toggle_report_all_track_errors();
    assert!(s.ui.pcbnew.drc_report_all_track_errors);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_cross_probe_options_gate_what_a_click_on_a_violation_does() {
    let mut s = opened();
    s.run(Action::RunErc);
    finish(&mut s);
    assert!(s.ui.eeschema.erc_crossprobe && s.ui.eeschema.erc_scroll_on_crossprobe, "KiCad saves both options on");
    let with_items: Vec<u32> = s.doc.violations.iter().filter(|v| !v.ids.is_empty()).map(|v| v.id).collect();
    assert!(with_items.len() > 1);
    s.toggle_erc_crossprobe();
    s.selected.clear();
    s.click_violation(with_items[0]);
    assert_eq!(s.ui.selected_violation, Some(with_items[0]));
    assert!(s.selected.is_empty(), "with Cross-probe Selected Items off the click selects no item");
    s.toggle_erc_crossprobe();
    s.toggle_erc_scroll_on_crossprobe();
    s.click_violation(with_items[1]);
    assert!(!s.selected.is_empty(), "the click selects the items of the violation");
    s.toggle_erc_scroll_on_crossprobe();
    assert!(s.ui.eeschema.erc_crossprobe && s.ui.eeschema.erc_scroll_on_crossprobe);
}

#[test]
fn find_next_marker_with_the_selection_only_option_walks_the_selected_marker_alone() {
    let mut s = opened();
    s.run(Action::RunErc);
    finish(&mut s);
    let ids = s.checks.page_ids();
    assert!(ids.len() > 2);
    s.find.selected_only = true;
    s.ui.selected_violation = None;
    s.run(Action::FindNextMarker);
    assert_eq!(s.ui.selected_violation, None, "with nothing selected the search finds no marker");
    s.ui.selected_violation = Some(ids[1]);
    s.run(Action::FindNextMarker);
    assert_eq!(s.ui.selected_violation, Some(ids[1]), "the search stays inside the selection and wraps to the selected marker");
    s.find.selected_only = false;
    s.run(Action::FindNextMarker);
    assert_ne!(s.ui.selected_violation, Some(ids[1]), "without the option the walk goes on to the next marker");
}

#[test]
fn a_fresh_find_next_marker_starts_on_the_current_sheet_as_kicad_does() {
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
}

#[test]
fn find_next_marker_goes_on_after_the_last_found_marker_and_not_after_the_selection() {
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
fn a_jump_to_a_violation_started_by_a_key_jumps_and_one_started_by_the_pointer_glides() {
    let mut s = opened();
    s.canvases[super::super::super::BOARD].set_viewport([1440.0, 900.0]);
    s.run(Action::RunDrc);
    finish(&mut s);
    let ids = s.checks.page_ids();
    let (first, last) = (ids[0], *ids.last().unwrap());
    let settled = |s: &State| {
        let canvas = &s.canvases[super::super::super::BOARD];
        canvas.destination() == (canvas.center, canvas.points_per_nm)
    };
    s.ui.by_key = true;
    s.click_violation(first);
    s.ui.by_key = false;
    assert!(settled(&s), "a jump that a key started lands in the same frame");
    s.click_violation(last);
    assert!(!settled(&s), "a jump that the pointer started glides");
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
