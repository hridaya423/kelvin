// Port of KiCad 10.0.8 common/dialogs/dialog_color_picker.cpp, common/dialogs/panel_color_settings.cpp (New Theme),
// pcbnew/dialogs/panel_pcbnew_color_settings.cpp (m_validLayers) and pcbnew/widgets/appearance_controls.cpp
// (OnColorSwatchChanged, onReadOnlySwatch).

use std::collections::HashMap;
use std::sync::Arc;

use kelvin_engine::project::user_settings_dir;
use kelvin_engine::settings::color4d::{COLOR_REFS, Color4d};
use kelvin_engine::settings::layer_ids::*;
use kelvin_engine::settings::settings_manager::SettingsManager;
use rune::{Color, Cursor, Drag, El, Phase, col, el, row, spacer, text};

use super::super::State;
use super::super::chrome::surface;
use super::objects::to_rune;
use crate::theme::{Colors, LayerPalette, motion, radius, space, text as ty};

pub type Theme = Arc<HashMap<i32, Color4d>>;

/// The file stem and name of the theme that the panel creates, as KiCad names the theme it migrates.
const USER: &str = "user";
pub const PICKER_W: f32 = 248.0;
const PAD: f32 = 12.0;
const SWATCH_GAP: f32 = 6.0;
const COLUMNS: usize = 7;
const LABEL_W: f32 = 56.0;
const VALUE_W: f32 = 36.0;
const TRACK_W: f32 = PICKER_W - PAD * 2.0 - LABEL_W - VALUE_W - 8.0 * 2.0;
const ALPHA_MAX: u32 = 100;

/// `DIALOG_COLOR_PICKER` for one layer of the user's theme: the colour before the edit, the edited colour, the theme's
/// default for `Reset to Default`, and how far below the panel's top the edited row sits.
#[derive(Clone, Debug, PartialEq)]
pub struct Picker {
    pub layer: i32,
    pub name: String,
    pub old: Color4d,
    pub new: Color4d,
    pub default: Color4d,
    pub top: f32,
}

fn manager() -> Option<SettingsManager> {
    user_settings_dir().map(SettingsManager::new)
}

/// The user's theme, when its file exists.
pub fn load_user_theme() -> Option<Theme> {
    let mut manager = manager()?;
    if !manager.color_settings_path().join(format!("{USER}.json")).exists() {
        return None;
    }
    Some(Arc::new(manager.get_color_settings(USER).values.colors.clone()))
}

/// `PANEL_PCBNEW_COLOR_SETTINGS::m_validLayers`: the board layers, the view layers less those the panel leaves out,
/// and the view layers past the bitmask.
fn valid_layers() -> impl Iterator<Item = i32> {
    let excluded = [
        LAYER_VIAS,
        LAYER_VIA_THROUGH,
        LAYER_VIA_BLIND,
        LAYER_VIA_BURIED,
        LAYER_VIA_MICROVIA,
        LAYER_FOOTPRINTS_FR,
        LAYER_FOOTPRINTS_BK,
        LAYER_FP_VALUES,
        LAYER_FP_REFERENCES,
        LAYER_TRACKS,
        LAYER_FP_TEXT,
        GAL_LAYER_ID_START + 6,
        GAL_LAYER_ID_START + 7,
        GAL_LAYER_ID_START + 9,
        GAL_LAYER_ID_START + 10,
        GAL_LAYER_ID_START + 14,
        GAL_LAYER_ID_START + 20,
        LAYER_PAD_PLATEDHOLES,
        LAYER_PAD_HOLEWALLS,
        LAYER_GP_OVERLAY,
        LAYER_DRAW_BITMAPS,
        LAYER_MARKER_SHADOWS,
    ];
    let past_bitmask = [
        LAYER_LOCKED_ITEM_SHADOW,
        LAYER_CONFLICTS_SHADOW,
        LAYER_BOARD_OUTLINE_AREA,
        LAYER_PAGE_LIMITS,
        LAYER_DRC_WARNING,
        LAYER_DRC_EXCLUSION,
        NETNAMES_LAYER_ID_START,
        LAYER_PAD_NETNAMES,
    ];
    (0..PCB_LAYER_ID_COUNT).chain((GAL_LAYER_ID_START..GAL_LAYER_ID_BITMASK_END).filter(move |id| !excluded.contains(id))).chain(past_bitmask)
}

