// Port of KiCad 10.0.8 eeschema/tools/symbol_editor_*.cpp for the tool loop on the symbol editor's canvas: the tools pick draw items of the open symbol;
// until the scene has draw items to pick, the selection tool finds none.

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;

use super::super::{State, SYMBOL};
use super::filter::Row;
use super::grid::Anchor;
use super::select::{Area, Modifiers, Picked};
use super::{Editor, Moving};

pub struct SymbolEditor;

impl Editor for SymbolEditor {
    fn canvas(&self) -> usize {
        SYMBOL
    }

    fn nm_per_iu(&self) -> f64 {
        100.0
    }

    fn filter_rows(&self) -> &'static [Row] {
        &[]
    }

    fn point(&self, _: &State, _: V2, _: f64, _: Modifiers) -> Picked {
        Picked::default()
    }

    fn area(&self, _: &State, _: &Area) -> Vec<Kiid> {
        Vec::new()
    }

    fn anchors(&self, _: &State, _: V2, _: V2, _: &dyn Fn(Kiid) -> bool) -> Vec<Anchor> {
        Vec::new()
    }

    fn grid_origin(&self, _: &State) -> V2 {
        V2::ZERO
    }

    fn mirror(&self, _: &State, p: V2) -> V2 {
        p
    }

    fn moving(&self, _: &State) -> Moving {
        Moving::default()
    }
}
