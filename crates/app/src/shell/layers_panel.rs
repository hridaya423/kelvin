pub mod appearance;
pub mod colors;
pub mod layer_menu;
pub mod nets;
pub mod objects;
pub mod presets;
pub mod viewports;

use kelvin_render::pcb::HighContrastMode;
use rune::{Color, Cursor, El, ScrollSpec, col, el, icon, row, spacer, text};
use rune_kit::glyphs;

use super::chrome::{caps, face, glide, hovered, icon_button, pill, surface, swap, weighted};
use super::keymap::Action;
use super::model::{LayerId, LayerRow};
use super::{List, State, icons};
use crate::theme::{Colors, motion, radius, space, text as ty};
use appearance::Tab;
use objects::{OBJECT_SETTINGS, SPACER_H, object_row};

pub use appearance::{Appearance, local_settings, local_text, save_local, sync_visible_items};

pub const WIDTH: f32 = 240.0;
const SECTION_W: f32 = 24.0;
const CORE_W: f32 = 8.0;
const CHOICE_W: f32 = WIDTH - 8.0 - 16.0;

fn swatch(color: Color, copper: bool, visible: bool) -> El {
    let e = el().size(10.0, 10.0).radius(radius::MARK);
    let e = if copper { e.fill(color) } else { e.border(1.5, color) };
    e.opacity(if visible { 1.0 } else { 0.35 }).motion(motion::FAST)
}

fn core(s: &State) -> std::ops::RangeInclusive<usize> {
    let stackup = &s.doc.layers[..s.doc.stackup];
    let first = stackup.iter().position(|l| l.id.is_copper()).unwrap_or(0);
    let last = stackup.iter().rposition(|l| l.id.is_copper()).unwrap_or(0);
    first..=last
}

fn section(c: &Colors, color: Color, index: usize, core: &std::ops::RangeInclusive<usize>, copper: bool, visible: bool) -> El {
    let core = (core.contains(&index) && core.start() != core.end()).then(|| {
        let half = space::ROW_H / 2.0;
        let top = if index == *core.start() { half } else { 0.0 };
        let bottom = if index == *core.end() { half } else { 0.0 };
        let side = (SECTION_W - CORE_W) / 2.0;
        el().pin(Some(side), Some(top), Some(side), Some(bottom)).fill(c.ink.alpha(0.06))
    });
    let bar = el().w(SECTION_W).h(if copper { 4.0 } else { 2.0 }).radius(radius::MARK).fill(color);
    el().size(SECTION_W, space::ROW_H).items_center().children(core).child(bar.opacity(if visible { 1.0 } else { 0.3 }).motion(motion::FAST))
}

fn layer_row(s: &State, l: &LayerRow, index: usize, hovered: bool) -> El {
    let c = &s.theme.c;
    let id = l.id;
    let active = s.doc.active_layer == id;
    let ink = if l.visible { c.ink } else { c.ink_muted };
    let show_opacity = hovered || l.opacity != 100;
    let eye = el().key(format!("eye{}", id.0))
        .size(24.0, 24.0)
        .center()
        .radius(radius::TIP)
        .cursor(Cursor::Pointer)
        .hover(c.hover).press(c.pressed)
        .help(if l.visible { "Hide layer" } else { "Show layer" })
        .role("button")
        .label(format!("{} {}", if l.visible { "Hide" } else { "Show" }, l.name))
        .on_press(move |s: &mut State| {
            if let Some(l) = s.doc.layers.iter_mut().find(|l| l.id == id) {
                l.visible = !l.visible;
            }
            s.show_layers();
        })
        .child(swap(&glyphs::EYE, &glyphs::EYE_OFF, !l.visible, 16.0, if l.visible { c.ink_muted } else { c.ink_muted.alpha(0.7) }));
    row().key(format!("layer{}", id.0))
        .h(space::ROW_H)
        .pl(8.0)
        .pr(2.0)
        .gap(10.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if active { c.accent_wash } else { Color::TRANSPARENT })
        .motion(motion::FAST)
        .cursor(Cursor::Pointer)
        .press(c.pressed)
        .on_press(move |s: &mut State| activate(s, id))
        .child(
            if index < s.doc.stackup && id != LayerId::EDGE_CUTS {
                section(c, s.layer_color(id), index, &core(s), id.is_copper(), l.visible)
            } else {
                el().size(SECTION_W, space::ROW_H).center().child(swatch(s.layer_color(id), false, l.visible))
            }
            .key(colors::swatch_key(i32::from(id.0)))
            .help("Double click or middle click for color change")
            .role("button")
            .label(format!("Color of {}", l.name))
            .on_press(move |s: &mut State| activate(s, id))
            .on_double_press(move |s: &mut State| s.press_swatch(i32::from(id.0)))
            .on_middle_press(move |s: &mut State, _| s.press_swatch(i32::from(id.0))),
        )
        .child(weighted(&l.name, ty::LABEL, ty::LABEL_STRONG, active, ink))
        .child(spacer())
        .child(
            text(format!("{}%", l.opacity))
                .font(ty::FIGURE)
                .color(c.ink_muted)
                .opacity(if show_opacity { 1.0 } else { 0.0 })
                .opacity_motion(motion::flip(show_opacity)),
        )
        .child(eye)
}

