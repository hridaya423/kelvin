use rune::{Color, Cursor, El, ScrollSpec, col, el, icon, row, spacer, text};
use rune_kit::glyphs;

use super::chrome::{caps, face, glide, hovered, icon_button, pill, surface, swap, weighted};
use super::keymap::Action;
use super::model::{LayerId, LayerRow};
use super::{List, State, icons};
use crate::theme::{Colors, motion, radius, space, text as ty};

const WIDTH: f32 = 240.0;
const SECTION_W: f32 = 22.0;

fn swatch(color: Color, copper: bool, visible: bool) -> El {
    let e = el().size(10.0, 10.0).radius(3.0);
    let e = if copper { e.fill(color) } else { e.border(1.5, color) };
    e.opacity(if visible { 1.0 } else { 0.35 }).motion(motion::FAST)
}

/// The rows from the top copper to the bottom copper, which the dielectric band joins.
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
        el().pin(Some(0.0), Some(top), Some(0.0), Some(bottom)).fill(c.ink.alpha(0.06))
    });
    let bar = el().w(SECTION_W).h(if copper { 4.0 } else { 2.0 }).radius(1.0).fill(color);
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
        .hover(c.hover)
        .help(if l.visible { "Hide layer" } else { "Show layer" })
        .on_press(move |s: &mut State| {
            if let Some(l) = s.doc.layers.iter_mut().find(|l| l.id == id) {
                l.visible = !l.visible;
            }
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
        .cursor(if id.is_copper() { Cursor::Pointer } else { Cursor::Default })
        .on_press(move |s: &mut State| {
            if id.is_copper() {
                s.doc.active_layer = id;
            }
        })
        .child(if index < s.doc.stackup && id != LayerId::EDGE_CUTS {
            section(c, s.ui.layer_colors.color(id), index, &core(s), id.is_copper(), l.visible)
        } else {
            el().w(SECTION_W).center().child(swatch(s.ui.layer_colors.color(id), false, l.visible))
        })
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

fn disclosure(s: &State, open: bool) -> El {
    let c = &s.theme.c;
    let count = s.doc.layers.len() - s.doc.stackup;
    row().key("technical")
        .h(space::ROW_H)
        .pl(8.0)
        .pr(8.0)
        .gap(8.0)
        .items_center()
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut State| s.ui.technical_open = !s.ui.technical_open)
        .child(text("Technical").font(ty::LABEL).color(c.ink_muted))
        .child(text(count.to_string()).font(ty::FIGURE).color(c.ink_muted.alpha(0.7)))
        .child(spacer())
        .child(icon(&glyphs::CHEVRON_DOWN, 16.0).color(c.ink_muted).rotate(if open { 0.0 } else { -std::f32::consts::FRAC_PI_2 }).rotate_motion(motion::FAST))
}

fn header(s: &State) -> El {
    let c = &s.theme.c;
    let palette = s.ui.layer_colors;
    row().h(space::CONTROL)
        .pl(12.0)
        .pr(4.0)
        .items_center()
        .gap(6.0)
        .child(text("Layers").font(ty::LABEL_STRONG).color(c.ink))
        .child(spacer())
        .child(
            row().key("layer-colors")
                .h(space::ROW_H)
                .px(8.0)
                .items_center()
                .radius(radius::ROW)
                .cursor(Cursor::Pointer)
                .hover(c.hover)
                .help("Cycle layer colours")
                .help_keys(s.keymap.caps(Action::CycleLayerColors))
                .on_press(|s: &mut State| s.run(Action::CycleLayerColors))
                .child(text(palette.name()).font(ty::LABEL).color(c.ink_muted)),
        )
        .child(
            icon_button(c, "layers-hide".into(), &icons::PANEL_HIDE, space::ROW_H, false)
                .help("Hide Layers")
                .help_keys(s.keymap.caps(Action::ToggleLayers))
                .on_press(|s: &mut State| s.run(Action::ToggleLayers)),
        )
}

pub fn view(s: &State, room: f32) -> El {
    let c = &s.theme.c;
    let hover = hovered(s, List::Layers);
    let stackup = s.doc.stackup;
    let mut rows: Vec<El> = s.doc.layers[..stackup].iter().enumerate().map(|(i, l)| layer_row(s, l, i, hover == Some(i))).collect();
    if stackup < s.doc.layers.len() {
        rows.push(disclosure(s, s.ui.technical_open));
    }
    if s.ui.technical_open {
        rows.extend(s.doc.layers[stackup..].iter().enumerate().map(|(i, l)| layer_row(s, l, stackup + i, hover == Some(stackup + 1 + i))));
    }
    let room = room - space::CONTROL;
    let tall = rows.len() as f32 * space::ROW_H + 4.0 > room;
    let list = col().px(4.0).pb(4.0).child(glide(List::Layers, hover, space::ROW_H, rows, c));
    let list = if tall { list.max_h(room).scroll(ScrollSpec { stick_bottom: false }) } else { list };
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
                .child(swatch(s.ui.layer_colors.color(s.doc.active_layer), true, true))
                .child(text(active).font(ty::LABEL_STRONG).color(c.ink))
                .child(caps(c, &s.keymap.caps(Action::ToggleLayers))),
        )
}

