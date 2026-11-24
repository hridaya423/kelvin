use kelvin_engine::pcb::layer::PcbLayerId;
use rune::TextEdit;
use serde_json::Value;

use super::pages::{File, PAGES, Row};
use crate::shell::{State, View};
use crate::shell::inspector::color::Channel;

fn page() -> usize {
    PAGES.iter().position(|page| page.group == "Schematic Editor" && page.title == "Editing Options").expect("the page exists")
}

fn label_of(row: &Row) -> Option<&'static str> {
    match row {
        Row::Check(label, _) | Row::Inverted(label, _) | Row::Flag(label, _, _) | Row::Pick(label, _, _) | Row::Text(label, _) | Row::Swatch(label, _, _) => Some(label),
        Row::Number { label, .. } => Some(label),
        _ => None,
    }
}

fn opened() -> State {
    let mut s = State::blank();
    s.open_preferences();
    s.preferences_page(page());
    s
}

fn row(label: &str) -> usize {
    PAGES[page()].rows.iter().position(|row| label_of(row) == Some(label)).unwrap_or_else(|| panic!("the page has no row {label}"))
}

fn stored(s: &State, path: &str) -> i64 {
    s.preferences.as_ref().unwrap().number_of(File::Eeschema, path)
}

fn flips(s: &mut State, label: &str, path: &str, stored_when_box_on: bool) {
    let index = row(label);
    let (Row::Check(..) | Row::Inverted(..)) = &PAGES[page()].rows[index] else { panic!("{label} is a check box") };
    let box_before = s.preferences.as_ref().unwrap().flag(&PAGES[page()].rows[index], File::Eeschema);
    s.preferences_toggle(page(), index);
    let box_after = s.preferences.as_ref().unwrap().flag(&PAGES[page()].rows[index], File::Eeschema);
    assert_ne!(box_before, box_after, "{label}: the box flips");
    assert_eq!(stored(s, path) != 0, if stored_when_box_on { box_after } else { !box_after }, "{label}: the stored value follows the box");
}

fn typed(s: &mut State, label: &str, text: &str) {
    let index = row(label);
    s.preferences.as_mut().unwrap().edits[page()][index] = TextEdit::new(text);
    s.preferences_edited(page(), index);
}

#[test]
fn the_editing_group_writes_line_mode_arc_mode_and_the_four_options_and_the_drag_box_is_inverted() {
    let mut s = opened();
    for mode in 0..=2 {
        s.preferences_pick(page(), row("Line drawing mode"), mode);
        assert_eq!(stored(&s, "drawing.line_mode"), mode);
        s.preferences_pick(page(), row("Arc editing mode"), mode);
        assert_eq!(stored(&s, "editing.arc_edit_mode"), mode);
    }
    assert!(s.preferences.as_ref().unwrap().flag(&PAGES[page()].rows[row("Mouse drag performs Drag (G) operation")], File::Eeschema), "KiCad starts with drag performing Drag, so the box is on");
    assert_eq!(stored(&s, "input.drag_is_move"), 0);
    flips(&mut s, "Mouse drag performs Drag (G) operation", "input.drag_is_move", false);
    assert_eq!(stored(&s, "input.drag_is_move"), 1, "the box off means a drag moves");
    flips(&mut s, "Automatically start wires on unconnected pins", "drawing.auto_start_wires", true);
    flips(&mut s, "<ESC> clears net highlighting", "input.esc_clears_net_highlight", true);
    flips(&mut s, "Automatically annotate symbols", "annotation.automatic", true);
    flips(&mut s, "Allow unconstrained pin swaps", "input.allow_unconstrained_pin_swaps", true);
}

#[test]
fn the_power_symbol_choice_and_the_sheet_colours_are_written_with_their_alpha() {
    let mut s = opened();
    for choice in 0..=2 {
        s.preferences_pick(page(), row("Power Symbols"), choice);
        assert_eq!(stored(&s, "drawing.new_power_symbols"), choice, "Default, Global, Local");
    }
    for (label, path) in [("Sheet border", "drawing.default_sheet_border_color"), ("Sheet background", "drawing.default_sheet_background_color")] {
        s.press_preference_swatch(page(), row(label));
        let picker = s.ui.layer_picker.as_mut().expect("the swatch opens the colour picker");
        *picker.field(Channel::Hex) = TextEdit::new("#33669940");
        picker.edited(Channel::Hex);
        s.apply_preference_color();
        let written = s.preferences.as_ref().unwrap().json(File::Eeschema, path).and_then(kelvin_engine::settings::color4d::Color4d::from_json).expect("the colour is stored");
        assert!((written.a - 0.25).abs() < 0.01 && (written.r - 0.2).abs() < 0.01 && (written.b - 0.6).abs() < 0.01, "{label}: the colour keeps its opacity: {written:?}");
    }
}

#[test]
fn the_field_autoplace_group_writes_its_three_switches() {
    let mut s = opened();
    flips(&mut s, "Automatically place symbol fields", "autoplace_fields.enable", true);
    flips(&mut s, "Allow field autoplace to change justification", "autoplace_fields.allow_rejustify", true);
    flips(&mut s, "Always align autoplaced fields to the 50 mil grid", "autoplace_fields.align_to_grid", true);
}

