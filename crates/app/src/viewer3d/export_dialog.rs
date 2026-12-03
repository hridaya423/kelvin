// Port of KiCad 10.0.8 3d-viewer/dialogs/dialog_export_3d_image.cpp: the size and the resolution of the exported 3D view.

use rune::{El, Key, TextEdit, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Kit, TextInput};

use super::export::Request;
use crate::shell::State;
use crate::shell::chrome::group_label;
use crate::shell::palette::form::chip;
use crate::theme::{Colors, kit, radius, space, text as ty};

const TITLE: &str = "Export 3D View";
const WIDTH: f32 = 460.0;
const LABEL_W: f32 = 110.0;
const FIELD_W: f32 = 120.0;
const SIZE_UNITS: [&str; 4] = ["pixels", "%", "mm", "in"];
const RESOLUTION_UNITS: [&str; 2] = ["pixels/in", "pixels/mm"];
const PIXELS: i32 = 0;
const PERCENT: i32 = 1;
const MM: i32 = 2;
const INCHES: i32 = 3;
const PIXELS_PER_MM: i32 = 1;

pub struct ExportDialog {
    pub(crate) kit: Kit,
    width: TextEdit,
    height: TextEdit,
    x_resolution: TextEdit,
    y_resolution: TextEdit,
    size_units: i32,
    resolution_units: i32,
    lock_aspect_ratio: bool,
    aspect_ratio: f64,
    original: [u32; 2],
}

fn number(edit: &TextEdit) -> Option<f64> {
    edit.text.trim().parse::<f64>().ok().filter(|value| value.is_finite())
}

fn rounded(value: f64, digits: usize) -> String {
    format!("{value:.digits$}")
}

fn rounded_value(value: f64, digits: usize) -> f64 {
    let scale = 10f64.powi(digits as i32);
    (value * scale).round() / scale
}

fn pixels_per_inch(resolution: f64, units: i32) -> f64 {
    if units == PIXELS_PER_MM { resolution * 25.4 } else { resolution }
}

fn get_pixel_size(original: [u32; 2], width: f64, height: f64, x_resolution: f64, y_resolution: f64, units: i32) -> [i64; 2] {
    match units {
        PIXELS => [width as i64, height as i64],
        PERCENT => [(width * f64::from(original[0]) / 100.0) as i64, (height * f64::from(original[1]) / 100.0) as i64],
        MM => [(width * x_resolution / 25.4) as i64, (height * y_resolution / 25.4) as i64],
        INCHES => [(width * x_resolution) as i64, (height * y_resolution) as i64],
        _ => [10, 10],
    }
}

impl ExportDialog {
    pub fn new(canvas: [u32; 2], width: i32, height: i32, x_resolution: f64, y_resolution: f64, size_units: i32, resolution_units: i32, lock_aspect_ratio: bool, kit: Kit) -> ExportDialog {
        let width = if width > 0 { width } else { canvas[0] as i32 };
        let height = if height > 0 { height } else { canvas[1] as i32 };
        ExportDialog {
            kit,
            width: TextEdit::new(rounded(f64::from(width), 0)),
            height: TextEdit::new(rounded(f64::from(height), 0)),
            x_resolution: TextEdit::new(rounded(x_resolution, 3)),
            y_resolution: TextEdit::new(rounded(y_resolution, 3)),
            size_units,
            resolution_units,
            lock_aspect_ratio,
            aspect_ratio: f64::from(width) / f64::from(height),
            original: canvas,
        }
    }

    fn values(&self) -> Option<[f64; 4]> {
        Some([number(&self.width)?, number(&self.height)?, number(&self.x_resolution)?, number(&self.y_resolution)?])
    }

    fn pixel_size(&self) -> Option<[i64; 2]> {
        let [width, height, x, y] = self.values()?;
        Some(get_pixel_size(self.original, width, height, pixels_per_inch(x, self.resolution_units), pixels_per_inch(y, self.resolution_units), self.size_units))
    }

    fn valid_size(&self) -> Option<[u32; 2]> {
        let [width, height] = self.pixel_size()?;
        (width >= 1 && height >= 1).then_some([width as u32, height as u32])
    }

    fn width_changed(&mut self) {
        let (Some(width), true) = (number(&self.width), self.lock_aspect_ratio) else { return };
        let height = if self.size_units == PERCENT { f64::from(self.original[0]) * width / 100.0 / self.aspect_ratio } else { width / self.aspect_ratio };
        self.height = TextEdit::new(rounded(rounded_value(height.max(1.0), 0), 0));
    }

    fn height_changed(&mut self) {
        let (Some(height), true) = (number(&self.height), self.lock_aspect_ratio) else { return };
        let width = if self.size_units == PERCENT { f64::from(self.original[1]) * height / 100.0 * self.aspect_ratio } else { height * self.aspect_ratio };
        self.width = TextEdit::new(rounded(rounded_value(width.max(1.0), 0), 0));
    }

