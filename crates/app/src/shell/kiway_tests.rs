use std::path::Path;

use super::kiway::{Frame, Mail};
use super::sync_selection::footprint_spec;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";
const HIERARCHY: &str = "D:/kelvin/shell/projects/complex_hierarchy/complex_hierarchy.kicad_pro";

fn opened(project: &str, view: View) -> Option<State> {
    Path::new(project).is_file().then_some(())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(project), s.look(), None).unwrap());
    s.canvases[super::BOARD].set_viewport([1200.0, 800.0]);
    s.canvases[super::SHEET].set_viewport([1200.0, 800.0]);
    s.set_view(view);
    Some(s)
}

fn first_footprint(s: &State) -> (String, kelvin_engine::kiid::Kiid) {
    let footprint = &s.engine.as_ref().unwrap().design().pcb().footprints[0];
    (footprint.reference().to_owned(), footprint.uuid)
}

#[test]
fn a_selection_mail_reaches_the_frame_and_obeys_the_cross_probing_setting() {
    let Some(mut s) = opened(PIC, View::Board) else { return };
    let (reference, id) = first_footprint(&s);
    let mut payload = format!("$SELECT: 0,{}", footprint_spec(&reference));
    s.ui.pcbnew.base.params.cross_probing_on_selection = false;
    s.express_mail(Frame::Board, Mail::Selection, &mut payload);
    assert!(s.selected.is_empty(), "Selection mail is dropped while the setting is off");
    s.express_mail(Frame::Board, Mail::SelectionForce, &mut payload);
    assert!(s.selected.contains(&id), "the forced mail selects the footprint");
    s.ui.pcbnew.base.params.cross_probing_on_selection = true;
    s.set_selection(Default::default());
    s.express_mail(Frame::Board, Mail::Selection, &mut payload);
    assert!(s.selected.contains(&id));
}

#[test]
fn the_net_mails_highlight_the_nets_on_the_board_and_the_clear_mail_removes_them() {
    let Some(mut s) = opened(PIC, View::Board) else { return };
    let named: Vec<(i32, String)> = s.doc.nets.iter().filter(|net| net.code > 0 && net.pads > 1).take(2).map(|net| (net.code, net.name.clone())).collect();
    assert_eq!(named.len(), 2);
    let mut one = format!("$NET: \"{}\"", named[0].1);
    s.express_mail(Frame::Board, Mail::CrossProbe, &mut one);
    assert_eq!(s.net, Some(named[0].0));
    assert!(s.also_nets.is_empty());
    let mut two = format!("$NETS: \"{}, {}\"", named[1].1, named[0].1);
    s.express_mail(Frame::Board, Mail::CrossProbe, &mut two);
    assert_eq!(s.net, Some(named[1].0));
    assert_eq!(s.also_nets, vec![named[0].0], "the first net of the list leads, the others follow");
    s.ui.pcbnew.base.params.cross_probing_auto_highlight = false;
    let mut back = one.clone();
    s.express_mail(Frame::Board, Mail::CrossProbe, &mut back);
    assert_eq!(s.net, Some(named[1].0), "auto highlight off ignores $NET:");
    s.ui.pcbnew.base.params.cross_probing_auto_highlight = true;
    let mut clear = "$CLEAR".to_owned();
    s.express_mail(Frame::Board, Mail::CrossProbe, &mut clear);
    assert_eq!(s.net, None);
    assert!(s.also_nets.is_empty());
}

#[test]
fn the_schematic_mails_highlight_a_net_select_a_part_and_navigate_to_a_sheet_file() {
    let Some(mut s) = opened(HIERARCHY, View::Schematic) else { return };
    let component = s.doc.components.iter().find(|component| !component.symbols.is_empty() && component.symbols.iter().all(|symbol| symbol.sheet != s.sheets.as_ref().unwrap().current)).expect("a symbol on another sheet").clone();
    let mut part = format!("$PART: \"{}\"", component.reference);
    s.express_mail(Frame::Schematic, Mail::CrossProbe, &mut part);
    assert_eq!(s.sheets.as_ref().unwrap().current, component.symbols[0].sheet);
    assert!(s.selected.contains(&component.symbols[0].id));

    for complement in ["$REF:", "$VAL:", "$PAD:"] {
        s.set_selection(std::collections::HashSet::new());
        let mut field = format!("$PART: \"{}\" {complement} \"1\"", component.reference.to_lowercase());
        s.express_mail(Frame::Schematic, Mail::CrossProbe, &mut field);
        assert!(s.selected.contains(&component.symbols[0].id), "{complement} with the reference in lower case picks the symbol");
    }

    let file = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let last = schematic.hierarchy.len() - 1;
        schematic.screens[schematic.hierarchy[last].screen].file.to_string_lossy().into_owned()
    };
    let mut target = file.clone();
    s.express_mail(Frame::Schematic, Mail::SchNavigateToSheet, &mut target);
    assert_eq!(target, "success");
    let mut missing = "D:/nowhere/none.kicad_sch".to_owned();
    s.express_mail(Frame::Schematic, Mail::SchNavigateToSheet, &mut missing);
    assert!(missing.is_empty(), "a file outside the hierarchy empties the payload");
    let mut net = "$NET: \"no such net\"".to_owned();
    s.express_mail(Frame::Schematic, Mail::CrossProbe, &mut net);
    assert!(s.sheets.as_ref().unwrap().highlighted.is_empty());
}

