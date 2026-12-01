// Port of KiCad 10.0.8 bitmap2component/bitmap2cmp_panel_base.cpp: the image information, the output size, the options, the output format and the three pictures of the panel in Kelvin's look.

use rune::{Cursor, Drag, El, Phase, ScrollSpec, SurfaceFit, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, RadioGroup, RadioItem, SegmentedControl, Select, SelectAppearance, TextInput};

use super::{Axis, Format, ImageConverter, Tab, TITLE, UNITS};
use crate::shell::State;
use crate::shell::chrome::{caps, group_label};
use crate::theme::{Colors, motion, radius, space, text as ty};
use kelvin_engine::bitmap2component::image::{FOOTPRINT_LAYERS, SizeUnit};

const WIDTH: f32 = 1040.0;
const HEIGHT: f32 = 780.0;
const HEADER_H: f32 = space::DIALOG_HEADER_H;
const FOOTER_H: f32 = space::DIALOG_FOOTER_H;
const SIDE_W: f32 = 340.0;
const ROW_H: f32 = 28.0;
const SLIDER_W: f32 = 300.0;
const FIELD_W: f32 = 76.0;

fn fact(c: &Colors, name: &'static str, value: String) -> El {
    row().min_h(ROW_H).px(space::ROW_PAD).gap(8.0).items_center().child(text(name).font(ty::LABEL).color(c.ink_muted).w(88.0)).child(text(value).font(ty::FIGURE).color(c.ink).truncate().grow(1.0).min_w(0.0))
}

fn recent(s: &State, p: &ImageConverter, c: &Colors) -> Option<El> {
    if s.image_converter_history.is_empty() {
        return None;
    }
    let rows = s.image_converter_history.iter().enumerate().map(|(at, path)| {
        let name = std::path::Path::new(path).file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
        row().key(format!("image-recent-{at}"))
            .h(ROW_H)
            .px(space::ROW_PAD)
            .items_center()
            .radius(radius::ROW)
            .hover(c.hover)
            .press(c.active)
            .cursor(Cursor::Pointer)
            .role("button")
            .label(format!("Open {name}"))
            .help(path.clone())
            .motion(motion::FAST)
            .on_press(move |s: &mut State| s.image_converter_recent(at))
            .child(text(name).font(ty::LABEL).color(c.ink).truncate().grow(1.0).min_w(0.0))
    });
    let clear = Button::new("Clear list").variant(ButtonVariant::Ghost).control_size(ControlSize::Regular).on_press(|s: &mut State| s.image_converter_clear_history()).build(&p.kit).key("image-recent-clear");
    Some(col().child(group_label(c, "Recent Images")).children(rows).child(row().px(space::ROW_PAD).py(4.0).child(clear)))
}

fn information(p: &ImageConverter, c: &Colors) -> El {
    let (size, ppi, depth) = match &p.image {
        Some(loaded) => (
            format!("{} \u{d7} {} pixels", loaded.image.width, loaded.image.height),
            format!("{} \u{d7} {} PPI", loaded.image.dpi_x, loaded.image.dpi_y),
            format!("{} bits", if loaded.image.has_alpha() { 32 } else { 24 }),
        ),
        None => ("\u{2014}".to_owned(), "\u{2014}".to_owned(), "\u{2014}".to_owned()),
    };
    let load = Button::new("Load Source Image").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press_tx(|s: &mut State, tx| s.image_converter_choose_image(tx)).build(&p.kit).key("image-load");
    col().child(group_label(c, "Image Information"))
        .child(fact(c, "Image size", size))
        .child(fact(c, "Image PPI", ppi))
        .child(fact(c, "BPP", depth))
        .child(row().px(space::ROW_PAD).py(6.0).child(load))
}

fn size_field(p: &ImageConverter, axis: Axis) -> El {
    let (edit, key, label) = match axis {
        Axis::X => (&p.size_x, "image-size-x", "Output width"),
        Axis::Y => (&p.size_y, "image-size-y", "Output height"),
    };
    TextInput::new(edit)
        .width(Some(FIELD_W))
        .label(label)
        .text_style(ty::FIGURE)
        .height(ROW_H + 4.0)
        .disabled(p.image.is_none())
        .on_edit(move |s: &mut State| match axis {
            Axis::X => &mut s.image_converter.as_mut().expect("open").size_x,
            Axis::Y => &mut s.image_converter.as_mut().expect("open").size_y,
        })
        .on_change(move |s: &mut State, _| s.image_converter_size_edited(axis))
        .build(&p.kit)
        .key(key)
}