    fn lock_toggled(&mut self) {
        self.lock_aspect_ratio = !self.lock_aspect_ratio;
        if self.lock_aspect_ratio {
            if let (Some(width), Some(height)) = (number(&self.width), number(&self.height)) {
                self.aspect_ratio = width / height;
            }
        }
    }

    fn convert_size_units(&mut self, from: i32, to: i32) {
        if from == to {
            return;
        }
        let Some([width, height, x, y]) = self.values() else { return };
        let (x, y) = (pixels_per_inch(x, self.resolution_units), pixels_per_inch(y, self.resolution_units));
        let [pixel_width, pixel_height] = get_pixel_size(self.original, width, height, x, y, from);
        let (pixel_width, pixel_height) = (pixel_width as f64, pixel_height as f64);
        let (width, height) = match to {
            PIXELS => (pixel_width, pixel_height),
            PERCENT => (pixel_width * 100.0 / f64::from(self.original[0]), pixel_height * 100.0 / f64::from(self.original[1])),
            MM => (pixel_width * 25.4 / x, pixel_height * 25.4 / y),
            _ => (pixel_width / x, pixel_height / y),
        };
        self.width = TextEdit::new(rounded(width, 0));
        self.height = TextEdit::new(rounded(height, 0));
    }

    fn convert_resolution_units(&mut self, from: i32, to: i32) {
        if from == to {
            return;
        }
        let Some([_, _, x, y]) = self.values() else { return };
        let factor = if to == PIXELS_PER_MM { 1.0 / 25.4 } else { 25.4 };
        self.x_resolution = TextEdit::new(rounded(x * factor, 3));
        self.y_resolution = TextEdit::new(rounded(y * factor, 3));
    }
}

fn dialog(s: &mut State) -> &mut ExportDialog {
    s.viewer3d.export_dialog.as_mut().expect("the export dialog is open")
}

impl State {
    pub fn open_export_dialog(&mut self) {
        let canvas = [self.viewer3d.camera.window_size[0].max(1) as u32, self.viewer3d.camera.window_size[1].max(1) as u32];
        let cfg = &self.viewer3d.cfg;
        let dialog = ExportDialog::new(
            canvas,
            cfg.export_image_width,
            cfg.export_image_height,
            cfg.export_image_x_resolution,
            cfg.export_image_y_resolution,
            cfg.export_image_size_units.clamp(0, 3),
            cfg.export_image_resolution_units.clamp(0, 1),
            cfg.export_image_lock_aspect_ratio,
            kit(&self.theme.c),
        );
        self.viewer3d.export_dialog = Some(Box::new(dialog));
        self.ui.palette_open = false;
    }

    pub fn close_export_dialog(&mut self) {
        self.viewer3d.export_dialog = None;
    }

    pub fn export_dialog_ok(&mut self) {
        let Some(dialog) = self.viewer3d.export_dialog.take() else { return };
        let (Some(size), Some([_, _, x, y])) = (dialog.valid_size(), dialog.values()) else {
            self.viewer3d.export_dialog = Some(dialog);
            return;
        };
        let cfg = &mut self.viewer3d.cfg;
        cfg.export_image_width = size[0] as i32;
        cfg.export_image_height = size[1] as i32;
        cfg.export_image_x_resolution = x;
        cfg.export_image_y_resolution = y;
        cfg.export_image_size_units = dialog.size_units;
        cfg.export_image_resolution_units = dialog.resolution_units;
        cfg.export_image_lock_aspect_ratio = dialog.lock_aspect_ratio;
        self.save_viewer3d_settings();
        self.request_3d_export(Request::File(size));
    }
}

fn labelled(c: &Colors, label: &'static str, control: El) -> El {
    row().gap(12.0).items_center().px(space::ROW_PAD).min_h(32.0).child(row().w(LABEL_W).items_center().child(text(label).font(ty::LABEL).color(c.ink))).child(control)
}

fn field(d: &ExportDialog, key: &'static str, label: &'static str, edit: fn(&mut State) -> &mut TextEdit, changed: fn(&mut State)) -> El {
    let source = match key {
        "export3d-width" => &d.width,
        "export3d-height" => &d.height,
        "export3d-x-resolution" => &d.x_resolution,
        _ => &d.y_resolution,
    };
    TextInput::new(source).width(Some(FIELD_W)).label(label).text_style(ty::LABEL).height(28.0).on_edit(edit).on_change(move |s: &mut State, _| changed(s)).build(&d.kit).key(key)
}

fn choices(c: &Colors, key: &'static str, label: &'static str, names: &'static [&'static str], now: i32, pick: fn(&mut State, i32)) -> El {
    row().role("radiogroup").label(label).flex_wrap().gap(6.0).grow(1.0).min_w(0.0).children(
        names.iter().enumerate().map(move |(index, name)| chip(format!("{key}-{index}"), (*name).to_owned(), index as i32 == now, c).on_press(move |s: &mut State| pick(s, index as i32))),
    )
}

