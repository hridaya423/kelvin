use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::*;
use crate::core::checks::DrcInput;
use crate::libeval::units::EdaUnits;
use crate::pcb::track::BoardTrack;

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

fn open(name: &str) -> (Engine, PathBuf) {
    let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad/demos/pic_programmer");
    let dir = std::env::temp_dir().join(format!("kelvin-inspect-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    copy_dir(&source, &dir);
    (Engine::open(&dir.join("pic_programmer.kicad_pro")).unwrap(), dir)
}

fn lines(pages: &Value, title: &str) -> Vec<String> {
    let page = pages["pages"].as_array().unwrap().iter().find(|page| page["title"] == title).unwrap_or_else(|| panic!("no page {title} in {pages}"));
    page["lines"].as_array().unwrap().iter().map(|line| line.as_str().unwrap().to_owned()).collect()
}

fn tracks_of(engine: &Engine) -> Vec<(String, i32, i32)> {
    engine
        .design()
        .pcb()
        .tracks
        .iter()
        .filter_map(|track| if let BoardTrack::Track(track) = track { Some((track.uuid.to_string(), track.net, track.layer.0 as i32)) } else { None })
        .collect()
}

#[test]
fn the_constraints_of_a_track_resolve_through_the_rules_that_apply() {
    let (engine, dir) = open("constraints");
    let (track, _, _) = tracks_of(&engine)[0].clone();
    let reply = engine.query("board.inspect_constraints", &json!({ "item": track })).unwrap();
    let titles: Vec<&str> = reply["pages"].as_array().unwrap().iter().map(|page| page["title"].as_str().unwrap()).collect();
    assert_eq!(titles, ["Track Width", "Solder Mask", "Keepouts", "Assertions"]);
    let width = lines(&reply, "Track Width");
    assert_eq!(width[0], "<h7>Track width resolution for:</h7>");
    assert!(width[1].contains("[netclass POWER]"), "{width:?}");
    assert!(width.contains(&"Checking board setup constraints track width: min 0.2500 mm.".to_owned()), "{width:?}");
    assert!(width.contains(&"Unconditional constraint applied.".to_owned()), "{width:?}");
    assert_eq!(width.last().unwrap(), "Resolved width constraints: min 0.25 mm; opt 0.8 mm; max <i>undefined</i>.");
    assert_eq!(lines(&reply, "Keepouts").last().unwrap(), "Item allowed at current location.");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn the_clearance_between_tracks_of_two_nets_names_the_rule_that_wins() {
    let (engine, dir) = open("clearance");
    let (a, b) = rivals(&engine);
    let reply = engine.query("board.inspect_clearance", &json!({ "a": a, "b": b, "layer": "top_layer" })).unwrap();
    let pages = reply["pages"].as_array().unwrap();
    assert_eq!(pages.last().unwrap()["title"], "Physical Clearances");
    let first = pages[0]["lines"].as_array().unwrap();
    assert_eq!(first[0], "<h7>Clearance resolution for:</h7>");
    let text: Vec<&str> = first.iter().map(|line| line.as_str().unwrap()).collect();
    assert!(text.iter().any(|line| line.starts_with("Checking netclass ") && line.contains(" clearance: ")), "{text:?}");
    assert!(text.iter().any(|line| line.starts_with("Board minimum clearance: ")), "{text:?}");
    assert!(text.last().unwrap().starts_with("Resolved min clearance: "), "{text:?}");
    let same = engine.query("board.inspect_clearance", &json!({ "a": a, "b": a })).unwrap_err();
    assert!(format!("{same:?}").contains("two different items"), "{same:?}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_clearance_violation_has_a_resolution_report_and_other_codes_have_none() {
    let (engine, dir) = open("violation");
    let (a, b) = rivals(&engine);
    let items = json!([a, b]);
    let reply = engine.query("board.inspect_violation", &json!({ "code": "clearance", "items": items })).unwrap();
    let page = &reply["pages"][0]["lines"];
    assert_eq!(page[0], "<h7>Clearance resolution for:</h7>");
    assert_eq!(reply["pages"][0]["title"], "Clearance");
    let text: Vec<&str> = page.as_array().unwrap().iter().map(|line| line.as_str().unwrap()).collect();
    assert!(text.contains(&"<h7>Physical clearance resolution for:</h7>"), "{text:?}");
    let none = engine.query("board.inspect_violation", &json!({ "code": "lib_footprint_mismatch", "items": items }));
    assert!(none.is_err(), "{none:?}");
    let unknown = engine.query("board.inspect_violation", &json!({ "code": "nonsense", "items": items }));
    assert!(unknown.is_err());
    let _ = fs::remove_dir_all(dir);
}

fn rivals(engine: &Engine) -> (String, String) {
    let tracks = tracks_of(engine);
    tracks
        .iter()
        .find_map(|(a, net, layer)| tracks.iter().find(|(_, other, same)| other != net && same == layer).map(|(b, _, _)| (a.clone(), b.clone())))
        .expect("two tracks of different nets on one layer")
}

#[test]
fn the_report_of_a_footprint_compare_agrees_with_the_drc_verdict() {
    use crate::library::footprint::read_footprint;
    use crate::pcb::drc::footprint_diff::{footprint_diff, COMPARE_DRC};
    use crate::pcb::drc::library_parity::Lookup;

    let (engine, dir) = open("diff");
    let (compared, differing) = DrcInput::new(&engine).unwrap().inspect(EdaUnits::Mm, "F.Cu", |inspector| {
        let board = inspector.board.board;
        let (mut compared, mut differing) = (0, 0);
        for footprint in &board.footprints {
            let Lookup::Loaded(folder) = inspector.libraries.lookup(&footprint.fpid.library) else { continue };
            let Ok(library) = read_footprint(&footprint.fpid.library, &footprint.fpid.item, &folder.join(format!("{}.kicad_mod", footprint.fpid.item))) else { continue };
            let max_error = inspector.board.design.max_error;
            let quiet = footprint_diff(board, footprint, &library, max_error, COMPARE_DRC, None);
            let mut lines = Vec::new();
            let loud = footprint_diff(board, footprint, &library, max_error, COMPARE_DRC, Some(&mut lines));
            assert_eq!(quiet, loud, "{}", footprint.reference());
            let informative = |line: &String| !line.starts_with("Footprint has ") && !line.starts_with("Board has ");
            assert_eq!(quiet == Some(true), lines.iter().any(informative), "{}: {lines:?}", footprint.reference());
            compared += 1;
            differing += usize::from(quiet == Some(true));
        }
        (compared, differing)
    });
    assert!(compared > 0, "no footprint of the project has its library on this machine");
    eprintln!("compared {compared} footprints, {differing} differ");
    let reply = engine.query("board.diff_footprint", &json!({ "item": engine.design().pcb().footprints[0].uuid.to_string() })).unwrap();
    let page = lines(&reply, "Summary");
    assert_eq!(page[0], "<h7>Board vs library diff for:</h7>");
    assert!(page[1].starts_with("<ul><li>Footprint "), "{page:?}");
    assert!(page[1].contains("<li>Library: "), "{page:?}");
    let refused = engine.query("board.diff_footprint", &json!({ "item": tracks_of(&engine)[0].0 })).unwrap_err();
    assert!(format!("{refused:?}").contains("Select a footprint"), "{refused:?}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_symbol_compare_names_the_symbol_and_its_library() {
    use crate::sch::screen::SchItem;

    let (engine, dir) = open("diff-symbol");
    let id = engine
        .design()
        .schematic
        .as_ref()
        .unwrap()
        .screens
        .iter()
        .find_map(|screen| screen.screen.items.iter().find_map(|item| if let SchItem::Symbol(symbol) = item { Some(symbol.uuid.to_string()) } else { None }))
        .expect("a symbol");
    let reply = engine.query("sch.diff_symbol", &json!({ "item": id })).unwrap();
    let page = lines(&reply, "Summary");
    assert_eq!(page[0], "<h7>Schematic vs library diff for:</h7>");
    assert!(page[1].starts_with("<ul><li>Symbol "), "{page:?}");
    assert!(page.len() > 3, "{page:?}");
    let refused = engine.query("sch.diff_symbol", &json!({ "item": tracks_of(&engine)[0].0 })).unwrap_err();
    assert!(format!("{refused:?}").contains("Select a symbol"), "{refused:?}");
    let _ = fs::remove_dir_all(dir);
}
