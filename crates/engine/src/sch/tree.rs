// Port of KiCad 10.0.8 eeschema/sch_rtree.h (EE_RTREE insert, remove, iteration and Overlapping) and the steps of
// eeschema/sch_io/kicad_sexpr/sch_io_kicad_sexpr_parser.cpp (ParseSchematic), eeschema/eeschema_helpers.cpp
// (LoadSchematic), eeschema/sch_sheet_path.cpp (UpdateAllScreenReferences) and eeschema/sch_plotter.cpp that insert or
// re-insert screen items.

use std::borrow::{Borrow, Cow};
use std::collections::HashMap;

use crate::geom::box2::Box2I;
use crate::geom::rtree::RTree;
use crate::sch::common::EdaText;
use crate::sch::field::FieldId;
use crate::sch::screen::SchItem;
use crate::sch::symbol::Symbol;

use crate::sch::plot::{PlotContext, SchPlotOpts};
use crate::sch::bbox::{SCH_SYMBOL_T, item_bbox, kicad_type, load_pen_width, text_bbox};

const FULL_MIN: [i32; 3] = [i32::MIN; 3];
const FULL_MAX: [i32; 3] = [i32::MAX; 3];

#[derive(Clone)]
struct SymbolState {
    unit: i32,
    reference: String,
}

pub struct ScreenTree {
    tree: RTree<usize, i32, 3>,
    symbols: HashMap<usize, SymbolState>,
}

fn rect(item: &SchItem, bbox: &Box2I) -> ([i32; 3], [i32; 3]) {
    let kind = kicad_type(item);
    ([kind, bbox.x(), bbox.y()], [kind, bbox.right(), bbox.bottom()])
}

fn with_state(symbol: &Symbol, state: &SymbolState, instances: bool) -> Symbol {
    let mut fields = symbol.fields.clone();
    if let Some(field) = fields.iter_mut().find(|field| field.id == FieldId::Reference) {
        field.text.text = state.reference.clone();
    }
    Symbol {
        lib_id: symbol.lib_id.clone(),
        lib_name: symbol.lib_name.clone(),
        position: symbol.position,
        transform: symbol.transform,
        unit: state.unit,
        body_style: symbol.body_style,
        excluded_from_sim: symbol.excluded_from_sim,
        excluded_from_bom: symbol.excluded_from_bom,
        excluded_from_board: symbol.excluded_from_board,
        excluded_from_pos_files: symbol.excluded_from_pos_files,
        dnp: symbol.dnp,
        fields_autoplaced: symbol.fields_autoplaced,
        uuid: symbol.uuid,
        fields,
        pins: symbol.pins.clone(),
        instances: if instances { symbol.instances.clone() } else { Vec::new() },
        prefix: symbol.prefix.clone(),
        pin_name_offset: symbol.pin_name_offset,
    }
}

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

fn names_font(item: &SchItem) -> bool {
    match item {
        SchItem::Text(text) => !text.text.font.is_empty(),
        SchItem::TextBox(text_box) => !text_box.text.font.is_empty(),
        SchItem::Label(label) => !label.text.font.is_empty() || label.fields.iter().any(|field| !field.text.font.is_empty()),
        SchItem::Symbol(symbol) => symbol.fields.iter().any(|field| !field.text.font.is_empty()),
        SchItem::Sheet(sheet) => sheet.fields.iter().any(|field| !field.text.font.is_empty()) || sheet.pins.iter().any(|pin| !pin.text.font.is_empty()),
        SchItem::Table(table) => table.cells.iter().any(|cell| !cell.text.font.is_empty()),
        _ => false,
    }
}

fn as_parsed(item: &SchItem) -> Option<SchItem> {
    if !names_font(item) {
        return None;
    }
    let mut parsed = item.clone();
    let mut names_font = false;
    for text in texts_mut(&mut parsed) {
        names_font |= !text.font.is_empty();
        text.font.clear();
    }
    names_font.then_some(parsed)
}

pub fn plotted_symbol(symbol: &Symbol, ctx: &PlotContext) -> Symbol {
    let mut symbol = symbol.clone();
    symbol.unit = ctx.symbol_unit(&symbol);
    symbol
}

impl ScreenTree {
    fn insert(&mut self, index: usize, item: &SchItem, linked: bool, ctx: &PlotContext) {
        self.insert_bbox(index, item, item_bbox(item, linked, ctx), ctx);
    }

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

