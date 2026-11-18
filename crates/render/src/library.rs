// Port of KiCad 10.0.8 eeschema/widgets/symbol_preview_widget.cpp and pcbnew/widgets/footprint_preview_widget.cpp: the
// scene of one library symbol and of one library footprint, with the camera that frames it.

use std::path::PathBuf;

use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::connectivity::build_connectivity;
use kelvin_engine::pcb::footprint::Footprint;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::project::drawing_sheet::DrawingSheet;
use kelvin_engine::sch::hierarchy::{LoadedScreen, Schematic, TopLevel};
use kelvin_engine::sch::lib_symbol::LibItem;
use kelvin_engine::sch::screen::{SchItem, Screen};
use kelvin_engine::sch::symbol::{Symbol, SymbolPin};
use kelvin_engine::sch::LibSymbol;

use crate::pcb::{BoardScene, Inputs, ViewOptions};
use crate::sch::{build_sheet_scene, Connectivity, SchRenderSettings, SchematicSettings, SheetContext};
use crate::{Camera, Scene};

pub struct Preview {
    pub scene: Scene,
    pub camera: Camera,
}

/// The symbol at the origin with the fields of the library symbol, as `SCH_SYMBOL( const LIB_SYMBOL&, ... )` copies
/// them, without a drawing sheet. `None` when the unit and body style draw nothing.
pub fn symbol_preview(lib: &LibSymbol, unit: i32, body_style: i32, size: (u32, u32), margin_px: f64) -> Option<Preview> {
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
    let mut context = SheetContext::new(&schematic, 0, &[]);
    context.drawing_sheet = DrawingSheet::empty_sheet();
    let schematic_settings = SchematicSettings::default();
    let connectivity = Connectivity::defaults(&schematic_settings);
    let mut settings = SchRenderSettings::editor(&schematic_settings);
    settings.show_page_limits = false;
    let first = build_sheet_scene(&context, &settings, &schematic_settings, &connectivity);
    let (min, max) = first.bounds?;
    let camera = Camera::fit(min, max, size, margin_px);
    settings.world_per_pixel = 1.0 / camera.pixels_per_nm;
    let scene = build_sheet_scene(&context, &settings, &schematic_settings, &connectivity).scene;
    Some(Preview { scene, camera })
}

/// The footprint alone on an empty board, every layer shown. `None` when it draws nothing.
pub fn footprint_preview(footprint: &Footprint, size: (u32, u32), margin_px: f64) -> Option<Preview> {
    let mut board = Board::default();
    board.footprints.push(footprint.clone());
    let connectivity = build_connectivity(&mut board);
    let inputs = Inputs::from_connectivity(&board, &connectivity);
    let first = BoardScene::build(&board, &inputs, ViewOptions::default(), 1e-4);
    let (min, max) = first.bounds()?;
    let camera = Camera::fit(min, max, size, margin_px);
    let scene = BoardScene::build(&board, &inputs, ViewOptions::default(), camera.pixels_per_nm).scene;
    Some(Preview { scene, camera })
}