/// `PANEL_COLOR_SETTINGS::OnThemeChanged`, `New Theme...`: a theme with the current colours of the board's layers.
fn create_user_theme(current: &HashMap<i32, Color4d>) -> Option<Theme> {
    let mut manager = manager()?;
    let directory = manager.color_settings_path();
    let settings = manager.add_new_color_settings(USER);
    settings.values.set_name("User");
    settings.values.read_only = false;
    for layer in valid_layers() {
        if let Some(color) = current.get(&layer) {
            settings.values.set_color(layer, color.clone());
        }
    }
    std::fs::create_dir_all(&directory).ok()?;
    settings.save_to_file(Some(&directory), false);
    Some(Arc::new(settings.values.colors.clone()))
}

/// `APPEARANCE_CONTROLS::OnColorSwatchChanged`: the theme takes the colour and writes its board section.
fn store_color(layer: i32, color: Color4d) -> Option<Theme> {
    let mut manager = manager()?;
    manager.get_color_settings(USER).values.set_color(layer, color);
    manager.save_color_settings(USER, "board").ok()?;
    Some(Arc::new(manager.get_color_settings(USER).values.colors.clone()))
}

fn default_color(layer: i32) -> Color4d {
    manager().map_or(Color4d::UNSPECIFIED, |mut manager| manager.get_color_settings(USER).values.get_default_color(layer))
}

fn byte(value: f64, max: u32) -> u32 {
    (value * f64::from(max)).round().clamp(0.0, f64::from(max)) as u32
}

fn button(c: &Colors, key: &str, label: &str, primary: bool, press: fn(&mut State)) -> El {
    let (fill, ink) = if primary { (c.accent, c.accent_ink) } else { (c.ink.alpha(0.06), c.ink) };
    row().key(key.to_owned())
        .h(space::ROW_H)
        .px(10.0)
        .items_center()
        .radius(radius::ROW)
        .fill(fill)
        .hover(if primary { Color::WHITE.alpha(0.12) } else { c.hover })
        .press(if primary { Color::BLACK.alpha(0.08) } else { c.active })
        .cursor(Cursor::Pointer)
        .on_press(press)
        .child(text(label.to_owned()).font(ty::LABEL_STRONG).color(ink))
}

/// One channel of the edited colour: a track from 0 to `max`, with its value.
fn channel(s: &State, key: &str, label: &str, value: u32, max: u32, suffix: &str, set: fn(&mut Color4d, f64)) -> El {
    let c = &s.theme.c;
    let fill = TRACK_W * value as f32 / max as f32;
    let track = el().key(key.to_owned())
        .size(TRACK_W, space::ROW_H)
        .cursor(Cursor::Pointer)
        .on_drag(move |s: &mut State, d: &mut Drag, _| {
            if d.phase == Phase::Up && d.cancelled() {
                return;
            }
            let step = ((d.x / d.w).clamp(0.0, 1.0) * max as f32).round();
            if let Some(picker) = s.appearance.picker.as_mut() {
                set(&mut picker.new, f64::from(step) / f64::from(max));
            }
        })
        .child(el().pin(Some(0.0), Some(space::ROW_H / 2.0 - 2.0), Some(0.0), None).h(4.0).radius(2.0).fill(c.ink.alpha(0.1)))
        .child(el().pin(Some(0.0), Some(space::ROW_H / 2.0 - 2.0), None, None).w(fill).h(4.0).radius(2.0).fill(c.ink_muted))
        .child(el().pin(Some(fill - 5.0), Some(space::ROW_H / 2.0 - 5.0), None, None).size(10.0, 10.0).radius(5.0).fill(c.ink));
    row().h(space::ROW_H)
        .gap(8.0)
        .items_center()
        .child(row().w(LABEL_W).child(text(label.to_owned()).font(ty::LABEL).color(c.ink_muted)))
        .child(track)
        .child(row().w(VALUE_W).justify_end().child(text(format!("{value}{suffix}")).font(ty::FIGURE).color(c.ink)))
}

/// `DIALOG_COLOR_PICKER::initDefinedColors`: KiCad's legacy colours in its table order, seven to a row.
fn defined_colors(s: &State) -> El {
    let c = &s.theme.c;
    let w = (PICKER_W - PAD * 2.0 - SWATCH_GAP * (COLUMNS - 1) as f32) / COLUMNS as f32;
    col().gap(SWATCH_GAP).children(COLOR_REFS.chunks(COLUMNS).enumerate().map(|(r, refs)| {
        row().gap(SWATCH_GAP).children(refs.iter().enumerate().map(|(i, entry)| {
            let index = r * COLUMNS + i;
            let color = Color4d::new(f64::from(entry.red) / 255.0, f64::from(entry.green) / 255.0, f64::from(entry.blue) / 255.0, 1.0);
            let fill = to_rune(&color);
            el().key(format!("defined{index}"))
                .size(w, 18.0)
                .radius(4.0)
                .fill(fill)
                .border(1.0, c.ink.alpha(0.12))
                .cursor(Cursor::Pointer)
                .help(entry.color_name)
                .on_press(move |s: &mut State| {
                    if let Some(picker) = s.appearance.picker.as_mut() {
                        picker.new = color.clone();
                    }
                })
        }))
    }))
}

