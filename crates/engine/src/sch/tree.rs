// Port of KiCad 10.0.8 eeschema/sch_rtree.h (EE_RTREE insert, remove, iteration and Overlapping) and the steps of
// eeschema/sch_io/kicad_sexpr/sch_io_kicad_sexpr_parser.cpp (ParseSchematic), eeschema/eeschema_helpers.cpp
// (LoadSchematic), eeschema/sch_sheet_path.cpp (UpdateAllScreenReferences) and eeschema/sch_plotter.cpp that insert or
// re-insert screen items.

use std::borrow::Cow;
use std::collections::HashMap;

use crate::geom::box2::Box2I;
use crate::geom::rtree::RTree;
use crate::sch::common::EdaText;
use crate::sch::field::FieldId;
use crate::sch::screen::{SchItem, Screen};
use crate::sch::symbol::Symbol;

use crate::sch::plot::{PlotContext, SchPlotOpts};
use crate::sch::bbox::{SCH_SYMBOL_T, item_bbox, kicad_type, load_pen_width, text_bbox};

const FULL_MIN: [i32; 3] = [i32::MIN; 3];
const FULL_MAX: [i32; 3] = [i32::MAX; 3];

/// The unit and reference field text that `UpdateAllScreenReferences` last gave a symbol.
#[derive(Clone)]
struct SymbolState {
    unit: i32,
    reference: String,
}

/// The items of a screen, by index, in the R-tree that `SCH_SCREEN::Items()` iterates.
pub struct ScreenTree {
    tree: RTree<usize, i32, 3>,
    symbols: HashMap<usize, SymbolState>,
}

fn rect(item: &SchItem, bbox: &Box2I) -> ([i32; 3], [i32; 3]) {
    let kind = kicad_type(item);
    ([kind, bbox.x(), bbox.y()], [kind, bbox.right(), bbox.bottom()])
}

/// A symbol with the unit and reference text of `state`. Without `instances`, its reference resolves to that text,
/// as it does for a sheet path that no instance names.
fn with_state(symbol: &Symbol, state: &SymbolState, instances: bool) -> Symbol {
    let mut symbol = symbol.clone();
    symbol.unit = state.unit;
    if let Some(field) = symbol.fields.iter_mut().find(|field| field.id == FieldId::Reference) {
        field.text.text = state.reference.clone();
    }
    if !instances {
        symbol.instances.clear();
    }
    symbol
}

/// The texts of `item` and of the children that its `RunOnChildren` visits.
fn texts_mut(item: &mut SchItem) -> Vec<&mut EdaText> {
    match item {
        SchItem::Text(text) => vec![&mut text.text],
        SchItem::TextBox(text_box) => vec![&mut text_box.text],
        SchItem::Label(label) => std::iter::once(&mut label.text).chain(label.fields.iter_mut().map(|field| &mut field.text)).collect(),
        SchItem::Symbol(symbol) => symbol.fields.iter_mut().map(|field| &mut field.text).collect(),
        SchItem::Sheet(sheet) => {
            let fields = sheet.fields.iter_mut().map(|field| &mut field.text);
            fields.chain(sheet.pins.iter_mut().map(|pin| &mut pin.text)).collect()
        }
        SchItem::Table(table) => table.cells.iter_mut().map(|cell| &mut cell.text).collect(),
        _ => Vec::new(),
    }
}

/// The item as the parser appends it: `parseEDA_TEXT` leaves a font name unresolved, so the texts measure with the
/// default font until `FixupEmbeddedData`. `None` when no text of the item or of its children names a font.
fn as_parsed(item: &SchItem) -> Option<SchItem> {
    let mut parsed = item.clone();
    let mut names_font = false;
    for text in texts_mut(&mut parsed) {
        names_font |= !text.font.is_empty();
        text.font.clear();
    }
    names_font.then_some(parsed)
}

/// The symbol as `SCH_SCREEN::Plot` sees it on the plotted sheet: the unit of that sheet's instance.
pub fn plotted_symbol(symbol: &Symbol, ctx: &PlotContext) -> Symbol {
    let mut symbol = symbol.clone();
    symbol.unit = ctx.symbol_unit(&symbol);
    symbol
}

