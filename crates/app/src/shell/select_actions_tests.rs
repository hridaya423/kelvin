use std::path::Path;

use super::keymap::Action;
use super::{State, View};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board_state() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    Some(s)
}

#[test]
fn select_all_takes_every_footprint_and_every_loose_item_of_the_board_and_unselect_all_clears_the_selection() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    let (footprints, tracks, zones) = {
        let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
        (board.footprints.iter().map(|f| f.uuid).collect::<Vec<_>>(), board.tracks.iter().map(|t| t.uuid()).collect::<Vec<_>>(), board.zones.iter().map(|z| z.uuid).collect::<Vec<_>>())
    };
    assert!(!footprints.is_empty() && !tracks.is_empty(), "the board has footprints and tracks");
    s.run(Action::SelectAll);
    assert!(footprints.iter().all(|id| s.selected.contains(id)), "every footprint is selected");
    assert!(tracks.iter().all(|id| s.selected.contains(id)), "every track is selected");
    assert!(zones.iter().all(|id| s.selected.contains(id)), "every zone is selected");
    assert!(s.selected.len() >= footprints.len() + tracks.len() + zones.len());
    s.run(Action::UnselectAll);
    assert!(s.selected.is_empty(), "unselect all clears the selection");
    assert!(s.doc.selection.is_none(), "the inspector has nothing to describe");
}

#[test]
fn grid_reset_origin_puts_the_grid_origin_of_the_board_back_to_zero() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    let origin = |s: &State| s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.design.grid_origin;
    s.engine_call(kelvin_engine::core::Call { command: "board.set_origin".into(), args: serde_json::json!({ "type": "grid", "point": [1_000_000, 2_000_000] }) });
    assert_eq!((origin(&s).x, origin(&s).y), (1_000_000, 2_000_000));
    s.run(Action::GridResetOrigin);
    assert_eq!((origin(&s).x, origin(&s).y), (0, 0));
}

#[test]
fn the_footprint_editor_keeps_its_own_grid_origin_which_set_and_reset_change() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    if s.footprint_editor.board.is_none() {
        return crate::test_skip::skipped();
    }
    let origin = |s: &State| s.footprint_editor.board.as_ref().unwrap().design.grid_origin;
    super::tools::start_grid_origin(&mut s);
    assert!(s.tools.active.is_some(), "the set tool starts in the footprint editor");
    super::tools::grid_origin_click(&mut s, kelvin_engine::geom::V2::new(1_500_000, 2_500_000));
    assert_eq!((origin(&s).x, origin(&s).y), (1_500_000, 2_500_000), "the click snaps to the grid, as the board tool does");
    assert_eq!(super::tools::editor(&s).grid_origin(&s).x, 1_500_000, "the snapper takes the grid from the new origin");
    s.run(Action::GridResetOrigin);
    assert_eq!((origin(&s).x, origin(&s).y), (0, 0));
}

#[test]
fn undo_takes_back_an_engine_edit_and_redo_puts_it_again() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    let origin = |s: &State| s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.design.grid_origin.x;
    s.engine_call(kelvin_engine::core::Call { command: "board.set_origin".into(), args: serde_json::json!({ "type": "grid", "point": [3_000_000, 0] }) });
    assert_eq!(origin(&s), 3_000_000);
    s.run(Action::Undo);
    assert_eq!(origin(&s), 0, "undo takes the origin back");
    s.run(Action::Redo);
    assert_eq!(origin(&s), 3_000_000, "redo sets it again");
}

#[test]
fn the_view_switch_actions_show_the_schematic_and_the_board() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    s.run(Action::ViewSchematic);
    assert_eq!(s.ui.view, View::Schematic);
    s.run(Action::ViewBoard);
    assert_eq!(s.ui.view, View::Board);
}

#[test]
fn select_all_in_the_schematic_selects_the_items_of_the_sheet() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    s.set_view(View::Schematic);
    s.run(Action::SelectAll);
    let shown = s.sheets.as_ref().unwrap().items.len();
    assert!(shown > 0 && !s.selected.is_empty(), "the sheet has items and they are selected");
    s.run(Action::UnselectAll);
    assert!(s.selected.is_empty());
}

