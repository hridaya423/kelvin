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

fn toasts(s: &State) -> Vec<String> {
    s.ui.toasts.iter().map(|toast| format!("{} | {}", toast.title, toast.detail)).collect()
}

fn set_field(s: &mut State, reference: &str, field: &str, value: &str) {
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": reference, "field": field, "value": value }] }) });
}

fn fp_dnp(s: &State, reference: &str) -> bool {
    s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|fp| fp.reference() == reference).unwrap().is_dnp()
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
fn recheck_b2_cancel_in_save_changes_then_save_does_not_overwrite_silently() {
    let (mut s, a, _b) = shared_pair("cancel");
    set_field(&mut s, "C201", "Value", "from-B");
    assert!(activate(&mut s, 0));
    set_field(&mut s, "C201", "Value", "from-A");
    assert!(s.save_now());
    poll(&mut s, 1.0);
    assert!(activate(&mut s, 1));
    poll(&mut s, 2.0);
    confirm::answer(&mut s, Reply::Yes);
    confirm::answer(&mut s, Reply::Cancel);
    poll(&mut s, 3.0);
    while s.confirm.is_open() {
        confirm::answer(&mut s, Reply::No);
    }
    let _saved = s.save_now();
    let disk = std::fs::read_to_string(a.join("ampli_ht.kicad_sch")).unwrap();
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
    confirm::answer(&mut s, Reply::Yes);
    confirm::answer(&mut s, Reply::Cancel);
    poll(&mut s, 3.0);
    set_field(&mut s, "C202", "Value", "from-B-later");
    let _saved = s.save_now();
    let disk = std::fs::read_to_string(a.join("ampli_ht.kicad_sch")).unwrap();
    assert!(s.confirm.is_open() || disk.contains("from-A"), "after Reload then Cancel, B's stale copy of the sheet is written over A's saved change without a question");
    let _ = std::fs::remove_dir_all(a.parent().unwrap());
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
    set_field(&mut s, "R304", "Value", "from-B");
    assert!(activate(&mut s, 0));
    set_field(&mut s, "MCU_PORT201", "Value", "from-A1");
    set_field(&mut s, "R304", "Value", "from-A2");
    assert!(s.save_now());
    poll(&mut s, 1.0);
    assert!(activate(&mut s, 1));
    poll(&mut s, 2.0);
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
    let _answer = s.engine.as_ref().unwrap().update_check().run(&options).unwrap();
    let before = fp_dnp(&s, "R1");
    s.engine_call(Call { command: sync::COMMAND.into(), args: options.clone() });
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
    let before = fp_dnp(&s, "R1");
    s.engine_call(Call { command: sync::COMMAND.into(), args: options.clone() });
    let after = fp_dnp(&s, "R1");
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
    sync::apply(&mut s);
    for t in [4.0, 5.0, 6.0] {
        sync::poll(&mut s, t);
    }
    let _before = fp_dnp(&s, "P1");
    s.engine_call(Call { command: sync::COMMAND.into(), args: json!({}) });
    s.ui.view = View::Schematic;
    s.workspace.circuit = None;
    let page = s.engine.as_ref().unwrap().design().schematic().screens[0].file.to_string_lossy().into_owned();
    let _result = s.engine.as_mut().unwrap().apply_batch(&[Call { command: "circuit.paste".into(), args: json!({ "document": page, "schematic": "" }) }]);
    let changes: Vec<String> = s.sync.changes.iter().map(sync::Change::shown).collect();
    assert!(!changes.iter().any(|row| row.starts_with("Remove P1 'Do not place'")), "the badge offers a Remove-DNP row that the update undoes at once: {changes:?}");
}

#[test]
fn recheck_i1_agent_edit_while_the_project_is_still_opening() {
    let mut s = State::blank();
    open_here(&mut s, &copy_demo("pic_programmer", "early"));
    s.set_view(View::Schematic);
    set_field(&mut s, "R1", "Value", "critic-early");
    sync::poll(&mut s, 0.0);
    s.set_view(View::Board);
    for t in [1.0, 2.0, 3.0, 4.0] {
        sync::poll(&mut s, t);
    }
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
