use std::path::PathBuf;

use kelvin_engine::core::Engine;
use kelvin_engine::core::setup::read_page;
use kelvin_engine::project::project_file::ProjectFile;
use kelvin_engine::sch::erc::settings::DEFAULT_PIN_MAP;
use kelvin_engine::libeval::units::EdaUnits;
use rune::TextEdit;
use serde_json::{Value, json};

use super::{Body, Kind, Page, buses, constraints, field_names, layout, pin_map};

fn project(name: &str) -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var("KELVIN_KICAD_REF").unwrap_or_else(|_| "D:/kelvin/ref/kicad".into()));
    let path = root.join("demos").join(name).join(format!("{name}.kicad_pro"));
    path.is_file().then_some(path)
}

fn pages(engine: &Engine, kind: Kind, units: EdaUnits) -> Vec<Page> {
    layout(kind)
        .into_iter()
        .map(|page| {
            let value = super::page_value(engine, kind, page.2);
            Page::new(kind, page, &value, units)
        })
        .collect()
}

fn index(pages: &[Page], title: &str) -> usize {
    pages.iter().position(|page| page.title == title).unwrap()
}

#[test]
fn a_typed_paste_clearance_splits_into_offset_and_ratio() {
    let Some(path) = project("pic_programmer") else { return crate::test_skip::skipped() };
    let engine = Engine::open(&path).unwrap();
    let mut pages = pages(&engine, Kind::Board, EdaUnits::Mm);
    let at = index(&pages, "Solder Mask/Paste");
    let Body::MaskPaste(draft) = &mut pages[at].body else { panic!() };
    draft.paste.edit = TextEdit::new("-0.1mm - 5%");
    let call = pages[at].call(EdaUnits::Mm).unwrap().unwrap();
    assert_eq!(
        (call.command.as_str(), call.args),
        ("mask_paste.set", json!({ "solder_paste_margin": -100_000, "solder_paste_margin_ratio": -0.05 }))
    );
}

#[test]
fn the_defaults_page_sends_only_the_default_zone_properties_that_changed() {
    let Some(path) = project("pic_programmer") else { return crate::test_skip::skipped() };
    let engine = Engine::open(&path).unwrap();
    let mut pages = pages(&engine, Kind::Board, EdaUnits::Mm);
    let at = index(&pages, "Defaults");
    let Body::Defaults(draft) = &mut pages[at].body else { panic!() };
    draft.zones.set_for_test("0.3 mm", "45", true);
    let call = pages[at].call(EdaUnits::Mm).unwrap().unwrap();
    assert_eq!(
        (call.command.as_str(), call.args),
        ("board_defaults.set", json!({ "zone_min_clearance": 300_000, "zone_hatch_orientation": 45.0, "zone_fill_mode": 1 }))
    );
}

#[test]
fn ok_on_pages_that_nobody_touched_sends_no_command() {
    for name in ["pic_programmer", "video", "complex_hierarchy"] {
        let Some(path) = project(name) else { return crate::test_skip::skipped() };
        let engine = Engine::open(&path).unwrap();
        for kind in [Kind::Board, Kind::Schematic] {
            for units in [EdaUnits::Mm, EdaUnits::Mils] {
                for page in pages(&engine, kind, units) {
                    let call = page.call(units).unwrap();
                    assert!(call.is_none(), "{name} {kind:?} {units:?} {}: {call:?}", page.title);
                }
            }
        }
    }
}

#[test]
fn a_typed_constraint_sends_only_that_field_through_the_evaluator() {
    let Some(path) = project("pic_programmer") else { return crate::test_skip::skipped() };
    let engine = Engine::open(&path).unwrap();
    let mut pages = pages(&engine, Kind::Board, EdaUnits::Mm);
    let at = index(&pages, "Constraints");
    let Body::Constraints(draft) = &mut pages[at].body else { panic!() };
    let Some(constraints::Field::Length(clearance)) = draft.fields.get_mut(constraints::index_of("rules.min_clearance")) else { panic!() };
    clearance.edit = TextEdit::new("0.1 + 0.1");
    let call = pages[at].call(EdaUnits::Mm).unwrap().unwrap();
    assert_eq!((call.command.as_str(), call.args), ("constraints.set", json!({ "min_clearance": 200_000 })));
}

