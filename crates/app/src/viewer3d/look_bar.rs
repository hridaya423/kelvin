use kelvin_render::model3d::pbr::Preset;
use rune::{Color, Cursor, El, el, row};

use super::studio::lighting_action;
use crate::shell::chrome::{pill, tool_button, toolbar_button};
use crate::shell::icons;
use crate::shell::keymap::Action;
use crate::shell::State;
use crate::theme::{motion, radius, space, stroke, text as ty};

fn linear(c: [f32; 3]) -> Color {
    let [r, g, b] = c.map(rune::color::srgb_decode);
    Color { r, g, b, a: 1.0 }
}

pub fn backdrop(preset: Preset) -> Color {
    linear(preset.backdrop()[0])
}

fn segment(s: &State, action: Action, label: &'static str, on: bool) -> El {
    let c = &s.theme.c;
    let help = s.keymap.binding(action).name.clone();
    el().key(format!("viewer3d-look-{label}"))
        .h(toolbar_button(s))
        .px(space::ROW_PAD + space::STRIP_GAP)
        .center()
        .radius(radius::ROW)
        .fill(if on { c.active } else { Color::TRANSPARENT })
        .hover(c.hover)
        .press(c.pressed)
        .press_scale(motion::PRESS_SCALE)
        .cursor(Cursor::Pointer)
        .motion(motion::FAST)
        .role("radio")
        .checked(on)
        .label(label.to_owned())
        .help(help)
        .on_press(move |s: &mut State| s.run(action))
        .child(crate::shell::chrome::weighted(label, ty::LABEL, ty::LABEL_STRONG, on, if on { c.ink } else { c.ink_muted }))
}

fn swatch(s: &State, preset: Preset, on: bool) -> El {
    let c = &s.theme.c;
    let [top, bottom] = preset.backdrop();
    let size = toolbar_button(s);
    let dot = space::ROW_H / 2.0;
    let face = el().size(dot, dot).radius(radius::FULL).fill(linear(top).mix(linear(bottom), 0.5)).border(stroke::HAIRLINE, c.edge);
    let ring_size = dot + 2.0 * space::RING_GAP;
    let ring = el().size(ring_size, ring_size).center().radius(radius::FULL).border(stroke::RING, if on { c.ink } else { Color::TRANSPARENT }).child(face);
    let action = lighting_action(preset);
    el().key(format!("viewer3d-lighting-{}", preset.key()))
        .size(size, size)
        .center()
        .radius(radius::ROW)
        .hover(c.hover)
        .press(c.pressed)
        .press_scale(motion::PRESS_SCALE)
        .cursor(Cursor::Pointer)
        .motion(motion::FAST)
        .role("radio")
        .checked(on)
        .label(format!("{} lighting", preset.name()))
        .help(format!("{} lighting", preset.name()))
        .on_press(move |s: &mut State| s.run(action))
        .child(ring)
}

fn divider(s: &State, key: &'static str) -> El {
    el().key(key).w(stroke::HAIRLINE).h(space::DIVIDER_H).mx(space::DIVIDER_MARGIN).fill(s.theme.c.edge)
}

fn capture(s: &State, action: Action, glyph: &'static rune::Icon, blocked: Option<&'static str>) -> El {
    let c = &s.theme.c;
    let name = s.keymap.binding(action).name.clone();
    let button = tool_button(c, format!("viewer3d-{}", s.keymap.binding(action).id), glyph, toolbar_button(s), false).label(name.clone()).press_scale(motion::PRESS_SCALE);
    match blocked {
        Some(reason) => button.opacity(motion::DISABLED_OPACITY).disabled(true).help(reason),
        None => button.help(name).on_press(move |s: &mut State| s.run(action)),
    }
}

pub fn look_bar(s: &State) -> El {
    let viewer = &s.viewer3d;
    let studio = viewer.studio_shown();
    let blocked = viewer.capturing().then_some("A capture is running");
    let swatches = Preset::ALL.map(|preset| swatch(s, preset, studio && viewer.look.preset == preset));
    let bar = pill(&s.theme.c)
        .key("viewer3d-look")
        .px(space::STRIP_PAD)
        .gap(space::STRIP_GAP)
        .role("group")
        .label("3D look".to_owned())
        .child(segment(s, Action::V3dStudioLook, "Studio", studio))
        .child(segment(s, Action::V3dClassicLook, "Classic", !studio))
        .child(divider(s, "viewer3d-look-gap-1"))
        .children(swatches)
        .child(divider(s, "viewer3d-look-gap-2"))
        .child(capture(s, Action::V3dCaptureStill, &icons::CAMERA, blocked))
        .child(capture(s, Action::V3dCaptureTurntable, &icons::TURNTABLE, blocked));
    row().key("viewer3d-look-place").pin(None, None, Some(space::EDGE), Some(space::EDGE)).child(bar)
}
