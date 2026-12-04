use super::keymap::Action;
use super::model::Units;
use super::{BOARD, FOOTPRINT, State, View};

#[test]
fn toggle_units_switches_between_millimetres_and_the_imperial_unit_that_was_chosen_last() {
    let mut s = State::blank();
    s.doc.cursor.units = Units::Mm;
    s.run(Action::ToggleUnits);
    assert_eq!(s.doc.cursor.units, Units::Inch, "KiCad's first imperial unit is the inch");
    s.run(Action::ToggleUnits);
    assert_eq!(s.doc.cursor.units, Units::Mm);
    s.run(Action::MilUnits);
    assert_eq!(s.doc.cursor.units, Units::Mil);
    s.run(Action::ToggleUnits);
    assert_eq!(s.doc.cursor.units, Units::Mm);
    s.run(Action::ToggleUnits);
    assert_eq!(s.doc.cursor.units, Units::Mil, "the toggle returns to the mils that the user chose");
    s.run(Action::InchUnits);
    assert_eq!(s.doc.cursor.units, Units::Inch);
    s.run(Action::MetricUnits);
    assert_eq!(s.doc.cursor.units, Units::Mm);
    s.run(Action::ToggleUnits);
    assert_eq!(s.doc.cursor.units, Units::Inch);
}

#[test]
fn the_readout_shows_inches_and_polar_coordinates_after_their_actions() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[BOARD].set_viewport([1200.0, 800.0]);
    s.ui.pointer = Some([900.0, 300.0]);
    s.run(Action::InchUnits);
    s.update_readouts();
    assert!(s.cursor.get().ends_with(" in"), "{}", s.cursor.get());
    assert!(!s.cursor.get().contains("theta"));
    s.run(Action::TogglePolarCoords);
    s.update_readouts();
    assert!(s.cursor.get().contains("r ") && s.cursor.get().contains("theta"), "{}", s.cursor.get());
    s.run(Action::TogglePolarCoords);
    s.update_readouts();
    assert!(!s.cursor.get().contains("theta"), "the second press goes back to the cartesian readout");
}

#[test]
fn grid_next_and_grid_previous_step_through_the_grids_of_the_view_and_wrap() {
    let mut s = State::blank();
    s.set_view(View::Board);
    let count = s.ui.grids[BOARD].len();
    assert!(count > 2, "the board has a list of grids");
    s.ui.grid[BOARD] = 0;
    s.run(Action::GridNext);
    assert_eq!(s.ui.grid[BOARD], 1);
    s.run(Action::GridPrev);
    assert_eq!(s.ui.grid[BOARD], 0);
    s.run(Action::GridPrev);
    assert_eq!(s.ui.grid[BOARD], count - 1, "the previous grid of the first one is the last one");
    s.run(Action::GridNext);
    assert_eq!(s.ui.grid[BOARD], 0, "the next grid of the last one is the first one");
}

