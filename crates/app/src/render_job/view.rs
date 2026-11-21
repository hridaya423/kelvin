// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_render_job_base.cpp (the layout of the constructor) in Kelvin's look.

use std::ops::Range;

use rune::{El, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, Select, SegmentedControl, SelectAppearance, TextInput};

use super::{BACKGROUNDS, ELEVATION, FIELDS, FORMATS, HEIGHT, LIGHTS, PAN, PIVOT, RenderJob, ROTATION, SIDES, TITLE, WIDTH, ZOOM};
use crate::shell::State;
use crate::shell::chrome::{caps, group_label};
use crate::theme::{Colors, radius, space, text as ty};

const ROW_H: f32 = 28.0;
const LABEL_W: f32 = 132.0;
const NUMBER_W: f32 = 76.0;
const COLUMN_W: f32 = 480.0;

fn number(p: &RenderJob, at: usize) -> El {
    TextInput::new(&p.fields[at])
        .width(Some(NUMBER_W))
        .label(FIELDS[at].label)
        .text_style(ty::FIGURE)
        .height(ROW_H + 4.0)
        .invalid(p.error.as_ref().is_some_and(|(failed, _)| *failed == at))
        .on_edit(move |s: &mut State| &mut s.render_job.as_mut().expect("open").fields[at])
        .build(&p.kit)
        .key(format!("render-field-{at}"))
}

fn line(c: &Colors, label: &str, control: El) -> El {
    row().min_h(ROW_H + 8.0).px(space::ROW_PAD).gap(8.0).items_center().child(text(label.to_owned()).font(ty::LABEL).color(c.ink).w(LABEL_W)).child(control)
}

fn field_error(p: &RenderJob, c: &Colors, fields: Range<usize>, line: El) -> El {
    let message = p.error.as_ref().filter(|(at, _)| fields.contains(at)).map(|(_, message)| row().pl(space::ROW_PAD + LABEL_W + 8.0).pb(4.0).child(text(message.clone()).font(ty::MICRO).color(c.error)));
    col().child(line).children(message)
}

fn unit(c: &Colors, label: &'static str) -> El {
    text(label).font(ty::LABEL).color(c.ink_muted)
}

fn triple(p: &RenderJob, c: &Colors, label: &str, first: usize, unit_label: &'static str) -> El {
    field_error(p, c, first..first + 3, line(c, label, row().gap(8.0).items_center().child(number(p, first)).child(number(p, first + 1)).child(number(p, first + 2)).child(unit(c, unit_label))))
}

fn check(p: &RenderJob, label: &'static str, key: &'static str, on: bool, toggle: fn(&mut RenderJob)) -> El {
    row().px(space::ROW_PAD).min_h(ROW_H + 2.0).items_center().child(Checkbox::new(on).label(label).on_toggle(move |s: &mut State| s.render_job_set(toggle)).build(&p.kit).key(key))
}

