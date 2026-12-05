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
fn the_split_with_the_3d_view_keeps_the_keyboard_on_the_board_and_shows_nothing_else() {
    let (mut s, _, _) = two_projects("model");
    s.set_view(View::Schematic);
    split::toggle_model(&mut s);
    assert_eq!(s.ui.view, View::Board);
    assert!(split::model_beside(&s) && !split::sheet_beside(&s));
    assert!(!split::shows(&s, View::Schematic) && split::shows(&s, View::Board));
    assert!(s.viewer3d.building() || s.viewer3d.built.is_some(), "opening the split builds the 3D view");
    split::toggle(&mut s);
    assert!(!split::active(&s), "the split button closes whichever split is open");
    split::toggle(&mut s);
    assert!(split::sheet_beside(&s));
    split::toggle_model(&mut s);
    assert!(split::model_beside(&s), "the 3D split replaces the schematic split");
    s.set_view(View::Schematic);
    assert!(!split::active(&s), "the schematic alone fills the window");
    split::toggle_model(&mut s);
    assert!(split::model_beside(&s));
    split::toggle_model(&mut s);
    assert!(!split::active(&s));
}

#[test]
fn with_the_board_check_off_only_a_request_compares_the_board() {
    let mut s = State::blank();
    open_here(&mut s, &demo_copy("pic_programmer", "check-off"));
    s.ui.view = View::Board;
    sync::toggle(&mut s);
    sync::poll(&mut s, 0.0);
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": "R1", "field": "Value", "value": "4k7" }] }) });
    (1..6).for_each(|step| assert!(!sync::poll(&mut s, f64::from(step))));
    assert_eq!(sync::pending(&s), 0);
    assert!(sync::checking(&s), "the old answer is not current");
    sync::check_now(&mut s);
    assert!(sync::pending(&s) >= 1 && !sync::checking(&s), "{:?}", s.sync.changes);
    open_here(&mut s, &demo_copy("pic_programmer", "check-off-again"));
    assert!(s.sync.off, "opening another project keeps the choice");
    sync::toggle(&mut s);
    s.ui.view = View::Board;
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": "R1", "field": "Value", "value": "1k" }] }) });
    assert!(sync::poll(&mut s, 7.0));
    assert!(sync::poll(&mut s, 8.0));
    assert!(sync::pending(&s) >= 1);
}

#[test]
fn a_schematic_change_offers_the_board_update_and_applies_it_as_one_undo_step() {
    let mut s = State::blank();
    open_here(&mut s, &demo_copy("pic_programmer", "sync"));
    s.ui.view = View::Board;
    sync::poll(&mut s, 0.0);
    assert_eq!(sync::pending(&s), 0, "opening shows no badge: {:?}", s.sync.changes);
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
    assert_eq!(sync::pending(&s), 0, "the format catch-up waits for an edit");
    let reference = s.doc.components[0].reference.clone();
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": reference, "field": "Value", "value": "edited" }] }) });
    sync::poll(&mut s, 1.0);
    sync::poll(&mut s, 2.0);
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
    let after = sync::changes_of(&s.engine.as_ref().unwrap().update_check().run(&json!({})).unwrap());
    assert!(after.changes.iter().all(|change| matches!(change.kind, sync::Kind::Warning | sync::Kind::Refused)), "after the paste the board matches its schematic: {:?}", after.changes);
    s.run(super::super::keymap::Action::Undo);
    assert_eq!(footprint_count(&s), before.0);
}