#[test]
fn help_and_getting_started_open_the_documentation_page_of_the_open_editor_and_the_help_menu_runs_them() {
    use super::palette::Target;
    use super::web_help::address;
    assert_eq!(address(Action::HelpOnline, View::Board).as_deref(), Some("https://go.kicad.org/docs/10.0/en/pcbnew/"));
    assert_eq!(address(Action::HelpOnline, View::Schematic).as_deref(), Some("https://go.kicad.org/docs/10.0/en/eeschema/"));
    assert_eq!(address(Action::HelpOnline, View::Gerber).as_deref(), Some("https://go.kicad.org/docs/10.0/en/gerbview/"));
    assert_eq!(address(Action::GettingStarted, View::Symbol).as_deref(), Some("https://go.kicad.org/docs/10.0/en/getting_started_in_kicad/"));
    assert_eq!(address(Action::GetInvolved, View::Board).as_deref(), Some("https://go.kicad.org/contribute/"));
    assert_eq!(address(Action::Donate, View::Gerber).as_deref(), Some("https://go.kicad.org/app-donate"));
    assert_eq!(address(Action::Copy, View::Board), None);
    assert_eq!(super::web_help::bug_report_address("https://github.com/o/r", "Version: 1
A&B~c"), Some("https://github.com/o/r/issues/new?title=Bug%20report&body=%60%60%60%0AVersion%3A%201%0AA%26B~c%0A%60%60%60".to_owned()));
    assert_eq!(super::web_help::bug_report_address("", "Version: 1"), None);
    let mut opened = State::blank();
    opened.run(Action::ReportBug);
    assert!(opened.ui.toasts.is_empty(), "the action opens the page and shows no message");
    assert_eq!(super::web_help::bug_report_address(super::web_help::TRACKER, "v").as_deref(), Some("https://github.com/hridaya423/kelvin/issues/new?title=Bug%20report&body=%60%60%60%0Av%0A%60%60%60"));
    let mut s = State::blank();
    s.run(Action::HelpOnline);
    s.run(Action::GettingStarted);
    s.run(Action::GetInvolved);
    s.run(Action::Donate);
    for found in ["Get Involved", "Donate"] {
        let hits: Vec<_> = super::palette::menubar::groups(&s, found).into_iter().flat_map(|group| group.hits).collect();
        assert!(hits.iter().any(|hit| matches!(hit.target, Target::Command(Action::GetInvolved | Action::Donate)) && hit.disabled.is_none()), "the Help menu entry {found} runs its command: {hits:?}");
    }
    let hits: Vec<_> = super::palette::menubar::groups(&s, "Getting Started").into_iter().flat_map(|group| group.hits).collect();
    assert!(hits.iter().any(|hit| hit.target == Target::Command(Action::GettingStarted) && hit.disabled.is_none()), "the Help menu entry runs the command: {hits:?}");
}

#[test]
fn zoom_fit_objects_frames_the_objects_of_the_schematic_and_not_its_page() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    let (lo, hi) = s.objects_extent().expect("the schematic has objects");
    let page = s.sheets.as_ref().unwrap().page_size;
    assert!((hi.x - lo.x) < page.x || (hi.y - lo.y) < page.y, "the objects fill less than the page: {lo:?} {hi:?} against {page:?}");
    s.run(Action::ZoomFitObjects);
}

#[test]
fn a_menu_entry_without_a_command_is_disabled_with_its_reason_and_report_bug_has_its_command() {
    use super::palette::Target;
    let s = State::blank();
    assert_eq!(super::palette::enable::disabled(&s, &Target::Menu("common.SuiteControl.noSuchCommand")), Some("Kelvin does not have this command yet."));
    let hits: Vec<_> = super::palette::menubar::groups(&s, "Report").into_iter().flat_map(|group| group.hits).collect();
    assert!(hits.iter().any(|hit| hit.target == Target::Command(Action::ReportBug) && hit.disabled.is_none()), "the Help menu entry runs the command: {hits:?}");
}

#[test]
fn the_3d_viewer_zooms_in_and_out_about_its_centre_and_refresh_changes_nothing() {
    let viewer = || {
        let mut s = State::blank();
        s.set_view(View::Board3d);
        s
    };
    let mut s = viewer();
    let start = s.viewer3d.camera.zoom;
    assert!(s.run_3d(Action::V3dZoomInCenter));
    assert!(s.viewer3d.camera.zoom_t1 < start, "Zoom In moves the target zoom closer: {} of {start}", s.viewer3d.camera.zoom_t1);
    let mut s = viewer();
    s.viewer3d.camera.zoom = 0.5;
    assert!(s.run_3d(Action::V3dZoomOutCenter));
    assert!(s.viewer3d.camera.zoom_t1 > 0.5, "Zoom Out moves it away: {}", s.viewer3d.camera.zoom_t1);
    let mut s = viewer();
    let before = (s.viewer3d.camera.zoom, s.viewer3d.camera.zoom_t1);
    assert!(s.run_3d(Action::ZoomRedraw));
    assert_eq!(before, (s.viewer3d.camera.zoom, s.viewer3d.camera.zoom_t1), "Refresh redraws the frame and leaves the camera");
}

#[test]
fn f5_refreshes_the_two_d_editors_and_leaves_the_view_and_the_selection() {
    use super::keymap::{Keymap, Preset};
    for preset in [Preset::KiCad, Preset::Kelvin] {
        let keys: &[&str] = if cfg!(target_os = "macos") && preset == Preset::KiCad { &["⌘", "R"] } else { &["F5"] };
        assert_eq!(Keymap::new(preset).caps(Action::ZoomRedraw), keys, "KiCad's refresh key of this platform; the Kelvin preset keeps F5");
    }
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[BOARD].set_viewport([1200.0, 800.0]);
    let id = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
    s.set_selection([id].into_iter().collect());
    let destination = s.canvases[BOARD].destination();
    s.run(Action::ZoomRedraw);
    assert_eq!(s.canvases[BOARD].destination(), destination, "the view stays");
    assert!(s.selected.contains(&id), "the selection stays");
    assert!(s.pcb.is_some(), "the scene is built again");
}

#[test]
fn the_zoom_tool_zooms_to_the_dragged_rectangle_and_escape_ends_it() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[BOARD].set_viewport([1200.0, 800.0]);
    let before = s.canvases[BOARD].points_per_nm;
    s.run(Action::ZoomTool);
    assert!(matches!(s.tools.active, Some(super::tools::Active::ZoomArea)), "the tool waits for a drag");
    super::tools::cancel(&mut s);
    assert!(s.tools.active.is_none(), "Escape ends the tool");
    s.run(Action::ZoomTool);
    super::tools::finish_zoom_area(&mut s, [500.0, 300.0], [700.0, 450.0]);
    assert!(s.tools.active.is_none(), "the tool ends with the zoom");
    let (_, after) = s.canvases[BOARD].destination();
    assert!(after > before * 2.0, "a rectangle of a sixth of the view zooms in: {before} to {after}");
}

