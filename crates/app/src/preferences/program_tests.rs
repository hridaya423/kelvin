use super::pages::{File, Maintenance, PAGES};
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
fn the_kelvin_update_check_is_kelvins_own_switch_and_never_the_setting_of_kicad() {
    let mut s = opened(*PACKAGES);
    assert!(!s.preferences.as_ref().unwrap().updates, "unanswered means off");
    s.preferences_toggle(*PACKAGES, row(*PACKAGES, "Check for Kelvin updates on startup"));
    let preferences = s.preferences.as_ref().unwrap();
    assert!(preferences.updates);
    assert!(!preferences.touched[File::Kicad as usize], "the kicad file is not written for it");
    assert_eq!(kicad(&s, "system.check_for_kicad_updates"), Some(true.into()), "KiCad keeps its own switch");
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
