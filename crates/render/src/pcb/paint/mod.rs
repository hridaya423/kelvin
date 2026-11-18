// Port of KiCad 10.0.8 pcbnew/pcb_painter.cpp (PCB_PAINTER::Draw and its helpers) and the display options it reads.

pub mod gal;
mod barcode;
mod geometry;
mod pad;
mod shape;
mod text;
mod track;
mod zone;
pub(crate) mod dimension;
mod misc;

use std::collections::{HashMap, HashSet};

use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::board_connected_item::ItemRef;
use kelvin_engine::pcb::connectivity::ConnectivityData;
use kelvin_engine::pcb::footprint::Footprint;
use kelvin_engine::pcb::layer::{Lset, PcbLayerId};
use kelvin_engine::pcb::track::BoardTrack;

use super::color::{HighContrastMode, ItemClass, Paint};
use super::layers::{is_pcb_layer, Visibility};
use gal::{Gal, Prim};

pub use geometry::pcb_iu_per_mm;

/// `ZONE_DISPLAY_MODE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ZoneDisplayMode {
    #[default]
    ShowFilled,
    ShowZoneOutline,
    ShowFractureBorders,
    ShowTriangulation,
}

/// `TRACK_CLEARANCE_MODE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TrackClearanceMode {
    DoNotShow,
    ShowWhileRouting,
    #[default]
    ShowWithViaWhileRouting,
    ShowWithViaWhileRoutingOrDragging,
    ShowWithViaAlways,
}

/// The board editor's display options (`PCBNEW_SETTINGS::DISPLAY_OPTIONS`, `PCB_DISPLAY_OPTIONS`, the viewers' options).
#[derive(Clone, Debug, PartialEq)]
pub struct DisplayOptions {
    pub net_names: i32,
    pub pad_clearance: bool,
    pub track_clearance: TrackClearanceMode,
    pub pad_fill: bool,
    pub track_fill: bool,
    pub via_fill: bool,
    pub graphics_fill: bool,
    pub text_fill: bool,
    pub pad_numbers: bool,
    pub use_via_color_for_normal_th_padstacks: bool,
    pub zone_display: ZoneDisplayMode,
    pub show_page_limits: bool,
    pub printing: bool,
}

impl Default for DisplayOptions {
    fn default() -> DisplayOptions {
        DisplayOptions {
            net_names: 3,
            pad_clearance: true,
            track_clearance: TrackClearanceMode::default(),
            pad_fill: true,
            track_fill: true,
            via_fill: true,
            graphics_fill: true,
            text_fill: true,
            pad_numbers: true,
            use_via_color_for_normal_th_padstacks: false,
            zone_display: ZoneDisplayMode::ShowFilled,
            show_page_limits: true,
            printing: false,
        }
    }
}

/// Data that comes from connectivity and design rules, which the board file does not hold.
#[derive(Clone, Debug, Default)]
pub struct Inputs {
    /// Pads and vias whose copper on a layer is removed as unconnected (`IsConnectedOnLayer` false).
    pub unconnected: HashSet<(Kiid, PcbLayerId)>,
    /// `GetOwnClearance` per item and copper layer; items not listed use their local clearance.
    pub clearance: HashMap<(Kiid, PcbLayerId), i32>,
    /// `GetDisplayNetname` by net code; codes not listed use the file's net name.
    pub net_names: HashMap<i32, String>,
}

impl Inputs {
    /// The copper layers on which a pad or via does not flash (`FlashLayer` false), from the board's connectivity.
    pub fn from_connectivity(board: &Board, connectivity: &ConnectivityData) -> Inputs {
        let mut unconnected = HashSet::new();
        let copper = Lset::all_cu().cu_stack();
        let mut check = |item: ItemRef, uuid: Kiid| {
            for &layer in &copper {
                if !connectivity.flash_layer(board, item, layer) {
                    unconnected.insert((uuid, layer));
                }
            }
        };
        for (t, track) in board.tracks.iter().enumerate() {
            if let BoardTrack::Via(via) = track {
                check(ItemRef::Track(t as u32), via.uuid);
            }
        }
        for (f, fp) in board.footprints.iter().enumerate() {
            for (p, pad) in fp.pads.iter().enumerate() {
                check(ItemRef::Pad { footprint: f as u32, pad: p as u32 }, pad.uuid);
            }
        }
        Inputs { unconnected, ..Inputs::default() }
    }
}

/// Everything the painter reads besides the board.
#[derive(Clone, Debug)]
pub struct PaintState<'a> {
    pub board: &'a Board,
    pub inputs: &'a Inputs,
    pub display: &'a DisplayOptions,
    pub visibility: &'a Visibility,
    pub active_layer: i32,
    pub high_contrast: HighContrastMode,
    pub pixels_per_nm: f64,
    pub flipped: bool,
}

/// What a repaint of an item depends on beyond its own data.
pub mod deps {
    pub const ACTIVE_LAYER: u8 = 1;
    pub const VISIBILITY: u8 = 2;
    pub const ZOOM: u8 = 4;
}

