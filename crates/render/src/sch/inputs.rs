// Port of KiCad 10.0.8 eeschema/sch_item.cpp (GetEffectiveNetClass), eeschema/sch_connection.cpp (IsBus) and the
// intersheet references and item flags (IsSelected, IsBrightened) that eeschema/sch_painter.cpp reads.

use std::collections::{HashMap, HashSet};

use kelvin_engine::geom::box2::Box2I;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::sch::common::LineStyle;
use kelvin_engine::sch::field::FieldId;
use kelvin_engine::settings::color4d::Color4d;

use super::markers::ErcMarker;
use super::settings::SchematicSettings;

/// The schematic values of a net class.
#[derive(Clone, Debug, PartialEq)]
pub struct NetStyle {
    pub color: Color4d,
    pub wire_width: i32,
    pub bus_width: i32,
    pub line_style: LineStyle,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ItemState {
    pub selected: bool,
    pub brightened: bool,
}

/// The net of a label, for the `NET_NAME`, `SHORT_NET_NAME` and `NET_CLASS` text variables.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct LabelNet {
    pub name: String,
    pub short_name: String,
    pub class: String,
}

/// What the connection graph and the simulator know. Without it every item takes the default net class, no text is
/// on a bus, intersheet references and net names are empty, and no operating point is shown.
#[derive(Clone, Debug)]
pub struct Connectivity {
    pub default_net: NetStyle,
    pub nets: HashMap<Kiid, NetStyle>,
    pub on_bus: HashSet<Kiid>,
    pub intersheet_refs: HashMap<Kiid, String>,
    pub label_nets: HashMap<Kiid, LabelNet>,
    /// `SCH_LINE::GetOperatingPoint` and `SCH_PIN::GetOperatingPoint` by line or pin.
    pub operating_points: HashMap<Kiid, String>,
    /// The ERC markers of the shown sheet.
    pub markers: Vec<ErcMarker>,
    pub states: HashMap<Kiid, ItemState>,
    /// The flags of single fields, by owner and field: KiCad brightens the reference and value of a highlighted power
    /// symbol, not the symbol.
    pub field_states: HashMap<(Kiid, FieldId), ItemState>,
    /// `SCH_GROUP::GetBoundingBox` by group. A group that has no box here draws no frame.
    pub group_boxes: HashMap<Kiid, Box2I>,
}

impl Connectivity {
    pub fn defaults(settings: &SchematicSettings) -> Connectivity {
        Connectivity {
            default_net: NetStyle {
                color: Color4d::UNSPECIFIED,
                wire_width: settings.default_wire_width,
                bus_width: settings.default_bus_width,
                line_style: LineStyle::Solid,
            },
            nets: HashMap::new(),
            on_bus: HashSet::new(),
            intersheet_refs: HashMap::new(),
            label_nets: HashMap::new(),
            operating_points: HashMap::new(),
            markers: Vec::new(),
            states: HashMap::new(),
            field_states: HashMap::new(),
            group_boxes: HashMap::new(),
        }
    }

    pub fn net(&self, item: Kiid) -> &NetStyle {
        self.nets.get(&item).unwrap_or(&self.default_net)
    }

    pub fn state(&self, item: Kiid) -> ItemState {
        self.states.get(&item).copied().unwrap_or_default()
    }
}