#[test]
fn the_fast_grid_actions_select_the_two_grids_of_the_settings_and_the_cycle_alternates_between_them() {
    let mut s = State::blank();
    s.set_view(View::Board);
    s.ui.pcbnew.base.window.inner.grid.fast_grid_1 = 3;
    s.ui.pcbnew.base.window.inner.grid.fast_grid_2 = 6;
    s.run(Action::GridFast2);
    assert_eq!(s.ui.grid[BOARD], 6);
    s.run(Action::GridFast1);
    assert_eq!(s.ui.grid[BOARD], 3);
    s.run(Action::GridFastCycle);
    assert_eq!(s.ui.grid[BOARD], 6, "from the first fast grid the cycle goes to the second");
    s.run(Action::GridFastCycle);
    assert_eq!(s.ui.grid[BOARD], 3);
    s.ui.grid[BOARD] = 9;
    s.run(Action::GridFastCycle);
    assert_eq!(s.ui.grid[BOARD], 3, "from any other grid the cycle goes to the first");
    s.ui.pcbnew.base.window.inner.grid.fast_grid_1 = 999;
    s.run(Action::GridFast1);
    assert_eq!(s.ui.grid[BOARD], s.ui.grids[BOARD].len() - 1, "an index past the list takes the last grid");
}

#[test]
fn show_grid_draws_the_grid_of_the_editor_and_the_action_hides_and_shows_it_again() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[BOARD].set_viewport([1200.0, 800.0]);
    assert!(super::tools::grid(&s).is_some(), "the grid shows by default (window.grid.show is true in KiCad)");
    s.run(Action::ToggleGrid);
    assert!(super::tools::grid(&s).is_none(), "the action hides it");
    assert!(!s.ui.pcbnew.base.window.inner.grid.show && s.ui.eeschema.base.window.inner.grid.show, "each editor keeps its own flag");
    s.run(Action::ToggleGrid);
    assert!(super::tools::grid(&s).is_some());
    for style in [0, 1, 2] {
        s.ui.pcbnew.base.window.inner.grid.style = style;
        assert!(super::tools::grid(&s).is_some(), "style {style}");
    }
    s.set_view(View::Gerber);
    assert!(super::tools::grid(&s).is_none(), "no Gerber layer open, no viewport yet");
}

