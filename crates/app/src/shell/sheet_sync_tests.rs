use std::path::Path;

use kelvin_engine::core::Call;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::sch::label::LabelKind;
use kelvin_engine::sch::screen::SchItem;
use serde_json::json;

use super::keymap::Action;
use super::sheet_sync::{self, Change};
use super::{State, View};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn with_sheet() -> Option<(State, Kiid)> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    let document = s.sheets.as_ref().map(|_| ()).and_then(|()| {
        let engine = s.engine.as_ref()?;
        let design = engine.design();
        let current = design.schematic().hierarchy.first()?.screen;
        Some(design.schematic().screens[current].file.file_name()?.to_string_lossy().into_owned())
    })?;
    s.engine_call(Call {
        command: "sheet.add".into(),
        args: json!({ "document": document, "name": "Power", "file": "power.kicad_sch", "at": [12_700_000, 12_700_000], "size": [25_400_000, 25_400_000] }),
    });
    let sheet = sheet_id(&s)?;
    Some((s, sheet))
}

fn sheet_id(s: &State) -> Option<Kiid> {
    let design = s.engine.as_ref()?.design();
    design.schematic().screens.iter().flat_map(|loaded| loaded.screen.items.iter()).find_map(|item| match item {
        SchItem::Sheet(sheet) if sheet.name() == "Power" => Some(sheet.uuid),
        _ => None,
    })
}

fn add_label(s: &mut State, text: &str, shape: &str, y: i64) {
    s.engine_call(Call {
        command: "label.add".into(),
        args: json!({ "document": "power.kicad_sch", "kind": "hierarchical_label", "text": text, "at": [2_540_000, y], "shape": shape }),
    });
}

fn add_pin(s: &mut State, sheet: Kiid, text: &str, shape: &str) {
    s.engine_call(Call { command: "sheet_pin.add".into(), args: json!({ "sheet": sheet.to_string(), "name": text, "side": "left", "shape": shape }) });
}

fn pins(s: &State) -> Vec<(String, &'static str)> {
    let design = s.engine.as_ref().unwrap().design();
    design
        .schematic()
        .screens
        .iter()
        .flat_map(|loaded| loaded.screen.items.iter())
        .find_map(|item| match item {
            SchItem::Sheet(sheet) if sheet.name() == "Power" => {
                Some(sheet.pins.iter().map(|pin| (pin.text.text.clone(), if pin.side == kelvin_engine::sch::sheet::SheetSide::Right { "right" } else { "left" })).collect())
            }
            _ => None,
        })
        .unwrap()
}

fn label_texts(s: &State) -> Vec<String> {
    let design = s.engine.as_ref().unwrap().design();
    design
        .schematic()
        .screens
        .iter()
        .filter(|loaded| loaded.file.ends_with("power.kicad_sch"))
        .flat_map(|loaded| loaded.screen.items.iter())
        .filter_map(|item| match item {
            SchItem::Label(label) if label.kind == LabelKind::Hierarchical => Some(label.text.text.clone()),
            _ => None,
        })
        .collect()
}

fn page(s: &State) -> &sheet_sync::Page {
    let dialog = s.sheet_sync.as_ref().expect("the dialog is open");
    &dialog.pages[dialog.page]
}

#[test]
fn the_sync_dialog_lists_the_labels_and_the_pins_without_a_partner_and_its_buttons_change_the_design_at_once() {
    let Some((mut s, sheet)) = with_sheet() else { return crate::test_skip::skipped() };
    add_label(&mut s, "CLK", "input", 2_540_000);
    add_label(&mut s, "DATA", "output", 5_080_000);
    add_pin(&mut s, sheet, "STALE", "input");

    s.run(Action::SyncSheetPins);
    assert!(s.sheet_sync.is_none(), "no sheet is selected: the dialog does not open");
    s.set_selection(std::iter::once(sheet).collect());
    s.run(Action::SyncSheetPins);
    let texts = |entries: &[sheet_sync::Entry]| entries.iter().map(|entry| entry.text.clone()).collect::<Vec<_>>();
    assert_eq!((texts(&page(&s).labels), texts(&page(&s).pins)), (vec!["CLK".to_owned(), "DATA".to_owned()], vec!["STALE".to_owned()]));
    assert_eq!(page(&s).matched.len(), 0);

    sheet_sync::apply(&mut s, Change::AddSheetPins);
    assert_eq!(pins(&s).len(), 1, "nothing is chosen: nothing changes");
    sheet_sync::toggle_label(&mut s, 0);
    sheet_sync::toggle_label(&mut s, 1);
    sheet_sync::apply(&mut s, Change::AddSheetPins);
    assert_eq!(pins(&s).len(), 1, "the pins wait for the clicks of the placement tool");
    sheet_sync::end_placement(&mut s);
    s.tools.active = None;
    add_pin(&mut s, sheet, "CLK", "input");
    add_pin(&mut s, sheet, "DATA", "output");
    sheet_sync::open(&mut s, &[sheet]);
    assert_eq!((page(&s).labels.len(), page(&s).pins.len(), page(&s).matched.len()), (0, 1, 2));

    sheet_sync::toggle_pin(&mut s, 0);
    sheet_sync::apply(&mut s, Change::DeletePins);
    assert_eq!(pins(&s).len(), 2);
    assert!(page(&s).pins.is_empty());

    add_pin(&mut s, sheet, "OUT", "output");
    sheet_sync::open(&mut s, &[sheet]);
    sheet_sync::toggle_pin(&mut s, 0);
    sheet_sync::apply(&mut s, Change::AddLabels);
    assert!(!label_texts(&s).contains(&"OUT".to_owned()), "the labels wait for the clicks of the placement tool");
    sheet_sync::end_placement(&mut s);
    s.tools.active = None;
    add_label(&mut s, "OUT", "output", 10_160_000);
    sheet_sync::open(&mut s, &[sheet]);
    assert_eq!((page(&s).labels.len(), page(&s).pins.len(), page(&s).matched.len()), (0, 0, 3));

    add_label(&mut s, "EXTRA", "input", 12_700_000);
    add_pin(&mut s, sheet, "OTHER", "bidirectional");
    sheet_sync::open(&mut s, &[sheet]);
    sheet_sync::toggle_label(&mut s, 0);
    sheet_sync::toggle_pin(&mut s, 0);
    sheet_sync::apply(&mut s, Change::UsePinAsTemplate);
    assert!(label_texts(&s).contains(&"OTHER".to_owned()) && !label_texts(&s).contains(&"EXTRA".to_owned()), "the label takes the text of the pin");
    assert_eq!(page(&s).matched.len(), 4);

    add_label(&mut s, "LOOSE", "input", 15_240_000);
    sheet_sync::open(&mut s, &[sheet]);
    sheet_sync::toggle_label(&mut s, 0);
    sheet_sync::apply(&mut s, Change::DeleteLabels);
    assert!(!label_texts(&s).contains(&"LOOSE".to_owned()));
    sheet_sync::close(&mut s);
    assert!(s.sheet_sync.is_none());
}

