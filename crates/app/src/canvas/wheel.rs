// Port of KiCad 10.0.8 common/view/wx_view_controls.cpp (WX_VIEW_CONTROLS::onWheel): the wheel gestures of the canvas as the scroll settings of the preferences choose them.

use rune::WheelEvent;

pub const SHIFT: i32 = 306;
pub const ALT: i32 = 307;
pub const CONTROL: i32 = 308;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scroll {
    pub zoom_modifier: i32,
    pub pan_horizontal_modifier: i32,
    pub reverse_zoom: bool,
    pub reverse_pan_horizontal: bool,
    pub horizontal_pan: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    Zoom(f64),
    Pan(f64, f64),
}

impl Scroll {
    pub const MOUSE: Scroll = Scroll { zoom_modifier: 0, pan_horizontal_modifier: CONTROL, reverse_zoom: false, reverse_pan_horizontal: false, horizontal_pan: false };

    pub fn gestures(&self, e: &WheelEvent) -> Vec<Gesture> {
        let mut gestures = Vec::new();
        if e.dx != 0.0 && self.horizontal_pan {
            gestures.push(Gesture::Pan(f64::from(e.dx), 0.0));
        }
        if e.dy == 0.0 {
            return gestures;
        }
        let held = [(e.mods.shift, SHIFT), (e.mods.ctrl || e.mods.cmd, CONTROL), (e.mods.alt, ALT)];
        let modifiers = held.iter().filter(|(down, _)| *down).count();
        if modifiers > 1 {
            return gestures;
        }
        let modifier = held.iter().find(|(down, _)| *down).map_or(0, |(_, code)| *code);
        let dy = f64::from(e.dy);
        gestures.push(if modifier == self.zoom_modifier {
            Gesture::Zoom(if self.reverse_zoom { -dy } else { dy })
        } else if modifier == self.pan_horizontal_modifier {
            Gesture::Pan(if self.reverse_pan_horizontal { -dy } else { dy }, 0.0)
        } else {
            Gesture::Pan(0.0, dy)
        });
        gestures
    }
}

#[cfg(test)]
mod tests {
    use rune::Mods;

    use super::*;

    fn wheel(dy: f32, mods: Mods) -> WheelEvent {
        WheelEvent::new(0.0, dy).mods(mods)
    }

    #[test]
    fn the_modifiers_of_the_scroll_settings_pick_zoom_horizontal_pan_or_vertical_pan() {
        let mouse = Scroll { horizontal_pan: true, ..Scroll::MOUSE };
        assert_eq!(mouse.gestures(&wheel(10.0, Mods::default())), [Gesture::Zoom(10.0)]);
        assert_eq!(mouse.gestures(&wheel(10.0, Mods { ctrl: true, ..Mods::default() })), [Gesture::Pan(10.0, 0.0)]);
        assert_eq!(mouse.gestures(&wheel(10.0, Mods { shift: true, ..Mods::default() })), [Gesture::Pan(0.0, 10.0)]);
        assert!(mouse.gestures(&wheel(10.0, Mods { shift: true, ctrl: true, ..Mods::default() })).is_empty(), "two modifiers belong to the tools");
        let trackpad = Scroll { zoom_modifier: CONTROL, pan_horizontal_modifier: SHIFT, reverse_zoom: true, reverse_pan_horizontal: true, horizontal_pan: true };
        assert_eq!(trackpad.gestures(&wheel(10.0, Mods::default())), [Gesture::Pan(0.0, 10.0)]);
        assert_eq!(trackpad.gestures(&wheel(10.0, Mods { ctrl: true, ..Mods::default() })), [Gesture::Zoom(-10.0)]);
        assert_eq!(trackpad.gestures(&wheel(10.0, Mods { shift: true, ..Mods::default() })), [Gesture::Pan(-10.0, 0.0)]);
        assert_eq!(trackpad.gestures(&WheelEvent::new(7.0, 0.0)), [Gesture::Pan(7.0, 0.0)]);
        assert!(Scroll::MOUSE.gestures(&WheelEvent::new(7.0, 0.0)).is_empty(), "horizontal movement is ignored unless the setting is on");
    }
}
