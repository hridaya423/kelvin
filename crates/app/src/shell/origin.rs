// Port of KiCad 10.0.8 common/origin_transforms.cpp and pcbnew/pcb_origin_transforms.cpp (ToDisplayAbs, ToDisplayRel), and PCB_BASE_FRAME::GetUserOrigin (pcbnew/pcb_base_frame.cpp): the origin and the axis directions that the board editor shows.

use kelvin_engine::geom::V2;

use super::{State, View};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OriginTransforms {
    pub origin: V2,
    pub invert_x: bool,
    pub invert_y: bool,
}

fn to_display_abs(value: f64, origin: i32, invert: bool) -> f64 {
    let shifted = value - f64::from(origin);
    if invert && shifted != 0.0 { -shifted } else { shifted }
}

fn to_display_rel(value: f64, invert: bool) -> f64 {
    if invert && value != 0.0 { -value } else { value }
}

impl OriginTransforms {
    pub const NONE: Self = Self { origin: V2::ZERO, invert_x: false, invert_y: false };

    pub fn from_display_abs(&self, display: [i64; 2]) -> [i64; 2] {
        let flip = |value: i64, invert: bool| if invert { -value } else { value };
        [flip(display[0], self.invert_x) + i64::from(self.origin.x), flip(display[1], self.invert_y) + i64::from(self.origin.y)]
    }

    pub fn from_display_rel(&self, display: [i64; 2]) -> [i64; 2] {
        [if self.invert_x { -display[0] } else { display[0] }, if self.invert_y { -display[1] } else { display[1] }]
    }

    pub fn to_display_abs(&self, internal: [f64; 2]) -> [f64; 2] {
        [to_display_abs(internal[0], self.origin.x, self.invert_x), to_display_abs(internal[1], self.origin.y, self.invert_y)]
    }

    pub fn to_display_rel(&self, internal: [f64; 2]) -> [f64; 2] {
        [to_display_rel(internal[0], self.invert_x), to_display_rel(internal[1], self.invert_y)]
    }
}

impl State {
    pub fn display_origin_transforms(&self) -> OriginTransforms {
        match self.ui.view {
            View::Board => self.board_origin_transforms(),
            View::Footprint => {
                let design = self.footprint_editor.board.as_ref().map(|board| &board.design);
                let origin = match (self.ui.pcbnew.pcb_display_origin_mode, design) {
                    (1, Some(design)) => design.aux_origin,
                    (2, Some(design)) => design.grid_origin,
                    _ => V2::ZERO,
                };
                OriginTransforms { origin, invert_x: self.ui.footprint_editor.origin_invert_x_axis, invert_y: self.ui.footprint_editor.origin_invert_y_axis }
            }
            _ => OriginTransforms { origin: V2::ZERO, invert_x: false, invert_y: false },
        }
    }

    pub fn board_origin_transforms(&self) -> OriginTransforms {
        let settings = &self.ui.pcbnew;
        let design = self.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).map(|(_, board)| &board.design);
        let origin = match (settings.pcb_display_origin_mode, design) {
            (1, Some(design)) => design.aux_origin,
            (2, Some(design)) => design.grid_origin,
            _ => V2::ZERO,
        };
        OriginTransforms { origin, invert_x: settings.pcb_display_origin_invert_x_axis, invert_y: settings.pcb_display_origin_invert_y_axis }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_display_origin_shifts_and_the_inverted_axis_flips_the_absolute_and_relative_values() {
        let transforms = OriginTransforms { origin: V2::new(1000, 2000), invert_x: true, invert_y: false };
        assert_eq!(transforms.to_display_abs([1500.0, 2600.0]), [-500.0, 600.0]);
        assert_eq!(transforms.to_display_abs([1000.0, 2000.0]), [0.0, 0.0]);
        assert_eq!(transforms.to_display_rel([300.0, 400.0]), [-300.0, 400.0]);
    }

    #[test]
    fn the_footprint_editor_takes_the_axis_directions_of_its_own_settings_and_the_board_editor_those_of_the_pcb_settings() {
        let mut s = State::blank();
        s.ui.pcbnew.pcb_display_origin_invert_x_axis = true;
        s.ui.footprint_editor.origin_invert_y_axis = true;
        s.set_view(View::Board);
        assert_eq!((s.display_origin_transforms().invert_x, s.display_origin_transforms().invert_y), (true, false));
        s.set_view(View::Footprint);
        assert_eq!((s.display_origin_transforms().invert_x, s.display_origin_transforms().invert_y), (false, true));
        s.set_view(View::Schematic);
        assert_eq!((s.display_origin_transforms().invert_x, s.display_origin_transforms().invert_y), (false, false));
    }
}
