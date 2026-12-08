// Port of KiCad 10.0.8 pcbnew/sel_layer.cpp (ROUTER_TOOL::SelectCopperLayerPair and SELECT_COPPER_LAYERS_PAIR_DIALOG:
// the copper layers as two lists, the top and the bottom layer of the pair, and the preset pairs of the project)
// and pcbnew/tools/pcb_control.cpp (PCB_CONTROL::CycleLayerPresets).

use kelvin_engine::pcb::layer::{B_CU, F_CU, PcbLayerId};
use kelvin_engine::project::layer_pairs::{LayerPair, LayerPairInfo};
use rune::{Color, Cursor, El, Key, KeyEvent, TextEdit, Tx, col, edit_access, el, icon, row, spacer, text, text_input};
use serde_json::{Value, json};

use super::super::chrome::surface;
use super::super::{State, View};
use super::route;
use super::size_card::{heading, menu_row};
use crate::theme::{motion, radius, space, text as ty};

const CARD_W: f32 = 420.0;
const TITLE: &str = "Layer pair";

pub fn open(s: &mut State) {
    if s.ui.view == View::Board && s.engine.is_some() {
        s.tools.via_card = None;
        s.tools.pair_card = true;
        sync_names(s);
    }
}

fn stored(s: &State) -> Vec<LayerPairInfo> {
    s.engine.as_ref().map(|engine| engine.route_layer_pairs().layer_pairs().to_vec()).unwrap_or_default()
}

fn sync_names(s: &mut State) {
    s.tools.pair_names = stored(s).iter().map(|info| TextEdit::new(info.name.as_deref().unwrap_or_default())).collect();
}

fn presets_json(s: &State, infos: &[LayerPairInfo]) -> Value {
    let layers = names(s);
    Value::Array(
        infos
            .iter()
            .map(|info| {
                let mut item = json!({ "top": name_of(&layers, info.pair.layer_a), "bottom": name_of(&layers, info.pair.layer_b), "enabled": info.enabled });
                if let Some(name) = &info.name {
                    item["name"] = json!(name);
                }
                item
            })
            .collect(),
    )
}

fn replace_presets(s: &mut State, infos: &[LayerPairInfo]) -> bool {
    let pairs = presets_json(s, infos);
    match route::session_step(s, "route.set_layer_pairs", json!({ "pairs": pairs }), TITLE) {
        Ok(()) => {
            s.doc.dirty = true;
            true
        }
        Err(error) => {
            s.toast_refusal(TITLE, "route.set_layer_pair", &error);
            false
        }
    }
}

fn add_current(s: &mut State) {
    let Some(engine) = s.engine.as_ref() else { return };
    let current = engine.route_layer_pairs().current_layer_pair();
    let mut infos = stored(s);
    if infos.iter().any(|info| info.pair.has_same_layers(&current)) {
        return;
    }
    infos.push(LayerPairInfo { pair: current, enabled: true, name: None });
    if replace_presets(s, &infos) {
        sync_names(s);
    }
}

fn remove(s: &mut State, index: usize) {
    let mut infos = stored(s);
    if index < infos.len() {
        infos.remove(index);
        if replace_presets(s, &infos) {
            sync_names(s);
        }
    }
}

fn toggle_enabled(s: &mut State, index: usize) {
    let mut infos = stored(s);
    if let Some(info) = infos.get_mut(index) {
        info.enabled = !info.enabled;
        replace_presets(s, &infos);
    }
}

fn rename(s: &mut State, index: usize) {
    let text = s.tools.pair_names.get(index).map(|edit| edit.text.trim().to_owned()).unwrap_or_default();
    let mut infos = stored(s);
    if let Some(info) = infos.get_mut(index) {
        info.name = (!text.is_empty()).then_some(text);
        replace_presets(s, &infos);
    }
}

pub fn close(s: &mut State) {
    s.tools.pair_card = false;
}

