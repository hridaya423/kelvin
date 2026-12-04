use std::collections::HashMap;

use crate::core::{Design, Engine};
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::expr::item::ItemId;
use crate::pcb::item::Drawing;
use crate::pcb::layer::PcbLayerId;
use crate::pcb::track::BoardTrack;
use crate::sch::Schematic;
use crate::sch::field::FieldId;
use crate::sch::screen::SchItem;

use super::error::{AxError, Fault};

#[derive(Debug, Clone, PartialEq)]
pub struct SymbolAt {
    pub uuid: Kiid,
    pub sheet: usize,
    pub screen: usize,
    pub item: usize,
}

#[derive(Debug, Default)]
pub struct Names {
    parts: HashMap<String, Vec<u32>>,
    symbols: HashMap<String, Vec<SymbolAt>>,
    nets: HashMap<String, i32>,
    sheets: Vec<String>,
    pub(super) part_boxes: super::PartBoxes,
}

impl Names {
    pub fn build(engine: &Engine) -> Names {
        let design = engine.design();
        let mut names = Names::default();
        if let Some((_, board)) = &design.board {
            for (index, footprint) in board.footprints.iter().enumerate() {
                names.parts.entry(footprint.reference().to_owned()).or_default().push(index as u32);
            }
            for (code, net) in board.nets.iter().enumerate().skip(1) {
                names.nets.entry(net.clone()).or_insert(code as i32);
            }
        }
        if let Some(schematic) = &design.schematic {
            names.sheets = sheet_names(schematic);
            for (sheet, path) in schematic.hierarchy.iter().enumerate() {
                for (item, entry) in schematic.screens[path.screen].screen.items.iter().enumerate() {
                    let SchItem::Symbol(symbol) = entry else { continue };
                    let reference = match symbol.instance(&path.path) {
                        Some(instance) => instance.reference.clone(),
                        None => symbol.fields.iter().find(|field| field.id == FieldId::Reference).map_or_else(String::new, |field| field.text.text.clone()),
                    };
                    names.symbols.entry(reference).or_default().push(SymbolAt { uuid: symbol.uuid, sheet, screen: path.screen, item });
                }
            }
        }
        names
    }

    pub fn part_count(&self) -> usize {
        self.parts.values().map(Vec::len).sum()
    }

    pub fn sheet(&self, index: usize) -> &str {
        &self.sheets[index]
    }

    pub fn sheets(&self) -> &[String] {
        &self.sheets
    }

    pub fn part(&self, reference: &str) -> Result<u32, AxError> {
        match self.parts.get(reference).map(Vec::as_slice) {
            Some([index]) => Ok(*index),
            Some(many) => Err(AxError::new(
                Fault::Ambiguous,
                Some(reference),
                format!("{} footprints on the board have the reference {reference}", many.len()),
                "annotate the board, or address one footprint by its id: find {ref, fields: [id]} lists the ids",
            )),
            None => Err(AxError::new(Fault::NotFound, Some(reference), "no footprint on the board has this reference", self.close_parts(reference))),
        }
    }

    pub fn symbols(&self, reference: &str) -> Result<&[SymbolAt], AxError> {
        self.symbols.get(reference).map(Vec::as_slice).ok_or_else(|| {
            AxError::new(Fault::NotFound, Some(reference), "no symbol of the schematic has this reference", self.close_symbols(reference))
        })
    }

    pub fn net(&self, name: &str) -> Result<i32, AxError> {
        self.nets.get(name).copied().ok_or_else(|| AxError::new(Fault::NotFound, Some(name), "the board has no net of this name", self.close_nets(name)))
    }

    pub fn is_part(&self, reference: &str) -> bool {
        self.parts.contains_key(reference)
    }

    pub fn is_symbol(&self, reference: &str) -> bool {
        self.symbols.contains_key(reference)
    }

    pub fn is_net(&self, name: &str) -> bool {
        self.nets.contains_key(name)
    }

    pub fn pads(&self, board: &Board, name: &str) -> Result<(u32, Vec<u32>), AxError> {
        let Some((reference, number)) = name.rsplit_once('.').filter(|(reference, number)| !reference.is_empty() && !number.is_empty()) else {
            return Err(AxError::new(Fault::BadArgument, Some(name), "a pad is written REF.PAD, such as U3.14", "write the reference, a dot, and the pad number"));
        };
        let footprint = self.part(reference)?;
        let pads: Vec<u32> = board.footprints[footprint as usize].pads.iter().enumerate().filter(|(_, pad)| pad.number == number).map(|(index, _)| index as u32).collect();
        if pads.is_empty() {
            let numbers: Vec<&str> = board.footprints[footprint as usize].pads.iter().map(|pad| pad.number.as_str()).take(12).collect();
            return Err(AxError::new(Fault::NotFound, Some(name), format!("{reference} has no pad {number}"), format!("its pads include {}", numbers.join(", "))));
        }
        Ok((footprint, pads))
    }

