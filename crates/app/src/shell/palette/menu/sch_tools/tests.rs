use std::path::Path;

use kelvin_engine::sch::screen::Screen;

use super::super::{declared, schematic_menu};
use super::*;

fn symbol(screen: &Screen, power: bool, units: bool) -> Option<Kiid> {
    screen.items.iter().find_map(|item| {
        let SchItem::Symbol(symbol) = item else { return None };
        let lib = screen.lib_symbols.get(&symbol.sch_symbol_library_name())?;
        ((lib.power != PowerKind::Normal) == power && (lib.unit_count >= 2) == units).then_some(symbol.uuid)
    })
}

fn line(screen: &Screen, layer: LineLayer) -> Option<Kiid> {
    screen.items.iter().find_map(|item| matches!(item, SchItem::Line(line) if line.layer == layer).then(|| item.uuid()))
}

fn label(screen: &Screen, kind: LabelKind) -> Option<Kiid> {
    screen.items.iter().find_map(|item| matches!(item, SchItem::Label(label) if label.kind == kind).then(|| item.uuid()))
}

fn junction(screen: &Screen) -> Option<Kiid> {
    screen.items.iter().find_map(|item| matches!(item, SchItem::Junction(_)).then(|| item.uuid()))
}

fn sheet(screen: &Screen) -> Option<Kiid> {
    screen.items.iter().find_map(|item| matches!(item, SchItem::Sheet(sheet) if !sheet.pins.is_empty()).then(|| item.uuid()))
}

fn sheet_pin(screen: &Screen) -> Option<Kiid> {
    screen.items.iter().find_map(|item| match item {
        SchItem::Sheet(sheet) => sheet.pins.first().map(|pin| pin.uuid),
        _ => None,
    })
}

fn pick(s: &mut State, picker: &dyn Fn(&Screen) -> Option<Kiid>) -> Option<Kiid> {
    let count = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy.len();
    for index in 0..count {
        s.go_to_sheet(index);
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        if let Some(id) = picker(s.sheets.as_ref().unwrap().screen(schematic)) {
            return Some(id);
        }
    }
    None
}

fn projects_path() -> [&'static str; 3] {
    [
        crate::test_ref::demo("complex_hierarchy/complex_hierarchy.kicad_pro"),
        crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"),
        crate::test_ref::demo("interf_u/interf_u.kicad_pro"),
    ]
}

const TRANSFORM: &str = "Transform Selection[rotateCCW rotateCW mirrorV mirrorH]";
const ATTRIBUTES: &str = "Attributes[setExcludeFromSimulation setExcludeFromBOM setExcludeFromBoard setExcludeFromPosFiles setDNP]";
const LINE_PLACING: &str = "placeJunction placeLabel placeClassLabel placeGlobalLabel placeHierarchicalLabel breakWire slice assignNetclass findNetInInspector";

fn whole(middle: &str, copy_as_text: bool) -> String {
    let text = if copy_as_text { " copyAsText" } else { "" };
    format!("{middle} - cut copy{text} paste pasteSpecial delete duplicate - selectAll unselectAll - Zoom Grid")
}


