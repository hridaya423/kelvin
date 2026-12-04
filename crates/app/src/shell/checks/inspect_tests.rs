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
    s.run(Action::InspectClearance);
    assert!(s.checks.inspection.is_none());
    s.run(Action::InspectConstraints);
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

#[test]
fn the_clearance_action_reports_the_rule_between_two_tracks_and_the_constraints_action_the_rules_of_one() {
    use kelvin_engine::pcb::track::BoardTrack;
    let (mut s, dir) = opened("resolution", "pic_programmer");
    s.set_view(View::Board);
    let (a, b) = {
        let board = s.engine.as_ref().unwrap().design().pcb();
        let tracks: Vec<_> = board.tracks.iter().filter_map(|t| if let BoardTrack::Track(t) = t { Some((t.uuid, t.net, t.layer)) } else { None }).collect();
        let first = tracks[0];
        let other = tracks.iter().find(|t| t.1 != first.1 && t.2 == first.2).expect("two nets on one layer");
        (first.0, other.0)
    };
    s.set_selection([a, b].into_iter().collect());
    s.run(Action::InspectClearance);
    let report = s.checks.inspection.as_ref().expect("two selected items open the clearance report");
    assert_eq!(report.title, "Clearance Resolution");
    assert!(!report.answer().is_empty(), "the report ends in a resolved clearance");
    s.set_selection([a].into_iter().collect());
    s.run(Action::InspectConstraints);
    let report = s.checks.inspection.as_ref().expect("one selected item opens the constraints report");
    assert_eq!(report.title, "Constraints Resolution");
    assert!(!report.pages.is_empty());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn eeschema_inspectiontool_showbussyntaxhelp_opens_the_syntax_help_window_from_the_inspect_menu() {
    let (mut s, dir) = opened("bus-help", "pic_programmer");
    s.set_view(View::Schematic);
    let hits: Vec<_> = super::super::super::palette::menubar::groups(&s, "Bus Syntax").into_iter().flat_map(|group| group.hits).collect();
    let entry = hits.iter().find(|hit| hit.label.contains("Bus Syntax Help")).expect("the Inspect menu lists Show Bus Syntax Help");
    let super::super::super::palette::Target::Command(action) = entry.target else { panic!("the entry resolves to no command") };
    assert_eq!(action, Action::ShowBusSyntaxHelp);
    assert_eq!(s.keymap.binding(action).id, "eeschema.InspectionTool.showBusSyntaxHelp");
    assert!(s.syntax_help.is_none());
    s.run(action);
    let window = s.syntax_help.as_ref().expect("the window opens");
    assert_eq!(window.document.title(), "Syntax Help");
    assert!(window.document.lines().iter().any(|line| matches!(line, crate::syntax_help::Line::Row("D[0..7]", _))), "the table lists the bus definitions");
    s.close_syntax_help();
    assert!(s.syntax_help.is_none());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_bus_to_net_conflict_marker_offers_the_bus_syntax_help_and_the_entry_opens_the_window() {
    assert_eq!(kind_of(Checker::Electrical, "bus_to_net_conflict"), Some("Show Bus Syntax Help"));
    let dir = std::env::temp_dir().join(format!("kelvin-checks-bus-conflict-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("erc_test_dynamic_power_symbol_subsheet.kicad_sch");
    fs::copy("D:/kelvin/ref/kicad/qa/data/eeschema/erc_test_dynamic_power_symbol_subsheet.kicad_sch", &file).unwrap();
    let mut s = State::blank();
    s.install(open::open(&file, s.look(), None).unwrap());
    s.run(Action::RunErc);
    s.wait_for_check();
    let marker = s.doc.violations.iter().map(|v| v.id).find(|&id| s.checks.subject(id).is_some_and(|subject| subject.code == "bus_to_net_conflict")).expect("the schematic has a bus to net conflict");
    super::super::edit::pick_now(&mut s, super::super::edit::CheckPick::Inspect(marker));
    assert!(s.syntax_help.is_some(), "the entry of the marker menu opens the Syntax Help window");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn compare_symbol_with_library_adds_a_visual_page_that_draws_the_schematic_the_library_or_both() {
    use super::Shown;
    let (mut s, dir) = opened("visual-diff", "pic_programmer");
    s.set_view(View::Schematic);
    let symbol = s.doc.components.iter().flat_map(|c| c.symbols.iter()).next().expect("the schematic has a symbol").id;
    s.selected = [symbol].into_iter().collect();
    s.diff_selected_symbol();
    let report = s.checks.inspection.as_ref().expect("the report opens");
    assert!(report.pages.iter().any(|page| page.title == "Visual"), "a symbol found in its library gets the Visual page");
    let visual = report.visual.as_ref().expect("the visual is kept");
    assert!(visual.drawn);
    assert_eq!(visual.shown, Shown::Both);
    for shown in [Shown::Schematic, Shown::Library, Shown::Both] {
        s.set_visual_shown(shown);
        let visual = s.checks.inspection.as_ref().and_then(|report| report.visual.as_ref()).unwrap();
        assert_eq!(visual.shown, shown);
        assert!(visual.drawn);
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn compare_footprint_with_library_adds_a_visual_page_that_draws_the_board_the_library_or_both() {
    use super::Shown;
    let (mut s, dir) = opened("visual-diff-fp", "pic_programmer");
    s.set_view(View::Board);
    let engine = s.engine.as_ref().unwrap();
    let footprint = engine.design().pcb().footprints.iter().map(|footprint| footprint.uuid).find(|&id| engine.footprint_diff_pair(id).is_some());
    let Some(footprint) = footprint else {
        let _ = fs::remove_dir_all(dir);
        return crate::test_skip::skipped();
    };
    s.selected = [footprint].into_iter().collect();
    s.diff_selected_footprint();
    let report = s.checks.inspection.as_ref().expect("the report opens");
    assert!(report.pages.iter().any(|page| page.title == "Visual"), "a footprint found in its library gets the Visual page");
    let visual = report.visual.as_ref().expect("the visual is kept");
    assert!(visual.drawn);
    assert_eq!(visual.first_label(), "Board");
    for shown in [Shown::Schematic, Shown::Library, Shown::Both] {
        s.set_visual_shown(shown);
        let visual = s.checks.inspection.as_ref().and_then(|report| report.visual.as_ref()).unwrap();
        assert!(visual.is_shown(shown));
        assert!(visual.drawn, "{shown:?} is drawn");
    }
    s.set_visual_blend(30);
    let visual = s.checks.inspection.as_ref().and_then(|report| report.visual.as_ref()).unwrap();
    assert_eq!(visual.blend, 30);
    assert!(visual.drawn, "a blend between the end states is drawn");
    assert!([Shown::Schematic, Shown::Both, Shown::Library].iter().all(|&shown| !visual.is_shown(shown)), "no chip claims a blend of 30");
    s.toggle_visual_ab();
    assert_eq!(s.checks.inspection.as_ref().and_then(|report| report.visual.as_ref()).unwrap().blend, 0, "A and B toggle: a blend that is not 0 goes to the board");
    s.toggle_visual_ab();
    assert_eq!(s.checks.inspection.as_ref().and_then(|report| report.visual.as_ref()).unwrap().blend, 100, "and from the board to the library");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn the_slider_fades_the_board_footprint_above_the_middle_and_the_library_footprint_below_it_as_kicad_does() {
    use super::forced_transparency;
    assert_eq!(forced_transparency(0), [0, 100]);
    assert_eq!(forced_transparency(25), [0, 50]);
    assert_eq!(forced_transparency(50), [0, 0]);
    assert_eq!(forced_transparency(75), [50, 0]);
    assert_eq!(forced_transparency(100), [100, 0]);
}

#[test]
fn a_forced_transparency_takes_its_share_off_the_alpha_of_the_color() {
    use kelvin_engine::settings::layer_ids::F_SILKS;
    use kelvin_render::pcb::{ItemClass, Paint, Palette, RenderSettings};
    let settings = RenderSettings::new(Palette::Kelvin);
    let paint = |transparency| Paint { layer: F_SILKS, class: ItemClass::Other, inactive: false, opaque: false, net_color: 0, transparency };
    let full = settings.get_color(paint(0)).a;
    assert!(full > 0.0);
    assert!((settings.get_color(paint(50)).a - full * 0.5).abs() < 1e-9);
    assert_eq!(settings.get_color(paint(100)).a, 0.0);
}
