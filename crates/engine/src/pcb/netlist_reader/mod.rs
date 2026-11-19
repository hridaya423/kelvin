// Port of KiCad 10.0.8 pcbnew/netlist_reader/pcb_netlist.cpp.

pub mod kicad_netlist_reader;
pub mod legacy_netlist_reader;
pub mod netlist_reader;

use std::collections::{BTreeMap, BTreeSet};

use crate::kiid::Kiid;
use crate::sch::common::KiidPath;
use crate::sch::connectivity::items::expand_stacked_pin_notation;
use crate::sch::lib_symbol::str_num_cmp_ignore_case;
use crate::sch::std_sort::sort_by;

use super::footprint::LibId;

pub use kicad_netlist_reader::{NetlistError, read_netlist};

/// `COMPONENT_NET`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ComponentNet {
    pub pin_name: String,
    pub net_name: String,
    pub pin_function: String,
    pub pin_type: String,
}

impl ComponentNet {
    /// `COMPONENT_NET::IsValid`.
    pub fn is_valid(&self) -> bool {
        !self.pin_name.is_empty()
    }
}

/// `NETLIST_GROUP`.
#[derive(Debug, Clone, PartialEq)]
pub struct NetlistGroup {
    pub name: String,
    pub uuid: Kiid,
    pub lib_id: LibId,
    pub members: Vec<KiidPath>,
}

/// `COMPONENT_VARIANT`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ComponentVariant {
    pub name: String,
    pub dnp: bool,
    pub excluded_from_bom: bool,
    pub excluded_from_sim: bool,
    pub excluded_from_pos_files: bool,
    pub has_dnp: bool,
    pub has_excluded_from_bom: bool,
    pub has_excluded_from_sim: bool,
    pub has_excluded_from_pos_files: bool,
    /// `nlohmann::ordered_map`: first insertion order, last value.
    pub fields: Vec<(String, String)>,
}

/// `COMPONENT::UNIT_INFO`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UnitInfo {
    pub unit_name: String,
    pub pins: Vec<String>,
}

/// `COMPONENT`.
#[derive(Debug, Clone, PartialEq)]
pub struct Component {
    pub fpid: LibId,
    pub reference: String,
    pub value: String,
    pub name: String,
    pub library: String,
    pub properties: BTreeMap<String, String>,
    /// `nlohmann::ordered_map`: first insertion order, last value.
    pub fields: Vec<(String, String)>,
    pub footprint_filters: Vec<String>,
    pub pin_count: i32,
    pub nets: Vec<ComponentNet>,
    pub human_readable_path: String,
    pub path: KiidPath,
    pub kiids: Vec<Kiid>,
    pub component_class_names: BTreeSet<String>,
    pub duplicate_pad_numbers_are_jumpers: bool,
    pub jumper_pad_groups: Vec<BTreeSet<String>>,
    /// An index into `Netlist::groups`.
    pub group: Option<usize>,
    pub units: Vec<UnitInfo>,
    /// `CASE_INSENSITIVE_MAP<COMPONENT_VARIANT>`: sorted by the lower-case name.
    pub variants: Vec<ComponentVariant>,
}

impl Component {
    /// `COMPONENT( aFPID, aReference, aValue, aPath, aKiids )`.
    pub fn new(fpid: LibId, reference: String, value: String, path: KiidPath, kiids: Vec<Kiid>) -> Component {
        Component {
            fpid,
            reference,
            value,
            name: String::new(),
            library: String::new(),
            properties: BTreeMap::new(),
            fields: Vec::new(),
            footprint_filters: Vec::new(),
            pin_count: 0,
            nets: Vec::new(),
            human_readable_path: String::new(),
            path,
            kiids,
            component_class_names: BTreeSet::new(),
            duplicate_pad_numbers_are_jumpers: false,
            jumper_pad_groups: Vec::new(),
            group: None,
            units: Vec::new(),
            variants: Vec::new(),
        }
    }

    /// `COMPONENT::GetNet( aPinName )`: the first net whose pin name is the pin or a stacked notation that holds it.
    pub fn net(&self, pin_name: &str) -> Option<&ComponentNet> {
        self.nets.iter().find(|net| net.pin_name == pin_name || expand_stacked_pin_notation(&net.pin_name).0.iter().any(|pin| pin == pin_name))
    }

    /// `COMPONENT::IsLibSource`.
    pub fn is_lib_source(&self, library: &str, name: &str) -> bool {
        library == self.library && name == self.name
    }

    /// `COMPONENT::GetVariant`.
    pub fn variant(&self, name: &str) -> Option<&ComponentVariant> {
        let key = name.to_lowercase();
        self.variants.iter().find(|variant| variant.name.to_lowercase() == key)
    }

    /// `COMPONENT::AddVariant`: a variant of a name that the map holds in another case keeps the stored name.
    pub fn add_variant(&mut self, variant: ComponentVariant) {
        if variant.name.is_empty() {
            return;
        }
        let key = variant.name.to_lowercase();
        match self.variants.binary_search_by(|existing| existing.name.to_lowercase().cmp(&key)) {
            Ok(at) => {
                let name = std::mem::take(&mut self.variants[at].name);
                self.variants[at] = ComponentVariant { name, ..variant };
            }
            Err(at) => self.variants.insert(at, variant),
        }
    }

