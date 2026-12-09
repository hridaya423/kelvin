use rune::TextEdit;

use super::pages::Maintenance;
use crate::shell::State;

fn page(s: &mut State, index: usize) {
    s.open_preferences();
    s.preferences_page(index);
}

pub fn open(s: &mut State) {
    page(s, 0);
}

pub fn mouse(s: &mut State) {
    page(s, 1);
}

pub fn version_control(s: &mut State) {
    page(s, super::pages::page_index("Version Control"));
}

pub fn version_control_own_author(s: &mut State) {
    let at = super::pages::page_index("Version Control");
    page(s, at);
    let default = super::pages::PAGES[at].rows.iter().position(|row| row.label() == Some("Use default values")).expect("the row exists");
    s.preferences_toggle(at, default);
}

pub fn spacemouse(s: &mut State) {
    page(s, 2);
}

pub fn mouse_resets(s: &mut State) {
    page(s, 1);
    s.preferences.as_mut().expect("open").filter = TextEdit::new("reset to");
}

pub fn pcb(s: &mut State) {
    page(s, 10);
}

pub fn display(s: &mut State) {
    page(s, 6);
}

pub fn editing(s: &mut State) {
    page(s, 7);
}

pub fn symbol_display(s: &mut State) {
    page(s, 3);
}

pub fn symbol_colors(s: &mut State) {
    colors_page(s, "Symbol Editor");
}

pub fn symbol_editing(s: &mut State) {
    page(s, 4);
}

pub fn invalid(s: &mut State) {
    page(s, 0);
    s.preferences.as_mut().expect("open").edits[6][15] = TextEdit::new("wide");
    s.preferences_edited(6, 15);
}

pub fn pcb_display(s: &mut State) {
    page(s, 11);
}

pub fn cross_probing(s: &mut State) {
    page(s, 11);
    s.preferences.as_mut().expect("open").filter = TextEdit::new("cross-probed");
}

pub fn pcb_origin(s: &mut State) {
    page(s, 12);
}

pub fn plugins(s: &mut State) {
    page(s, 17);
}

pub fn gerbview_excellon(s: &mut State) {
    page(s, 18);
}

pub fn gerbview_display(s: &mut State) {
    page(s, 19);
}

pub fn pcb_grids(s: &mut State) {
    page(s, 13);
}

pub fn viewer3d_general(s: &mut State) {
    page(s, 14);
}

pub fn viewer3d_opengl(s: &mut State) {
    page(s, 15);
}

pub fn viewer3d_raytracing(s: &mut State) {
    page(s, 16);
}

pub fn viewer3d_lights(s: &mut State) {
    page(s, 16);
    s.preferences.as_mut().expect("open").filter = TextEdit::new("light 1");
}

pub fn viewer3d_swatch(s: &mut State) {
    page(s, 15);
    s.press_preference_swatch(14, 5);
}

pub fn search(s: &mut State) {
    page(s, 0);
    s.preferences.as_mut().expect("open").filter = TextEdit::new("grid");
}

pub fn hotkey_options(s: &mut State) {
    page(s, 0);
    s.preferences.as_mut().expect("open").filter = TextEdit::new("hotkey");
}

pub fn dimming(s: &mut State) {
    page(s, 0);
    s.preferences.as_mut().expect("open").filter = TextEdit::new("dimming");
}

pub fn simulator(s: &mut State) {
    page(s, 8);
}

pub fn packages(s: &mut State) {
    page(s, super::pages::page_index("Packages and Updates"));
}

pub fn footprint_display(s: &mut State) {
    page(s, 21);
}

pub fn drawing_sheet_display(s: &mut State) {
    page(s, 27);
}

pub fn maintenance(s: &mut State) {
    page(s, super::pages::page_index("Maintenance"));
}

pub fn maintenance_cleared(s: &mut State) {
    page(s, super::pages::page_index("Maintenance"));
    s.preferences_maintain(Maintenance::ClearFileHistory);
}

pub fn maintenance_confirm(s: &mut State) {
    page(s, super::pages::page_index("Maintenance"));
    s.preferences_maintain(Maintenance::ResetAll);
}

pub fn footprint_editing(s: &mut State) {
    page(s, 22);
}

