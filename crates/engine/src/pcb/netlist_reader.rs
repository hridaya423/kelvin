// Port of KiCad 10.0.8 pcbnew/netlist_reader/kicad_netlist_reader.cpp (KICAD_NETLIST_PARSER) and
// pcbnew/netlist_reader/pcb_netlist.cpp (COMPONENT, NETLIST): the parts of the netlist that the schematic parity test
// reads. KiCad formats the netlist tree to text and lexes it again; the port reads the tree. Every value that the
// exporter writes is quoted, so the lexer gives no keyword token where the tree has a string.

use std::collections::BTreeMap;

use crate::sch::connectivity::items::expand_stacked_pin_notation;
use crate::sch::netlist::xnode::{Child, XNode};

use super::footprint::LibId;

/// `COMPONENT_NET`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ComponentNet {
    pub pin_name: String,
    pub net_name: String,
    pub pin_function: String,
    pub pin_type: String,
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
}

impl Component {
    /// `COMPONENT::GetNet( aPinName )`: the first net whose pin name is the pin or a stacked notation that holds it.
    pub fn net(&self, pin_name: &str) -> Option<&ComponentNet> {
        self.nets.iter().find(|net| net.pin_name == pin_name || expand_stacked_pin_notation(&net.pin_name).0.iter().any(|pin| pin == pin_name))
    }

    /// `COMPONENT::IsLibSource`.
    pub fn is_lib_source(&self, library: &str, name: &str) -> bool {
        library == self.library && name == self.name
    }
}

/// `NETLIST`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Netlist {
    pub components: Vec<Component>,
}

impl Netlist {
    /// `NETLIST::GetComponentByReference`.
    pub fn component_by_reference(&self, reference: &str) -> Option<&Component> {
        self.components.iter().find(|component| component.reference == reference)
    }

    fn component_by_reference_mut(&mut self, reference: &str) -> Option<&mut Component> {
        self.components.iter_mut().find(|component| component.reference == reference)
    }
}

/// The `IO_ERROR` of a token that the parser needs.
#[derive(Debug, Clone, PartialEq)]
pub struct NetlistError(pub String);

/// One list inside a list: an attribute `(name "value")` or an element with its first text child.
struct Entry<'a> {
    name: &'a str,
    text: Option<&'a str>,
    node: Option<&'a XNode>,
}

impl<'a> Entry<'a> {
    /// `NeedSYMBOLorNUMBER()` then `CurText()`.
    fn need_text(&self) -> Result<&'a str, NetlistError> {
        self.text.ok_or_else(|| NetlistError(format!("Expecting symbol or number in '{}'", self.name)))
    }

    fn entries(&self) -> Vec<Entry<'a>> {
        self.node.map(entries).unwrap_or_default()
    }
}

fn entries(node: &XNode) -> Vec<Entry<'_>> {
    let attributes = node.attributes.iter().map(|(name, value)| Entry { name, text: Some(value), node: None });
    let children = node.children.iter().filter_map(|child| match child {
        Child::Node(child) => Some(Entry { name: &child.name, text: first_text(child), node: Some(child) }),
        Child::Text(_) => None,
    });
    attributes.chain(children).collect()
}

fn first_text(node: &XNode) -> Option<&str> {
    node.children.iter().find_map(|child| match child {
        Child::Text(text) => Some(text.as_str()),
        Child::Node(_) => None,
    })
}

/// `KICAD_NETLIST_READER::LoadNetlist` without a footprint reader: `KICAD_NETLIST_PARSER::Parse` of the tree that
/// `NETLIST_EXPORTER_KICAD::Format` writes.
pub fn read_netlist(root: &XNode) -> Result<Netlist, NetlistError> {
    let mut netlist = Netlist::default();
    for section in entries(root) {
        match section.name {
            "components" => {
                for comp in section.entries().iter().filter(|entry| entry.name == "comp") {
                    netlist.components.push(parse_component(comp)?);
                }
            }
            "nets" => {
                for net in section.entries().iter().filter(|entry| entry.name == "net") {
                    parse_net(&mut netlist, net)?;
                }
            }
            "libparts" => {
                for part in section.entries().iter().filter(|entry| entry.name == "libpart") {
                    parse_lib_part(&mut netlist, part)?;
                }
            }
            _ => {}
        }
    }
    Ok(netlist)
}