#[test]
fn find_in_the_symbol_editor_opens_the_palette_in_the_search_mode() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    s.set_view(View::Symbol);
    s.run(Action::Find);
    assert!(s.ui.palette_open && s.ui.query.text == "@", "the palette opens with the search scope");
}

#[test]
fn the_lasso_mode_selects_the_footprints_inside_a_polygon_of_the_board_and_nothing_outside_it() {
    use kelvin_engine::geom::V2;
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    s.run(Action::SelectLasso);
    assert_eq!(s.tools.select.mode, super::tools::Mode::Lasso, "the action sets the lasso mode");
    let (lo, hi) = s.pcb.as_ref().unwrap().extent;
    let (lo, hi) = (V2::new(lo.x - 50_000_000, lo.y - 50_000_000), V2::new(hi.x + 50_000_000, hi.y + 50_000_000));
    let footprints: Vec<_> = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().map(|f| f.uuid).collect();
    let around = [lo, V2::new(hi.x, lo.y), hi, V2::new(lo.x, hi.y)];
    for points in [around.to_vec(), around.iter().rev().copied().collect()] {
        s.run(Action::UnselectAll);
        super::tools::select_poly(&mut s, &points, Default::default());
        assert!(footprints.iter().all(|id| s.selected.contains(id)), "a polygon around the board takes every footprint: {} of {}", footprints.iter().filter(|id| s.selected.contains(id)).count(), footprints.len());
    }
    s.run(Action::UnselectAll);
    let far = [V2::new(hi.x + 100_000_000, hi.y), V2::new(hi.x + 120_000_000, hi.y), V2::new(hi.x + 120_000_000, hi.y + 10_000_000)];
    super::tools::select_poly(&mut s, &far, Default::default());
    assert!(s.selected.is_empty(), "a polygon beside the board takes nothing");
}

#[test]
fn the_settings_actions_open_the_preferences_the_path_table_and_the_two_library_tables() {
    use crate::library_tables::TableKind;
    let mut s = State::blank();
    s.run(Action::OpenPreferences);
    assert!(s.preferences.is_some());
    s.preferences = None;
    s.run(Action::ConfigurePaths);
    assert!(s.configure_paths.is_some());
    s.configure_paths = None;
    s.run(Action::ManageSymbolLibraries);
    assert_eq!(s.library_tables.as_ref().map(|t| t.kind), Some(TableKind::Symbol));
    s.run(Action::ManageFootprintLibraries);
    assert_eq!(s.library_tables.as_ref().map(|t| t.kind), Some(TableKind::Footprint));
    s.run(Action::ManageDesignBlockLibraries);
    assert_eq!(s.library_tables.as_ref().map(|t| t.kind), Some(TableKind::DesignBlock));
}

#[test]
fn reset_local_coordinates_keeps_one_origin_for_each_editor_at_the_snapped_pointer() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    for (view, canvas) in [(View::Board, super::BOARD), (View::Schematic, super::SHEET)] {
        s.set_view(view);
        s.canvases[canvas].set_viewport([1200.0, 800.0]);
        s.ui.pointer = Some([600.0, 400.0]);
        assert_eq!(s.local_origin(), kelvin_engine::geom::V2::ZERO, "{view:?} starts at zero");
        s.run(Action::ResetLocalCoordinates);
        assert_ne!(s.local_origin(), kelvin_engine::geom::V2::ZERO, "{view:?} takes the pointer as its origin");
    }
    let sheet = s.local_origin();
    s.set_view(View::Board);
    assert_ne!(s.local_origin(), sheet, "the board keeps its own origin");
    s.set_view(View::Schematic);
    s.ui.pointer = Some([900.0, 400.0]);
    s.update_readouts();
    assert!(s.cursor.get().contains("dx"), "the readout of the sheet shows the offset from the origin: {}", s.cursor.get());
}

#[test]
fn escape_cancels_a_lasso_in_progress_first_and_then_the_selection() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    s.run(Action::SelectAll);
    assert!(!s.selected.is_empty());
    s.run(Action::SelectLasso);
    s.tools.select.lasso = Some(super::tools::Lasso { points: vec![kelvin_engine::geom::V2::ZERO], pointer: None, mods: Default::default() });
    s.run(Action::ClearSelection);
    assert!(s.tools.select.lasso.is_none(), "the first Escape ends the lasso");
    assert!(!s.selected.is_empty(), "and keeps the selection");
    s.run(Action::ClearSelection);
    assert!(s.selected.is_empty(), "the next Escape clears the selection");
}

