use std::path::PathBuf;

use super::*;

fn copied(project: &str, stem: &str) -> PathBuf {
    let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad/demos").join(project);
    let dir = std::env::temp_dir().join(format!("kelvin-ax-{project}"));
    std::fs::create_dir_all(&dir).unwrap();
    for entry in std::fs::read_dir(&source).unwrap().flatten() {
        let path = entry.path();
        let wanted = path.file_stem().is_some_and(|name| name == stem) && path.extension().is_some_and(|ext| ext == "kicad_pcb" || ext == "kicad_pro" || ext == "kicad_dru");
        if wanted && !dir.join(entry.file_name()).exists() {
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

#[test]
fn a_box_reports_no_dangling_end_that_its_cut_makes() {
    let engine = Engine::open(&copied("jetson-agx-thor-baseboard", "jetson-agx-thor-baseboard")).unwrap();
    let [x1, y1, x2, y2] = [152.711, 65.518, 157.081, 84.734];
    let report = checked(&engine, CheckArgs { area: Some([x1, y1, x2, y2]), ..CheckArgs::default() });
    let outside: Vec<(&str, f64, f64)> = report
        .rules
        .iter()
        .filter(|group| matches!(group.rule, "track_dangling" | "via_dangling"))
        .flat_map(|group| group.violations.iter().map(move |spot| (group.rule, spot.x, spot.y)))
        .filter(|&(_, x, y)| !(x1..=x2).contains(&x) || !(y1..=y2).contains(&y))
        .collect();
    assert!(outside.is_empty(), "{outside:?}");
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
    let sub = super::region::Region::around(board, ax.names(), area).sub_board(board, ax.names(), super::region::START_MARGIN);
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
