use std::path::Path;

use super::{SHEET, State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn opened() -> Option<State> {
    Path::new(PIC).is_file().then_some(())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    Some(s)
}

fn drawn(s: &State) -> usize {
    s.canvases[SHEET].scene.primitive_count()
}

#[test]
fn the_schematic_draws_hidden_pins_and_hidden_fields_only_with_their_display_options() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let flags: [(&str, fn(&mut State, bool)); 2] = [
        ("hidden pins", |s, on| s.ui.eeschema.appearance_show_hidden_pins = on),
        ("hidden fields", |s, on| s.ui.eeschema.appearance_show_hidden_fields = on),
    ];
    for (name, set) in flags {
        set(&mut s, false);
        s.rebuild_sheet();
        let without = drawn(&s);
        set(&mut s, true);
        s.rebuild_sheet();
        let with = drawn(&s);
        assert!(with > without, "{name}: the option adds items to the scene ({without} -> {with})");
        set(&mut s, false);
        s.rebuild_sheet();
        assert_eq!(drawn(&s), without, "{name}: the option off gives the first scene again");
    }
}

#[test]
fn the_schematic_draws_the_erc_markers_of_each_severity_only_with_its_display_option() {
    use kelvin_engine::geom::V2;
    use kelvin_engine::kiid::Kiid;
    use kelvin_engine::settings::layer_ids::{LAYER_ERC_ERR, LAYER_ERC_EXCLUSION, LAYER_ERC_WARN};
    use kelvin_render::sch::{ErcMarker, ScreenMarker};
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let screen = {
        let sheets = s.sheets.as_ref().unwrap();
        s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy[sheets.current].screen
    };
    for layer in [LAYER_ERC_ERR, LAYER_ERC_WARN, LAYER_ERC_EXCLUSION] {
        s.sheets.as_mut().unwrap().markers.push(ScreenMarker { screen, specific_sheet: None, marker: ErcMarker { uuid: Kiid::random(), position: V2::new(1_000_000, 1_000_000), layer } });
    }
    let flags: [(&str, fn(&mut State, bool)); 3] = [
        ("errors", |s, on| s.ui.eeschema.appearance_show_erc_errors = on),
        ("warnings", |s, on| s.ui.eeschema.appearance_show_erc_warnings = on),
        ("exclusions", |s, on| s.ui.eeschema.appearance_show_erc_exclusions = on),
    ];
    for (_, set) in flags {
        set(&mut s, false);
    }
    s.rebuild_sheet();
    let none = drawn(&s);
    for (name, set) in flags {
        set(&mut s, true);
        s.rebuild_sheet();
        assert!(drawn(&s) > none, "{name}: the markers of the severity show with the option");
        set(&mut s, false);
        s.rebuild_sheet();
        assert_eq!(drawn(&s), none, "{name}: and not without it");
    }
}

#[test]
#[ignore = "opens the jetson project: about 150 s in the debug profile"]
fn the_schematic_draws_directive_labels_and_the_alternate_pin_icons_only_with_their_display_options() {
    use super::sheets::{alternate_pins, directive_label, show_sheet_with};
    const JETSON: &str = "D:/kelvin/shell/projects/jetson-agx-thor-baseboard/jetson-agx-thor-baseboard.kicad_pro";
    if !Path::new(JETSON).is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(JETSON), s.look(), None).unwrap());
    let flags: [(&str, fn(&mut State, bool), fn(&kelvin_engine::sch::screen::Screen, &kelvin_engine::sch::screen::SchItem) -> bool); 2] = [
        ("directive labels", |s, on| s.ui.eeschema.appearance_show_directive_labels = on, directive_label),
        ("alternate pin icons", |s, on| s.ui.eeschema.appearance_show_pin_alt_icons = on, alternate_pins),
    ];
    for (name, set, wanted) in flags {
        show_sheet_with(&mut s, wanted);
        set(&mut s, false);
        s.rebuild_sheet();
        let without = drawn(&s);
        set(&mut s, true);
        s.rebuild_sheet();
        assert_ne!(drawn(&s), without, "{name}: the option changes the scene");
        set(&mut s, false);
    }
}

#[test]
fn the_schematic_draws_the_page_limits_only_with_their_display_option() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    s.ui.eeschema.appearance_show_page_limits = true;
    s.rebuild_sheet();
    let with = drawn(&s);
    s.ui.eeschema.appearance_show_page_limits = false;
    s.rebuild_sheet();
    assert!(drawn(&s) < with, "the page limits add items to the scene ({} -> {with})", drawn(&s));
}