#[test]
fn a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    let file = &std::env::temp_dir().join(format!("kelvin-dropped-logo-{}.svg", std::process::id()));
    std::fs::write(file, r##"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><rect x="1" y="1" width="8" height="8" fill="none" stroke="#000000" stroke-width="0.2"/></svg>"##).unwrap();
    let form_file = |s: &State| s.palette.form.as_ref().map(|form| (form.name, form.values()["file"].as_str().unwrap_or_default().to_owned()));
    for (view, command) in [(View::Board, "board.import_graphics"), (View::Schematic, "graphics.import")] {
        s.set_view(view);
        s.palette.form = None;
        s.dropped_file(file);
        assert_eq!(form_file(&s), Some((command, file.to_string_lossy().into_owned())), "{view:?}");
    }
    s.set_view(View::Gerber);
    s.palette.form = None;
    s.dropped_file(file);
    assert!(s.palette.form.is_none(), "an editor without graphics import ignores the drop");
    let _ = std::fs::remove_file(file);
}

#[test]
fn revert_asks_for_a_second_press_then_reloads_the_saved_project_and_any_other_command_cancels_it() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    let origin = |s: &State| s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.design.grid_origin.x;
    s.run(Action::Revert);
    assert_eq!(s.ui.toasts.last().map(|t| t.title.as_str()), Some("Nothing to revert"));
    s.engine_call(kelvin_engine::core::Call { command: "board.set_origin".into(), args: serde_json::json!({ "type": "grid", "point": [4_000_000, 0] }) });
    assert_eq!(origin(&s), 4_000_000);
    s.run(Action::Revert);
    assert!(s.revert_armed && origin(&s) == 4_000_000, "the first press only asks");
    s.run(Action::ViewSchematic);
    assert!(!s.revert_armed, "another command cancels the question");
    s.run(Action::ViewBoard);
    s.run(Action::Revert);
    s.run(Action::Revert);
    assert_eq!(origin(&s), 0, "the second press reloads the file");
    assert_eq!(s.ui.view, View::Board, "the editor stays");
    assert!(!s.engine.as_ref().is_some_and(super::plot::unsaved), "nothing is unsaved after the reload");
    assert_eq!(s.ui.toasts.last().map(|t| t.title.as_str()), Some("Reverted"));
}