fn output_size(p: &ImageConverter, c: &Colors) -> El {
    let selected = UNITS.iter().position(|(_, unit)| *unit == p.settings.unit);
    let labels: Vec<&str> = UNITS.iter().map(|(name, _)| *name).collect();
    let unit = SegmentedControl::new(&labels, selected).label("Size unit").width(Some(168.0)).on_pick(|s: &mut State, index, _| s.image_converter_unit(index)).build(&p.kit).key("image-unit");
    let lock = Checkbox::new(p.lock).label("Lock height / width ratio").on_toggle(|s: &mut State| s.image_converter_lock()).build(&p.kit).key("image-lock");
    let (x_name, y_name) = if p.settings.unit == SizeUnit::Unscaled { ("X", "Y") } else { ("Width", "Height") };
    col().child(group_label(c, "Output Size"))
        .child(row().px(space::ROW_PAD).py(4.0).child(unit))
        .child(row().min_h(ROW_H + 8.0).px(space::ROW_PAD).gap(8.0).items_center().child(text(x_name).font(ty::LABEL).color(c.ink_muted).w(48.0)).child(size_field(p, Axis::X)))
        .child(row().min_h(ROW_H + 8.0).px(space::ROW_PAD).gap(8.0).items_center().child(text(y_name).font(ty::LABEL).color(c.ink_muted).w(48.0)).child(size_field(p, Axis::Y)))
        .child(row().min_h(ROW_H).px(space::ROW_PAD).items_center().child(lock))
}

fn slider(p: &ImageConverter, c: &Colors) -> El {
    let fill = SLIDER_W * p.settings.threshold as f32 / 100.0;
    el().key("image-threshold")
        .size(SLIDER_W, space::ROW_H)
        .cursor(Cursor::Pointer)
        .role("slider")
        .label("Black / white threshold")
        .help(format!("Adjust the level to convert the greyscale picture to a black and white picture \u{b7} {}", p.settings.threshold))
        .on_drag(move |s: &mut State, d: &mut Drag, _| {
            if d.phase == Phase::Up && d.cancelled() {
                return;
            }
            s.image_converter_threshold(((d.x / d.w).clamp(0.0, 1.0) * 100.0).round() as i32);
        })
        .child(el().pin(Some(0.0), Some(space::ROW_H / 2.0 - 2.0), Some(0.0), None).h(4.0).radius(radius::FULL).fill(c.ink.alpha(0.1)))
        .child(el().pin(Some(0.0), Some(space::ROW_H / 2.0 - 2.0), None, None).w(fill).h(4.0).radius(radius::FULL).fill(c.ink_muted).motion(motion::FAST))
        .child(el().pin(Some(fill - 5.0), Some(space::ROW_H / 2.0 - 5.0), None, None).size(10.0, 10.0).radius(radius::FULL).fill(c.ink).motion(motion::FAST))
}

fn options(p: &ImageConverter, c: &Colors) -> El {
    let negative = Checkbox::new(p.settings.negative).label("Negative").on_toggle(|s: &mut State| s.image_converter_negative()).build(&p.kit).key("image-negative");
    col().child(group_label(c, "Options"))
        .child(
            row().min_h(ROW_H + 4.0)
                .px(space::ROW_PAD)
                .gap(8.0)
                .items_center()
                .child(text("Black / white threshold").font(ty::LABEL).color(c.ink).grow(1.0).min_w(0.0).truncate())
                .child(text(p.settings.threshold.to_string()).font(ty::FIGURE).color(c.ink_muted)),
        )
        .child(row().px(space::ROW_PAD).items_center().child(slider(p, c)))
        .child(row().min_h(ROW_H + 4.0).px(space::ROW_PAD).items_center().child(negative))
}

