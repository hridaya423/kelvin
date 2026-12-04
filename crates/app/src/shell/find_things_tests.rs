use rune::{Key, KeyEvent, Mods, PointerButton};

use super::keymap::{Action, Preset};
use super::palette::menubar::BUTTON;
use super::right_drag_tests::board;
use super::{BOARD, State, View};

fn press(rt: &mut rune::Runtime<State>, key: &str) {
    let rect = super::layout_tests::rect_of(rt, key);
    let at = (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
    rt.button_down(at.0, at.1, PointerButton::Primary);
    rt.button_up(at.0, at.1, PointerButton::Primary);
    rt.frame(1.0 / 60.0);
}

fn on_screen(rt: &rune::Runtime<State>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key))
}

fn bar_open(rt: &rune::Runtime<State>) -> bool {
    rt.state.palette.menu.as_ref().is_some_and(|menu| menu.anchor == Some(BUTTON))
}

fn alt(rt: &mut rune::Runtime<State>, pressed: bool) {
    let mods = Mods { alt: !pressed, ..Mods::default() };
    rt.physical_input(rune::PhysicalInput::Key { key: rune::PhysicalKeyCode::AltLeft, mods, pressed, repeat: false });
    rt.frame(1.0 / 60.0);
}

#[test]
fn the_menu_button_alt_and_f10_open_the_menu_bar_and_the_keyboard_walks_it() {
    let Some((mut rt, _)) = board() else { return crate::test_skip::skipped() };
    press(&mut rt, BUTTON);
    assert!(bar_open(&rt), "the menu button opens the menus");
    let titles: Vec<String> = rt.state.palette.menu.as_ref().unwrap().rows.iter().filter_map(|row| if let super::palette::menu::Row::Submenu { title, .. } = row { Some((*title).to_owned()) } else { None }).collect();
    assert!(titles.iter().any(|t| t == "Help") && titles.iter().any(|t| t == "Selection"), "{titles:?}");
    press(&mut rt, BUTTON);
    assert!(!bar_open(&rt));

    rt.set_modifier_keys(true);
    alt(&mut rt, true);
    alt(&mut rt, false);
    assert!(bar_open(&rt), "a tap of Alt opens the menus");
    rt.frame(1.0 / 60.0);
    rt.key(KeyEvent { key: Key::Right, mods: Mods::default() });
    rt.frame(1.0 / 60.0);
    assert!(rt.state.palette.menu.as_ref().unwrap().open.is_some(), "Right opens the focused menu");
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    rt.frame(1.0 / 60.0);
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    rt.frame(1.0 / 60.0);
    assert!(!bar_open(&rt), "Escape closes the menus");

    rt.key(KeyEvent { key: Key::Function(10), mods: Mods::default() });
    rt.frame(1.0 / 60.0);
    assert!(bar_open(&rt), "F10 opens the menus");
    rt.key(KeyEvent { key: Key::Function(10), mods: Mods::default() });
    rt.frame(1.0 / 60.0);

    alt(&mut rt, true);
    rt.key(KeyEvent { key: Key::Text("x".into()), mods: Mods { alt: true, ..Mods::default() } });
    alt(&mut rt, false);
    assert!(!bar_open(&rt), "Alt held for a shortcut opens nothing");
}

