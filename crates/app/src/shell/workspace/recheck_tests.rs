use std::path::PathBuf;

use kelvin_engine::core::Call;
use serde_json::json;

use super::*;
use crate::shell::confirm::{self, Reply};
use crate::shell::open;

fn copy_demo(name: &str, tag: &str) -> PathBuf {
    let source = crate::test_ref::reference("kicad/demos").join(name);
    let copy = std::env::temp_dir().join(format!("kelvin-critic-recheck-{tag}-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&copy);
    std::fs::create_dir_all(&copy).unwrap();
    for entry in std::fs::read_dir(&source).unwrap().flatten() {
        if entry.path().is_file() {
            std::fs::copy(entry.path(), copy.join(entry.file_name())).unwrap();
        }
    }
    open::project_file(&copy).unwrap()
}

fn open_here(s: &mut State, file: &std::path::Path) {
    s.install(open::open(file, s.look(), None).unwrap());
}

fn footprints(s: &State) -> usize {
    s.engine.as_ref().unwrap().design().pcb().footprints.len()
}

fn toasts(s: &State) -> Vec<String> {
    s.ui.toasts.iter().map(|toast| format!("{} | {}", toast.title, toast.detail)).collect()
}

fn set_field(s: &mut State, reference: &str, field: &str, value: &str) {
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": reference, "field": field, "value": value }] }) });
}

fn shown(s: &State) -> String {
    confirm::shown_texts(s).map_or_else(|| "<none>".to_owned(), |shown| format!("title {:?} | message {:?} | extra {:?} | buttons {:?} | default {:?}", shown.title, shown.message, shown.extra, shown.buttons, shown.default))
}

fn fp_dnp(s: &State, reference: &str) -> bool {
    s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|fp| fp.reference() == reference).unwrap().is_dnp()
}

#[test]
fn recheck_i1_badge_after_a_schematic_edit_made_before_the_board_was_shown() {
    let mut s = State::blank();
    open_here(&mut s, &copy_demo("pic_programmer", "unseen"));
    s.set_view(View::Schematic);
    sync::poll(&mut s, 0.0);
    sync::poll(&mut s, 0.5);
    set_field(&mut s, "R1", "Value", "critic-4k7");
    sync::poll(&mut s, 1.0);
    s.set_view(View::Board);
    for t in [2.0, 3.0, 4.0, 5.0] {
        sync::poll(&mut s, t);
    }
    let direct = sync::changes_of(&s.engine.as_ref().unwrap().update_check().run(&json!({})).unwrap());
    let direct_pending: usize = direct.changes.iter().filter(|c| !matches!(c.kind, sync::Kind::Refused | sync::Kind::Warning)).map(sync::Change::count).sum();
    eprintln!("CRITIC i1: badge pending {} rows {:?}; dry run {}", sync::pending(&s), s.sync.changes, direct_pending);
    assert!(direct_pending >= 1);
    assert_eq!(sync::pending(&s), direct_pending);
}

fn shared_pair(tag: &str) -> (State, PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("kelvin-critic-recheck-shared-{tag}-{}", std::process::id()));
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
    (s, a, b)
}

#[test]
fn recheck_b2_reload_after_a_shared_save_keeps_unsaved_board_work() {
    let (mut s, a, _b) = shared_pair("reload");
    let before = footprints(&s);
    let id = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
    s.engine_call(Call { command: "item.delete".into(), args: json!({ "ids": [id.to_string()] }) });
    assert!(s.unsaved_work());
    assert!(activate(&mut s, 0));
    set_field(&mut s, "C201", "Value", "from-A");
    assert!(s.save_now());
    poll(&mut s, 1.0);
    assert!(activate(&mut s, 1));
    poll(&mut s, 2.0);
    eprintln!("CRITIC b2: question {}", shown(&s));
    assert_eq!(confirm::shown_texts(&s).unwrap().default, Some(Reply::No));
    confirm::answer(&mut s, Reply::Yes);
    eprintln!("CRITIC b2: second {}", shown(&s));
    confirm::answer(&mut s, Reply::Yes);
    if let Some(reopened) = s.pending.take() {
        open_here(&mut s, &reopened);
    }
    eprintln!("CRITIC b2: footprints before {before}, after {}, unsaved {}, toasts {:?}", footprints(&s), s.unsaved_work(), toasts(&s));
    assert_eq!(footprints(&s), before - 1, "B's board edit survives the reload (saved first)");
    let _ = std::fs::remove_dir_all(a.parent().unwrap());
}

