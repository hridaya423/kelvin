use std::path::Path;

use rune::{Key, KeyEvent, Mods, Tx};
use serde_json::json;

use super::layers_panel::presets;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn opened() -> Option<State> {
    Path::new(PIC).parent().filter(|directory| directory.is_dir())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Board);
    s.appearance.hidden = std::collections::HashSet::from([kelvin_engine::settings::layer_ids::LAYER_DRC_EXCLUSION, kelvin_engine::settings::layer_ids::LAYER_BOARD_OUTLINE_AREA]);
    Some(s)
}

fn key(s: &mut State, key: Key, shift: bool, ctrl: bool) -> bool {
    let held = if ctrl { super::test_keys::control() } else { Mods::default() };
    super::on_key(s, &KeyEvent { key, mods: Mods { shift, ..held } }, &mut Tx::default())
}

fn visible(s: &State, name: &str) -> bool {
    s.doc.layers.iter().find(|layer| layer.name == name).unwrap_or_else(|| panic!("the board has the layer {name}")).visible
}

#[test]
fn the_built_in_presets_are_listed_in_the_order_of_the_names_and_a_preset_sets_the_layers_and_the_flip() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let names: Vec<String> = presets::all(&s).into_iter().map(|preset| preset.name).collect();
    assert_eq!(names, ["All Copper Layers", "All Layers", "Back Assembly View", "Back Layers", "Front Assembly View", "Front Layers", "Inner Copper Layers", "No Layers"]);
    presets::apply(&mut s, "Back Layers");
    assert!(visible(&s, "bottom_layer") && visible(&s, "B.Silkscreen") && visible(&s, "Edge.Cuts"));
    assert!(!visible(&s, "top_layer") && !visible(&s, "F.Silkscreen"));
    assert!(s.appearance.flipped, "the back presets flip the board");
    assert_eq!(presets::current(&s).as_deref(), Some("Back Layers"));
    presets::apply(&mut s, "Front Assembly View");
    assert!(!s.appearance.flipped);
    assert_eq!(s.doc.layers.iter().find(|layer| layer.id == s.doc.active_layer).unwrap().name, "F.Silkscreen", "the assembly presets set their silkscreen as the active layer");
    presets::apply(&mut s, "No Layers");
    assert!(s.doc.layers.iter().all(|layer| !layer.visible));
    presets::apply(&mut s, "All Layers");
    assert!(s.doc.layers.iter().all(|layer| layer.visible));
}

#[test]
fn the_presets_of_the_project_file_join_the_list_and_apply_their_layers_and_active_layer() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let copper: Vec<i64> = s.doc.layers.iter().filter(|layer| layer.name == "top_layer").map(|layer| i64::from(layer.id.0)).collect();
    let engine = s.engine.as_mut().unwrap();
    engine.project.as_mut().unwrap().file.set("board.layer_presets", json!([{ "name": "Top only", "activeLayer": copper[0], "flipBoard": false, "layers": copper, "renderLayers": [] }]));
    let user = presets::all(&s).into_iter().find(|preset| preset.name == "Top only").expect("the preset of the project file is listed");
    assert!(!user.builtin);
    presets::apply(&mut s, "Top only");
    assert!(visible(&s, "top_layer") && !visible(&s, "bottom_layer") && !visible(&s, "Edge.Cuts"));
    assert_eq!(presets::current(&s).as_deref(), Some("Top only"));
}

#[test]
fn ctrl_tab_opens_the_switcher_on_the_last_used_preset_tab_walks_the_list_and_enter_applies_it() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    presets::apply(&mut s, "Front Layers");
    presets::apply(&mut s, "Back Layers");
    assert_eq!(presets::mru(&s)[..2], ["Back Layers", "Front Layers"], "the last applied preset comes first");
    assert!(key(&mut s, Key::Tab, false, true), "ctrl+tab is the key of the switcher");
    let switcher = s.appearance.switcher.as_ref().expect("the key opens the switcher");
    assert_eq!(switcher.items[switcher.selected], "Front Layers", "the first press selects the preset before the present one");
    assert!(key(&mut s, Key::Tab, true, false));
    assert_eq!(s.appearance.switcher.as_ref().unwrap().selected, 0, "shift+tab goes back");
    assert!(key(&mut s, Key::Tab, false, false));
    assert!(key(&mut s, Key::Enter, false, false));
    assert!(s.appearance.switcher.is_none());
    assert_eq!(presets::current(&s).as_deref(), Some("Front Layers"));
    assert_eq!(presets::mru(&s)[0], "Front Layers");
}

#[test]
fn escape_closes_the_switcher_without_a_change() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    presets::apply(&mut s, "Back Layers");
    let before = presets::current(&s);
    key(&mut s, Key::Tab, false, true);
    assert!(s.appearance.switcher.is_some());
    assert!(key(&mut s, Key::Escape, false, false));
    assert!(s.appearance.switcher.is_none());
    assert_eq!(presets::current(&s), before);
}

