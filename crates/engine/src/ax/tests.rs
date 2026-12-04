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
fn a_reference_away_from_its_part_is_checked_with_its_box_and_its_part() {
    let engine = Engine::open(&copied("openair-max", "One-Air-Max")).unwrap();
    let area = checked(&engine, CheckArgs { area: Some([124.0, 82.0, 127.0, 85.0]), ..CheckArgs::default() });
    assert!(items_of(&area, "silk_overlap").iter().any(|items| items.contains("C67 reference")), "{:#?}", area.rules);
    let part = checked(&engine, CheckArgs { parts: vec!["C67".to_owned()], ..CheckArgs::default() });
    assert!(items_of(&part, "silk_overlap").iter().any(|items| items.contains("C67 reference") && items.contains("R7")), "{:#?}", part.rules);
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
