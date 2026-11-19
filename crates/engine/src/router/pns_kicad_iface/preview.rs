// Port of KiCad 10.0.8 pcbnew/router/pns_kicad_iface.cpp (PNS_KICAD_IFACE::DisplayItem, HideItem and EraseView) and of
// the part of pcbnew/router/router_preview_item.cpp that decides what a preview item draws (ROUTER_PREVIEW_ITEM::Update),
// as data for the view of the caller.

use crate::geom::shape::ErrorLoc;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::layer::PcbLayerId;
use crate::router::pns_item::{ItemRef, ARC_T, LINE_T, MK_VIOLATION, SEGMENT_T, SOLID_T, VIA_T};
use crate::router::pns_router::{RouterIface, PNS_HEAD_TRACE};

use super::KicadIface;

#[derive(Clone, Debug, PartialEq)]
pub enum PreviewShape {
    /// A track: its centre line and its width. A line of arcs holds the points of the arcs.
    Chain { points: Vec<V2>, width: i32 },
    /// A via: its largest annular ring, and its drill.
    Via { center: V2, diameter: i32, drill: i32 },
    /// A solid that the router marks, such as a pad that the head collides with: its outlines, closed.
    Solid { outlines: Vec<Vec<V2>> },
}

/// One `ROUTER_PREVIEW_ITEM`.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewItem {
    pub shape: PreviewShape,
    /// The board layer of the item (for a via, the layer that it starts on).
    pub layer: PcbLayerId,
    /// The clearance that the item shows around itself, from `ShowClearance`; 0 when it shows none.
    pub clearance: i32,
    /// `PNS_HEAD_TRACE`: the item is part of the head, which the router has not fixed.
    pub head: bool,
    /// `PNS_COLLISION`: the item has `MK_VIOLATION`. It draws in the collision colour, with its clearance.
    pub collision: bool,
}

/// What the router shows since the last `EraseView`: the preview items, and the board items that it hides (the items
/// that the move shoves away or replaces).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preview {
    pub items: Vec<PreviewItem>,
    pub hidden: Vec<Kiid>,
}

impl KicadIface<'_> {
    /// The preview as it is now.
    pub fn preview(&self) -> Preview {
        self.preview.borrow().clone()
    }

    pub(super) fn record_display(&self, item: ItemRef<'_>, clearance: i32, edit: bool, flags: i32) {
        if item.is_virtual() {
            return;
        }
        let kind = item.kind();
        let (shape, layer) = match kind {
            LINE_T => {
                let Some(line) = item.as_line().filter(|line| line.segment_count() > 0) else { return };
                (PreviewShape::Chain { points: line.line.cpoints().to_vec(), width: line.width() }, item.layer())
            }
            SEGMENT_T => (PreviewShape::Chain { points: vec![item.anchor(0), item.anchor(1)], width: item.width() }, item.layer()),
            ARC_T => {
                let Some(arc) = item.as_arc() else { return };
                let points = arc.arc.convert_to_polyline(self.rules.design().max_error, None).cpoints().to_vec();
                (PreviewShape::Chain { points, width: item.width() }, item.layer())
            }
            VIA_T => {
                let Some(via) = item.as_via() else { return };
                let diameter = via.unique_shape_layers().into_iter().map(|layer| via.diameter(layer)).max().unwrap_or(0);
                (PreviewShape::Via { center: via.pos, diameter, drill: via.drill }, item.layer())
            }
            SOLID_T => {
                let layer = item.layer();
                let Some(solid) = item.shape(layer) else { return };
                let mut polygon = ShapePolySet::new();
                solid.transform_to_polygon(&mut polygon, self.rules.design().max_error, ErrorLoc::Inside);
                let outlines: Vec<Vec<V2>> = (0..polygon.outline_count()).map(|i| polygon.coutline(i).cpoints().to_vec()).collect();
                if outlines.is_empty() {
                    return;
                }
                (PreviewShape::Solid { outlines }, layer)
            }
            _ => return,
        };
        let on_track = kind & (SEGMENT_T | ARC_T | LINE_T | VIA_T) != 0;
        self.preview.borrow_mut().items.push(PreviewItem {
            shape,
            layer: PcbLayerId(self.get_board_layer_from_pns_layer(layer).max(0)),
            clearance: if clearance >= 0 && on_track && !edit { clearance } else { 0 },
            head: flags & PNS_HEAD_TRACE != 0,
            collision: item.marker() & MK_VIOLATION != 0,
        });
    }

    pub(super) fn record_hide(&self, item: ItemRef<'_>) {
        let Some(parent) = item.parent() else { return };
        let mut preview = self.preview.borrow_mut();
        if !preview.hidden.contains(&parent.uuid) {
            preview.hidden.push(parent.uuid);
        }
    }

    pub(super) fn record_erase_view(&self) {
        *self.preview.borrow_mut() = Preview::default();
    }
}