pub fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.tools.pair_card && ev.key == Key::Escape {
        tx.instant();
        close(s);
        return true;
    }
    false
}

pub fn cycle(s: &mut State) {
    if s.ui.view == View::Board
        && let Err(error) = route::session_step(s, "route.cycle_layer_pair", json!({}), TITLE)
    {
        s.toast_refusal(TITLE, "route.set_layer_pair", &error);
    }
}

fn pick(s: &mut State, top: &str, bottom: &str, close_after: bool) {
    match route::session_step(s, "route.set_layer_pair", json!({ "top": top, "bottom": bottom }), TITLE) {
        Ok(()) if close_after => close(s),
        Ok(()) => {}
        Err(error) => s.toast_refusal(TITLE, "route.set_layer_pair", &error),
    }
}

pub fn suffix(s: &State) -> String {
    let Some(engine) = s.engine.as_ref() else { return String::new() };
    let pair = engine.route_layer_pairs().current_layer_pair();
    if pair.has_same_layers(&LayerPair::new(F_CU, B_CU)) {
        return String::new();
    }
    let layers = names(s);
    format!(" · {} / {}", name_of(&layers, pair.layer_a), name_of(&layers, pair.layer_b))
}

pub(super) fn names(s: &State) -> Vec<(PcbLayerId, String)> {
    let Some(board) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).map(|(_, b)| b) else { return Vec::new() };
    board.enabled_layers.cu_stack().into_iter().map(|layer| (layer, board.layer_name(layer))).collect()
}

fn layer_column(s: &State, side: &'static str, layers: &[(PcbLayerId, String)], chosen: PcbLayerId, other: PcbLayerId) -> El {
    let on_top = side == "top";
    col().grow(1.0).min_w(0.0).child(heading(s, if on_top { "Top layer" } else { "Bottom layer" })).children(layers.iter().map(|(layer, name)| {
        let (top, bottom) = if on_top { (name.clone(), name_of(layers, other)) } else { (name_of(layers, other), name.clone()) };
        menu_row(s, format!("pair-{side}-{}", layer.0), name.clone(), *layer == chosen, move |s: &mut State| pick(s, &top, &bottom, false))
    }))
}

fn name_of(layers: &[(PcbLayerId, String)], layer: PcbLayerId) -> String {
    layers.iter().find(|(l, _)| *l == layer).map(|(_, name)| name.clone()).unwrap_or_default()
}

pub fn view(s: &State) -> Option<El> {
    if !s.tools.pair_card || s.ui.view != View::Board {
        return None;
    }
    let c = &s.theme.c;
    let settings = s.engine.as_ref()?.route_layer_pairs();
    let current = settings.current_layer_pair();
    let layers = names(s);
    let presets = settings.layer_pairs();
    let preset_rows = presets.iter().enumerate().map(|(i, info)| preset_row(s, &layers, i, info, info.pair.has_same_layers(&current)));
    let presets_block = (!presets.is_empty()).then(|| col().child(heading(s, "Presets")).children(preset_rows).child(el().h(1.0).mx(space::ROW_PAD).my(4.0).fill(c.rule)));
    let add_exists = presets.iter().any(|info| info.pair.has_same_layers(&current));
    let add = row().px(space::ROW_PAD).py(4.0).child(add_button(s, add_exists));
    let columns = row().gap(4.0).child(layer_column(s, "top", &layers, current.layer_a, current.layer_b)).child(layer_column(s, "bottom", &layers, current.layer_b, current.layer_a));
    let warning = (current.layer_a == current.layer_b).then(|| row().px(space::ROW_PAD).py(4.0).child(text("Top and bottom layers are the same.").font(ty::MICRO).color(c.warning)));
    let panel = surface(c)
        .key("pair-card")
        .w(CARD_W)
        .padding(4.0)
        .role("menu")
        .transition(motion::fade(motion::FAST, motion::FAST_EXIT))
        .child(row().h(space::ROW_H).px(space::ROW_PAD).items_center().child(text("Layer pair for routing").font(ty::LABEL_STRONG).color(c.ink)).child(spacer()))
        .child(el().h(1.0).mx(space::ROW_PAD).my(4.0).fill(c.rule))
        .children(presets_block)
        .child(columns)
        .children(warning)
        .child(add)
        .child(
            crate::shell::chrome::button(&s.theme.kit, "pair-done", "Done", crate::shell::chrome::Weight::Primary).mx(space::ROW_PAD).my(6.0).on_press(close),
        );
    Some(row().key("pair-card-row").pin(Some(0.0), Some(space::TOOL_STRIP_TOP + 44.0), Some(0.0), None).justify_center().child(panel))
}

