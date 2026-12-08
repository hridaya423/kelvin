use std::path::Path;

use super::kiway::{Frame, Mail};
use super::sync_selection::footprint_spec;
use super::{State, View, open};

fn pic_path() -> &'static str {
    crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")
}
fn hierarchy_path() -> &'static str {
    crate::test_ref::demo("complex_hierarchy/complex_hierarchy.kicad_pro")
}

fn opened(project: &str, view: View) -> State {
    let mut s = State::blank();
    s.install(open::open(Path::new(project), s.look(), None).unwrap());
    s.canvases[super::BOARD].set_viewport([1200.0, 800.0]);
    s.canvases[super::SHEET].set_viewport([1200.0, 800.0]);
    s.set_view(view);
    s
}

fn first_footprint(s: &State) -> (String, kelvin_engine::kiid::Kiid) {
    let footprint = &s.engine.as_ref().unwrap().design().pcb().footprints[0];
    (footprint.reference().to_owned(), footprint.uuid)
}

#[test]
fn a_selection_mail_reaches_the_frame_and_obeys_the_cross_probing_setting() {
    let mut s = opened(pic_path(), View::Board);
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
    let mut s = opened(pic_path(), View::Board);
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
    let mut s = opened(hierarchy_path(), View::Schematic);
    let component = s.doc.components.iter().find(|component| !component.symbols.is_empty() && component.symbols.iter().all(|symbol| symbol.sheet != s.sheets.as_ref().unwrap().current)).expect("a symbol on another sheet").clone();
    let mut part = format!("$PART: \"{}\"", component.reference);
    s.express_mail(Frame::Schematic, Mail::CrossProbe, &mut part);
    assert_eq!(s.sheets.as_ref().unwrap().current, component.symbols[0].sheet);
    assert!(s.selected.contains(&component.symbols[0].id));

    for complement in ["$REF:", "$VAL:", "$PAD:"] {
        s.set_selection(std::collections::HashSet::new());
        let mut field = format!("$PART: \"{}\" {complement} \"1\"", component.reference.to_lowercase());
        s.express_mail(Frame::Schematic, Mail::CrossProbe, &mut field);
        let selected = if complement == "$PAD:" { s.pin_of(&component.reference, "1").map_or(component.symbols[0].id, |(pin, _)| pin) } else { component.symbols[0].id };
        assert!(s.selected.contains(&selected), "{complement} with the reference in lower case picks the symbol or the pin");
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
    let mut s = opened(pic_path(), View::Board);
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
    let (directory, mut s) = super::dialog_tests::project_copy("save-mail");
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
fn a_save_mail_saves_as_the_frame_that_it_reaches_not_as_the_view_that_shows() {
    let (directory, mut s) = super::dialog_tests::project_copy("save-mail-frame");
    let sheets = ["pic_programmer.kicad_sch", "pic_sockets.kicad_sch"].map(|name| directory.join(name));
    let read = || sheets.iter().map(|sheet| std::fs::read_to_string(sheet).unwrap()).collect::<Vec<_>>();
    let before = read();
    s.set_view(View::Schematic);
    let mut payload = String::new();
    s.express_mail(Frame::Board, Mail::PcbSave, &mut payload);
    assert_eq!(payload, "success");
    assert_eq!(read(), before, "pcbnew's save writes no sheet while the schematic shows");
    s.set_view(View::Board);
    let mut payload = String::new();
    s.express_mail(Frame::Schematic, Mail::SchSave, &mut payload);
    assert_eq!(payload, "success");
    let version = format!("(version {})", kelvin_engine::sch::SEXPR_SCHEMATIC_FILE_VERSION);
    assert!(read().iter().all(|sheet| sheet.contains(&version)), "eeschema's save writes every sheet in the current format while the board shows");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_netlist_mail_answers_the_kicad_netlist_of_the_open_schematic() {
    let mut s = opened(pic_path(), View::Schematic);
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
    let (directory, mut s) = super::dialog_tests::project_copy("update-links");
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

#[test]
fn the_assign_footprints_mail_sets_the_footprint_of_each_named_symbol_and_skips_unknown_references() {
    let (directory, mut s) = super::dialog_tests::project_copy("assign-mail");
    let footprints = |s: &State| {
        let answer = s.engine.as_ref().unwrap().query("footprint.assignments", &serde_json::json!({})).unwrap();
        answer["components"].as_array().unwrap().iter().map(|component| (component["reference"].as_str().unwrap().to_owned(), component["footprint"].as_str().unwrap().to_owned())).collect::<Vec<_>>()
    };
    let before = footprints(&s);
    let (first, second) = (before[0].0.clone(), before[1].0.clone());
    assert!(!before[0].1.is_empty() && !before[1].1.is_empty(), "the demo has footprints to replace");

    let mut payload = format!("(cvpcb_netlist (ref \"{first}\" (fpid \"Resistor_THT:R_Axial_DIN0207_L6.3mm_D2.5mm_P10.16mm_Horizontal\")) (ref \"NOSUCH99\" (fpid \"A:B\")) (ref \"{second}\" (fpid)))");
    s.express_mail(Frame::Schematic, Mail::AssignFootprints, &mut payload);
    let after = footprints(&s);
    assert_eq!(after[0].1, "Resistor_THT:R_Axial_DIN0207_L6.3mm_D2.5mm_P10.16mm_Horizontal");
    assert_eq!(after[1].1, "", "an empty fpid clears the footprint");
    assert_eq!(before[2..], after[2..], "no other symbol changes");

    let mut broken = "(cvpcb_netlist (ref".to_owned();
    s.express_mail(Frame::Schematic, Mail::AssignFootprints, &mut broken);
    let mut wrong_root = format!("(netlist (ref \"{first}\" (fpid \"A:B\")))");
    s.express_mail(Frame::Schematic, Mail::AssignFootprints, &mut wrong_root);
    assert_eq!(footprints(&s), after, "a payload that is not a cvpcb netlist changes nothing");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_get_item_mail_answers_the_reference_of_a_symbol_and_the_friendly_name_of_other_items() {
    use kelvin_engine::sch::items::LineLayer;
    use kelvin_engine::sch::screen::SchItem;
    let mut s = opened(hierarchy_path(), View::Schematic);
    let schematic = s.engine.as_ref().unwrap().design().schematic.clone().unwrap();
    let path = &schematic.hierarchy[0];
    let screen = &schematic.screens[path.screen].screen;
    let mut ask = |s: &mut State, id: kelvin_engine::kiid::Kiid| {
        let mut payload = id.to_string();
        s.express_mail(Frame::Schematic, Mail::SchGetItem, &mut payload);
        payload
    };
    let (mut symbols, mut sheets, mut wires, mut junctions) = (0, 0, 0, 0);
    for item in &screen.items {
        let answer = ask(&mut s, item.uuid());
        match item {
            SchItem::Symbol(symbol) => {
                let reference = symbol.instance(&path.path).expect("an instance for the sheet").reference.clone();
                assert!(answer.starts_with(&reference), "{answer} starts with {reference}");
                symbols += 1;
            }
            SchItem::Sheet(sheet) => {
                assert_eq!(answer, sheet.name());
                sheets += 1;
            }
            SchItem::Line(line) if line.layer == LineLayer::Wire => {
                assert_eq!(answer, "Wire");
                wires += 1;
            }
            SchItem::Junction(_) => {
                assert_eq!(answer, "Junction");
                junctions += 1;
            }
            _ => {}
        }
    }
    assert!(symbols > 0 && sheets > 0 && wires > 0 && junctions > 0, "the demo has every kind: {symbols} {sheets} {wires} {junctions}");
    let unknown = kelvin_engine::kiid::Kiid::parse("11111111-2222-3333-4444-555555555555").unwrap();
    assert_eq!(ask(&mut s, unknown), unknown.to_string(), "an unknown identifier leaves the payload");
}

#[test]
fn the_library_edit_mails_open_the_library_in_the_editor_and_refuse_an_unknown_library() {
    use kelvin_engine::library::LibraryKind;
    let mut s = opened(pic_path(), View::Schematic);
    let libraries = s.engine.as_ref().unwrap().libraries();
    let symbol_row = libraries.chooser_rows(LibraryKind::Symbol).next().expect("a symbol library").clone();
    let footprint_row = libraries.chooser_rows(LibraryKind::Footprint).next().expect("a footprint library").clone();
    let footprint_file = std::fs::read_dir(&footprint_row.path).unwrap().filter_map(Result::ok).map(|entry| entry.path()).find(|path| path.extension().is_some_and(|extension| extension == "kicad_mod")).expect("a footprint file");

    let mut payload = symbol_row.path.to_string_lossy().into_owned();
    s.express_mail(Frame::SymbolEditor, Mail::LibEdit, &mut payload);
    assert_eq!(s.ui.view, View::Symbol, "the symbol editor shows");
    assert!(s.symbol_editor.expanded.contains(&symbol_row.nickname), "the library is open in the tree");
    let selected = format!("{:?}", s.symbol_editor.rows[s.symbol_editor.cursor]);
    assert!(selected.starts_with("Library") && selected.contains(&format!("\"{}\"", symbol_row.nickname)), "the cursor is on the library: {selected}");

    let toasts = s.ui.toasts.len();
    let mut unknown = "C:/no/such/library.kicad_sym".to_owned();
    s.express_mail(Frame::SymbolEditor, Mail::LibEdit, &mut unknown);
    assert_eq!(s.ui.toasts.len(), toasts + 1, "an unknown library is reported");

    let mut payload = footprint_file.to_string_lossy().into_owned();
    s.express_mail(Frame::FootprintEditor, Mail::FpEdit, &mut payload);
    assert_eq!(s.ui.view, View::Footprint, "the footprint editor shows");
    let name = footprint_file.file_stem().unwrap().to_string_lossy();
    assert_eq!(s.footprint_editor.open.as_deref(), Some(format!("{}:{name}", footprint_row.nickname).as_str()));

    s.footprint_editor.expanded.push("NoSuchLibrary".to_owned());
    s.symbol_editor.expanded.push("NoSuchLibrary".to_owned());
    let mut empty = String::new();
    s.express_mail(Frame::FootprintEditor, Mail::ReloadLib, &mut empty);
    s.express_mail(Frame::SymbolEditor, Mail::ReloadLib, &mut empty);
    assert!(!s.footprint_editor.expanded.contains(&"NoSuchLibrary".to_owned()), "a library that the table lost leaves the footprint tree");
    assert!(!s.symbol_editor.expanded.contains(&"NoSuchLibrary".to_owned()), "a library that the table lost leaves the symbol tree");
    assert!(s.footprint_editor.expanded.contains(&footprint_row.nickname), "the other libraries stay open");
}

#[test]
fn a_pad_mail_and_a_p_entry_select_the_pin_and_the_status_line_says_what_was_found() {
    let mut s = opened(hierarchy_path(), View::Schematic);
    let (component, number) = s.doc.components.iter().find_map(|component| s.pin_of(&component.reference, "1").map(|_| (component.clone(), "1"))).expect("a symbol with a pin 1");
    let (pin, sheet) = s.pin_of(&component.reference, number).unwrap();
    let status = |s: &State| s.sheets.as_ref().unwrap().status_text.clone().unwrap();

    let mut probe = format!(r#"$PART: "{}" $PAD: "{number}""#, component.reference);
    s.express_mail(Frame::Schematic, Mail::CrossProbe, &mut probe);
    assert_eq!(s.sheets.as_ref().unwrap().current, sheet);
    assert_eq!(*s.selected, std::iter::once(pin).collect());
    assert_eq!(status(&s), format!("{} pin {number} found", component.reference));

    let mut missing = format!(r#"$PART: "{}" $PAD: "no such pin""#, component.reference);
    s.express_mail(Frame::Schematic, Mail::CrossProbe, &mut missing);
    assert_eq!(status(&s), format!("{} found but pin no such pin not found", component.reference));
    assert!(s.selected.contains(&component.symbols[0].id), "the symbol stays the target when its pin is missing");

    let mut absent = r#"$PART: "ZZ99" $PAD: "1""#.to_owned();
    s.express_mail(Frame::Schematic, Mail::CrossProbe, &mut absent);
    assert_eq!(status(&s), "ZZ99 not found");
    assert!(s.selected.is_empty());

    let mut whole = format!(r#"$PART: "{}""#, component.reference);
    s.express_mail(Frame::Schematic, Mail::CrossProbe, &mut whole);
    assert_eq!(status(&s), format!("{} found", component.reference));

    s.set_selection(std::collections::HashSet::new());
    let mut selection = format!("$SELECT: 0,P{}/{number}", component.reference);
    s.express_mail(Frame::Schematic, Mail::Selection, &mut selection);
    assert_eq!(*s.selected, std::iter::once(pin).collect());
}

#[test]
fn a_selected_symbol_pin_brightens_its_own_drawing_and_not_the_pins_of_the_symbol_around_it() {
    let mut s = opened(hierarchy_path(), View::Schematic);
    let component = s.doc.components.iter().find(|component| s.pin_of(&component.reference, "1").is_some()).expect("a symbol with a pin 1").clone();
    let (pin, sheet) = s.pin_of(&component.reference, "1").unwrap();
    s.go_to_sheet(sheet);
    let sheets = s.sheets.as_ref().unwrap();
    let handles: Vec<_> = sheets.subs.iter().filter(|sub| sub.id == pin).flat_map(|sub| sub.handles.clone()).collect();
    assert!(!handles.is_empty(), "the drawing of the pin is known to the canvas");
    let others: Vec<_> = sheets.subs.iter().filter(|sub| sub.id != pin && sub.kind == "symbol pin").flat_map(|sub| sub.handles.clone()).collect();
    assert!(others.iter().all(|handle| !handles.contains(handle)), "no drawing belongs to two pins");
}

#[test]
fn a_pin_of_another_unit_of_a_multi_unit_symbol_is_not_the_target_of_a_pad_mail() {
    use kelvin_engine::sch::lib_symbol::LibItem;
    use kelvin_engine::sch::screen::SchItem;
    let mut s = opened(hierarchy_path(), View::Schematic);
    let found: Option<(String, String, String, i32, kelvin_engine::kiid::Kiid)> = {
        let schematic = s.engine.as_ref().unwrap().design().schematic();
        schematic.screens.iter().find_map(|loaded| {
            loaded.screen.items.iter().find_map(|item| {
                let SchItem::Symbol(symbol) = item else { return None };
                let lib = loaded.screen.lib_symbols.get(&symbol.sch_symbol_library_name())?;
                let other = lib.items.iter().find_map(|lib_item| match lib_item {
                    LibItem::Pin(pin) if pin.unit > 0 && pin.unit != symbol.unit => Some((pin.number.clone(), pin.unit)),
                    _ => None,
                })?;
                let own = lib.items.iter().find_map(|lib_item| match lib_item {
                    LibItem::Pin(pin) if pin.unit == symbol.unit => Some(pin.number.clone()),
                    _ => None,
                })?;
                let reference = s.doc.components.iter().find(|component| component.symbols.iter().any(|placed| placed.id == symbol.uuid))?.reference.to_string();
                Some((reference, own, other.0, other.1, symbol.uuid))
            })
        })
    };
    let Some((reference, own, other, other_unit, symbol_id)) = found else { panic!("no multi-unit symbol") };
    let component = s.doc.components.iter().find(|component| component.reference == reference).unwrap().clone();
    let holds_other_unit = component.symbols.iter().any(|placed| {
        let schematic = s.engine.as_ref().unwrap().design().schematic();
        schematic.screens.iter().flat_map(|loaded| loaded.screen.items.iter()).any(|item| matches!(item, SchItem::Symbol(symbol) if symbol.uuid == placed.id && symbol.unit == other_unit))
    });
    assert!(s.pin_of(&reference, &own).is_some(), "a pin of the symbol's own unit is found");
    if !holds_other_unit {
        assert!(s.pin_of(&reference, &other).is_none(), "pin {other} of unit {other_unit} is not a pin of the placed unit");
    }
    let _ = symbol_id;
}

#[test]
fn a_select_mail_in_mode_one_moves_the_view_to_the_first_item_and_a_lone_pin_centres_the_view() {
    let in_view = |s: &State, at: [f64; 2]| {
        let canvas = &s.canvases[super::SHEET];
        let [width, height] = canvas.viewport();
        (at[0] - canvas.center[0]).abs() < f64::from(width) / canvas.points_per_nm / 2.0 && (at[1] - canvas.center[1]).abs() < f64::from(height) / canvas.points_per_nm / 2.0
    };
    let mut s = opened(hierarchy_path(), View::Schematic);
    let component = s.doc.components.iter().find(|component| s.pin_of(&component.reference, "1").is_some()).expect("a symbol with a pin 1").clone();
    let (pin, _) = s.pin_of(&component.reference, "1").unwrap();
    s.ui.eeschema.base.params.cross_probing_center_on_items = true;
    s.ui.eeschema.base.params.cross_probing_zoom_to_fit = false;
    let far = [1.0e12, 1.0e12];
    s.go_to_sheet(component.symbols[0].sheet);
    {
        let scale = s.canvases[super::SHEET].points_per_nm;
        s.canvases[super::SHEET].jump_to((far, scale));
    }
    let mut selection = format!("$SELECT: 1,P{}/1", component.reference);
    s.express_mail(Frame::Schematic, Mail::SelectionForce, &mut selection);
    let at = s.focus_position(pin).expect("the pin has a position");
    assert!(in_view(&s, at), "mode 1 moves the view to the pin");

    {
        let scale = s.canvases[super::SHEET].points_per_nm;
        s.canvases[super::SHEET].jump_to((far, scale));
    }
    let mut selection = format!("$SELECT: 0,P{}/1", component.reference);
    s.express_mail(Frame::Schematic, Mail::SelectionForce, &mut selection);
    assert!(in_view(&s, at), "a selection that holds only a pin centres on the pin");
}

#[test]
fn a_cross_probe_in_mode_one_brightens_the_focus_item_until_the_next_focus_and_does_not_dim_the_sheet() {
    let mut s = opened(hierarchy_path(), View::Schematic);
    let component = s.doc.components.iter().find(|component| s.pin_of(&component.reference, "1").is_some()).expect("a symbol with a pin 1").clone();
    let (pin, _) = s.pin_of(&component.reference, "1").unwrap();
    s.ui.eeschema.base.params.cross_probing_center_on_items = true;
    let mut selection = format!("$SELECT: 1,P{}/1", component.reference);
    s.express_mail(Frame::Schematic, Mail::SelectionForce, &mut selection);
    assert_eq!(s.focus_items, vec![pin], "the pin is the focus item");
    let mut selection = format!("$SELECT: 1,F{}", component.reference);
    s.express_mail(Frame::Schematic, Mail::SelectionForce, &mut selection);
    assert_eq!(s.focus_items, vec![component.symbols[0].id], "the next focus item replaces the pin");
    s.set_selection(std::collections::HashSet::new());
    assert!(!s.canvases[super::SHEET].scene.dim_normal, "a brightened item alone dims nothing");
    let mut selection = format!("$SELECT: 0,F{}", component.reference);
    s.express_mail(Frame::Schematic, Mail::SelectionForce, &mut selection);
    assert!(s.focus_items.is_empty(), "a mail without a focus item takes the brightening away");
}