#[test]
fn the_board_update_check_runs_beside_the_engine_and_no_edit_waits_for_it() {
    let file = demo_copy("pic_programmer", "beside");
    let mut rt = crate::shell::layout_tests::runtime(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(open::open(&file, s.look(), None).unwrap());
        s.manager.shown = false;
        s.set_view(View::Board);
    });
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    let edit = |value: &'static str| move |s: &mut State, _: &mut _| s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": "R1", "field": "Value", "value": value }] }) });
    rt.update(edit("4k7"));
    let mut edited_beside = false;
    for _ in 0..20_000 {
        rt.frame(1.0 / 60.0);
        if rt.state.sync.running.is_some() && !edited_beside {
            assert!(rt.state.engine.is_some() && rt.state.away.is_none(), "the check holds no engine");
            assert!(sync::checking(&rt.state), "the badge shows that it checks");
            rt.update(edit("10k"));
            edited_beside = true;
        }
        if edited_beside && rt.state.away.is_none() && !sync::checking(&rt.state) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(edited_beside, "the check ran on its own thread");
    let shown: Vec<String> = rt.state.sync.changes.iter().map(sync::Change::shown).collect();
    assert!(shown.iter().any(|row| row.contains("10k")), "the result of the older design was dropped and the check ran again: {shown:?}");
    assert!(!shown.iter().any(|row| row.contains("4k7")), "{shown:?}");
}

fn checked(s: &State) -> sync::Checked {
    sync::changes_of(&s.engine.as_ref().unwrap().update_check().run(&json!({})).unwrap())
}

#[test]
fn the_badge_names_a_locked_part_that_becomes_do_not_place_and_hides_the_dry_runs_phantom_row() {
    let mut s = State::blank();
    open_here(&mut s, &demo_copy("pic_programmer", "phantom"));
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": "R1", "field": "Footprint", "value": "Resistor_SMD:R_1206_3216Metric" }] }) });
    let replaced = checked(&s);
    assert!(replaced.replaces);
    assert!(!replaced.changes.iter().any(|change| change.message.contains("Do not place")), "the swap removes the dry run's DNP row: {:?}", replaced.changes);
    let mut s = State::blank();
    open_here(&mut s, &demo_copy("video", "locked"));
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": "P1", "field": "Footprint", "value": "Connector_PinHeader_2.54mm:PinHeader_1x03_P2.54mm_Vertical" }] }) });
    let locked = checked(&s);
    let danger = locked.changes.iter().find(|change| change.kind == sync::Kind::Danger).expect("the locked part is listed apart");
    assert!(danger.shown().contains("P1 is locked") && danger.shown().contains("Do not place"), "{}", danger.shown());
    assert_eq!(locked.changes[0].kind, sync::Kind::Danger, "dangers lead the list");
}

#[test]
fn a_symbol_moved_to_another_sheet_is_named_and_the_promise_drops_placement_stays() {
    let mut s = State::blank();
    open_here(&mut s, &demo_copy("pic_programmer", "moved"));
    s.set_view(View::Board);
    sync::poll(&mut s, 0.0);
    let design = s.engine.as_ref().unwrap().design();
    let schematic = design.schematic();
    let sheet = schematic.screens[schematic.hierarchy[0].screen].screen.items.iter().find_map(|item| match item {
        kelvin_engine::sch::screen::SchItem::Sheet(sheet) => Some(sheet.uuid),
        _ => None,
    });
    let r1 = s.doc.components.iter().find(|component| component.reference == "R1").unwrap().symbols[0].id;
    s.engine_call(Call { command: "item.move_to_sheet".into(), args: json!({ "ids": [r1.to_string()], "sheet": sheet.unwrap().to_string(), "dx": 0, "dy": 0 }) });
    sync::poll(&mut s, 1.0);
    sync::poll(&mut s, 2.0);
    let moved = s.sync.changes.iter().find(|change| change.kind == sync::Kind::Danger).expect("the move is listed apart");
    assert!(moved.shown().starts_with("R1 moved to sheet") && moved.shown().contains("unplaced and unrouted"), "{}", moved.shown());
    assert!(!sync::promise(&s).contains("Placement and routing stay"), "{}", sync::promise(&s));
}

