use rune::{El, Icon};

use crate::shell::icons;
use crate::shell::keymap::Action;
use crate::shell::toolbar_config::ToolbarEditor;
use crate::shell::view_strip::{self, Group};
use crate::shell::{State, View};

pub const GROUPS: [Group; 9] = [
    &[Action::V3dReload, Action::V3dCopyToClipboard, Action::V3dToggleRaytracing],
    &[Action::ZoomRedraw, Action::V3dZoomInCenter, Action::V3dZoomOutCenter, Action::ZoomFit],
    &[Action::V3dRotateXcw, Action::V3dRotateXccw],
    &[Action::V3dRotateYcw, Action::V3dRotateYccw],
    &[Action::V3dRotateZcw, Action::V3dRotateZccw],
    &[Action::V3dFlip],
    &[Action::V3dMoveLeft, Action::V3dMoveRight, Action::V3dMoveUp, Action::V3dMoveDown],
    &[Action::V3dToggleOrtho],
    &[Action::V3dShowLayersManager],
];

fn glyph(action: Action) -> Option<&'static Icon> {
    match action {
        Action::V3dReload => Some(&icons::REFRESH),
        Action::V3dCopyToClipboard => Some(&icons::COPY),
        Action::V3dToggleRaytracing => Some(&icons::RAYS),
        Action::ZoomRedraw => Some(&icons::REDRAW),
        Action::V3dZoomInCenter => Some(&icons::PLUS),
        Action::V3dZoomOutCenter => Some(&icons::MIXED),
        Action::ZoomFit => Some(&icons::ZOOM_FIT),
        Action::V3dRotateXcw => Some(&icons::ROTATE_X_CW),
        Action::V3dRotateXccw => Some(&icons::ROTATE_X_CCW),
        Action::V3dRotateYcw => Some(&icons::ROTATE_Y_CW),
        Action::V3dRotateYccw => Some(&icons::ROTATE_Y_CCW),
        Action::V3dRotateZcw => Some(&icons::ROTATE_Z_CW),
        Action::V3dRotateZccw => Some(&icons::ROTATE_Z_CCW),
        Action::V3dFlip => Some(&icons::FLIP),
        Action::V3dMoveLeft => Some(&icons::MOVE_LEFT),
        Action::V3dMoveRight => Some(&icons::MOVE_RIGHT),
        Action::V3dMoveUp => Some(&icons::MOVE_UP),
        Action::V3dMoveDown => Some(&icons::MOVE_DOWN),
        Action::V3dToggleOrtho => Some(&icons::PACKAGE),
        _ => Some(&icons::LAYERS),
    }
}

pub fn row_of(s: &State) -> Option<El> {
    (s.ui.view == View::Board3d && s.engine.as_ref().is_some_and(|engine| engine.design().board.is_some())).then(|| view_strip::row_of(s, "viewer3d-tools", ToolbarEditor::Viewer3d, glyph))
}