#[test]
fn recheck_i5_a_toast_raised_in_a_parked_tab_reaches_the_user() {
    let (first, second) = (copy_demo("pic_programmer", "toast"), copy_demo("ecc83", "toast"));
    let mut s = State::blank();
    open_here(&mut s, &first);
    park_and_add(&mut s);
    open_here(&mut s, &second);
    s.workspace.tabs[0].parked.as_deref_mut().unwrap().toast("The agent left", "Probe disconnected; its proposal was dropped.", false);
    assert!(activate(&mut s, 0));
    eprintln!("CRITIC i5: after the switch {:?}", toasts(&s));
    assert!(s.ui.toasts.iter().any(|toast| toast.title == "The agent left"));
}

#[test]
fn recheck_i3_paste_into_a_board_in_step_under_the_saved_options() {
    let (pic, ecc) = (copy_demo("pic_programmer", "opts"), copy_demo("ecc83", "opts"));
    let mut s = State::blank();
    open_here(&mut s, &ecc);
    s.engine_call(Call { command: sync::COMMAND.into(), args: json!({}) });
    s.ui.view = View::Schematic;
    let ids: std::collections::HashSet<_> = s.doc.components.iter().filter(|component| component.reference.starts_with('R')).take(2).flat_map(|component| component.symbols.iter().map(|symbol| symbol.id)).collect();
    s.set_selection(ids);
    circuit::copy(&mut s);
    park_and_add(&mut s);
    open_here(&mut s, &pic);
    s.set_view(View::Board);
    sync::poll(&mut s, 0.0);
    crate::dialogs::open(&mut s, &crate::dialogs::pcb::UPDATE_PCB);
    s.palette.form.as_mut().unwrap().toggle("replace_footprints", false);
    crate::shell::palette::form::close(&mut s);
    set_field(&mut s, "R1", "Footprint", "Resistor_SMD:R_1206_3216Metric");
    for t in [1.0, 2.0, 3.0] {
        sync::poll(&mut s, t);
    }
    if sync::pending(&s) > 0 {
        sync::apply(&mut s);
        for t in [4.0, 5.0, 6.0] {
            sync::poll(&mut s, t);
        }
    }
    eprintln!("CRITIC i3: badge pending {} rows {:?}", sync::pending(&s), s.sync.changes);
    s.ui.view = View::Schematic;
    let depth = s.engine.as_ref().unwrap().undo_depth();
    circuit::paste(&mut s);
    eprintln!("CRITIC i3 paste: undo {} -> {}, last toast {:?}", depth, s.engine.as_ref().unwrap().undo_depth(), toasts(&s).last());
    assert_eq!(sync::pending(&s), 0);
    assert_eq!(s.engine.as_ref().unwrap().undo_depth(), depth + 1);
}

#[test]
fn recheck_b1_quit_with_a_viewer_window_open_and_a_dirty_parked_tab() {
    let (first, second) = (copy_demo("pic_programmer", "quit"), copy_demo("ecc83", "quit"));
    let mut s = State::blank();
    open_here(&mut s, &first);
    let id = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
    s.engine_call(Call { command: "item.delete".into(), args: json!({ "ids": [id.to_string()] }) });
    park_and_add(&mut s);
    open_here(&mut s, &second);
    s.open_image_converter();
    assert!(s.image_converter.is_some());
    let rung = crate::shell::bell::RUNG.get();
    let quit_ran = std::rc::Rc::new(std::cell::Cell::new(false));
    let ran = quit_ran.clone();
    ask_before_quit(&mut s, move |_| ran.set(true));
    eprintln!("CRITIC b1: returned; active {} confirm {} bell +{} quit ran {} toasts {:?}", s.workspace.active(), shown(&s), crate::shell::bell::RUNG.get() - rung, quit_ran.get(), toasts(&s));
    assert!(!quit_ran.get(), "the dirty parked tab keeps the app open");
    assert_eq!(crate::shell::bell::RUNG.get(), rung + 1);
    s.image_converter = None;
    let ran = quit_ran.clone();
    ask_before_quit(&mut s, move |_| ran.set(true));
    eprintln!("CRITIC b1 again: active {} confirm {}", s.workspace.active(), shown(&s));
    assert_eq!(s.workspace.active(), 0, "once the window is closed the quit shows the dirty tab and asks");
}