#[test]
fn the_pan_actions_move_the_view_ten_grid_steps_and_center_on_cursor_puts_the_pointer_at_the_middle() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[BOARD].set_viewport([1200.0, 800.0]);
    let step = 10.0 * s.grid() as f64;
    let start = s.canvases[BOARD].center;
    s.run(Action::PanRight);
    s.run(Action::PanDown);
    let center = s.canvases[BOARD].center;
    let mirror = if s.canvases[BOARD].scene.mirror { -1.0 } else { 1.0 };
    assert_eq!(center[0] - start[0], mirror * step, "pan right moves the view along the screen's right");
    assert_eq!(center[1] - start[1], step);
    s.run(Action::PanLeft);
    s.run(Action::PanUp);
    assert_eq!(s.canvases[BOARD].center, start, "the opposite pans undo them");

    s.run(Action::CenterSelection);
    assert_eq!(s.canvases[BOARD].center, start, "no selection leaves the view where it is");
    s.ui.pointer = Some([900.0, 200.0]);
    let at = super::tools::pointer_snapped(&s).unwrap();
    s.run(Action::CenterOnCursor);
    assert_eq!(s.canvases[BOARD].center, [f64::from(at.x), f64::from(at.y)]);
}

#[test]
fn the_cursor_keys_move_the_pointer_one_grid_step_ten_with_control_and_pan_at_the_edge() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[BOARD].set_viewport([1200.0, 800.0]);
    s.ui.pointer = Some([600.0, 400.0]);
    let start = super::tools::pointer_snapped(&s).unwrap();
    let grid = s.grid() as i32;
    s.run(Action::CursorStep(1, 0, false));
    let right = super::tools::pointer_snapped(&s).unwrap();
    assert_eq!((right.x - start.x, right.y - start.y), (grid, 0), "one grid step to the right");
    s.run(Action::CursorStep(0, 1, true));
    let down = super::tools::pointer_snapped(&s).unwrap();
    assert_eq!((down.x - right.x, down.y - right.y), (0, 10 * grid), "ten steps down with Control");
    s.run(Action::CursorStep(-1, 0, false));
    s.run(Action::CursorStep(0, -1, true));
    assert_eq!(super::tools::pointer_snapped(&s).unwrap(), start, "the opposite keys go back");

    s.ui.pointer = Some([1199.0, 400.0]);
    let before = s.canvases[BOARD].center;
    s.run(Action::CursorStep(1, 0, true));
    assert_ne!(s.canvases[BOARD].center, before, "a step past the edge pans the view");
    let point = s.ui.pointer.unwrap();
    assert!(point[0] >= 0.0 && point[0] <= 1200.0, "the pointer stays in the view: {point:?}");
}

#[test]
fn the_crosshairs_show_while_a_tool_runs_or_when_always_shown_and_the_mode_actions_set_their_shape() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[BOARD].set_viewport([1200.0, 800.0]);
    s.ui.pointer = Some([600.0, 400.0]);
    assert!(super::tools::window(&s).unwrap().cursor.always_show_cursor, "KiCad shows the crosshairs by default");
    assert!(super::tools::cursor(&s).is_some());
    s.run(Action::ToggleCursor);
    assert!(super::tools::cursor(&s).is_none(), "the selection tool draws no crosshairs when the setting is off");
    s.run(Action::ToggleCursor);
    assert!(super::tools::window(&s).unwrap().cursor.always_show_cursor);
    assert!(super::tools::cursor(&s).is_some(), "Always Show Crosshairs draws them");
    s.run(Action::ToggleCursor);
    assert!(super::tools::cursor(&s).is_none());
    s.run(Action::Cursor45Crosshairs);
    assert_eq!(super::tools::window(&s).unwrap().cursor.cross_hair_mode, 2);
    s.run(Action::CursorFullCrosshairs);
    assert_eq!(super::tools::window(&s).unwrap().cursor.cross_hair_mode, 1);
    s.run(Action::CursorSmallCrosshairs);
    assert_eq!(super::tools::window(&s).unwrap().cursor.cross_hair_mode, 0);
    s.run(Action::ZoomTool);
    assert!(super::tools::cursor(&s).is_some(), "a running tool draws them");
    s.ui.pointer = None;
    assert!(super::tools::cursor(&s).is_none(), "no pointer in the view, no crosshairs");
}