    fn close_parts(&self, reference: &str) -> String {
        close("parts", reference, self.parts.keys())
    }

    fn close_symbols(&self, reference: &str) -> String {
        close("symbols", reference, self.symbols.keys())
    }

    fn close_nets(&self, name: &str) -> String {
        close("nets", name, self.nets.keys())
    }
}

fn close<'a>(what: &str, wanted: &str, known: impl Iterator<Item = &'a String>) -> String {
    let lower = wanted.to_lowercase();
    let stem = lower.trim_end_matches(|c: char| c.is_ascii_digit());
    let mut near: Vec<&String> = known
        .filter(|name| {
            let name = name.to_lowercase();
            name.contains(&lower) || (!stem.is_empty() && name.starts_with(stem) && name.len() <= lower.len() + 2) || lower.contains(&name) && name.len() > 2
        })
        .collect();
    near.sort_by(|a, b| natural(a).cmp(&natural(b)));
    near.truncate(5);
    match near.as_slice() {
        [] => format!("find {{kind: {}}} lists them", what.trim_end_matches('s').replace("symbol", "part")),
        names => format!("did you mean {}?", names.iter().map(|name| name.as_str()).collect::<Vec<_>>().join(", ")),
    }
}

pub fn natural(text: &str) -> (String, u64, String) {
    let split = text.find(|c: char| c.is_ascii_digit()).unwrap_or(text.len());
    let (head, rest) = text.split_at(split);
    let digits_end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    let number = rest[..digits_end].parse().unwrap_or(0);
    (head.to_owned(), number, rest[digits_end..].to_owned())
}

fn sheet_names(schematic: &Schematic) -> Vec<String> {
    let screen_of: HashMap<&[Kiid], usize> = schematic.hierarchy.iter().map(|path| (path.path.0.as_slice(), path.screen)).collect();
    schematic
        .hierarchy
        .iter()
        .map(|path| {
            let steps = &path.path.0;
            let mut name = String::from("/");
            for len in 2..=steps.len() {
                let parent = screen_of.get(&steps[..len - 1]).copied();
                let sheet = parent.and_then(|screen| schematic.screens[screen].screen.sheets().find(|sheet| sheet.uuid == steps[len - 1]).map(|sheet| sheet.name().to_owned()));
                name.push_str(&sheet.unwrap_or_else(|| steps[len - 1].to_string()));
                name.push('/');
            }
            name
        })
        .collect()
}

pub fn layer(board: &Board, name: &str) -> Result<PcbLayerId, AxError> {
    crate::core::layer_by_name(board, name).filter(|layer| board.is_layer_enabled(*layer)).ok_or_else(|| {
        let copper: Vec<String> = board.enabled_layers.seq().into_iter().filter(|layer| layer.is_copper()).map(|layer| board.layer_name(layer)).collect();
        AxError::new(Fault::NotFound, Some(name), "the board has no enabled layer of this name", format!("its copper layers are {}", copper.join(", ")))
    })
}

pub fn pad_name(reference: &str, number: &str) -> String {
    if number.is_empty() { format!("{reference} hole") } else { format!("{reference}.{number}") }
}