#[test]
fn the_repeated_items_group_writes_the_pitch_in_mils_and_the_label_step() {
    let mut s = opened();
    assert_eq!((stored(&s, "drawing.default_repeat_offset_x"), stored(&s, "drawing.default_repeat_offset_y"), stored(&s, "drawing.repeat_label_increment")), (0, 100, 1), "KiCad defaults");
    typed(&mut s, "Horizontal pitch", "150");
    typed(&mut s, "Vertical pitch", "-50");
    typed(&mut s, "Label increment", "2");
    assert_eq!((stored(&s, "drawing.default_repeat_offset_x"), stored(&s, "drawing.default_repeat_offset_y"), stored(&s, "drawing.repeat_label_increment")), (150, -50, 2));
    typed(&mut s, "Horizontal pitch", "wide");
    assert_eq!(s.preferences.as_ref().unwrap().invalid.len(), 1, "a word is refused");
}

#[test]
fn the_symbol_chooser_group_writes_the_footprint_preview_and_the_rescue_switch() {
    let mut s = opened();
    flips(&mut s, "Show footprint previews in Symbol Chooser", "appearance.footprint_preview", true);
    flips(&mut s, "Never show Rescue Symbols tool", "system.never_show_rescue_dialog", true);
    assert!(s.preferences.as_ref().unwrap().touched[File::Eeschema as usize]);
    let text = s.preferences.as_ref().unwrap().json(File::Eeschema, "drawing.line_mode").and_then(Value::as_i64);
    assert_eq!(text, Some(1), "an untouched setting keeps its default");
}

#[test]
fn the_selection_group_of_the_display_options_notes_where_the_selection_color_lives() {
    let display = PAGES.iter().find(|page| page.group == "Schematic Editor" && page.title == "Display Options").expect("the page exists");
    let thickness = display.rows.iter().position(|row| label_of(row) == Some("Selection thickness")).expect("the row exists");
    let Row::Note(note) = &display.rows[thickness + 1] else { panic!("the note follows the thickness") };
    assert_eq!(*note, "(selection color can be edited in the \"Colors\" page)");
    assert_eq!(display.rows[thickness + 1].label(), None, "a note is no setting");
}

#[test]
fn the_grid_and_cursor_rows_of_the_gal_panel_are_on_the_display_page_of_each_editor_and_write_the_file_of_that_editor() {
    let mut s = State::blank();
    s.open_preferences();
    for (group, file) in [("PCB Editor", File::Pcbnew), ("Schematic Editor", File::Eeschema), ("Symbol Editor", File::SymbolEditor), ("Gerber Viewer", File::Gerbview), ("Footprint Editor", File::FootprintEditor), ("Drawing Sheet Editor", File::DrawingSheetEditor)] {
        let page = PAGES.iter().position(|page| page.group == group && page.title == "Display Options").unwrap_or_else(|| panic!("{group} has a Display Options page"));
        let row_of = |path: &str| PAGES[page].rows.iter().position(|row| matches!(row, Row::Pick(_, p, _) | Row::Check(_, p) | Row::Number { path: p, .. } if *p == path)).unwrap_or_else(|| panic!("{group}: no row for {path}"));
        s.preferences_page(page);
        s.preferences_pick(page, row_of("window.grid.style"), 2);
        s.preferences_pick(page, row_of("window.grid.snap"), 1);
        s.preferences_pick(page, row_of("window.cursor.cross_hair_mode"), 2);
        let preferences = s.preferences.as_ref().unwrap();
        let doc = match file {
            File::Pcbnew => &preferences.pcbnew.doc,
            File::Eeschema => &preferences.eeschema.doc,
            File::SymbolEditor => &preferences.symbol_editor.doc,
            File::FootprintEditor => &preferences.footprint_editor.doc,
            File::DrawingSheetEditor => &preferences.pl_editor.doc,
            _ => &preferences.gerbview.doc,
        };
        let numbers: Vec<_> = ["window.grid.style", "window.grid.snap", "window.cursor.cross_hair_mode"].iter().map(|path| doc.get_json(path).and_then(|value| value.as_i64())).collect();
        assert_eq!(numbers, [Some(2), Some(1), Some(2)], "{group}: style small crosses, snap when the grid shows, 45 degree crosshairs");
        let thickness = &PAGES[page].rows[row_of("window.grid.line_width")];
        assert!(matches!(thickness, Row::Number { range: Some((0.5, 10.0)), .. }), "{group}: the thickness runs from 0.5 to 10 as the list of KiCad does");
    }
}

#[test]
fn the_grid_and_cursor_rows_of_the_footprint_editor_page_reach_its_window_settings_when_ok_closes_the_dialog() {
    let mut s = State::blank();
    s.open_preferences();
    let page = PAGES.iter().position(|page| page.group == "Footprint Editor" && page.title == "Display Options").expect("the page exists");
    let row_of = |path: &str| PAGES[page].rows.iter().position(|row| matches!(row, Row::Pick(_, p, _) | Row::Check(_, p) | Row::Number { path: p, .. } if *p == path)).unwrap_or_else(|| panic!("no row for {path}"));
    s.preferences_page(page);
    s.preferences_pick(page, row_of("window.grid.style"), 1);
    s.preferences_pick(page, row_of("window.cursor.cross_hair_mode"), 1);
    assert_eq!(s.ui.footprint_editor.base.window.inner.grid.style, 0, "the editor keeps its value until OK");
    s.preferences_ok();
    let window = &s.ui.footprint_editor.base.window.inner;
    assert_eq!((window.grid.style, window.cursor.cross_hair_mode), (1, 1));
    assert_eq!(s.ui.pcbnew.base.window.inner.grid.style, 0, "the PCB editor keeps its own");
}

