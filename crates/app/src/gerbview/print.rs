// Port of KiCad 10.0.8 gerbview/dialogs/dialog_print_gerbview.cpp (GERBVIEW_CONTROL::Print) and the options of common/dialogs/dialog_print_generic.cpp that the viewer shows.

use kelvin_engine::print::gerber::{GerbviewPrintoutSettings, PrintLayer, gerbview_print_plan, plot_pdf};
use kelvin_engine::print::{MAX_SCALE, MIN_SCALE, PaperSize, ScaleChoice};
use kelvin_engine::settings::color4d::Color4d;
use rune::{Cursor, El, Key, ScrollSpec, TextEdit, col, el, icon, row, spacer, text, text_input};
use rune_kit::glyphs;

use super::super::chrome::{face, icon_button, surface};
use super::super::State;
use super::export::button;
use crate::theme::{Colors, motion, radius, space, text as ty};

const A4_PORTRAIT: PaperSize = PaperSize { width_inches: 8.268, height_inches: 11.693 };
const OUTPUT_FILE: &str = "gerber-print.pdf";
const MODES: [&str; 2] = ["Color", "Black and white"];
const SCALES: [&str; 3] = ["1:1", "Fit to page", "Custom"];
const LIST_ROWS: f32 = 8.0;

pub struct Print {
    pub(super) checked: Vec<bool>,
    pub(super) mirror: bool,
    pub(super) black_white: bool,
    pub(super) scale: usize,
    pub(super) custom: TextEdit,
}

impl Print {
    pub fn set_for_scene(&mut self, scale: usize, custom: &str, mirror: bool, black_white: bool) {
        self.scale = scale;
        self.custom = TextEdit::new(custom);
        self.mirror = mirror;
        self.black_white = black_white;
    }
}

impl State {
    pub fn open_gerber_print(&mut self) {
        self.gerbview.selected = None;
        self.show_gerbers();
        let checked = self.gerbview.slots.iter().map(|file| file.is_some()).collect();
        let defaults = GerbviewPrintoutSettings::default();
        self.gerbview.print = Some(Print { checked, mirror: defaults.mirror, black_white: defaults.base.black_white, scale: 0, custom: TextEdit::new("1.000000") });
    }

    fn scale_value(&mut self) -> f64 {
        let Some(print) = self.gerbview.print.as_mut() else { return 1.0 };
        match print.scale {
            0 => ScaleChoice::One.value(),
            1 => ScaleChoice::Fit.value(),
            _ => {
                let typed = print.custom.text.trim().replace(',', ".").parse::<f64>().ok();
                let value = typed.unwrap_or(1.0).clamp(MIN_SCALE, MAX_SCALE);
                let message = match typed {
                    None => Some("Warning: custom scale is not a number.".to_owned()),
                    Some(typed) if typed > MAX_SCALE => Some(format!("Warning: custom scale is too large.\nIt will be clamped to {MAX_SCALE:.6}.")),
                    Some(typed) if typed < MIN_SCALE => Some(format!("Warning: custom scale is too small.\nIt will be clamped to {MIN_SCALE:.6}.")),
                    Some(_) => None,
                };
                if let Some(message) = message {
                    print.custom = TextEdit::new(format!("{value:.6}"));
                    self.toast("Print", message, false);
                }
                value
            }
        }
    }

    pub fn run_gerber_print(&mut self) {
        let value = self.scale_value();
        let Some(print) = self.gerbview.print.as_ref() else { return };
        let mut settings = GerbviewPrintoutSettings::default();
        settings.base.scale = value;
        settings.base.black_white = print.black_white;
        settings.mirror = print.mirror;
        let pages = settings.set_layer_set_from_list(&print.checked);
        if pages == 0 {
            self.toast("Print", "Nothing to print", false);
            return;
        }
        let g = &self.gerbview;
        let names: Vec<(usize, String)> = (0..g.slots.len()).filter_map(|slot| g.file_at(slot).map(|file| (slot, file.name.clone()))).collect();
        let layers: Vec<PrintLayer> = names.iter().filter_map(|(slot, name)| g.file_at(*slot).map(|file| PrintLayer { slot: *slot, file_name: name, image: &file.image })).collect();
        let plan = gerbview_print_plan(&layers, &settings, A4_PORTRAIT);
        let colors: Vec<Color4d> = (0..g.slots.len()).map(|slot| g.layer_color(slot).with_alpha(1.0)).collect();
        let pdf = plot_pdf(&layers, &plan, &colors, "Print");
        let path = g.mru.join(OUTPUT_FILE);
        match std::fs::write(&path, pdf) {
            Ok(()) => self.toast("Printed", format!("{} pages: {}", plan.len(), path.display()), false),
            Err(_) => self.toast("Print", "There was a problem printing.", false),
        }
    }
}

fn checkbox(on: bool, round: bool, c: &Colors) -> El {
    el().size(16.0, 16.0)
        .radius(if round { 8.0 } else { radius::KEYCAP })
        .border(0.5, if on { c.accent } else { c.edge })
        .fill(if on { c.accent } else { c.well })
        .center()
        .child(icon(&glyphs::CHECK_SMALL, 16.0).color(c.accent_ink).opacity(if on { 1.0 } else { 0.0 }).opacity_motion(motion::flip(on)))
}