fn preset_row(s: &State, layers: &[(PcbLayerId, String)], index: usize, info: &LayerPairInfo, current: bool) -> El {
    let c = &s.theme.c;
    let (top, bottom) = (name_of(layers, info.pair.layer_a), name_of(layers, info.pair.layer_b));
    let label = format!("{top} / {bottom}");
    let mark = el()
        .size(14.0, 14.0)
        .center()
        .radius(radius::TIP)
        .fill(if info.enabled { c.accent } else { Color::TRANSPARENT })
        .border(if info.enabled { 0.0 } else { 1.0 }, c.edge)
        .child(icon(&rune_kit::glyphs::CHECK, 12.0).color(c.panel).opacity(if info.enabled { 1.0 } else { 0.0 }));
    let enable = row()
        .key(format!("pair-enable-{index}"))
        .size(24.0, space::ROW_H)
        .items_center()
        .justify_center()
        .cursor(Cursor::Pointer)
        .role("checkbox")
        .checked(info.enabled)
        .label("Enabled")
        .on_press(move |s: &mut State| toggle_enabled(s, index))
        .child(mark);
    let activate = row()
        .key(format!("pair-preset-{index}"))
        .h(space::ROW_H)
        .w(200.0)
        .px(6.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if current { c.hover } else { Color::TRANSPARENT })
        .cursor(Cursor::Pointer)
        .role("menuitem")
        .on_press(move |s: &mut State| pick(s, &top, &bottom, true))
        .child(text(label).font(ty::LABEL).color(c.ink).truncate());
    let name_edit = text_input(s.tools.pair_names.get(index).unwrap_or(&s.palette.spare), ty::BODY)
        .color(c.ink)
        .key(format!("pair-name-{index}"))
        .label("Preset name")
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .caret(c.accent, c.accent_wash)
        .on_edit(edit_access(move |s: &mut State| match s.tools.pair_names.get_mut(index) {
            Some(edit) => edit,
            None => &mut s.palette.spare,
        }))
        .on_input_change(move |s: &mut State, _| rename(s, index));
    let name_box = row().h(24.0).grow(1.0).min_w(0.0).px(6.0).items_center().fill(c.well).radius(radius::ROW).border(0.5, c.edge).focus_within_ring(1.0, -1.0, c.accent).child(name_edit);
    let remove_button = el()
        .key(format!("pair-remove-{index}"))
        .size(24.0, 24.0)
        .center()
        .radius(radius::TIP)
        .hover(c.hover).press(c.pressed)
        .cursor(Cursor::Pointer)
        .role("button")
        .label("Remove preset")
        .on_press(move |s: &mut State| remove(s, index))
        .child(icon(&rune_kit::glyphs::CLOSE, 14.0).color(c.ink_muted));
    row().px(space::ROW_PAD).gap(6.0).items_center().child(enable).child(activate).child(name_box).child(remove_button)
}

