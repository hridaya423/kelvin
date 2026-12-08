use std::fs;
use std::path::{Path, PathBuf};

use kelvin_engine::jobs::{RPT_SEVERITY_ERROR, RPT_SEVERITY_EXCLUSION, RPT_SEVERITY_WARNING};
use serde_json::json;

use super::super::super::keymap::Action;
use super::super::super::open;
use super::super::super::{State, View};
use super::super::edit::{CheckPick, Level, exclude, marker_menu, pick_now, press_row};
use super::{Checker, Section, Severity};
use crate::test_ref::reference;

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

fn opened(name: &str) -> (State, PathBuf) {
    let dir = std::env::temp_dir().join(format!("kelvin-checks-panel-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    copy_dir(&reference("kicad/demos/pic_programmer"), &dir);
    let mut s = State::blank();
    s.install(open::open(&dir.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    (s, dir)
}

fn finish(s: &mut State) {
    let result = s.checks.running.as_ref().expect("a check runs").result.recv().expect("the check thread answers");
    s.finish_check(result);
}

fn counts(s: &State) -> [usize; 3] {
    let badges = s.checks.badges().unwrap();
    [badges[0].0, badges[1].0, badges[2].0]
}

fn first(s: &State) -> u32 {
    s.doc.violations.first().expect("the run lists a violation").id
}

#[test]
fn an_exclusion_with_a_comment_moves_the_badges_survives_undo_and_redo_and_is_in_the_project_file() {
    let (mut s, dir) = opened("exclude");
    s.run(Action::RunErc);
    finish(&mut s);
    let before = counts(&s);
    let id = first(&s);
    let key = s.checks.subject(id).unwrap().key;
    let was_warning = s.doc.violations[0].severity == Severity::Warning;

    exclude(&mut s, id, "checked by hand");
    let after = counts(&s);
    assert_eq!(after[2], before[2] + 1);
    assert_eq!(after[0] + after[1] + 1, before[0] + before[1]);
    assert!(s.checks.severities() & RPT_SEVERITY_EXCLUSION == 0, "the default filter hides the exclusion");
    assert!(!s.doc.violations.iter().any(|v| v.id == id) || s.doc.violations.iter().find(|v| v.id == id).unwrap().severity != Severity::Exclusion);

    s.toggle_severity(RPT_SEVERITY_EXCLUSION);
    let marker = s.checks.erc.as_ref().unwrap().markers.markers.iter().find(|m| m.node.key == key).unwrap();
    assert!(marker.node.is_excluded());
    assert_eq!(marker.node.comment.as_deref(), Some("checked by hand"));
    assert!(marker.node.text.starts_with(if was_warning { "Excluded warning: " } else { "Excluded error: " }), "{}", marker.node.text);
    assert_eq!(s.checks.erc_screen().len(), s.checks.erc_drawn.iter().flatten().count());
    let drawn = s.sheets.as_ref().unwrap().markers.iter().filter(|m| m.marker.layer == kelvin_engine::settings::layer_ids::LAYER_ERC_EXCLUSION).count();
    assert_eq!(drawn, after[2], "the sheet draws each exclusion with the exclusion colour");

    let project = fs::read_to_string(dir.join("pic_programmer.kicad_pro")).unwrap();
    assert!(!project.contains("checked by hand"), "the project file changes on save");
    s.run(Action::Save);
    let project = fs::read_to_string(dir.join("pic_programmer.kicad_pro")).unwrap();
    assert!(project.contains("checked by hand") && project.contains("erc_exclusions"));

    s.run(Action::Undo);
    assert_eq!(counts(&s), before);
    let marker = s.checks.erc.as_ref().unwrap().markers.markers.iter().find(|m| m.node.key == key).unwrap();
    assert!(!marker.node.is_excluded() && marker.node.comment.is_none());
    s.run(Action::Redo);
    assert_eq!(counts(&s), after);

    let at = s.checks.erc.as_ref().unwrap().markers.markers.iter().position(|m| m.node.key == key).unwrap() as u32 + 1;
    pick_now(&mut s, CheckPick::RemoveExclusion(at));
    assert_eq!(counts(&s), before);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn ignoring_a_test_removes_its_markers_from_the_lists_and_the_sheets() {
    let (mut s, dir) = opened("ignore");
    s.run(Action::RunErc);
    finish(&mut s);
    let id = first(&s);
    let subject = s.checks.subject(id).unwrap();
    let of_test = s.checks.erc.as_ref().unwrap().markers.markers.iter().filter(|m| m.code.key() == subject.code).count();
    let total = s.checks.erc.as_ref().unwrap().markers.markers.len();
    let drawn = s.sheets.as_ref().unwrap().markers.len();
    let ignored = s.checks.ignored().len();

    pick_now(&mut s, CheckPick::Severity(subject.code.into(), Level::Ignore));
    let f = s.checks.erc.as_ref().unwrap();
    assert_eq!(f.markers.markers.len(), total - of_test);
    assert_eq!(s.checks.ignored().len(), ignored + 1);
    assert!(s.sheets.as_ref().unwrap().markers.len() < drawn);
    assert!(s.checks.ignored_code(s.checks.ignored().len() - 1).is_some());

    s.run(Action::Undo);
    assert_eq!(s.checks.ignored().len(), ignored, "the severity goes back; the markers wait for the next run");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_severity_change_follows_the_test_in_the_lists() {
    let (mut s, dir) = opened("severity");
    s.run(Action::RunErc);
    finish(&mut s);
    let warnings = counts(&s)[1];
    assert!(warnings > 0);
    let id = s.doc.violations.iter().find(|v| v.severity == Severity::Warning).unwrap().id;
    let code = s.checks.subject(id).unwrap().code;
    let of_test = s.checks.erc.as_ref().unwrap().markers.markers.iter().filter(|m| m.code.key() == code && m.node.severity == RPT_SEVERITY_WARNING).count();

    pick_now(&mut s, CheckPick::Severity(code.into(), Level::Error));
    let after = counts(&s);
    assert_eq!(after[1], warnings - of_test);
    assert!(s.checks.erc.as_ref().unwrap().markers.markers.iter().filter(|m| m.code.key() == code).all(|m| m.node.severity == RPT_SEVERITY_ERROR));
    assert!(s.doc.violations.iter().filter(|v| v.rule == s.checks.subject(v.id).unwrap().title).all(|v| v.severity != Severity::Exclusion));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_marker_and_every_marker_can_be_deleted() {
    let (mut s, dir) = opened("delete");
    s.run(Action::RunErc);
    finish(&mut s);
    let total = s.doc.violations.len();
    let drawn = s.sheets.as_ref().unwrap().markers.len();
    assert!(total > 1);
    let id = first(&s);
    pick_now(&mut s, CheckPick::Delete(id));
    assert_eq!(s.doc.violations.len(), total - 1);
    assert_eq!(s.sheets.as_ref().unwrap().markers.len(), drawn - 1);
    assert_eq!(s.ui.selected_violation, None);

    pick_now(&mut s, CheckPick::DeleteAll(false));
    assert!(s.doc.violations.is_empty());
    assert!(s.sheets.as_ref().unwrap().markers.is_empty());
    assert_eq!(counts(&s), [0, 0, 0]);

    s.run(Action::RunDrc);
    finish(&mut s);
    assert!(!s.doc.violations.is_empty());
    s.toggle_severity(RPT_SEVERITY_EXCLUSION);
    let id = first(&s);
    exclude(&mut s, id, "");
    pick_now(&mut s, CheckPick::DeleteAll(false));
    assert_eq!(s.checks.drc.as_ref().unwrap().markers.markers.iter().filter(|m| m.node.is_excluded()).count(), 1, "the exclusion stays");
    pick_now(&mut s, CheckPick::DeleteAll(true));
    assert!(s.checks.drc.as_ref().unwrap().markers.markers.is_empty());
    assert_eq!(s.ui.view, View::Board);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_saved_report_is_the_report_of_the_checker_in_the_format_of_the_file() {
    let (mut s, dir) = opened("report");
    s.run(Action::RunErc);
    finish(&mut s);
    s.show_checker(Checker::Electrical);
    let text = dir.join("ERC.rpt");
    let json = dir.join("ERC.json");
    s.save_report(Checker::Electrical, text.clone());
    s.save_report(Checker::Electrical, json.clone());
    s.wait_for_check();
    let engine = s.engine.as_ref().unwrap();
    let query = |format: &str| engine.query("erc.report", &json!({ "format": format, "severities": ["error", "warning"] })).unwrap()["text"].as_str().unwrap().to_owned();
    let mask = |text: &str| text.lines().filter(|l| !l.contains("\"date\"") && !l.contains("Created on") && !l.contains("report (20")).collect::<Vec<_>>().join("\n");
    assert_eq!(mask(&fs::read_to_string(&text).unwrap()), mask(&query("report")));
    assert_eq!(mask(&fs::read_to_string(&json).unwrap()), mask(&query("json")));
    s.save_report(Checker::Electrical, dir.join("ERC"));
    s.wait_for_check();
    assert!(dir.join("ERC.rpt").exists());
    assert_eq!(s.checks.page(), Section::Violations);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_saved_drc_report_lists_the_markers_of_the_dialog_without_running_the_check_again() {
    let (mut s, dir) = opened("drc-report");
    s.run(Action::RunDrc);
    finish(&mut s);
    s.show_checker(Checker::Design);
    let mask = |text: &str| text.lines().filter(|l| !l.contains("\"date\"") && !l.contains("Created on") && !l.contains("report (20")).collect::<Vec<_>>().join("\n");
    let save = |s: &mut State, name: &str| {
        let path = dir.join(name);
        s.save_report(Checker::Design, path.clone());
        s.wait_for_check();
        fs::read_to_string(path).expect("the report is written")
    };
    let query = |s: &State, format: &str, severities: &[&str]| s.engine.as_ref().unwrap().query("drc.report", &json!({ "format": format, "severities": severities })).unwrap()["text"].as_str().unwrap().to_owned();
    for (name, format) in [("DRC.rpt", "report"), ("DRC.json", "json")] {
        assert_eq!(mask(&save(&mut s, name)), mask(&query(&s, format, &["error", "warning"])), "{format}");
    }

    let id = first(&s);
    exclude(&mut s, id, "checked by hand");
    s.toggle_severity(RPT_SEVERITY_EXCLUSION);
    let excluded = save(&mut s, "excluded.rpt");
    assert!(excluded.contains("checked by hand"), "{excluded}");
    assert_eq!(mask(&excluded), mask(&query(&s, "report", &["error", "warning", "exclusion"])));

    pick_now(&mut s, CheckPick::DeleteAll(true));
    let emptied = save(&mut s, "deleted.rpt");
    assert!(emptied.contains("** Found 0 DRC violations **") && emptied.contains("** Found 0 unconnected pads **"), "{emptied}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_row_keeps_the_start_of_its_message_so_the_kind_of_problem_is_never_cut() {
    use super::{grouped, without_severity};
    let violation = |id: u32, message: &str| crate::shell::model::Violation {
        id,
        severity: crate::shell::model::Severity::Warning,
        rule: "Footprint link issues".into(),
        message: format!("Warning: {message}"),
        items: Vec::new(),
        ids: Vec::new(),
        place: crate::shell::model::Place::Board { marker: true },
        at: kelvin_engine::geom::V2::ZERO,
        sheets: Vec::new(),
    };
    let library = [
        violation(1, "The current configuration does not include the footprint library 'Capacitor_THT'"),
        violation(2, "The current configuration does not include the footprint library 'Resistor_THT'"),
    ];
    let (_, texts) = grouped(&[1, 2], &library);
    assert_eq!(texts[1], "The current configuration does not include the footprint library 'Capacitor_THT'");
    assert!(texts[1..].iter().all(|text| text.starts_with("The current configuration")));
    assert_eq!(without_severity("Excluded warning: A"), without_severity("Warning: A"));
}

#[test]
fn the_rows_of_a_page_have_a_header_for_each_run_of_a_rule() {
    let (mut s, dir) = opened("groups");
    s.run(Action::RunErc);
    finish(&mut s);
    let groups: Vec<u32> = s.checks.rows.iter().filter_map(|row| if let super::Row::Group { count, .. } = row { Some(*count) } else { None }).collect();
    let markers = s.checks.rows.iter().filter(|row| matches!(row, super::Row::Marker(_))).count();
    assert_eq!(s.checks.row_text.len(), s.checks.rows.len());
    assert!(groups.iter().all(|&count| count >= 2));
    assert_eq!(s.checks.page_ids().len(), markers);
    let _ = fs::remove_dir_all(dir);
}

fn entry_of_the_inspect_menu(s: &State) -> Action {
    let hits: Vec<_> = super::super::super::palette::menubar::groups(s, "Exclude Marker").into_iter().flat_map(|group| group.hits).collect();
    let entry = hits.iter().find(|hit| hit.label.contains("Exclude Marker")).unwrap_or_else(|| panic!("the Inspect menu lists Exclude Marker: {:?}", hits.iter().map(|hit| &hit.label).collect::<Vec<_>>()));
    match entry.target {
        super::super::super::palette::Target::Command(action) => action,
        _ => panic!("the entry resolves to no command: {}", entry.label),
    }
}

#[test]
fn common_checker_excludemarker_runs_on_the_selected_drc_marker_in_the_board_editor() {
    let (mut s, dir) = opened("exclude-entry-board");
    s.set_view(View::Board);
    s.run(Action::RunDrc);
    finish(&mut s);
    let action = entry_of_the_inspect_menu(&s);
    assert_eq!(action, Action::ExcludeMarker);
    assert_eq!(s.keymap.binding(action).id, "common.Checker.excludeMarker");
    s.ui.selected_violation = None;
    assert!(super::super::super::palette::disabled(&s, &super::super::super::palette::Target::Command(action)).is_some(), "no marker is selected");
    let before = counts(&s);
    s.run(action);
    assert_eq!(counts(&s), before, "no marker is selected: nothing changes");
    let id = first(&s);
    s.ui.selected_violation = Some(id);
    s.run(action);
    let after = counts(&s);
    assert_eq!(after[2], before[2] + 1);
    assert_eq!(after[0] + after[1] + 1, before[0] + before[1]);
    assert!(s.checks.drc.as_ref().unwrap().markers.markers.iter().any(|m| m.node.is_excluded()));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn common_checker_excludemarker_runs_on_the_selected_erc_marker_in_the_schematic_editor() {
    let (mut s, dir) = opened("exclude-entry-sheet");
    s.set_view(View::Schematic);
    s.run(Action::RunErc);
    finish(&mut s);
    let action = entry_of_the_inspect_menu(&s);
    assert_eq!(action, Action::ExcludeMarker);
    let before = counts(&s);
    let id = first(&s);
    s.ui.selected_violation = Some(id);
    s.run(action);
    let after = counts(&s);
    assert_eq!(after[2], before[2] + 1);
    assert_eq!(after[0] + after[1] + 1, before[0] + before[1]);
    assert!(s.checks.erc.as_ref().unwrap().markers.markers.iter().any(|m| m.node.is_excluded()));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn an_injected_marker_is_listed_on_the_violations_page_with_the_text_of_its_item() {
    let (directory, mut s) = crate::shell::plot_board_tests::board_copy("inject-drc");
    let footprint = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints[0].uuid;
    let args = serde_json::json!({ "severity": "error", "message": "Injected by a plugin", "items": [footprint.to_string()], "point": [1_000_000, 2_000_000] });
    s.engine_apply(kelvin_engine::core::Call { command: "board.inject_marker".into(), args }).unwrap();
    let injected = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.markers.clone();
    assert_eq!(injected.len(), 1);
    s.list_injected_markers(injected);
    let drc = s.checks.drc.as_ref().expect("the list exists without a run");
    assert_eq!((drc.markers.markers.len(), drc.markers.errors, drc.markers.warnings), (1, 1, 0));
    let node = &drc.markers.markers[0].node;
    assert_eq!(node.text, "Error: Injected by a plugin");
    assert_eq!(node.items.len(), 1);
    assert!(!node.items[0].1.is_empty(), "the item has the description of the footprint");
    s.show_checker(Checker::Design);
    assert_eq!(s.doc.violations.len(), 1);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_markers_choice_of_the_delete_items_dialog_deletes_the_markers_of_the_board_and_keeps_its_items() {
    use super::super::super::palette::form::{self, Input};

    let (mut s, dir) = opened("delete-items-markers");
    s.run(Action::RunDrc);
    finish(&mut s);
    assert!(!s.checks.drc.as_ref().unwrap().markers.markers.is_empty());
    let tracks = s.engine.as_ref().unwrap().design().pcb().tracks.len();
    s.run(Action::DeleteItems);
    let field = s.palette.form.as_mut().unwrap().fields.iter_mut().find(|f| f.def.name == "markers").expect("the dialog has the Markers choice");
    field.input = Input::Toggle(Some(true));
    form::apply(&mut s);
    assert!(s.checks.drc.as_ref().unwrap().markers.markers.is_empty());
    assert_eq!(s.engine.as_ref().unwrap().design().pcb().tracks.len(), tracks);
    let _ = fs::remove_dir_all(dir);
}

fn listed_markers(s: &State) -> Vec<u32> {
    s.checks.rows.iter().filter_map(|row| if let super::Row::Marker(id) = row { Some(*id) } else { None }).collect()
}

fn menu_pick(s: &State, label: &str) -> CheckPick {
    let rows = &s.palette.menu.as_ref().expect("a menu opens").rows;
    rows.iter()
        .find_map(|row| match row {
            super::super::super::palette::menu::Row::Item { label: l, pick: super::super::super::palette::menu::Pick::Check(pick), .. } if l == label => Some(pick.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the menu lists {label}"))
}

#[test]
fn ctrl_and_shift_pick_several_rows_and_one_menu_choice_excludes_them_all_as_one_undo_step() {
    let (mut s, dir) = opened("many");
    s.run(Action::RunErc);
    finish(&mut s);
    let rows = listed_markers(&s);
    assert!(rows.len() >= 4, "{rows:?}");
    let before = counts(&s);

    press_row(&mut s, rows[0], false, false);
    press_row(&mut s, rows[2], true, false);
    assert_eq!(s.checks.picked, vec![rows[0], rows[2]]);
    press_row(&mut s, rows[2], true, false);
    assert_eq!(s.checks.picked, vec![rows[0]]);
    press_row(&mut s, rows[1], false, false);
    press_row(&mut s, rows[3], false, true);
    assert_eq!(s.checks.picked, rows[1..=3].to_vec());

    marker_menu(&mut s, rows[2], [0.0; 4]);
    let pick = menu_pick(&s, "Exclude 3 violations");
    pick_now(&mut s, pick);
    let after = counts(&s);
    assert_eq!(after[2], before[2] + 3);
    s.run(Action::Undo);
    assert_eq!(counts(&s), before, "one undo takes back every exclusion of the choice");
    press_row(&mut s, rows[0], false, false);
    assert!(s.checks.picked.is_empty(), "a plain click picks one row again");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_right_click_on_a_marker_of_the_canvas_opens_the_menu_of_its_row() {
    let (mut s, dir) = opened("canvas-menu");
    s.run(Action::RunErc);
    finish(&mut s);
    s.canvases[super::super::super::SHEET].set_viewport([1200.0, 800.0]);
    let id = listed_markers(&s)[0];
    s.click_violation(id);
    let v = s.doc.violations.iter().find(|v| v.id == id).unwrap().clone();
    let on = super::super::super::tools::screen(&s, v.at + kelvin_engine::geom::V2::new(1500, 1500));
    assert_eq!(super::super::super::tools::marker_at(&s, on), Some(id));
    let off = super::super::super::tools::screen(&s, v.at - kelvin_engine::geom::V2::new(50_000, 50_000));
    assert_eq!(super::super::super::tools::marker_at(&s, off), None);
    marker_menu(&mut s, id, [0.0; 4]);
    menu_pick(&s, "Exclude this violation");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_click_on_a_violation_frames_it_with_its_surroundings_and_keeps_the_list_and_message_on_screen() {
    let (mut s, dir) = opened("go-to");
    s.set_view(View::Board);
    s.canvases[super::super::super::BOARD].set_viewport([1200.0, 800.0]);
    s.run(Action::RunDrc);
    finish(&mut s);
    let id = listed_markers(&s).into_iter().find(|id| s.doc.violations.iter().any(|v| v.id == *id && !v.ids.is_empty())).expect("a violation names an item");
    s.click_violation(id);
    let (_, scale) = s.canvases[super::super::super::BOARD].destination();
    let shown_mm = 800.0 / scale / 1e6;
    assert!(shown_mm >= 10.0, "the view shows {shown_mm:.2} mm around the violation");
    assert!(s.ui.selected_violation == Some(id) && s.ui.checks_open);
    assert!(super::super::super::violation_owns_selection(&s), "the inspector folds and the full list stays in the right column");
    s.set_selection(Default::default());
    assert!(!super::super::super::violation_owns_selection(&s));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_long_message_shows_its_last_whole_words_in_a_row() {
    use crate::shell::checks::last_words;
    assert_eq!(last_words("The current configuration does not include the footprint library 'Capacitor_THT'"), "\u{2026} library 'Capacitor_THT'");
    assert_eq!(last_words("Pin not connected"), "Pin not connected");
    assert_eq!(last_words("Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"), "Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
}

fn probe_the_sheet_scene(s: &mut State) -> usize {
    use kelvin_engine::geom::V2;
    use kelvin_render::{LayerStyle, Shape};
    let scene = &mut s.canvases[crate::shell::SHEET].scene;
    let layer = scene.add_layer(LayerStyle { color: [1.0; 3], opacity: 1.0, visible: true });
    for k in 0..1_000 {
        scene.insert(layer, &Shape::Circle { center: V2::new(k * 1_000, 0), radius: 100 });
    }
    scene.primitive_count()
}

#[test]
fn a_check_rebuilds_the_sheet_only_when_the_sheet_markers_change() {
    let (mut s, dir) = opened("sheet-rebuild");
    let count = |s: &State| s.canvases[crate::shell::SHEET].scene.primitive_count();
    let probed = probe_the_sheet_scene(&mut s);
    s.run(Action::RunDrc);
    finish(&mut s);
    assert!(s.checks.drc.is_some());
    assert_eq!(count(&s), probed, "a board check draws no sheet marker, so the sheet is not built again");
    s.run(Action::RunErc);
    finish(&mut s);
    assert!(!s.sheets.as_ref().unwrap().markers.is_empty(), "the schematic of the demo has findings");
    assert!(count(&s) < probed, "new sheet markers are drawn");
    let probed = probe_the_sheet_scene(&mut s);
    s.delete_board_markers();
    assert_eq!(count(&s), probed, "deleting the board markers leaves the sheet");
    let _ = fs::remove_dir_all(&dir);
}

fn kux_drawn(s: &State) -> Vec<u64> {
    s.canvases[crate::shell::SHEET].scene.digest_drawn()
}

fn kux_built_new(s: &mut State) -> Vec<u64> {
    s.sheets.as_mut().unwrap().forget_visits();
    s.rebuild_sheet();
    kux_drawn(s)
}

#[test]
fn kux_after_every_marker_path_the_shown_sheet_equals_a_sheet_built_new() {
    let (mut s, dir) = opened("kux-fresh");
    s.set_view(View::Schematic);
    kux_built_new(&mut s);
    let mut differing = Vec::new();
    let mut check = |s: &mut State, what: &str| {
        let kept = kux_drawn(s);
        if kept != kux_built_new(s) {
            differing.push(what.to_owned());
        }
    };
    s.run(Action::RunDrc);
    finish(&mut s);
    check(&mut s, "first DRC, no ERC yet");
    s.run(Action::RunErc);
    finish(&mut s);
    check(&mut s, "ERC");
    s.run(Action::RunErc);
    finish(&mut s);
    check(&mut s, "ERC again");
    let current = s.sheets.as_ref().unwrap().current;
    let symbol = s.doc.components.iter().flat_map(|c| &c.symbols).find(|r| r.sheet == current).unwrap().id;
    s.set_selection([symbol].into_iter().collect());
    s.run(Action::RunDrc);
    finish(&mut s);
    check(&mut s, "DRC with a symbol selected");
    s.delete_board_markers();
    check(&mut s, "board markers deleted");
    s.show_checker(Checker::Electrical);
    let id = first(&s);
    exclude(&mut s, id, "kux");
    check(&mut s, "ERC exclusion");
    s.go_to_sheet(1);
    s.go_to_sheet(0);
    s.run(Action::RunDrc);
    finish(&mut s);
    s.go_to_sheet(1);
    check(&mut s, "visited sheet after a DRC");
    s.go_to_sheet(0);
    s.run(Action::RunErc);
    finish(&mut s);
    s.go_to_sheet(1);
    check(&mut s, "visited sheet after an ERC");
    s.set_view(View::Board);
    s.run(Action::RunErc);
    finish(&mut s);
    s.set_view(View::Schematic);
    s.catch_up_sheet_emphasis();
    check(&mut s, "ERC from the board, then the sheet");
    s.set_view(View::Board);
    s.run(Action::RunDrc);
    finish(&mut s);
    s.set_view(View::Schematic);
    s.catch_up_sheet_emphasis();
    check(&mut s, "DRC from the board, then the sheet");
    eprintln!("KUX marker paths that differ from a new sheet: {differing:?}");
    assert!(differing.is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn kux_a_board_check_that_ends_under_a_sheet_tool_preview_leaves_the_preview_or_the_sheet() {
    use kelvin_render::Emphasis;
    let (mut s, dir) = opened("kux-preview");
    s.set_view(View::Schematic);
    let colors = crate::theme::schematic::sheet_colors(s.ui.layer_colors, &s.theme.c, s.ui.user_theme.as_deref());
    let mut built = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        s.sheets.as_ref().unwrap().scene_of(schematic, colors, &s.ui.eeschema)
    };
    let marked: Vec<_> = built.items.iter().flat_map(|item| item.handles.iter().copied()).filter(|h| !built.backgrounds.contains(h)).collect();
    marked.iter().for_each(|&h| built.scene.set_emphasis(h, Emphasis::Highlight));
    s.canvases[crate::shell::SHEET].scene = built.scene;
    let lit = |s: &State| marked.iter().filter(|&&h| s.canvases[crate::shell::SHEET].scene.emphasis(h) == Emphasis::Highlight).count();
    let (preview, before) = (kux_drawn(&s), lit(&s));
    s.delete_board_markers();
    let (after, still, serial) = (kux_drawn(&s), lit(&s), s.canvases[crate::shell::SHEET].scene.serial());
    let sheet = kux_built_new(&mut s);
    eprintln!("KUX preview scene: {before} lit handles before, {still} after show_markers; kept the preview={}, drew the sheet={}, serial {serial}", after == preview, after == sheet);
    assert!(after == preview || after == sheet, "the sheet's highlight was written over the tool preview by the handles of another scene");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn checks_opened_from_an_editor_show_that_editors_checker() {
    let mut s = State::blank();
    for (view, checker) in [(View::Board, Checker::Design), (View::Schematic, Checker::Electrical), (View::Board, Checker::Design)] {
        s.set_view(view);
        s.ui.checks_open = false;
        s.run(Action::ToggleChecks);
        assert!(s.ui.checks_open);
        assert_eq!(s.checks.shown.short(), checker.short());
    }
}
