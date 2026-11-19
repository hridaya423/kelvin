// Port of KiCad 10.0.8 pcbnew/pcb_io/pads/pads_layer_mapper.cpp.

use std::collections::BTreeMap;

use crate::pcb::layer::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadsLayerType {
    Unknown,
    CopperTop,
    CopperBottom,
    CopperInner,
    SilkscreenTop,
    SilkscreenBottom,
    SoldermaskTop,
    SoldermaskBottom,
    PasteTop,
    PasteBottom,
    AssemblyTop,
    AssemblyBottom,
    Documentation,
    BoardOutline,
    DrillDrawing,
}

pub const LAYER_PAD_STACK_TOP: i32 = -2;
pub const LAYER_PAD_STACK_BOTTOM: i32 = -1;
pub const LAYER_PAD_STACK_INNER: i32 = 0;
pub const LAYER_DRILL_DRAWING: i32 = 18;
pub const LAYER_DIMENSIONS: i32 = 19;
pub const LAYER_PLACEMENT_OUTLINE: i32 = 20;
pub const LAYER_ASSEMBLY_TOP: i32 = 21;
pub const LAYER_ASSEMBLY_BOTTOM: i32 = 22;
pub const LAYER_SOLDERMASK_TOP: i32 = 25;
pub const LAYER_SILKSCREEN_TOP: i32 = 26;
pub const LAYER_SILKSCREEN_BOTTOM: i32 = 27;
pub const LAYER_SOLDERMASK_BOTTOM: i32 = 28;
pub const LAYER_PASTE_TOP: i32 = 29;
pub const LAYER_PASTE_BOTTOM: i32 = 30;

pub struct PadsLayerMapper {
    copper_layer_count: i32,
    layer_name_map: BTreeMap<String, PadsLayerType>,
}

impl PadsLayerMapper {
    pub fn new() -> PadsLayerMapper {
        use PadsLayerType::*;
        let groups: [(PadsLayerType, &[&str]); 10] = [
            (SilkscreenTop, &["silkscreen top", "silk top", "sst", "top silk", "top overlay"]),
            (SilkscreenBottom, &["silkscreen bottom", "silk bottom", "ssb", "bottom silk", "bottom overlay"]),
            (SoldermaskTop, &["solder mask top", "soldermask top", "smt", "top mask", "top solder mask"]),
            (SoldermaskBottom, &["solder mask bottom", "soldermask bottom", "smb", "bottom mask", "bottom solder mask"]),
            (PasteTop, &["paste top", "paste mask top", "solder paste top", "top paste"]),
            (PasteBottom, &["paste bottom", "paste mask bottom", "solder paste bottom", "bottom paste"]),
            (AssemblyTop, &["assembly top", "top assembly", "assy top", "component outline top"]),
            (AssemblyBottom, &["assembly bottom", "bottom assembly", "assy bottom", "component outline bottom"]),
            (BoardOutline, &["board outline", "board", "outline", "board geometry"]),
            (Documentation, &["documentation", "doc"]),
        ];
        let mut layer_name_map = BTreeMap::new();
        for (layer_type, names) in groups {
            for name in names {
                layer_name_map.insert(name.to_string(), layer_type);
            }
        }
        PadsLayerMapper { copper_layer_count: 2, layer_name_map }
    }

    pub fn set_copper_layer_count(&mut self, layer_count: i32) {
        self.copper_layer_count = layer_count.max(1);
    }

    pub fn get_layer_type(&self, pads_layer: i32) -> PadsLayerType {
        use PadsLayerType::*;
        match pads_layer {
            LAYER_PAD_STACK_TOP => return CopperTop,
            LAYER_PAD_STACK_BOTTOM => return CopperBottom,
            LAYER_PAD_STACK_INNER => return CopperInner,
            1 => return CopperTop,
            _ => {}
        }
        if pads_layer == self.copper_layer_count && self.copper_layer_count > 1 {
            return CopperBottom;
        }
        if pads_layer > 1 && pads_layer < self.copper_layer_count {
            return CopperInner;
        }
        match pads_layer {
            LAYER_DRILL_DRAWING => DrillDrawing,
            LAYER_DIMENSIONS | LAYER_PLACEMENT_OUTLINE => Documentation,
            LAYER_ASSEMBLY_TOP => AssemblyTop,
            LAYER_ASSEMBLY_BOTTOM => AssemblyBottom,
            LAYER_SOLDERMASK_TOP => SoldermaskTop,
            LAYER_SILKSCREEN_TOP => SilkscreenTop,
            LAYER_SILKSCREEN_BOTTOM => SilkscreenBottom,
            LAYER_SOLDERMASK_BOTTOM => SoldermaskBottom,
            LAYER_PASTE_TOP => PasteTop,
            LAYER_PASTE_BOTTOM => PasteBottom,
            _ => Unknown,
        }
    }

    pub fn parse_layer_name(&self, layer_name: &str) -> PadsLayerType {
        let normalized: String = layer_name.chars().map(|c| c.to_ascii_lowercase()).collect();

        if let Some(layer_type) = self.layer_name_map.get(&normalized) {
            return *layer_type;
        }

        if normalized.contains("top") || normalized.contains("layer 1") || normalized == "1" {
            return PadsLayerType::CopperTop;
        }

        if normalized.contains("bottom") || normalized.contains("bot") {
            return PadsLayerType::CopperBottom;
        }

        if normalized.contains("inner") || normalized.contains("mid") || normalized.contains("internal") {
            return PadsLayerType::CopperInner;
        }

        PadsLayerType::Unknown
    }

    fn map_inner_copper_layer(&self, pads_layer: i32) -> PcbLayerId {
        let inner_index = (pads_layer - 2).clamp(0, 29);
        PcbLayerId(IN1_CU.0 + inner_index * 2)
    }

    pub fn get_auto_map_layer(&self, pads_layer: i32, layer_type: PadsLayerType) -> PcbLayerId {
        let layer_type = if layer_type == PadsLayerType::Unknown { self.get_layer_type(pads_layer) } else { layer_type };

        use PadsLayerType::*;
        match layer_type {
            CopperTop => F_CU,
            CopperBottom => B_CU,
            CopperInner => self.map_inner_copper_layer(pads_layer),
            SilkscreenTop => F_SILKS,
            SilkscreenBottom => B_SILKS,
            SoldermaskTop => F_MASK,
            SoldermaskBottom => B_MASK,
            PasteTop => F_PASTE,
            PasteBottom => B_PASTE,
            AssemblyTop => F_FAB,
            AssemblyBottom => B_FAB,
            BoardOutline => EDGE_CUTS,
            Documentation => CMTS_USER,
            DrillDrawing => DWGS_USER,
            Unknown => UNDEFINED_LAYER,
        }
    }
}