    fn remove(&mut self, index: usize) {
        self.tree.remove(FULL_MIN, FULL_MAX, index);
    }

    fn remove_and_close_gap(&mut self, removed: usize) {
        let close = |index: usize| if index > removed { index - 1 } else { index };
        self.remove(removed);
        self.tree.renumber(close);
        self.symbols = std::mem::take(&mut self.symbols).into_iter().map(|(index, state)| (close(index), state)).collect();
    }

    fn of_type(&self, kind: i32) -> Vec<usize> {
        let mut out = Vec::new();
        self.tree.search([kind, i32::MIN, i32::MIN], [kind, i32::MAX, i32::MAX], |index| {
            out.push(index);
            true
        });
        out
    }

    fn update_local_lib_symbol_links(&mut self, items: &[Cow<SchItem>], fonts_resolved: bool, ctx: &PlotContext) {
        for index in self.of_type(SCH_SYMBOL_T) {
            let item = items[index].as_ref();
            let parsed = if fonts_resolved { None } else { as_parsed(item) };
            let SchItem::Symbol(symbol) = parsed.as_ref().unwrap_or(item) else { continue };
            self.remove(index);
            self.insert_symbol(index, symbol, true, false, ctx);
        }
    }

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

    fn update_all_screen_references(&mut self, items: &[impl Borrow<SchItem>], sheet: &PlotContext, current: usize) {
        for index in self.tree.items() {
            let SchItem::Symbol(symbol) = items[index].borrow() else { continue };
            let state = SymbolState { unit: sheet.symbol_unit(symbol), reference: sheet.symbol_ref(symbol, false) };
            self.symbols.insert(index, state);
            self.remove(index);
            self.insert_symbol(index, symbol, true, sheet.sheet_index == current, sheet);
        }
    }

    pub fn at_load(ctx: &PlotContext) -> ScreenTree {
        let opts = SchPlotOpts { variant: String::new(), ..ctx.opts.clone() };
        let ctx = &PlotContext { opts: &opts, ..*ctx };
        let screen = ctx.screen();
        let screen_index = ctx.sheet().screen;
        let mut loading: Vec<Cow<SchItem>> = screen
            .items
            .iter()
            .enumerate()
            .map(|(index, item)| match ctx.parsed_symbols.get(&(screen_index, index)) {
                Some(symbol) => Cow::Owned(SchItem::Symbol(symbol.clone())),
                None => Cow::Borrowed(item),
            })
            .collect();
        let mut stored: Vec<&SchItem> = screen.items.iter().collect();
        for (index, sheet) in screen.removed_sheets.iter().rev() {
            loading.insert(*index, Cow::Borrowed(sheet));
            stored.insert(*index, sheet);
        }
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
                tree.update_all_screen_references(&stored, &ctx.with_sheet(sheet), 0);
            }
        }
        for &(removed, _) in &screen.removed_sheets {
            tree.remove_and_close_gap(removed);
        }
        tree
    }

    pub fn at_plot(ctx: &PlotContext) -> ScreenTree {
        let screen = ctx.screen();
        let screen_index = ctx.sheet().screen;
        let mut tree = ScreenTree::at_load(ctx);
        for sheet_list in ctx.earlier_sheet_lists {
            for &sheet in sheet_list {
                if ctx.schematic.hierarchy[sheet].screen == screen_index {
                    tree.update_all_screen_references(&screen.items, &ctx.with_sheet(sheet), sheet);
                }
            }
            if ctx.schematic.hierarchy[0].screen == screen_index {
                tree.update_all_screen_references(&screen.items, &ctx.with_sheet(0), 0);
            }
        }
        for sheet in ctx.plot_sheets() {
            if ctx.schematic.hierarchy[sheet].screen == screen_index {
                tree.update_all_screen_references(&screen.items, &ctx.with_sheet(sheet), sheet);
            }
            if sheet == ctx.sheet_index {
                break;
            }
        }
        tree
    }

    pub fn items(&self) -> Vec<usize> {
        self.tree.items()
    }

    pub fn into_rtree(self) -> RTree<usize, i32, 3> {
        self.tree
    }

    pub fn overlapping(&self, kind: i32, bbox: &Box2I) -> Vec<usize> {
        let mut out = Vec::new();
        self.tree.search([kind, bbox.x(), bbox.y()], [kind, bbox.right(), bbox.bottom()], |index| {
            out.push(index);
            true
        });
        out
    }
}