#[test]
fn the_command_mails_open_the_library_tables_the_rules_page_and_start_the_checks() {
    let Some(mut s) = opened(PIC, View::Board) else { return };
    let mut config = "$CONFIG".to_owned();
    s.express_mail(Frame::Board, Mail::CrossProbe, &mut config);
    assert_eq!(s.library_tables.as_ref().map(|tables| tables.kind), Some(crate::library_tables::TableKind::Footprint));
    s.library_tables = None;
    let mut rules = "$CUSTOM_RULES".to_owned();
    s.express_mail(Frame::Board, Mail::CrossProbe, &mut rules);
    let setup = s.setup.as_ref().expect("the board setup opens");
    assert_eq!(setup.current, setup.page_index("Custom Rules"));
    let mut drc = "$DRC".to_owned();
    s.express_mail(Frame::Board, Mail::CrossProbe, &mut drc);
    assert!(s.checks.running.is_some(), "the design rules check runs");
    s.checks.running = None;

    s.set_view(View::Schematic);
    let mut config = "$CONFIG".to_owned();
    s.express_mail(Frame::Schematic, Mail::CrossProbe, &mut config);
    assert_eq!(s.library_tables.as_ref().map(|tables| tables.kind), Some(crate::library_tables::TableKind::Symbol));
    let mut erc = "$ERC".to_owned();
    s.express_mail(Frame::Schematic, Mail::CrossProbe, &mut erc);
    assert!(s.checks.running.is_some(), "the electrical rules check runs");
}

#[test]
fn the_save_mails_write_the_changed_documents_and_answer_success() {
    let Some((directory, mut s)) = super::dialog_tests::project_copy("save-mail") else { return };
    let (board_file, sheet_file) = (directory.join("pic_programmer.kicad_pcb"), directory.join("pic_programmer.kicad_sch"));
    let (board_before, sheet_before) = (std::fs::read(&board_file).unwrap(), std::fs::read(&sheet_file).unwrap());
    let footprint = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
    let symbol = s.doc.components.iter().flat_map(|component| component.symbols.iter()).next().expect("a symbol").id;
    let move_item = |s: &mut State, id: kelvin_engine::kiid::Kiid| {
        let call = kelvin_engine::core::Call { command: "item.move".into(), args: serde_json::json!({ "ids": [id.to_string()], "dx": 2_540_000, "dy": 0 }) };
        s.engine.as_mut().unwrap().apply_batch(&[call]).unwrap();
    };

    move_item(&mut s, footprint);
    let mut payload = String::new();
    s.express_mail(Frame::Board, Mail::PcbSave, &mut payload);
    assert_eq!(payload, "success");
    assert_ne!(std::fs::read(&board_file).unwrap(), board_before, "the board file is written");

    move_item(&mut s, symbol);
    let mut payload = String::new();
    s.express_mail(Frame::Schematic, Mail::SchSave, &mut payload);
    assert_eq!(payload, "success");
    assert_ne!(std::fs::read(&sheet_file).unwrap(), sheet_before, "the schematic file is written");

    let mut again = String::new();
    s.express_mail(Frame::Board, Mail::PcbSave, &mut again);
    assert_eq!(again, "success", "a save with nothing changed still answers success, as SavePcbFile does");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_netlist_mail_answers_the_kicad_netlist_of_the_open_schematic() {
    let Some(mut s) = opened(PIC, View::Schematic) else { return };
    let mut payload = String::new();
    s.express_mail(Frame::Schematic, Mail::SchGetNetlist, &mut payload);
    assert!(payload.starts_with("(export
	(version \"E\")"), "the answer is the netlist: {}", &payload[..payload.len().min(60)]);
    assert!(payload.contains("(components") && payload.contains("(nets"));
    let mut checked = "annotation message".to_owned();
    s.express_mail(Frame::Schematic, Mail::SchGetNetlist, &mut checked);
    let without_date = |netlist: &str| netlist.lines().filter(|line| !line.trim_start().starts_with("(date ")).collect::<Vec<_>>().join("
");
    assert_eq!(without_date(&checked), without_date(&payload), "a fully annotated schematic passes the annotation check of a non-empty payload");
}

#[test]
fn the_update_links_mail_gives_the_footprints_the_paths_of_their_symbols_and_changes_nothing_else() {
    let Some((directory, mut s)) = super::dialog_tests::project_copy("update-links") else { return };
    let board_file = directory.join("pic_programmer.kicad_pcb");
    let text = std::fs::read_to_string(&board_file).unwrap();
    let start = text.find("(path \"").expect("a footprint with a path") + "(path \"".len();
    let end = start + text[start..].find('"').unwrap();
    let wanted = text[start..end].to_owned();
    std::fs::write(&board_file, format!("{}/11111111-1111-1111-1111-111111111111{}", &text[..start], &text[end..])).unwrap();
    s.install(super::open::open(&directory.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    let paths = |s: &State| s.engine.as_ref().unwrap().design().pcb().footprints.iter().map(|footprint| (footprint.reference().to_owned(), footprint.value().to_owned(), footprint.path.clone())).collect::<Vec<_>>();
    let before = paths(&s);
    assert!(before.iter().any(|(_, _, path)| path == "/11111111-1111-1111-1111-111111111111"));

    let mut payload = String::new();
    s.express_mail(Frame::Board, Mail::PcbUpdateLinks, &mut payload);
    let after = paths(&s);
    assert!(after.iter().all(|(_, _, path)| path != "/11111111-1111-1111-1111-111111111111"), "the wrong link is replaced");
    assert!(after.iter().any(|(_, _, path)| *path == wanted), "the footprint has the path of its symbol again");
    assert_eq!(before.iter().map(|(reference, value, _)| (reference, value)).collect::<Vec<_>>(), after.iter().map(|(reference, value, _)| (reference, value)).collect::<Vec<_>>(), "references and values stay");
    let _ = std::fs::remove_dir_all(&directory);
}