#[test]
fn the_badge_uses_the_update_options_the_user_saved() {
    let mut s = State::blank();
    open_here(&mut s, &demo_copy("pic_programmer", "options"));
    s.set_view(View::Board);
    sync::poll(&mut s, 0.0);
    crate::dialogs::open(&mut s, &crate::dialogs::pcb::UPDATE_PCB);
    s.palette.form.as_mut().unwrap().toggle("replace_footprints", false);
    crate::shell::palette::form::close(&mut s);
    let fpid = |s: &State| s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|f| f.reference() == "R1").map(|f| f.fpid.format());
    let before = fpid(&s);
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": "R1", "field": "Footprint", "value": "Resistor_SMD:R_1206_3216Metric" }] }) });
    sync::poll(&mut s, 1.0);
    sync::poll(&mut s, 2.0);
    assert!(!s.sync.changes.iter().any(|change| change.message.contains("footprint from")), "{:?}", s.sync.changes);
    assert!(sync::promise(&s).contains("Uses your options"), "{}", sync::promise(&s));
    sync::apply(&mut s);
    assert_eq!(fpid(&s), before, "the press keeps the footprint, as the saved option says");
}

#[test]
fn a_paste_into_a_board_that_waits_for_updates_says_how_to_go_on() {
    let mut s = State::blank();
    open_here(&mut s, &demo_copy("pic_programmer", "from"));
    s.ui.view = View::Schematic;
    let ids: std::collections::HashSet<_> = s.doc.components.iter().filter(|component| component.reference == "R1").flat_map(|component| component.symbols.iter().map(|symbol| symbol.id)).collect();
    s.set_selection(ids);
    circuit::copy(&mut s);
    park_and_add(&mut s);
    open_here(&mut s, &demo_copy("ecc83", "into"));
    s.ui.view = View::Schematic;
    let depth = s.engine.as_ref().unwrap().undo_depth();
    circuit::paste(&mut s);
    assert_eq!(s.engine.as_ref().unwrap().undo_depth(), depth, "nothing changes");
    assert_eq!(s.ui.toasts.last().map(|toast| toast.title.as_str()), Some("Update the board first"));
    s.engine_call(Call { command: sync::COMMAND.into(), args: json!({}) });
    circuit::paste(&mut s);
    assert_eq!(s.ui.toasts.last().map(|toast| toast.title.as_str()), Some("Circuit pasted"));
}

#[test]
fn a_paste_whose_wires_join_the_sheets_wires_names_the_pins_it_disconnects_and_offers_undo() {
    use kelvin_engine::sch::screen::SchItem;
    let mut s = State::blank();
    open_here(&mut s, &demo_copy("video", "wires-from"));
    s.ui.view = View::Schematic;
    let on_sheet: std::collections::HashSet<_> = s.sheets.as_ref().unwrap().items.iter().map(|item| item.uuid).collect();
    let design = s.engine.as_ref().unwrap().design();
    let root = design.schematic().hierarchy[0].screen;
    let wires: std::collections::HashSet<_> = design.schematic().screens[root].screen.items.iter().filter(|item| matches!(item, SchItem::Line(_) | SchItem::Junction(_) | SchItem::Label(_))).map(SchItem::uuid).filter(|id| on_sheet.contains(id)).collect();
    s.set_selection(wires);
    circuit::copy(&mut s);
    park_and_add(&mut s);
    open_here(&mut s, &demo_copy("pic_programmer", "wires-into"));
    s.ui.view = View::Schematic;
    let depth = s.engine.as_ref().unwrap().undo_depth();
    circuit::paste(&mut s);
    let toast = s.ui.toasts.last().unwrap();
    assert_eq!(toast.title, "Pasted wires joined this sheet's wires");
    assert!(toast.detail.contains("Q3-2, R19-2 and R20-2 are no longer connected."), "{}", toast.detail);
    assert!(toast.undo, "the toast offers undo");
    assert_eq!(s.engine.as_ref().unwrap().undo_depth(), depth + 1, "one undo step takes the paste back");
}