impl ScreenTree {
    /// `EE_RTREE::insert`: the bounding box, inflated by the pen width.
    fn insert(&mut self, index: usize, item: &SchItem, linked: bool, ctx: &PlotContext) {
        self.insert_bbox(index, item, item_bbox(item, linked, ctx), ctx);
    }

    /// `EE_RTREE::insert` while the parser loads the screen. A text resolves its variables on the placeholder sheet of
    /// `CreateDefaultScreens`, and `EDA_TEXT::GetTextBox` keeps that box until the plot clears the caches.
    fn insert_parsed(&mut self, index: usize, item: &SchItem, linked: bool, ctx: &PlotContext) {
        let bbox = match item {
            SchItem::Text(text) => text_bbox(&text.text, &ctx.text_shown_text_while_loading(&text.text.text), ctx, &ctx.settings.font_metrics),
            _ => item_bbox(item, linked, ctx),
        };
        self.insert_bbox(index, item, bbox, ctx);
    }

    fn insert_bbox(&mut self, index: usize, item: &SchItem, mut bbox: Box2I, ctx: &PlotContext) {
        let pen = load_pen_width(item, ctx);
        bbox.inflate(pen, pen);
        let (min, max) = rect(item, &bbox);
        self.tree.insert(min, max, index);
    }