#[test]
fn a_page_error_names_the_field_with_kicads_message() {
    let Some(path) = project("pic_programmer") else { return crate::test_skip::skipped() };
    let engine = Engine::open(&path).unwrap();
    let mut pages = pages(&engine, Kind::Board, EdaUnits::Mm);
    let at = index(&pages, "Constraints");
    let Body::Constraints(draft) = &mut pages[at].body else { panic!() };
    let Some(constraints::Field::Length(drill)) = draft.fields.get_mut(constraints::index_of("rules.min_through_hole_diameter")) else { panic!() };
    drill.edit = TextEdit::new("0.01");
    let error = pages[at].call(EdaUnits::Mm).unwrap_err();
    assert_eq!(error, ("min_through_hole_diameter".to_owned(), "Minimum drill size must be at least 0.0508 mm.".to_owned()));
    let at = index(&pages, "Net Classes");
    let Body::NetClasses(draft) = &mut pages[at].body else { panic!() };
    draft.classes[0].name = TextEdit::new("default");
    let error = pages[at].call(EdaUnits::Mm).unwrap_err();
    assert_eq!(error, ("classes[1].name".to_owned(), "Netclass name already in use.".to_owned()));
}

#[test]
fn a_formatting_import_takes_kicads_fields_and_swaps_the_format() {
    let Some(path) = project("pic_programmer") else { return crate::test_skip::skipped() };
    let engine = Engine::open(&path).unwrap();
    let mut pages = pages(&engine, Kind::Schematic, EdaUnits::Mils);
    let at = index(&pages, "Formatting");
    let mut other = engine.query("setup", &json!({ "page": "schematic_formatting" })).unwrap();
    other["default_text_size"] = json!(15_240);
    other["junction_size_choice"] = json!(5);
    other["overbar_offset_ratio"] = json!(2.0);
    let Body::SchFormatting(draft) = &mut pages[at].body else { panic!() };
    draft.import(&other);
    let call = pages[at].call(EdaUnits::Mils).unwrap().unwrap();
    assert_eq!(
        (call.command.as_str(), call.args),
        ("schematic_formatting.set", json!({ "default_text_size": 15_240, "intersheets_ref_short": true }))
    );
}

#[test]
fn ok_asks_about_a_template_name_with_white_space_at_an_end() {
    let names = |list: &[&str]| field_names::Draft::load(&json!({ "templates": list.iter().map(|name| json!({ "name": name })).collect::<Vec<_>>() }));
    assert!(names(&["MPN", "Supplier Link "]).ask());
    assert!(names(&["\tMPN"]).ask());
    assert!(!names(&["MPN", "", "Supplier Link"]).ask());
}

#[test]
fn a_pin_map_press_cycles_the_cell_and_its_mirror_and_reset_gives_kicads_map() {
    let Some(path) = project("pic_programmer") else { return crate::test_skip::skipped() };
    let engine = Engine::open(&path).unwrap();
    let mut pages = pages(&engine, Kind::Schematic, EdaUnits::Mils);
    let at = index(&pages, "Pin Conflicts Map");
    let Body::PinMap(draft) = &mut pages[at].body else { panic!() };
    draft.cycle(3, 1);
    let cell = |draft: &pin_map::Draft, a: usize, b: usize| draft.args()["pin_map"][a][b].clone();
    assert_eq!((cell(draft, 3, 1), cell(draft, 1, 3)), (json!(2), json!(2)), "a warning becomes an error");
    draft.cycle(3, 1);
    assert_eq!((cell(draft, 3, 1), cell(draft, 1, 3)), (json!(0), json!(0)), "an error becomes no error");
    let call = pages[at].call(EdaUnits::Mils).unwrap().unwrap();
    assert_eq!(call.command, "pin_map.set");
    let defaults = ProjectFile::parse("{}").unwrap();
    let reset = pin_map::Draft::load(&read_page("pin_map", &defaults, None).unwrap());
    let kicad: Vec<Vec<u8>> = DEFAULT_PIN_MAP.iter().map(|row| row.iter().map(|&e| e as u8).collect()).collect();
    assert_eq!(reset.args()["pin_map"], json!(kicad));
}

