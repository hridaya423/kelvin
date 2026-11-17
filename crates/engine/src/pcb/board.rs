// Port of KiCad 10.0.8 pcbnew/board.h, pcbnew/board_design_settings.cpp, pcbnew/pcb_plot_params.cpp, pcbnew/board_stackup_manager/board_stackup.cpp, common/page_info.cpp and common/title_block.cpp (the fields the board file holds).

use std::collections::BTreeMap;

use crate::geom::V2;

use super::embedded::EmbeddedFiles;
use super::footprint::Footprint;
use super::group::{Generator, Group};
use super::item::Drawing;
use super::layer::{LayerType, Lset, PcbLayerId, *};
use super::target::Point;
use super::track::Track;
use super::units::mm_to_iu;
use super::zone::Zone;

pub const SEXPR_BOARD_FILE_VERSION: i32 = 20260206;
pub const MAJOR_MINOR_VERSION: &str = "10.0";

#[derive(Debug, Clone)]
pub struct Board {
    pub file_format_version_at_load: i32,
    pub generator: String,
    pub legacy_teardrops: bool,
    pub page: PageInfo,
    pub title_block: TitleBlock,
    pub layers: Vec<LayerDescr>,
    pub enabled_layers: Lset,
    pub copper_layer_count: i32,
    pub design: DesignSettings,
    pub plot_params: PlotParams,
    pub properties: BTreeMap<String, String>,
    pub variants: Vec<BoardVariant>,
    pub nets: Vec<String>,
    pub footprints: Vec<Footprint>,
    pub drawings: Vec<Drawing>,
    pub points: Vec<Point>,
    pub tracks: Vec<Track>,
    pub zones: Vec<Zone>,
    pub groups: Vec<Group>,
    pub generators: Vec<Generator>,
    pub embedded_fonts: bool,
    pub embedded_files: EmbeddedFiles,
}

impl Default for Board {
    fn default() -> Board {
        let layers = (0..PCB_LAYER_ID_COUNT)
            .map(|id| {
                let layer = PcbLayerId(id);
                let layer_type = if layer.is_copper() {
                    LayerType::Signal
                } else if id >= USER_1.0 && id & 1 == 1 {
                    LayerType::Aux
                } else {
                    LayerType::Undefined
                };
                LayerDescr { name: layer.name(), user_name: String::new(), layer_type, visible: true }
            })
            .collect();
        Board {
            file_format_version_at_load: SEXPR_BOARD_FILE_VERSION,
            generator: String::new(),
            legacy_teardrops: false,
            page: PageInfo::default(),
            title_block: TitleBlock::default(),
            layers,
            enabled_layers: Lset::all_cu_mask(2).or(Lset::of(&[
                F_SILKS, B_SILKS, F_MASK, B_MASK, F_PASTE, B_PASTE, EDGE_CUTS, MARGIN, F_CRTYD, B_CRTYD, F_FAB, B_FAB,
            ])),
            copper_layer_count: 2,
            design: DesignSettings::default(),
            plot_params: PlotParams::default(),
            properties: BTreeMap::new(),
            variants: Vec::new(),
            nets: vec![String::new()],
            footprints: Vec::new(),
            drawings: Vec::new(),
            points: Vec::new(),
            tracks: Vec::new(),
            zones: Vec::new(),
            groups: Vec::new(),
            generators: Vec::new(),
            embedded_fonts: false,
            embedded_files: EmbeddedFiles::default(),
        }
    }
}

impl Board {
    pub fn is_layer_enabled(&self, layer: PcbLayerId) -> bool {
        self.enabled_layers.contains(layer)
    }

    /// `BOARD_DESIGN_SETTINGS::SetEnabledLayers`.
    pub fn set_enabled_layers(&mut self, mask: Lset) {
        let mut enabled = mask;
        for layer in [B_CU, F_CU, B_CRTYD, F_CRTYD, EDGE_CUTS, MARGIN] {
            enabled.set(layer);
        }
        self.enabled_layers = enabled;
        self.copper_layer_count = mask.copper_only().count() as i32;
    }

    pub fn layer_name(&self, layer: PcbLayerId) -> String {
        if self.is_layer_enabled(layer) {
            let descr = &self.layers[layer.0 as usize];
            if !descr.user_name.is_empty() {
                return descr.user_name.clone();
            }
        }
        layer.name()
    }