fn activate(s: &mut State, id: LayerId) {
    s.doc.active_layer = id;
    s.show_layers();
}

pub fn disclosure(s: &State, key: &str, title: &str, count: Option<usize>, open: bool, toggle: fn(&mut State)) -> El {
    let c = &s.theme.c;
    row().key(key.to_owned())
        .h(space::ROW_H)
        .pl(8.0)
        .pr(0.0)
        .gap(8.0)
        .items_center()
        .cursor(Cursor::Pointer)
        .on_press(toggle)
        .child(text(title.to_owned()).font(ty::LABEL).color(c.ink_muted))
        .child(spacer())
        .children(count.map(|n| text(n.to_string()).font(ty::FIGURE).color(c.ink_muted)))
        .child(el().size(28.0, 24.0).center().child(icon(&glyphs::CHEVRON_DOWN, 16.0).color(c.ink_muted).rotate(if open { 0.0 } else { -std::f32::consts::FRAC_PI_2 }).rotate_motion(motion::FAST)))
}

fn choice(s: &State, key: &str, labels: [(&'static str, &'static str); 3], chosen: usize, pick: fn(&mut State, usize)) -> El {
    let c = &s.theme.c;
    let cell = CHOICE_W / labels.len() as f32;
    let mark = el().key(format!("{key}-mark")).pin(Some(chosen as f32 * cell + 2.0), Some(2.0), None, Some(2.0)).w(cell - 4.0).radius(radius::ROW - 2.0).fill(c.active).motion(motion::AT_ONCE);
    let cells = labels.into_iter().enumerate().map(|(i, (label, tip))| {
        el().key(format!("{key}-{i}"))
            .w(cell)
            .h_full()
            .center()
            .cursor(Cursor::Pointer)
            .help(tip)
            .on_press_tx(move |s: &mut State, tx| {
                tx.instant();
                pick(s, i);
            })
            .child(weighted(label, ty::LABEL, ty::LABEL_STRONG, i == chosen, if i == chosen { c.ink } else { c.ink_muted }))
    });
    row().key(key.to_owned()).w(CHOICE_W).h(space::ROW_H).radius(radius::ROW).fill(c.well).child(mark).children(cells)
}

pub fn check_row(s: &State, key: &str, label: &str, on: bool, keys: Vec<String>, press: fn(&mut State)) -> El {
    let c = &s.theme.c;
    let mark = el().size(14.0, 14.0)
        .center()
        .radius(radius::CHECK)
        .border(1.0, if on { c.ink } else { c.ink_muted })
        .fill(if on { c.ink } else { Color::TRANSPARENT })
        .motion(motion::FAST)
        .child(icon(&glyphs::CHECK_SMALL, 12.0).color(c.panel).opacity(if on { 1.0 } else { 0.0 }).opacity_motion(motion::flip(on)));
    row().key(key.to_owned())
        .h(space::ROW_H)
        .px(8.0)
        .gap(10.0)
        .items_center()
        .radius(radius::ROW)
        .cursor(Cursor::Pointer)
        .hover(c.hover).press(c.pressed)
        .on_press(press)
        .child(mark)
        .child(text(label.to_owned()).font(ty::LABEL).color(c.ink))
        .child(spacer())
        .child(caps(c, &keys))
}