#[test]
fn a_press_before_any_check_waits_for_a_check_with_the_saved_options() {
    let mut s = State::blank();
    open_here(&mut s, &demo_copy("pic_programmer", "early"));
    s.set_view(View::Board);
    crate::dialogs::open(&mut s, &crate::dialogs::pcb::UPDATE_PCB);
    s.palette.form.as_mut().unwrap().toggle("replace_footprints", false);
    crate::shell::palette::form::close(&mut s);
    let fpid = |s: &State| s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|f| f.reference() == "R1").map(|f| f.fpid.format());
    let before = fpid(&s);
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": "R1", "field": "Footprint", "value": "Resistor_SMD:R_1206_3216Metric" }] }) });
    sync::poll(&mut s, 0.0);
    sync::apply(&mut s);
    assert_eq!(fpid(&s), before, "no update runs with options the badge did not check");
    assert!(sync::checking(&s));
    sync::poll(&mut s, 1.0);
    assert!(!sync::checking(&s), "the check runs with the saved options");
    sync::apply(&mut s);
    assert_eq!(fpid(&s), before, "the saved option keeps the footprint");
}

fn shared_sheet(tag: &str) -> (State, PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("kelvin-workspace-shared-{tag}-{}", std::process::id()));
    let (a, b) = (root.join("A"), root.join("B"));
    for dir in [&a, &b] {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).unwrap();
        for entry in std::fs::read_dir(crate::test_ref::reference("kicad/demos/complex_hierarchy")).unwrap().flatten() {
            if entry.path().is_file() {
                std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
            }
        }
    }
    std::fs::remove_file(b.join("ampli_ht.kicad_sch")).unwrap();
    let top = b.join("complex_hierarchy.kicad_sch");
    let text = std::fs::read_to_string(&top).unwrap().replace("(property \"Sheetfile\" \"ampli_ht.kicad_sch\"", "(property \"Sheetfile\" \"../A/ampli_ht.kicad_sch\"");
    std::fs::write(&top, text).unwrap();
    let mut s = State::blank();
    open_here(&mut s, &a.join("complex_hierarchy.kicad_pro"));
    park_and_add(&mut s);
    open_here(&mut s, &b.join("complex_hierarchy.kicad_pro"));
    poll(&mut s, 0.0);
    (s, root, a)
}

#[test]
fn a_save_of_a_sheet_that_another_tab_holds_asks_that_tab_before_it_writes() {
    let (mut s, root, a) = shared_sheet("save");
    assert!(s.ui.toasts.iter().any(|toast| toast.title == "Shared with another tab"), "opening says that the sheet is shared");
    assert!(activate(&mut s, 0));
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": "C201", "field": "Value", "value": "from-A" }] }) });
    assert!(s.save_now());
    let sheet = a.join("ampli_ht.kicad_sch");
    assert!(std::fs::read_to_string(&sheet).unwrap().contains("from-A"));
    assert!(activate(&mut s, 1));
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": "R203", "field": "Value", "value": "from-B" }] }) });
    assert!(!s.save_now(), "B's save waits for an answer");
    assert!(s.confirm.is_open(), "B is told that A saved the sheet");
    assert!(!std::fs::read_to_string(&sheet).unwrap().contains("from-B"), "nothing was written over A's change");
    super::super::confirm::answer(&mut s, super::super::confirm::Reply::No);
    assert!(s.save_now(), "Keep this copy lets B save its version");
    let after = std::fs::read_to_string(&sheet).unwrap();
    assert!(after.contains("from-B") && !after.contains("from-A"), "the user chose B's copy");
    poll(&mut s, 1.0);
    assert!(activate(&mut s, 0));
    poll(&mut s, 2.0);
    assert!(s.confirm.is_open(), "A is told in turn");
    super::super::confirm::answer(&mut s, super::super::confirm::Reply::Yes);
    let reopened = s.pending.take().expect("Reload opens the project again");
    open_here(&mut s, &reopened);
    let netlist = s.engine.as_ref().unwrap().query("schematic.kicad_netlist", &json!({})).unwrap();
    assert!(netlist["text"].as_str().unwrap().contains("from-B"), "Reload takes B's version");
    let _ = std::fs::remove_dir_all(&root);
}