    pub fn layer_type(&self, layer: PcbLayerId) -> LayerType {
        if self.is_layer_enabled(layer) {
            return self.layers[layer.0 as usize].layer_type;
        }
        if layer.0 >= USER_1.0 && !layer.is_copper() {
            LayerType::Aux
        } else if layer.is_copper() {
            LayerType::Signal
        } else {
            LayerType::Undefined
        }
    }

    pub fn net_name(&self, code: i32) -> &str {
        usize::try_from(code).ok().and_then(|c| self.nets.get(c)).map(String::as_str).unwrap_or("")
    }

    /// `NETINFO_LIST::FindNet( name )` followed by `AppendNet` for a new name.
    pub fn find_or_add_net(&mut self, name: &str) -> i32 {
        if let Some(code) = self.nets.iter().position(|n| n == name) {
            return code as i32;
        }
        self.nets.push(name.to_string());
        self.nets.len() as i32 - 1
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayerDescr {
    pub name: String,
    pub user_name: String,
    pub layer_type: LayerType,
    pub visible: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageSizeType {
    A5,
    A4,
    A3,
    A2,
    A1,
    A0,
    A,
    B,
    C,
    D,
    E,
    Gerber,
    User,
    UsLetter,
    UsLegal,
    UsLedger,
}

const PAGE_SIZE_TYPES: [(PageSizeType, &str, f64, f64); 16] = [
    (PageSizeType::A5, "A5", 210.0 * 1000.0 / 25.4, 148.0 * 1000.0 / 25.4),
    (PageSizeType::A4, "A4", 297.0 * 1000.0 / 25.4, 210.0 * 1000.0 / 25.4),
    (PageSizeType::A3, "A3", 420.0 * 1000.0 / 25.4, 297.0 * 1000.0 / 25.4),
    (PageSizeType::A2, "A2", 594.0 * 1000.0 / 25.4, 420.0 * 1000.0 / 25.4),
    (PageSizeType::A1, "A1", 841.0 * 1000.0 / 25.4, 594.0 * 1000.0 / 25.4),
    (PageSizeType::A0, "A0", 1189.0 * 1000.0 / 25.4, 841.0 * 1000.0 / 25.4),
    (PageSizeType::A, "A", 11000.0, 8500.0),
    (PageSizeType::B, "B", 17000.0, 11000.0),
    (PageSizeType::C, "C", 22000.0, 17000.0),
    (PageSizeType::D, "D", 34000.0, 22000.0),
    (PageSizeType::E, "E", 44000.0, 34000.0),
    (PageSizeType::Gerber, "GERBER", 32000.0, 32000.0),
    (PageSizeType::User, "User", 17000.0, 11000.0),
    (PageSizeType::UsLetter, "USLetter", 11000.0, 8500.0),
    (PageSizeType::UsLegal, "USLegal", 14000.0, 8500.0),
    (PageSizeType::UsLedger, "USLedger", 17000.0, 11000.0),
];

#[derive(Debug, Clone, PartialEq)]
pub struct PageInfo {
    pub page_type: PageSizeType,
    pub width_mils: f64,
    pub height_mils: f64,
    pub portrait: bool,
}

impl Default for PageInfo {
    fn default() -> PageInfo {
        PageInfo::of_type(PageSizeType::A4)
    }
}

impl PageInfo {
    pub fn of_type(page_type: PageSizeType) -> PageInfo {
        let (_, _, w, h) = PAGE_SIZE_TYPES.iter().find(|p| p.0 == page_type).copied().expect("every type is listed");
        PageInfo { page_type, width_mils: w, height_mils: h, portrait: h > w }
    }

    /// `PAGE_INFO::SetType`: the enum name, ignoring case.
    pub fn from_name(name: &str) -> Option<PageInfo> {
        PAGE_SIZE_TYPES.iter().find(|p| p.1.eq_ignore_ascii_case(name)).map(|p| PageInfo::of_type(p.0))
    }

    pub fn type_name(&self) -> &'static str {
        PAGE_SIZE_TYPES.iter().find(|p| p.0 == self.page_type).expect("every type is listed").1
    }

    fn update_portrait(&mut self) {
        self.portrait = self.height_mils > self.width_mils;
    }

    pub fn set_width_mils(&mut self, width: f64) {
        if self.width_mils != width {
            self.width_mils = width.max(10.0);
            self.page_type = PageSizeType::User;
            self.update_portrait();
        }
    }

    pub fn set_height_mils(&mut self, height: f64) {
        if self.height_mils != height {
            self.height_mils = height.max(10.0);
            self.page_type = PageSizeType::User;
            self.update_portrait();
        }
    }

    pub fn set_portrait(&mut self, portrait: bool) {
        if self.portrait != portrait {
            std::mem::swap(&mut self.width_mils, &mut self.height_mils);
            self.portrait = portrait;
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TitleBlock {
    pub title: String,
    pub date: String,
    pub revision: String,
    pub company: String,
    pub comments: [String; 9],
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoardVariant {
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DesignSettings {
    pub board_thickness: i32,
    pub has_stackup: bool,
    pub stackup: Stackup,
    pub solder_mask_expansion: i32,
    pub solder_mask_min_width: i32,
    pub solder_paste_margin: i32,
    pub solder_paste_margin_ratio: f64,
    pub allow_soldermask_bridges_in_fps: bool,
    pub tent_vias_front: bool,
    pub tent_vias_back: bool,
    pub cover_vias_front: bool,
    pub cover_vias_back: bool,
    pub plug_vias_front: bool,
    pub plug_vias_back: bool,
    pub cap_vias: bool,
    pub fill_vias: bool,
    pub zone_layer_properties: BTreeMap<PcbLayerId, ZoneLayerProperties>,
    pub aux_origin: V2,
    pub grid_origin: V2,
}

impl Default for DesignSettings {
    fn default() -> DesignSettings {
        DesignSettings {
            board_thickness: mm_to_iu(1.6),
            has_stackup: false,
            stackup: Stackup::default(),
            solder_mask_expansion: 0,
            solder_mask_min_width: 0,
            solder_paste_margin: 0,
            solder_paste_margin_ratio: 0.0,
            allow_soldermask_bridges_in_fps: false,
            tent_vias_front: true,
            tent_vias_back: true,
            cover_vias_front: false,
            cover_vias_back: false,
            plug_vias_front: false,
            plug_vias_back: false,
            cap_vias: false,
            fill_vias: false,
            zone_layer_properties: BTreeMap::new(),
            aux_origin: V2::default(),
            grid_origin: V2::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ZoneLayerProperties {
    pub hatching_offset: Option<V2>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stackup {
    pub items: Vec<StackupItem>,
    pub finish_type: String,
    pub has_dielectric_constrains: bool,
    pub edge_connector_constraints: i32,
    pub edge_plating: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StackupItemType {
    Copper,
    Dielectric,
    SolderPaste,
    SolderMask,
    Silkscreen,
}

pub const NOT_SPECIFIED_PRM: &str = "Not specified";

pub fn is_prm_specified(value: &str) -> bool {
    !value.is_empty() && value != NOT_SPECIFIED_PRM
}

#[derive(Debug, Clone, PartialEq)]
pub struct StackupItem {
    pub item_type: StackupItemType,
    pub layer: PcbLayerId,
    pub dielectric_layer_id: i32,
    pub type_name: String,
    pub sublayers: Vec<DielectricPrms>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DielectricPrms {
    pub material: String,
    pub thickness: i32,
    pub thickness_locked: bool,
    pub epsilon_r: f64,
    pub loss_tangent: f64,
    pub color: String,
}

impl Default for DielectricPrms {
    fn default() -> DielectricPrms {
        DielectricPrms {
            material: String::new(),
            thickness: 0,
            thickness_locked: false,
            epsilon_r: 1.0,
            loss_tangent: 0.0,
            color: String::new(),
        }
    }
}

impl StackupItem {
    pub fn new(item_type: StackupItemType) -> StackupItem {
        let mut prms = DielectricPrms::default();
        let type_name = match item_type {
            StackupItemType::Copper => {
                prms.thickness = mm_to_iu(0.035);
                "copper"
            }
            StackupItemType::Dielectric => {
                prms.color = NOT_SPECIFIED_PRM.into();
                prms.material = "FR4".into();
                prms.loss_tangent = 0.02;
                prms.epsilon_r = 4.5;
                "core"
            }
            StackupItemType::SolderPaste => "solderpaste",
            StackupItemType::SolderMask => {
                prms.color = NOT_SPECIFIED_PRM.into();
                prms.material = NOT_SPECIFIED_PRM.into();
                prms.thickness = mm_to_iu(0.01);
                prms.epsilon_r = 3.3;
                "soldermask"
            }
            StackupItemType::Silkscreen => {
                prms.color = NOT_SPECIFIED_PRM.into();
                prms.material = NOT_SPECIFIED_PRM.into();
                prms.epsilon_r = 1.0;
                "silkscreen"
            }
        };
        StackupItem {
            item_type,
            layer: UNDEFINED_LAYER,
            dielectric_layer_id: 1,
            type_name: type_name.into(),
            sublayers: vec![prms],
        }
    }

    pub fn has_epsilon_r_value(&self) -> bool {
        matches!(self.item_type, StackupItemType::Dielectric | StackupItemType::SolderMask)
    }

    pub fn has_loss_tangent_value(&self) -> bool {
        self.has_epsilon_r_value()
    }

    pub fn is_material_editable(&self) -> bool {
        matches!(self.item_type, StackupItemType::Dielectric | StackupItemType::SolderMask | StackupItemType::Silkscreen)
    }

    pub fn is_color_editable(&self) -> bool {
        self.is_material_editable()
    }

    pub fn is_thickness_editable(&self) -> bool {
        matches!(self.item_type, StackupItemType::Copper | StackupItemType::Dielectric | StackupItemType::SolderMask)
    }

    pub fn has_material_value(&self, sublayer: usize) -> bool {
        self.is_material_editable() && is_prm_specified(&self.sublayers[sublayer].material)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlotParams {
    pub layer_selection: Lset,
    pub plot_on_all_layers: Lset,
    pub gerber_disable_apert_macros: bool,
    pub use_gerber_protel_extensions: bool,
    pub use_gerber_x2_format: bool,
    pub include_gerber_netlist_info: bool,
    pub create_gerber_job_file: bool,
    pub gerber_precision: i32,
    pub dashed_line_dash_ratio: f64,
    pub dashed_line_gap_ratio: f64,
    pub svg_precision: i32,
    pub plot_drawing_sheet: bool,
    pub use_aux_origin: bool,
    pub pdf_front_fp_property_popups: bool,
    pub pdf_back_fp_property_popups: bool,
    pub pdf_metadata: bool,
    pub pdf_single: bool,
    pub dxf_polygon_mode: bool,
    pub dxf_units_inch: bool,
    pub dxf_use_pcbnew_font: bool,
    pub negative: bool,
    pub a4_output: bool,
    pub black_and_white: bool,
    pub sketch_pads_on_fab_layers: bool,
    pub plot_pad_numbers: bool,
    pub hide_dnp_fps_on_fab_layers: bool,
    pub sketch_dnp_fps_on_fab_layers: bool,
    pub crossout_dnp_fps_on_fab_layers: bool,
    pub subtract_mask_from_silk: bool,
    pub format: i32,
    pub mirror: bool,
    pub drill_marks: i32,
    pub scale_selection: i32,
    pub output_directory: String,
    pub legacy_plot_via_on_mask_layer: Option<bool>,
}

impl Default for PlotParams {
    fn default() -> PlotParams {
        PlotParams {
            layer_selection: Lset::of(&[F_SILKS, B_SILKS, F_MASK, B_MASK, F_PASTE, B_PASTE, EDGE_CUTS]).or(Lset::all_cu()),
            plot_on_all_layers: Lset::EMPTY,
            gerber_disable_apert_macros: false,
            use_gerber_protel_extensions: false,
            use_gerber_x2_format: true,
            include_gerber_netlist_info: true,
            create_gerber_job_file: true,
            gerber_precision: 6,
            dashed_line_dash_ratio: 12.0,
            dashed_line_gap_ratio: 3.0,
            svg_precision: 4,
            plot_drawing_sheet: false,
            use_aux_origin: false,
            pdf_front_fp_property_popups: true,
            pdf_back_fp_property_popups: true,
            pdf_metadata: true,
            pdf_single: false,
            dxf_polygon_mode: true,
            dxf_units_inch: true,
            dxf_use_pcbnew_font: true,
            negative: false,
            a4_output: false,
            black_and_white: true,
            sketch_pads_on_fab_layers: false,
            plot_pad_numbers: false,
            hide_dnp_fps_on_fab_layers: false,
            sketch_dnp_fps_on_fab_layers: true,
            crossout_dnp_fps_on_fab_layers: true,
            subtract_mask_from_silk: false,
            format: 1,
            mirror: false,
            drill_marks: 1,
            scale_selection: 1,
            output_directory: String::new(),
            legacy_plot_via_on_mask_layer: None,
        }
    }
}
