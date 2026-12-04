use kelvin_engine::action::find_action;
use kelvin_engine::i18n::{MsgCatalog, locale_data_path};

use super::palette::{self, Target, menubar};
use super::{State, View};

fn german() -> MsgCatalog {
    let path = locale_data_path().expect("KICAD_CLI must point to an install that has share/kicad/internat").join("de").join("kicad.mo");
    MsgCatalog::from_bytes(&std::fs::read(path).expect("the German catalogue reads")).expect("the German catalogue loads")
}

fn index_of(label: &str) -> usize {
    super::language::languages().find(|(_, language)| *language == label).map(|(index, _)| index).expect("the language is in the list")
}

fn board() -> State {
    let mut s = State::blank();
    s.set_view(View::Board);
    s
}

fn titles(s: &State) -> Vec<String> {
    menubar::groups(s, "").into_iter().map(|group| group.title).collect()
}

#[test]
fn the_menu_titles_and_labels_follow_the_language_and_return_to_english() {
    let catalog = german();
    let mut s = board();
    let english = titles(&s);
    assert!(english.contains(&"File".to_owned()) && english.contains(&"Preferences".to_owned()), "{english:?}");

    s.select_language(index_of("Deutsch"));
    let translated = titles(&s);
    let file = catalog.get("File", None).expect("KiCad translates File");
    let preferences = catalog.get("Preferences", None).expect("KiCad translates Preferences");
    assert_ne!(file, "File");
    assert!(translated.contains(&file.to_owned()) && translated.contains(&preferences.to_owned()), "{translated:?}");

    let label = find_action("common.SuiteControl.openPreferences").expect("the action exists").get_menu_label();
    let expected = crate::shell::chrome::ellipsis(catalog.get(label, None).expect("KiCad translates the label of the action"));
    let hits: Vec<_> = menubar::groups(&s, "").into_iter().flat_map(|group| group.hits).collect();
    assert!(hits.iter().any(|hit| hit.label == expected), "the Preferences menu lists {expected}");

    s.select_language(index_of("English"));
    assert_eq!(titles(&s), english);
}

#[test]
fn a_label_that_kicad_does_not_translate_stays_english_in_a_translated_menu() {
    let catalog = german();
    let mut s = board();
    let labels = |s: &State| -> Vec<String> { menubar::groups(s, "").into_iter().flat_map(|group| group.hits).filter(|hit| !matches!(hit.target, Target::Language(_))).map(|hit| hit.label).collect() };
    let before = labels(&s);
    s.select_language(index_of("Deutsch"));
    let after = labels(&s);
    assert_eq!(before.len(), after.len());
    let segments = |labels: &[String]| -> Vec<String> { labels.iter().flat_map(|label| label.split(menubar::STEP).map(str::to_owned).collect::<Vec<_>>()).collect() };
    let (english, german) = (segments(&before), segments(&after));
    assert_eq!(english.len(), german.len());
    let untranslated: Vec<(&String, &String)> = english.iter().zip(&german).filter(|(word, _)| catalog.get(&word.replace('\u{2026}', "..."), None).is_none()).collect();
    assert!(!untranslated.is_empty(), "the menus hold a label that KiCad has no translation for");
    assert!(untranslated.iter().all(|(word, kept)| word == kept), "{untranslated:?}");
    let translated = before.iter().zip(&after).filter(|(english, german)| english != german).count();
    assert!(translated > 100, "{translated} of {} labels changed", before.len());
}

#[test]
fn the_language_entry_lists_the_languages_of_kicad_checks_the_current_one_and_a_pick_changes_it() {
    let catalog = german();
    let mut s = board();
    let language_hits = |s: &State| -> Vec<palette::Hit> {
        menubar::groups(s, "").into_iter().flat_map(|group| group.hits).filter(|hit| matches!(hit.target, Target::Language(_))).collect()
    };
    let hits = language_hits(&s);
    assert_eq!(hits.len(), 45);
    assert_eq!(hits[0].label, format!("Set Language{}Default", menubar::STEP));
    assert_eq!(hits.iter().filter(|hit| hit.meta == "On").count(), 1);
    assert_eq!(hits[0].meta, "On");

    s.ui.query.text = "/Deutsch".to_owned();
    s.ui.palette_open = true;
    let position = palette::hits(&s).iter().position(|hit| hit.target == Target::Language(index_of("Deutsch"))).expect("the search finds Deutsch");
    s.ui.palette_index = position;
    palette::activate(&mut s, &mut rune::Tx::default());
    assert!(!s.ui.palette_open);
    assert!(s.translations.is_loaded());
    assert_eq!(s.translations.language_label(), "Deutsch");

    let hits = language_hits(&s);
    let sprache = catalog.get("Set Language", None).expect("KiCad translates Set Language");
    let default = catalog.get("Default", None).expect("KiCad translates Default");
    assert!(hits[0].label.ends_with(&format!("{sprache}{}{default}", menubar::STEP)), "{}", hits[0].label);
    assert_eq!(hits[0].meta, "Off");
    let checked: Vec<&palette::Hit> = hits.iter().filter(|hit| hit.meta == "On").collect();
    assert_eq!(checked.len(), 1);
    assert!(checked[0].label.ends_with("Deutsch"));
}