fn names<T>(list: &[(&'static str, T)]) -> Vec<&'static str> {
    list.iter().map(|(name, _)| *name).collect()
}

fn left(p: &RenderJob, c: &Colors, layer: &mut Vec<El>) -> El {
    let output = TextInput::new(&p.output)
        .width(None)
        .label("Output file")
        .text_style(ty::LABEL)
        .height(ROW_H + 4.0)
        .on_edit(|s: &mut State| &mut s.render_job.as_mut().expect("open").output)
        .build(&p.kit)
        .key("render-output");
    let format = SegmentedControl::new(&names(&FORMATS), Some(p.format)).label("Format").width(Some(160.0)).on_pick(|s: &mut State, at, _| s.render_job_set(move |p| p.format = at)).build(&p.kit).key("render-format");
    let dimensions = row().gap(8.0).items_center().child(number(p, WIDTH)).child(unit(c, "px")).child(text("x").font(ty::LABEL).color(c.ink_muted)).child(number(p, HEIGHT)).child(unit(c, "px"));
    let current = p.presets.get(p.preset).map(String::as_str);
    let preset = Select::new("render-preset", &p.presets)
        .appearance(SelectAppearance::Field)
        .width(240.0)
        .current(current)
        .label("Appearance preset")
        .open(p.preset_menu)
        .on_toggle(|s: &mut State| s.render_job_set(|p| p.preset_menu = !p.preset_menu))
        .on_close(|s: &mut State| s.render_job_set(|p| p.preset_menu = false))
        .on_choose(|s: &mut State, chosen, _| {
            let chosen = chosen.to_owned();
            s.render_job_set(move |p| {
                p.preset = p.presets.iter().position(|name| *name == chosen).unwrap_or(0);
                p.preset_menu = false;
            });
        })
        .build(&p.kit, layer);
    let background = SegmentedControl::new(&names(&BACKGROUNDS), Some(p.background)).label("Background style").width(Some(340.0)).on_pick(|s: &mut State, at, _| s.render_job_set(move |p| p.background = at)).build(&p.kit).key("render-background");
    col().w(COLUMN_W)
        .child(line(c, "Output file", output.grow(1.0).min_w(0.0)))
        .child(line(c, "Format", format))
        .child(field_error(p, c, WIDTH..HEIGHT + 1, line(c, "Dimensions", dimensions)))
        .child(line(c, "Appearance preset", preset))
        .child(line(c, "Background style", background))
        .child(check(p, "Use board stackup colors", "render-stackup", p.stackup, |p| p.stackup = !p.stackup))
        .child(check(p, "Procedural textures", "render-procedural", p.procedural, |p| p.procedural = !p.procedural))
        .child(check(p, "Add floor", "render-floor", p.floor, |p| p.floor = !p.floor))
        .child(check(p, "Anti-aliasing", "render-anti-alias", p.anti_alias, |p| p.anti_alias = !p.anti_alias))
        .child(check(p, "Screen space ambient occlusions and global illumination reflections", "render-post", p.post_process, |p| p.post_process = !p.post_process))
}

fn right(p: &RenderJob, c: &Colors, layer: &mut Vec<El>) -> El {
    let side_names = names(&SIDES);
    let side = Select::new("render-side", &side_names)
        .appearance(SelectAppearance::Field)
        .width(160.0)
        .current(Some(side_names[p.side]))
        .label("Side")
        .open(p.side_menu)
        .on_toggle(|s: &mut State| s.render_job_set(|p| p.side_menu = !p.side_menu))
        .on_close(|s: &mut State| s.render_job_set(|p| p.side_menu = false))
        .on_choose(|s: &mut State, chosen, _| {
            let chosen = chosen.to_owned();
            s.render_job_set(move |p| {
                p.side = SIDES.iter().position(|(name, _)| *name == chosen).unwrap_or(0);
                p.side_menu = false;
            });
        })
        .build(&p.kit, layer);
    let projection = SegmentedControl::new(&["Perspective", "Orthogonal"], Some(usize::from(!p.perspective))).label("Projection").width(Some(220.0)).on_pick(|s: &mut State, at, _| s.render_job_set(move |p| p.perspective = at == 0)).build(&p.kit).key("render-projection");
    col().w(COLUMN_W)
        .child(group_label(c, "View"))
        .child(line(c, "Side", side))
        .child(field_error(p, c, ZOOM..ZOOM + 1, line(c, "Zoom", number(p, ZOOM))))
        .child(line(c, "Camera", projection))
        .child(group_label(c, "Positioning"))
        .child(triple(p, c, "Pivot", PIVOT, "mm"))
        .child(triple(p, c, "Pan", PAN, "mm"))
        .child(triple(p, c, "Rotation", ROTATION, "\u{b0}"))
        .child(group_label(c, "Lights Intensity"))
        .child(field_error(p, c, LIGHTS..LIGHTS + 1, line(c, "Top", number(p, LIGHTS))))
        .child(field_error(p, c, LIGHTS + 1..LIGHTS + 2, line(c, "Bottom", number(p, LIGHTS + 1))))
        .child(field_error(p, c, LIGHTS + 2..LIGHTS + 3, line(c, "Side", number(p, LIGHTS + 2))))
        .child(field_error(p, c, LIGHTS + 3..LIGHTS + 4, line(c, "Camera", number(p, LIGHTS + 3))))
        .child(group_label(c, "Lights Position"))
        .child(field_error(p, c, ELEVATION..ELEVATION + 1, line(c, "Side lights elevation", row().gap(8.0).items_center().child(number(p, ELEVATION)).child(unit(c, "\u{b0}")))))
}

pub fn view(s: &State, p: &RenderJob, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let mut layer = Vec::new();
    let w = (2.0 * COLUMN_W + 2.0 * space::ROW_PAD).min(window[0] - 2.0 * space::EDGE);
    let title = row().h(48.0).px(20.0).gap(16.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let cancel = Button::new("Cancel").variant(ButtonVariant::Outline).on_press(|s: &mut State| s.render_job_close()).build(&p.kit).key("render-cancel");
    let ok = Button::new("OK").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.render_job_ok()).build(&p.kit).key("render-ok");
    let body = row().px(12.0).gap(8.0).child(left(p, c, &mut layer)).child(right(p, c, &mut layer));
    let sheet = col()
        .key("render-job")
        .w(w)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(TITLE)
        .child(title)
        .child(body)
        .child(row().h(56.0).px(20.0).gap(8.0).items_center().child(spacer()).child(cancel).child(ok));
    el().key("render-job-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.render_job_close();
        })
        .center()
        .child(sheet)
        .children(layer)
}