pub fn item_name(board: &Board, item: ItemId) -> String {
    let footprint = |index: u32| board.footprints[index as usize].reference().to_owned();
    match item {
        ItemId::Footprint(index) => footprint(index),
        ItemId::Pad { footprint: f, pad } => pad_name(&footprint(f), &board.footprints[f as usize].pads[pad as usize].number),
        ItemId::Field { footprint: f, field } => format!("{} {}", footprint(f), board.footprints[f as usize].fields[field as usize].name().to_lowercase()),
        ItemId::FpDrawing { footprint: f, drawing } => format!("{} {}", footprint(f), drawing_name(board, &board.footprints[f as usize].drawings[drawing as usize])),
        ItemId::FpZone { footprint: f, .. } => format!("{} keepout", footprint(f)),
        ItemId::FpPoint { footprint: f, .. } | ItemId::FpGroup { footprint: f, .. } | ItemId::FpTableCell { footprint: f, .. } => footprint(f),
        ItemId::Track(index) => match &board.tracks[index as usize] {
            BoardTrack::Track(track) => format!("{} {} {}", if track.mid.is_some() { "arc" } else { "track" }, net_label(board, track.net), board.layer_name(track.layer)),
            BoardTrack::Via(via) => format!("via {}", net_label(board, via.net)),
        },
        ItemId::Zone(index) => {
            let zone = &board.zones[index as usize];
            let layers: Vec<String> = zone.layers.seq().into_iter().take(2).map(|layer| board.layer_name(layer)).collect();
            let kind = if zone.is_rule_area { "rule area" } else { "zone" };
            match zone.name.is_empty() {
                true => format!("{kind} {} {}", net_label(board, zone.net), layers.join("+")),
                false => format!("{kind} {} {}", zone.name, layers.join("+")),
            }
        }
        ItemId::Drawing(index) => drawing_name(board, &board.drawings[index as usize]),
        ItemId::TableCell { .. } => "table cell".to_owned(),
        ItemId::Group(index) => format!("group {}", board.groups[index as usize].name),
        ItemId::Generator(_) => "tuning pattern".to_owned(),
        ItemId::Point(_) => "point".to_owned(),
    }
}

fn net_label(board: &Board, net: i32) -> &str {
    match board.net_name(net) {
        "" => "no-net",
        name => name,
    }
}

fn drawing_name(board: &Board, drawing: &Drawing) -> String {
    let layer = board.layer_name(drawing.layer());
    match drawing {
        Drawing::Shape(shape) => format!("{layer} {}", shape_name(shape.base.shape)),
        Drawing::Text(text) => format!("{layer} text {:?}", short(&text.base.text)),
        Drawing::TextBox(text_box) => format!("{layer} text box {:?}", short(&text_box.text.text)),
        Drawing::Dimension(_) => format!("{layer} dimension"),
        Drawing::Target(_) => format!("{layer} target"),
        Drawing::ReferenceImage(_) => "image".to_owned(),
        Drawing::Table(_) => format!("{layer} table"),
        Drawing::Barcode(_) => format!("{layer} barcode"),
    }
}

fn shape_name(shape: crate::pcb::shape::ShapeType) -> &'static str {
    use crate::pcb::shape::ShapeType;
    match shape {
        ShapeType::Segment => "line",
        ShapeType::Rectangle => "rectangle",
        ShapeType::Arc => "arc",
        ShapeType::Circle => "circle",
        ShapeType::Poly => "polygon",
        ShapeType::Bezier => "curve",
    }
}

fn short(text: &str) -> String {
    match text.char_indices().nth(24) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

pub fn uuid_name(engine: &Engine, uuid: Kiid) -> String {
    let design = engine.design();
    match (engine.board_item(&uuid), &design.board) {
        (Some(item), Some((_, board))) => item_name(board, item),
        _ => sch_uuid_name(design, uuid),
    }
}

pub fn design_uuid_name(design: &Design, uuid: Kiid) -> String {
    if let Some((_, board)) = &design.board
        && let Some(item) = crate::pcb::expr::item::all_items(board).into_iter().find(|item| item.uuid(board) == uuid)
    {
        return item_name(board, item);
    }
    sch_uuid_name(design, uuid)
}

fn sch_uuid_name(design: &Design, uuid: Kiid) -> String {
    if let Some(schematic) = &design.schematic {
        for path in &schematic.hierarchy {
            for item in &schematic.screens[path.screen].screen.items {
                if let Some(name) = sch_item_name(item, uuid, path) {
                    return name;
                }
            }
        }
    }
    uuid.to_string()
}

fn sch_item_name(item: &SchItem, uuid: Kiid, path: &crate::sch::hierarchy::SheetPath) -> Option<String> {
    let reference = |symbol: &crate::sch::symbol::Symbol| match symbol.instance(&path.path) {
        Some(instance) => instance.reference.clone(),
        None => symbol.fields.iter().find(|field| field.id == FieldId::Reference).map_or_else(String::new, |field| field.text.text.clone()),
    };
    match item {
        SchItem::Symbol(symbol) if symbol.uuid == uuid => Some(reference(symbol)),
        SchItem::Symbol(symbol) => symbol.pins.iter().find(|pin| pin.uuid == uuid).map(|pin| format!("{}.{}", reference(symbol), pin.number)),
        other if other.uuid() == uuid => Some(match other {
            SchItem::Label(label) => format!("label {}", label.text.text),
            other => crate::core::sch_item::kind(other).replace('_', " "),
        }),
        _ => None,
    }
}