pub fn view(s: &State, window: [f32; 2]) -> Option<El> {
    let d = s.viewer3d.export_dialog.as_ref()?;
    let c = &s.theme.c;
    let size = match d.pixel_size() {
        Some([width, height]) => format!("{width} × {height} pixels"),
        None => "Enter numbers.".to_owned(),
    };
    let lock = chip("export3d-lock".to_owned(), "Lock aspect ratio".to_owned(), d.lock_aspect_ratio, c).on_press(|s: &mut State| dialog(s).lock_toggled());
    let size_section = col()
        .gap(4.0)
        .child(group_label(c, "Image Size"))
        .child(labelled(c, "Width:", row().gap(8.0).items_center().child(field(d, "export3d-width", "Width", |s| &mut dialog(s).width, |s| dialog(s).width_changed())).child(choices(c, "export3d-size-unit", "Size units", &SIZE_UNITS, d.size_units, |s, index| {
            let dialog = dialog(s);
            let from = dialog.size_units;
            dialog.size_units = index;
            dialog.convert_size_units(from, index);
        }))))
        .child(labelled(c, "Height:", row().gap(8.0).items_center().child(field(d, "export3d-height", "Height", |s| &mut dialog(s).height, |s| dialog(s).height_changed())).child(lock)))
        .child(row().px(space::ROW_PAD).child(text(size).font(ty::LABEL).color(c.ink_muted)));
    let resolution_section = col()
        .gap(4.0)
        .child(group_label(c, "Resolution"))
        .child(labelled(c, "X resolution:", row().gap(8.0).items_center().child(field(d, "export3d-x-resolution", "X resolution", |s| &mut dialog(s).x_resolution, |_| {})).child(choices(c, "export3d-resolution-unit", "Resolution units", &RESOLUTION_UNITS, d.resolution_units, |s, index| {
            let dialog = dialog(s);
            let from = dialog.resolution_units;
            dialog.resolution_units = index;
            dialog.convert_resolution_units(from, index);
        }))))
        .child(labelled(c, "Y resolution:", field(d, "export3d-y-resolution", "Y resolution", |s| &mut dialog(s).y_resolution, |_| {})));
    let footer = row()
        .px(16.0)
        .py(12.0)
        .gap(12.0)
        .items_center()
        .child(spacer())
        .child(Button::new("Cancel").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.close_export_dialog()).build(&d.kit).key("export3d-cancel"))
        .child(Button::new("OK").variant(ButtonVariant::Submit).disabled(d.valid_size().is_none()).on_press(|s: &mut State| s.export_dialog_ok()).build(&d.kit).key("export3d-ok"));
    let sheet = col()
        .key("export3d")
        .w(WIDTH.min(window[0] - 2.0 * space::EDGE))
        .py(8.0)
        .gap(12.0)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .role("dialog")
        .label(TITLE)
        .child(row().px(16.0).h(40.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)))
        .child(size_section)
        .child(resolution_section)
        .child(footer)
        .on_key(|s: &mut State, ev, tx| {
            let ok = ev.key == Key::Enter && s.viewer3d.export_dialog.as_ref().is_some_and(|d| d.valid_size().is_some());
            if ok {
                tx.instant();
                s.export_dialog_ok();
            }
            ok
        });
    Some(
        el().key("export3d-scrim")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(c.scrim)
            .modal_tx(false, |s: &mut State, tx| {
                tx.instant();
                s.close_export_dialog();
            })
            .center()
            .child(sheet),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pixel_size_follows_the_units_as_in_kicad() {
        let original = [1000, 500];
        assert_eq!(get_pixel_size(original, 640.0, 480.0, 300.0, 300.0, PIXELS), [640, 480]);
        assert_eq!(get_pixel_size(original, 50.0, 200.0, 300.0, 300.0, PERCENT), [500, 1000]);
        assert_eq!(get_pixel_size(original, 25.4, 50.8, 300.0, 300.0, MM), [300, 600]);
        assert_eq!(get_pixel_size(original, 2.0, 3.0, 300.0, 150.0, INCHES), [600, 450]);
        assert_eq!(pixels_per_inch(10.0, PIXELS_PER_MM), 254.0);
    }

    #[test]
    fn the_lock_keeps_the_aspect_ratio_and_a_change_of_units_keeps_the_size() {
        let state = crate::shell::State::blank();
        let mut d = ExportDialog::new([1000, 500], 0, 0, 300.0, 300.0, PIXELS, 0, true, kit(&state.theme.c));
        assert_eq!((d.width.text.as_str(), d.height.text.as_str(), d.x_resolution.text.as_str()), ("1000", "500", "300.000"));
        d.width = TextEdit::new("2000");
        d.width_changed();
        assert_eq!(d.height.text, "1000");
        d.lock_toggled();
        d.height = TextEdit::new("300");
        d.height_changed();
        assert_eq!(d.width.text, "2000", "an unlocked height leaves the width");
        d.lock_toggled();
        assert_eq!(d.aspect_ratio, 2000.0 / 300.0, "locking again takes the ratio of the fields");
        d.convert_size_units(PIXELS, MM);
        assert_eq!(d.width.text, "169");
        d.convert_resolution_units(0, PIXELS_PER_MM);
        assert_eq!(d.x_resolution.text, "11.811");
    }
}
