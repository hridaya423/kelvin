use std::path::Path;

use kelvin_engine::geom::V2;
use kelvin_engine::pcb::track::BoardTrack;

use super::keymap::Action;
use super::tools::{self, Active};
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

#[test]
fn the_click_and_double_click_actions_select_at_the_cursor_and_open_the_inspector_and_a_running_tool_keeps_them() {
    if !Path::new(PIC).is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.canvases[super::BOARD].set_viewport([1200.0, 800.0]);
    s.set_view(View::Board);
    let at = s.engine.as_ref().unwrap().design().pcb().tracks.iter().find_map(|track| match track {
        BoardTrack::Track(track) => Some(V2::new((track.start.x + track.end.x) / 2, (track.start.y + track.end.y) / 2)),
        _ => None,
    }).expect("the board has a track");
    s.canvases[super::BOARD].jump_to(([f64::from(at.x), f64::from(at.y)], 2e-5));
    s.ui.pointer = Some(tools::screen(&s, at));
    s.ui.inspector_open = false;

    s.run(Action::CursorClick);
    assert!(!s.selected.is_empty(), "the click selects the item at the cursor");
    assert!(!s.ui.inspector_open);
    s.run(Action::CursorDblClick);
    assert!(s.ui.inspector_open, "the double click opens the properties of the selection");

    s.set_selection(Default::default());
    s.tools.active = Some(Active::Delete);
    s.run(Action::CursorClick);
    assert!(s.selected.is_empty(), "a running tool owns the click");
}

fn click_tracks_with_the_delete_tool(s: &mut State) -> (usize, usize) {
    let design = s.engine.as_ref().unwrap().design();
    let midpoints: Vec<V2> = design.pcb().tracks.iter().filter_map(|track| match track {
        BoardTrack::Track(track) => Some(V2::new((track.start.x + track.end.x) / 2, (track.start.y + track.end.y) / 2)),
        _ => None,
    }).take(40).collect();
    let count = |s: &State| s.engine.as_ref().unwrap().design().pcb().tracks.len();
    let before = count(s);
    s.tools.active = Some(Active::Delete);
    for at in midpoints {
        s.canvases[super::BOARD].jump_to(([f64::from(at.x), f64::from(at.y)], 2e-5));
        s.ui.pointer = Some(tools::screen(s, at));
        s.run(Action::CursorClick);
        if count(s) < before {
            break;
        }
    }
    (before, count(s))
}

#[test]
fn the_click_action_gives_a_running_tool_a_press_and_a_release_at_the_cursor_also_before_the_canvas_took_a_press() {
    if !Path::new(PIC).is_file() {
        return crate::test_skip::skipped();
    }
    let mut rt = super::layout_tests::runtime(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
        s.manager.shown = false;
        s.set_view(View::Board);
    });
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    let canvas = super::layout_tests::rect_of(&rt, &format!("canvas{}", super::BOARD));
    let centre = (canvas[0] + canvas[2] / 2.0, canvas[1] + canvas[3] / 2.0);
    let (mut before, mut after) = (0, 0);
    rt.update(|s: &mut State, _| assert!(s.tools.press.is_none(), "no press reached the canvas yet"));
    rt.update(|s: &mut State, _| (before, after) = click_tracks_with_the_delete_tool(s));
    assert_eq!(after, before - 1, "the keyboard click works with no mouse press before it");
    rt.update(|s: &mut State, _| s.tools.active = None);
    rt.pointer_down(centre.0, centre.1);
    rt.pointer_up(centre.0, centre.1);
    for _ in 0..5 {
        rt.frame(1.0 / 60.0);
    }
    rt.update(|s: &mut State, _| assert!(s.tools.press.is_some(), "the press at {centre:?} reached the tools"));
    rt.update(|s: &mut State, _| (before, after) = click_tracks_with_the_delete_tool(s));
    assert_eq!(after, before - 1, "the Delete tool removes the track under the cursor on the keyboard click");
}

#[test]
fn a_double_click_on_a_field_of_the_selected_symbol_opens_text_item_properties_on_that_field() {
    use kelvin_engine::sch::bounding_box::symbol_field_bbox;
    use kelvin_engine::sch::screen::SchItem;
    if !Path::new(PIC).is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.canvases[super::SHEET].set_viewport([1200.0, 800.0]);
    s.set_view(View::Schematic);
    let (id, center, name) = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        screen
            .items
            .iter()
            .find_map(|item| match item {
                SchItem::Symbol(symbol) if symbol.fields.iter().any(|f| f.text.text == "DB9-FEMAL") => {
                    let field = symbol.fields.iter().find(|f| f.text.text == "DB9-FEMAL")?;
                    let bbox = symbol_field_bbox(symbol, field, &field.text.text);
                    Some((symbol.uuid, bbox.centre(), field.display_name()))
                }
                _ => None,
            })
            .expect("the symbol is on the sheet")
    };
    s.canvases[super::SHEET].jump_to(([f64::from(center.x), f64::from(center.y)], 2e-5));
    s.set_selection(std::collections::HashSet::from([id]));
    s.ui.pointer = Some(tools::screen(&s, center));
    s.ui.inspector_open = false;
    s.run(Action::CursorDblClick);
    let form = s.palette.form.as_ref().expect("the form of Text Item Properties is open");
    assert_eq!(form.values()["field"], name, "the form shows the field under the cursor");
    assert!(!s.ui.inspector_open, "the double click on a field opens the field and not the inspector");
}