pub fn footprint_origin(s: &mut State) {
    page(s, 23);
}

pub fn footprint_grids(s: &mut State) {
    page(s, 24);
}

pub fn pcb_colors(s: &mut State) {
    colors_page(s, "PCB Editor");
}

pub fn grid_list(s: &mut State) {
    page(s, 13);
    s.grid_list_select(3);
    s.grid_list_edit();
}

fn titled(s: &mut State, group: &str, title: &str) {
    s.open_preferences();
    let index = super::pages::PAGES.iter().position(|page| page.group == group && page.title == title).unwrap_or_else(|| panic!("no page {group} > {title}"));
    s.preferences_page(index);
}

pub fn sheet_toolbars(s: &mut State) {
    titled(s, "Drawing Sheet Editor", "Toolbars");
}

pub fn hotkeys(s: &mut State) {
    titled(s, "Common", "Hotkeys");
}

pub fn footprint_defaults(s: &mut State) {
    titled(s, "Footprint Editor", "Graphics Defaults");
}

pub fn footprint_field_defaults(s: &mut State) {
    titled(s, "Footprint Editor", "Footprint Defaults");
}

pub fn footprint_layer_names(s: &mut State) {
    page(s, 26);
    for (layer, name) in [("User.1", "Assembly notes"), ("User.7", "Test points")] {
        s.layer_name_add();
        s.layer_name_pick(kelvin_engine::pcb::layer::PcbLayerId::name_to_layer(layer).expect("a user layer"));
        if let Some(form) = s.preferences.as_mut().and_then(|p| p.layer_name_form.as_mut()) {
            form.name = rune::TextEdit::new(name);
        }
        s.layer_name_ok();
    }
    s.layer_name_select(1);
    s.layer_name_edit();
}

pub fn footprint_text_items(s: &mut State) {
    titled(s, "Footprint Editor", "Footprint Defaults");
    s.preferences_text_item_layer(0, "F.Fab");
    s.preferences_text_item_add();
    s.preferences.as_mut().unwrap().text_items[1] = TextEdit::new("${DATASHEET}");
    s.preferences_text_item_edited(1);
    s.preferences_text_item_layer(1, "B.Fab");
    s.preferences.as_mut().unwrap().filter = TextEdit::new("default text items");
}

pub fn toolbars(s: &mut State) {
    use crate::shell::toolbar_config::ToolbarEditor;
    let index = super::pages::PAGES.iter().position(|page| page.rows.iter().any(|row| matches!(row, super::pages::Row::Toolbars(ToolbarEditor::Board)))).expect("the PCB editor has a Toolbars page");
    page(s, index);
    s.preferences_toolbar_select(3);
    s.preferences_toolbar_add(ToolbarEditor::Board, "pcbnew.InteractiveDrawing.via");
    s.preferences_toolbar_spacer(ToolbarEditor::Board);
    s.preferences_toolbar_select(0);
    s.preferences_toolbar_delete(ToolbarEditor::Board);
    s.preferences_toolbar_select(5);
    s.preferences.as_mut().unwrap().toolbar.filter = TextEdit::new("zone");
}

pub fn action_plugins(s: &mut State) {
    let entry = |index: usize, name: &str, description: &str, show: bool| crate::shell::plugin_runner::Entry { index, name: name.into(), category: "Modify PCB".into(), class_name: name.replace(' ', "").into(), description: description.into(), path: format!("scripting/plugins/{name}.py"), show_toolbar_button: show };
    s.plugins.entries = vec![entry(0, "Round Tracks", "Rounds the corners of tracks", true), entry(1, "Place Fiducials", "Adds three fiducials near the corners", false), entry(2, "Panelize", "Makes a panel of the board", false)];
    s.open_preferences();
    let page = super::pages::PAGES.iter().position(|page| page.title == "Action Plugins").expect("an Action Plugins page");
    s.preferences_page(page);
    s.plugin_select(1);
    let preferences = s.preferences.as_mut().expect("the preferences are open");
    preferences.plugin_trace = "Traceback (most recent call last):
  File \"scripting/plugins/panelize.py\", line 3, in <module>
    import numpy
ModuleNotFoundError: No module named 'numpy'
".to_owned();
    preferences.plugin_errors_shown = true;
    preferences.plugin_python = vec!["scripting/plugins/Place Fiducials.py".to_owned()];
}