fn choice_row(s: &State, key: String, label: &str, on: bool, round: bool, press: impl Fn(&mut State) + 'static) -> El {
    let c = &s.theme.c;
    row().key(key).h(space::ROW_H).px(space::ROW_PAD).gap(8.0).items_center().radius(radius::ROW).hover(c.hover).press(c.pressed).cursor(Cursor::Pointer).on_press(press).child(checkbox(on, round, c)).child(text(label.to_owned()).font(ty::LABEL).color(c.ink).truncate().min_w(0.0).shrink())
}

fn group(c: &Colors, label: &str) -> El {
    row().h(space::ROW_H).px(space::ROW_PAD).items_center().child(text(label.to_owned()).font(ty::LABEL_STRONG).color(c.ink_muted))
}

pub fn panel(s: &State) -> Option<El> {
    let print = s.gerbview.print.as_ref()?;
    let c = &s.theme.c;
    let close = icon_button(c, "gerber-print-close".into(), &glyphs::CLOSE, space::ROW_H, false).help("Close").on_press(|s: &mut State| s.gerbview.print = None);
    let title = row().h(space::CONTROL).pl(12.0).pr(4.0).items_center().child(text("Print").font(ty::LABEL_STRONG).color(c.ink)).child(spacer()).child(close);
    let slots: Vec<usize> = (0..s.gerbview.slots.len()).filter(|&slot| s.gerbview.file_at(slot).is_some()).collect();
    let layers = slots.iter().map(|&slot| {
        let name = s.gerbview.file_at(slot).map(|file| std::path::Path::new(&file.name).file_name().map_or_else(|| file.name.clone(), |n| n.to_string_lossy().into_owned())).unwrap_or_default();
        choice_row(s, format!("gerber-print-layer{slot}"), &name, print.checked.get(slot).copied().unwrap_or(false), false, move |s: &mut State| {
            if let Some(print) = s.gerbview.print.as_mut() {
                print.checked[slot] = !print.checked[slot];
            }
        })
    });
    let list = col().px(4.0).children(layers).max_h(space::ROW_H * LIST_ROWS).scroll(ScrollSpec { stick_bottom: false });
    let all = |on: bool| {
        move |s: &mut State| {
            let loaded: Vec<bool> = s.gerbview.slots.iter().map(|file| file.is_some()).collect();
            if let Some(print) = s.gerbview.print.as_mut() {
                print.checked = loaded.iter().map(|&has| has && on).collect();
            }
        }
    };
    let select = row().px(8.0).py(4.0).gap(8.0).items_center().child(button(&s.theme.kit, "gerber-print-all", "Select all", false, all(true))).child(button(&s.theme.kit, "gerber-print-none", "Deselect all", false, all(false)));
    let mirror = choice_row(s, "gerber-print-mirror".into(), "Print mirrored", print.mirror, false, |s: &mut State| {
        if let Some(print) = s.gerbview.print.as_mut() {
            print.mirror = !print.mirror;
        }
    });
    let modes = (0..MODES.len()).map(|index| {
        choice_row(s, format!("gerber-print-mode{index}"), MODES[index], print.black_white == (index == 1), true, move |s: &mut State| {
            if let Some(print) = s.gerbview.print.as_mut() {
                print.black_white = index == 1;
            }
        })
    });
    let scales = (0..SCALES.len()).map(|index| {
        choice_row(s, format!("gerber-print-scale{index}"), SCALES[index], print.scale == index, true, move |s: &mut State| {
            if let Some(print) = s.gerbview.print.as_mut() {
                print.scale = index;
            }
        })
    });
    let custom = text_input(&print.custom, ty::LABEL).color(c.ink)
        .key("gerber-print-custom")
        .label("Custom scale")
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .px(8.0)
        .py(4.0)
        .radius(radius::KEYCAP)
        .fill(c.well)
        .border(0.5, c.edge)
        .caret(c.accent, c.accent_wash)
        .on_edit(|s: &mut State| &mut s.gerbview.print.as_mut().expect("the card is open").custom)
        .on_input_key(|s: &mut State, ev, _| match ev.key {
            Key::Enter => {
                s.run_gerber_print();
                true
            }
            _ => false,
        });
    let custom_row = row().h(28.0).px(12.0).gap(8.0).items_center().child(text("Scale").font(ty::LABEL).color(c.ink_muted)).child(custom);
    let file = s.gerbview.mru.join(OUTPUT_FILE);
    let footer = row()
        .px(8.0)
        .pt(4.0)
        .pb(8.0)
        .gap(8.0)
        .items_center()
        .child(text(file.display().to_string()).font(ty::LABEL).color(c.ink_muted).truncate().help_when_truncated(file.display().to_string()).min_w(0.0).shrink())
        .child(spacer())
        .child(button(&s.theme.kit, "gerber-print-run", "Print", true, |s: &mut State| s.run_gerber_print()).help("Write one PDF page for each checked layer"));
    Some(
        surface(c).key("gerber-print").w(super::inspect::WIDTH).clip_rounded(radius::PANEL).motion(motion::MODERATE).child(
            face(col(), "gerber-print-face")
                .gap(4.0)
                .child(title)
                .child(group(c, "Include Layers"))
                .child(list)
                .child(select)
                .child(group(c, "Options"))
                .child(mirror)
                .children(modes)
                .child(group(c, "Scale"))
                .children(scales)
                .children((print.scale == 2).then_some(custom_row))
                .child(footer),
        ),
    )
}
