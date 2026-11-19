// Port of KiCad 10.0.8 eeschema/widgets/symbol_preview_widget.cpp and pcbnew/widgets/footprint_preview_widget.cpp: the
// scene of one library symbol and of one library footprint, with the camera that frames it.

use std::collections::HashSet;
use std::path::PathBuf;

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::connectivity::build_connectivity;
use kelvin_engine::geom::box2::Box2I;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::footprint::Footprint;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::item_bbox::footprint_bbox;
use kelvin_engine::project::drawing_sheet::DrawingSheet;
use kelvin_engine::sch::hierarchy::{LoadedScreen, Schematic, TopLevel};
use kelvin_engine::sch::lib_symbol::LibItem;
use kelvin_engine::sch::screen::{SchItem, Screen};
use kelvin_engine::sch::symbol::{Symbol, SymbolPin};
use kelvin_engine::sch::LibSymbol;

use crate::pcb::{BoardScene, Inputs, ViewOptions};
use crate::sch::{build_sheet_scene, Connectivity, PartHandles, SchRenderSettings, SchematicSettings, SheetContext};
use crate::{Camera, Handle, Scene};

pub struct Preview {
    pub scene: Scene,
    pub camera: Camera,
}

/// The symbol at the origin with the fields of the library symbol, as `SCH_SYMBOL( const LIB_SYMBOL&, ... )` copies
/// them, without a drawing sheet, framed as `fitOnDrawArea` frames it. `None` when the unit and body style draw nothing.
pub fn symbol_preview(lib: &LibSymbol, unit: i32, body_style: i32, size: (u32, u32)) -> Option<Preview> {
    let mut camera = None;
    let drawn = symbol_scene(lib, unit, body_style, |_| {}, |min, max| {
        let mut fitted = Camera::fit(min, max, size, 0.0);
        fitted.pixels_per_nm /= 1.2;
        camera = Some(fitted);
        1.0 / fitted.pixels_per_nm
    })?;
    Some(Preview { scene: drawn.scene, camera: camera? })
}

/// The scene of the symbol editor's canvas and the box of its drawing, in schematic internal units.
pub struct SymbolScene {
    pub scene: Scene,
    pub min: V2,
    pub max: V2,
    /// The handles of each draw item and field, as `PartHandles` counts them, and those on the fill layers.
    pub parts: Vec<PartHandles>,
    pub backgrounds: HashSet<Handle>,
}

const EDITOR_FIT_PIXELS: f64 = 700.0;

/// The symbol at the origin as the symbol editor draws it: the preview's schematic, without a drawing sheet. `None` when
/// the unit and body style draw nothing.
pub fn symbol_editor_scene(lib: &LibSymbol, unit: i32, body_style: i32, style: impl FnOnce(&mut SchRenderSettings)) -> Option<SymbolScene> {
    symbol_scene(lib, unit, body_style, style, |min, max| f64::from((max.x - min.x).max(max.y - min.y)) / EDITOR_FIT_PIXELS)
}

/// Builds the scene twice: the first pass finds the box of the drawing, the second draws with the world size of a pixel
/// that `world_per_pixel` gives for the box.
fn symbol_scene(lib: &LibSymbol, unit: i32, body_style: i32, style: impl FnOnce(&mut SchRenderSettings), world_per_pixel: impl FnOnce(V2, V2) -> f64) -> Option<SymbolScene> {
    let schematic = symbol_schematic(lib, unit, body_style);
    let mut context = SheetContext::new(&schematic, 0, &[]);
    context.drawing_sheet = DrawingSheet::empty_sheet();
    let schematic_settings = SchematicSettings::default();
    let connectivity = Connectivity::defaults(&schematic_settings);
    let mut settings = SchRenderSettings::editor(&schematic_settings);
    style(&mut settings);
    settings.show_page_limits = false;
    settings.tag_parts = true;
    let first = build_sheet_scene(&context, &settings, &schematic_settings, &connectivity);
    let (min, max) = first.bounds?;
    settings.world_per_pixel = world_per_pixel(min, max);
    let built = build_sheet_scene(&context, &settings, &schematic_settings, &connectivity);
    Some(SymbolScene { scene: built.scene, min, max, parts: built.parts, backgrounds: built.backgrounds })
}

pub(crate) fn symbol_schematic(lib: &LibSymbol, unit: i32, body_style: i32) -> Schematic {
    let mut symbol = Symbol::new();
    symbol.lib_id = lib.lib_id.clone();
    symbol.unit = unit;
    symbol.body_style = body_style;
    symbol.fields = lib.fields.clone();
    symbol.pins = lib
        .items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| match item {
            LibItem::Pin(pin) => Some(SymbolPin { number: pin.number.clone(), alt: String::new(), uuid: Kiid::random(), base_name: pin.name.clone(), lib_pin: Some(index) }),
            _ => None,
        })
        .collect();
    let mut screen = Screen::new();
    screen.lib_symbols.insert(lib.lib_id.format(), lib.clone());
    screen.items.push(SchItem::Symbol(symbol));
    let uuid = screen.uuid;
    let mut schematic = Schematic {
        screens: vec![LoadedScreen { file: PathBuf::new(), screen }],
        top_levels: vec![TopLevel { screen: 0, uuid }],
        sheet_screens: vec![Vec::new()],
        hierarchy: Vec::new(),
        project_name: String::new(),
        embedded_fonts: false,
        embedded_files: Default::default(),
        errors: Vec::new(),
        variants: Default::default(),
    };
    schematic.refresh_hierarchy();
    schematic
}

/// The footprint alone on an empty board, every layer shown, framed as `fitToCurrentFootprint` frames it: the box
/// without texts unless the footprint holds only texts, at 70 percent of the view. `None` when the box is empty.
pub fn footprint_preview(footprint: &Footprint, size: (u32, u32)) -> Option<Preview> {
    let mut board = Board::default();
    board.footprints.push(footprint.clone());
    let connectivity = build_connectivity(&mut board);
    let inputs = Inputs::from_connectivity(&board, &connectivity);
    let bbox = footprint_bbox(&board, &board.footprints[0], text_only(footprint))?;
    let camera = fit(&bbox, size)?;
    let scene = BoardScene::build(&board, &inputs, ViewOptions::default(), camera.pixels_per_nm).scene;
    Some(Preview { scene, camera })
}

/// `FOOTPRINT::TextOnly`.
fn text_only(footprint: &Footprint) -> bool {
    footprint.drawings.iter().all(|drawing| {
        let layer = drawing.layer();
        (layer.0 >= 0 && footprint.private_layers.contains(layer)) || matches!(drawing, Drawing::Text(_))
    })
}

/// `VIEW::SetViewport` on the box, then the scale times 0.7.
fn fit(bbox: &Box2I, size: (u32, u32)) -> Option<Camera> {
    if bbox.width() <= 0 || bbox.height() <= 0 {
        return None;
    }
    let scale = (f64::from(size.0) / bbox.width() as f64).min(f64::from(size.1) / bbox.height() as f64);
    let centre = bbox.centre();
    Some(Camera { center: [f64::from(centre.x), f64::from(centre.y)], pixels_per_nm: scale * 0.7 })
}
