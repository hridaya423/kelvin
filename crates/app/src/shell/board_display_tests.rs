use std::collections::HashSet;
use std::path::Path;

use kelvin_engine::core::Call;
use kelvin_engine::geom::V2;
use kelvin_engine::settings::layer_ids::LAYER_DRAWINGSHEET;
use kelvin_render::pcb::ZoneDisplayMode;

use super::keymap::Action;
use super::{BOARD, State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board() -> Option<State> {
    if !Path::new(PIC).is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Board);
    Some(s)
}

#[test]
fn the_sketch_actions_flip_the_fill_of_their_items_and_the_menu_shows_them_checked() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let cases: [(Action, fn(&State) -> bool); 5] = [
        (Action::SketchPads, |s: &State| s.board_display_options().pad_fill),
        (Action::SketchVias, |s: &State| s.board_display_options().via_fill),
        (Action::SketchTracks, |s: &State| s.board_display_options().track_fill),
        (Action::SketchGraphics, |s: &State| s.board_display_options().graphics_fill),
        (Action::SketchText, |s: &State| s.board_display_options().text_fill),
    ];
    for (action, filled) in cases {
        assert!(filled(&s) && s.board_display_checked(action) == Some(false), "{action:?} starts filled");
        s.run(action);
        assert!(!filled(&s) && s.board_display_checked(action) == Some(true), "{action:?} sketches after one press");
        s.run(action);
        assert!(filled(&s) && s.board_display_checked(action) == Some(false), "{action:?} fills again after the second");
    }
    assert!(s.board_display_options().pad_numbers);
    s.run(Action::ShowPadNumbers);
    assert!(!s.board_display_options().pad_numbers);
}

#[test]
fn the_zone_display_actions_pick_the_mode_and_toggle_cycles_filled_and_outline() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    assert_eq!(s.board_display_options().zone_display, ZoneDisplayMode::ShowFilled);
    s.run(Action::ZoneOutline);
    assert_eq!(s.board_display_options().zone_display, ZoneDisplayMode::ShowZoneOutline);
    assert_eq!(s.board_display_checked(Action::ZoneOutline), Some(true));
    assert_eq!(s.board_display_checked(Action::ZoneFilled), Some(false));
    s.run(Action::ZoneToggle);
    assert_eq!(s.board_display_options().zone_display, ZoneDisplayMode::ShowFilled);
    s.run(Action::ZoneToggle);
    assert_eq!(s.board_display_options().zone_display, ZoneDisplayMode::ShowZoneOutline);
    s.run(Action::ZoneTriangulated);
    assert_eq!(s.board_display_options().zone_display, ZoneDisplayMode::ShowTriangulation);
    s.run(Action::ZoneFractured);
    assert_eq!(s.board_display_options().zone_display, ZoneDisplayMode::ShowFractureBorders);
}

#[test]
fn the_footprint_editor_keeps_its_own_pad_text_and_graphic_modes_and_has_no_track_or_via_mode() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.set_view(View::Footprint);
    s.run(Action::SketchPads);
    assert!(!s.footprint_display_options().pad_fill);
    assert!(s.board_display_options().pad_fill, "the board keeps its own setting");
    assert_eq!(s.board_display_checked(Action::SketchPads), Some(true));
    s.run(Action::SketchTracks);
    assert!(s.board_display_options().track_fill, "tracks have no mode in the footprint editor");
    s.run(Action::ZoneOutline);
    assert_eq!(s.board_display_options().zone_display, ZoneDisplayMode::ShowFilled, "zones have no mode in the footprint editor");
    s.set_view(View::Board);
    assert_eq!(s.board_display_checked(Action::SketchPads), Some(false));
}

fn page_frame_handles(s: &State) -> usize {
    s.canvases[BOARD].scene.query(V2::new(-1, -1), V2::new(1, 1)).len()
}

