// Port of KiCad 10.0.8 pcbnew/widgets/appearance_controls.cpp (the built-in layer presets, loadDefaultLayerPresets, SetUserLayerPresets, syncLayerPresetSelection, onLayerPresetChanged, doApplyLayerPreset, the MRU of the presets) and of common/dialogs/eda_view_switcher.cpp (the popup of the presets in the order of use, advanced by Tab) as used by pcbnew/pcb_base_edit_frame.cpp (PCB_BASE_EDIT_FRAME::TryBefore).

use kelvin_engine::pcb::layer::{B_CRTYD, B_FAB, B_MASK, B_SILKS, EDGE_CUTS, F_CRTYD, F_FAB, F_MASK, F_SILKS, Lset, PcbLayerId};
use rune::{Cursor, El, Key, KeyEvent, Tx, el, icon, row, spacer, text};
use rune_kit::glyphs;

use super::super::chrome::surface;
use super::super::model::LayerId;
use super::super::{State, View};
use crate::theme::{motion, radius, space, text as ty};

const SWITCHER_W: f32 = 280.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Visible {
    Every,
    Only(Lset),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    pub visible: Visible,
    pub active: Option<PcbLayerId>,
    pub flip: bool,
    pub builtin: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Switcher {
    pub items: Vec<String>,
    pub selected: usize,
}

fn builtins() -> Vec<Preset> {
    let edge = Lset::of(&[EDGE_CUTS]);
    let built = |name: &str, visible: Visible, active: Option<PcbLayerId>, flip: bool| Preset { name: name.to_owned(), visible, active, flip, builtin: true };
    vec![
        built("No Layers", Visible::Only(Lset::EMPTY), None, false),
        built("All Layers", Visible::Every, None, false),
        built("All Copper Layers", Visible::Only(Lset::all_cu().or(edge)), None, false),
        built("Inner Copper Layers", Visible::Only(Lset::internal_cu().or(edge)), None, false),
        built("Front Layers", Visible::Only(Lset::front_mask().or(edge)), None, false),
        built("Front Assembly View", Visible::Only(Lset::of(&[F_SILKS, F_MASK, F_FAB, F_CRTYD]).or(edge)), Some(F_SILKS), false),
        built("Back Layers", Visible::Only(Lset::back_mask().or(edge)), None, true),
        built("Back Assembly View", Visible::Only(Lset::of(&[B_SILKS, B_MASK, B_FAB, B_CRTYD]).or(edge)), Some(B_SILKS), true),
    ]
}

pub fn all(s: &State) -> Vec<Preset> {
    let mut presets = builtins();
    let user = s.engine.as_ref().and_then(|engine| engine.project.as_ref()).map(|project| project.file.layer_presets()).unwrap_or_default();
    for preset in user {
        if presets.iter().any(|known| known.name == preset.name) {
            continue;
        }
        let layers: Vec<PcbLayerId> = preset.layers.iter().map(|&id| PcbLayerId(id as i32)).collect();
        presets.push(Preset {
            name: preset.name,
            visible: Visible::Only(Lset::of(&layers)),
            active: (preset.active_layer >= 0).then_some(PcbLayerId(preset.active_layer as i32)),
            flip: preset.flip_board,
            builtin: false,
        });
    }
    presets.sort_by(|a, b| a.name.cmp(&b.name));
    presets
}

fn shows(preset: &Preset, layer: PcbLayerId) -> bool {
    match &preset.visible {
        Visible::Every => true,
        Visible::Only(set) => set.contains(layer),
    }
}

fn layer_of(id: LayerId) -> PcbLayerId {
    PcbLayerId(i32::from(id.0))
}

pub fn current(s: &State) -> Option<String> {
    all(s).into_iter().find(|preset| preset.flip == s.appearance.flipped && s.doc.layers.iter().all(|row| row.visible == shows(preset, layer_of(row.id)))).map(|preset| preset.name)
}

pub fn mru(s: &State) -> Vec<String> {
    let names: Vec<String> = all(s).into_iter().map(|preset| preset.name).collect();
    let mut ordered: Vec<String> = s.appearance.mru.iter().filter(|name| names.contains(name)).cloned().collect();
    let rest: Vec<String> = names.into_iter().filter(|name| !ordered.contains(name)).collect();
    ordered.extend(rest);
    ordered
}

pub fn apply(s: &mut State, name: &str) {
    let Some(preset) = all(s).into_iter().find(|preset| preset.name == name) else { return };
    let before = s.doc.active_layer;
    for layer in &mut s.doc.layers {
        layer.visible = shows(&preset, layer_of(layer.id));
    }
    let first_visible = s.doc.layers.iter().filter(|layer| layer.visible).map(|layer| layer.id).min_by_key(|id| id.0);
    let explicit = preset.active.and_then(|wanted| s.doc.layers.iter().find(|layer| layer_of(layer.id) == wanted)).map(|layer| layer.id);
    let current_visible = s.doc.layers.iter().any(|layer| layer.id == before && layer.visible);
    if let Some(id) = explicit {
        s.doc.active_layer = id;
    } else if !current_visible && let Some(id) = first_visible {
        s.doc.active_layer = id;
    }
    s.show_layers();
    if s.appearance.flipped != preset.flip {
        s.flip_board();
    }
    let mut order = mru(s);
    order.retain(|known| known != name);
    order.insert(0, name.to_owned());
    s.appearance.mru = order;
}

pub fn open_switcher(s: &mut State) {
    if s.ui.view != View::Board || s.engine.is_none() {
        return;
    }
    if s.appearance.switcher.is_some() {
        advance(s, true);
        return;
    }
    let items = mru(s);
    if items.is_empty() {
        return;
    }
    let selected = 1 % items.len();
    s.appearance.switcher = Some(Switcher { items, selected });
}

fn advance(s: &mut State, forward: bool) {
    if let Some(switcher) = s.appearance.switcher.as_mut() {
        let count = switcher.items.len();
        switcher.selected = if forward { (switcher.selected + 1) % count } else { (switcher.selected + count - 1) % count };
    }
}

fn accept(s: &mut State) {
    if let Some(switcher) = s.appearance.switcher.take()
        && let Some(name) = switcher.items.get(switcher.selected)
    {
        apply(s, name);
    }
}

pub fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.appearance.switcher.is_none() {
        return false;
    }
    tx.instant();
    match ev.key {
        Key::Escape => s.appearance.switcher = None,
        Key::Enter => accept(s),
        Key::Tab => advance(s, !ev.mods.shift),
        Key::Down => advance(s, true),
        Key::Up => advance(s, false),
        _ => return false,
    }
    true
}