#[test]
fn the_footprint_editor_pages_write_editing_origin_and_grid_settings_to_its_file_and_the_readout_follows_the_axes() {
    use crate::shell::View;
    let mut s = State::blank();
    s.open_preferences();
    let page_of = |title: &str| PAGES.iter().position(|page| page.group == "Footprint Editor" && page.title == title).unwrap_or_else(|| panic!("no page {title}"));
    let row_of = |page: usize, label: &str| PAGES[page].rows.iter().position(|row| row.label() == Some(label)).unwrap_or_else(|| panic!("no row {label}"));
    let pcb_magnetic_pads = s.ui.pcbnew.editing_magnetic_pads;
    let (editing, origin, grids) = (page_of("Editing Options"), page_of("Origin & Axes"), page_of("Grids"));
    assert!(PAGES[grids].rows.iter().all(|row| !matches!(row, Row::Check(_, path) | Row::Grid(_, path) if path.contains("override_wires") || path.contains("override_vias"))), "the footprint editor hides the track and via overrides");
    s.preferences_page(editing);
    s.preferences_toggle(editing, row_of(editing, "Snap to pads"));
    s.preferences_toggle(editing, row_of(editing, "Constrain actions to H, V, 45 degrees"));
    s.preferences_toggle(editing, row_of(editing, "Snap to graphics"));
    s.preferences_page(origin);
    s.preferences_toggle(origin, row_of(origin, "X axis increases left"));
    s.preferences_page(grids);
    s.preferences_toggle(grids, row_of(grids, "Override the grid of text"));
    s.preferences_pick(grids, row_of(grids, "Grid 1 (Alt+1)"), 2);
    assert_eq!(s.ui.footprint_editor.editing_magnetic_pads, 2, "the editor keeps its value until OK");
    s.preferences_ok();
    let settings = &s.ui.footprint_editor;
    assert_eq!((settings.editing_magnetic_pads, settings.editing_fp_angle_snap_mode, settings.editing_magnetic_graphics), (0, 0, false));
    assert!(settings.origin_invert_x_axis && settings.base.window.inner.grid.override_text);
    assert_eq!(settings.base.window.inner.grid.fast_grid_1, 2);
    assert_eq!(s.ui.pcbnew.editing_magnetic_pads, pcb_magnetic_pads, "the PCB editor keeps its own");
    s.ui.view = View::Footprint;
    assert!(s.display_origin_transforms().invert_x && !s.display_origin_transforms().invert_y);
}

#[test]
fn the_drawing_sheet_editor_page_sets_its_own_grid_and_the_editor_draws_it_in_that_style() {
    let mut s = State::blank();
    s.open_preferences();
    let page = PAGES.iter().position(|page| page.group == "Drawing Sheet Editor" && page.title == "Display Options").expect("the page exists");
    let row_of = |path: &str| PAGES[page].rows.iter().position(|row| matches!(row, Row::Pick(_, p, _) | Row::Check(_, p) | Row::Number { path: p, .. } if *p == path)).unwrap_or_else(|| panic!("no row for {path}"));
    s.preferences_page(page);
    s.preferences_pick(page, row_of("window.grid.style"), 1);
    s.preferences_ok();
    assert_eq!(s.ui.pl_editor.base.window.inner.grid.style, 1);
    assert_eq!(s.ui.footprint_editor.base.window.inner.grid.style, 0, "the footprint editor keeps its own");
    s.canvases[crate::shell::SHEET].set_viewport([800.0, 600.0]);
    s.ui.pl_editor.base.window.inner.grid.show = false;
    assert!(crate::shell::drawing_sheet_editor::grid_overlay(&s).is_none(), "a hidden grid draws nothing");
    s.ui.pl_editor.base.window.inner.grid.show = true;
    assert!(crate::shell::drawing_sheet_editor::grid_overlay(&s).is_some(), "a shown grid draws its lines");
}

#[test]
fn the_drawing_sheet_editor_takes_the_snap_and_the_crosshair_rows_of_its_page() {
    use crate::shell::drawing_sheet_editor::{cursor_overlay, snap};
    let mut s = State::blank();
    s.canvases[crate::shell::SHEET].set_viewport([800.0, 600.0]);
    s.canvases[crate::shell::SHEET].points_per_nm = 0.0137;
    s.ui.pointer = Some([403.0, 277.0]);
    s.ui.pl_editor.base.window.inner.grid.snap = 0;
    let on_grid = snap(&s, [403.0, 277.0]);
    s.ui.pl_editor.base.window.inner.grid.snap = 2;
    let free = snap(&s, [403.0, 277.0]);
    assert_ne!(on_grid, free, "Never snaps to the fine step of the free pointer and not to the grid");
    s.ui.pl_editor.base.window.inner.grid.show = false;
    s.ui.pl_editor.base.window.inner.grid.snap = 1;
    assert_eq!(snap(&s, [403.0, 277.0]), free, "snapping only when the grid shows leaves a hidden grid alone");
    s.ui.pl_editor.base.window.inner.grid.show = true;
    assert_eq!(snap(&s, [403.0, 277.0]), on_grid);
    s.ui.pl_editor.base.window.inner.cursor.always_show_cursor = false;
    assert!(cursor_overlay(&s).is_none(), "no crosshairs without a tool or the setting");
    s.ui.pl_editor.base.window.inner.cursor.always_show_cursor = true;
    assert!(cursor_overlay(&s).is_some());
}