#[test]
fn the_board_draws_the_drawing_sheet_and_the_page_limits_only_when_the_settings_ask_for_them() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    assert!(s.ui.pcbnew.pcb_display_show_page_borders);
    assert!(s.appearance.visible(LAYER_DRAWINGSHEET));
    let sheet_and_limits = s.canvases[BOARD].scene.primitive_count();
    assert!(page_frame_handles(&s) >= 2, "the page limits meet at the page corner");

    s.ui.pcbnew.pcb_display_show_page_borders = false;
    s.apply_board_display();
    assert_eq!(page_frame_handles(&s), 0, "the sheet frame lies inside the page limits");
    let sheet_only = s.canvases[BOARD].scene.primitive_count();
    assert_eq!(sheet_and_limits - sheet_only, 4, "the limits are four lines");

    s.engine_call(Call { command: "board.set_title_block".into(), args: serde_json::json!({ "title": "Edited title", "comment1": "A new comment line" }) });
    assert!(s.canvases[BOARD].scene.primitive_count() > sheet_only, "the title block of the board reaches the sheet");

    s.appearance.set_visible(LAYER_DRAWINGSHEET, false);
    s.show_appearance();
    assert!(s.canvases[BOARD].scene.primitive_count() + 20 < sheet_only, "the hidden drawing sheet draws nothing");
}

fn primitives(s: &State) -> usize {
    s.canvases[BOARD].scene.primitive_count()
}

#[test]
fn the_display_options_of_the_preferences_change_what_the_board_scene_draws() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let base = primitives(&s);
    let mut changes = Vec::new();

    s.ui.pcbnew.pcb_display_pad_numbers = false;
    s.apply_board_display();
    changes.push(("pad numbers", base, primitives(&s)));
    s.ui.pcbnew.pcb_display_pad_numbers = true;

    s.ui.pcbnew.pcb_display_net_names_mode = 0;
    s.apply_board_display();
    changes.push(("net names", base, primitives(&s)));
    s.ui.pcbnew.pcb_display_net_names_mode = 3;

    s.ui.pcbnew.pcb_display_pad_clearance = false;
    s.apply_board_display();
    changes.push(("pad clearance", base, primitives(&s)));
    s.ui.pcbnew.pcb_display_pad_clearance = true;

    s.ui.pcbnew.pcb_display_track_clearance_mode = 4;
    s.apply_board_display();
    changes.push(("track clearance", base, primitives(&s)));
    s.ui.pcbnew.pcb_display_track_clearance_mode = 0;

    s.apply_board_display();
    assert_eq!(primitives(&s), base, "the settings back at their values give the first scene");
    for (name, before, after) in changes {
        assert_ne!(before, after, "{name} changes the scene");
    }
}

#[test]
fn ok_in_the_preferences_applies_the_pcb_display_options_to_the_open_board() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let base = primitives(&s);
    s.open_preferences();
    let page = crate::preferences::pages::page_in("PCB Editor", "Display Options");
    s.preferences_page(page);
    s.preferences_toggle(page, 2);
    s.preferences_ok();
    assert!(s.preferences.is_none());
    assert!(!s.ui.pcbnew.pcb_display_pad_numbers);
    assert!(primitives(&s) < base, "the pad numbers leave the board when the page switches them off");
}

fn readout_xy(s: &mut State) -> (f64, f64) {
    s.update_readouts();
    let text = s.cursor.get();
    let number = |key: &str| text.split(key).nth(1).and_then(|rest| rest.split_whitespace().next()).and_then(|word| word.parse::<f64>().ok()).expect("the readout names the axis");
    (number("X "), number("Y "))
}