#[test]
fn a_language_without_a_catalogue_keeps_english_and_says_so() {
    let mut s = board();
    s.select_language(index_of("Norsk Bokmål"));
    assert!(!s.translations.is_loaded());
    assert_eq!(s.tr("Preferences"), "Preferences");
    assert_eq!(s.translations.language_label(), "Norsk Bokmål");
    assert!(s.ui.toasts.iter().any(|toast| toast.detail.contains("The KiCad language file for this language is not installed.")));
}

#[test]
fn the_names_of_actions_in_tooltips_follow_the_language() {
    use super::keymap::Action;

    let catalog = german();
    let mut s = board();
    let english = s.keymap.binding(Action::Save).name.clone();
    assert_eq!(s.action_name(Action::Save), english);
    s.select_language(index_of("Deutsch"));
    let expected = catalog.get(&english, None).expect("KiCad translates the name of the action");
    assert_ne!(expected, english);
    assert_eq!(s.action_name(Action::Save), expected);
    s.select_language(index_of("English"));
    assert_eq!(s.action_name(Action::Save), english);
}

#[test]
fn the_text_of_a_dialog_that_kicad_translates_follows_the_language() {
    let catalog = german();
    let mut s = board();
    let message = "Save Changes?";
    let expected = catalog.get(message, None).expect("KiCad translates the question");
    assert_ne!(expected, message);
    super::confirm::display_info_message(&mut s, message, "");
    let shown = |s: &State| super::confirm::shown_texts(s).expect("the dialog is open");
    assert_eq!(shown(&s).message, message);
    s.select_language(index_of("Deutsch"));
    assert_eq!(shown(&s).message, expected);
    s.select_language(index_of("English"));
    assert_eq!(shown(&s).message, message);
}

#[test]
fn the_title_and_the_field_labels_of_a_dialog_follow_the_language() {
    let catalog = german();
    let mut s = board();
    let dialog = &crate::dialogs::page_settings::BOARD;
    s.select_language(index_of("Deutsch"));
    crate::dialogs::open(&mut s, dialog);
    let form = s.palette.form.as_ref().expect("the dialog opens");
    let title = catalog.get(dialog.title, None).expect("KiCad translates the title");
    assert_ne!(title, dialog.title);
    assert_eq!(s.tr(form.dialog.map_or(form.title, |d| d.title)), title);
    let translated: Vec<(&str, &str)> = dialog.controls.iter().filter_map(|control| catalog.get(control.label, None).filter(|text| *text != control.label).map(|text| (control.label, text))).collect();
    assert!(!translated.is_empty(), "the dialog has a label that KiCad translates");
    for (english, german) in translated {
        let field = form.fields.iter().find(|field| field.label == german);
        assert!(field.is_some(), "{english} shows as {german}");
    }
}

#[test]
fn a_form_that_is_open_takes_the_new_language_at_once_and_returns_to_english() {
    let catalog = german();
    let mut s = board();
    let dialog = &crate::dialogs::page_settings::BOARD;
    crate::dialogs::open(&mut s, dialog);
    let english: Vec<String> = s.palette.form.as_ref().expect("the dialog opens").fields.iter().map(|field| field.label.clone()).collect();
    s.select_language(index_of("Deutsch"));
    let form = s.palette.form.as_ref().expect("the form stays open");
    let (control, field) = dialog.controls.iter().zip(&form.fields).find(|(control, _)| catalog.get(control.label, None).is_some_and(|text| text != control.label)).expect("the dialog has a label that KiCad translates");
    assert_eq!(field.label, catalog.get(control.label, None).unwrap());
    s.select_language(index_of("Default"));
    let labels: Vec<String> = s.palette.form.as_ref().unwrap().fields.iter().map(|field| field.label.clone()).collect();
    assert_eq!(labels, english);
}

#[test]
fn the_layers_panel_and_the_inspector_follow_the_language() {
    const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";
    if !std::path::Path::new(PIC).is_file() {
        return crate::test_skip::skipped();
    }
    let catalog = german();
    let mut rt = super::layout_tests::runtime(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(super::open::open(std::path::Path::new(PIC), s.look(), None).unwrap());
        s.manager.shown = false;
        s.set_view(View::Board);
        s.appearance.tab = super::layers_panel::appearance::Tab::Objects;
        let footprint = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints[0].uuid;
        s.set_selection(std::collections::HashSet::from([footprint]));
    });
    let shown = |rt: &rune::Runtime<State>, word: &str| rt.elements().iter().any(|e| e.text.as_deref() == Some(word));
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    assert!(shown(&rt, "Tracks"), "the objects list shows Tracks in English");
    assert!(shown(&rt, "Orientation"), "the inspector shows the property names in English");
    let tracks = catalog.get("Tracks", None).expect("KiCad translates Tracks");
    assert_ne!(tracks, "Tracks");
    rt.update(|s: &mut State, _| s.select_language(index_of("Deutsch")));
    for _ in 0..10 {
        rt.frame(1.0 / 60.0);
    }
    assert!(shown(&rt, tracks), "Tracks reads {tracks}");
    assert!(!shown(&rt, "Tracks"));
    let objects = catalog.get("Objects", None).expect("KiCad translates Objects");
    assert!(shown(&rt, objects), "the tab reads {objects}");
    let orientation = catalog.get("Orientation", None).expect("KiCad translates Orientation");
    assert!(shown(&rt, orientation) && !shown(&rt, "Orientation"), "the inspector reads {orientation}");
}