fn agent_ask(s: &mut State, send: &std::sync::mpsc::Sender<super::super::attach::Event>, tool: &str, args: serde_json::Value) -> std::sync::mpsc::Receiver<Result<serde_json::Value, String>> {
    let (reply, answer) = std::sync::mpsc::channel();
    send.send(super::super::attach::Event::Call { session: 1, tool: tool.into(), args, reply }).unwrap();
    for _ in 0..4 {
        s.agent_events();
        poll(s, 0.0);
    }
    let started = std::time::Instant::now();
    while s.agents.proposing.is_some() || s.workspace.parked().any(|parked| parked.agents.proposing.is_some()) {
        assert!(started.elapsed() < std::time::Duration::from_secs(60), "the proposal's preview did not end");
        s.agent_events();
        poll(s, 0.0);
        std::thread::yield_now();
    }
    answer
}

#[test]
fn an_attached_agent_stays_with_its_project_when_the_window_shows_another_tab() {
    let (mut s, _, _) = two_projects("agent");
    assert!(activate(&mut s, 0));
    let (send, events) = std::sync::mpsc::channel();
    s.agents.events = Some(events);
    send.send(super::super::attach::Event::Connected { session: 1, name: "Probe".into(), run: None }).unwrap();
    s.agent_events();
    let on_pic = agent_ask(&mut s, &send, "summary", json!({})).recv().unwrap().unwrap();
    assert!(activate(&mut s, 1));
    assert!(s.agents.events.is_some(), "the window keeps the agent listener");
    let after_switch = agent_ask(&mut s, &send, "summary", json!({})).recv().unwrap().unwrap();
    assert_eq!(after_switch, on_pic, "the session still reads its own project");
    let ecc83_depth = s.engine.as_ref().unwrap().undo_depth();
    let edit = json!({ "calls": [{ "command": "symbol.set_fields", "args": { "edits": [{ "reference": "R1", "field": "Value", "value": "agent-4k7" }] } }] });
    let answer = agent_ask(&mut s, &send, "apply_batch", edit);
    assert_eq!(tabs(&s)[0].agent.as_deref(), Some("Probe"), "the pic_programmer tab shows the proposal that waits in it");
    assert_eq!(s.engine.as_ref().unwrap().undo_depth(), ecc83_depth, "the shown project is untouched");
    assert!(activate(&mut s, 0));
    s.settle_proposal(true);
    assert!(answer.recv().unwrap().is_ok());
    let netlist = s.engine.as_ref().unwrap().query("schematic.kicad_netlist", &json!({})).unwrap();
    assert!(netlist["text"].as_str().unwrap().contains("agent-4k7"), "the edit lands in the agent's project");
    assert!(activate(&mut s, 1));
    assert_eq!(s.engine.as_ref().unwrap().undo_depth(), ecc83_depth);
}