#[test]
fn the_footprint_and_symbol_editors_keep_their_grid_and_crosshair_settings_in_their_own_files() {
    use crate::dialogs::write_app_settings;
    use kelvin_engine::settings::eeschema_settings::new_eeschema_settings;
    use kelvin_engine::settings::footprint_editor_settings::new_footprint_editor_settings;
    use kelvin_engine::settings::pcbnew_settings::new_pcbnew_settings;
    use kelvin_engine::settings::symbol_editor_settings::new_symbol_editor_settings;

    let dir = std::env::temp_dir().join(format!("kelvin-editor-windows-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = State::blank();
    s.set_view(View::Footprint);
    s.run(Action::ToggleGrid);
    s.run(Action::Cursor45Crosshairs);
    s.set_view(View::Symbol);
    s.run(Action::ToggleGrid);
    s.run(Action::CursorFullCrosshairs);
    write_app_settings(new_pcbnew_settings, &s.ui.pcbnew, &dir);
    write_app_settings(new_footprint_editor_settings, &s.ui.footprint_editor, &dir);
    write_app_settings(new_eeschema_settings, &s.ui.eeschema, &dir);
    write_app_settings(new_symbol_editor_settings, &s.ui.symbol_editor, &dir);
    let read = |file: &str| -> serde_json::Value { serde_json::from_str(&std::fs::read_to_string(dir.join(file)).unwrap()).unwrap() };
    let saved = [read("fpedit.json"), read("pcbnew.json"), read("symbol_editor.json"), read("eeschema.json")];
    std::fs::remove_dir_all(&dir).unwrap();
    let window = |file: &serde_json::Value| (file["window"]["grid"]["show"].clone(), file["window"]["cursor"]["cross_hair_mode"].clone());
    assert_eq!(window(&saved[0]), (false.into(), 2.into()), "the footprint editor file holds its own flags");
    assert_eq!(window(&saved[1]), (true.into(), 0.into()), "the board editor file is unchanged");
    assert_eq!(window(&saved[2]), (false.into(), 1.into()), "the symbol editor file holds its own flags");
    assert_eq!(window(&saved[3]), (true.into(), 0.into()), "the schematic editor file is unchanged");
}

#[test]
fn draw_bounding_boxes_toggles_only_with_the_advanced_key_and_boxes_the_visible_items() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[BOARD].set_viewport([1200.0, 800.0]);
    s.run(Action::ToggleBoundingBoxes);
    assert!(!s.ui.bounding_boxes && super::tools::bounding_boxes(&s).is_empty(), "without the key DrawBoundingBoxes the action does nothing");
    s.ui.advanced.draw_bounding_boxes = true;
    s.run(Action::ToggleBoundingBoxes);
    assert!(s.ui.bounding_boxes);
    let shown = super::tools::bounding_boxes(&s);
    assert!(shown.len() > 100, "the boxes of the visible items and footprints: {}", shown.len());
    let hulls = super::tools::bounding_hulls(&s);
    assert!(!hulls.is_empty() && hulls.iter().all(|(points, color)| points.len() >= 3 && color.r == 0.0 && color.g == 1.0 && color.b == 1.0), "each painted footprint draws its bounding hull in cyan: {}", hulls.len());
    s.run(Action::ToggleBoundingBoxes);
    assert!(super::tools::bounding_boxes(&s).is_empty() && super::tools::bounding_hulls(&s).is_empty(), "a second press hides them");
}

#[test]
fn draw_bounding_boxes_boxes_the_pads_and_graphics_of_the_footprint_editor() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    s.canvases[FOOTPRINT].set_viewport([1200.0, 800.0]);
    s.ui.advanced.draw_bounding_boxes = true;
    s.run(Action::ToggleBoundingBoxes);
    let shown = super::tools::bounding_boxes(&s);
    assert!(shown.len() >= 4, "the boxes of three pads, the outline and the footprint: {}", shown.len());
    assert!(shown.iter().any(|(_, color)| color.r == 1.0 && color.g == 0.0 && color.b == 1.0), "the footprint gets the magenta box");
}