#[test]
fn the_cursor_readout_follows_the_display_origin_and_the_axis_directions_of_the_preferences() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.canvases[BOARD].set_viewport([1200.0, 800.0]);
    s.ui.pointer = Some([900.0, 300.0]);
    s.run(Action::MetricUnits);
    let (page_x, page_y) = readout_xy(&mut s);

    let origin = kelvin_engine::geom::V2::new(40_000_000, 25_000_000);
    s.engine_call(kelvin_engine::core::Call { command: "board.set_origin".into(), args: serde_json::json!({ "type": "grid", "point": [origin.x, origin.y] }) });
    s.ui.pcbnew.pcb_display_origin_mode = 2;
    let (grid_x, grid_y) = readout_xy(&mut s);
    assert!((grid_x - (page_x - 40.0)).abs() < 0.01 && (grid_y - (page_y - 25.0)).abs() < 0.01, "the grid origin is the zero of the readout: {grid_x} {grid_y} from {page_x} {page_y}");

    s.ui.pcbnew.pcb_display_origin_invert_x_axis = true;
    s.ui.pcbnew.pcb_display_origin_invert_y_axis = true;
    let (inverted_x, inverted_y) = readout_xy(&mut s);
    assert!((inverted_x + grid_x).abs() < 0.01 && (inverted_y + grid_y).abs() < 0.01, "an inverted axis flips the sign: {inverted_x} {inverted_y}");

    s.ui.pcbnew.pcb_display_origin_mode = 0;
    s.ui.pcbnew.pcb_display_origin_invert_x_axis = false;
    s.ui.pcbnew.pcb_display_origin_invert_y_axis = false;
    assert_eq!(readout_xy(&mut s), (page_x, page_y), "the page origin and the default axes give the first readout");
}

#[test]
fn the_wheel_gestures_of_the_canvas_follow_the_mouse_page_of_the_preferences() {
    use kelvin_app::canvas::{Gesture, Scroll};
    let mut s = State::blank();
    let wheel = rune::WheelEvent::new(0.0, 12.0);
    let ctrl = rune::WheelEvent::new(0.0, 12.0).mods(rune::Mods { ctrl: true, ..rune::Mods::default() });
    assert_eq!(super::stage::scroll(&s).gestures(&wheel), [Gesture::Zoom(36)], "the defaults are those of a mouse");
    s.open_preferences();
    let page = crate::preferences::pages::page_in("Common", "Mouse and Touchpad");
    s.preferences_page(page);
    s.preferences_preset(page, 20);
    s.preferences_ok();
    let trackpad: Scroll = super::stage::scroll(&s);
    assert_eq!(trackpad.gestures(&wheel), [Gesture::Pan(0.0, 12.0)], "a trackpad scrolls the view");
    assert_eq!(trackpad.gestures(&ctrl), [Gesture::Zoom(36)], "and Ctrl zooms it");
    s.ui.common.input_zoom_speed_auto = false;
    s.ui.common.input_zoom_acceleration = false;
    s.ui.common.input_zoom_speed = 4;
    assert_eq!(super::stage::scroll(&s).middle_drag, kelvin_app::canvas::DragAction::Pan, "the middle button pans by default");
    s.ui.common.input_mouse_middle = 1;
    assert_eq!(super::stage::scroll(&s).middle_drag, kelvin_app::canvas::DragAction::Zoom, "the mouse page sets the middle button to zoom");
    s.ui.common.input_mouse_middle = 2;
    assert_eq!(super::stage::scroll(&s).zoom, kelvin_app::canvas::ZoomController::Constant(0.004), "the zoom speed of the page picks the step of the wheel");
    s.ui.common.input_zoom_acceleration = true;
    assert_eq!(super::stage::scroll(&s).zoom, kelvin_app::canvas::ZoomController::Accelerating(4.0));
}

fn board_with_sheet(directory: &Path, sheet: &str) -> State {
    std::fs::create_dir_all(directory).unwrap();
    let source = Path::new(PIC).parent().unwrap();
    std::fs::copy(source.join("pic_programmer.kicad_pcb"), directory.join("pic_programmer.kicad_pcb")).unwrap();
    std::fs::write(directory.join("own.kicad_wks"), sheet).unwrap();
    let mut project: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(PIC).unwrap()).unwrap();
    project["pcbnew"]["page_layout_descr_file"] = serde_json::json!("own.kicad_wks");
    std::fs::write(directory.join("pic_programmer.kicad_pro"), project.to_string()).unwrap();
    let mut s = State::blank();
    s.install(open::open(&directory.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Board);
    s
}