#[test]
fn show_datasheet_resolves_the_datasheet_field_of_the_selected_symbol_and_reports_a_missing_one() {
    use super::datasheet::Document;
    use kelvin_engine::core::Call;
    use kelvin_engine::sch::field::FieldId;
    use kelvin_engine::sch::screen::SchItem;
    use serde_json::json;
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    s.set_view(View::Schematic);
    let symbol = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        screen.items.iter().find(|item| matches!(item, SchItem::Symbol(sym) if !sym.prefix.starts_with('#'))).map(SchItem::uuid).unwrap()
    };
    assert!(s.datasheet().is_none(), "no selection, nothing to show");
    s.set_selection([symbol].into_iter().collect());
    assert!(matches!(s.datasheet(), Some(Err(reason)) if reason == "No datasheet defined." || reason.starts_with("Documentation file ")), "a symbol with no datasheet reports it");
    s.run(Action::ShowDatasheet);
    assert!(s.ui.toasts.iter().any(|t| t.title == "Show Datasheet"), "the report shows as a toast");
    let reference = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        screen
            .items
            .iter()
            .find_map(|item| match item {
                SchItem::Symbol(sym) if sym.uuid == symbol => sym.fields.iter().find(|field| field.id == FieldId::Reference).map(|field| field.text.text.clone()),
                _ => None,
            })
            .unwrap()
    };
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": reference, "field": "Datasheet", "value": "https://example.com/${REFERENCE}.pdf" }] }) });
    assert!(matches!(s.datasheet(), Some(Ok(Document::Url(url))) if url == format!("https://example.com/{reference}.pdf")), "a text variable of the field resolves with the symbol of the field");
    s.run(Action::EmbeddedFiles);
    let dir = std::env::temp_dir().join(format!("kelvin-datasheet-embedded-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("part.pdf"), b"embedded datasheet bytes").unwrap();
    s.embedded_files_add(&dir.join("part.pdf"));
    s.close_embedded_files_ok();
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": reference, "field": "Datasheet", "value": "kicad-embed://part.pdf" }] }) });
    let Some(Ok(Document::File(opened))) = s.datasheet() else { panic!("the embedded datasheet of the schematic opens as a file") };
    assert_eq!(std::fs::read(&opened).unwrap(), b"embedded datasheet bytes");
    s.ui.toasts.clear();
    s.run(Action::ShowDatasheet);
    assert!(s.ui.toasts.is_empty(), "the key opens the embedded datasheet without a message");
    s.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": [{ "reference": reference, "field": "Datasheet", "value": "kicad-embed://other.pdf" }] }) });
    assert!(matches!(s.datasheet(), Some(Err(reason)) if reason.is_empty()), "a name that no embedded file holds opens nothing");
    s.ui.toasts.clear();
    s.run(Action::ShowDatasheet);
    assert!(s.ui.toasts.is_empty());
    let _ = std::fs::remove_dir_all(&dir);

    s.set_view(View::Symbol);
    s.symbol_editor.fields = vec![super::symbol_editor::FieldRow { name: "Datasheet".into(), text: "https://example.com/r.pdf".into(), visible: false }];
    assert!(matches!(s.datasheet(), Some(Ok(Document::Url(url))) if url == "https://example.com/r.pdf"));
    s.symbol_editor.fields[0].text = "~".into();
    assert!(matches!(s.datasheet(), Some(Err(reason)) if reason == "No datasheet defined."));
    s.symbol_editor.fields[0].text = "missing/none.pdf".into();
    assert!(matches!(s.datasheet(), Some(Err(reason)) if reason.starts_with("Documentation file ")));

    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    if s.footprint_editor.board.is_some() {
        assert!(matches!(s.datasheet(), Some(Ok(Document::Url(_))) | Some(Err(_))), "the open footprint has a datasheet answer");
        s.run(Action::ShowDatasheet);
        assert!(s.ui.toasts.iter().any(|t| t.title == "Show Datasheet"));
    }
}

#[test]
fn a_dropped_board_file_appends_its_items_in_the_board_editor_and_other_editors_ignore_it() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    let file = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pcb");
    let footprints = |s: &State| s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.len();
    let before = footprints(&s);
    s.set_view(View::Schematic);
    s.dropped_file(file);
    assert_eq!(footprints(&s), before, "the schematic editor does not take a board");
    s.set_view(View::Board);
    s.dropped_file(file);
    assert_eq!(footprints(&s), before * 2, "the board's footprints are appended");
    assert!(!s.selected.is_empty(), "the appended items are selected, as after Append Board");
    s.run(Action::Undo);
    assert_eq!(footprints(&s), before, "one undo takes the appended board back");
}

#[test]
fn the_snap_actions_set_the_layer_scope_of_snapping_per_editor_and_the_toggle_flips_it() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    assert!(!s.ui.pcbnew.editing_magnetic_all_layers, "KiCad snaps to the active layer by default");
    s.run(Action::MagneticSnapAllLayers);
    assert!(s.ui.pcbnew.editing_magnetic_all_layers);
    assert_eq!(s.ui.status_flash.map(|(field, _)| field), Some(super::status_flash::Field::Snap), "the status bar shows the new snapping scope");
    s.run(Action::MagneticSnapToggle);
    assert!(!s.ui.pcbnew.editing_magnetic_all_layers);
    s.run(Action::MagneticSnapToggle);
    s.run(Action::MagneticSnapActiveLayer);
    assert!(!s.ui.pcbnew.editing_magnetic_all_layers);
    s.show_footprint_editor();
    s.run(Action::MagneticSnapToggle);
    assert!(s.ui.footprint_editor.editing_magnetic_all_layers && !s.ui.pcbnew.editing_magnetic_all_layers, "the footprint editor keeps its own flag");
    s.ui.common.input_hotkey_feedback = false;
    s.ui.toasts.clear();
    s.run(Action::MagneticSnapToggle);
    assert!(s.ui.toasts.is_empty(), "no popup when the feedback setting is off");
}