#[test]
fn recheck_i2_bom_of_two_projects_in_one_folder_library_edit_as_before() {
    let first = copy_demo("ecc83", "bomlib");
    let second = first.with_file_name("ecc83-pp_v2.kicad_pro");
    let sheet = second.with_extension("kicad_sch");
    let text = std::fs::read_to_string(&sheet).unwrap();
    let at = text.find("(property \"Value\" \"").unwrap() + "(property \"Value\" \"".len();
    let placed = text.find("(lib_id ").unwrap();
    eprintln!("CRITIC i2-lib: the old test's edit at byte {at}; first placed symbol at byte {placed}; inside lib_symbols {}", at < placed);
    assert!(at < placed, "the old test edited the library symbol, not a placed one");
}

#[test]
fn recheck_i2_bom_of_two_projects_in_one_folder_placed_value() {
    let first = copy_demo("ecc83", "bomfolder");
    let second = first.with_file_name("ecc83-pp_v2.kicad_pro");
    let sheet = second.with_extension("kicad_sch");
    let text = std::fs::read_to_string(&sheet).unwrap();
    let placed = text.find("(lib_id ").unwrap();
    let at = placed + text[placed..].find("(property \"Value\" \"").unwrap() + "(property \"Value\" \"".len();
    std::fs::write(&sheet, format!("{}critic-{}", &text[..at], &text[at..])).unwrap();
    let mut s = State::blank();
    open_here(&mut s, &first);
    bom::toggle(&mut s);
    poll(&mut s, 0.0);
    let first_shown: Vec<String> = s.workspace.bom.lines().iter().map(|line| format!("{line:?}")).collect();
    park_and_add(&mut s);
    open_here(&mut s, &second);
    poll(&mut s, 1.0);
    let shown: Vec<String> = s.workspace.bom.lines().iter().map(|line| format!("{line:?}")).collect();
    eprintln!("CRITIC i2: first {} lines critic {}; second {} lines critic {}", first_shown.len(), first_shown.iter().any(|l| l.contains("critic-")), shown.len(), shown.iter().any(|line| line.contains("critic-")));
    assert!(!first_shown.iter().any(|l| l.contains("critic-")));
    assert!(shown.iter().any(|line| line.contains("critic-")), "{shown:?}");
    assert!(activate(&mut s, 0));
    poll(&mut s, 2.0);
    let back: Vec<String> = s.workspace.bom.lines().iter().map(|line| format!("{line:?}")).collect();
    eprintln!("CRITIC i2 back: critic {}", back.iter().any(|l| l.contains("critic-")));
    assert!(!back.iter().any(|l| l.contains("critic-")), "back on the first tab, its own BOM again");
}

#[test]
fn recheck_b2_cancel_in_save_changes_then_save_does_not_overwrite_silently() {
    let (mut s, a, _b) = shared_pair("cancel");
    set_field(&mut s, "C201", "Value", "from-B");
    assert!(activate(&mut s, 0));
    set_field(&mut s, "C201", "Value", "from-A");
    assert!(s.save_now());
    poll(&mut s, 1.0);
    assert!(activate(&mut s, 1));
    poll(&mut s, 2.0);
    eprintln!("CRITIC cancel: question {}", shown(&s));
    confirm::answer(&mut s, Reply::Yes);
    eprintln!("CRITIC cancel: second {}", shown(&s));
    confirm::answer(&mut s, Reply::Cancel);
    eprintln!("CRITIC cancel: after Cancel confirm {} changed-marks {} pending {:?}", shown(&s), s.workspace.tabs[1].changed.len(), s.pending);
    poll(&mut s, 3.0);
    eprintln!("CRITIC cancel: poll after Cancel confirm {}", shown(&s));
    while s.confirm.is_open() {
        confirm::answer(&mut s, Reply::No);
    }
    let saved = s.save_now();
    let disk = std::fs::read_to_string(a.join("ampli_ht.kicad_sch")).unwrap();
    eprintln!("CRITIC cancel: B's later save returned {saved}, confirm {}, disk has from-A {} from-B {}", shown(&s), disk.contains("from-A"), disk.contains("from-B"));
    assert!(s.confirm.is_open() || disk.contains("from-A"), "after Reload then Cancel, B's save asks before it writes over A's change");
    let _ = std::fs::remove_dir_all(a.parent().unwrap());
}