fn preview(c: &Colors, old: &Color4d, new: &Color4d) -> El {
    row().key("picker-preview")
        .size(56.0, 20.0)
        .radius(4.0)
        .clip_rounded(4.0)
        .border(1.0, c.ink.alpha(0.12))
        .help("Preview (old/new)")
        .child(el().w(28.0).h_full().fill(to_rune(old)))
        .child(el().w(28.0).h_full().fill(to_rune(new)).motion(motion::FAST))
}

pub fn picker_view(s: &State, p: &Picker) -> El {
    let c = &s.theme.c;
    let new = &p.new;
    surface(c)
        .key("color-picker")
        .w(PICKER_W)
        .padding(PAD)
        .gap(10.0)
        .transition(motion::fade(motion::FAST, motion::FAST_EXIT))
        .child(row().items_center().gap(8.0).child(text(p.name.clone()).font(ty::LABEL_STRONG).color(c.ink)).child(spacer()).child(preview(c, &p.old, new)))
        .child(defined_colors(s))
        .child(
            col().child(channel(s, "picker-red", "Red", byte(new.r, 255), 255, "", |color, v| color.r = v))
                .child(channel(s, "picker-green", "Green", byte(new.g, 255), 255, "", |color, v| color.g = v))
                .child(channel(s, "picker-blue", "Blue", byte(new.b, 255), 255, "", |color, v| color.b = v))
                .child(channel(s, "picker-opacity", "Opacity", byte(new.a, ALPHA_MAX), ALPHA_MAX, "%", |color, v| color.a = v)),
        )
        .child(
            row().gap(8.0)
                .items_center()
                .child(button(c, "picker-reset", "Reset to Default", false, |s| {
                    if let Some(picker) = s.appearance.picker.as_mut() {
                        picker.new = picker.default.clone();
                    }
                }))
                .child(spacer())
                .child(button(c, "picker-cancel", "Cancel", false, |s| s.appearance.picker = None))
                .child(button(c, "picker-ok", "OK", true, State::apply_picker)),
        )
}

impl State {
    /// The colour theme that the board draws with: the user's theme when it is chosen.
    pub fn board_theme(&self) -> Option<Theme> {
        (self.ui.layer_colors == LayerPalette::User).then(|| self.appearance.user_theme.clone()).flatten()
    }

    /// The palettes that the layer colours cycle through: the built-in ones and the user's theme when it exists.
    pub fn layer_palettes(&self) -> Vec<LayerPalette> {
        LayerPalette::ALL.into_iter().chain(self.appearance.user_theme.is_some().then_some(LayerPalette::User)).collect()
    }

    /// A press on a layer's swatch: the colour picker for an editable theme, `onReadOnlySwatch` for a built-in one.
    pub fn press_swatch(&mut self, layer: i32, name: &str, top: f32) {
        let theme = self.board_theme();
        let Some(theme) = theme else {
            self.toast("Read-only colour theme", "The current colour theme is read-only. Create a new theme in Layer Display Options to enable colour editing.", false);
            return;
        };
        let old = theme.get(&layer).cloned().unwrap_or(Color4d::UNSPECIFIED);
        self.appearance.picker = Some(Picker { layer, name: name.to_owned(), new: old.clone(), old, default: default_color(layer), top });
    }

    fn apply_picker(&mut self) {
        let Some(picker) = self.appearance.picker.take() else { return };
        if picker.new == picker.old {
            return;
        }
        match store_color(picker.layer, picker.new) {
            Some(theme) => {
                self.appearance.user_theme = Some(theme);
                self.show_layers();
            }
            None => self.toast("Layer colours", "The colour theme could not be written.", false),
        }
    }

    /// `New Theme...` from the colours on screen; the board then draws with it.
    pub fn new_color_theme(&mut self) {
        let current = match self.board_theme() {
            Some(theme) => (*theme).clone(),
            None => self.ui.layer_colors.board().theme(),
        };
        match create_user_theme(&current) {
            Some(theme) => {
                self.appearance.user_theme = Some(theme);
                self.ui.layer_colors = LayerPalette::User;
                self.show_layers();
                self.toast("Layer colours", "User. Press a layer's swatch to change its colour.", false);
            }
            None => self.toast("Layer colours", "The colour theme could not be written.", false),
        }
    }
}
