use rune::{El, Icon};

use crate::shell::icons;
use crate::shell::keymap::Action;
use crate::shell::view_strip::{self, Group};
use crate::shell::{State, View};

pub const GROUPS: [Group; 6] = [
    &[Action::GerbClearAll, Action::GerbReload],
    &[Action::SelectionTool, Action::GerbMeasure, Action::ZoomFit],
    &[Action::CursorSmallCrosshairs, Action::CursorFullCrosshairs, Action::Cursor45Crosshairs],
    &[Action::GerbSketchFlashed, Action::GerbSketchLines, Action::GerbSketchPolygons, Action::GerbNegative, Action::GerbDcodeDisplay],
    &[Action::GerbForceOpacity, Action::GerbXor, Action::HighContrastToggle, Action::GerbFlipView],
    &[Action::GerbToggleLayers],
];

fn glyph(action: Action) -> &'static Icon {
    match action {
        Action::GerbClearAll => &icons::REMOVE,
        Action::GerbReload => &icons::REFRESH,
        Action::SelectionTool => &icons::SELECT,
        Action::CursorSmallCrosshairs => &icons::CROSS_SMALL,
        Action::CursorFullCrosshairs => &icons::CROSS_FULL,
        Action::Cursor45Crosshairs => &icons::CROSS_45,
        Action::GerbMeasure => &icons::RULER,
        Action::ZoomFit => &icons::ZOOM_FIT,
        Action::GerbSketchFlashed => &icons::FLASHED,
        Action::GerbSketchLines => &icons::LINE_OUTLINE,
        Action::GerbSketchPolygons => &icons::POLYGON,
        Action::GerbNegative => &icons::NEGATIVE,
        Action::GerbDcodeDisplay => &icons::DCODE,
        Action::GerbForceOpacity => &icons::OPACITY,
        Action::GerbXor => &icons::XOR,
        Action::HighContrastToggle => &icons::CONTRAST,
        Action::GerbFlipView => &icons::FLIP,
        _ => &icons::LAYERS,
    }
}

pub fn row_of(s: &State) -> Option<El> {
    (s.ui.view == View::Gerber).then(|| view_strip::row_of(s, "gerber-tools", &GROUPS, glyph))
}