#[test]
fn recheck_b2_cancel_with_only_board_work_then_edit_the_sheet_and_save() {
    let (mut s, a, _b) = shared_pair("cancel2");
    let id = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
    s.engine_call(Call { command: "item.delete".into(), args: json!({ "ids": [id.to_string()] }) });
    assert!(activate(&mut s, 0));
    set_field(&mut s, "C201", "Value", "from-A");
    assert!(s.save_now());
    poll(&mut s, 1.0);
    assert!(activate(&mut s, 1));
    poll(&mut s, 2.0);
    eprintln!("CRITIC cancel2: question {}", shown(&s));
    confirm::answer(&mut s, Reply::Yes);
    eprintln!("CRITIC cancel2: second {}", shown(&s));
    confirm::answer(&mut s, Reply::Cancel);
    poll(&mut s, 3.0);
    eprintln!("CRITIC cancel2: after Cancel confirm {} marks {}", shown(&s), s.workspace.tabs[1].changed.len());
    set_field(&mut s, "C202", "Value", "from-B-later");
    let saved = s.save_now();
    let disk = std::fs::read_to_string(a.join("ampli_ht.kicad_sch")).unwrap();
    eprintln!("CRITIC cancel2: B's save returned {saved}, confirm {}, disk has from-A {} from-B-later {}", shown(&s), disk.contains("from-A"), disk.contains("from-B-later"));
    assert!(s.confirm.is_open() || disk.contains("from-A"), "after Reload then Cancel, B's stale copy of the sheet is written over A's saved change without a question");
    let _ = std::fs::remove_dir_all(a.parent().unwrap());
}

#[test]
fn recheck_b2_only_the_shared_sheet_is_dirty() {
    for answer in [Reply::Yes, Reply::No] {
        let (mut s, a, _b) = shared_pair(if answer == Reply::Yes { "onlysave" } else { "onlydiscard" });
        set_field(&mut s, "C202", "Value", "from-B");
        eprintln!("CRITIC only: B unsaved files {:?}", shared::unsaved(&s));
        assert!(activate(&mut s, 0));
        set_field(&mut s, "C201", "Value", "from-A");
        assert!(s.save_now());
        poll(&mut s, 1.0);
        assert!(activate(&mut s, 1));
        poll(&mut s, 2.0);
        eprintln!("CRITIC only {answer:?}: question {}", shown(&s));
        confirm::answer(&mut s, Reply::Yes);
        eprintln!("CRITIC only {answer:?}: second {}", shown(&s));
        confirm::answer(&mut s, answer);
        if let Some(reopened) = s.pending.take() {
            open_here(&mut s, &reopened);
        }
        let disk = std::fs::read_to_string(a.join("ampli_ht.kicad_sch")).unwrap();
        let netlist = s.engine.as_ref().unwrap().query("schematic.kicad_netlist", &json!({})).unwrap();
        let text = netlist["text"].as_str().unwrap();
        eprintln!("CRITIC only {answer:?}: disk from-A {} from-B {}; B now from-A {} from-B {}; confirm {}; toasts {:?}", disk.contains("from-A"), disk.contains("from-B"), text.contains("from-A"), text.contains("from-B"), shown(&s), toasts(&s));
        poll(&mut s, 3.0);
        assert!(activate(&mut s, 0));
        poll(&mut s, 4.0);
        eprintln!("CRITIC only {answer:?}: A is asked {}", shown(&s));
        let _ = std::fs::remove_dir_all(a.parent().unwrap());
    }
}

fn shared_two(tag: &str) -> (State, PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("kelvin-critic-recheck-two-{tag}-{}", std::process::id()));
    let (a, b) = (root.join("A"), root.join("B"));
    let source = crate::test_ref::reference("kicad/demos/kit-dev-coldfire-xilinx_5213");
    for dir in [&a, &b] {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).unwrap();
        for entry in std::fs::read_dir(&source).unwrap().flatten() {
            if entry.path().is_file() {
                std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
            }
        }
    }
    let top = b.join("kit-dev-coldfire-xilinx_5213.kicad_sch");
    let mut text = std::fs::read_to_string(&top).unwrap();
    for sheet in ["in_out_conn.kicad_sch", "xilinx.kicad_sch"] {
        std::fs::remove_file(b.join(sheet)).unwrap();
        text = text.replace(&format!("(property \"Sheetfile\" \"{sheet}\""), &format!("(property \"Sheetfile\" \"../A/{sheet}\""));
    }
    std::fs::write(&top, text).unwrap();
    let mut s = State::blank();
    open_here(&mut s, &a.join("kit-dev-coldfire-xilinx_5213.kicad_pro"));
    park_and_add(&mut s);
    open_here(&mut s, &b.join("kit-dev-coldfire-xilinx_5213.kicad_pro"));
    poll(&mut s, 0.0);
    (s, a, b)
}