    /// `GetPath()` with the first symbol uuid appended, as `SetFootprint` and the updater build a footprint's path.
    pub fn footprint_path(&self) -> KiidPath {
        let mut path = self.path.clone();
        if let Some(first) = self.kiids.first() {
            path.0.push(*first);
        }
        path
    }
}

/// `nlohmann::ordered_map::operator[]` followed by an assignment.
pub fn ordered_insert(map: &mut Vec<(String, String)>, name: &str, value: String) {
    match map.iter_mut().find(|(existing, _)| existing == name) {
        Some(slot) => slot.1 = value,
        None => map.push((name.to_string(), value)),
    }
}

/// `NETLIST`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Netlist {
    pub components: Vec<Component>,
    pub groups: Vec<NetlistGroup>,
    pub variant_names: Vec<String>,
    pub variant_descriptions: BTreeMap<String, String>,
    pub find_by_time_stamp: bool,
    pub replace_footprints: bool,
}

impl Netlist {
    /// `NETLIST::GetComponentByReference`.
    pub fn component_by_reference(&self, reference: &str) -> Option<&Component> {
        self.components.iter().find(|component| component.reference == reference)
    }

    /// The index of `GetComponentByReference`.
    pub fn component_index_by_reference(&self, reference: &str) -> Option<usize> {
        self.components.iter().position(|component| component.reference == reference)
    }

    /// The index of `NETLIST::GetComponentByPath`.
    pub fn component_index_by_path(&self, path: &KiidPath) -> Option<usize> {
        let (&uuid, base) = path.0.split_last()?;
        self.components.iter().position(|component| component.path.0 == base && component.kiids.contains(&uuid))
    }

    /// The index of `NETLIST::GetComponentByUuid`.
    fn component_index_by_uuid(&self, uuid: Kiid) -> Option<usize> {
        if uuid == Kiid::NIL {
            return None;
        }
        self.components.iter().position(|component| component.kiids.contains(&uuid))
    }

    /// `NETLIST::GetGroupByUuid`.
    pub fn group_by_uuid(&self, uuid: Kiid) -> Option<&NetlistGroup> {
        self.groups.iter().find(|group| group.uuid == uuid)
    }

    /// `NETLIST::ApplyGroupMembership`.
    pub fn apply_group_membership(&mut self) {
        for group in 0..self.groups.len() {
            for m in 0..self.groups[group].members.len() {
                let member = &self.groups[group].members[m];
                let component = match member.0.len() {
                    0 => None,
                    1 => self.component_index_by_uuid(member.0[0]),
                    _ => self.component_index_by_path(member),
                };
                if let Some(component) = component {
                    self.components[component].group = Some(group);
                }
            }
        }
    }

    /// `NETLIST::AddVariant`.
    pub fn add_variant(&mut self, name: &str, description: &str) {
        if name.is_empty() {
            return;
        }
        if let Some(existing) = self.variant_names.iter().find(|existing| existing.to_lowercase() == name.to_lowercase()) {
            if description.is_empty() {
                self.variant_descriptions.remove(existing);
            } else {
                self.variant_descriptions.insert(existing.clone(), description.to_string());
            }
            return;
        }
        self.variant_names.push(name.to_string());
        if !description.is_empty() {
            self.variant_descriptions.insert(name.to_string(), description.to_string());
        }
    }

    /// `NETLIST::GetVariantDescription`.
    pub fn variant_description(&self, name: &str) -> String {
        let key = name.to_lowercase();
        self.variant_names
            .iter()
            .find(|existing| existing.to_lowercase() == key)
            .and_then(|actual| self.variant_descriptions.get(actual))
            .cloned()
            .unwrap_or_default()
    }

    /// `NETLIST::SortByReference`: `std::sort` with `StrNumCmp( …, true )`.
    pub fn sort_by_reference(&mut self) {
        let mut order: Vec<usize> = (0..self.components.len()).collect();
        sort_by(&mut order, |&a, &b| str_num_cmp_ignore_case(&self.components[a].reference, &self.components[b].reference).is_lt());
        self.reorder(order);
    }

    /// `NETLIST::SortByFPID`: `std::sort` with `ref.GetFPID() > cmp.GetFPID()`.
    pub fn sort_by_fpid(&mut self) {
        let mut order: Vec<usize> = (0..self.components.len()).collect();
        let key = |component: &Component| (component.fpid.library.clone(), component.fpid.item.clone());
        sort_by(&mut order, |&a, &b| key(&self.components[a]) > key(&self.components[b]));
        self.reorder(order);
    }

    fn reorder(&mut self, order: Vec<usize>) {
        let mut taken: Vec<Option<Component>> = std::mem::take(&mut self.components).into_iter().map(Some).collect();
        self.components = order.into_iter().map(|index| taken[index].take().expect("each index once")).collect();
    }
}
