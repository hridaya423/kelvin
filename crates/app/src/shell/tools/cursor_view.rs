// Port of KiCad 10.0.8 common/gal/opengl/opengl_gal.cpp (OPENGL_GAL::blitCursor) and common/gal/graphics_abstraction_layer.cpp (GAL::getCursorColor), include/gal/graphics_abstraction_layer.h (IsCursorEnabled): the crosshairs at the snapped pointer, small, full-window or at 45 degrees; shown while a tool runs or when Always Show Crosshairs is on, and dimmed by half when only that setting shows them.

use rune::{El, LineCap, Shape, canvas};

use super::{pointer_snapped, screen};
use crate::shell::{State, View};

const SMALL_CROSS_SIZE: f32 = 80.0;
const FULLSCREEN_CROSS: i32 = 1;
const FULLSCREEN_DIAGONAL: i32 = 2;

fn settings(s: &State) -> Option<(i32, bool)> {
    let cursor = match s.ui.view {
        View::Board | View::Footprint => &s.ui.pcbnew.base.window.inner.cursor,
        View::Schematic | View::Symbol => &s.ui.eeschema.base.window.inner.cursor,
        _ => return None,
    };
    Some((cursor.cross_hair_mode, cursor.always_show_cursor))
}

pub fn mode(s: &State) -> Option<i32> {
    settings(s).map(|(mode, _)| mode)
}

pub fn always_shown(s: &State) -> bool {
    settings(s).is_some_and(|(_, always)| always)
}

pub fn set_mode(s: &mut State, mode: i32) {
    match s.ui.view {
        View::Board | View::Footprint => s.ui.pcbnew.base.window.inner.cursor.cross_hair_mode = mode,
        View::Schematic | View::Symbol => s.ui.eeschema.base.window.inner.cursor.cross_hair_mode = mode,
        _ => {}
    }
}

pub fn toggle_always(s: &mut State) {
    match s.ui.view {
        View::Board | View::Footprint => s.ui.pcbnew.base.window.inner.cursor.always_show_cursor ^= true,
        View::Schematic | View::Symbol => s.ui.eeschema.base.window.inner.cursor.always_show_cursor ^= true,
        _ => {}
    }
}

pub fn visible(s: &State) -> bool {
    settings(s).is_some_and(|(_, always)| always || s.tools.active.is_some())
}

pub fn view(s: &State) -> Option<El> {
    let (mode, _) = settings(s)?;
    if !visible(s) {
        return None;
    }
    let tool_runs = s.tools.active.is_some();
    let viewport = s.canvases[super::editor(s).canvas()].viewport();
    s.ui.pointer?;
    let p = screen(s, pointer_snapped(s)?);
    let ink = s.theme.c.ink;
    let color = if tool_runs { ink } else { ink.alpha(0.5) };
    let line = |shape: Shape, a: [f32; 2], b: [f32; 2]| shape.line(a, b, 1.0, LineCap::Butt, color);
    let (w, h) = (viewport[0] as f32, viewport[1] as f32);
    let shape = match mode {
        FULLSCREEN_DIAGONAL => {
            let rising = line(Shape::new(), [0.0, p[1] - p[0]], [w, p[1] + w - p[0]]);
            line(rising, [0.0, p[1] + p[0]], [w, p[1] + p[0] - w])
        }
        FULLSCREEN_CROSS => line(line(Shape::new(), [p[0], 0.0], [p[0], h]), [0.0, p[1]], [w, p[1]]),
        _ => {
            let half = SMALL_CROSS_SIZE / 2.0;
            line(line(Shape::new(), [p[0], p[1] - half], [p[0], p[1] + half]), [p[0] - half, p[1]], [p[0] + half, p[1]])
        }
    };
    Some(canvas(shape).key("cursor").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)))
}