#[test]
fn the_board_draws_the_drawing_sheet_that_the_project_names_with_the_file_name_variable() {
    let Some(default) = board() else { return crate::test_skip::skipped() };
    let root = std::env::temp_dir().join("board-own-sheet");
    let sheet = |text: &str| format!("(kicad_wks (version 20240618) (generator \"pl_editor\")\n(tbtext \"{text}\" (name \"\") (pos 20 20 rbcorner)))\n");
    let variable = primitives(&board_with_sheet(&root.join("variable"), &sheet("${FILENAME}")));
    let literal = primitives(&board_with_sheet(&root.join("literal"), &sheet("pic_programmer.kicad_pcb")));
    assert_eq!(variable, literal, "${{FILENAME}} is the file name of the board");
    assert!(variable + 100 < primitives(&default), "the sheet of the project replaces the default sheet: {variable} against {}", primitives(&default));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn the_pcb_editing_page_has_the_row_always_show_selected_ratsnest_and_its_ok_reaches_the_footprint_drag() {
    use crate::preferences::pages::{PAGES, Row};
    let mut s = State::blank();
    assert!(s.ui.pcbnew.pcb_display_ratsnest_footprint, "KiCad shows the module ratsnest by default");
    let page = PAGES.iter().position(|page| page.group == "PCB Editor" && page.title == "Editing Options").expect("the page exists");
    let row = PAGES[page].rows.iter().position(|row| matches!(row, Row::Check("Always show selected ratsnest", "pcb_display.ratsnest_footprint"))).expect("the row exists");
    s.open_preferences();
    s.preferences_page(page);
    s.preferences_toggle(page, row);
    s.preferences_ok();
    assert!(!s.ui.pcbnew.pcb_display_ratsnest_footprint);
}

#[test]
fn the_ratsnest_thickness_of_the_preferences_is_the_line_width_in_pixels_at_every_zoom() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.ui.pcbnew.pcb_display_ratsnest_thickness = 4.0;
    s.apply_board_display();
    let pcb = s.pcb.as_mut().unwrap();
    let narrow = pcb.ratsnest_width();
    assert!(narrow > 0);
    let scene = &mut s.canvases[BOARD].scene;
    let zoom = pcb.builder_zoom();
    pcb.set_zoom(scene, zoom * 2.0);
    assert!((pcb.ratsnest_width() * 2 - narrow).abs() <= 1, "twice the zoom halves the width in board units: {} against {narrow}", pcb.ratsnest_width());
    s.ui.pcbnew.pcb_display_ratsnest_thickness = 8.0;
    s.apply_board_display();
    assert!((s.pcb.as_ref().unwrap().ratsnest_width() - narrow).abs() <= 1, "twice the thickness at twice the zoom is the first width again");
}

#[test]
fn the_hotkey_feedback_setting_decides_whether_the_cycling_hotkeys_show_their_indicator() {
    use super::status_flash::{Field, words};
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.ui.common.input_hotkey_feedback = true;
    s.run(Action::HighContrastCycle);
    assert_eq!(s.ui.status_flash.map(|(field, _)| field), Some(Field::Contrast));
    assert_eq!(words(&s, Field::Contrast), "Other layers: dimmed");
    s.ui.status_flash = None;
    s.ui.common.input_hotkey_feedback = false;
    s.run(Action::HighContrastCycle);
    assert_eq!(s.ui.status_flash, None, "the setting off shows no indicator");

    s.set_view(View::Schematic);
    s.ui.common.input_hotkey_feedback = true;
    let before = s.ui.grid[super::SHEET];
    s.run(Action::GridNext);
    assert_eq!(s.ui.status_flash.map(|(field, _)| field), Some(Field::Grid), "the grid hotkey marks the grid field");
    assert_ne!(s.ui.grid[super::SHEET], before);
    s.ui.status_flash = None;
    s.ui.common.input_hotkey_feedback = false;
    s.run(Action::GridNext);
    assert_eq!(s.ui.status_flash, None);
}

#[test]
fn open_theme_folder_names_the_colors_folder_of_the_settings_and_says_when_the_settings_are_unknown() {
    use super::layers_panel::colors::theme_folder;
    assert_eq!(theme_folder(Some("C:/settings/10.0".into())), Some("C:/settings/10.0/colors".into()));
    assert_eq!(theme_folder(None), None);
    let mut s = State::blank();
    s.open_theme_folder();
    let said = s.ui.toasts.iter().any(|toast| toast.title == "Open Theme Folder");
    assert_eq!(said, kelvin_engine::project::user_settings_dir().is_none());
}

