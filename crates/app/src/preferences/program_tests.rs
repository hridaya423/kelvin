use rune::TextEdit;

use super::pages::{File, Maintenance, PAGES, Row};
use crate::shell::State;

static PACKAGES: std::sync::LazyLock<usize> = std::sync::LazyLock::new(|| PAGES.iter().position(|page| page.title == "Packages and Updates").expect("the page exists"));
static MAINTENANCE: std::sync::LazyLock<usize> = std::sync::LazyLock::new(|| PAGES.iter().position(|page| page.title == "Maintenance").expect("the page exists"));

fn opened(page: usize) -> State {
    let mut s = State::blank();
    s.open_preferences();
    s.preferences_page(page);
    s
}

fn row(page: usize, label: &str) -> usize {
    PAGES[page].rows.iter().position(|row| row.label() == Some(label)).unwrap_or_else(|| panic!("the page has no row {label}"))
}

fn kicad(s: &State, path: &str) -> Option<serde_json::Value> {
    s.preferences.as_ref().unwrap().kicad.doc.get_json(path).cloned()
}

#[test]
fn the_packages_page_writes_the_package_manager_settings_of_the_kicad_file() {
    let mut s = opened(*PACKAGES);
    assert!(!s.preferences.as_ref().unwrap().touched[File::Kicad as usize]);
    for (label, path) in [("Check for package updates on startup", "pcm.check_for_updates"), ("Automatically add installed libraries to global library table", "pcm.lib_auto_add"), ("Automatically remove uninstalled libraries", "pcm.lib_auto_remove")] {
        assert_eq!(kicad(&s, path), Some(true.into()), "{label} starts on");
        s.preferences_toggle(*PACKAGES, row(*PACKAGES, label));
        assert_eq!(kicad(&s, path), Some(false.into()), "{label}");
    }
    let prefix = row(*PACKAGES, "Library nickname prefix");
    s.preferences.as_mut().unwrap().edits[*PACKAGES][prefix] = TextEdit::new("MY_");
    s.preferences_edited(*PACKAGES, prefix);
    assert_eq!(kicad(&s, "pcm.lib_prefix"), Some("MY_".into()));
    assert!(s.preferences.as_ref().unwrap().touched[File::Kicad as usize], "OK writes the kicad file");
    assert_eq!(s.preferences.as_ref().unwrap().kicad.values.pcm_lib_prefix, "MY_");
}

#[test]
fn the_cache_duration_stays_between_none_and_a_hundred_and_twenty_days() {
    let mut s = opened(*MAINTENANCE);
    let index = row(*MAINTENANCE, "3D cache file duration (0 turns the clearing off)");
    for (typed, stored) in [("45", 45), ("500", 120), ("0", 0), ("-3", 0)] {
        s.preferences.as_mut().unwrap().edits[*MAINTENANCE][index] = TextEdit::new(typed);
        s.preferences_edited(*MAINTENANCE, index);
        assert_eq!(s.preferences.as_ref().unwrap().number_of(File::Common, "system.clear_3d_cache_interval"), stored, "{typed}");
    }
}

#[test]
fn clearing_the_history_empties_every_list_that_the_programs_hold_and_says_so() {
    let mut s = opened(*MAINTENANCE);
    s.ui.eeschema.base.params.system_file_history = vec!["a.kicad_sch".into()];
    s.image_converter_history = vec!["b.png".into()];
    s.preferences.as_mut().unwrap().kicad.values.base.params.system_file_history = vec!["c.kicad_pro".into()];
    s.preferences.as_mut().unwrap().kicad.doc.set("system.file_history", serde_json::json!(["c.kicad_pro"]));
    s.preferences_maintain(Maintenance::ClearFileHistory);
    assert!(s.ui.eeschema.base.params.system_file_history.is_empty() && s.image_converter_history.is_empty());
    let p = s.preferences.as_ref().unwrap();
    assert!(p.kicad.values.base.params.system_file_history.is_empty());
    assert_eq!(p.notice, Some("File history cleared."));
}

#[test]
fn the_do_not_show_again_reset_clears_the_dialog_and_the_running_program() {
    let mut s = opened(*MAINTENANCE);
    s.ui.common.do_not_show_again_zone_fill_warning = true;
    s.preferences.as_mut().unwrap().common.doc.set("do_not_show_again.zone_fill_warning", true.into());
    s.preferences.as_mut().unwrap().common.load();
    s.preferences_maintain(Maintenance::ClearDontShowAgain);
    assert!(!s.ui.common.do_not_show_again_zone_fill_warning);
    assert!(!s.preferences.as_ref().unwrap().common.values.do_not_show_again_zone_fill_warning);
    assert_eq!(s.preferences.as_ref().unwrap().notice, Some("\"Don't show again\" dialogs reset."));
    s.preferences_maintain(Maintenance::ClearDialogState);
    assert_eq!(s.preferences.as_ref().unwrap().notice, Some("All dialogs reset to defaults."));
}

#[test]
fn resetting_all_program_settings_asks_first_and_then_reopens_the_page_with_the_defaults() {
    let mut s = opened(*MAINTENANCE);
    s.ui.common.system_clear_3d_cache_interval = 5;
    s.preferences_maintain(Maintenance::ResetAll);
    assert!(s.preferences.as_ref().unwrap().confirm_reset);
    assert_eq!(s.ui.common.system_clear_3d_cache_interval, 5, "the question changes nothing");
    s.preferences_cancel_reset();
    assert!(!s.preferences.as_ref().unwrap().confirm_reset);
    s.preferences_maintain(Maintenance::ResetAll);
    s.preferences_reset_all();
    assert_eq!(s.ui.common.system_clear_3d_cache_interval, 30);
    let p = s.preferences.as_ref().unwrap();
    assert_eq!((p.page, p.confirm_reset, p.touched, p.notice), (*MAINTENANCE, false, [false; 9], Some("All program settings reset to defaults.")));
}

#[test]
fn the_maintenance_page_has_four_buttons_with_a_label() {
    assert_eq!(PAGES[*MAINTENANCE].title, "Maintenance");
    assert!(PAGES[*MAINTENANCE].rows.iter().filter(|row| matches!(row, Row::Button(..))).count() == 4);
}

#[test]
fn each_scene_of_a_program_or_colour_page_opens_the_page_that_its_name_says() {
    for (scene, group, title) in [
        (super::scenes::packages as fn(&mut State), "Program", "Packages and Updates"),
        (super::scenes::maintenance, "Program", "Maintenance"),
        (super::scenes::pcb_colors, "Colors", "PCB Editor"),
        (super::scenes::symbol_colors, "Colors", "Symbol Editor"),
    ] {
        let mut s = State::blank();
        scene(&mut s);
        let page = &PAGES[s.preferences.as_ref().expect("the scene opens the preferences").page];
        assert_eq!((page.group, page.title), (group, title));
    }
}

#[test]
fn the_kelvin_update_check_is_kelvins_own_switch_and_never_the_setting_of_kicad() {
    let mut s = opened(*PACKAGES);
    assert!(!s.preferences.as_ref().unwrap().updates, "unanswered means off");
    s.preferences_toggle(*PACKAGES, row(*PACKAGES, "Check for Kelvin updates on startup"));
    let preferences = s.preferences.as_ref().unwrap();
    assert!(preferences.updates);
    assert!(!preferences.touched[File::Kicad as usize], "the kicad file is not written for it");
    assert_eq!(kicad(&s, "system.check_for_kicad_updates"), Some(true.into()), "KiCad keeps its own switch");
}