fn add_button(s: &State, exists: bool) -> El {
    let c = &s.theme.c;
    let button = row().key("pair-add").h(28.0).px(12.0).items_center().justify_center().radius(radius::ROW).role("button").label("Add to presets").disabled(exists);
    if exists {
        button.fill(c.well).border(0.5, c.edge).child(text("Add to presets").font(ty::LABEL_STRONG).color(c.ink_muted))
    } else {
        button.fill(c.hover).cursor(Cursor::Pointer).on_press(add_current).child(text("Add to presets").font(ty::LABEL_STRONG).color(c.ink))
    }
}

pub fn scene(s: &mut State, kind: &str) {
    s.ui.view = View::Board;
    open(s);
    if kind == "presets" {
        pick(s, "F.Cu", "B.Cu", false);
        add_current(s);
        s.tools.pair_names[0] = TextEdit::new("Outer");
        rename(s, 0);
        pick(s, "B.Cu", "B.Cu", false);
        add_current(s);
        toggle_enabled(s, 1);
        pick(s, "F.Cu", "B.Cu", false);
    }
    if kind == "inner" {
        let layers = names(s);
        if let (Some((_, top)), Some((_, bottom))) = (layers.get(1), layers.last()) {
            let (top, bottom) = (top.clone(), bottom.clone());
            pick(s, &top, &bottom, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn board() -> State {
        let path = Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"));
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.ui.view = View::Board;
        s
    }

    #[test]
    fn presets_are_added_renamed_disabled_and_removed_in_the_card_and_the_project_keeps_the_list() {
        let mut s = board();
        open(&mut s);
        assert!(stored(&s).is_empty() && !s.engine.as_ref().unwrap().project_modified());
        pick(&mut s, "F.Cu", "B.Cu", false);
        add_current(&mut s);
        add_current(&mut s);
        let infos = stored(&s);
        assert_eq!(infos.len(), 1, "the same pair is added once");
        assert!((infos[0].enabled, infos[0].name.clone()) == (true, None));
        assert_eq!(s.tools.pair_names.len(), 1);
        s.tools.pair_names[0] = TextEdit::new("Outer");
        rename(&mut s, 0);
        assert_eq!(stored(&s)[0].name.as_deref(), Some("Outer"));
        toggle_enabled(&mut s, 0);
        assert!(!stored(&s)[0].enabled);
        assert!(s.engine.as_ref().unwrap().route_layer_pairs().enabled_layer_pairs().0.iter().all(|info| info.name.as_deref() != Some("Outer")), "a disabled preset leaves the cycle");
        assert!(s.engine.as_ref().unwrap().project_modified(), "the list is a change of the project file");
        s.tools.pair_names[0] = TextEdit::new("");
        rename(&mut s, 0);
        assert_eq!(stored(&s)[0].name, None, "an empty name clears the name");
        remove(&mut s, 0);
        assert!(stored(&s).is_empty() && s.tools.pair_names.is_empty());
    }

    #[test]
    fn a_change_of_the_project_file_alone_is_unsaved_work_and_leaving_asks_first() {
        let (directory, mut s) = crate::shell::plot_board_tests::board_copy("rv-fix4-project-only");
        open(&mut s);
        assert!(!s.unsaved_work() && !s.doc.dirty);
        pick(&mut s, "F.Cu", "B.Cu", false);
        add_current(&mut s);
        let engine = s.engine.as_ref().unwrap();
        assert!(engine.project_modified() && engine.modified().is_empty(), "only the project file changed");
        assert!(s.unsaved_work(), "closing must ask");
        assert!(s.doc.dirty, "the window shows the change");
        assert!(crate::shell::model::Document::from_engine(engine, &[]).dirty, "and a rebuilt view keeps showing it");
        let left = std::rc::Rc::new(std::cell::Cell::new(false));
        let gone = left.clone();
        s.before_leaving_the_project(move |_| gone.set(true));
        assert!(!left.get(), "leaving waits for the answer");
        assert!(s.save_now());
        assert!(!s.unsaved_work() && !s.doc.dirty, "a save clears it");
        let _ = std::fs::remove_dir_all(&directory);
    }
}
