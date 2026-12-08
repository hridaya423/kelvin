use std::path::PathBuf;

use crate::shell::{State, View};

const FONT: &str = "(effects (font (size 1.27 1.27)))";

fn project(name: &str, second: &str, duplicate_sheets: bool) -> (PathBuf, State) {
    let dir = std::env::temp_dir().join(format!("kelvin-bom-dialog-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("s.kicad_sch"),
        "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"cccccccc-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols) (embedded_fonts no))\n",
    )
    .unwrap();
    let symbol = |reference: &str, y: u32, uuid: u32| {
        format!(
            "(symbol (lib_id \"Device:R\") (at 50.8 {y} 0) (unit 1) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) \
             (uuid \"aaaaaaaa-0000-4000-8000-0000000000{uuid:02}\") (property \"Reference\" \"{reference}\" (at 53.34 {y} 90) {FONT}) \
             (property \"Value\" \"10k\" (at 50.8 {y} 90) {FONT}) \
             (instances (project \"t\" (path \"/aaaaaaaa-0000-4000-8000-0000000000ff\" (reference \"{reference}\") (unit 1)))))"
        )
    };
    let sheet = |name: &str, uuid: u32, y: u32, page: u32| {
        format!(
            "(sheet (at 100 {y}) (size 20 10) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) (fields_autoplaced yes) \
             (stroke (width 0.1) (type solid)) (fill (color 0 0 0 0)) (uuid \"bbbbbbbb-0000-4000-8000-0000000000{uuid:02}\") \
             (property \"Sheetname\" \"{name}\" (at 100 {y} 0) {FONT}) (property \"Sheetfile\" \"s.kicad_sch\" (at 100 {y} 0) {FONT}) \
             (instances (project \"t\" (path \"/aaaaaaaa-0000-4000-8000-0000000000ff\" (page \"{page}\")))))"
        )
    };
    let sheets = if duplicate_sheets { format!("{} {}", sheet("Power", 30, 100, 2), sheet("Power", 31, 130, 3)) } else { String::new() };
    std::fs::write(
        dir.join("t.kicad_sch"),
        format!(
            "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") \
             (uuid \"aaaaaaaa-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols (symbol \"Device:R\" \
             (exclude_from_sim no) (in_bom yes) (on_board yes) (property \"Reference\" \"R\" (at 0 0 0) {FONT}) \
             (property \"Value\" \"R\" (at 0 0 0) {FONT}))) {} {} {sheets} (embedded_fonts no))\n",
            symbol("R1", 50, 20),
            symbol(second, 60, 21),
        ),
    )
    .unwrap();
    let mut s = State::blank();
    s.open_for_test(&dir.join("t.kicad_sch"));
    s.set_view(View::Schematic);
    s.open_bom_dialog();
    s.bom_dialog.as_mut().unwrap().command = rune::TextEdit::new(if cfg!(windows) { "cmd /c echo %B" } else { "echo %B" });
    (dir, s)
}

#[test]
fn a_schematic_that_is_not_annotated_offers_the_annotate_dialog_and_the_button_opens_it() {
    let (dir, mut s) = project("unannotated", "R?", false);
    s.bom_dialog_generate();
    assert_eq!(s.bom_dialog.as_ref().unwrap().error.as_deref(), Some("Generating BOM requires a fully annotated schematic."));
    assert!(s.bom_dialog.as_ref().unwrap().needs_annotation && s.palette.form.is_none());
    s.bom_dialog_annotate();
    assert!(s.bom_dialog.is_none(), "the dialog closes so that the Annotate dialog is not behind it");
    assert_eq!(s.palette.form.as_ref().map(|form| form.name), Some("schematic.annotate"));
    assert!(!dir.join("t.xml").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn two_sheets_of_one_name_ask_whether_to_continue_and_cancel_stops_the_bom() {
    let (dir, mut s) = project("duplicate-cancel", "R2", true);
    s.bom_dialog_generate();
    let dialog = s.bom_dialog.as_ref().unwrap();
    assert!(dialog.asking && dialog.error.is_none(), "the dialog asks before it writes anything");
    assert!(!dir.join("t.xml").exists());
    s.bom_dialog_continue(false);
    let dialog = s.bom_dialog.as_ref().unwrap();
    assert!(!dialog.asking);
    assert_eq!(dialog.error.as_deref(), Some("Failed to create file."), "KiCad reports a refused question as a failure");
    assert!(!dir.join("t.xml").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn continue_after_the_question_writes_the_netlist_and_runs_the_generator_and_one_name_does_not_ask() {
    let (dir, mut s) = project("duplicate-continue", "R2", true);
    s.bom_dialog_generate();
    s.bom_dialog_continue(true);
    let dialog = s.bom_dialog.as_ref().unwrap();
    assert!(!dialog.asking && dialog.error.is_none(), "{:?}", dialog.error);
    assert!(dialog.messages.contains("Done."), "{:?}", dialog.messages);
    assert!(dir.join("t.xml").is_file());
    let (other, mut s) = project("single-sheet", "R2", false);
    s.bom_dialog_generate();
    assert!(!s.bom_dialog.as_ref().unwrap().asking && s.bom_dialog.as_ref().unwrap().messages.contains("Done."));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&other);
}

#[test]
fn the_help_replaces_the_details_and_hides_again() {
    let (dir, mut s) = project("help", "R2", false);
    assert!(!s.bom_dialog.as_ref().unwrap().help);
    s.bom_dialog_toggle_help();
    assert!(s.bom_dialog.as_ref().unwrap().help);
    let text: Vec<&str> = super::help::BLOCKS.iter().filter_map(|block| if let super::help::Block::Heading(words) = block { Some(*words) } else { None }).collect();
    assert_eq!(text, ["1. Summary", "2. Usage", "3. Custom generators and command lines"]);
    s.bom_dialog_toggle_help();
    assert!(!s.bom_dialog.as_ref().unwrap().help);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_generator_runs_beside_the_frame_and_its_messages_arrive_in_the_dialog() {
    let (dir, mut s) = project("beside", "R2", false);
    s.waker = Some(std::sync::Arc::new(|| {}));
    s.bom_dialog_generate();
    assert_eq!(s.palette.exports.len(), 1, "the generator runs beside the frame");
    s.bom_dialog_generate();
    assert!(s.bom_dialog.as_ref().unwrap().error.as_ref().is_some_and(|error| error.starts_with("Bill of Materials is still writing")));
    let started = std::time::Instant::now();
    while !s.palette.exports.is_empty() {
        crate::shell::palette::form_export::poll(&mut s);
        assert!(started.elapsed().as_secs() < 60, "the generator did not end");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let dialog = s.bom_dialog.as_ref().unwrap();
    assert!(dialog.messages.contains("Done."), "{}", dialog.messages);
    let undated = |xml: &str| xml.lines().filter(|line| !line.contains("<date>")).collect::<Vec<_>>().join("\n");
    let reply = s.engine.as_ref().unwrap().query("sch.bom_netlist", &serde_json::json!({})).unwrap();
    assert_eq!(undated(&std::fs::read_to_string(dir.join("t.xml")).unwrap()), undated(reply["xml"].as_str().unwrap()));
    let _ = std::fs::remove_dir_all(dir);
}
