use std::path::PathBuf;

use kelvin_engine::core::Call;
use serde_json::json;

use super::*;
use crate::shell::open;

fn demo_copy(name: &str, tag: &str) -> PathBuf {
    let source = crate::test_ref::reference("kicad/demos").join(name);
    assert!(source.is_dir(), "{} is missing: KELVIN_REF must hold the KiCad demos", source.display());
    let copy = std::env::temp_dir().join(format!("kelvin-workspace-{tag}-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&copy);
    std::fs::create_dir_all(&copy).unwrap();
    for entry in std::fs::read_dir(&source).unwrap() {
        let entry = entry.unwrap();
        if entry.path().is_file() {
            std::fs::copy(entry.path(), copy.join(entry.file_name())).unwrap();
        }
    }
    open::project_file(&copy).unwrap()
}

fn open_here(s: &mut State, file: &std::path::Path) {
    s.install(open::open(file, s.look(), None).unwrap());
}

fn two_projects(tag: &str) -> (State, PathBuf, PathBuf) {
    let (first, second) = (demo_copy("pic_programmer", tag), demo_copy("ecc83", tag));
    let mut s = State::blank();
    open_here(&mut s, &first);
    park_and_add(&mut s);
    open_here(&mut s, &second);
    (s, first, second)
}

fn footprint_count(s: &State) -> usize {
    s.engine.as_ref().unwrap().design().pcb().footprints.len()
}

fn delete_first_footprint(s: &mut State) {
    let id = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
    s.engine_call(Call { command: "item.delete".into(), args: json!({ "ids": [id.to_string()] }) });
}

#[test]
fn each_tab_keeps_its_own_engine_undo_and_dirty_state() {
    let (mut s, first, second) = two_projects("own");
    assert_eq!(tabs(&s).len(), 2);
    assert_eq!(s.workspace.active(), 1);
    let ecc83 = footprint_count(&s);
    delete_first_footprint(&mut s);
    assert_eq!(footprint_count(&s), ecc83 - 1);
    assert!(s.unsaved_work());
    assert!(activate(&mut s, 0));
    assert_eq!(tab_of(&s, &first), Some(0));
    assert_eq!(tab_of(&s, &second), Some(1));
    let pic = footprint_count(&s);
    assert!(!s.unsaved_work(), "the edit in the other tab does not mark this project");
    assert!(!s.engine.as_ref().unwrap().can_undo(), "this tab has its own empty undo history");
    assert!(tabs(&s)[1].unsaved, "the parked tab still reports its unsaved edit");
    assert!(holds(&s), "a parked tab with an unsaved edit holds the quit");
    assert!(activate(&mut s, 1));
    assert_eq!(footprint_count(&s), ecc83 - 1, "switching back finds the edit in place, without a reload");
    s.run(super::super::keymap::Action::Undo);
    assert_eq!(footprint_count(&s), ecc83);
    assert!(activate(&mut s, 0));
    assert_eq!(footprint_count(&s), pic);
}

#[test]
fn opening_a_project_that_is_already_open_shows_its_tab() {
    let (mut s, first, _) = two_projects("again");
    assert!(open_project(&mut s, first, false));
    assert_eq!(s.workspace.active(), 0);
    assert_eq!(tabs(&s).len(), 2);
}

#[test]
fn closing_a_tab_with_unsaved_work_asks_and_a_clean_tab_closes_at_once() {
    let (mut s, _, second) = two_projects("close");
    delete_first_footprint(&mut s);
    close_tab(&mut s, 1);
    assert!(s.confirm.is_open(), "a dirty tab asks before it closes, as KiCad's close does");
    assert_eq!(tabs(&s).len(), 2);
    s.confirm = Default::default();
    close_tab(&mut s, 0);
    assert!(!s.confirm.is_open());
    assert_eq!(tabs(&s).len(), 1);
    assert_eq!(tab_of(&s, &second), Some(0));
    assert_eq!(s.workspace.active(), 0);
}

#[test]
fn app_wide_state_follows_the_window_and_project_state_stays_in_its_tab() {
    let (mut s, _, _) = two_projects("carry");
    s.ui.view = View::Schematic;
    s.ui.panels = false;
    delete_first_footprint(&mut s);
    assert!(s.ui.toasts.iter().any(|toast| toast.undo));
    s.toast("Circuit copied", "", false);
    assert!(activate(&mut s, 0));
    assert!(!s.ui.toasts.iter().any(|toast| toast.undo), "an undo toast stays with the project whose history it undoes");
    assert!(s.ui.toasts.iter().any(|toast| toast.title == "Circuit copied"), "other toasts follow the window");
    assert_eq!(s.ui.view, View::Board, "the view is the tab's own");
    assert!(!s.ui.panels, "hidden panels stay hidden in every tab");
    assert!(activate(&mut s, 1));
    assert_eq!(s.ui.view, View::Schematic);
}

#[test]
fn split_view_shows_both_editors_and_full_width_gives_one_the_window() {
    let (mut s, _, _) = two_projects("split");
    assert!(split::possible(&s));
    split::toggle(&mut s);
    assert!(split::showing_both(&s));
    assert!(split::shows(&s, View::Schematic) && split::shows(&s, View::Board));
    split::full_width(&mut s);
    assert!(!split::showing_both(&s));
    assert!(split::shows(&s, View::Board) && !split::shows(&s, View::Schematic));
    split::full_width(&mut s);
    assert!(split::showing_both(&s));
}

#[test]
fn a_schematic_change_offers_the_board_update_and_applies_it_as_one_undo_step() {
    let mut s = State::blank();
    open_here(&mut s, &demo_copy("pic_programmer", "sync"));
    s.ui.view = View::Board;
    assert!(sync::poll(&mut s, 0.0));
    assert_eq!(sync::pending(&s), 0, "the demo board matches its schematic: {:?}", s.sync.changes);
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": "R1", "field": "Value", "value": "4k7" }] }) });
    let depth = s.engine.as_ref().unwrap().undo_depth();
    assert!(sync::poll(&mut s, 1.0), "the first look after an edit waits for the edits to settle");
    assert_eq!(sync::pending(&s), 0);
    assert!(sync::poll(&mut s, 2.0));
    assert!(!sync::poll(&mut s, 3.0), "no second look without a new edit");
    assert!(sync::pending(&s) >= 1, "the value change reaches the board: {:?}", s.sync.changes);
    assert!(s.sync.changes.iter().any(|change| change.shown().contains("4k7")), "{:?}", s.sync.changes);
    assert_eq!(s.engine.as_ref().unwrap().undo_depth(), depth, "the preview changes nothing");
    sync::apply(&mut s);
    let value = |s: &State| s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|f| f.reference() == "R1").unwrap().value().to_owned();
    assert_eq!(value(&s), "4k7");
    assert_eq!(s.engine.as_ref().unwrap().undo_depth(), depth + 1, "the update is one undo step");
    sync::poll(&mut s, 4.0);
    sync::poll(&mut s, 5.0);
    assert_eq!(sync::pending(&s), 0);
    s.run(super::super::keymap::Action::Undo);
    assert_ne!(value(&s), "4k7");
}

#[test]
fn the_bom_groups_parts_and_reads_stock_and_price_only_from_the_cache() {
    let mut s = State::blank();
    open_here(&mut s, &demo_copy("pic_programmer", "bom"));
    let cache = std::env::temp_dir().join(format!("kelvin-workspace-parts-{}", std::process::id()));
    std::fs::create_dir_all(cache.join("data")).unwrap();
    let reply = json!({ "code": 200, "data": { "componentPageInfo": { "list": [{ "componentCode": "C25804", "stockCount": 120, "componentPrices": [{ "startNumber": 1, "productPrice": 0.0021 }, { "startNumber": 100, "productPrice": 0.0011 }] }] } } });
    std::fs::write(cache.join("data/C25804.json"), reply.to_string()).unwrap();
    let answer = s.engine.as_ref().unwrap().query("symbol.fields_table", &json!({ "preset": kelvin_engine::settings::params::ParamValue::to_json(&kelvin_engine::settings::bom_settings::BomPreset::grouped_by_value_footprint()), "resolve": true })).unwrap();
    let lines = bom::lines_of(&answer, &Some(cache.clone()));
    assert!(lines.len() > 10, "{} lines", lines.len());
    assert!(lines.iter().all(|line| line.offer == bom::Offer::NoPartNumber), "the demo names no LCSC part");
    let resistors: u32 = lines.iter().filter(|line| line.references.starts_with('R')).map(|line| line.quantity).sum();
    let placed = s.doc.components.iter().filter(|component| component.reference.starts_with('R')).count() as u32;
    assert_eq!(resistors, placed);
    assert_eq!(bom::offer_in(&std::fs::read(cache.join("data/C25804.json")).unwrap(), "C25804", 4), Some((120, Some(0.0021))));
    assert_eq!(bom::offer_in(&std::fs::read(cache.join("data/C25804.json")).unwrap(), "C25804", 150), Some((120, Some(0.0011))));
    assert_eq!(bom::price_text(0.0021), "$0.0021");
    assert_eq!(bom::price_text(12.5), "$12.50");
    std::fs::remove_dir_all(&cache).unwrap();
}

#[test]
fn an_old_board_lists_kicad_updates_grouped_by_kind() {
    let mut s = State::blank();
    open_here(&mut s, &demo_copy("ecc83", "rows"));
    s.ui.view = View::Board;
    sync::poll(&mut s, 0.0);
    let sheetname = s.sync.changes.iter().find(|change| change.message.contains("sheetname")).expect("KiCad 10 adds the sheet name to old footprints");
    assert!(sheetname.count() > 10, "{}", sheetname.count());
    assert!(sheetname.shown().contains(&format!(" and {} more", sheetname.count() - 2)), "{}", sheetname.shown());
    assert_eq!(sync::pending(&s), s.sync.changes.iter().map(sync::Change::count).sum::<usize>());
}

#[test]
fn a_pasted_circuit_is_linked_to_its_new_symbols_with_nets_and_one_undo_step() {
    let mut s = State::blank();
    open_here(&mut s, &demo_copy("pic_programmer", "copy"));
    s.ui.view = View::Schematic;
    let ids: std::collections::HashSet<_> = s.sheets.as_ref().unwrap().items.iter().map(|item| item.uuid).collect();
    s.set_selection(ids);
    circuit::copy(&mut s);
    let clip = s.workspace.circuit.as_ref().expect("the copy holds the circuit");
    assert!(!clip.board.is_empty());
    park_and_add(&mut s);
    open_here(&mut s, &demo_copy("pic_programmer", "paste"));
    s.ui.view = View::Schematic;
    let before = (footprint_count(&s), s.engine.as_ref().unwrap().design().pcb().tracks.len(), s.engine.as_ref().unwrap().undo_depth());
    circuit::paste(&mut s);
    let design = s.engine.as_ref().unwrap().design();
    let board = design.pcb();
    let pasted: Vec<_> = board.footprints.iter().skip(before.0).collect();
    assert!(!pasted.is_empty(), "the layout arrives: {}", s.ui.toasts.last().map_or(String::new(), |toast| format!("{toast:?}")));
    assert!(board.tracks.len() > before.1, "the routing arrives");
    assert_eq!(s.engine.as_ref().unwrap().undo_depth(), before.2 + 1, "the paste is one undo step");
    let netlist = s.engine.as_ref().unwrap().query("schematic.kicad_netlist", &json!({})).unwrap();
    let text = netlist["text"].as_str().unwrap();
    for footprint in &pasted {
        let symbol = footprint.path.rsplit('/').next().unwrap();
        assert!(text.contains(symbol), "{} links to a symbol of the new schematic", footprint.reference());
        assert!(text.contains(&format!("(ref \"{}\")", footprint.reference())), "{} takes the new reference", footprint.reference());
    }
    assert!(pasted.iter().flat_map(|footprint| &footprint.pads).any(|pad| pad.net > 0), "the pads carry the new nets");
    s.sync = Default::default();
    sync::poll(&mut s, 0.0);
    assert_eq!(sync::pending(&s), 0, "after the paste the board matches its schematic: {:?}", s.sync.changes);
    s.run(super::super::keymap::Action::Undo);
    assert_eq!(footprint_count(&s), before.0);
}

#[test]
fn with_a_window_the_board_update_check_runs_on_the_engine_thread() {
    let file = demo_copy("pic_programmer", "away");
    let mut rt = crate::shell::layout_tests::runtime(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(open::open(&file, s.look(), None).unwrap());
        s.manager.shown = false;
        s.set_view(View::Board);
    });
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    rt.state.first_frame = true;
    rt.update(|s: &mut State, _| s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": "R1", "field": "Value", "value": "4k7" }] }) }));
    let mut edited = false;
    let mut checked_away = false;
    for _ in 0..20_000 {
        rt.frame(if rt.state.away.is_some() { 1.0e-6 } else { 1.0 / 60.0 });
        if rt.state.away.is_some() {
            checked_away |= edited;
            std::thread::sleep(std::time::Duration::from_millis(1));
            continue;
        }
        edited |= rt.state.sync.stale;
        if sync::pending(&rt.state) > 0 {
            break;
        }
    }
    assert!(edited, "the edit marks the board update stale");
    assert!(checked_away, "the dry run leaves the window thread");
    assert!(rt.state.sync.changes.iter().any(|change| change.shown().contains("4k7")), "{:?}", rt.state.sync.changes);
}
