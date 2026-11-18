// Port of KiCad 10.0.8 pcbnew/pcb_io/odbpp/odb_attribute.cpp and odb_attribute.h.

use std::collections::{BTreeMap, HashMap};

use super::util::{gen_legal_entity_name, CheckOnce};

/// A system attribute and its value, as `ATTR_MANAGER::AddSystemAttribute` receives it.
#[derive(Debug, Clone)]
pub enum Attr {
    Smd,
    TearDrop,
    NoPop,
    String(String),
    Geometry(String),
    Drill(Drill),
    PadUsage(PadUsage),
    CompMountType(CompMountType),
}

#[derive(Debug, Clone, Copy)]
pub enum Drill {
    Plated = 0,
    NonPlated = 1,
    Via = 2,
}

#[derive(Debug, Clone, Copy)]
pub enum PadUsage {
    Toeprint = 0,
    Via = 1,
}

#[derive(Debug, Clone, Copy)]
pub enum CompMountType {
    Other = 0,
    MtSmd = 1,
    Tht = 2,
}

/// `ATTR_RECORD_WRITER::m_ODBattributes`: attribute name numbers and their values.
pub type RecordAttributes = BTreeMap<usize, String>;

/// `ATTR_RECORD_WRITER::WriteAttributes`.
pub fn write_record_attributes(out: &mut String, attributes: &RecordAttributes) {
    let mut once = CheckOnce::new();
    out.push(' ');
    for (id, value) in attributes {
        out.push(if once.first() { ';' } else { ',' });
        out.push_str(&id.to_string());
        if !value.is_empty() {
            out.push('=');
            out.push_str(value);
        }
    }
}

#[derive(Default)]
struct TextIndex {
    map: HashMap<String, usize>,
    list: Vec<(usize, String)>,
}

impl TextIndex {
    fn index(&mut self, text: String) -> usize {
        if let Some(&index) = self.map.get(&text) {
            return index;
        }
        let index = self.map.len();
        self.map.insert(text.clone(), index);
        self.list.push((index, text));
        index
    }
}

/// `ATTR_MANAGER`: the attribute names and text strings of one file, numbered by first use.
#[derive(Default)]
pub struct AttrManager {
    names: TextIndex,
    texts: TextIndex,
}

impl AttrManager {
    pub fn add_system_attribute(&mut self, record: &mut RecordAttributes, attr: Attr) {
        let (name, value) = match attr {
            Attr::Smd => ("SMD", String::new()),
            Attr::TearDrop => ("TEAR_DROP", String::new()),
            Attr::NoPop => ("NO_POP", String::new()),
            Attr::String(text) => ("STRING", self.text_number(&text)),
            Attr::Geometry(text) => ("GEOMETRY", self.text_number(&text)),
            Attr::Drill(value) => ("DRILL", (value as i32).to_string()),
            Attr::PadUsage(value) => ("PAD_USAGE", (value as i32).to_string()),
            Attr::CompMountType(value) => ("COMP_MOUNT_TYPE", (value as i32).to_string()),
        };
        let id = self.names.index(format!(".{name}").to_lowercase());
        record.entry(id).or_insert(value);
    }

    /// The number of a `TextAttribute`'s value, which the attribute's constructor made a legal entity name.
    fn text_number(&mut self, text: &str) -> String {
        self.texts.index(gen_legal_entity_name(text).to_uppercase()).to_string()
    }

    /// `ATTR_MANAGER::WriteAttributes`.
    pub fn write_attributes(&self, out: &mut String) {
        out.push_str("\n#\n#Feature attribute names\n#\n");
        for (n, name) in &self.names.list {
            out.push_str(&format!("@{n} {name}\n"));
        }
        out.push_str("\n#\n#Feature attribute text strings\n#\n");
        for (n, text) in &self.texts.list {
            out.push_str(&format!("&{n} {text}\n"));
        }
    }
}