#[test]
fn select_same_sheet_selects_the_footprints_of_the_sheet_of_the_selected_footprint_and_their_connections() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    let (first, sheet_count) = {
        let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
        let sheet = |path: &str| path.rfind('/').filter(|&end| end > 0).map_or("/", |end| &path[..end]).to_owned();
        let first = board.footprints.iter().find(|footprint| !footprint.path.is_empty()).unwrap();
        let wanted = sheet(&first.path);
        (first.uuid, board.footprints.iter().filter(|footprint| !footprint.path.is_empty() && sheet(&footprint.path) == wanted).count())
    };
    s.set_selection([first].into_iter().collect());
    s.run(Action::SelectSameSheet);
    let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
    let selected = board.footprints.iter().filter(|footprint| s.selected.contains(&footprint.uuid)).count();
    assert_eq!(selected, sheet_count, "every footprint of the sheet is selected");
    assert!(s.selected.len() >= selected, "the connections come with them");
    s.set_selection(std::collections::HashSet::new());
    s.run(Action::SelectSameSheet);
    assert!(s.selected.is_empty(), "no selection, nothing happens");
}

#[test]
fn the_sheet_menu_of_the_hierarchy_selects_the_footprints_of_that_sheet_on_the_board() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    s.set_view(View::Schematic);
    let path = s.sheets.as_ref().unwrap().entries[0].path.clone();
    super::hierarchy::row_menu(&mut s, &path, [10.0, 10.0]);
    let menu = s.palette.menu.take().expect("the sheet row opens a menu");
    let super::palette::menu::Row::Item { label, pick, disabled, .. } = &menu.rows[0] else { panic!("an item") };
    assert_eq!((label.as_str(), *disabled), ("Select on Board", None));
    let super::palette::menu::Pick::SelectSheetOnBoard(sheet) = pick else { panic!("the pick selects the sheet") };
    super::tools::select_sheet_on_board(&mut s, sheet);
    assert_eq!(s.ui.view, View::Board, "the board shows the selection");
    let board = &s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1;
    let on_root = board.footprints.iter().filter(|footprint| !footprint.path.is_empty() && footprint.path.rfind('/') == Some(0)).count();
    let selected = board.footprints.iter().filter(|footprint| s.selected.contains(&footprint.uuid)).count();
    assert!(on_root > 0 && selected == on_root, "every footprint of the root sheet is selected: {selected} of {on_root}");
}

#[test]
fn a_selected_footprint_selects_its_symbol_and_the_other_editor_shows_the_pair() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    let (footprint, symbol) = {
        let component = s.doc.components.iter().find(|c| c.footprint_id.is_some() && !c.symbols.is_empty()).expect("a symbol with a footprint");
        (component.footprint_id.unwrap(), component.symbols[0].id)
    };
    s.set_selection([footprint].into_iter().collect());
    assert!(s.selected.contains(&symbol), "the symbol of the footprint joins the selection (Select on Schematic)");
    s.set_view(View::Schematic);
    assert!(s.shown_selection().contains(&symbol) && s.doc.selection.is_some(), "the schematic shows the symbol selected");
    s.set_selection([symbol].into_iter().collect());
    assert!(s.selected.contains(&footprint), "and the other way round (Select on PCB)");
    s.set_view(View::Board);
    assert!(s.shown_selection().contains(&footprint), "the board shows the footprint selected");
}

#[test]
fn select_connection_expands_a_selected_wire_to_its_connection_and_a_second_press_goes_further() {
    use kelvin_engine::sch::items::LineLayer;
    use kelvin_engine::sch::screen::SchItem;
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    s.set_view(View::Schematic);
    let wire = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        screen.items.iter().filter_map(|item| match item { SchItem::Line(line) if line.layer == LineLayer::Wire => Some(item.uuid()), _ => None }).next().expect("a wire")
    };
    s.set_selection([wire].into_iter().collect());
    s.run(Action::SelectConnection);
    let first = s.selected.len();
    assert!(first > 1 && s.selected.contains(&wire), "the wire brings the items of its connection: {first}");
    s.run(Action::SelectConnection);
    assert!(s.selected.len() >= first && s.selected.contains(&wire), "a second press keeps what it has and may add");
    s.set_selection(std::collections::HashSet::new());
    s.ui.pointer = None;
    s.run(Action::SelectConnection);
    assert!(s.selected.is_empty(), "nothing selected and no pointer: nothing happens");
}