fn display_options(s: &State) -> Vec<El> {
    let c = &s.theme.c;
    let chosen = match s.appearance.high_contrast {
        HighContrastMode::Normal => 0,
        HighContrastMode::Dimmed => 1,
        HighContrastMode::Hidden => 2,
    };
    let modes = [
        ("Normal", "Inactive layers will be shown in full color"),
        ("Dim", "Inactive layers will be dimmed"),
        ("Hide", "Inactive layers will be hidden"),
    ];
    let label = row().key("inactive-label").h(space::ROW_H).px(8.0).items_center().gap(8.0)
        .child(text("Inactive layers").font(ty::LABEL).color(c.ink_muted))
        .child(spacer())
        .child(caps(c, &s.keymap.caps(Action::HighContrastCycle)));
    let palette = row().key("layer-colors")
        .h(space::ROW_H)
        .px(8.0)
        .items_center()
        .radius(radius::ROW)
        .cursor(Cursor::Pointer)
        .hover(c.hover).press(c.pressed)
        .help("Cycle layer colors")
        .help_keys(s.keymap.caps(Action::CycleLayerColors))
        .on_press(|s: &mut State| s.run(Action::CycleLayerColors))
        .child(text("Layer colors").font(ty::LABEL).color(c.ink))
        .child(spacer())
        .child(text(s.ui.layer_colors.name()).font(ty::LABEL).color(c.ink_muted));
    let new_theme = s.ui.user_theme.is_none().then(|| {
        row().key("new-theme")
            .h(space::ROW_H)
            .px(8.0)
            .items_center()
            .radius(radius::ROW)
            .cursor(Cursor::Pointer)
            .hover(c.hover).press(c.pressed)
            .help("Create the color theme User from these layer colors, to edit them")
            .on_press(State::new_color_theme)
            .child(text("New Theme…").font(ty::LABEL).color(c.ink))
    });
    let open_folder = row().key("open-theme-folder")
        .h(space::ROW_H)
        .px(8.0)
        .items_center()
        .radius(radius::ROW)
        .cursor(Cursor::Pointer)
        .hover(c.hover).press(c.pressed)
        .help("Open the folder of the color themes")
        .on_press(State::open_theme_folder)
        .child(text("Open Theme Folder").font(ty::LABEL).color(c.ink));
    vec![
        label,
        row().px(8.0).pb(4.0).child(choice(s, "inactive", modes, chosen, |s, i| {
            s.appearance.high_contrast = appearance::mode_from_index(i as i64);
            s.show_appearance();
        })),
        check_row(s, "flip-board", "Flip board view", s.appearance.flipped, s.keymap.caps(Action::FlipBoard), |s| s.run(Action::FlipBoard)),
        palette,
    ]
    .into_iter()
    .chain(new_theme)
    .chain(std::iter::once(open_folder))
    .collect()
}

fn tab(s: &State, which: Tab, label: &str) -> El {
    let c = &s.theme.c;
    let on = s.appearance.tab == which;
    el().key(format!("tab-{label}"))
        .h(space::ROW_H)
        .px(8.0)
        .center()
        .radius(radius::ROW)
        .cursor(Cursor::Pointer)
        .hover(c.hover).press(c.pressed)
        .role("tab")
        .checked(on)
        .label(label.to_owned())
        .on_press_tx(move |s: &mut State, tx| {
            tx.instant();
            s.appearance.tab = which;
        })
        .child(weighted(label, ty::LABEL, ty::LABEL_STRONG, on, if on { c.ink } else { c.ink_muted }))
}