pub fn view(s: &State) -> Option<El> {
    let switcher = s.appearance.switcher.as_ref().filter(|_| s.ui.view == View::Board)?;
    let c = &s.theme.c;
    let rows = switcher.items.iter().enumerate().map(|(index, name)| {
        let lit = index == switcher.selected;
        row().key(format!("preset-switch-{index}"))
            .h(space::ROW_H)
            .px(space::ROW_PAD)
            .gap(8.0)
            .items_center()
            .radius(radius::ROW)
            .fill(if lit { c.accent_wash } else { rune::Color::TRANSPARENT })
            .hover(c.hover)
            .motion(motion::FAST)
            .cursor(Cursor::Pointer)
            .role("menuitem")
            .on_press(move |s: &mut State| {
                if let Some(switcher) = s.appearance.switcher.as_mut() {
                    switcher.selected = index;
                }
                accept(s);
            })
            .child(text(name.clone()).font(if lit { ty::LABEL_STRONG } else { ty::LABEL }).color(if lit { c.ink } else { c.ink_muted }).truncate())
            .child(spacer())
    });
    let panel = surface(c)
        .key("preset-switcher")
        .w(SWITCHER_W)
        .padding(4.0)
        .role("menu")
        .transition(motion::fade(motion::FAST, motion::FAST_EXIT))
        .child(row().h(space::ROW_H).px(space::ROW_PAD).items_center().child(text("Layer presets").font(ty::LABEL_STRONG).color(c.ink)).child(spacer()))
        .child(el().h(1.0).mx(space::ROW_PAD).my(4.0).fill(c.rule))
        .children(rows);
    Some(row().key("preset-switcher-row").pin(Some(0.0), Some(space::TOOL_STRIP_TOP + 44.0), Some(0.0), None).justify_center().child(panel))
}

pub fn rows(s: &State) -> Vec<El> {
    let c = &s.theme.c;
    let chosen = current(s);
    all(s)
        .into_iter()
        .map(|preset| {
            let on = chosen.as_deref() == Some(preset.name.as_str());
            let name = preset.name.clone();
            row().key(format!("preset-{}", preset.name))
                .h(space::ROW_H)
                .px(8.0)
                .gap(8.0)
                .items_center()
                .radius(radius::ROW)
                .cursor(Cursor::Pointer)
                .hover(c.hover)
                .on_press(move |s: &mut State| apply(s, &name))
                .child(el().w(16.0).children(on.then(|| icon(&glyphs::CHECK, 14.0).color(c.ink))))
                .child(text(preset.name).font(ty::LABEL).color(c.ink).truncate())
                .child(spacer())
        })
        .collect()
}

pub fn count(s: &State) -> usize {
    all(s).len()
}

pub fn scene(s: &mut State, switcher: bool) {
    s.set_view(View::Board);
    s.ui.layers_open = true;
    s.appearance.presets_open = true;
    apply(s, "Front Layers");
    apply(s, "Back Assembly View");
    if switcher {
        open_switcher(s);
    }
}