#[test]
fn select_connection_adds_the_pins_of_the_answer_by_their_uuid_and_the_other_commands_leave_them_alone() {
    use kelvin_engine::sch::screen::SchItem;
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    s.set_view(View::Schematic);
    let (wires, pins): (Vec<_>, std::collections::HashSet<_>) = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        let wires = screen.items.iter().filter_map(|item| match item { SchItem::Line(line) if line.layer == kelvin_engine::sch::items::LineLayer::Wire => Some(item.uuid()), _ => None }).collect();
        let pins = screen.items.iter().filter_map(|item| match item { SchItem::Symbol(symbol) => Some(symbol.pins.iter().map(|pin| pin.uuid)), _ => None }).flatten().collect();
        (wires, pins)
    };
    let mut found = None;
    for wire in wires {
        s.set_selection([wire].into_iter().collect());
        s.run(Action::SelectConnection);
        if s.selected.iter().any(|id| pins.contains(id)) {
            found = Some(wire);
            break;
        }
    }
    let wire = found.expect("a wire that ends on a symbol pin brings that pin");
    assert!(s.selected.contains(&wire));
    let sheets = s.sheets.as_ref().unwrap();
    let selected_pins = sheets.sub_selected(&s.selected);
    assert!(!selected_pins.is_empty(), "the pins of the connection are sub-items of the sheet");
    assert!(sheets.subs.iter().filter(|sub| selected_pins.contains(&sub.id)).all(|sub| !sub.handles.is_empty()), "a selected pin has handles in the scene, so the canvas shows it emphasised");
    let before = s.selected.len();
    s.run(Action::Delete);
    assert!(s.selected.len() <= before, "Delete with a pin in the selection does not fail");
}

#[test]
fn select_node_selects_the_connection_item_under_the_pointer_and_no_other_kind() {
    use kelvin_engine::geom::V2;
    use kelvin_engine::sch::items::LineLayer;
    use kelvin_engine::sch::screen::SchItem;
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    s.set_view(View::Schematic);
    s.canvases[super::SHEET].set_viewport([1200.0, 800.0]);
    let (wire, middle) = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        screen
            .items
            .iter()
            .find_map(|item| match item {
                SchItem::Line(line) if line.layer == LineLayer::Wire && line.start.y == line.end.y && (line.end.x - line.start.x).abs() > 20_000 => Some((item.uuid(), V2::new((line.start.x + line.end.x) / 2, line.start.y))),
                _ => None,
            })
            .expect("a horizontal wire")
    };
    s.ui.pointer = Some(super::tools::screen(&s, middle));
    s.run(Action::SelectNode);
    assert_eq!(s.selected, [wire].into_iter().collect(), "the wire under the pointer");
    s.set_selection(std::collections::HashSet::new());
    s.ui.pointer = Some(super::tools::screen(&s, V2::new(-50_000_000, -50_000_000)));
    s.run(Action::SelectNode);
    assert!(s.selected.is_empty(), "nothing connected there");
}

#[test]
fn expand_all_and_collapse_all_run_on_the_library_tree_of_the_footprint_editor() {
    use crate::shell::footprint_editor::TreeRow;
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    s.show_footprint_editor();
    let libraries = s.footprint_editor.rows.iter().filter(|row| matches!(row, TreeRow::Library { .. })).count();
    assert!(libraries > 1);
    let started = std::time::Instant::now();
    s.run(Action::ExpandAll);
    s.finish_library_load();
    eprintln!("footprint expand all: {} ms", started.elapsed().as_millis());
    let footprints = s.footprint_editor.rows.iter().filter(|row| matches!(row, TreeRow::Footprint { .. })).count();
    assert!(footprints > libraries, "every loaded library lists its footprints: {footprints}");
    s.run(Action::CollapseAll);
    assert_eq!(s.footprint_editor.rows.len(), libraries, "only the library rows stay");
}