fn format_group(p: &ImageConverter, c: &Colors, layer: &mut Vec<El>) -> El {
    let mut group = RadioGroup::new();
    for format in Format::ALL {
        group = group.item(RadioItem::new(format.label(), p.settings.format == format).on_select(move |s: &mut State| s.image_converter_format(format)));
    }
    let names: Vec<&str> = FOOTPRINT_LAYERS.iter().map(|(name, _)| *name).collect();
    let footprint = p.settings.format == Format::Footprint;
    let select = Select::new("image-layer", &names)
        .appearance(SelectAppearance::Field)
        .width(168.0)
        .current(Some(names[p.settings.layer]))
        .label("Layer")
        .disabled(!footprint)
        .open(p.layer_menu && footprint)
        .on_toggle(|s: &mut State| {
            let panel = s.image_converter.as_mut().expect("open");
            panel.layer_menu = !panel.layer_menu;
        })
        .on_close(|s: &mut State| s.image_converter.as_mut().expect("open").layer_menu = false)
        .on_choose(|s: &mut State, chosen, _| {
            if let Some(index) = FOOTPRINT_LAYERS.iter().position(|(name, _)| *name == chosen) {
                s.image_converter_layer(index);
            }
        })
        .build(&p.kit, layer);
    col().child(group_label(c, "Output Format"))
        .child(col().px(space::ROW_PAD).py(4.0).child(group.build(&p.kit)))
        .child(row().min_h(ROW_H + 8.0).px(space::ROW_PAD).gap(8.0).items_center().child(text("Layer").font(ty::LABEL).color(if footprint { c.ink } else { c.ink_muted }).w(48.0)).child(select))
}

fn side(s: &State, p: &ImageConverter, c: &Colors, room: f32, layer: &mut Vec<El>) -> El {
    col().w(SIDE_W)
        .h(room)
        .border_sides([0.0, 0.5, 0.0, 0.0], c.rule)
        .child(col().key("image-side").grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(24.0).child(information(p, c)).children(recent(s, p, c)).child(output_size(p, c)).child(options(p, c)).child(format_group(p, c, layer)))
}

fn picture(p: &ImageConverter, c: &Colors) -> El {
    let frame = col().key("image-drop").grow(1.0).min_h(0.0).mx(16.0).mb(16.0).radius(radius::ROW).fill(c.well).border(0.5, c.edge).clip_rounded(radius::ROW).role("img").label(p.tab.label()).on_drop_files(|s: &mut State, files, _| s.image_converter_drop(files));
    if p.image.is_none() {
        return frame.center().child(text("No image loaded.").font(ty::BODY).color(c.ink)).child(text("Choose Load Source Image or drop an image file here.").font(ty::LABEL).color(c.ink_muted));
    }
    frame.child(el().key("image-picture").grow(1.0).min_h(0.0).pixels_fit(&p.pictures[p.tab.index()], SurfaceFit::Fit))
}

fn main_pane(p: &ImageConverter, c: &Colors, room: f32) -> El {
    let labels: Vec<&str> = Tab::ALL.iter().map(|tab| tab.label()).collect();
    let tabs = SegmentedControl::new(&labels, Some(p.tab.index())).label("Picture").width(Some(480.0)).on_pick(|s: &mut State, index, _| s.image_converter_tab(Tab::ALL[index])).build(&p.kit).key("image-tabs");
    col().grow(1.0).min_w(0.0).h(room).child(row().h(52.0).px(16.0).items_center().child(tabs)).child(picture(p, c))
}

fn footer(p: &ImageConverter, c: &Colors) -> El {
    let (message, ink) = match &p.status {
        Some((text, error)) => (text.clone(), if *error { c.error } else { c.ink }),
        None => (String::new(), c.ink_muted),
    };
    let loaded = p.image.is_some();
    let file = Button::new("Export to File...").variant(ButtonVariant::Submit).disabled(!loaded).on_press_tx(|s: &mut State, tx| s.image_converter_export_file(tx)).build(&p.kit).key("image-export-file").default_button();
    let clipboard = Button::new("Export to Clipboard").variant(ButtonVariant::Neutral).disabled(!loaded).on_press_tx(|s: &mut State, tx| s.image_converter_export_clipboard(tx)).build(&p.kit).key("image-export-clipboard");
    row().h(FOOTER_H)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(text(message).font(ty::LABEL).color(ink).truncate().min_w(0.0).shrink())
        .child(spacer())
        .child(clipboard)
        .child(file)
        .child(Button::new("Close").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.close_image_converter()).build(&p.kit))
}

pub fn view(s: &State, p: &ImageConverter, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let room = h - FOOTER_H - HEADER_H;
    let mut layer = Vec::new();
    let title = row().h(HEADER_H).px(16.0).gap(16.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let body = row().h(room).child(side(s, p, c, room, &mut layer)).child(main_pane(p, c, room));
    let sheet = col()
        .key("image-converter")
        .w(w)
        .h(h)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(TITLE)
        .child(title)
        .child(body)
        .child(footer(p, c));
    el().key("image-converter-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.close_image_converter();
        })
        .center()
        .child(sheet)
        .children(layer)
}
