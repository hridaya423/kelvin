// Port of KiCad 10.0.8 common/drawing_sheet/ds_data_item.cpp: GetStartPos, GetEndPos, MoveTo, MoveStartPointTo, MoveEndPointTo, and DS_DATA_MODEL::SetupDrawEnvironment for the editor's units.

use crate::drawing_sheet::PageInfo;
use crate::font::geometry::ki_round;
use crate::project::drawing_sheet::{CornerAnchor, DrawingSheet, DsItem, DsItemKind, Xy};

const MILS_TO_MM: f64 = 25.4 / 1000.0;

/// `DS_DATA_MODEL::m_WSunits2Iu` in the editor: one internal unit is one micrometre.
pub const WS_UNITS_TO_IU: f64 = 1000.0;

/// `m_LT_Corner` and `m_RB_Corner`: the page corners inside the margins, in millimetres.
#[derive(Debug, Clone, Copy)]
pub struct Corners {
    pub left_top: Xy,
    pub right_bottom: Xy,
}

impl Corners {
    pub fn new(sheet: &DrawingSheet, page: &PageInfo) -> Corners {
        Corners {
            left_top: Xy { x: sheet.left_margin, y: sheet.top_margin },
            right_bottom: Xy { x: page.width_mils * MILS_TO_MM - sheet.right_margin, y: page.height_mils * MILS_TO_MM - sheet.bottom_margin },
        }
    }

    /// The page position of a point that is given from a corner.
    fn on_page(self, anchor: CornerAnchor, from_corner: Xy) -> Xy {
        let (lt, rb) = (self.left_top, self.right_bottom);
        match anchor {
            CornerAnchor::RbCorner => Xy { x: rb.x - from_corner.x, y: rb.y - from_corner.y },
            CornerAnchor::RtCorner => Xy { x: rb.x - from_corner.x, y: lt.y + from_corner.y },
            CornerAnchor::LbCorner => Xy { x: lt.x + from_corner.x, y: rb.y - from_corner.y },
            CornerAnchor::LtCorner => Xy { x: lt.x + from_corner.x, y: lt.y + from_corner.y },
        }
    }

    /// The distances from a corner of a page position.
    fn from_corner(self, anchor: CornerAnchor, position: Xy) -> Xy {
        let (lt, rb) = (self.left_top, self.right_bottom);
        match anchor {
            CornerAnchor::RbCorner => Xy { x: rb.x - position.x, y: rb.y - position.y },
            CornerAnchor::RtCorner => Xy { x: rb.x - position.x, y: position.y - lt.y },
            CornerAnchor::LbCorner => Xy { x: position.x - lt.x, y: rb.y - position.y },
            CornerAnchor::LtCorner => Xy { x: position.x - lt.x, y: position.y - lt.y },
        }
    }
}

pub fn start_pos(item: &DsItem, index: i32, corners: Corners) -> Xy {
    let step = f64::from(index);
    let pos = Xy { x: item.pos.pos.x + item.increment.x * step, y: item.pos.pos.y + item.increment.y * step };
    corners.on_page(item.pos.anchor, pos)
}

pub fn end_pos(item: &DsItem, index: i32, corners: Corners) -> Xy {
    let step = f64::from(index);
    let pos = Xy { x: item.end.pos.x + item.increment.x * step, y: item.end.pos.y + item.increment.y * step };
    corners.on_page(item.end.anchor, pos)
}

/// `GetStartPosIU`: the start in micrometres.
pub fn start_pos_iu(item: &DsItem, index: i32, corners: Corners) -> (i32, i32) {
    let pos = start_pos(item, index, corners);
    (ki_round(pos.x * WS_UNITS_TO_IU), ki_round(pos.y * WS_UNITS_TO_IU))
}

pub fn move_start_point_to(item: &mut DsItem, position: Xy, corners: Corners) {
    item.pos.pos = corners.from_corner(item.pos.anchor, position);
}

/// Only a line and a rectangle have an end point.
pub fn move_end_point_to(item: &mut DsItem, position: Xy, corners: Corners) {
    let from_corner = corners.from_corner(item.end.anchor, position);
    if matches!(item.kind, DsItemKind::Segment | DsItemKind::Rect) {
        item.end.pos = from_corner;
    }
}

pub fn move_to(item: &mut DsItem, position: Xy, corners: Corners) {
    let start = start_pos(item, 0, corners);
    let end = end_pos(item, 0, corners);
    let end = Xy { x: position.x - start.x + end.x, y: position.y - start.y + end.y };
    move_start_point_to(item, position, corners);
    move_end_point_to(item, end, corners);
}

/// `MoveToIU`: the position in micrometres.
pub fn move_to_iu(item: &mut DsItem, position: (i32, i32), corners: Corners) {
    move_to(item, Xy { x: f64::from(position.0) / WS_UNITS_TO_IU, y: f64::from(position.1) / WS_UNITS_TO_IU }, corners);
}

/// A length as the properties panel stores it: a whole number of micrometres (`UNIT_BINDER::GetIntValue`, then `toMM`).
pub fn quantize(millimetres: f64) -> f64 {
    f64::from(ki_round(millimetres * WS_UNITS_TO_IU)) / WS_UNITS_TO_IU
}