#[test]
fn the_enter_key_clicks_in_the_symbol_editor_and_the_delete_tool_removes_the_shape_under_the_cursor() {
    let Some(mut s) = super::symbol_editor::tests::editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("74xx:74LS280".into(), true);
    s.canvases[super::SYMBOL].set_viewport([1200.0, 800.0]);
    let (id, at) = s.symbol_editor.parts.iter().filter(|part| part.shape).find_map(|part| part.anchors.first().map(|anchor| (part.id, anchor.pos))).expect("the symbol has a shape with an anchor");
    s.canvases[super::SYMBOL].jump_to(([f64::from(at.x), f64::from(at.y)], 2e-5));
    s.ui.pointer = Some(tools::screen(&s, at));
    assert!(s.tools.press.is_none(), "no press reached the canvas yet");
    s.run(Action::DeleteTool);
    assert!(matches!(s.tools.active, Some(Active::Delete)), "the Delete tool runs in the symbol editor");
    s.run(Action::CursorClick);
    assert!(!s.symbol_editor.parts.iter().any(|part| part.id == id), "the Enter key clicks, and the tool deletes the shape under the cursor");
}

#[test]
fn a_double_click_on_a_field_of_a_symbol_or_a_sheet_that_is_not_selected_yet_selects_it_and_opens_that_field() {
    use kelvin_engine::sch::bounding_box::{field_shown_text, sheet_field_bbox, symbol_field_bbox};
    use kelvin_engine::sch::field::FieldParent;
    use kelvin_engine::sch::screen::SchItem;
    if !Path::new(PIC).is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.canvases[super::SHEET].set_viewport([1200.0, 800.0]);
    s.set_view(View::Schematic);
    let (symbol, sheet) = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        let symbol = screen.items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.fields.iter().any(|f| f.text.text == "DB9-FEMAL") => {
                let index = symbol.fields.iter().position(|f| f.text.text == "DB9-FEMAL")?;
                let field = &symbol.fields[index];
                Some((kelvin_engine::sch::field::symbol_field_item_id(symbol.uuid, index), symbol_field_bbox(symbol, field, &field.text.text).centre(), field.display_name()))
            }
            _ => None,
        });
        let sheet = screen.items.iter().find_map(|item| match item {
            SchItem::Sheet(sheet) => {
                let field = sheet.fields.iter().find(|f| f.text.visible)?;
                let bbox = sheet_field_bbox(sheet, field, &field_shown_text(field, &field.text.text));
                Some((sheet.uuid, V2::new(bbox.position().x + bbox.width() as i32 / 8, bbox.centre().y), field.canonical_name(FieldParent::Sheet)))
            }
            _ => None,
        });
        (symbol.expect("the symbol is on the sheet"), sheet.expect("the root sheet has a sheet"))
    };
    for (id, center, name) in [symbol, sheet] {
        s.set_selection(std::collections::HashSet::new());
        s.palette.form = None;
        s.canvases[super::SHEET].jump_to(([f64::from(center.x), f64::from(center.y)], 3e-4));
        s.ui.pointer = Some(tools::screen(&s, center));
        s.run(Action::CursorDblClick);
        assert_eq!(s.shown_selection(), vec![id], "the double click selects the field under the cursor, a symbol field alone");
        let form = s.palette.form.as_ref().expect("the form of Text Item Properties is open");
        assert_eq!(form.values()["field"], name, "the form shows the field under the cursor");
    }
}

#[test]
#[ignore = "opens the jetson project: about 150 s in the debug profile"]
fn a_double_click_on_the_field_of_a_directive_label_opens_that_field() {
    use kelvin_engine::sch::bounding_box::{field_shown_text, label_field_bbox};
    use kelvin_engine::sch::field::FieldParent;
    use kelvin_engine::sch::label::LabelKind;
    use kelvin_engine::sch::screen::SchItem;
    const JETSON: &str = "D:/kelvin/shell/projects/jetson-agx-thor-baseboard/jetson-agx-thor-baseboard.kicad_pro";
    if !Path::new(JETSON).is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(JETSON), s.look(), None).unwrap());
    s.canvases[super::SHEET].set_viewport([1200.0, 800.0]);
    s.set_view(View::Schematic);
    super::sheets::show_sheet_with(&mut s, super::sheets::directive_label);
    let (id, center, name) = {
        let design = s.engine.as_ref().unwrap().design();
        let screen = s.sheets.as_ref().unwrap().screen(design.schematic.as_ref().unwrap());
        screen
            .items
            .iter()
            .find_map(|item| match item {
                SchItem::Label(label) if label.kind == LabelKind::Directive => {
                    let field = label.fields.iter().find(|f| f.text.visible && !f.text.text.is_empty())?;
                    let bbox = label_field_bbox(label, field, &field_shown_text(field, &field.text.text), &design.drawing);
                    Some((label.uuid, bbox.centre(), field.canonical_name(FieldParent::Label)))
                }
                _ => None,
            })
            .expect("the sheet has a directive label with a field")
    };
    s.canvases[super::SHEET].jump_to(([f64::from(center.x), f64::from(center.y)], 3e-4));
    s.ui.pointer = Some(tools::screen(&s, center));
    s.run(Action::CursorDblClick);
    assert_eq!(s.shown_selection(), vec![id], "the double click selects the label");
    let form = s.palette.form.as_ref().expect("the form of Text Item Properties is open");
    assert_eq!(form.values()["field"], name, "the form shows the field of the label");
}
