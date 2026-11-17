// Port of KiCad 10.0.8 the run-time caches of pcbnew/board.h that pcbnew/pcbexpr_functions.cpp fills
// (m_IntersectsCourtyardCache, m_IntersectsAreaCache, m_EnclosedByAreaCache and their result caches), and
// pcbnew/footprint_courtyard_index.cpp.

use std::collections::HashMap;

use crate::geom::box2::Box2I;
use crate::geom::rtree::RTree;

use super::super::layer::{PcbLayerId, B_CU, F_CU};
use super::item::ItemId;
use super::ExprBoard;

/// `ITEM_SELECTOR_LAYER_CACHE_KEY`: the item, the selector argument, the layer and the constraint.
pub type ResultKey = (ItemId, String, PcbLayerId, i32);

/// Which courtyard function a courtyard cache serves.
#[derive(Debug, Clone, Copy)]
pub enum CourtyardSide {
    Any = 0,
    Front = 1,
    Back = 2,
}

/// The function caches of `BOARD`. They ignore the `HOLE_PROXY` flag, so a result computed for an item leaks into
/// its hole-proxy evaluation, as in KiCad.
#[derive(Default)]
pub struct FunctionMemo {
    pub courtyard: [HashMap<(usize, ItemId), bool>; 3],
    pub courtyard_results: [HashMap<ResultKey, bool>; 3],
    pub area: HashMap<(ItemId, ItemId, PcbLayerId), bool>,
    pub area_results: HashMap<ResultKey, bool>,
    pub enclosed: HashMap<(ItemId, ItemId, PcbLayerId), bool>,
    pub enclosed_results: HashMap<ResultKey, bool>,
}

/// `FOOTPRINT_COURTYARD_INDEX`: the footprints with a courtyard, by the box of both courtyards.
pub fn courtyard_index(board: &ExprBoard) -> RTree<u32, i32> {
    let mut tree = RTree::new();
    for footprint in 0..board.board.footprints.len() {
        let mut bbox: Option<Box2I> = None;
        for side in [F_CU, B_CU] {
            let courtyard = board.courtyard(footprint, side);
            if courtyard.outline_count() == 0 {
                continue;
            }
            match &mut bbox {
                Some(bbox) => {
                    bbox.merge(&courtyard.bbox(0));
                }
                None => bbox = Some(courtyard.bbox(0)),
            }
        }
        if let Some(bbox) = bbox {
            tree.insert([bbox.left(), bbox.top()], [bbox.right(), bbox.bottom()], footprint as u32);
        }
    }
    tree
}

impl ExprBoard<'_> {
    /// `BOARD::IncrementTimeStamp`: drops the function caches.
    pub fn increment_time_stamp(&self) {
        *self.memo.borrow_mut() = FunctionMemo::default();
    }

    /// `FOOTPRINT_COURTYARD_INDEX::QueryOverlapping`: the footprints in the order of the index; `visitor` returns
    /// false to stop.
    pub fn query_courtyard_index(&self, bbox: &Box2I, mut visitor: impl FnMut(usize) -> bool) {
        let index = self.courtyard_index.get_or_init(|| courtyard_index(self));
        index.search([bbox.left(), bbox.top()], [bbox.right(), bbox.bottom()], |footprint| visitor(footprint as usize));
    }
}