#[test]
fn the_painter_takes_the_selection_and_highlight_settings_of_the_display_options() {
    use kelvin_render::sch::SchRenderSettings;
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let cfg = &mut s.ui.eeschema;
    cfg.selection_thickness = 7;
    cfg.selection_highlight_thickness = 5;
    cfg.selection_draw_selected_children = false;
    cfg.selection_fill_shapes = true;
    cfg.selection_highlight_netclass_colors = true;
    cfg.selection_highlight_netclass_colors_thickness = 21;
    cfg.selection_highlight_netclass_colors_alpha = 0.25;
    let mut render = SchRenderSettings::editor(&s.sheets.as_ref().unwrap().settings);
    render.apply_appearance(&s.ui.eeschema);
    assert_eq!((render.selection_thickness_mils, render.highlight_thickness_mils), (7, 5));
    assert_eq!((render.draw_selected_children, render.selection_fill_shapes, render.highlight_netclass_colors), (false, true, true));
    assert_eq!((render.highlight_netclass_colors_thickness_mils, render.highlight_netclass_colors_alpha), (21, 0.25));
}

#[test]
fn a_symbol_excluded_from_the_simulation_draws_its_mark_only_with_the_display_option() {
    use std::collections::HashSet;

    use kelvin_engine::sch::screen::SchItem;
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let symbol = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        screen.items.iter().find_map(|item| if let SchItem::Symbol(symbol) = item { Some(symbol.uuid) } else { None }).expect("the sheet has a symbol")
    };
    s.set_selection(HashSet::from([symbol]));
    s.begin_edit("Exclude From Simulation", &mut rune::Tx::default());
    s.set_selection(HashSet::new());
    s.ui.eeschema.appearance_mark_sim_exclusions = false;
    s.rebuild_sheet();
    let without = drawn(&s);
    s.ui.eeschema.appearance_mark_sim_exclusions = true;
    s.rebuild_sheet();
    assert!(drawn(&s) > without, "the mark of the excluded symbol shows with the option ({without} -> {})", drawn(&s));
}

#[test]
fn the_override_individual_item_colors_action_reaches_the_settings_of_the_schematic_painter() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let override_of = |s: &State| s.sheets.as_ref().unwrap().render_settings(&s.ui.eeschema).override_item_colors;
    assert!(!override_of(&s), "KiCad's default: the items keep their own colours");
    s.run(crate::shell::keymap::Action::ToggleOverrideItemColors);
    assert!(override_of(&s), "the action turns the override on");
    assert!(s.override_item_colors(), "the previews of the symbol and the block choosers, the symbol editor and the symbol viewer read the same setting");
    assert_eq!(s.ui.toasts.last().map(|toast| toast.title.as_str()), Some("Override individual item colors"));
    s.run(crate::shell::keymap::Action::ToggleOverrideItemColors);
    assert!(!override_of(&s));
}

#[test]
fn the_override_item_colors_setting_is_written_into_the_user_theme_file_and_read_back() {
    use kelvin_engine::settings::settings_manager::SettingsManager;
    let directory = std::env::temp_dir().join(format!("kelvin-override-colors-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    let mut manager = SettingsManager::new(directory.clone());
    std::fs::create_dir_all(manager.color_settings_path()).unwrap();
    let file = manager.color_settings_path().join("user.json");
    assert!(!super::layers_panel::colors::read_override_item_colors(&mut manager), "without the theme file the setting is off");
    manager.add_new_color_settings("user").values.set_name("User");
    manager.save_color_settings("user", "board").unwrap();
    assert!(file.exists());
    assert!(!super::layers_panel::colors::read_override_item_colors(&mut manager));
    super::layers_panel::colors::write_override_item_colors(&mut manager, true);
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(written.contains("\"override_item_colors\": true"), "{written}");
    let mut again = SettingsManager::new(directory.clone());
    assert!(super::layers_panel::colors::read_override_item_colors(&mut again), "a new run reads the setting from the file");
    super::layers_panel::colors::write_override_item_colors(&mut again, false);
    assert!(std::fs::read_to_string(&file).unwrap().contains("\"override_item_colors\": false"));
    let _ = std::fs::remove_dir_all(&directory);
}