#[test]
fn bus_aliases_send_the_member_cells_and_a_repeated_name_names_the_later_row() {
    let page = |aliases: Value| buses::Draft::load(&json!({ "aliases": aliases })).args();
    let sent = page(json!([{ "name": "DATA", "members": ["D0 D1", "D2"] }])).unwrap();
    assert_eq!(sent, json!({ "aliases": [{ "name": "DATA", "members": ["D0 D1", "D2"] }] }));
    let repeated = page(json!([{ "name": "DATA", "members": [] }, { "name": "", "members": [] }, { "name": "DATA", "members": [] }]));
    assert_eq!(repeated.unwrap_err(), ("aliases[2].name".to_owned(), "Alias name 'DATA' already in use.".to_owned()));
}

#[test]
fn the_custom_rules_page_opens_the_syntax_help_window_of_the_drc_rules() {
    let mut s = crate::shell::State::blank();
    super::rules::syntax_help(&mut s);
    let help = s.syntax_help.as_ref().expect("the window opens");
    assert_eq!(help.document.title(), "Syntax Help");
    assert!(matches!(help.document, crate::syntax_help::Document::DrcRules));
}

#[test]
fn the_embedded_files_page_sends_the_embed_fonts_flag_of_the_file_kind_only_when_it_changed() {
    let Some(path) = project("complex_hierarchy") else { return crate::test_skip::skipped() };
    let mut engine = Engine::open(&path).unwrap();
    for (kind, command) in [(Kind::Schematic, "sch.set_embedded_fonts"), (Kind::Board, "board.set_embedded_fonts")] {
        let mut pages = pages(&engine, kind, EdaUnits::Mm);
        let at = index(&pages, "Embedded Files");
        assert_eq!(pages[at].group, if kind == Kind::Board { "Board Data" } else { "Schematic Data" }, "KiCad files the page under Board Data and Schematic Data");
        assert!(pages[at].call(EdaUnits::Mm).unwrap().is_none());
        pages[at].body = Body::Embedded(super::embedded::Draft::load(&json!({ "embed": true })));
        let call = pages[at].call(EdaUnits::Mm).unwrap().unwrap();
        assert_eq!((call.command.as_str(), call.args.clone()), (command, json!({ "embed": true })));
        engine.apply_batch(&[call]).unwrap();
        assert_eq!(super::embedded::value(&engine, kind), json!({ "embed": true }));
    }
}