#[test]
fn the_grid_list_adds_edits_moves_and_removes_grids_and_keeps_the_choices_on_their_grids() {
    let mut s = State::blank();
    s.open_preferences();
    let page = PAGES.iter().position(|page| page.group == "PCB Editor" && page.title == "Grids").expect("the page exists");
    s.preferences_page(page);
    let list = |s: &State| s.preferences.as_ref().unwrap().grid_names(File::Pcbnew);
    let number = |s: &State, path: &str| s.preferences.as_ref().unwrap().number_of(File::Pcbnew, path);
    let first = list(&s);
    let fast = number(&s, "window.grid.fast_grid_1") as usize;
    let chosen = first[fast].clone();
    s.grid_list_add();
    crate::preferences::grid_list::x_of(&mut s).clone_from(&TextEdit::new("5000"));
    s.grid_form_ok();
    assert_eq!(s.preferences.as_ref().unwrap().grid_form.as_ref().unwrap().error.as_deref(), Some("Grid size X out of range."));
    crate::preferences::grid_list::x_of(&mut s).clone_from(&TextEdit::new("0.75"));
    crate::preferences::grid_list::name_of(&mut s).clone_from(&TextEdit::new("Test"));
    s.grid_form_ok();
    let added = list(&s);
    assert_eq!(added.len(), first.len() + 1);
    assert_eq!(added[number(&s, "window.grid.last_size_idx") as usize], "Test: 0.7500 mm (29.53 mils)", "the new grid goes in at the current grid and becomes it");
    assert_eq!(added[number(&s, "window.grid.fast_grid_1") as usize], chosen, "Grid 1 stays on its grid");
    s.grid_list_add();
    crate::preferences::grid_list::x_of(&mut s).clone_from(&TextEdit::new("0.75"));
    crate::preferences::grid_list::name_of(&mut s).clone_from(&TextEdit::new("Test"));
    s.grid_form_ok();
    assert_eq!(s.preferences.as_ref().unwrap().grid_form.as_ref().unwrap().error.as_deref(), Some("Grid size '0.7500 mm' already exists."));
    s.grid_form_cancel();
    let at = added.iter().position(|name| name == "Test: 0.7500 mm (29.53 mils)").unwrap();
    s.grid_list_select(at);
    s.grid_list_edit();
    s.grid_form_linked();
    crate::preferences::grid_list::y_of(&mut s).clone_from(&TextEdit::new("1.5"));
    s.grid_form_ok();
    assert_eq!(list(&s)[at], "Test: 0.7500 mm x 1.5000 mm (29.53 mils x 59.06 mils)");
    s.grid_list_move(false);
    assert_eq!(list(&s)[at + 1], "Test: 0.7500 mm x 1.5000 mm (29.53 mils x 59.06 mils)");
    s.grid_list_move(true);
    s.grid_list_move(false);
    assert_eq!(list(&s)[number(&s, "window.grid.fast_grid_1") as usize], chosen);
    s.grid_list_remove();
    assert_eq!(list(&s), first, "removing the new grid gives the first list back");
    assert_eq!(list(&s)[number(&s, "window.grid.fast_grid_1") as usize], chosen);
    assert_eq!(number(&s, "window.grid.last_size_idx"), 0, "a choice on a removed grid falls back to the first grid");
}

#[test]
fn edit_grids_opens_the_grids_page_of_the_editor_of_the_view() {
    use crate::shell::View;
    use crate::shell::keymap::Action;
    for (view, group) in [(View::Board, "PCB Editor"), (View::Schematic, "Schematic Editor"), (View::Symbol, "Symbol Editor"), (View::Footprint, "Footprint Editor"), (View::Gerber, "Gerber Viewer")] {
        let mut s = State::blank();
        s.ui.view = view;
        s.run(Action::EditGrids);
        let page = &PAGES[s.preferences.as_ref().expect("the preferences open").page];
        assert_eq!((page.group, page.title), (group, "Grids"), "{view:?}");
    }
    let mut s = State::blank();
    s.ui.view = View::Board3d;
    s.run(Action::EditGrids);
    assert!(s.preferences.is_none(), "the 3D viewer has no grid");
}

#[test]
fn the_grid_form_takes_and_shows_the_unit_of_the_editor() {
    use crate::shell::model::Units;
    let mut s = State::blank();
    s.doc.cursor.units = Units::Mil;
    s.open_preferences();
    let page = PAGES.iter().position(|page| page.group == "PCB Editor" && page.title == "Grids").expect("the page exists");
    s.preferences_page(page);
    s.grid_list_add();
    crate::preferences::grid_list::x_of(&mut s).clone_from(&TextEdit::new("50"));
    s.grid_form_ok();
    let at = s.preferences.as_ref().unwrap().number_of(File::Pcbnew, "window.grid.last_size_idx") as usize;
    assert_eq!(s.preferences.as_ref().unwrap().grid_names(File::Pcbnew)[at], "50.00 mils (1.2700 mm)", "50 mils is the grid of 1.27 mm, listed in the unit of the editor with the other unit in brackets");
    s.preferences.as_mut().unwrap().grid_units = vec![(File::Pcbnew, Units::Mm)];
    assert_eq!(s.preferences.as_ref().unwrap().grid_names(File::Pcbnew)[at], "1.2700 mm (50.00 mils)", "the list follows the unit of the editor");
    s.preferences.as_mut().unwrap().grid_units = vec![(File::Pcbnew, Units::Mil)];
    s.grid_list_select(at);
    s.grid_list_edit();
    assert_eq!(crate::preferences::grid_list::x_of(&mut s).text, "50", "the form shows the grid in mils");
}

