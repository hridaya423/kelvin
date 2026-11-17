// Port of KiCad 10.0.8 eeschema/sch_screen.cpp (SCH_SCREEN::Append of an SCH_MARKER), eeschema/sch_rtree.h (EE_TYPE)
// and common/marker_base.cpp (GetBoundingBoxMarker).

use crate::geom::V2;
use crate::geom::rtree::{Cursor, RTree};

use super::item::Marker;

pub const SCH_MARKER_T: i32 = 66;
pub const SCH_LINE_T: i32 = 71;
pub const SCH_LABEL_T: i32 = 75;
pub const SCH_GLOBAL_LABEL_T: i32 = 76;
pub const SCH_HIER_LABEL_T: i32 = 77;
pub const SCH_DIRECTIVE_LABEL_T: i32 = 79;
pub const SCH_SYMBOL_T: i32 = 80;
pub const SCH_SHEET_T: i32 = 83;

/// `schIUScale.mmToIU( 0.15 )`, the scale of `MarkerShapeCorners`, whose bounding box is 13 by 13.
const MARKER_SIZE: i32 = 13 * 1500;

/// The R-tree of every screen with the ERC markers appended so far. A tree's data below the screen's item count are
/// item indices; the others are markers, numbered from the item count.
pub struct Screens {
    trees: Vec<RTree<usize, i32, 3>>,
    item_counts: Vec<usize>,
    pub markers: Vec<Marker>,
}

impl Screens {
    pub fn new(trees: Vec<RTree<usize, i32, 3>>, item_counts: Vec<usize>) -> Screens {
        Screens { trees, item_counts, markers: Vec::new() }
    }

    /// `SCH_SCREEN::Append( new SCH_MARKER( aItem, aPosition ) )`.
    pub fn add(&mut self, marker: Marker) {
        let screen = marker.screen;
        let id = self.item_counts[screen] + self.markers.len();
        let p = marker.position;
        self.trees[screen].insert([SCH_MARKER_T, p.x, p.y], [SCH_MARKER_T, p.x + MARKER_SIZE, p.y + MARKER_SIZE], id);
        self.markers.push(marker);
    }

    /// `Items().OfType( aType ).begin()` on a screen.
    pub fn of_type(&self, screen: usize, kind: i32) -> Cursor<i32, 3> {
        self.trees[screen].cursor([kind, i32::MIN, i32::MIN], [kind, i32::MAX, i32::MAX])
    }

    /// `Items().begin()` on a screen.
    pub fn all(&self, screen: usize) -> Cursor<i32, 3> {
        self.trees[screen].cursor([i32::MIN; 3], [i32::MAX; 3])
    }

    /// The item index at the cursor, or `None` at the end. A marker gives `Some( None )`.
    pub fn current(&self, screen: usize, cursor: &Cursor<i32, 3>) -> Option<Option<usize>> {
        let data = self.trees[screen].current(cursor)?;
        Some((data < self.item_counts[screen]).then_some(data))
    }

    pub fn advance(&self, screen: usize, cursor: &mut Cursor<i32, 3>) {
        self.trees[screen].advance(cursor);
    }

    /// The item indices of `Items().OfType( aType )` on a screen as they are now.
    pub fn items_of_type(&self, screen: usize, kind: i32) -> Vec<usize> {
        self.collect(screen, self.of_type(screen, kind))
    }

    /// The item indices of `Items()` on a screen as they are now, without the markers.
    pub fn items(&self, screen: usize) -> Vec<usize> {
        self.collect(screen, self.all(screen))
    }

    /// The item indices of `Items().Overlapping( aType, aPoint )` on a screen as they are now.
    pub fn overlapping(&self, screen: usize, kind: i32, point: V2) -> Vec<usize> {
        self.collect(screen, self.trees[screen].cursor([kind, point.x, point.y], [kind, point.x, point.y]))
    }

    fn collect(&self, screen: usize, mut cursor: Cursor<i32, 3>) -> Vec<usize> {
        let mut out = Vec::new();
        while let Some(item) = self.current(screen, &cursor) {
            out.extend(item);
            self.advance(screen, &mut cursor);
        }
        out
    }

    /// The markers in the order of each screen's `Items().OfType( SCH_MARKER_T )`, screen by screen.
    pub fn into_markers(mut self) -> Vec<Marker> {
        let mut order = Vec::with_capacity(self.markers.len());
        for screen in 0..self.trees.len() {
            let mut cursor = self.of_type(screen, SCH_MARKER_T);
            while let Some(data) = self.trees[screen].current(&cursor) {
                order.push(data - self.item_counts[screen]);
                self.advance(screen, &mut cursor);
            }
        }
        let mut slots: Vec<Option<Marker>> = self.markers.drain(..).map(Some).collect();
        order.into_iter().map(|m| slots[m].take().expect("each marker is in one tree")).collect()
    }
}