fn header(s: &State) -> El {
    let c = &s.theme.c;
    row().h(space::CONTROL)
        .pl(4.0)
        .pr(4.0)
        .items_center()
        .gap(2.0)
        .child(tab(s, Tab::Layers, s.tr("Layers")))
        .child(tab(s, Tab::Objects, s.tr("Objects")))
        .child(tab(s, Tab::Nets, s.tr("Nets")))
        .child(spacer())
        .child(
            icon_button(c, "layers-hide".into(), &icons::PANEL_HIDE, space::ROW_H, false)
                .label("Hide Layers")
                .help("Hide Layers")
                .help_keys(s.keymap.caps(Action::ToggleLayers))
                .on_press(|s: &mut State| s.run(Action::ToggleLayers)),
        )
}

fn layer_rows(s: &State, hover: Option<usize>) -> El {
    let c = &s.theme.c;
    let stackup = s.doc.stackup;
    let mut rows: Vec<El> = s.doc.layers[..stackup].iter().enumerate().map(|(i, l)| layer_row(s, l, i, hover == Some(i))).collect();
    if stackup < s.doc.layers.len() {
        let count = s.doc.layers.len() - stackup;
        rows.push(disclosure(s, "technical", "Technical", Some(count), s.ui.technical_open, |s| s.ui.technical_open = !s.ui.technical_open));
    }
    if s.ui.technical_open {
        rows.extend(s.doc.layers[stackup..].iter().enumerate().map(|(i, l)| layer_row(s, l, stackup + i, hover == Some(stackup + 1 + i))));
    }
    let count = rows.len();
    let presets = disclosure(s, "layer-presets", "Layer Presets", Some(presets::count(s)), s.appearance.presets_open, |s| s.appearance.presets_open = !s.appearance.presets_open);
    let options = disclosure(s, "display-options", "Layer Display Options", None, s.appearance.options_open, |s| {
        s.appearance.options_open = !s.appearance.options_open
    });
    col().child(glide(List::Layers, hover, space::ROW_H, count, rows, c))
        .child(presets)
        .children(s.appearance.presets_open.then(|| col().key("layer-presets-body").transition(motion::fade(motion::FAST, motion::FAST_EXIT)).children(presets::rows(s))))
        .child(viewports::section(s))
        .child(options)
        .children(s.appearance.options_open.then(|| col().key("display-options-body").transition(motion::fade(motion::FAST, motion::FAST_EXIT)).children(display_options(s))))
}

fn object_rows(s: &State) -> El {
    col().children(OBJECT_SETTINGS.iter().map(|o| match o {
        Some(o) => object_row(s, o),
        None => el().h(SPACER_H),
    }))
}

pub fn view(s: &State, room: f32) -> El {
    let c = &s.theme.c;
    let hover = hovered(s, List::Layers);
    let (body, rows_h) = match s.appearance.tab {
        Tab::Layers => {
            let shown = s.doc.stackup + usize::from(s.doc.stackup < s.doc.layers.len()) + if s.ui.technical_open { s.doc.layers.len() - s.doc.stackup } else { 0 };
            let options = if s.appearance.options_open { (4 + usize::from(s.ui.user_theme.is_none())) as f32 * space::ROW_H + 4.0 } else { 0.0 };
            let presets = if s.appearance.presets_open { (presets::count(s) + 2) as f32 * space::ROW_H } else { space::ROW_H };
            (layer_rows(s, hover), (shown + 1) as f32 * space::ROW_H + options + presets + viewports::height(s))
        }
        Tab::Objects => {
            let spacers = OBJECT_SETTINGS.iter().filter(|o| o.is_none()).count();
            (object_rows(s), (OBJECT_SETTINGS.len() - spacers) as f32 * space::ROW_H + spacers as f32 * SPACER_H)
        }
        Tab::Nets => (nets::body(s, room - space::CONTROL), 0.0),
    };
    let room = room - space::CONTROL;
    let tall = rows_h + 4.0 > room;
    let menu = s.appearance.tab == Tab::Layers;
    let list = col().key(match s.appearance.tab {
        Tab::Layers => "layers-list",
        Tab::Objects => "objects-list",
        Tab::Nets => "nets-tab",
    }).px(4.0).pb(4.0).preserve_focus_on_press(s.appearance.tab != Tab::Nets).child(body);
    let whole_rows = ((room - 4.0) / space::ROW_H).floor().max(1.0) * space::ROW_H + 4.0;
    let list = if tall { list.max_h(whole_rows).scroll(ScrollSpec { stick_bottom: false }) } else { list };
    let list = if menu { list.on_secondary_press(|s: &mut State, at, _| layer_menu::open(s, [at.x, at.y])) } else { list };
    surface(c)
        .key("layers")
        .w(WIDTH)
        .clip_rounded(radius::PANEL)
        .motion(motion::MODERATE)
        .child(face(col(), "layers-face").child(header(s)).child(list))
}