#[test]
fn each_editor_keeps_its_own_unit_and_its_grid_form_takes_the_unit_of_its_editor() {
    use crate::shell::model::Units;
    let mut s = State::blank();
    s.set_view(View::Board);
    s.doc.cursor.units = Units::Mil;
    s.set_view(View::Schematic);
    assert_eq!(s.doc.cursor.units, Units::Mm, "the schematic editor has its own unit");
    s.set_view(View::Board);
    assert_eq!(s.doc.cursor.units, Units::Mil, "the board editor gets its unit back");
    s.set_view(View::Schematic);
    s.open_preferences();
    assert_eq!(s.preferences.as_ref().unwrap().units_of(File::Pcbnew), Units::Mil);
    assert_eq!(s.preferences.as_ref().unwrap().units_of(File::Eeschema), Units::Mm);
    let sheet = PAGES.iter().position(|page| page.group == "Schematic Editor" && page.title == "Grids").expect("the page exists");
    s.preferences_page(sheet);
    s.grid_list_add();
    crate::preferences::grid_list::x_of(&mut s).clone_from(&TextEdit::new("2"));
    s.grid_form_ok();
    let names = s.preferences.as_ref().unwrap().grid_names(File::Eeschema);
    assert!(names.iter().any(|name| name.starts_with("2.00 mm")), "2 in the schematic form is 2 mm, not 2 mils: {names:?}");
    let board = PAGES.iter().position(|page| page.group == "PCB Editor" && page.title == "Grids").expect("the page exists");
    s.preferences_page(board);
    s.grid_list_add();
    crate::preferences::grid_list::x_of(&mut s).clone_from(&TextEdit::new("2"));
    s.grid_form_ok();
    let names = s.preferences.as_ref().unwrap().grid_names(File::Pcbnew);
    assert!(names.iter().any(|name| name.starts_with("2.00 mils")), "2 in the board form is 2 mils: {names:?}");
}

