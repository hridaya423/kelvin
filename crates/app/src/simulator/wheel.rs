// Port of KiCad 10.0.8 common/plotting/mathplot.cpp (mpWindow::onMouseWheel and PerformMouseWheelAction: the wheel actions of the plot).

use rune::WheelEvent;

use super::plot::{self, Margins};
use super::sim;
use crate::shell::State;

const ZOOM_STEP: f64 = 1.1;
const PIXELS_PER_STEP: f64 = 40.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    None,
    PanLeftRight,
    PanRightLeft,
    PanUpDown,
    Zoom,
    ZoomHorizontally,
    ZoomVertically,
}

impl Action {
    fn from_setting(value: i32) -> Action {
        match value {
            1 => Action::PanLeftRight,
            2 => Action::PanRightLeft,
            3 => Action::PanUpDown,
            4 => Action::Zoom,
            5 => Action::ZoomHorizontally,
            6 => Action::ZoomVertically,
            _ => Action::None,
        }
    }
}

impl State {
    fn simulator_wheel_action(&self, e: &WheelEvent) -> (Action, f64) {
        let settings = &self.ui.eeschema;
        let horizontal = e.dx != 0.0 && e.dy == 0.0;
        let (setting, amount) = if horizontal {
            (settings.simulator_mouse_wheel_actions_horizontal, e.dx)
        } else if e.mods.ctrl || e.mods.cmd {
            (settings.simulator_mouse_wheel_actions_vertical_with_ctrl, e.dy)
        } else if e.mods.shift {
            (settings.simulator_mouse_wheel_actions_vertical_with_shift, e.dy)
        } else if e.mods.alt {
            (settings.simulator_mouse_wheel_actions_vertical_with_alt, e.dy)
        } else {
            (settings.simulator_mouse_wheel_actions_vertical_unmodified, e.dy)
        };
        let steps = if e.precise { f64::from(amount) / PIXELS_PER_STEP } else { f64::from(amount).signum() };
        (Action::from_setting(setting), steps)
    }

    pub fn simulator_plot_wheel(&mut self, e: &WheelEvent, w: f32, h: f32) {
        let (action, steps) = self.simulator_wheel_action(e);
        if action == Action::None || steps == 0.0 {
            return;
        }
        let simulator = sim(self);
        let Some(run) = simulator.run.as_ref() else { return };
        let look = simulator.shown_look();
        let (x_axis, y_axes) = plot::axes(run, look);
        let Margins { top, right, bottom, left } = look.margins;
        let (pw, ph) = (f64::from(w - left - right), f64::from(h - top - bottom));
        let at_x = (f64::from(e.x - left) / pw).clamp(0.0, 1.0);
        let at_y = (f64::from(h - bottom - e.y) / ph).clamp(0.0, 1.0);
        let y_locked = look.fixed.iter().any(Option::is_some);
        let factor = ZOOM_STEP.powf(steps);
        let pan = steps * PIXELS_PER_STEP;
        let before = simulator.look.zoom_view();
        let (mut view_x, mut view_y) = (simulator.look.view_x, simulator.look.view_y);
        let zoom_x = |view_x: &mut Option<(f64, f64)>| *view_x = Some(x_axis.zoomed(at_x, factor));
        let zoom_y = |view_y: &mut [Option<(f64, f64)>; 3]| {
            for (slot, axis) in y_axes.iter().enumerate() {
                view_y[slot] = axis.map(|axis| axis.zoomed(at_y, factor));
            }
        };
        match action {
            Action::Zoom => {
                zoom_x(&mut view_x);
                if !y_locked {
                    zoom_y(&mut view_y);
                }
            }
            Action::ZoomHorizontally => zoom_x(&mut view_x),
            Action::ZoomVertically if !y_locked => zoom_y(&mut view_y),
            Action::PanLeftRight => view_x = Some(x_axis.panned(-pan / pw)),
            Action::PanRightLeft => view_x = Some(x_axis.panned(pan / pw)),
            Action::PanUpDown if !y_locked => {
                for (slot, axis) in y_axes.iter().enumerate() {
                    view_y[slot] = axis.map(|axis| axis.panned(pan / ph));
                }
            }
            _ => return,
        }
        if matches!(action, Action::Zoom | Action::ZoomHorizontally | Action::ZoomVertically) {
            simulator.zoom_undo.push(before);
            simulator.zoom_redo.clear();
        }
        simulator.look.view_x = view_x;
        simulator.look.view_y = view_y;
    }

    pub fn simulator_plot_fit(&mut self) {
        let simulator = sim(self);
        simulator.zoom_undo.push(simulator.look.zoom_view());
        simulator.zoom_redo.clear();
        simulator.look.view_x = None;
        simulator.look.view_y = [None; 3];
    }

    pub fn simulator_plot_zoom(&mut self, horizontally: bool, vertically: bool, zoom_in: bool) {
        let simulator = sim(self);
        let Some(run) = simulator.run.as_ref() else { return };
        let look = simulator.shown_look();
        let y_locked = look.fixed.iter().any(Option::is_some);
        let vertically = vertically && !y_locked;
        if !horizontally && !vertically {
            return;
        }
        let (x_axis, y_axes) = plot::axes(run, look);
        let factor = if zoom_in { ZOOM_STEP } else { 1.0 / ZOOM_STEP };
        let before = simulator.look.zoom_view();
        if horizontally {
            simulator.look.view_x = Some(x_axis.zoomed(0.5, factor));
        }
        if vertically {
            for (slot, axis) in y_axes.iter().enumerate() {
                simulator.look.view_y[slot] = axis.map(|axis| axis.zoomed(0.5, factor));
            }
        }
        simulator.zoom_undo.push(before);
        simulator.zoom_redo.clear();
    }

    pub fn simulator_zoom_undo(&mut self) {
        let simulator = sim(self);
        let Some(previous) = simulator.zoom_undo.pop() else { return };
        simulator.zoom_redo.push(simulator.look.zoom_view());
        simulator.look.view_x = previous.view_x;
        simulator.look.view_y = previous.view_y;
    }

    pub fn simulator_zoom_redo(&mut self) {
        let simulator = sim(self);
        let Some(next) = simulator.zoom_redo.pop() else { return };
        simulator.zoom_undo.push(simulator.look.zoom_view());
        simulator.look.view_x = next.view_x;
        simulator.look.view_y = next.view_y;
    }
}
