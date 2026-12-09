use std::sync::Arc;

use kelvin_engine::core::Call;
use kelvin_engine::core::sch_cvpcb::read_components;
use kelvin_engine::library::footprint::FootprintLibrary;
use kelvin_engine::library::tables::{LibraryRow, LibraryScopeName};
use kelvin_engine::sch::cvpcb::footprints::FootprintList;
use serde_json::json;

use crate::footprint_assignment::Ask;
use super::palette::form::sheet_of;
use super::{State, View};

fn footprint(name: &str, pads: usize) -> String {
    let pads: String = (1..=pads).map(|n| format!("(pad \"{n}\" smd rect (at {} 0) (size 1 1) (layers \"F.Cu\" \"F.Mask\" \"F.Paste\"))\n", n as f64 - 2.0)).collect();
    format!("(footprint \"{name}\" (version 20241229) (generator \"pcbnew\") (layer \"F.Cu\") (descr \"{name} part\") (tags \"mini\")\n{pads})\n")
}

pub(super) fn assignment_tool(name: &str) -> (State, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("kelvin-footprint-assignment-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let pretty = dir.join("Mini.pretty");
    std::fs::create_dir_all(&pretty).unwrap();
    std::fs::write(pretty.join("R_Mini.kicad_mod"), footprint("R_Mini", 2)).unwrap();
    std::fs::write(pretty.join("Q_Mini.kicad_mod"), footprint("Q_Mini", 3)).unwrap();
    std::fs::write(dir.join("p.kicad_pro"), "{}\n").unwrap();
    std::fs::write(dir.join("fp-lib-table"), "(fp_lib_table (version 7) (lib (name \"Mini\") (type \"KiCad\") (uri \"${KIPRJMOD}/Mini.pretty\") (options \"\") (descr \"\")))\n").unwrap();
    std::fs::write(
        dir.join("p.kicad_sch"),
        "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"dddddddd-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols) (sheet_instances (path \"/\" (page \"1\"))) (embedded_fonts no))\n",
    )
    .unwrap();
    std::fs::write(dir.join("p.kicad_pcb"), kelvin_engine::pcb::write_board(&kelvin_engine::pcb::board::Board::default())).unwrap();
    let mut s = State::blank();
    s.install(crate::shell::open::open(&dir.join("p.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    let document = sheet_of(&s).0.unwrap();
    for (lib_id, x) in [("Device:R", 50_000_000), ("Device:R", 80_000_000), ("Device:C", 110_000_000)] {
        s.engine_call(Call { command: "symbol.place".into(), args: json!({ "document": document, "lib_id": lib_id, "at": [x, 50_000_000], "annotate": true }) });
    }
    let row = LibraryRow {
        nickname: "Mini".into(),
        library_type: "KiCad".into(),
        uri: pretty.to_string_lossy().into_owned(),
        path: pretty.clone(),
        options: String::new(),
        description: String::new(),
        disabled: false,
        hidden: false,
        scope: LibraryScopeName::Project,
        table: std::path::PathBuf::new(),
    };
    let list = FootprintList::read(&[Ok(Arc::new(FootprintLibrary::load(&row).unwrap()))]);
    s.open_footprint_assignment_with(list);
    (s, dir)
}

#[test]
fn the_tool_filters_assigns_undoes_and_saves_to_the_schematic() {
    let (mut s, dir) = assignment_tool("the_tool_filters");
    let tool = s.assign.as_ref().expect("the tool opens");
    assert_eq!(tool.model.netlist.components.iter().map(|component| component.reference.as_str()).collect::<Vec<_>>(), ["C1", "R1", "R2"]);
    assert_eq!(tool.libraries, [("Mini".to_owned(), 2)]);
    assert!(tool.filters.by_footprint_filters && tool.filters.by_pin_count && !tool.filters.by_library, "the list starts from what the symbol says");
    assert!(tool.candidates.is_empty(), "the footprint filter of the capacitor (C_*) matches nothing in the small library");
    s.fp_toggle_filter(0);
    assert_eq!(s.assign.as_ref().unwrap().candidates.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(), ["Mini:R_Mini"], "the pin count of the capacitor");
    s.fp_step_library(true);
    assert_eq!(s.assign.as_ref().unwrap().library, "Mini");
    s.fp_step_library(false);
    assert_eq!(s.assign.as_ref().unwrap().library, "Mini", "with one library the step stays on it");
    s.fp_pick_library("Mini");
    assert!(s.assign.as_ref().unwrap().library.is_empty());
    s.fp_toggle_filter(1);
    assert_eq!(s.assign.as_ref().unwrap().candidates.len(), 2, "without the pin count filter every footprint shows");
    s.fp_toggle_filter(1);
    s.fp_select(1);
    assert_eq!(s.assign.as_ref().unwrap().candidates.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(), ["Mini:R_Mini"]);
    s.fp_assign();
    let tool = s.assign.as_ref().unwrap();
    assert_eq!(tool.model.netlist.components[1].fpid.format(), "Mini:R_Mini");
    assert_eq!((tool.changes(), tool.unassigned(), tool.cursor), (1, 2, 2), "the assignment moves to the next symbol without a footprint");
    s.fp_undo(false);
    assert_eq!(s.assign.as_ref().unwrap().changes(), 0);
    s.fp_undo(true);
    assert!(s.fp_save(false));
    let saved = read_components(s.engine.as_ref().unwrap()).unwrap();
    assert_eq!(saved.components.iter().map(|component| component.fpid.format()).collect::<Vec<_>>(), ["", "Mini:R_Mini", ""]);
    assert_eq!(s.assign.as_ref().unwrap().changes(), 0);
    s.fp_ask_delete_all();
    assert!(s.assign.as_ref().unwrap().ask == Some(Ask::DeleteAll));
    s.fp_delete_all();
    assert_eq!(s.assign.as_ref().unwrap().unassigned(), 3);
    s.fp_close();
    assert!(s.assign.as_ref().is_some_and(|tool| tool.ask == Some(Ask::Discard)), "unsaved changes ask first");
    s.fp_discard();
    assert!(s.assign.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_equivalence_files_pane_adds_orders_and_removes_files_of_the_project() {
    let dir = std::env::temp_dir().join(format!("kelvin-footprint-assignment-equ-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p.kicad_pro"), "{}\n").unwrap();
    std::fs::write(
        dir.join("p.kicad_sch"),
        "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"dddddddd-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols) (sheet_instances (path \"/\" (page \"1\"))) (embedded_fonts no))\n",
    )
    .unwrap();
    std::fs::write(dir.join("p.kicad_pcb"), kelvin_engine::pcb::write_board(&kelvin_engine::pcb::board::Board::default())).unwrap();
    let mut s = State::blank();
    s.install(crate::shell::open::open(&dir.join("p.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    let document = sheet_of(&s).0.unwrap();
    s.engine_call(Call { command: "symbol.place".into(), args: json!({ "document": document, "lib_id": "Device:R", "at": [50_000_000, 50_000_000], "annotate": true }) });
    s.open_footprint_assignment_with(FootprintList::default());
    s.fp_equ_toggle();
    s.fp_equ_add_named("a.equ");
    s.fp_equ_add_named("b.equ");
    s.fp_equ_add_named("a.equ");
    let project_files = |s: &State| s.engine.as_ref().unwrap().project.as_ref().unwrap().file.equivalence_files();
    assert_eq!(project_files(&s), ["a.equ", "b.equ"]);
    s.fp_equ_move(1, false);
    assert_eq!(project_files(&s), ["b.equ", "a.equ"]);
    s.fp_equ_move(1, true);
    s.fp_equ_remove(0);
    assert_eq!(project_files(&s), ["a.equ"]);
    assert_eq!(s.assign.as_ref().unwrap().equ.as_ref().unwrap().files, ["a.equ"]);
    let names: Vec<String> = s.assign.as_ref().unwrap().equ.as_ref().unwrap().substitutions.iter().map(|(name, _)| name.clone()).collect();
    assert_eq!(names, ["KIPRJMOD", "KICAD10_FOOTPRINT_DIR"], "the table lists the two path substitutions");
    s.fp_equ_add_path(&s.engine.as_ref().unwrap().design().dir.join("parts").join("my.equ"));
    assert_eq!(project_files(&s), ["a.equ", "${KIPRJMOD}/parts/my.equ"], "a browsed file under the project is named through the variable");
    s.fp_equ_add_path(&s.engine.as_ref().unwrap().design().dir.join("parts").join("my.equ"));
    assert_eq!(s.assign.as_ref().unwrap().message.as_deref(), Some("File '${KIPRJMOD}/parts/my.equ' already exists in list."));
    assert_eq!(project_files(&s).len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_search_field_and_every_button_sit_inside_the_dialog_in_a_small_window_and_the_deletions_are_apart() {
    let (mut tool, dir) = assignment_tool("the_search_field");
    let mut rt = super::layout_tests::runtime(1280.0, 720.0);
    rt.update(|s: &mut State, _| std::mem::swap(s, &mut tool));
    for _ in 0..20 {
        rt.frame(1.0 / 60.0);
    }
    let rect = |key: &str| super::layout_tests::rect_of(&rt, key);
    let dialog = rect("footprint-assignment");
    let inside = |key: &str| {
        let r = rect(key);
        assert!(r[0] >= dialog[0] && r[0] + r[2] <= dialog[0] + dialog[2], "{key} leaves the dialog: {r:?} in {dialog:?}");
        r
    };
    for key in ["fp-assign", "fp-auto", "fp-previous", "fp-next", "fp-equ", "fp-delete", "fp-delete-all", "fp-pill-filters", "fp-pill-pins", "fp-pill-library"] {
        inside(key);
    }
    let search = inside("fp-search");
    assert!(search[2] >= 150.0, "the search field is {} px wide", search[2]);
    let (assign, delete_all) = (rect("fp-assign"), rect("fp-delete-all"));
    assert!(delete_all[0] - (assign[0] + assign[2]) > 300.0, "Delete All stands apart from Assign");
    let _ = std::fs::remove_dir_all(&dir);
}

