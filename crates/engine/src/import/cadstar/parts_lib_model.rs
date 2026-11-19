// Port of KiCad 10.0.8 common/io/cadstar/cadstar_parts_lib_model.h.

use std::collections::BTreeMap;

use super::archive_parts::{CadstarPinPosition, CadstarPinType};

/// `CADSTAR_PARTS_LIB_MODEL`: the contents of a CADSTAR parts library (`*.lib`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CadstarPartsLibModel {
    pub format_number: Option<i64>,
    pub hierarchy_nodes: BTreeMap<i64, CadstarPartNode>,
    pub part_entries: Vec<CadstarPartEntry>,
}

/// `CADSTAR_PART_ENTRY`.
#[derive(Debug, Clone, PartialEq)]
pub struct CadstarPartEntry {
    pub name: String,
    pub number: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
    pub pcb_component: String,
    pub pcb_alternate: Option<String>,
    /// `*VALUE`; a `?` starts a new line.
    pub value: Option<String>,
    /// `*DFN`.
    pub part_definition_name: Option<String>,
    pub component_stem: String,
    pub max_pin_count: Option<i64>,
    pub spice_part_name: Option<String>,
    pub spice_model: Option<String>,
    pub acceptance_part_name: Option<String>,
    pub acceptance_text: Option<String>,
    pub gate_swapping_allowed: bool,
    pub pins_visible: bool,
    /// `*PNM`: pin identifier to alphanumeric pin name (KiCad's pin number).
    pub pin_names_map: BTreeMap<i64, String>,
    /// `*PLB`: pin identifier to pin label (KiCad's pin name).
    pub pin_labels_map: BTreeMap<i64, String>,
    /// `*EQU`: groups of interchangeable pins.
    pub pin_equivalences: Vec<Vec<i64>>,
    /// `*SYM` with `*INT`: gates that swap only inside this part.
    pub internal_swap_group: Vec<CadstarSwapGroup>,
    /// `*SYM` with `*EXT`: gates that also swap with the same gates of another part.
    pub external_swap_group: Vec<CadstarSwapGroup>,
    /// `*<name> <value>` lines, which CADSTAR ignores.
    pub user_attributes: BTreeMap<String, String>,
    /// `$` lines: attributes of the schematic symbol.
    pub sch_attributes: BTreeMap<String, CadstarAttributeValue>,
    /// `%` lines: attributes of the PCB component.
    pub pcb_attributes: BTreeMap<String, CadstarAttributeValue>,
    /// `@` lines: attributes of both.
    pub sch_and_pcb_attributes: BTreeMap<String, CadstarAttributeValue>,
    /// `~` lines: attributes of the part, for the library browser.
    pub part_attributes: BTreeMap<String, CadstarAttributeValue>,
    pub symbols: Vec<CadstarPartSymbolEntry>,
    /// Pins with an implied connection to a net, by net name.
    pub hidden_pins: BTreeMap<String, Vec<CadstarPartPin>>,
}

impl Default for CadstarPartEntry {
    fn default() -> CadstarPartEntry {
        CadstarPartEntry {
            name: String::new(),
            number: None,
            version: None,
            description: None,
            pcb_component: String::new(),
            pcb_alternate: None,
            value: None,
            part_definition_name: None,
            component_stem: String::new(),
            max_pin_count: None,
            spice_part_name: None,
            spice_model: None,
            acceptance_part_name: None,
            acceptance_text: None,
            gate_swapping_allowed: true,
            pins_visible: true,
            pin_names_map: BTreeMap::new(),
            pin_labels_map: BTreeMap::new(),
            pin_equivalences: Vec::new(),
            internal_swap_group: Vec::new(),
            external_swap_group: Vec::new(),
            user_attributes: BTreeMap::new(),
            sch_attributes: BTreeMap::new(),
            pcb_attributes: BTreeMap::new(),
            sch_and_pcb_attributes: BTreeMap::new(),
            part_attributes: BTreeMap::new(),
            symbols: Vec::new(),
            hidden_pins: BTreeMap::new(),
        }
    }
}

/// `CADSTAR_PART_PIN`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CadstarPartPin {
    pub identifier: i64,
    pub position: CadstarPinPosition,
    pub pin_type: CadstarPinType,
    pub loading: Option<i64>,
}

/// `CADSTAR_PART_SYMBOL_ENTRY`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CadstarPartSymbolEntry {
    pub symbol_name: String,
    pub symbol_alternate_name: Option<String>,
    pub pins: Vec<CadstarPartPin>,
}

/// `CADSTAR_ATTRIBUTE_VALUE`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CadstarAttributeValue {
    pub read_only: bool,
    pub value: String,
}

/// `CADSTAR_SWAP_GROUP`: each gate is a list of pin identifiers, in the order that pairs the pins of two gates.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CadstarSwapGroup {
    pub name: Option<String>,
    pub gates: Vec<Vec<i64>>,
}

/// `CADSTAR_PART_NODE`: a node of the library's part hierarchy.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CadstarPartNode {
    pub parent_node_idx: Option<i64>,
    pub name: String,
    pub part_names: Vec<String>,
}
