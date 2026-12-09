use super::keymap::Action;
use super::{State, View};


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
fn the_footprint_and_symbol_editors_keep_their_grid_and_crosshair_settings_in_their_own_files() {
    use crate::dialogs::write_app_settings;
    use kelvin_engine::settings::eeschema_settings::new_eeschema_settings;
    use kelvin_engine::settings::footprint_editor_settings::new_footprint_editor_settings;
    use kelvin_engine::settings::pcbnew_settings::new_pcbnew_settings;
    use kelvin_engine::settings::symbol_editor_settings::new_symbol_editor_settings;

    let dir = crate::test_ref::scratch("editor-windows");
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

