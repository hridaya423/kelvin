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
    Some(s)
}

fn key(s: &mut State, key: Key, shift: bool, cmd: bool) -> bool {
    super::on_key(s, &KeyEvent { key, mods: Mods { shift, cmd, ..Mods::default() } }, &mut Tx::default())
}

fn visible(s: &State, name: &str) -> bool {
    s.doc.layers.iter().find(|layer| layer.name == name).unwrap_or_else(|| panic!("the board has the layer {name}")).visible
}

#[test]
fn the_built_in_presets_are_listed_in_the_order_of_the_names_and_a_preset_sets_the_layers_and_the_flip() {
    let Some(mut s) = opened() else { return };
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
    let Some(mut s) = opened() else { return };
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
    let Some(mut s) = opened() else { return };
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
    let Some(mut s) = opened() else { return };
    presets::apply(&mut s, "Back Layers");
    let before = presets::current(&s);
    key(&mut s, Key::Tab, false, true);
    assert!(s.appearance.switcher.is_some());
    assert!(key(&mut s, Key::Escape, false, false));
    assert!(s.appearance.switcher.is_none());
    assert_eq!(presets::current(&s), before);
}

#[test]
fn save_preset_stores_the_layers_the_flip_and_the_objects_in_the_project_and_applying_it_restores_them() {
    use kelvin_engine::settings::layer_ids::{LAYER_TRACKS, LAYER_VIAS};
    let Some(mut s) = opened() else { return };
    presets::apply(&mut s, "Front Layers");
    s.appearance.set_visible(LAYER_TRACKS, false);
    s.appearance.preset_name = rune::TextEdit::new("All Layers");
    presets::save_current(&mut s);
    assert!(s.ui.toasts.last().is_some_and(|toast| toast.detail.starts_with("Default presets cannot be modified.")), "a name of a built-in preset is refused");
    assert!(s.engine.as_ref().unwrap().project.as_ref().unwrap().file.layer_presets().is_empty());

    s.appearance.preset_name = rune::TextEdit::new("  Front no tracks  ");
    presets::save_current(&mut s);
    let stored = s.engine.as_ref().unwrap().project.as_ref().unwrap().file.layer_presets();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].name, "Front no tracks");
    assert_eq!(stored[0].active_layer, -2);
    assert!(!stored[0].flip_board && !stored[0].render_layers.iter().any(|name| name == "tracks") && stored[0].render_layers.iter().any(|name| name == "vias"));
    assert_eq!(presets::mru(&s)[0], "Front no tracks");
    assert_eq!(presets::current(&s).as_deref(), Some("Front no tracks"));
    assert!(s.appearance.preset_name.text.is_empty(), "the name is cleared after the save");

    presets::apply(&mut s, "Back Layers");
    s.appearance.set_visible(LAYER_TRACKS, true);
    s.appearance.set_visible(LAYER_VIAS, false);
    assert_eq!(presets::current(&s).as_deref(), Some("Back Layers"), "the built-in presets do not look at the objects");
    presets::apply(&mut s, "Front no tracks");
    assert!(!s.appearance.flipped && !s.appearance.visible(LAYER_TRACKS) && s.appearance.visible(LAYER_VIAS), "the preset restores the object visibility");
    assert!(visible(&s, "top_layer") && !visible(&s, "bottom_layer"));

    s.appearance.set_visible(LAYER_VIAS, false);
    s.appearance.preset_name = rune::TextEdit::new("Front no tracks");
    presets::save_current(&mut s);
    let stored = s.engine.as_ref().unwrap().project.as_ref().unwrap().file.layer_presets();
    assert_eq!(stored.len(), 1, "the same name overwrites");
    assert!(!stored[0].render_layers.iter().any(|name| name == "vias"));

    presets::delete(&mut s, "Front no tracks");
    assert!(s.engine.as_ref().unwrap().project.as_ref().unwrap().file.layer_presets().is_empty());
    assert!(!presets::mru(&s).iter().any(|name| name == "Front no tracks"));
}

#[test]
fn viewports_save_the_view_rectangle_apply_it_again_and_shift_tab_lists_them_in_the_order_of_use() {
    use super::BOARD;
    use super::layers_panel::viewports;
    let Some(mut s) = opened() else { return };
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