/// `KICAD_NETLIST_PARSER::parseNet`.
fn parse_net(netlist: &mut Netlist, net: &Entry) -> Result<(), NetlistError> {
    let mut code = String::new();
    let mut name = String::new();
    let mut reference = String::new();
    let mut pin_number = String::new();
    for entry in net.entries() {
        match entry.name {
            "code" => code = entry.need_text()?.to_string(),
            "name" => name = entry.need_text()?.to_string(),
            "node" => {
                let mut pin_function = String::new();
                let mut pin_type = String::new();
                for field in entry.entries() {
                    match field.name {
                        "ref" => reference = field.need_text()?.to_string(),
                        "pin" => pin_number = field.need_text()?.to_string(),
                        "pinfunction" => pin_function = field.need_text()?.to_string(),
                        "pintype" => pin_type = field.need_text()?.to_string(),
                        _ => {}
                    }
                }
                if let Some(component) = netlist.component_by_reference_mut(&reference) {
                    if strtol(&code) >= 1 {
                        if name.is_empty() {
                            name = format!("N-00000{code}");
                        }
                        let net = ComponentNet { pin_name: pin_number.clone(), net_name: name.clone(), pin_function, pin_type };
                        component.nets.push(net);
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// `strtol( aText, nullptr, 10 )`.
fn strtol(text: &str) -> i64 {
    let text = text.trim_start();
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    sign * digits[..end].parse::<i64>().unwrap_or(0)
}

/// `KICAD_NETLIST_PARSER::parseComponent`, the fields that the board side reads.
fn parse_component(comp: &Entry) -> Result<Component, NetlistError> {
    let mut component = Component {
        fpid: LibId { library: String::new(), item: String::new() },
        reference: String::new(),
        value: String::new(),
        name: String::new(),
        library: String::new(),
        properties: BTreeMap::new(),
        fields: Vec::new(),
        footprint_filters: Vec::new(),
        pin_count: 0,
        nets: Vec::new(),
    };
    let mut footprint = String::new();
    for entry in comp.entries() {
        match entry.name {
            "ref" => component.reference = entry.need_text()?.to_string(),
            "value" => component.value = entry.need_text()?.to_string(),
            "footprint" => footprint = entry.need_text()?.to_string(),
            "libsource" => {
                for source in entry.entries() {
                    match source.name {
                        "lib" => component.library = source.need_text()?.to_string(),
                        "part" => component.name = source.need_text()?.to_string(),
                        "description" => {
                            source.need_text()?;
                        }
                        _ => return Err(NetlistError("Expecting part, lib or description".to_string())),
                    }
                }
            }
            "property" => {
                let (mut name, mut value) = (String::new(), String::new());
                for part in entry.entries() {
                    match part.name {
                        "name" => name = part.need_text()?.to_string(),
                        "value" => value = part.need_text()?.to_string(),
                        _ => return Err(NetlistError("Expecting name or value".to_string())),
                    }
                }
                if !name.is_empty() {
                    component.properties.insert(name, value);
                }
            }
            "fields" => {
                for field in entry.entries() {
                    if field.name != "field" {
                        return Err(NetlistError("Expecting field".to_string()));
                    }
                    let mut name = String::new();
                    for part in field.entries() {
                        if part.name == "name" {
                            name = part.need_text()?.to_string();
                        }
                    }
                    let value = field.text.unwrap_or_default().to_string();
                    if !name.is_empty() {
                        match component.fields.iter_mut().find(|(existing, _)| *existing == name) {
                            Some(slot) => slot.1 = value,
                            None => component.fields.push((name, value)),
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if !footprint.is_empty() {
        component.fpid = LibId::parse(&footprint);
    }
    Ok(component)
}

/// `KICAD_NETLIST_PARSER::parseLibPartList`.
fn parse_lib_part(netlist: &mut Netlist, part: &Entry) -> Result<(), NetlistError> {
    let mut lib_name = String::new();
    let mut part_name = String::new();
    let mut filters = Vec::new();
    let mut aliases = Vec::new();
    let mut pin_count = 0;
    for entry in part.entries() {
        match entry.name {
            "lib" => lib_name = entry.need_text()?.to_string(),
            "part" => part_name = entry.need_text()?.to_string(),
            "footprints" => {
                for fp in entry.entries() {
                    if fp.name != "fp" {
                        return Err(NetlistError("Expecting fp".to_string()));
                    }
                    if let Some(filter) = fp.text {
                        filters.push(filter.to_string());
                    }
                }
            }
            "aliases" => {
                for alias in entry.entries() {
                    if alias.name != "alias" {
                        return Err(NetlistError("Expecting alias".to_string()));
                    }
                    aliases.push(alias.need_text()?.to_string());
                }
            }
            "pins" => {
                for pin in entry.entries() {
                    if pin.name != "pin" {
                        return Err(NetlistError("Expecting pin".to_string()));
                    }
                    pin_count += 1;
                }
            }
            _ => {}
        }
    }
    for component in &mut netlist.components {
        if component.is_lib_source(&lib_name, &part_name) || aliases.iter().any(|alias| component.is_lib_source(&lib_name, alias)) {
            component.footprint_filters = filters.clone();
            component.pin_count = pin_count;
        }
    }
    Ok(())
}
