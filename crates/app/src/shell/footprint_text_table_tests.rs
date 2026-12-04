use std::path::Path;

use serde_json::json;

use super::keymap::Action;
use super::palette::form;
use super::{State, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn footprint_editor() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    Some(s)
}

fn drawings(s: &State) -> Vec<kelvin_engine::pcb::item::Drawing> {
    let engine = s.engine.as_ref().unwrap();
    let document = s.footprint_editor.open.clone().unwrap();
    let doc = engine.design().document(&document).unwrap();
    engine.design().footprint(doc).drawings.clone()
}

#[test]
fn the_footprint_editor_places_a_text_through_the_form_and_edits_a_table_of_the_footprint_in_its_dialog() {
    let Some(mut s) = footprint_editor() else { return crate::test_skip::skipped() };
    let before = drawings(&s).len();
    assert!(super::tools::draw_action(&mut s, Action::DrawText), "the editor takes the text tool");
    s.ui.palette_open = true;
    super::palette::open_form(&mut s, "board.add_text");
    let document = s.footprint_editor.open.clone().unwrap();
    let form = s.palette.form.as_mut().expect("the text form opens");
    assert!(form.fill("layer", "F.SilkS"));
    form.preset_point("at", [1_000_000, 2_000_000]);
    form.fill("text", "HELLO");
    form::check(&mut s);
    form::apply(&mut s);
    let after = drawings(&s);
    assert_eq!(after.len(), before + 1, "the text goes into the footprint (document {document})");
    assert!(after.iter().any(|drawing| matches!(drawing, kelvin_engine::pcb::item::Drawing::Text(text) if text.base.text == "HELLO")));

    s.engine_call(kelvin_engine::core::Call { command: "board.add_table".into(), args: json!({ "document": document, "layer": "F.SilkS", "start": [0, 6_000_000], "end": [30_000_000, 12_000_000] }) });
    let table = drawings(&s).into_iter().find_map(|drawing| if let kelvin_engine::pcb::item::Drawing::Table(table) = drawing { Some(table) } else { None }).expect("the table is in the footprint");
    s.set_selection(std::iter::once(table.uuid).collect());
    s.item_action(super::model::ItemAction::TableProperties);
    let open = s.palette.form.as_mut().expect("the table dialog opens for a table of the footprint");
    let draft = open.table.as_mut().expect("the grid is loaded");
    draft.cells[0] = rune::TextEdit::new("Ref");
    form::apply(&mut s);
    let edited = drawings(&s).into_iter().find_map(|drawing| if let kelvin_engine::pcb::item::Drawing::Table(table) = drawing { Some(table) } else { None }).unwrap();
    assert_eq!(edited.cells[0].textbox.text.text, "Ref");
}

#[test]
fn the_footprint_editor_action_toggles_the_view_and_edit_library_footprint_opens_the_selected_footprint() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(super::View::Board);
    s.run(Action::FootprintEditor);
    assert_eq!(s.ui.view, super::View::Footprint);
    s.run(Action::FootprintEditor);
    assert_eq!(s.ui.view, super::View::Board, "the action returns to the board");
    let (id, lib_id) = {
        let (_, board) = s.engine.as_ref().unwrap().design().board.as_ref().unwrap();
        let footprint = board.footprints.iter().find(|footprint| !footprint.fpid.format().is_empty()).expect("the board has a footprint with a library id");
        (footprint.uuid, footprint.fpid.format())
    };
    s.selected = [id].into_iter().collect();
    s.run(Action::EditLibFpInFpEditor);
    assert_eq!(s.ui.view, super::View::Footprint);
    assert_eq!(s.footprint_editor.open.as_deref(), Some(lib_id.as_str()), "the library footprint of the selected board footprint is open");
}

#[test]
fn the_footprint_editor_places_a_point_and_the_five_dimensions_in_the_open_footprint() {
    let Some(mut s) = footprint_editor() else { return crate::test_skip::skipped() };
    let document = s.footprint_editor.open.clone().unwrap();
    let before = drawings(&s).len();
    let points = |s: &State| {
        let engine = s.engine.as_ref().unwrap();
        let doc = engine.design().document(&document).unwrap();
        engine.design().footprint(doc).points.len()
    };
    let points_before = points(&s);
    for (command, args) in [
        ("board.add_point", json!({ "layer": "F.Fab", "at": [0, 0] })),
        ("board.add_dimension_aligned", json!({ "layer": "F.Fab", "start": [0, 0], "end": [2_000_000, 0], "height": 500_000 })),
        ("board.add_dimension_orthogonal", json!({ "layer": "F.Fab", "start": [0, 0], "end": [2_000_000, 1_000_000], "height": 500_000, "vertical": false })),
        ("board.add_dimension_center", json!({ "layer": "F.Fab", "center": [0, 0], "end": [1_000_000, 0] })),
        ("board.add_dimension_radial", json!({ "layer": "F.Fab", "center": [0, 0], "end": [1_000_000, 0] })),
        ("board.add_dimension_leader", json!({ "layer": "F.Fab", "start": [0, 0], "end": [1_000_000, 1_000_000], "text": "L" })),
    ] {
        let mut args = args;
        args["document"] = json!(document);
        s.engine_call(kelvin_engine::core::Call { command: command.into(), args });
    }
    assert_eq!(points(&s), points_before + 1, "the point goes into the footprint");
    let dimensions = drawings(&s).iter().filter(|drawing| matches!(drawing, kelvin_engine::pcb::item::Drawing::Dimension(_))).count();
    assert_eq!(drawings(&s).len(), before + 5);
    assert!(dimensions >= 5, "the five dimensions are in the footprint");
    for action in [Action::DrawPoint, Action::DrawAlignedDimension, Action::DrawOrthogonalDimension, Action::DrawCenterDimension, Action::DrawRadialDimension, Action::DrawLeader] {
        assert!(super::tools::draw_action(&mut s, action), "{action:?} starts in the footprint editor");
        s.tools.active = None;
    }
}

#[test]
fn the_group_and_ungroup_actions_of_the_footprint_editor_group_the_selected_children_and_remove_the_group() {
    let Some(mut s) = footprint_editor() else { return crate::test_skip::skipped() };
    let ids: Vec<kelvin_engine::kiid::Kiid> = drawings(&s).iter().take(2).map(|drawing| drawing.uuid()).collect();
    assert_eq!(ids.len(), 2, "the footprint has two graphics");
    let groups = |s: &State| {
        let engine = s.engine.as_ref().unwrap();
        let doc = engine.design().document(s.footprint_editor.open.as_ref().unwrap()).unwrap();
        engine.design().footprint(doc).groups.clone()
    };
    s.set_selection(ids.iter().copied().collect());
    s.run_kicad_action("common.Interactive.group");
    assert_eq!(s.palette.form.as_ref().map(|form| form.name), Some("footprint_item.group"), "the footprint form opens");
    form::check(&mut s);
    form::apply(&mut s);
    let made = groups(&s);
    assert_eq!(made.len(), 1);
    s.set_selection(std::iter::once(ids[0]).collect());
    s.run_kicad_action("common.Interactive.ungroup");
    form::check(&mut s);
    form::apply(&mut s);
    assert!(groups(&s).is_empty());
}