#[test]
fn recheck_b2_two_sheets_shared() {
    let (mut s, a, _b) = shared_two("two");
    eprintln!("CRITIC two: B holds {:?}", shared::held(&s).iter().map(|f| f.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>());
    set_field(&mut s, "R304", "Value", "from-B");
    eprintln!("CRITIC two: B unsaved {:?}", shared::unsaved(&s));
    assert!(activate(&mut s, 0));
    set_field(&mut s, "MCU_PORT201", "Value", "from-A1");
    set_field(&mut s, "R304", "Value", "from-A2");
    assert!(s.save_now());
    poll(&mut s, 1.0);
    assert!(activate(&mut s, 1));
    poll(&mut s, 2.0);
    eprintln!("CRITIC two: question {}", shown(&s));
    let question = confirm::shown_texts(&s).unwrap();
    let over: Vec<String> = shared::unsaved(&s).iter().filter(|file| s.workspace.tabs[1].changed.iter().any(|changed| &changed.file == *file)).map(|file| file.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(over.len(), 1, "B's unsaved sheet is one of the two that A saved");
    assert!(question.message.contains(&format!("saving {} there", over[0])), "the question names the sheet whose save writes over A's change: {}", question.message);
    assert!(question.title.starts_with("2 files"), "{}", question.title);
    let _ = std::fs::remove_dir_all(a.parent().unwrap());
}

#[test]
fn recheck_i3_kept_row_with_symbol_dnp_cleared_and_fp_mismatch_still_self_cancels() {
    let mut s = State::blank();
    open_here(&mut s, &copy_demo("pic_programmer", "keptdnp"));
    let options = json!({ "replace_footprints": false });
    set_field(&mut s, "R1", "Footprint", "Resistor_SMD:R_1206_3216Metric");
    s.engine_call(Call { command: sync::COMMAND.into(), args: options.clone() });
    let answer = s.engine.as_ref().unwrap().update_check().run(&options).unwrap();
    eprintln!("CRITIC kept: kept {:?} badge {:?} R1 DNP {}", answer["kept_footprints"], sync::changes_of(&answer).changes, fp_dnp(&s, "R1"));
    let before = fp_dnp(&s, "R1");
    s.engine_call(Call { command: sync::COMMAND.into(), args: options.clone() });
    eprintln!("CRITIC kept: second apply R1 DNP {before} -> {}", fp_dnp(&s, "R1"));
    assert_eq!(before, fp_dnp(&s, "R1"));
}

#[test]
fn recheck_i3_legacy_footprint_id_hides_a_real_dnp_change() {
    let mut s = State::blank();
    open_here(&mut s, &copy_demo("pic_programmer", "legacy"));
    let r1 = s.doc.components.iter().find(|component| component.reference == "R1").unwrap().symbols[0].id;
    s.engine_call(Call { command: "item.set_attribute".into(), args: json!({ "ids": [r1.to_string()], "attribute": "dnp", "value": true }) });
    s.engine_call(Call { command: sync::COMMAND.into(), args: json!({}) });
    assert!(fp_dnp(&s, "R1"), "the board's R1 took Do not place from its symbol");
    let item = s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|fp| fp.reference() == "R1").unwrap().fpid.item.clone();
    set_field(&mut s, "R1", "Footprint", &item);
    s.engine_call(Call { command: "item.set_attribute".into(), args: json!({ "ids": [r1.to_string()], "attribute": "dnp", "value": false }) });
    let options = json!({ "replace_footprints": false });
    let answer = s.engine.as_ref().unwrap().update_check().run(&options).unwrap();
    let checked = sync::changes_of(&answer);
    eprintln!("CRITIC legacy: footprint field {item:?}; kept {:?}; report {:?}; badge rows {:?}", answer["kept_footprints"], answer["report"].as_array().unwrap().iter().filter(|r| r["severity"] != "info").map(|r| r["message"].clone()).collect::<Vec<_>>(), checked.changes);
    let before = fp_dnp(&s, "R1");
    s.engine_call(Call { command: sync::COMMAND.into(), args: options.clone() });
    let after = fp_dnp(&s, "R1");
    eprintln!("CRITIC legacy: apply under the same options: R1 DNP {before} -> {after}");
    let shown_rows: usize = checked.changes.iter().filter(|c| !matches!(c.kind, sync::Kind::Refused | sync::Kind::Warning)).map(sync::Change::count).sum();
    assert!(before == after || shown_rows > 0, "the badge hid a real Do-not-place change: the update removes R1's DNP, yet the check shows nothing pending");
}

#[test]
fn recheck_i3_locked_footprint_under_default_options_settles_and_paste_goes_through() {
    let mut s = State::blank();
    open_here(&mut s, &copy_demo("video", "lockcycle"));
    s.set_view(View::Board);
    sync::poll(&mut s, 0.0);
    set_field(&mut s, "P1", "Footprint", "Connector_PinHeader_2.54mm:PinHeader_1x03_P2.54mm_Vertical");
    for t in [1.0, 2.0, 3.0] {
        sync::poll(&mut s, t);
    }
    eprintln!("CRITIC locked: first check pending {} rows {:?}", sync::pending(&s), s.sync.changes);
    sync::apply(&mut s);
    for t in [4.0, 5.0, 6.0] {
        sync::poll(&mut s, t);
    }
    eprintln!("CRITIC locked: after one press pending {} rows {:?}; P1 DNP {}; toasts {:?}", sync::pending(&s), s.sync.changes, fp_dnp(&s, "P1"), toasts(&s).last());
    let before = fp_dnp(&s, "P1");
    s.engine_call(Call { command: sync::COMMAND.into(), args: json!({}) });
    eprintln!("CRITIC locked: a second apply P1 DNP {before} -> {}", fp_dnp(&s, "P1"));
    s.ui.view = View::Schematic;
    s.workspace.circuit = None;
    let page = s.engine.as_ref().unwrap().design().schematic().screens[0].file.to_string_lossy().into_owned();
    let result = s.engine.as_mut().unwrap().apply_batch(&[Call { command: "circuit.paste".into(), args: json!({ "document": page, "schematic": "" }) }]);
    eprintln!("CRITIC locked: an empty circuit.paste with the default options: {:?}", result.as_ref().map(|_| "ok").map_err(|e| e.to_string()));
    let changes: Vec<String> = s.sync.changes.iter().map(sync::Change::shown).collect();
    assert!(!changes.iter().any(|row| row.starts_with("Remove P1 'Do not place'")), "the badge offers a Remove-DNP row that the update undoes at once: {changes:?}");
}

#[test]
fn recheck_i1_agent_edit_while_the_project_is_still_opening() {
    let mut s = State::blank();
    open_here(&mut s, &copy_demo("pic_programmer", "early"));
    eprintln!("CRITIC i1-early: opening ready {}", matches!(s.opening, Opening::Ready));
    s.set_view(View::Schematic);
    set_field(&mut s, "R1", "Value", "critic-early");
    sync::poll(&mut s, 0.0);
    s.set_view(View::Board);
    for t in [1.0, 2.0, 3.0, 4.0] {
        sync::poll(&mut s, t);
    }
    eprintln!("CRITIC i1-early: badge pending {} rows {:?}", sync::pending(&s), s.sync.changes);
    assert_eq!(sync::pending(&s), 1, "an edit made before the first poll is counted too");
}

#[test]
fn a_quit_refused_because_this_tab_is_busy_says_why() {
    let mut s = State::blank();
    open_here(&mut s, &copy_demo("pic_programmer", "quitwhy"));
    set_field(&mut s, "R1", "Value", "unsaved");
    park_and_add(&mut s);
    open_here(&mut s, &copy_demo("video", "quitwhy"));
    s.workspace.tabs[1].asked = true;
    confirm::show(&mut s, confirm::Dialog::new("Busy", "A question", |_: &mut State, _| {}));
    ask_next(&mut s, Box::new(|_: &mut State| panic!("Kelvin quit with an unsaved tab")));
    let last = toasts(&s).last().cloned().unwrap_or_default();
    assert!(last.starts_with("Kelvin did not quit") && last.contains("pic_programmer") && last.contains("dialog is open"), "{last}");
}
