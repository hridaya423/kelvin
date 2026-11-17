// Port of KiCad 10.0.8 eeschema/sch_rtree.h (EE_RTREE insert, remove, iteration and Overlapping) and the steps of
// eeschema/sch_io/kicad_sexpr/sch_io_kicad_sexpr_parser.cpp (ParseSchematic) and eeschema/eeschema_helpers.cpp
// (LoadSchematic) that insert or re-insert screen items.

use crate::geom::box2::Box2I;
use crate::geom::rtree::RTree;
use crate::sch::screen::{SchItem, Screen};

use super::PlotContext;
use super::bbox::{item_bbox, kicad_type, load_pen_width};

const SCH_SYMBOL_T: i32 = 80;
const FULL_MIN: [i32; 3] = [i32::MIN; 3];
const FULL_MAX: [i32; 3] = [i32::MAX; 3];

/// The items of a screen, by index, in the R-tree that `SCH_SCREEN::Items()` iterates.
pub struct ScreenTree {
    tree: RTree<usize, i32, 3>,
}

fn rect(item: &SchItem, bbox: &Box2I) -> ([i32; 3], [i32; 3]) {
    let kind = kicad_type(item);
    ([kind, bbox.x(), bbox.y()], [kind, bbox.right(), bbox.bottom()])
}

impl ScreenTree {
    /// `EE_RTREE::insert`: the bounding box, inflated by the pen width.
    fn insert(&mut self, index: usize, item: &SchItem, linked: bool, ctx: &PlotContext) {
        let mut bbox = item_bbox(item, linked, ctx);
        let pen = load_pen_width(item, ctx);
        bbox.inflate(pen, pen);
        let (min, max) = rect(item, &bbox);
        self.tree.insert(min, max, index);
    }

    /// `EE_RTREE::remove`. The removal follows the one path to the item's leaf, so searching the whole tree gives the
    /// same tree as the search by bounding box.
    fn remove(&mut self, index: usize) {
        self.tree.remove(FULL_MIN, FULL_MAX, index);
    }

    fn of_type(&self, kind: i32) -> Vec<usize> {
        let mut out = Vec::new();
        self.tree.search([kind, i32::MIN, i32::MIN], [kind, i32::MAX, i32::MAX], |index| {
            out.push(index);
            true
        });
        out
    }

    /// `SCH_SCREEN::UpdateLocalLibSymbolLinks`: every symbol is removed and inserted with its library symbol.
    fn update_local_lib_symbol_links(&mut self, screen: &Screen, ctx: &PlotContext) {
        for index in self.of_type(SCH_SYMBOL_T) {
            self.remove(index);
            self.insert(index, &screen.items[index], true, ctx);
        }
    }

    /// The tree after the parser appends the items in file order and links the library symbols, and after
    /// `LoadSchematic` links them again.
    pub fn after_load(screen: &Screen, ctx: &PlotContext) -> ScreenTree {
        let mut tree = ScreenTree { tree: RTree::new() };
        for (index, item) in screen.items.iter().enumerate() {
            tree.insert(index, item, false, ctx);
        }
        tree.update_local_lib_symbol_links(screen, ctx);
        tree.update_local_lib_symbol_links(screen, ctx);
        tree
    }

    /// The item indices in iteration order.
    pub fn items(&self) -> Vec<usize> {
        self.tree.items()
    }

    /// `EE_RTREE::Overlapping( SCH_SYMBOL_T, aRect )`.
    pub fn overlapping_symbols(&self, bbox: &Box2I) -> Vec<usize> {
        let mut out = Vec::new();
        self.tree.search([SCH_SYMBOL_T, bbox.x(), bbox.y()], [SCH_SYMBOL_T, bbox.right(), bbox.bottom()], |index| {
            out.push(index);
            true
        });
        out
    }
}