pub fn schematic_colors(s: &mut State) {
    s.open_preferences();
    let page = super::pages::PAGES.iter().position(|page| page.group == "Colors" && page.title == "Schematic Editor").expect("a Schematic Editor colour page");
    s.preferences_page(page);
}

fn colors_page(s: &mut State, title: &str) {
    s.open_preferences();
    let page = super::pages::PAGES.iter().position(|page| page.group == "Colors" && page.title == title).expect("a colour page");
    s.preferences_page(page);
}

pub fn theme_files(s: &mut State) {
    use kelvin_engine::settings::color4d::Color4d;
    use kelvin_engine::settings::layer_ids::LAYER_SCHEMATIC_BACKGROUND;
    use kelvin_engine::settings::settings_manager::SettingsManager;
    let mut manager = SettingsManager::new(std::env::temp_dir().join("kelvin-scene-theme-files"));
    let folder = manager.color_settings_path();
    std::fs::create_dir_all(&folder).expect("scene preferences-theme-files: create theme directory");
    for (file, name, background) in [("user", "User", 0.2), ("sunset", "Sunset", 0.9), ("harbour", "Harbour", 0.5)] {
        let theme = manager.add_new_color_settings(file);
        theme.values.set_name(name);
        theme.values.set_color(LAYER_SCHEMATIC_BACKGROUND, Color4d { r: background, g: 0.4, b: 0.2, a: 1.0, m_text: None });
        theme.save_to_file(Some(&folder), false);
    }
    colors_page(s, "Drawing Sheet Editor");
    s.ui.theme_files = crate::shell::layers_panel::colors::theme_files(Some(manager.color_settings_path().parent().expect("the colour folder has a parent").to_path_buf()));
    s.preferences_theme_file("sunset");
}

pub fn footprint_colors(s: &mut State) {
    colors_page(s, "Footprint Editor");
}

pub fn gerber_colors(s: &mut State) {
    colors_page(s, "Gerber Viewer");
}

pub fn symbol_toolbars(s: &mut State) {
    use crate::shell::toolbar_config::ToolbarEditor;
    let index = super::pages::PAGES.iter().position(|page| page.rows.iter().any(|row| matches!(row, super::pages::Row::Toolbars(ToolbarEditor::SymbolEditor)))).expect("the symbol editor has a Toolbars page");
    page(s, index);
    s.preferences_toolbar_select(2);
    s.preferences_toolbar_add(ToolbarEditor::SymbolEditor, "common.Control.save");
}

pub fn field_names(s: &mut State) {
    let index = super::pages::PAGES.iter().position(|page| page.title == "Field Name Templates" && page.group == "Schematic Editor").expect("the page exists");
    page(s, index);
    for (name, visible) in [("Manufacturer", true), ("MPN", false), ("Supplier Link", false)] {
        s.preferences_field_name_add();
        let p = s.preferences.as_mut().expect("Preferences is open");
        let last = p.field_names.rows.len() - 1;
        p.field_names.rows[last].name = TextEdit::new(name);
        s.preferences_field_name_edited(last);
        if visible {
            s.preferences_field_name_flag(last, false);
        }
    }
    s.preferences_field_name_flag(2, true);
    s.preferences_field_name_select(1);
}

pub fn data_sources(s: &mut State) {
    let index = super::pages::PAGES.iter().position(|page| page.title == "Data Sources").expect("the page exists");
    page(s, index);
    let labels = vec!["Octopart parts (1.4.0) \u{2014} KiCad official repository".to_owned(), "Supplier stock (0.9.2) \u{2014} Example repository".to_owned()];
    s.preferences.as_ref().expect("Preferences is open").data_sources.replace(Some(labels));
}

pub fn sheet_colors(s: &mut State) {
    colors_page(s, "Drawing Sheet Editor");
}

pub fn sheet_grids(s: &mut State) {
    s.open_preferences();
    let page = super::pages::PAGES.iter().position(|page| page.group == "Drawing Sheet Editor" && page.title == "Grids").expect("a Drawing Sheet Editor Grids page");
    s.preferences_page(page);
}