#[test]
fn a_polyline_offers_remove_corner_only_with_the_pointer_on_a_corner_and_the_action_removes_that_corner() {
    let shape = Kiid::parse("dddddddd-0000-4000-8000-000000000001").unwrap();
    let directory = crate::test_ref::scratch("corner-menu");
    let path = directory.join("t.kicad_sch");
    std::fs::write(
        &path,
        "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"dddddddd-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols)              (polyline (pts (xy 0 0) (xy 30 0) (xy 30 20) (xy 0 20)) (stroke (width 0) (type default)) (fill (type none)) (uuid \"dddddddd-0000-4000-8000-000000000001\")) (embedded_fonts no))
",
    )
    .unwrap();
    let mut s = State::blank();
    s.install(crate::shell::open::open(&path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.set_selection([shape].into_iter().collect());
    s.canvases[crate::shell::SHEET].jump_to(([150_000.0, 100_000.0], 1.0e-4));
    let names = |s: &State| declared(s, &schematic_menu()).join(" ");
    s.ui.pointer = Some(tools::screen(&s, V2::new(150_000, 100_000)));
    assert!(names(&s).contains("addCorner") && !names(&s).contains("removeCorner"), "pointer between corners: {}", names(&s));
    s.ui.pointer = Some(tools::screen(&s, V2::new(300_000, 200_000)));
    assert!(names(&s).contains("removeCorner"), "pointer on a corner: {}", names(&s));
    s.run_kicad_action("eeschema.PointEditor.removeCorner");
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    let left = s.sheets.as_ref().unwrap().screen(schematic).items.iter().find_map(|item| match item {
        SchItem::Shape(found) if found.uuid == shape => Some(found.points.clone()),
        _ => None,
    });
    assert_eq!(left, Some(vec![V2::new(0, 0), V2::new(300_000, 0), V2::new(0, 200_000)]));
}


#[test]
fn the_symbol_unit_submenu_lists_the_units_of_the_selected_symbol_and_a_pick_changes_the_unit() {
    let mut ran = false;
    for project in projects_path().iter().filter(|project| Path::new(project).is_file()) {
        let mut s = State::blank();
        s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        let Some(id) = pick(&mut s, &|screen| symbol(screen, false, true)) else { continue };
        s.set_selection([id].into_iter().collect());
        let rows = unit_rows(&s);
        let (_, symbol, lib) = selected_placed_symbol(&s).unwrap();
        let unit = symbol.unit;
        let Some(Row::Item { label, .. }) = rows.iter().find(|row| matches!(row, Row::Item { checked: Some(true), .. })) else { panic!("the current unit is checked in {project}: {rows:?}") };
        assert_eq!(label.chars().next(), Some(char::from(b'A' + (unit - 1) as u8)), "units are named by their letter: {label}");
        assert!(label.ends_with("(already placed)"), "the symbol holds its own unit, as in KiCad");
        assert_eq!(rows.iter().filter(|row| matches!(row, Row::Item { pick: Pick::SymbolUnit(..), .. })).count() as i32, lib.unit_count);
        let target = (1..=lib.unit_count).find(|candidate| *candidate != unit).unwrap();
        super::super::pick(&mut s, &Pick::SymbolUnit(id, target), &mut rune::Tx::default());
        if s.confirm.is_open() {
            crate::shell::confirm::answer(&mut s, crate::shell::confirm::Reply::No);
        }
        let (_, symbol, _) = selected_placed_symbol(&s).unwrap();
        assert_eq!(symbol.unit, target, "the pick changes the unit of the symbol in {project}");
        ran = true;
        break;
    }
    assert!(ran);
}

fn placed_units(s: &State, reference: &str) -> Vec<i32> {
    let design = s.engine.as_ref().unwrap().design();
    let path = design.schematic.as_ref().unwrap().hierarchy[0].path.clone();
    let mut units: Vec<i32> = design
        .documents()
        .into_iter()
        .filter(|doc| matches!(doc, kelvin_engine::core::DocId::Screen(_)))
        .flat_map(|doc| design.screen(doc).items.iter())
        .filter_map(|item| match item {
            SchItem::Symbol(symbol) if kelvin_engine::sch::annotate::symbol_ref(symbol, &path) == reference => Some(symbol.unit),
            _ => None,
        })
        .collect();
    units.sort();
    units
}

fn unit_held_elsewhere(s: &mut State) -> Option<(Kiid, i32, String)> {
    let count = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy.len();
    for index in 0..count {
        s.go_to_sheet(index);
        let design = s.engine.as_ref().unwrap().design();
        let screen = s.sheets.as_ref().unwrap().screen(design.schematic.as_ref().unwrap());
        for item in &screen.items {
            let SchItem::Symbol(symbol) = item else { continue };
            let Some(lib) = screen.lib_symbols.get(&symbol.sch_symbol_library_name()) else { continue };
            for unit in (1..=lib.unit_count).filter(|unit| *unit != symbol.unit) {
                if let Some(sheet) = kelvin_engine::core::sch_symbol::sheet_of_other_unit(design, symbol.uuid, unit) {
                    return Some((symbol.uuid, unit, sheet));
                }
            }
        }
    }
    None
}

#[test]
fn choosing_a_unit_that_is_placed_already_asks_to_swap_or_duplicate_and_the_answer_decides_the_other_unit() {
    let mut ran = false;
    for project in projects_path().iter().filter(|project| Path::new(project).is_file()) {
        let mut s = open(project);
        let Some((id, target, sheet)) = unit_held_elsewhere(&mut s) else { continue };
        let reference = |s: &State| {
            let design = s.engine.as_ref().unwrap().design();
            let path = design.schematic.as_ref().unwrap().hierarchy[0].path.clone();
            let (_, symbol, _) = (|| {
                let screen = s.sheets.as_ref()?.screen(design.schematic.as_ref()?);
                screen.items.iter().find_map(|item| match item {
                    SchItem::Symbol(symbol) if symbol.uuid == id => Some((id, symbol, ())),
                    _ => None,
                })
            })()
            .unwrap();
            kelvin_engine::sch::annotate::symbol_ref(symbol, &path)
        };
        let reference = reference(&s);
        let before = placed_units(&s, &reference);
        s.set_selection([id].into_iter().collect());
        super::select_unit(&mut s, id, target);
        assert!(s.confirm.is_open(), "{project}: unit {target} is held on sheet {sheet}");
        assert_eq!(placed_units(&s, &reference), before, "nothing changes before the answer");
        crate::shell::confirm::answer(&mut s, crate::shell::confirm::Reply::Cancel);
        assert_eq!(placed_units(&s, &reference), before, "Cancel changes nothing");
        super::select_unit(&mut s, id, target);
        crate::shell::confirm::answer(&mut s, crate::shell::confirm::Reply::Yes);
        assert_eq!(placed_units(&s, &reference), before, "Swap keeps each unit placed once");
        let (_, symbol, _) = selected_placed_symbol(&s).unwrap();
        assert_eq!(symbol.unit, target);
        let mut s = open(project);
        let (id, target, _) = unit_held_elsewhere(&mut s).unwrap();
        s.set_selection([id].into_iter().collect());
        super::select_unit(&mut s, id, target);
        crate::shell::confirm::answer(&mut s, crate::shell::confirm::Reply::No);
        let after = placed_units(&s, &reference);
        assert_eq!(after.iter().filter(|unit| **unit == target).count(), 2, "Duplicate puts the unit on two symbols: {after:?}");
        ran = true;
        break;
    }
    assert!(ran, "no sample project holds a unit twice");
}


fn symbol_with_pins(screen: &Screen, count: usize) -> Option<(Kiid, Vec<Kiid>)> {
    screen.items.iter().find_map(|item| {
        let SchItem::Symbol(symbol) = item else { return None };
        let lib = screen.lib_symbols.get(&symbol.sch_symbol_library_name())?;
        let placed = kelvin_engine::sch::wires::symbol_pins(symbol, Some(lib));
        (lib.power == PowerKind::Normal && placed.len() >= count).then(|| (symbol.uuid, placed.iter().take(count).map(|pin| pin.uuid).collect()))
    })
}

fn open(project: &str) -> State {
    let mut s = State::blank();
    s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s
}


#[test]
fn the_swap_pins_action_exchanges_the_positions_of_two_selected_pins_only_with_the_preference_on_and_swap_pin_labels_reports_a_pin_without_a_label() {
    use crate::shell::keymap::Action;
    let positions = |s: &State, symbol: Kiid, pins: &[Kiid]| -> Vec<V2> {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        let SchItem::Symbol(symbol) = screen.items.iter().find(|item| item.uuid() == symbol).unwrap() else { unreachable!() };
        let lib = screen.lib_symbols.get(&symbol.sch_symbol_library_name());
        let placed = kelvin_engine::sch::wires::symbol_pins(symbol, lib);
        pins.iter().map(|id| placed.iter().find(|pin| pin.uuid == *id).unwrap().position).collect()
    };
    let mut ran = false;
    for project in projects_path().iter().filter(|project| Path::new(project).is_file()) {
        let mut s = open(project);
        let count = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy.len();
        let Some((symbol, pins)) = (0..count).find_map(|index| {
            s.go_to_sheet(index);
            let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
            symbol_with_pins(s.sheets.as_ref().unwrap().screen(schematic), 2)
        }) else { continue };
        let before = positions(&s, symbol, &pins);
        s.set_selection(pins.iter().copied().collect());
        s.run(Action::Command("eeschema.InteractiveEdit.swapPins"));
        assert_eq!(positions(&s, symbol, &pins), before, "nothing moves while the preference is off in {project}");
        s.ui.eeschema.input_allow_unconstrained_pin_swaps = true;
        s.run(Action::Command("eeschema.InteractiveEdit.swapPins"));
        let after = positions(&s, symbol, &pins);
        if before[0] == before[1] {
            continue;
        }
        assert_eq!(after, vec![before[1], before[0]], "the two pins exchange their positions in {project}: {:?}", s.ui.toasts.last());
        s.set_selection(pins.iter().copied().collect());
        s.run(Action::Command("eeschema.InteractiveEdit.swapPinLabels"));
        assert!(s.ui.toasts.last().is_some_and(|toast| toast.title == "Not done"), "pins without labels are refused: {:?}", s.ui.toasts.last());
        ran = true;
        break;
    }
    assert!(ran);
}