#[test]
fn the_grids_pages_pick_the_fast_grids_and_the_override_grids_of_the_list_of_the_editor() {
    use crate::preferences::pages::{PAGES, Row};
    let mut s = State::blank();
    s.open_preferences();
    let page_of = |group: &str| PAGES.iter().position(|page| page.group == group && page.title == "Grids").unwrap_or_else(|| panic!("{group} has a Grids page"));
    let row_of = |page: usize, path: &str| PAGES[page].rows.iter().position(|row| matches!(row, Row::Grid(_, p) | Row::Check(_, p) if *p == path)).unwrap_or_else(|| panic!("no row for {path}"));
    let pcb = page_of("PCB Editor");
    let names = s.preferences.as_ref().unwrap().grid_names(crate::preferences::pages::File::Pcbnew);
    assert_eq!(names.len(), s.ui.pcbnew.base.window.inner.grid.grids.len(), "every grid of the list is a choice");
    assert!(names.iter().any(|name| name.contains("mm")), "{names:?}");
    s.preferences_page(pcb);
    s.preferences_pick(pcb, row_of(pcb, "window.grid.fast_grid_1"), 2);
    s.preferences_pick(pcb, row_of(pcb, "window.grid.fast_grid_2"), 4);
    let wires = s.ui.pcbnew.base.window.inner.grid.override_wires;
    s.preferences_toggle(pcb, row_of(pcb, "window.grid.override_wires"));
    s.preferences_pick(pcb, row_of(pcb, "window.grid.override_wires_idx"), 3);
    s.preferences_ok();
    let grid = &s.ui.pcbnew.base.window.inner.grid;
    assert_eq!((grid.fast_grid_1, grid.fast_grid_2, grid.override_wires, grid.override_wires_idx), (2, 4, !wires, 3));
    let gerber = &PAGES[page_of("Gerber Viewer")];
    assert!(gerber.rows.iter().all(|row| !matches!(row, Row::Check(..))), "the gerber viewer has no grid overrides");
    let symbol = &PAGES[page_of("Symbol Editor")];
    assert!(symbol.rows.iter().all(|row| !matches!(row, Row::Grid(_, "window.grid.override_vias_idx"))), "the symbol editor has no vias");
}

#[test]
fn the_3d_view_rebuilds_after_a_board_change_only_with_refresh_3d_view_automatically() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let id = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
    let edit = |s: &mut State| s.engine_call(kelvin_engine::core::Call { command: "item.move".into(), args: serde_json::json!({ "ids": [id.to_string()], "dx": 1_000_000, "dy": 0 }) });
    s.set_view(View::Board3d);
    s.ui.pcbnew.pcb_display_live_3d_refresh = false;
    edit(&mut s);
    assert!(!s.viewer3d.building(), "with the setting off the 3D view keeps its model until the user reloads it");
    s.ui.pcbnew.pcb_display_live_3d_refresh = true;
    edit(&mut s);
    assert!(s.viewer3d.building(), "with the setting on the 3D view starts to build the changed board");
}

#[test]
fn the_fields_of_a_selected_footprint_show_with_their_layer_off_only_with_show_all_fields_when_the_footprint_is_selected() {
    use kelvin_engine::pcb::text::FieldId;
    use kelvin_engine::settings::layer_ids::LAYER_FP_REFERENCES;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let (index, field, id) = {
        let board = s.engine.as_ref().unwrap().design().pcb();
        let (index, fp) = board.footprints.iter().enumerate().find(|(_, fp)| fp.fields.iter().any(|f| f.id == FieldId::Reference && f.text.base.visible)).unwrap();
        (index, fp.fields.iter().position(|f| f.id == FieldId::Reference).unwrap(), fp.uuid)
    };
    let prims = |s: &State| s.pcb.as_ref().unwrap().field_prims(index, field);
    assert!(prims(&s) > 0, "the reference draws with its layer on");
    s.appearance.set_visible(LAYER_FP_REFERENCES, false);
    s.show_appearance();
    assert_eq!(prims(&s), 0, "the reference layer is off");
    s.set_selection(HashSet::from([id]));
    assert!(prims(&s) > 0, "the selected footprint shows its fields");
    s.set_selection(HashSet::new());
    assert_eq!(prims(&s), 0, "the footprint is not selected any more");
    s.ui.pcbnew.pcb_display_force_show_fields_when_fp_selected = false;
    s.apply_board_display();
    s.set_selection(HashSet::from([id]));
    assert_eq!(prims(&s), 0, "the setting is off");
}

