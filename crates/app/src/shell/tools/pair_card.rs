// Port of KiCad 10.0.8 pcbnew/sel_layer.cpp (ROUTER_TOOL::SelectCopperLayerPair and SELECT_COPPER_LAYERS_PAIR_DIALOG:
// the copper layers as two lists, the top and the bottom layer of the pair, and the preset pairs of the project)
// and pcbnew/tools/pcb_control.cpp (PCB_CONTROL::CycleLayerPresets).

use kelvin_engine::pcb::layer::{B_CU, F_CU, PcbLayerId};
use kelvin_engine::project::layer_pairs::LayerPair;
use rune::{Cursor, El, Key, KeyEvent, Tx, col, el, row, spacer, text};
use serde_json::json;

use super::super::chrome::surface;
use super::super::{State, View};
use super::route;
use super::size_card::{heading, menu_row};
use crate::theme::{motion, radius, space, text as ty};

const CARD_W: f32 = 320.0;
const TITLE: &str = "Layer pair";

pub fn open(s: &mut State) {
    if s.ui.view == View::Board && s.engine.is_some() {
        s.tools.via_card = None;
        s.tools.pair_card = true;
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
        s.toast(TITLE, error.to_string(), false);
    }
}

fn pick(s: &mut State, top: &str, bottom: &str, close_after: bool) {
    match route::session_step(s, "route.set_layer_pair", json!({ "top": top, "bottom": bottom }), TITLE) {
        Ok(()) if close_after => close(s),
        Ok(()) => {}
        Err(error) => s.toast(TITLE, error.to_string(), false),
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
    let (presets, _) = settings.enabled_layer_pairs();
    let preset_rows = presets.iter().enumerate().map(|(i, info)| {
        let (top, bottom) = (name_of(&layers, info.pair.layer_a), name_of(&layers, info.pair.layer_b));
        let label = match &info.name {
            Some(name) => format!("{top} / {bottom} ({name})"),
            None => format!("{top} / {bottom}"),
        };
        let (a, b) = (top.clone(), bottom.clone());
        menu_row(s, format!("pair-preset-{i}"), label, info.pair.has_same_layers(&current), move |s: &mut State| pick(s, &a, &b, true))
    });
    let presets_block = (!presets.is_empty()).then(|| col().child(heading(s, "Presets")).children(preset_rows).child(el().h(1.0).mx(space::ROW_PAD).my(4.0).fill(c.rule)));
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
        .child(
            row()
                .key("pair-done")
                .h(28.0)
                .mx(space::ROW_PAD)
                .my(6.0)
                .items_center()
                .justify_center()
                .radius(radius::ROW)
                .fill(c.accent)
                .cursor(Cursor::Pointer)
                .role("button")
                .on_press(close)
                .child(text("Done").font(ty::LABEL_STRONG).color(c.accent_ink)),
        );
    Some(row().key("pair-card-row").pin(Some(0.0), Some(space::TOOL_STRIP_TOP + 44.0), Some(0.0), None).justify_center().child(panel))
}

pub fn scene(s: &mut State, kind: &str) {
    s.ui.view = View::Board;
    open(s);
    if kind == "inner" {
        let layers = names(s);
        if let (Some((_, top)), Some((_, bottom))) = (layers.get(1), layers.last()) {
            let (top, bottom) = (top.clone(), bottom.clone());
            pick(s, &top, &bottom, false);
        }
    }
}