#[test]
fn the_bounding_box_entry_of_the_toolbar_flyout_shows_only_with_the_advanced_key_and_is_checked_while_the_boxes_show() {
    let mut s = State::blank();
    s.set_view(View::Board);
    let entry = |s: &State| {
        super::palette::menu::flyout_rows(s, &super::board_strip::BOARD_FLYOUT).into_iter().find_map(|row| match row {
            super::palette::menu::Row::Submenu { title: "Display", rows } => rows.into_iter().find_map(|row| match row {
                super::palette::menu::Row::Item { label, checked, .. } if label == "Draw Bounding Boxes" => Some(checked),
                _ => None,
            }),
            _ => None,
        })
    };
    assert_eq!(entry(&s), None, "hidden without the advanced key");
    s.ui.advanced.draw_bounding_boxes = true;
    assert_eq!(entry(&s), Some(Some(false)));
    s.run(Action::ToggleBoundingBoxes);
    assert_eq!(entry(&s), Some(Some(true)));
}

#[test]
fn draw_bounding_boxes_boxes_the_items_of_the_schematic_and_a_selected_item_gets_the_red_of_kicad() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.canvases[super::SHEET].set_viewport([1200.0, 800.0]);
    s.ui.advanced.draw_bounding_boxes = true;
    assert!(super::tools::bounding_boxes(&s).is_empty());
    s.run(Action::ToggleBoundingBoxes);
    let shown = super::tools::bounding_boxes(&s);
    let items = s.sheets.as_ref().unwrap().items.len();
    assert!(shown.len() > items, "a symbol adds the boxes of its pins and fields to the box of its body: {} boxes for {items} items", shown.len());
    assert!(shown.iter().all(|(_, color)| color.r == 0.2 && color.g == 0.2), "unselected items take the grey of KiCad");
    let id = s.sheets.as_ref().unwrap().items[0].uuid;
    s.selected.insert(id);
    let red = super::tools::bounding_boxes(&s).iter().filter(|(_, color)| color.r == 1.0).count();
    assert!(red >= 1, "the selected item takes the red of KiCad, with the pins and fields of a symbol");
    s.canvases[super::SHEET].points_per_nm = 4.0e-5;
    assert!((super::tools::bounding_boxes::line_width(&s) - 3.048).abs() < 1e-3, "3 mils at the zoom of the sheet");
    s.canvases[super::SHEET].points_per_nm = 1.0e-6;
    assert_eq!(super::tools::bounding_boxes::line_width(&s), 1.0, "a thin box keeps one pixel");
}

#[test]
fn show_context_menu_opens_the_menu_of_the_item_under_the_pointer_at_its_window_point() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.canvases[super::SHEET].set_viewport([1200.0, 800.0]);
    s.run(Action::ShowContextMenu);
    assert!(s.palette.menu.is_none(), "without a pointer over the canvas nothing opens");
    let (lo, hi) = {
        let sheets = s.sheets.as_ref().unwrap();
        sheets.bounds_of(&s.canvases[super::SHEET].scene, 0).unwrap()
    };
    let local = super::tools::screen(&s, kelvin_engine::geom::V2::new((lo.x + hi.x) / 2, (lo.y + hi.y) / 2));
    s.ui.pointer = Some(local);
    s.ui.pointer_window = Some([local[0] + 300.0, local[1] + 80.0]);
    s.run(Action::ShowContextMenu);
    let menu = s.palette.menu.as_ref().expect("the menu opens");
    assert_eq!(menu.at, [local[0] + 300.0, local[1] + 80.0], "the menu stands at the window point of the pointer");
    assert!(!s.shown_selection().is_empty(), "the right-mouse-button action selects the item under the pointer first");
    s.palette.menu = None;
    assert!(super::on_key(&mut s, &rune::KeyEvent { key: rune::Key::ContextMenu, mods: rune::Mods::default() }, &mut rune::Tx::default()), "the Menu key is taken");
    assert!(s.palette.menu.is_some(), "the Menu key opens the same menu");
}