#[test]
fn breaking_an_association_moves_the_pair_back_to_the_two_lists_and_a_template_pairs_them_again() {
    let Some((mut s, sheet)) = with_sheet() else { return crate::test_skip::skipped() };
    add_label(&mut s, "CLK", "input", 2_540_000);
    add_label(&mut s, "DATA", "output", 5_080_000);
    add_pin(&mut s, sheet, "CLK", "input");
    add_pin(&mut s, sheet, "DATA", "output");
    s.set_selection(std::iter::once(sheet).collect());
    s.run(Action::SyncSheetPins);
    let texts = |entries: &[sheet_sync::Entry]| entries.iter().map(|entry| entry.text.clone()).collect::<Vec<_>>();
    assert_eq!((page(&s).labels.len(), page(&s).pins.len(), page(&s).matched.len()), (0, 0, 2));

    sheet_sync::apply(&mut s, Change::BreakPairs);
    assert_eq!(page(&s).matched.len(), 2, "no pair is chosen: nothing changes");
    sheet_sync::toggle_pair(&mut s, 1);
    sheet_sync::apply(&mut s, Change::BreakPairs);
    assert_eq!((texts(&page(&s).labels), texts(&page(&s).pins), page(&s).matched.len()), (vec!["DATA".to_owned()], vec!["DATA".to_owned()], 1));
    assert!(page(&s).pairs_on.is_empty());
    assert_eq!(pins(&s).len(), 2, "the design does not change");

    sheet_sync::toggle_label(&mut s, 0);
    sheet_sync::toggle_pin(&mut s, 0);
    sheet_sync::apply(&mut s, Change::UseLabelAsTemplate);
    assert_eq!((page(&s).labels.len(), page(&s).pins.len(), page(&s).matched.len()), (0, 0, 2), "the pair is a pair again");
}

#[test]
fn the_sync_all_action_opens_a_page_for_each_sheet_of_the_schematic_and_a_page_names_its_file() {
    let Some((mut s, sheet)) = with_sheet() else { return crate::test_skip::skipped() };
    add_label(&mut s, "CLK", "input", 2_540_000);
    s.run(Action::SyncAllSheetsPins);
    let dialog = s.sheet_sync.as_ref().expect("the dialog opens");
    let power = dialog.pages.iter().find(|page| page.sheet == sheet).expect("the new sheet has a page");
    assert_eq!((power.name.as_str(), power.file.as_str()), ("Power", "power.kicad_sch"));
    assert!(dialog.pages.len() >= 1);
}

#[test]
fn a_sheet_has_undefined_pins_until_each_pin_has_a_hierarchical_label_of_the_same_text() {
    let Some((mut s, sheet)) = with_sheet() else { return crate::test_skip::skipped() };
    let undefined = |s: &State| {
        let design = s.engine.as_ref().unwrap().design();
        super::sheets::sheet_has_undefined_pins(design.schematic(), s.sheets.as_ref().unwrap(), sheet)
    };
    assert!(!undefined(&s), "a sheet without pins has none undefined");
    add_pin(&mut s, sheet, "CLK", "input");
    assert!(undefined(&s));
    add_label(&mut s, "clk", "input", 2_540_000);
    assert!(undefined(&s), "the comparison is case sensitive");
    add_label(&mut s, "CLK", "input", 5_080_000);
    assert!(!undefined(&s));
}