pub fn collapsed(s: &State) -> El {
    let c = &s.theme.c;
    let active = s.doc.layer(s.doc.active_layer).map(|l| l.name.clone()).unwrap_or_default();
    pill(c)
        .key("layers")
        .clip_rounded(radius::PANEL)
        .motion(motion::MODERATE)
        .px(12.0)
        .cursor(Cursor::Pointer)
        .help("Show Layers")
        .help_keys(s.keymap.caps(Action::ToggleLayers))
        .on_press(|s: &mut State| s.run(Action::ToggleLayers))
        .child(
            face(row(), "layers-pill-face")
                .gap(8.0)
                .items_center()
                .child(icon(&icons::LAYERS, 16.0).color(c.ink_muted))
                .child(swatch(s.layer_color(s.doc.active_layer), true, true))
                .child(text(active).font(ty::LABEL_STRONG).color(c.ink))
                .child(caps(c, &s.keymap.caps(Action::ToggleLayers))),
        )
}

impl State {
    pub fn show_appearance(&mut self) {
        if self.board_view_after_rebuild() || self.restyle_later() {
            return;
        }
        let (hidden, codes) = (self.hidden_view_layers(), self.hidden_net_codes());
        let Some(pcb) = self.pcb.as_mut() else { return };
        let board = pcb.board().clone();
        let a = &self.appearance;
        pcb.appear(&mut self.canvases[super::BOARD].scene, &board, &hidden, a.opacities(), a.high_contrast, 1.0 - self.ui.common.appearance_hicontrast_dimming_factor);
        pcb.hide_nets(&mut self.canvases[super::BOARD].scene, codes);
        let rules = super::ratsnest::Rules { global: self.ui.pcbnew.pcb_display_ratsnest_global, mode: a.ratsnest_mode, curved: self.ui.pcbnew.pcb_display_ratsnest_curved };
        pcb.set_ratsnest_rules(&mut self.canvases[super::BOARD].scene, rules);
    }

    pub(crate) fn hidden_view_layers(&self) -> std::collections::HashSet<i32> {
        let mut hidden = self.appearance.hidden.clone();
        hidden.remove(&kelvin_engine::settings::layer_ids::LAYER_RATSNEST);
        hidden
    }

    pub(crate) fn hidden_net_codes(&self) -> std::collections::HashSet<i32> {
        let a = &self.appearance;
        self.doc.nets.iter().filter(|net| a.hidden_nets.contains(&net.name) || a.hidden_netclasses.contains(&net.class)).map(|net| net.code).collect()
    }

    pub fn toggle_high_contrast(&mut self) {
        let normal = self.appearance.high_contrast == HighContrastMode::Normal;
        self.appearance.high_contrast = if normal { HighContrastMode::Dimmed } else { HighContrastMode::Normal };
        self.show_appearance();
    }

    pub fn cycle_high_contrast(&mut self) {
        self.appearance.high_contrast = match self.appearance.high_contrast {
            HighContrastMode::Normal => HighContrastMode::Dimmed,
            HighContrastMode::Dimmed => HighContrastMode::Hidden,
            HighContrastMode::Hidden => HighContrastMode::Normal,
        };
        self.show_appearance();
    }

    pub fn flip_board(&mut self) {
        self.finish_board_rebuild();
        let (Some(pcb), Some((_, board))) = (self.pcb.as_mut(), self.engine.as_ref().and_then(|e| e.design().board.as_ref())) else { return };
        self.appearance.flipped = !self.appearance.flipped;
        let canvas = &mut self.canvases[super::BOARD];
        pcb.flip(&mut canvas.scene, board, self.appearance.flipped);
        canvas.center[0] = -canvas.center[0];
    }
}