#[test]
fn the_wheel_zooms_the_board_under_an_open_dialog_and_the_dialog_stays() {
    let Some((mut rt, _)) = board() else { return crate::test_skip::skipped() };
    rt.update(|s: &mut State, _| {
        s.ui.palette_open = true;
        super::palette::open_form(s, "board.add_text");
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.state.palette.form.is_some());
    let before = rt.state.canvases[BOARD].points_per_nm;
    rt.wheel_event(rune::WheelEvent::new(0.0, 10.0).at(60.0, 450.0));
    rt.frame(1.0 / 60.0);
    assert_ne!(rt.state.canvases[BOARD].points_per_nm, before, "the wheel zooms the canvas below the dialog");
    assert!(rt.state.palette.form.is_some(), "the dialog stays open");
}

#[test]
fn the_status_bar_names_the_keys_only_when_they_are_not_the_default_and_a_click_switches_back() {
    let Some((mut rt, _)) = board() else { return crate::test_skip::skipped() };
    assert_eq!(rt.state.keymap.preset, Preset::Kelvin);
    assert!(!on_screen(&rt, "status-keymap"), "the default keys need no name");
    rt.update(|s: &mut State, _| s.run(Action::SwitchKeymap));
    for _ in 0..10 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(rt.state.keymap.preset, Preset::KiCad);
    press(&mut rt, "status-keymap");
    assert_eq!(rt.state.keymap.preset, Preset::Kelvin);
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    assert!(!on_screen(&rt, "status-keymap"));
}

#[test]
fn the_schematic_strip_has_annotate_erc_and_assign_footprints_and_the_empty_gerber_view_offers_open() {
    let Some((mut rt, _)) = board() else { return crate::test_skip::skipped() };
    rt.update(|s: &mut State, _| s.set_view(View::Schematic));
    for _ in 0..10 {
        rt.frame(1.0 / 60.0);
    }
    for action in [Action::Annotate, Action::RunErc, Action::AssignFootprints] {
        let key = format!("sch-tool-{}", rt.state.keymap.binding(action).name);
        assert!(on_screen(&rt, &key), "{key} has a button on the schematic strip");
    }
    rt.update(|s: &mut State, _| s.set_view(View::Gerber));
    for _ in 0..10 {
        rt.frame(1.0 / 60.0);
    }
    assert!(on_screen(&rt, "gerber-open"), "the empty Gerber view offers Open");
}

#[test]
fn footprint_properties_names_the_path_it_tried_for_a_missing_model() {
    let Some((rt, _)) = board() else { return crate::test_skip::skipped() };
    let tried = rt.state.model_not_found("${KIPRJMOD}/models/not-there.step").expect("the model is missing");
    assert!(tried.ends_with("not-there.step") && !tried.contains("${"), "{tried}");
    assert_eq!(rt.state.model_not_found(""), None);
}

#[test]
fn the_chooser_preview_follows_the_list_a_few_frames_after_the_last_key() {
    let Some((mut rt, at)) = board() else { return crate::test_skip::skipped() };
    rt.update(|s: &mut State, _| s.set_view(View::Schematic));
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    rt.pointer_move(at.0, at.1);
    rt.frame(1.0 / 60.0);
    rt.key(KeyEvent { key: Key::Text("a".into()), mods: Mods::default() });
    rt.frame(1.0 / 60.0);
    for letter in ["c", "a", "p"] {
        rt.key(KeyEvent { key: Key::Text(letter.into()), mods: Mods::default() });
        rt.frame(1.0 / 60.0);
    }
    let waiting = std::time::Instant::now();
    while super::chooser::loading(&rt.state) && waiting.elapsed().as_secs() < 60 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        rt.frame(1.0 / 60.0);
    }
    for _ in 0..10 {
        rt.frame(1.0 / 60.0);
    }
    let chooser = rt.state.chooser.as_ref().expect("the chooser is open");
    assert!(chooser.drawn, "the preview of {:?} is drawn", chooser.hit().map(|hit| hit.lib_id.clone()));
}

#[test]
fn the_empty_gerber_view_draws_no_crosshair_at_a_pointer_that_the_board_left_behind() {
    let Some((mut rt, _)) = board() else { return crate::test_skip::skipped() };
    rt.update(|s: &mut State, _| {
        s.set_view(View::Gerber);
        s.ui.pointer = Some([347.0, 29.0]);
    });
    for _ in 0..10 {
        rt.frame(1.0 / 60.0);
    }
    assert!(super::tools::cursor(&rt.state).is_some(), "the pointer and the settings ask for a crosshair");
    assert!(!on_screen(&rt, "cursor"), "the empty view has no canvas, so no crosshair");
}