#[test]
fn the_embedded_files_page_stages_the_files_and_the_setup_ok_applies_them_and_cancel_applies_nothing() {
    use crate::embedded_files::{Target, files_of};
    let Some((directory, mut s)) = crate::shell::plot_board_tests::board_copy("setup-embedded") else { return crate::test_skip::skipped() };
    let file = directory.join("setup-note.txt");
    std::fs::write(&file, "embedded by the setup page").unwrap();
    let held = |s: &crate::shell::State| files_of(s.engine.as_ref().unwrap(), &Target::Board).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
    let before = held(&s);
    assert!(!before.contains(&"setup-note.txt".to_owned()));

    s.open_setup(Kind::Board);
    let page = super::dialog(&mut s).page_index("Embedded Files");
    super::dialog(&mut s).current = page;
    s.setup_embedded_add(Kind::Board, &file);
    assert_eq!(held(&s), before, "the file waits in the page until OK");
    assert!(super::embedded::draft_files(&s, Kind::Board).iter().any(|(name, _)| name == "setup-note.txt"), "the list of the page shows the staged file");
    s.setup = None;
    assert_eq!(held(&s), before, "Cancel embeds nothing");

    s.open_setup(Kind::Board);
    let page = super::dialog(&mut s).page_index("Embedded Files");
    super::dialog(&mut s).current = page;
    s.setup_embedded_add(Kind::Board, &file);
    s.apply_setup();
    assert!(s.setup.is_none(), "OK closes the dialog");
    assert!(held(&s).contains(&"setup-note.txt".to_owned()), "OK embeds the file: {:?}", held(&s));

    s.open_setup(Kind::Board);
    let page = super::dialog(&mut s).page_index("Embedded Files");
    super::dialog(&mut s).current = page;
    super::embedded::select(&mut s, "setup-note.txt");
    super::embedded::remove_file(&mut s);
    assert!(held(&s).contains(&"setup-note.txt".to_owned()), "Remove waits for OK too");
    s.apply_setup();
    assert!(!held(&s).contains(&"setup-note.txt".to_owned()), "OK removes the file");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn disabling_a_layer_that_holds_items_lists_them_in_a_warning_and_ok_deletes_them_and_cancel_keeps_them() {
    use crate::shell::confirm::{self, Reply};
    use kelvin_engine::pcb::layer::PcbLayerId;
    let Some((directory, mut s)) = crate::shell::plot_board_tests::board_copy("setup-removed-layer") else { return crate::test_skip::skipped() };
    let items_on = |s: &crate::shell::State, layer: PcbLayerId| {
        let board = s.engine.as_ref().unwrap().design().pcb();
        board.drawings.iter().filter(|drawing| drawing.layer_set().contains(layer)).count() + board.zones.iter().filter(|zone| zone.layers.contains(layer)).count()
    };
    for (start, end) in [([1_000_000, 1_000_000], [9_000_000, 1_000_000]), ([1_000_000, 2_000_000], [9_000_000, 2_000_000])] {
        s.engine_apply(kelvin_engine::core::Call { command: "board.add_line".into(), args: json!({ "layer": "Dwgs.User", "start": start, "end": end }) }).expect("the line is added");
    }
    s.engine_apply(kelvin_engine::core::Call { command: "board.add_text".into(), args: json!({ "layer": "Dwgs.User", "at": [5_000_000, 5_000_000], "text": "note" }) }).expect("the text is added");
    let layer = kelvin_engine::pcb::layer::DWGS_USER;
    let before = items_on(&s, layer);
    assert_eq!(before, 3);

    s.open_setup(Kind::Board);
    let page = super::dialog(&mut s).page_index("Board Editor Layers");
    super::dialog(&mut s).current = page;
    let Body::Layers(draft) = &mut super::dialog(&mut s).pages[page].body else { panic!("the layers page") };
    draft.set_enabled(&layer.name(), false);
    s.apply_setup();
    assert!(s.setup.is_some() && s.confirm.is_open(), "OK on a layer with items asks first");
    assert_eq!(items_on(&s, layer), before, "nothing is deleted before the answer");
    confirm::toggle_details(&mut s);
    confirm::select_list(&mut s, 2);
    assert_eq!(s.selected.len(), 1, "a click on a listed item selects it on the canvas");

    confirm::answer(&mut s, Reply::Cancel);
    assert!(s.setup.is_some() && !s.confirm.is_open());
    assert_eq!(items_on(&s, layer), before, "Cancel keeps the items");
    assert!(s.engine.as_ref().unwrap().design().pcb().enabled_layers.contains(layer));

    s.apply_setup();
    assert!(s.confirm.is_open());
    confirm::answer(&mut s, Reply::Ok);
    assert!(s.setup.is_none(), "OK in the warning closes the setup dialog");
    assert_eq!(items_on(&s, layer), 0, "OK deletes the items of the removed layer");
    assert!(!s.engine.as_ref().unwrap().design().pcb().enabled_layers.contains(layer));
    let _ = std::fs::remove_dir_all(&directory);
}