#[test]
fn an_open_dialog_stays_with_its_tab_and_applies_to_its_own_project() {
    let (mut s, _, _) = two_projects("dialog");
    assert!(activate(&mut s, 0));
    s.set_view(View::Board);
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": "R1", "field": "Value", "value": "4k7" }] }) });
    crate::dialogs::open(&mut s, &crate::dialogs::pcb::UPDATE_PCB);
    assert!(s.palette.form.is_some());
    let pic_depth = s.engine.as_ref().unwrap().undo_depth();
    assert!(activate(&mut s, 1));
    assert!(s.palette.form.is_none(), "the dialog of the other tab is hidden");
    assert!(!s.ui.palette_open);
    let ecc83_depth = s.engine.as_ref().unwrap().undo_depth();
    crate::shell::palette::form::apply(&mut s);
    assert_eq!(s.engine.as_ref().unwrap().undo_depth(), ecc83_depth, "nothing applies to the shown project");
    assert!(activate(&mut s, 0));
    assert_eq!(s.palette.form.as_ref().map(|form| form.name), Some("board.update_from_schematic"), "the dialog shows again in its tab");
    assert!(s.ui.palette_open);
    crate::shell::palette::form::apply(&mut s);
    assert_eq!(s.engine.as_ref().unwrap().undo_depth(), pic_depth + 1, "its apply changes its own project");
}

#[test]
fn two_projects_of_one_folder_open_in_two_tabs() {
    let first = demo_copy("ecc83", "samefolder");
    let second = first.with_file_name("ecc83-pp_v2.kicad_pro");
    assert!(second.is_file());
    let mut s = State::blank();
    open_here(&mut s, &first);
    assert_eq!(tab_of(&s, &first), Some(0));
    assert_eq!(tab_of(&s, &second), None, "the other project of the folder is not this tab");
    assert_eq!(tab_of(&s, &first.with_extension("kicad_pcb")), Some(0), "the board of the open project shows its tab");
    assert!(open_project(&mut s, second.clone(), false));
    assert_eq!(tabs(&s).len(), 2, "ecc83-pp_v2 opens in a tab of its own");
    assert_eq!(s.workspace.active(), 1);
}

#[test]
fn a_quit_while_the_shown_tab_has_a_window_of_its_own_and_a_parked_tab_is_dirty_stops_with_the_bell() {
    let mut s = State::blank();
    open_here(&mut s, &demo_copy("pic_programmer", "quit"));
    delete_first_footprint(&mut s);
    park_and_add(&mut s);
    open_here(&mut s, &demo_copy("ecc83", "quit"));
    s.open_image_converter();
    let rung = super::super::bell::RUNG.get();
    let quit = std::rc::Rc::new(std::cell::Cell::new(false));
    let ran = quit.clone();
    ask_before_quit(&mut s, move |_| ran.set(true));
    assert!(!quit.get(), "the quit waits for the parked tab's unsaved work");
    assert_eq!(super::super::bell::RUNG.get(), rung + 1, "the bell says why nothing happens");
    assert_eq!(s.workspace.active, 1, "the shown tab stays");
    assert!(s.workspace.tabs[0].parked.as_deref().is_some_and(State::unsaved_work), "the parked tab keeps its work");
}

