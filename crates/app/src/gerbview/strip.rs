use rune::{El, Icon};

use crate::shell::icons;
use crate::shell::keymap::Action;
use crate::shell::toolbar_config::ToolbarEditor;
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

fn glyph(action: Action) -> Option<&'static Icon> {
    match action {
        Action::GerbClearAll => Some(&icons::REMOVE),
        Action::GerbReload => Some(&icons::REFRESH),
        Action::SelectionTool => Some(&icons::SELECT),
        Action::CursorSmallCrosshairs => Some(&icons::CROSS_SMALL),
        Action::CursorFullCrosshairs => Some(&icons::CROSS_FULL),
        Action::Cursor45Crosshairs => Some(&icons::CROSS_45),
        Action::GerbMeasure => Some(&icons::RULER),
        Action::ZoomFit => Some(&icons::ZOOM_FIT),
        Action::GerbSketchFlashed => Some(&icons::FLASHED),
        Action::GerbSketchLines => Some(&icons::LINE_OUTLINE),
        Action::GerbSketchPolygons => Some(&icons::POLYGON),
        Action::GerbNegative => Some(&icons::NEGATIVE),
        Action::GerbDcodeDisplay => Some(&icons::DCODE),
        Action::GerbForceOpacity => Some(&icons::OPACITY),
        Action::GerbXor => Some(&icons::XOR),
        Action::HighContrastToggle => Some(&icons::CONTRAST),
        Action::GerbFlipView => Some(&icons::FLIP),
        _ => Some(&icons::LAYERS),
    }
}

pub fn row_of(s: &State) -> Option<El> {
    (s.ui.view == View::Gerber && (s.gerbview.loaded() > 0 || s.gerbers_loading())).then(|| view_strip::row_of(s, "gerber-tools", ToolbarEditor::Gerber, glyph))
}