#[test]
fn the_zoom_submenu_of_the_board_and_schematic_menus_lists_the_zoom_factors_of_kicad_checks_the_current_one_and_a_choice_sets_the_zoom() {
    use super::palette::menu::{Pick, Row, rows};
    use kelvin_engine::settings::app_settings::default_zoom_list;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    for (view, canvas, iu_per_mm, app, current) in [(View::Board, BOARD, 1e6, "pcbnew", 8), (View::Schematic, super::SHEET, 1e4, "eeschema", 9)] {
        s.set_view(view);
        s.selected.clear();
        s.doc.selection = None;
        let list = default_zoom_list(app);
        assert_eq!(s.zoom_factors(), list, "{app}");
        let c = &mut s.canvases[canvas];
        c.jump_to((c.center, list[current] * 91.0 / (iu_per_mm * 25.4)));
        let menu = rows(&s);
        let Some(Row::Submenu { rows: zoom, .. }) = menu.iter().find(|row| matches!(row, Row::Submenu { title: "Zoom", .. })) else { panic!("the menu of {app} has the submenu Zoom") };
        assert_eq!(zoom.len(), list.len(), "{app}");
        let checked: Vec<usize> = zoom.iter().enumerate().filter(|(_, row)| matches!(row, Row::Item { checked: Some(true), .. })).map(|(index, _)| index).collect();
        assert_eq!(checked, [current], "{app}: only the current zoom is checked");
        let Row::Item { pick, label, .. } = &zoom[2] else { panic!("an entry") };
        assert_eq!((pick, label.as_str()), (&Pick::ZoomPreset(2), format!("Zoom: {:.2}", list[2]).as_str()), "{app}");
        s.zoom_preset(2);
        assert!((s.zoom_indicator() - list[2]).abs() < 1e-9, "{app}: the choice sets the zoom factor");
    }
}

#[test]
fn the_properties_panel_shows_a_position_from_the_display_origin() {
    use super::model::PropValue;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    super::inspector::scene(&mut s, "via", false);
    let shown = |s: &mut State, name: &str| match s.inspected(name).map(|property| property.value.clone()) {
        Some(PropValue::Distance { iu, .. }) => iu,
        other => panic!("{name}: {other:?}"),
    };
    let (page_x, page_y) = (shown(&mut s, "Position X"), shown(&mut s, "Position Y"));

    s.engine_call(Call { command: "board.set_origin".into(), args: serde_json::json!({ "type": "grid", "point": [40_000_000, 25_000_000] }) });
    s.ui.pcbnew.pcb_display_origin_mode = 2;
    s.ui.pcbnew.pcb_display_origin_invert_x_axis = true;
    super::inspector::scene(&mut s, "via", false);
    assert_eq!((shown(&mut s, "Position X"), shown(&mut s, "Position Y")), (-(page_x - 40_000_000), page_y - 25_000_000));

    assert_eq!(s.doc_kind().origin.map(|origin| (origin.origin, origin.invert_x)), Some((V2::new(40_000_000, 25_000_000), true)), "an entered position uses the same origin");
}

