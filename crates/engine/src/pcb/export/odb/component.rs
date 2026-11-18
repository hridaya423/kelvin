// Port of KiCad 10.0.8 pcbnew/pcb_io/odbpp/odb_component.cpp.

use std::collections::{BTreeMap, BTreeSet};

use crate::pcb::board::Board;
use crate::pcb::footprint::{Footprint, FP_SMD, FP_THROUGH_HOLE};
use crate::pcb::text::FieldId;
use crate::pcb::text_polygons::shown_text;
use crate::pcb::trigo::{ANGLE_0, ANGLE_360};

use super::attribute::{write_record_attributes, Attr, AttrManager, CompMountType, RecordAttributes};
use super::eda::Package;
use super::util::{gen_legal_component_name, remove_whitespace, Units};

/// `ODB_COMPONENT::TOEPRINT`.
pub struct Toeprint {
    pub pin_num: usize,
    pub center: (String, String),
    pub rot: String,
    pub mirror: &'static str,
    pub net_num: usize,
    pub subnet_num: usize,
    pub toeprint_name: String,
}

/// `ODB_COMPONENT`.
pub struct Component {
    pub index: usize,
    pkg_ref: usize,
    center: (String, String),
    rot: String,
    mirror: &'static str,
    comp_name: String,
    part_name: String,
    properties: BTreeMap<String, String>,
    attributes: RecordAttributes,
    pub toeprints: Vec<Toeprint>,
}

/// `COMPONENTS_MANAGER`.
#[derive(Default)]
pub struct ComponentsManager {
    components: Vec<Component>,
    used_names: BTreeSet<String>,
    attributes: AttrManager,
}

impl ComponentsManager {
    /// `AddComponent`: the new component, whose toeprints the caller adds.
    pub fn add_component(&mut self, board: &Board, fp: &Footprint, package: &Package, variant: &str, units: &Units) -> &mut Component {
        let index = self.components.len();
        let mut rot = "0".to_string();
        if fp.orient != ANGLE_0 {
            rot = units.double2string((ANGLE_360 - fp.orient).normalized().degrees());
        }
        let mut comp_name = gen_legal_component_name(fp.reference());
        let part_name = remove_whitespace(&format!("{}_{}", fp.fpid.library, fp.fpid.item));
        if comp_name.is_empty() {
            comp_name = format!("UNNAMED{}", self.components.len() + 1);
        }
        if !self.used_names.insert(comp_name.clone()) {
            let base = comp_name.clone();
            let mut suffix = 1;
            loop {
                let candidate = format!("{base}_{suffix}");
                suffix += 1;
                if self.used_names.insert(candidate.clone()) {
                    comp_name = candidate;
                    break;
                }
            }
        }
        let mut properties = BTreeMap::new();
        for field in &fp.fields {
            if field.id == FieldId::Reference {
                continue;
            }
            let key = remove_whitespace(&field.name());
            properties.insert(key, format!("'{}'", shown_text(board, Some(fp), &field.text, 0)));
        }
        let mut attributes = RecordAttributes::new();
        if fp.dnp_for_variant(variant) {
            self.attributes.add_system_attribute(&mut attributes, Attr::NoPop);
        }
        let mount = if fp.attributes & FP_SMD != 0 {
            CompMountType::MtSmd
        } else if fp.attributes & FP_THROUGH_HOLE != 0 {
            CompMountType::Tht
        } else {
            CompMountType::Other
        };
        self.attributes.add_system_attribute(&mut attributes, Attr::CompMountType(mount));
        self.components.push(Component {
            index,
            pkg_ref: package.index,
            center: units.add_xy(fp.pos),
            rot,
            mirror: if fp.is_flipped() { "M" } else { "N" },
            comp_name,
            part_name,
            properties,
            attributes,
            toeprints: Vec::new(),
        });
        self.components.last_mut().expect("a component was added")
    }

    pub fn write(&self, units: &Units) -> String {
        let mut out = format!("UNITS={}\n", units.units_str);
        self.attributes.write_attributes(&mut out);
        for comp in &self.components {
            out.push_str(&format!("# CMP {}\n", comp.index));
            out.push_str(&format!(
                "CMP {} {} {} {} {} {} {}",
                comp.pkg_ref, comp.center.0, comp.center.1, comp.rot, comp.mirror, comp.comp_name, comp.part_name
            ));
            write_record_attributes(&mut out, &comp.attributes);
            out.push('\n');
            for (key, value) in &comp.properties {
                out.push_str(&format!("PRP {key} {value}\n"));
            }
            for toep in &comp.toeprints {
                out.push_str(&format!(
                    "TOP {} {} {} {} {} {} {} {}\n",
                    toep.pin_num, toep.center.0, toep.center.1, toep.rot, toep.mirror, toep.net_num, toep.subnet_num, toep.toeprint_name
                ));
            }
            out.push_str("#\n");
        }
        out
    }
}