/// `VIEW::m_scale`: GAL zoom with KiCad's default 91 DPI and 1 nm world units.
pub fn view_scale(pixels_per_nm: f64) -> f64 {
    pixels_per_nm / (91.0 * 1e-9 / 0.0254)
}

pub const LOD_HIDE: f64 = f64::MAX;
pub const LOD_SHOW: f64 = 0.0;

pub fn lod_scale_for_threshold(what: i64, threshold: i64) -> f64 {
    if what == 0 {
        return LOD_HIDE;
    }
    threshold as f64 / what as f64
}

pub struct Painter<'a> {
    pub st: &'a PaintState<'a>,
    pub gal: Gal,
    pub deps: u8,
    pub max_error: i32,
    pub hole_plating_thickness: i32,
    pub locked_shadow_margin: i32,
    pub class: ItemClass,
}

impl<'a> Painter<'a> {
    pub fn new(st: &'a PaintState<'a>) -> Painter<'a> {
        Painter {
            st,
            gal: Gal::new(),
            deps: 0,
            max_error: st.board.design.max_error,
            hole_plating_thickness: (0.020 * pcb_iu_per_mm()).round() as i32,
            locked_shadow_margin: ((0.1 * pcb_iu_per_mm()).round() as i32) * 4,
            class: ItemClass::Other,
        }
    }

    pub fn take(&mut self) -> (Vec<Prim>, u8) {
        let deps = std::mem::take(&mut self.deps);
        (std::mem::take(&mut self.gal.out), deps)
    }

    /// Selects the view layer, the colour (`GetColor( item, aLayer )`), and the item's LOD for the following calls.
    pub fn on(&mut self, layer: i32, color_layer: i32, lod: f64) {
        self.gal.layer = layer;
        self.gal.paint = Paint { layer: color_layer, class: self.class, inactive: false, opaque: false, faint: false };
        self.gal.lod = lod;
        self.gal.fade = 0.0;
    }

    /// Marks the following text of glyph height `height` as faint when it is shorter on screen than the Kelvin palette
    /// reads, and records the zoom at which that flips.
    pub fn fade_text(&mut self, height: i32) {
        let height = f64::from(height.abs());
        if height > 0.0 {
            self.gal.paint.faint = height * self.st.pixels_per_nm < super::kelvin::READABLE_TEXT_POINTS;
            self.gal.fade = view_scale(super::kelvin::READABLE_TEXT_POINTS / height);
        }
    }

    pub fn set_fill(&mut self, fill: bool, stroke: bool) {
        self.gal.fill = fill;
        self.gal.stroke = stroke;
    }

    pub fn high_contrast(&self) -> bool {
        self.st.high_contrast != HighContrastMode::Normal
    }

    pub fn is_layer_visible(&self, layer: i32) -> bool {
        self.st.visibility.is_layer_visible(layer)
    }

    pub fn visible_board_layers(&self) -> Lset {
        self.st.visibility.layers.and(self.st.board.enabled_layers)
    }

    pub fn net_name(&self, net: i32) -> String {
        if let Some(name) = self.st.inputs.net_names.get(&net) {
            return name.clone();
        }
        usize::try_from(net).ok().and_then(|n| self.st.board.nets.get(n)).cloned().unwrap_or_default()
    }

    /// `PCB_PAINTER::Draw`'s private-layer filter for footprint children.
    pub fn private_layer_hides(&self, footprint: Option<&Footprint>, layers: Lset, view_layer: i32) -> bool {
        let Some(fp) = footprint else { return false };
        if layers.count() > 1 {
            is_pcb_layer(view_layer) && fp.private_layers.contains(PcbLayerId(view_layer))
        } else if layers.count() == 1 {
            fp.private_layers.contains(layers.first())
        } else {
            false
        }
    }
}

pub use misc::{board_outline_loops, nest_loops, paint_item};

/// One drawable board item, as KiCad's VIEW holds them: footprint children are items of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ItemId {
    Track(usize),
    Drawing(usize),
    Zone(usize),
    Point(usize),
    Footprint(usize),
    FpPad(usize, usize),
    FpDrawing(usize, usize),
    FpField(usize, usize),
    FpZone(usize, usize),
    FpPoint(usize, usize),
    BoardOutline,
}

pub fn board_items(board: &Board) -> Vec<ItemId> {
    let mut items = Vec::new();
    items.extend((0..board.tracks.len()).map(ItemId::Track));
    items.extend((0..board.drawings.len()).map(ItemId::Drawing));
    items.extend((0..board.zones.len()).map(ItemId::Zone));
    items.extend((0..board.points.len()).map(ItemId::Point));
    for (f, fp) in board.footprints.iter().enumerate() {
        items.push(ItemId::Footprint(f));
        items.extend((0..fp.pads.len()).map(|i| ItemId::FpPad(f, i)));
        items.extend((0..fp.drawings.len()).map(|i| ItemId::FpDrawing(f, i)));
        items.extend((0..fp.fields.len()).map(|i| ItemId::FpField(f, i)));
        items.extend((0..fp.zones.len()).map(|i| ItemId::FpZone(f, i)));
        items.extend((0..fp.points.len()).map(|i| ItemId::FpPoint(f, i)));
    }
    items.push(ItemId::BoardOutline);
    items
}