#[test]
fn the_board_takes_the_drawing_sheet_file_of_the_project_at_each_rebuild() {
    use kelvin_engine::project::drawing_sheet::{DEFAULT_DRAWING_SHEET, DrawingSheet};
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let path = std::env::temp_dir().join("kelvin-board-sheet-test.kicad_wks");
    let sheet_items = |s: &State| s.pcb.as_ref().unwrap().drawing_sheet_items();
    let default_items = DrawingSheet::parse(DEFAULT_DRAWING_SHEET).unwrap().items.len();
    std::fs::write(&path, DEFAULT_DRAWING_SHEET).unwrap();
    s.engine.as_mut().unwrap().project.as_mut().unwrap().board_drawing_sheet_file = Some(path.clone());
    s.rebuild_board(crate::shell::BoardChange::Whole);
    assert_eq!(sheet_items(&s), Some(default_items), "the rebuild reads the file of the project");
    let extra = DEFAULT_DRAWING_SHEET.trim_end().trim_end_matches(')').to_owned() + "(line (name \"\") (start 0 0) (end 10 10))\n)\n";
    std::fs::write(&path, extra).unwrap();
    assert_eq!(sheet_items(&s), Some(default_items), "the open board keeps the sheet that it drew");
    s.rebuild_board(crate::shell::BoardChange::Whole);
    assert_eq!(sheet_items(&s), Some(default_items + 1), "the next rebuild draws the changed file");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn automatically_refill_zones_fills_the_zones_that_an_edit_made_stale_in_the_step_of_the_edit() {
    use kelvin_engine::core::design::DocId;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let (file, at) = {
        let design = s.engine.as_ref().unwrap().design();
        (design.file(DocId::Board).file_name().unwrap().to_string_lossy().into_owned(), design.pcb().footprints[0].pos)
    };
    let (x, y) = (at.x / 1_000_000, at.y / 1_000_000);
    let zone = format!(
        "(zone (net \"\") (layer \"F.Cu\") (uuid \"eeeeeeee-0000-4000-8000-0000000000a1\") (hatch edge 0.5)          (connect_pads (clearance 0.5)) (min_thickness 0.25) (fill (thermal_gap 0.5) (thermal_bridge_width 0.5))          (polygon (pts (xy {} {}) (xy {} {}) (xy {} {}) (xy {} {}))))",
        x - 10, y - 10, x + 10, y - 10, x + 10, y + 10, x - 10, y + 10
    );
    s.engine_call(Call { command: "item.add".into(), args: serde_json::json!({ "document": file, "text": zone }) });
    s.engine_call(Call { command: "zone.fill_dirty".into(), args: serde_json::json!({}) });
    let zone_of = |s: &State| s.engine.as_ref().unwrap().design().pcb().zones.last().unwrap().clone();
    let filled = zone_of(&s);
    assert!(filled.is_filled);
    let track = Call { command: "board.add_track".into(), args: serde_json::json!({ "layer": "F.Cu", "start": [at.x - 5_000_000, at.y], "end": [at.x + 5_000_000, at.y], "width": 250_000 }) };
    s.engine_call(track.clone());
    assert!(!s.engine.as_ref().unwrap().dirty_zones().is_empty(), "a track makes the zone stale and nothing refills it while the setting is off");
    assert_eq!(zone_of(&s), filled);
    s.run(Action::Undo);
    s.engine.as_mut().unwrap().apply_batch(&[Call { command: "zone.fill_dirty".into(), args: serde_json::json!({}) }]).unwrap();
    s.ui.pcbnew.editing_auto_fill_zones = true;
    s.engine_call(track.clone());
    assert!(s.engine.as_ref().unwrap().dirty_zones().is_empty(), "the edit refilled the stale zone");
    assert_ne!(zone_of(&s), filled, "the fill goes around the new track");
    s.run(Action::Undo);
    assert_eq!(zone_of(&s), filled, "one undo takes back the track and its refill together");

    s.ui.pcbnew.editing_auto_fill_zones = false;
    s.engine_call(track);
    assert!(!s.engine.as_ref().unwrap().dirty_zones().is_empty(), "the zone is stale again");
    s.ui.pcbnew.editing_auto_fill_zones = true;
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    let text = "(fp_line (start 0 0) (end 2 0) (stroke (width 0.1) (type solid)) (layer \"F.SilkS\") (uuid \"dddddddd-0000-4000-8000-0000000000b1\"))";
    s.engine_call(Call { command: "footprint_item.add".into(), args: serde_json::json!({ "document": "footprints:TO-92", "text": text }) });
    assert!(!s.engine.as_ref().unwrap().dirty_zones().is_empty(), "the footprint editor does not refill the zones of the board, as KiCad's commit of the footprint editor is not a board editor commit");
}