    fn insert_symbol(&mut self, index: usize, symbol: &Symbol, linked: bool, instances: bool, ctx: &PlotContext) {
        let state = self.symbols[&index].clone();
        self.insert(index, &SchItem::Symbol(with_state(symbol, &state, instances)), linked, ctx);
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

    /// `SCH_SCREEN::UpdateLocalLibSymbolLinks`: every symbol is removed and inserted with its library symbol. Before
    /// `FixupEmbeddedData`, the fields still measure with the default font.
    fn update_local_lib_symbol_links(&mut self, items: &[Cow<SchItem>], fonts_resolved: bool, ctx: &PlotContext) {
        for index in self.of_type(SCH_SYMBOL_T) {
            let item = items[index].as_ref();
            let parsed = if fonts_resolved { None } else { as_parsed(item) };
            let SchItem::Symbol(symbol) = parsed.as_ref().unwrap_or(item) else { continue };
            self.remove(index);
            self.insert_symbol(index, symbol, true, false, ctx);
        }
    }

    /// `SCH_SCREEN::FixupEmbeddedData`: the fonts resolve, and each item whose text or child text names a font is
    /// updated, in iteration order.
    fn fixup_embedded_data(&mut self, items: &[Cow<SchItem>], ctx: &PlotContext) {
        let resolved: Vec<usize> = self.tree.items().into_iter().filter(|&index| as_parsed(&items[index]).is_some()).collect();
        for index in resolved {
            self.remove(index);
            match items[index].as_ref() {
                SchItem::Symbol(symbol) => self.insert_symbol(index, symbol, true, false, ctx),
                item => self.insert_parsed(index, item, true, ctx),
            }
        }
    }

    /// `SCH_SHEET_PATH::UpdateAllScreenReferences` for the sheet of `sheet`, while the sheet `current` is the current
    /// sheet: each symbol takes that sheet's reference and unit and is re-inserted, in iteration order. The body box
    /// comes from the symbol's own library symbol. The reference field resolves on the current sheet, where a symbol of
    /// another sheet has no instance and shows its field text.
    fn update_all_screen_references(&mut self, screen: &Screen, sheet: &PlotContext, current: usize) {
        for index in self.tree.items() {
            let SchItem::Symbol(symbol) = &screen.items[index] else { continue };
            let state = SymbolState { unit: sheet.symbol_unit(symbol), reference: sheet.symbol_ref(symbol, false) };
            self.symbols.insert(index, state);
            self.remove(index);
            self.insert_symbol(index, symbol, true, sheet.sheet_index == current, sheet);
        }
    }

    /// The tree of the screen of `ctx` when `LoadSchematic` returns: the parser appends the items in file order, links
    /// the library symbols and resolves the fonts (the legacy reader, which leaves the version 0, does neither);
    /// `LoadSchematic` links them again and updates the references of every sheet while the root is the current sheet.
    /// The job selects its variant after the load, so these steps measure the default variant's texts. Up to the second
    /// link, each symbol has the fields that the parser read: `LoadSchematic` changes them afterwards, without a
    /// re-insert, for the legacy instance data, legacy power symbols and the simulation model migration.
    pub fn at_load(ctx: &PlotContext) -> ScreenTree {
        let opts = SchPlotOpts { variant: String::new(), ..ctx.opts.clone() };
        let ctx = &PlotContext { opts: &opts, ..*ctx };
        let screen = ctx.screen();
        let screen_index = ctx.sheet().screen;
        let loading: Vec<Cow<SchItem>> = screen
            .items
            .iter()
            .enumerate()
            .map(|(index, item)| match ctx.parsed_symbols.get(&(screen_index, index)) {
                Some(symbol) => Cow::Owned(SchItem::Symbol(symbol.clone())),
                None => Cow::Borrowed(item),
            })
            .collect();
        let mut tree = ScreenTree { tree: RTree::new(), symbols: HashMap::new() };
        for (index, item) in loading.iter().enumerate() {
            let item = item.as_ref();
            let parsed = as_parsed(item);
            match parsed.as_ref().unwrap_or(item) {
                SchItem::Symbol(symbol) => {
                    let reference = symbol.fields.iter().find(|field| field.id == FieldId::Reference).map(|field| field.text.text.clone());
                    tree.symbols.insert(index, SymbolState { unit: symbol.unit, reference: reference.unwrap_or_default() });
                    tree.insert_symbol(index, symbol, false, false, ctx);
                }
                parsed_item => tree.insert_parsed(index, parsed_item, false, ctx),
            }
        }
        if screen.version != 0 {
            tree.update_local_lib_symbol_links(&loading, false, ctx);
            tree.fixup_embedded_data(&loading, ctx);
        }
        tree.update_local_lib_symbol_links(&loading, true, ctx);
        for sheet in 0..ctx.schematic.hierarchy.len() {
            if ctx.schematic.hierarchy[sheet].screen == screen_index {
                tree.update_all_screen_references(screen, &ctx.with_sheet(sheet), 0);
            }
        }
        tree
    }

    /// The tree of the screen of `ctx` when `SCH_PLOTTER` plots the sheet of `ctx`: the tree at load; each earlier plot
    /// of the same loaded schematic updates the references of every sheet it plots, and `restoreEnvironment` those of
    /// the root; then this plot updates the references of each sheet it plots, up to this one.
    pub fn at_plot(ctx: &PlotContext) -> ScreenTree {
        let screen = ctx.screen();
        let screen_index = ctx.sheet().screen;
        let mut tree = ScreenTree::at_load(ctx);
        for sheet_list in ctx.earlier_sheet_lists {
            for &sheet in sheet_list {
                if ctx.schematic.hierarchy[sheet].screen == screen_index {
                    tree.update_all_screen_references(screen, &ctx.with_sheet(sheet), sheet);
                }
            }
            if ctx.schematic.hierarchy[0].screen == screen_index {
                tree.update_all_screen_references(screen, &ctx.with_sheet(0), 0);
            }
        }
        for sheet in ctx.plot_sheets() {
            if ctx.schematic.hierarchy[sheet].screen == screen_index {
                tree.update_all_screen_references(screen, &ctx.with_sheet(sheet), sheet);
            }
            if sheet == ctx.sheet_index {
                break;
            }
        }
        tree
    }

    /// The item indices in iteration order.
    pub fn items(&self) -> Vec<usize> {
        self.tree.items()
    }

    /// The R-tree itself, whose data are the item indices.
    pub fn into_rtree(self) -> RTree<usize, i32, 3> {
        self.tree
    }

    /// `EE_RTREE::Overlapping( aType, aRect )`.
    pub fn overlapping(&self, kind: i32, bbox: &Box2I) -> Vec<usize> {
        let mut out = Vec::new();
        self.tree.search([kind, bbox.x(), bbox.y()], [kind, bbox.right(), bbox.bottom()], |index| {
            out.push(index);
            true
        });
        out
    }
}