#[test]
fn viewports_save_the_view_rectangle_apply_it_again_and_shift_tab_lists_them_in_the_order_of_use() {
    use super::BOARD;
    use super::layers_panel::viewports;
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    s.canvases[BOARD].set_viewport([1000.0, 600.0]);
    s.canvases[BOARD].jump_to(([50_000_000.0, 40_000_000.0], 1e-5));
    s.appearance.viewports.name = rune::TextEdit::new("Left half");
    viewports::save_current(&mut s);
    let stored = s.engine.as_ref().unwrap().project.as_ref().unwrap().file.viewports_2d();
    assert_eq!(stored.len(), 1);
    for (got, want) in [stored[0].x, stored[0].y, stored[0].w, stored[0].h].into_iter().zip([0.0, 10_000_000.0, 100_000_000.0, 60_000_000.0]) {
        assert!((got - want).abs() < 1.0, "the rectangle is the world area of the canvas: {got} against {want}");
    }

    s.canvases[BOARD].jump_to(([90_000_000.0, 70_000_000.0], 2e-5));
    s.appearance.viewports.name = rune::TextEdit::new("Pad");
    viewports::save_current(&mut s);
    viewports::apply(&mut s, "Left half");
    assert!((s.canvases[BOARD].center[0] - 50_000_000.0).abs() < 1.0 && (s.canvases[BOARD].center[1] - 40_000_000.0).abs() < 1.0);
    assert!((s.canvases[BOARD].points_per_nm - 1e-5).abs() < 1e-12, "the zoom shows the whole rectangle");
    assert_eq!(viewports::mru(&s), ["Left half", "Pad"]);

    assert!(key(&mut s, Key::Tab, true, false), "shift+tab is the key of the viewport switcher");
    let switcher = s.appearance.switcher.as_ref().expect("the key opens the switcher");
    assert!(switcher.viewports);
    assert_eq!(switcher.items[switcher.selected], "Pad", "the first press selects the viewport used before the present one");
    assert!(key(&mut s, Key::Enter, false, false));
    assert!((s.canvases[BOARD].center[0] - 90_000_000.0).abs() < 1.0 && (s.canvases[BOARD].center[1] - 70_000_000.0).abs() < 1.0);
    assert_eq!(viewports::mru(&s)[0], "Pad");

    viewports::delete(&mut s, "Pad");
    assert_eq!(s.engine.as_ref().unwrap().project.as_ref().unwrap().file.viewports_2d().len(), 1);
    assert_eq!(viewports::mru(&s), ["Left half"]);
}

#[test]
fn the_check_mark_goes_to_the_first_preset_in_the_order_of_the_names_whatever_its_kind() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    presets::apply(&mut s, "Front Layers");
    for name in ["Zzz copy", "Aaa copy"] {
        s.appearance.preset_name = rune::TextEdit::new(name);
        presets::save_current(&mut s);
    }
    assert_eq!(presets::current(&s).as_deref(), Some("Aaa copy"), "a user preset that sorts first wins");
    presets::delete(&mut s, "Aaa copy");
    assert_eq!(presets::current(&s).as_deref(), Some("Front Layers"), "a built-in preset that sorts before a user preset wins");
}

#[test]
fn a_built_in_preset_matches_only_with_the_default_objects_and_applies_the_objects_of_the_last_built_in_choice() {
    use kelvin_engine::settings::layer_ids::{LAYER_PADS, LAYER_ZONES};
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    presets::apply(&mut s, "Front Layers");
    assert_eq!(presets::current(&s).as_deref(), Some("Front Layers"));
    s.appearance.set_visible(LAYER_PADS, false);
    assert_eq!(presets::current(&s), None, "a built-in preset carries the default objects: hiding the pads matches no preset");
    presets::apply(&mut s, "Back Layers");
    assert!(!s.appearance.visible(LAYER_PADS), "the objects of the last built-in choice are kept");
    s.appearance.set_visible(LAYER_ZONES, false);
    s.appearance.preset_name = rune::TextEdit::new("Mine");
    presets::save_current(&mut s);
    presets::apply(&mut s, "Front Layers");
    assert!(s.appearance.visible(LAYER_ZONES) && !s.appearance.visible(LAYER_PADS), "the preset chosen after a user preset takes the objects stored before it");
    presets::apply(&mut s, "Mine");
    assert!(!s.appearance.visible(LAYER_ZONES), "a user preset applies its own objects");
    presets::apply(&mut s, "All Layers");
    assert!(s.appearance.visible(LAYER_ZONES) && !s.appearance.visible(LAYER_PADS), "the objects of the user preset do not become the stored ones");
}

#[test]
fn a_saved_preset_holds_every_layer_bit_of_the_visible_set_including_layers_that_the_board_does_not_enable() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let enabled: Vec<i64> = s.doc.layers.iter().map(|row| i64::from(row.id.0)).collect();
    assert!(enabled.len() < 60, "the board does not enable every layer");
    s.appearance.preset_name = rune::TextEdit::new("Everything");
    presets::save_current(&mut s);
    let stored = |s: &State, name: &str| s.engine.as_ref().unwrap().project.as_ref().unwrap().file.layer_presets().into_iter().find(|preset| preset.name == name).unwrap().layers;
    let all = stored(&s, "Everything");
    assert!(all.len() > enabled.len() && enabled.iter().all(|id| all.contains(id)), "the visible set of a new project holds every layer, enabled or not: {all:?}");
    assert_eq!(presets::current(&s).as_deref(), Some("All Layers"), "the saved bits equal those of All Layers, which sorts before Everything");
    presets::apply(&mut s, "Front Layers");
    s.appearance.preset_name = rune::TextEdit::new("Front only");
    presets::save_current(&mut s);
    let front = stored(&s, "Front only");
    assert!(front.iter().all(|id| enabled.contains(id) || kelvin_engine::pcb::layer::Lset::front_mask().contains(kelvin_engine::pcb::layer::PcbLayerId(*id as i32))), "a built-in preset clears the bits of layers that the board does not enable: {front:?}");
    assert!(front.len() < all.len());
    presets::apply(&mut s, "Everything");
    assert_eq!(stored(&s, "Everything"), all);
    assert_eq!(presets::current(&s).as_deref(), Some("All Layers"), "the first preset with these bits is the built-in All Layers: it sorts before Everything");
}
