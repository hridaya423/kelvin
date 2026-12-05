use std::path::PathBuf;

use super::*;

fn copied(project: &str, stem: &str) -> PathBuf {
    copied_from(&format!("demos/{project}"), stem, project)
}

fn qa(stem: &str) -> PathBuf {
    copied_from("qa/data/pcbnew", stem, &format!("qa-{stem}"))
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

thread_local! {
    static SCRATCH: std::cell::RefCell<Vec<Scratch>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn scratch(name: &str) -> PathBuf {
    let thread = std::thread::current();
    let test = thread.name().unwrap_or("main").rsplit("::").next().unwrap_or("main");
    let dir = std::env::temp_dir().join(format!("kelvin-ax-{test}-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    SCRATCH.with(|held| held.borrow_mut().push(Scratch(dir.clone())));
    dir
}

fn changed(board: &std::path::Path, name: &str, added: &str, rules: &str) -> PathBuf {
    let dir = scratch(name);
    let stem = board.file_stem().unwrap().to_str().unwrap();
    let text = std::fs::read_to_string(board).unwrap();
    let end = text.trim_end().rfind(')').unwrap();
    std::fs::write(dir.join(format!("{stem}.kicad_pcb")), format!("{}{added}\n)\n", &text[..end])).unwrap();
    std::fs::copy(board.with_extension("kicad_pro"), dir.join(format!("{stem}.kicad_pro"))).unwrap();
    std::fs::write(dir.join(format!("{stem}.kicad_dru")), rules).unwrap();
    dir.join(format!("{stem}.kicad_pcb"))
}

fn copied_from(folder: &str, stem: &str, name: &str) -> PathBuf {
    let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad").join(folder);
    let dir = scratch(name);
    for entry in std::fs::read_dir(&source).unwrap().flatten() {
        let path = entry.path();
        let wanted = path.file_stem().is_some_and(|name| name == stem) && path.extension().is_some_and(|ext| ext == "kicad_pcb" || ext == "kicad_pro" || ext == "kicad_dru");
        if wanted {
            std::fs::copy(&path, dir.join(entry.file_name())).unwrap();
        }
    }
    dir.join(format!("{stem}.kicad_pcb"))
}

fn checked(engine: &Engine, args: CheckArgs) -> Report {
    engine.ax().check(&CheckArgs { per_rule: Some(usize::MAX), ..args }).unwrap().run()
}

fn items_of(report: &Report, rule: &str) -> Vec<String> {
    report.rules.iter().filter(|group| group.rule == rule).flat_map(|group| group.violations.iter().map(|spot| spot.items.clone())).collect()
}

#[test]
fn a_track_that_crosses_the_box_keeps_its_violation() {
    let engine = Engine::open(&copied("jetson-agx-thor-baseboard", "jetson-agx-thor-baseboard")).unwrap();
    let report = checked(&engine, CheckArgs { area: Some([62.0, 92.0, 68.0, 96.0]), ..CheckArgs::default() });
    let clearance = items_of(&report, "clearance");
    for net in ["/CSI/CAM1.CSI0_D0-", "/CSI/CAM1.CSI0_D1-", "/CSI/CAM1.CSI0_D0+"] {
        assert!(clearance.iter().any(|items| items.contains(&format!("track {net} In2.Cu")) && items.contains("zone +3V3")), "{net}: {clearance:#?}");
    }
}

#[test]
fn a_track_beside_the_box_keeps_the_violation_its_marker_puts_inside() {
    let engine = Engine::open(&copied("jetson-agx-thor-baseboard", "jetson-agx-thor-baseboard")).unwrap();
    let report = checked(&engine, CheckArgs { area: Some([60.0, 100.0, 70.0, 110.0]), ..CheckArgs::default() });
    let pair = "track /CSI/CAM0.CSI2_D1+ In2.Cu, zone +3V3 In2.Cu";
    let clearance = items_of(&report, "clearance");
    assert!(clearance.iter().filter(|items| *items == pair).count() >= 2, "{clearance:#?}");
}

fn spots(report: &Report, rules: &[&str]) -> Vec<(String, String, i64, i64)> {
    let mut spots: Vec<_> = report
        .rules
        .iter()
        .filter(|group| rules.contains(&group.rule))
        .flat_map(|group| group.violations.iter().map(move |spot| (group.rule.to_owned(), spot.items.clone(), (spot.x * 1e4).round() as i64, (spot.y * 1e4).round() as i64)))
        .collect();
    spots.sort();
    spots
}

fn inside(spots: &[(String, String, i64, i64)], [x1, y1, x2, y2]: [f64; 4]) -> Vec<(String, String, i64, i64)> {
    let within = |value: i64, low: f64, high: f64| (low * 1e4).round() as i64 <= value && value <= (high * 1e4).round() as i64;
    spots.iter().filter(|(_, _, x, y)| within(*x, x1, x2) && within(*y, y1, y2)).cloned().collect()
}

#[test]
fn a_box_reports_no_dangling_end_that_its_cut_makes() {
    let engine = Engine::open(&copied("jetson-agx-thor-baseboard", "jetson-agx-thor-baseboard")).unwrap();
    let dangling = ["track_dangling", "via_dangling", "track_not_centered_on_via"];
    let whole = spots(&checked(&engine, CheckArgs::default()), &dangling);
    let region = spots(&checked(&engine, CheckArgs { area: Some([152.711, 65.518, 157.081, 84.734]), ..CheckArgs::default() }), &dangling);
    let invented: Vec<_> = region.iter().filter(|spot| !whole.contains(spot)).collect();
    assert!(invented.is_empty(), "{invented:?}");
}

#[test]
fn a_box_keeps_a_dangling_end_whose_other_end_lies_outside() {
    let engine = Engine::open(&qa("issue16182")).unwrap();
    for area in [[175.9, 113.25, 176.5, 113.85], [174.0, 111.0, 178.0, 116.0]] {
        let report = checked(&engine, CheckArgs { area: Some(area), ..CheckArgs::default() });
        assert!(spots(&report, &["track_dangling"]).iter().any(|(_, _, x, y)| (*x, *y) == (1_762_000, 1_135_500)), "{area:?}: {:#?}", report.rules);
    }
}

#[test]
fn a_box_keeps_the_rules_that_name_a_group() {
    let board = qa("severities");
    let engine = Engine::open(&board).unwrap();
    let area = [111.975, 133.025, 162.025, 141.025];
    let whole = inside(&spots(&checked(&engine, CheckArgs::default()), &["copper_edge_clearance", "clearance"]), area);
    let region = spots(&checked(&engine, CheckArgs { area: Some(area), ..CheckArgs::default() }), &["copper_edge_clearance", "clearance"]);
    assert_eq!(inside(&region, area), whole);
    let tight = changed(&board, "groups-tight", "", "(version 1)\n(rule board_edge\n\t(constraint clearance (min 3mm))\n\t(condition \"A.memberOf('board_edge')\"))\n");
    let engine = Engine::open(&tight).unwrap();
    let area = [115.975, 96.975, 158.025, 137.025];
    let whole = inside(&spots(&checked(&engine, CheckArgs::default()), &["clearance"]), area);
    let region = spots(&checked(&engine, CheckArgs { area: Some(area), ..CheckArgs::default() }), &["clearance"]);
    assert!(whole.len() > 100, "{}", whole.len());
    assert_eq!(inside(&region, area), whole);
}

#[test]
fn a_box_keeps_a_disallow_whose_rule_area_lies_far_away() {
    let area = "\t(zone (net 0) (net_name \"\") (layers \"F.Cu\" \"B.Cu\") (uuid \"7ecf5a8d-7053-4645-8dde-8ebe3d86d300\") (name \"KEEP\") (hatch full 0.508)\n\t\t(connect_pads (clearance 0))\n\t\t(min_thickness 0.254) (filled_areas_thickness no)\n\t\t(keepout (tracks allowed) (vias allowed) (pads allowed) (copperpour allowed) (footprints allowed))\n\t\t(fill (thermal_gap 0.508) (thermal_bridge_width 0.508))\n\t\t(polygon (pts (xy 168 125) (xy 171 125) (xy 171 129) (xy 168 129)))\n\t)";
    let board = changed(&copied("pic_programmer", "pic_programmer"), "keep-pic", area, "(version 1)\n(rule notrack\n\t(constraint disallow track)\n\t(condition \"A.intersectsArea('KEEP')\"))\n");
    let engine = Engine::open(&board).unwrap();
    let report = checked(&engine, CheckArgs { area: Some([144.5, 126.7, 145.1, 127.3]), ..CheckArgs::default() });
    assert_eq!(spots(&report, &["items_not_allowed"]).len(), 1, "{:#?}", report.rules);
}

#[test]
fn a_box_counts_past_the_limit_of_its_neighbourhood() {
    let engine = Engine::open(&copied("vme-wren", "vme-wren")).unwrap();
    let report = checked(&engine, CheckArgs { area: Some([113.1611, 132.1222, 113.7611, 132.7222]), ..CheckArgs::default() });
    assert!(spots(&report, &["silk_overlap"]).len() >= 4, "{:#?}", report.rules);
    assert!(report.rules.iter().all(|group| !group.capped), "{:#?}", report.rules);
}

#[test]
fn a_box_reports_only_items_that_cross_it() {
    let engine = Engine::open(&copied("cm5_minima", "CM5_MINIMA_3")).unwrap();
    let area = [79.909, 29.692, 89.551, 46.575];
    let report = checked(&engine, CheckArgs { area: Some(area), ..CheckArgs::default() });
    assert!(!items_of(&report, "copper_edge_clearance").iter().any(|items| items.contains("J1.16")), "{:#?}", report.rules);
}

#[test]
fn a_clipped_zone_fill_adds_no_clearance_error() {
    let engine = Engine::open(&qa("issue11814")).unwrap();
    let whole = spots(&checked(&engine, CheckArgs::default()), &["clearance", "shorting_items"]);
    for area in [[121.5, 134.0, 122.2, 134.7], [122.05, 113.95, 130.05, 148.05]] {
        let region = spots(&checked(&engine, CheckArgs { area: Some(area), ..CheckArgs::default() }), &["clearance", "shorting_items"]);
        let invented: Vec<_> = region.iter().filter(|spot| !whole.contains(spot)).collect();
        assert!(invented.is_empty(), "{area:?}: {invented:?}");
    }
}

#[test]
fn a_box_reports_no_via_centring_its_cut_makes() {
    let engine = Engine::open(&copied("video", "video")).unwrap();
    let report = checked(&engine, CheckArgs { area: Some([105.465, 94.167, 115.487, 97.255]), ..CheckArgs::default() });
    assert!(spots(&report, &["track_not_centered_on_via"]).is_empty(), "{:#?}", report.rules);
}

#[test]
fn a_box_by_a_part_with_a_dimension_keeps_its_violations() {
    let engine = Engine::open(&copied("cm5_minima", "CM5_MINIMA_3")).unwrap();
    let connector = checked(&engine, CheckArgs { area: Some([119.7, 26.795, 135.371, 35.402]), ..CheckArgs::default() });
    assert!(items_of(&connector, "solder_mask_bridge").contains(&"J701.68, J701.70".to_owned()), "{:#?}", connector.rules);
    assert!(items_of(&connector, "track_dangling").is_empty(), "{:#?}", connector.rules);
    let logo = checked(&engine, CheckArgs { area: Some([89.59, 51.499, 104.476, 62.34]), ..CheckArgs::default() });
    assert!(items_of(&logo, "silk_overlap").contains(&"J701 F.Silkscreen line, kibuzzard-6773B9CA F.Silkscreen polygon".to_owned()), "{:#?}", logo.rules);
}

#[test]
fn a_part_with_a_dimension_has_its_whole_box() {
    let engine = Engine::open(&copied("cm5_minima", "CM5_MINIMA_3")).unwrap();
    let ax = engine.ax();
    let board = ax.board().unwrap();
    let whole = ax.names().whole_boxes(board)[ax.names().part("J701").unwrap() as usize];
    assert!(whole.contains(crate::geom::V2::new(121_100_000, 33_000_000)), "{whole:?}");
}

#[test]
fn a_sub_board_keeps_the_whole_board_outline() {
    use crate::pcb::board_outline::update_board_outline;
    let engine = Engine::open(&copied("tiny_tapeout", "tinytapeout-demo")).unwrap();
    let ax = engine.ax();
    let board = ax.board().unwrap();
    let area = crate::geom::box2::Box2I::by_corners(crate::geom::V2::new(140_000_000, 110_000_000), crate::geom::V2::new(150_000_000, 120_000_000));
    let frame = super::region::frame(board);
    let named = super::region::RuleReach::of(None).named(board);
    let sub = super::region::Region::around(board, ax.names(), area).sub_board(board, &frame, &named, ax.names(), super::region::EXACT_REACH);
    let rings = |board| {
        let outline = update_board_outline(board);
        outline.cpolygons().iter().map(|polygon| polygon.iter().map(|ring| ring.cpoints().to_vec()).collect::<Vec<_>>()).collect::<Vec<_>>()
    };
    assert_eq!(rings(&sub), rings(board));
}

#[test]
fn a_reference_away_from_its_part_is_checked_with_its_box_and_its_part() {
    let engine = Engine::open(&copied("openair-max", "One-Air-Max")).unwrap();
    let area = checked(&engine, CheckArgs { area: Some([124.0, 82.0, 127.0, 85.0]), ..CheckArgs::default() });
    assert!(items_of(&area, "silk_overlap").iter().any(|items| items.contains("C67 reference")), "{:#?}", area.rules);
    let part = checked(&engine, CheckArgs { parts: vec!["C67".to_owned()], ..CheckArgs::default() });
    assert!(items_of(&part, "silk_overlap").iter().any(|items| items.contains("C67 reference") && items.contains("R7")), "{:#?}", part.rules);
}

#[test]
fn a_scoped_check_points_to_the_whole_board_for_the_rules_it_leaves_out() {
    let engine = Engine::open(&copied("pic_programmer", "pic_programmer")).unwrap();
    let region = checked(&engine, CheckArgs { area: Some([175.0, 105.0, 191.0, 121.0]), ..CheckArgs::default() });
    assert!(region.next.iter().any(|hint| hint.tool == "check" && hint.args.is_empty() && hint.why.contains("unconnected items")), "{:?}", region.next);
    let whole = checked(&engine, CheckArgs::default());
    assert!(!whole.next.iter().any(|hint| hint.tool == "check" && hint.args.is_empty()), "{:?}", whole.next);
}

#[test]
fn a_window_through_a_zone_fill_adds_no_violation() {
    let engine = Engine::open(&copied("pic_programmer", "pic_programmer")).unwrap();
    let whole = checked(&engine, CheckArgs::default());
    for area in [[175.0, 105.0, 191.0, 121.0], [176.0, 106.0, 190.0, 120.0], [177.0, 107.0, 189.0, 119.0]] {
        let region = checked(&engine, CheckArgs { area: Some(area), ..CheckArgs::default() });
        assert_eq!((region.errors, whole.errors), (0, 0), "{}", region.scope);
    }
}

#[test]
fn the_rules_decide_where_a_scoped_check_runs() {
    use super::region::RuleReach;
    assert!(RuleReach::of(Some("# a rule area(s) comment\n(rule a (condition \"A.memberOf('g') && A.insideArea('KEEP')\"))")).local);
    assert!(!RuleReach::of(Some("(rule a (condition \"A.fromTo('U1-1', 'U2-1')\"))")).local);
    assert!(!RuleReach::of(Some("(rule a (constraint solder_mask_expansion (opt 0.1mm)))")).local);
    assert!(!RuleReach::of(Some("(rule a (condition \"A.noSuchFunction()\"))")).local);
}

fn whole_project(project: &str) -> PathBuf {
    let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad/demos").join(project);
    let dir = scratch(project);
    for entry in std::fs::read_dir(&source).unwrap().flatten().filter(|entry| entry.path().is_file()) {
        std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
    }
    dir.join(format!("{project}.kicad_pro"))
}

fn renamed(engine: &mut Engine, args: serde_json::Value) -> Result<Edited, AxError> {
    edit(engine, &[Call { command: "field.set".into(), args }], false, Author::Agent { name: "test".into() })
}

#[test]
fn a_reference_edit_on_a_shared_sheet_acts_on_the_named_instance() {
    let mut engine = Engine::open(&whole_project("complex_hierarchy")).unwrap();
    let sheet_of = |engine: &Engine, reference: &str| engine.ax().names().symbols(reference).unwrap()[0].sheet;
    let (first, second) = (sheet_of(&engine, "R201"), sheet_of(&engine, "R301"));
    assert_ne!(first, second, "R201 and R301 are one symbol on two sheets");
    renamed(&mut engine, serde_json::json!({ "id": "R301", "field": "Reference", "text": "R399" })).unwrap();
    let is_symbol = |engine: &Engine, reference: &str| engine.ax().names().is_symbol(reference);
    assert!(is_symbol(&engine, "R399") && is_symbol(&engine, "R201") && !is_symbol(&engine, "R301"));
    let uuid = engine.ax().names().symbols("R201").unwrap()[0].uuid;
    let page = engine.design().schematic.as_ref().unwrap().hierarchy[second].page_number.clone();
    renamed(&mut engine, serde_json::json!({ "id": format!("id:{uuid}"), "field": "Reference", "text": "R398", "page": page })).unwrap();
    assert!(is_symbol(&engine, "R398") && is_symbol(&engine, "R201") && !is_symbol(&engine, "R399"));
    let refused = renamed(&mut engine, serde_json::json!({ "id": format!("id:{uuid}"), "field": "Reference", "text": "R397", "page": "99" })).unwrap_err();
    assert!(refused.cause.contains("page number"), "{refused:?}");
}