#[test]
fn reload_after_a_shared_save_asks_before_it_drops_the_tabs_other_unsaved_work() {
    use super::super::confirm::{self, Reply};
    let (mut s, root, _) = shared_sheet("reload");
    let before = footprint_count(&s);
    delete_first_footprint(&mut s);
    assert!(activate(&mut s, 0));
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": "C201", "field": "Value", "value": "from-A" }] }) });
    assert!(s.save_now());
    poll(&mut s, 1.0);
    assert!(activate(&mut s, 1));
    poll(&mut s, 2.0);
    let shown = confirm::shown_texts(&s).expect("B is asked");
    assert!(shown.message.contains("unsaved changes to complex_hierarchy.kicad_pcb"), "{}", shown.message);
    assert_eq!(shown.default, Some(Reply::No), "Keep this copy is the default while the tab holds unsaved work");
    confirm::answer(&mut s, Reply::Yes);
    let save = confirm::shown_texts(&s).expect("Reload asks about the unsaved work first");
    assert_eq!(save.title, "Save Changes?");
    confirm::answer(&mut s, Reply::Yes);
    let reopened = s.pending.take().expect("Reload opens the project again after the save");
    open_here(&mut s, &reopened);
    assert_eq!(footprint_count(&s), before - 1, "the board edit was saved, not dropped");
    let netlist = s.engine.as_ref().unwrap().query("schematic.kicad_netlist", &json!({})).unwrap();
    assert!(netlist["text"].as_str().unwrap().contains("from-A"), "the reload takes A's sheet");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_badge_counts_a_schematic_edit_made_before_the_board_was_first_shown() {
    let mut s = State::blank();
    open_here(&mut s, &demo_copy("pic_programmer", "unseen"));
    s.set_view(View::Schematic);
    sync::poll(&mut s, 0.0);
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": "R1", "field": "Value", "value": "unseen-4k7" }] }) });
    sync::poll(&mut s, 1.0);
    s.set_view(View::Board);
    for now in [2.0, 3.0, 4.0] {
        sync::poll(&mut s, now);
    }
    assert_eq!(sync::pending(&s), 1, "{:?}", s.sync.changes);
}

#[test]
fn the_bom_of_a_second_project_in_the_same_folder_shows_its_own_parts() {
    let first = demo_copy("ecc83", "bom-folder");
    let second = first.with_file_name("ecc83-pp_v2.kicad_pro");
    let tube = |s: &State| s.workspace.bom.lines().iter().find(|line| line.references == "U1").map(|line| line.footprint.clone());
    let mut s = State::blank();
    open_here(&mut s, &first);
    bom::toggle(&mut s);
    poll(&mut s, 0.0);
    assert_eq!(tube(&s).as_deref(), Some("Valve_ECC-83-1"));
    park_and_add(&mut s);
    open_here(&mut s, &second);
    poll(&mut s, 1.0);
    assert_eq!(s.engine.as_ref().unwrap().revision(), 0, "both tabs are at revision 0");
    assert_eq!(tube(&s).as_deref(), Some("Valve_ECC-83-2"), "the second tab lists its own parts");
}

#[test]
fn a_footprint_kept_by_the_saved_options_settles_the_badge_and_a_paste_goes_through() {
    let mut s = State::blank();
    open_here(&mut s, &demo_copy("ecc83", "kept-from"));
    s.engine_call(Call { command: sync::COMMAND.into(), args: json!({}) });
    s.ui.view = View::Schematic;
    let ids: std::collections::HashSet<_> = s.doc.components.iter().filter(|component| component.reference.starts_with('R')).take(2).flat_map(|component| component.symbols.iter().map(|symbol| symbol.id)).collect();
    s.set_selection(ids);
    circuit::copy(&mut s);
    park_and_add(&mut s);
    open_here(&mut s, &demo_copy("pic_programmer", "kept-into"));
    s.set_view(View::Board);
    sync::poll(&mut s, 0.0);
    crate::dialogs::open(&mut s, &crate::dialogs::pcb::UPDATE_PCB);
    s.palette.form.as_mut().unwrap().toggle("replace_footprints", false);
    crate::shell::palette::form::close(&mut s);
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": "R1", "field": "Footprint", "value": "Resistor_SMD:R_1206_3216Metric" }] }) });
    for now in [1.0, 2.0, 3.0] {
        sync::poll(&mut s, now);
    }
    assert_eq!(sync::pending(&s), 1, "R1 becomes Do not place: {:?}", s.sync.changes);
    sync::apply(&mut s);
    for now in [4.0, 5.0, 6.0] {
        sync::poll(&mut s, now);
    }
    assert_eq!(sync::pending(&s), 0, "the badge settles: {:?}", s.sync.changes);
    s.ui.view = View::Schematic;
    let depth = s.engine.as_ref().unwrap().undo_depth();
    circuit::paste(&mut s);
    assert_eq!(s.engine.as_ref().unwrap().undo_depth(), depth + 1, "the paste goes through: {:?}", s.ui.toasts.last().map(|toast| &toast.detail));
}

#[test]
fn a_toast_raised_in_a_parked_tab_shows_when_the_tab_returns() {
    let mut s = State::blank();
    open_here(&mut s, &demo_copy("pic_programmer", "parked-toast"));
    park_and_add(&mut s);
    open_here(&mut s, &demo_copy("ecc83", "parked-toast"));
    s.ui.now = 50.0;
    s.workspace.tabs[0].parked.as_deref_mut().unwrap().toast("The agent left", "Probe disconnected; its proposal was dropped.", false);
    assert!(activate(&mut s, 0));
    let toast = s.ui.toasts.iter().find(|toast| toast.title == "The agent left").expect("the toast is shown when its tab returns");
    assert_eq!(toast.born, 50.0, "it starts its life when the user can see it");
    let ids: std::collections::HashSet<u64> = s.ui.toasts.iter().map(|toast| toast.id).collect();
    assert_eq!(ids.len(), s.ui.toasts.len(), "toast ids stay unique");
}

#[test]
fn an_agent_job_of_a_parked_tab_wakes_the_window_when_it_ends() {
    let (mut s, _, _) = two_projects("agent-wake");
    assert!(activate(&mut s, 0));
    let woken = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = woken.clone();
    s.waker = Some(std::sync::Arc::new(move || {
        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }));
    let (send, events) = std::sync::mpsc::channel();
    s.agents.events = Some(events);
    send.send(super::super::attach::Event::Connected { session: 1, name: "Probe".into(), run: None }).unwrap();
    s.agent_events();
    assert!(activate(&mut s, 1));
    let (reply, answer) = std::sync::mpsc::channel();
    send.send(super::super::attach::Event::Call { session: 1, tool: "check".into(), args: json!({ "erc": true }), reply }).unwrap();
    s.agent_events();
    assert!(answer.recv().unwrap().is_ok(), "the parked tab runs the check");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while woken.load(std::sync::atomic::Ordering::SeqCst) == 0 && std::time::Instant::now() < deadline {
        std::thread::yield_now();
    }
    assert!(woken.load(std::sync::atomic::Ordering::SeqCst) > 0, "the window wakes to take the job's result");
}

#[test]
fn a_tab_press_while_the_tab_is_busy_rings_and_says_why() {
    let (mut s, _, _) = two_projects("busy");
    s.open_image_converter();
    let rung = super::super::bell::RUNG.get();
    assert!(!show(&mut s, 0));
    assert_eq!(super::super::bell::RUNG.get(), rung + 1);
    let toast = s.ui.toasts.last().expect("a toast says why");
    assert_eq!((toast.title.as_str(), toast.detail.as_str()), ("Not now", "A dialog is open in this tab. Close it first."));
}

#[test]
fn the_update_toast_counts_unlinked_footprints_apart_from_changes() {
    let mut s = State::blank();
    open_here(&mut s, &demo_copy("pic_programmer", "unlink"));
    s.set_view(View::Board);
    sync::poll(&mut s, 0.0);
    let symbol = |s: &State, reference: &str| s.doc.components.iter().find(|component| component.reference == reference).map(|component| component.symbols[0].id).unwrap();
    let c2 = symbol(&s, "C2");
    s.engine_call(Call { command: "item.delete".into(), args: json!({ "ids": [c2.to_string()] }) });
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": "R1", "field": "Value", "value": "4k7" }] }) });
    for now in [1.0, 2.0, 3.0] {
        sync::poll(&mut s, now);
    }
    assert_eq!(sync::pending(&s), 2, "{:?}", s.sync.changes);
    sync::apply(&mut s);
    let toast = s.ui.toasts.last().unwrap();
    assert_eq!(toast.detail, "1 change applied as one step, and 1 footprint without a symbol loses its link. Undo reverts all of it.");
    for now in [4.0, 5.0, 6.0] {
        sync::poll(&mut s, now);
    }
    assert_eq!(sync::pending(&s), 0, "{:?}", s.sync.changes);
}