#[test]
fn the_library_browsers_show_the_library_trees_and_stay_where_they_are_when_open() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    s.run(Action::ShowSymbolBrowser);
    assert!(s.symbol_viewer.is_some(), "the symbol browser opens the viewer frame");
    s.run(Action::ShowSymbolBrowser);
    assert!(s.symbol_viewer.is_some());
    s.sv_close();
    s.run(Action::ShowFootprintBrowser);
    assert!(s.footprint_viewer.is_some(), "the footprint browser opens the viewer frame");
    s.run(Action::ShowFootprintBrowser);
    assert!(s.footprint_viewer.is_some());
    s.fpv_close();
}

#[test]
fn a_press_on_a_sheet_row_of_the_hierarchy_shows_that_sheet_and_back_returns() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    s.set_view(View::Schematic);
    let (count, first) = {
        let sheets = s.sheets.as_ref().unwrap();
        (sheets.entries.len(), sheets.current)
    };
    assert!(count >= 2, "pic_programmer has a sub-sheet");
    let other = (0..count).find(|&index| index != first).unwrap();
    let items_before = s.sheets.as_ref().unwrap().items.len();
    s.go_to_sheet(other);
    let sheets = s.sheets.as_ref().unwrap();
    assert_eq!(sheets.current, other, "the sheet of the pressed row is shown");
    assert_ne!(sheets.items.len(), items_before, "the drawing is the one of the other sheet");
    s.run(Action::SheetBack);
    assert_eq!(s.sheets.as_ref().unwrap().current, first, "Back returns to the sheet before");
}

#[test]
fn the_schematic_selection_filter_keeps_the_turned_off_kinds_out_of_the_selection() {
    use kelvin_engine::sch::screen::SchItem;
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    s.set_view(View::Schematic);
    let rows = crate::shell::tools::filter_rows_of_view(&s);
    let labels: Vec<&str> = rows.iter().map(|row| row.label()).collect();
    assert_eq!(labels, ["Locked items", "Symbols", "Pins", "Wires", "Labels", "Graphics", "Images", "Text", "Rule Areas", "Other items"]);
    let symbols_of = |s: &State| {
        let design = s.engine.as_ref().unwrap().design();
        let ids: Vec<_> = design.documents().into_iter().filter(|doc| matches!(doc, kelvin_engine::core::DocId::Screen(_))).flat_map(|doc| design.screen(doc).items.iter().filter_map(|item| matches!(item, SchItem::Symbol(_)).then(|| item.uuid())).collect::<Vec<_>>()).collect();
        ids
    };
    let symbols = symbols_of(&s);
    assert!(!symbols.is_empty());
    s.run(Action::SelectAll);
    assert!(symbols.iter().any(|id| s.selected.contains(id)), "without a filter Select All takes symbols");
    s.set_selection(std::collections::HashSet::new());
    crate::shell::tools::turn_filter_off(&mut s, &[crate::shell::tools::Row::Symbols]);
    s.run(Action::SelectAll);
    assert!(!s.selected.is_empty() && !symbols.iter().any(|id| s.selected.contains(id)), "with Symbols off Select All takes other items and no symbol");
}

#[test]
fn a_dropped_footprint_file_opens_the_import_form_in_the_footprint_editor_and_the_other_editors_ignore_it() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    let file = std::path::Path::new("C:/kelvin-build/tmp-output/dropped.kicad_mod");
    let form = |s: &State| s.palette.form.as_ref().map(|form| (form.name, form.values()["file"].as_str().unwrap_or_default().to_owned()));
    for view in [View::Board, View::Schematic, View::Symbol] {
        s.set_view(view);
        s.palette.form = None;
        s.dropped_file(file);
        assert_eq!(form(&s), None, "{view:?}");
    }
    s.set_view(View::Footprint);
    s.dropped_file(file);
    assert_eq!(form(&s), Some(("footprint.import", file.to_string_lossy().into_owned())));
    s.palette.form = None;
    s.dropped_file(std::path::Path::new("C:/kelvin-build/tmp-output/notes.txt"));
    assert_eq!(form(&s), None, "the footprint editor takes no text file");
}