#[test]
fn the_symbol_editor_colors_page_writes_the_use_schematic_colors_switch_and_the_theme_to_the_symbol_editor_file() {
    let mut s = State::blank();
    s.open_preferences();
    let page = PAGES.iter().position(|page| page.group == "Colors" && page.title == "Symbol Editor").expect("the Colors group has a Symbol Editor page");
    s.preferences_page(page);
    assert_eq!(s.preferences.as_ref().unwrap().symbol_editor.doc.get_json("use_eeschema_color_settings").and_then(|value| value.as_bool()), Some(true), "the schematic theme is the default");
    s.preferences_toggle(page, 0);
    s.preferences_name(page, 1, "_builtin_classic");
    let doc = &s.preferences.as_ref().unwrap().symbol_editor.doc;
    assert_eq!(doc.get_json("use_eeschema_color_settings").and_then(|value| value.as_bool()), Some(false));
    assert_eq!(doc.get_json("appearance.color_theme").and_then(|value| value.as_str().map(str::to_owned)).as_deref(), Some("_builtin_classic"));
    let directory = std::env::temp_dir().join(format!("kelvin-sym-colors-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    assert!(s.preferences.as_mut().unwrap().symbol_editor.save_to_file(Some(&directory), true));
    let written = std::fs::read_to_string(directory.join("symbol_editor.json")).unwrap();
    assert!(written.contains("\"use_eeschema_color_settings\": false") && written.contains("\"color_theme\": \"_builtin_classic\""), "{written}");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_symbol_editor_colors_page_offers_the_user_theme_only_when_the_user_has_one() {
    let mut s = State::blank();
    s.open_preferences();
    let page = PAGES.iter().position(|page| page.group == "Colors" && page.title == "Symbol Editor").unwrap();
    s.preferences_page(page);
    let offered = |s: &State| s.preferences.as_ref().unwrap().colors.palettes.contains(&crate::theme::LayerPalette::User);
    assert!(!offered(&s), "a user without a theme of their own sees two themes");
    s.ui.user_theme = Some(Default::default());
    s.refresh_preference_colors();
    assert!(offered(&s), "the theme of the user is offered");
    s.preferences_toggle(page, 0);
    s.preferences_name(page, 1, "_user");
    let doc = &s.preferences.as_ref().unwrap().symbol_editor.doc;
    assert_eq!(doc.get_json("appearance.color_theme").and_then(|value| value.as_str().map(str::to_owned)).as_deref(), Some("_user"));
}

#[test]
fn the_defaults_pages_of_the_footprint_editor_write_graphics_dimension_and_field_defaults() {
    let mut s = State::blank();
    s.open_preferences();
    let find = |title: &str| PAGES.iter().position(|page| page.group == "Footprint Editor" && page.title == title).unwrap_or_else(|| panic!("no page {title}"));
    let (graphics, fields) = (find("Graphics Defaults"), find("Footprint Defaults"));
    let row_of = |page: usize, path: &str| PAGES[page].rows.iter().position(|row| matches!(row, Row::Pick(_, p, _) | Row::Check(_, p) | Row::Number { path: p, .. } | Row::Text(_, p) | Row::Name(_, p, _) if *p == path)).unwrap_or_else(|| panic!("no row for {path}"));
    s.preferences_page(graphics);
    let type_in = |s: &mut State, page: usize, index: usize, text: &str| {
        s.preferences.as_mut().unwrap().edits[page][index] = TextEdit::new(text);
        s.preferences_edited(page, index);
    };
    let doc = |s: &State, path: &str| s.preferences.as_ref().unwrap().footprint_editor.doc.get_json(path).cloned();
    assert_eq!(doc(&s, "design_settings.silk_line_width").and_then(|value| value.as_f64()), Some(0.1), "the page shows the default of KiCad");
    type_in(&mut s, graphics, row_of(graphics, "design_settings.silk_line_width"), "0.15");
    s.preferences_pick(graphics, row_of(graphics, "design_settings.dimensions.precision"), 2);
    assert_eq!(doc(&s, "design_settings.silk_line_width").and_then(|value| value.as_f64()), Some(0.15));
    assert_eq!(doc(&s, "design_settings.dimensions.precision").and_then(|value| value.as_i64()), Some(2));
    s.preferences_page(fields);
    type_in(&mut s, fields, row_of(fields, "design_settings.default_footprint_text_items.0.0"), "U**");
    assert_eq!(doc(&s, "design_settings.default_footprint_text_items.0.0").as_ref().and_then(|value| value.as_str()), Some("U**"));
    assert_eq!(doc(&s, "design_settings.default_footprint_text_items.0.2").as_ref().and_then(|value| value.as_str()), Some("F.SilkS"), "the layer of the other cells stays");
    s.preferences_page(graphics);
    type_in(&mut s, graphics, row_of(graphics, "design_settings.silk_text_size_h"), "0");
    assert_eq!(doc(&s, "design_settings.silk_text_size_h").and_then(|value| value.as_f64()), Some(0.001), "a text width under 0.001 mm becomes the minimum");
}

#[test]
fn the_text_items_grid_of_the_footprint_defaults_adds_edits_and_deletes_rows() {
    let mut s = State::blank();
    s.open_preferences();
    let items = |s: &State| s.preferences.as_ref().unwrap().footprint_editor.doc.get_json("design_settings.default_footprint_text_items").and_then(|value| value.as_array()).cloned().unwrap();
    assert_eq!(items(&s).len(), 3);
    assert_eq!(s.preferences.as_ref().unwrap().text_items.len(), 1, "the grid lists the rows after the reference and value fields");
    s.preferences_text_item_layer(0, "B.Fab");
    s.preferences_text_item_add();
    assert_eq!(items(&s).len(), 4);
    assert_eq!(items(&s)[3], serde_json::json!(["", true, "B.Fab"]), "a new row takes the layer of the row above it");
    s.preferences.as_mut().unwrap().text_items[1] = TextEdit::new("${DATASHEET}");
    s.preferences_text_item_edited(1);
    assert_eq!(items(&s)[3][0], serde_json::json!("${DATASHEET}"));
    s.preferences_text_item_delete(0);
    assert_eq!(items(&s).len(), 3);
    assert_eq!(items(&s)[2][0], serde_json::json!("${DATASHEET}"));
    assert_eq!(s.preferences.as_ref().unwrap().text_items.len(), 1);
    s.preferences_text_item_delete(0);
    s.preferences_text_item_add();
    assert_eq!(items(&s)[2][2], serde_json::json!("F.SilkS"), "the first row of an empty grid starts on F.Silkscreen");
    assert!(items(&s)[..2].iter().all(|row| row.is_array()), "the reference and value rows stay");
}

#[test]
fn the_user_layer_names_page_of_the_footprint_editor_adds_edits_and_removes_names_and_ok_keeps_them() {
    let mut s = State::blank();
    s.open_preferences();
    let page = PAGES.iter().position(|page| page.group == "Footprint Editor" && page.title == "User Layer Names").expect("the page exists");
    s.preferences_page(page);
    let count = PAGES[page].rows.iter().position(|row| matches!(row, Row::Pick(_, "design_settings.user_layer_count", _))).expect("the count row exists");
    let names = |s: &State| s.preferences.as_ref().unwrap().layer_name_list();
    let fill = |s: &mut State, layer: u32, name: &str| {
        s.layer_name_pick(PcbLayerId::name_to_layer(&format!("User.{layer}")).expect("a user layer"));
        s.preferences.as_mut().unwrap().layer_name_form.as_mut().expect("the form is open").name = TextEdit::new(name);
    };
    assert!(names(&s).is_empty(), "KiCad starts with no name");
    s.layer_name_add();
    assert_eq!(s.preferences.as_ref().unwrap().layer_name_form.as_ref().unwrap().layer.name(), "User.1", "the first free layer is offered");
    fill(&mut s, 7, "Notes");
    s.layer_name_ok();
    assert_eq!(names(&s), vec![("User.7".to_owned(), "Notes".to_owned())]);
    s.layer_name_add();
    fill(&mut s, 8, "Notes");
    s.layer_name_ok();
    let error = s.preferences.as_ref().unwrap().layer_name_form.as_ref().and_then(|form| form.error.clone());
    assert_eq!(error.as_deref(), Some("Layer name Notes already in use."), "a name stays with one layer");
    fill(&mut s, 7, "Assembly");
    s.layer_name_ok();
    assert_eq!(names(&s), vec![("User.1".to_owned(), "Assembly".to_owned()), ("User.7".to_owned(), "Notes".to_owned())], "a layer that has a name goes to the next free layer");
    assert_eq!(names(&s).len(), 2);
    s.layer_name_select(0);
    s.layer_name_edit();
    assert_eq!(s.preferences.as_ref().unwrap().layer_name_form.as_ref().unwrap().layer.name(), "User.1", "an edit opens on the layer of the row");
    s.layer_name_cancel();
    s.layer_name_select(1);
    s.layer_name_remove();
    assert_eq!(names(&s).len(), 1);
    s.preferences_pick(page, count, 2);
    s.preferences_ok();
    assert_eq!(s.ui.footprint_editor.design_settings_user_layer_count, 2);
    assert_eq!(s.ui.footprint_editor.design_settings_default_footprint_layer_names.len(), 1);
}

#[test]
fn the_right_click_menu_of_the_grid_in_the_status_bar_offers_edit_grids() {
    use crate::shell::keymap::Action;
    use crate::shell::palette::menu::{Pick, Row as MenuRow};
    let mut s = State::blank();
    crate::shell::palette::menu::open_grid_menu(&mut s, [10.0, 10.0]);
    let rows = &s.palette.menu.as_ref().unwrap().rows;
    assert!(matches!(rows.as_slice(), [MenuRow::Item { label, pick: Pick::Run(crate::shell::palette::Target::Command(Action::EditGrids)), .. }] if label == "Edit Grids..."));
}

#[test]
fn the_drawing_sheet_editor_grids_page_lists_adds_and_saves_grids_of_its_own_file_and_has_the_rows_of_kicad() {
    let mut s = State::blank();
    s.open_preferences();
    let page = PAGES.iter().position(|page| page.group == "Drawing Sheet Editor" && page.title == "Grids").expect("the page exists");
    s.preferences_page(page);
    let labels: Vec<_> = PAGES[page].rows.iter().filter_map(Row::label).collect();
    assert_eq!(labels, ["Current grid", "Grid 1 (Alt+1)", "Grid 2 (Alt+2)", "Override the grid of text", "Text", "Override the grid of graphics", "Graphics"], "no wire, connected-item or via override: the frame is not a schematic or a board");
    let list = |s: &State| s.preferences.as_ref().unwrap().grid_names(File::DrawingSheetEditor);
    let first = list(&s);
    assert!(!first.is_empty(), "the list has the grids of the file");
    let footprint_grids = s.ui.footprint_editor.base.window.inner.grid.grids.len();
    s.grid_list_add();
    crate::preferences::grid_list::x_of(&mut s).clone_from(&TextEdit::new("3"));
    crate::preferences::grid_list::name_of(&mut s).clone_from(&TextEdit::new("Sheet"));
    s.grid_form_ok();
    assert_eq!(list(&s).len(), first.len() + 1);
    s.preferences_ok();
    let saved: Vec<_> = s.ui.pl_editor.base.window.inner.grid.grids.iter().map(|grid| (grid.name.as_str(), grid.x.as_str())).collect();
    assert!(saved.contains(&("Sheet", "3")), "{saved:?}");
    assert_eq!(s.ui.footprint_editor.base.window.inner.grid.grids.len(), footprint_grids, "the other editors keep their list");
}

#[test]
fn the_drawing_sheet_editor_colors_page_picks_the_theme_that_the_sheet_draws_with() {
    let mut s = State::blank();
    s.open_preferences();
    let page = PAGES.iter().position(|page| page.group == "Colors" && page.title == "Drawing Sheet Editor").expect("the page exists");
    s.preferences_page(page);
    let palettes = s.layer_palettes();
    let other = *palettes.iter().find(|palette| **palette != s.ui.layer_colors).expect("a second theme");
    s.preferences_theme(other);
    assert_eq!(s.ui.layer_colors, other, "the sheet reads the palette of the shared theme");
    s.preferences_theme(crate::theme::LayerPalette::KiCadClassic);
    let directory = std::env::temp_dir().join(format!("kelvin-sheet-theme-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    assert!(s.preferences.as_mut().unwrap().pl_editor.save_to_file(Some(&directory), true));
    let written: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(directory.join("pl_editor.json")).unwrap()).unwrap();
    assert_eq!(written["appearance"]["color_theme"], "_builtin_classic", "the theme of the sheet is stored in pl_editor.json");
    let _ = std::fs::remove_dir_all(&directory);
    s.preferences_theme(crate::theme::LayerPalette::KiCad);
    assert_eq!(s.preferences.as_ref().unwrap().pl_editor.values.base.params.appearance_color_theme, "_builtin_default");
}

#[test]
fn the_editing_options_of_the_schematic_editor_reach_the_written_eeschema_file() {
    let mut s = opened();
    s.preferences_pick(page(), row("Line drawing mode"), 2);
    s.preferences_pick(page(), row("Arc editing mode"), 1);
    s.preferences_pick(page(), row("Power Symbols"), 2);
    flips(&mut s, "Mouse drag performs Drag (G) operation", "input.drag_is_move", false);
    flips(&mut s, "Automatically start wires on unconnected pins", "drawing.auto_start_wires", true);
    flips(&mut s, "Allow unconstrained pin swaps", "input.allow_unconstrained_pin_swaps", true);
    typed(&mut s, "Horizontal pitch", "150");
    typed(&mut s, "Label increment", "3");
    let directory = std::env::temp_dir().join(format!("kelvin-editing-options-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    assert!(s.preferences.as_mut().unwrap().eeschema.save_to_file(Some(&directory), true));
    let written: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(directory.join("eeschema.json")).unwrap()).unwrap();
    assert_eq!(written["drawing"]["line_mode"], 2);
    assert_eq!(written["editing"]["arc_edit_mode"], 1);
    assert_eq!(written["drawing"]["new_power_symbols"], 2);
    assert_eq!(written["input"]["drag_is_move"], true);
    assert_eq!(written["drawing"]["auto_start_wires"], false, "the box starts on, so the flip turns it off");
    assert_eq!(written["input"]["allow_unconstrained_pin_swaps"], true);
    assert_eq!(written["drawing"]["default_repeat_offset_x"], 150);
    assert_eq!(written["drawing"]["repeat_label_increment"], 3);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_fast_grid_labels_of_the_grid_pages_name_the_keys_that_the_keymap_binds() {
    let mut s = State::blank();
    s.open_preferences();
    assert_eq!(s.preferences.as_ref().unwrap().fast_grid_keys, ["Alt+1", "Alt+2"]);
}

#[test]
fn the_data_sources_page_lists_the_installed_data_sources_sorted_with_version_and_repository_and_says_so_when_there_is_none() {
    use crate::pcm_dialog::{Setup, installed_data_source_labels};
    let directory = std::env::temp_dir().join(format!("kelvin-data-sources-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(directory.join("settings")).unwrap();
    let setup = Setup { third_party: directory.join("3rdparty"), settings_dir: directory.join("settings"), cache_dir: directory.join("cache"), repositories: Vec::new() };
    assert!(installed_data_source_labels(&setup).is_empty());
    assert_eq!(super::data_sources::status(&[]), "No data sources are currently installed.");
    let entry = |name: &str, kind: &str, version: &str, repository: &str| {
        serde_json::json!({
            "package": { "name": name, "description": "d", "description_full": "d", "identifier": format!("org.example.{name}"), "type": kind, "author": { "name": "a", "contact": {} }, "license": "MIT", "resources": {}, "versions": [{ "version": version, "status": "stable", "kicad_version": "10.0" }] },
            "current_version": version, "repository_id": "r", "repository_name": repository, "install_timestamp": 1
        })
    };
    let packages = serde_json::json!({ "packages": [entry("Zeta", "datasource", "1.2", "Example repository"), entry("alpha", "datasource", "", ""), entry("Fancy", "library", "1.0", "Example repository")] });
    std::fs::write(directory.join("settings/installed_packages.json"), packages.to_string()).unwrap();
    let labels = installed_data_source_labels(&setup);
    assert_eq!(labels, ["alpha", "Zeta (1.2) \u{2014} Example repository"], "libraries are not listed; names sort without regard to case; version and repository follow the name");
    assert_eq!(super::data_sources::status(&labels), "Installed data sources are listed above.");
    let mut s = State::blank();
    s.open_preferences();
    let page = super::pages::PAGES.iter().position(|page| page.title == "Data Sources").expect("the page exists");
    s.preferences_page(page);
    s.preferences.as_ref().unwrap().data_sources.replace(Some(labels.clone()));
    assert_eq!(s.preferences.as_ref().unwrap().data_sources(), labels);
    s.open_pcm_with(setup);
    s.pcm_category(crate::pcm_dialog::Category::DataSources);
    assert_eq!(s.pcm.as_ref().unwrap().category, crate::pcm_dialog::Category::DataSources, "Manage Data Sources opens the package manager on its Data sources list");
    s.close_pcm();
    assert!(s.preferences.as_ref().unwrap().data_sources.borrow().is_none(), "the list is read again after the package manager closes");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_field_name_templates_page_edits_the_global_list_asks_about_white_space_and_stores_it_in_the_settings() {
    use crate::shell::confirm::{self, Reply};
    let mut s = State::blank();
    s.open_preferences();
    let page = PAGES.iter().position(|page| page.title == "Field Name Templates" && page.group == "Schematic Editor").expect("the page exists");
    s.preferences_page(page);
    assert!(s.preferences.as_ref().unwrap().field_names.rows.is_empty());
    s.preferences_field_name_add();
    s.preferences.as_mut().unwrap().field_names.rows[0].name = TextEdit::new("Manufacturer ");
    s.preferences_field_name_edited(0);
    s.preferences_field_name_flag(0, false);
    s.preferences_field_name_add();
    assert_eq!(s.preferences.as_ref().unwrap().field_names.rows[1].name.text, "Untitled Field", "a new row has KiCad's name and is not visible");
    s.preferences.as_mut().unwrap().field_names.rows[1].name = TextEdit::new("MPN");
    s.preferences_field_name_edited(1);
    s.preferences_field_name_flag(1, true);
    s.preferences_field_name_move(true);
    let stored = s.preferences.as_ref().unwrap().json(File::Eeschema, "drawing.field_names").and_then(Value::as_str).unwrap().to_owned();
    assert_eq!(stored, "(templatefields(field (name \"MPN\") url)(field (name \"Manufacturer \") visible))");
    let directory = std::env::temp_dir().join(format!("kelvin-field-names-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    assert!(s.preferences.as_mut().unwrap().eeschema.save_to_file(Some(&directory), true));
    let written: Value = serde_json::from_str(&std::fs::read_to_string(directory.join("eeschema.json")).unwrap()).unwrap();
    assert_eq!(written["drawing"]["field_names"].as_str(), Some(stored.as_str()), "eeschema.json holds the templates in KiCad's text form");
    let _ = std::fs::remove_dir_all(&directory);
    s.preferences_ok();
    let asked = confirm::shown_texts(&s).expect("KiCad warns about white space at the end of a name");
    assert_eq!(asked.message, "The field name 'Manufacturer ' contains trailing and/or leading white space.");
    assert_eq!(asked.buttons, ["Remove White Space".to_owned(), "Keep White Space".to_owned()]);
    confirm::answer(&mut s, Reply::Ok);
    assert!(s.preferences.is_none());
    assert_eq!(s.ui.eeschema.drawing_field_names, "(templatefields(field (name \"MPN\") url)(field (name \"Manufacturer\") visible))");
}
