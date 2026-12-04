use std::path::Path;

use kelvin_engine::pcb::model3d::viewer::board_adapter::{FOLLOW_PCB, FOLLOW_PLOT_SETTINGS};
use kelvin_engine::settings::eda_3d_viewer_settings::LayerPreset3d;
use rune::{Key, KeyEvent, Mods, Tx};

use super::keymap::Action;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn opened() -> Option<State> {
    Path::new(PIC).parent().filter(|directory| directory.is_dir())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.run(Action::View3d);
    assert_eq!(s.ui.view, View::Board3d);
    Some(s)
}

fn key(s: &mut State, key: Key, mods: Mods) -> bool {
    super::on_key(s, &KeyEvent { key, mods }, &mut Tx::default())
}

fn ctrl() -> Mods {
    super::test_keys::control()
}

fn names(s: &State) -> Vec<String> {
    s.viewer3d.switcher.as_ref().expect("the switcher is open").names.clone()
}

#[test]
fn ctrl_tab_in_the_3d_viewer_lists_the_layer_presets_in_the_order_of_use_and_enter_applies_the_chosen_one() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    for name in ["Top", "Bottom"] {
        s.viewer3d.cfg.layer_presets.0.push(LayerPreset3d::new(name));
    }
    assert!(key(&mut s, Key::Tab, ctrl()), "ctrl+tab is the key of the preset switcher");
    assert_eq!(names(&s), [FOLLOW_PCB, FOLLOW_PLOT_SETTINGS, "legacy colors", "Top", "Bottom"], "before any use the list is the follow modes, then the presets in their order");
    assert_eq!(s.viewer3d.switcher.as_ref().unwrap().selected, 1);
    assert!(key(&mut s, Key::Escape, Mods::default()));
    assert!(s.viewer3d.switcher.is_none(), "escape closes it without a change");

    s.use_preset_3d("Bottom");
    s.use_preset_3d("Top");
    assert!(key(&mut s, Key::Tab, ctrl()));
    assert_eq!(names(&s)[..3], ["Top", "Bottom", FOLLOW_PCB]);
    assert_eq!(s.viewer3d.switcher.as_ref().unwrap().selected, 1, "the first press selects the preset used before the present one");
    assert!(key(&mut s, Key::Tab, ctrl()));
    assert_eq!(s.viewer3d.switcher.as_ref().unwrap().selected, 2, "Tab walks down");
    assert!(key(&mut s, Key::Tab, Mods { shift: true, ..ctrl() }));
    assert_eq!(s.viewer3d.switcher.as_ref().unwrap().selected, 1, "shift+Tab walks up");
    assert!(key(&mut s, Key::Enter, Mods::default()));
    assert!(s.viewer3d.switcher.is_none());
    assert_eq!(s.viewer3d.preset_mru[0], "Bottom", "the chosen preset moves to the front");
}

#[test]
fn alt_tab_and_ctrl_shift_tab_in_the_3d_viewer_list_the_viewports_in_the_order_of_use() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    key(&mut s, Key::Tab, Mods { alt: true, ..Mods::default() });
    assert!(s.viewer3d.switcher.is_none(), "no viewport, no switcher");
    for name in ["Front", "Rear"] {
        s.viewer3d.viewport_name = rune::TextEdit::new(name);
        s.save_viewport_3d();
    }
    assert!(key(&mut s, Key::Tab, Mods { alt: true, ..Mods::default() }), "alt+tab is the key of the viewport switcher");
    assert_eq!(names(&s), ["Rear", "Front"]);
    assert!(s.viewer3d.switcher.as_ref().unwrap().viewports);
    assert!(key(&mut s, Key::Enter, Mods::default()));
    assert!(key(&mut s, Key::Tab, Mods { shift: true, ..ctrl() }), "ctrl+shift+tab does the same where the system takes alt+tab");
    assert_eq!(names(&s), ["Front", "Rear"], "the applied viewport moved to the front");
}
