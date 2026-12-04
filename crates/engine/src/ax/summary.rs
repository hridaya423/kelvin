use serde::Serialize;

use crate::core::Engine;
use crate::geom::box2::Box2I;
use crate::pcb::board::Board;
use crate::pcb::item::Drawing;
use crate::pcb::item_bbox::drawing_bbox;
use crate::pcb::layer::{B_CU, EDGE_CUTS, F_CU, Lset};
use crate::pcb::padstack::PadShape;
use crate::pcb::track::BoardTrack;
use crate::sch::field::FieldId;
use crate::sch::screen::SchItem;

use super::check::Totals;
use super::error::{AxError, Fault};
use super::find::{net_class, net_stats};
use super::names::Names;
use super::{Hint, mm, sch_mm};

#[derive(Debug, Clone, Serialize)]
pub struct Summary {
    pub project: String,
    pub revision: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unsaved: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub board: Option<BoardFacts>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schematic: Option<SchematicFacts>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub load_errors: Vec<String>,
    #[serde(skip)]
    pub next: Vec<Hint>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BoardFacts {
    pub file: String,
    pub outline_mm: Option<[f64; 4]>,
    pub size_mm: Option<[f64; 2]>,
    pub thickness_mm: f64,
    pub copper: Vec<String>,
    pub parts: usize,
    pub front: usize,
    pub back: usize,
    pub nets: usize,
    pub tracks: usize,
    pub vias: usize,
    pub zones: usize,
    pub unrouted: usize,
    pub drc: Status,
}

#[derive(Debug, Clone, Serialize)]
pub struct SchematicFacts {
    pub symbols: usize,
    pub sheets: Vec<SheetRow>,
    pub erc: Status,
}

#[derive(Debug, Clone, Serialize)]
pub struct SheetRow {
    pub page: String,
    pub path: String,
    pub symbols: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum Status {
    Known(Totals),
    Unknown(String),
}

fn status(totals: Option<std::sync::Arc<Totals>>, revision: u64) -> Status {
    match totals {
        Some(totals) => Status::Known(*totals),
        None => Status::Unknown(format!("not run at revision {revision}")),
    }
}

pub fn summary(engine: &Engine, names: &Names) -> Summary {
    let design = engine.design();
    let revision = engine.revision();
    let cache = engine.ax_cache();
    let board = design.board.as_ref().map(|(path, board)| {
        let copper = board.enabled_layers.and(Lset::all_cu()).cu_stack();
        let outline = outline(board);
        let (mut tracks, mut vias) = (0, 0);
        for track in board.tracks.iter() {
            match track {
                BoardTrack::Track(_) => tracks += 1,
                BoardTrack::Via(_) => vias += 1,
            }
        }
        BoardFacts {
            file: path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
            outline_mm: outline.map(|o| [mm(o.left().into()), mm(o.top().into()), mm(o.right().into()), mm(o.bottom().into())]),
            size_mm: outline.map(|o| [mm(o.width()), mm(o.height())]),
            thickness_mm: mm(board.design.board_thickness.into()),
            copper: copper.into_iter().map(|layer| board.layer_name(layer)).collect(),
            parts: board.footprints.len(),
            front: board.footprints.iter().filter(|footprint| footprint.layer == F_CU).count(),
            back: board.footprints.iter().filter(|footprint| footprint.layer == B_CU).count(),
            nets: board.nets.iter().skip(1).filter(|name| !name.is_empty()).count(),
            tracks,
            vias,
            zones: board.zones.len(),
            unrouted: design.connectivity().map_or(0, |connectivity| connectivity.unconnected_count(false)),
            drc: status(cache.drc.peek(revision), revision),
        }
    });
    let schematic = design.schematic.as_ref().map(|schematic| {
        let sheets: Vec<SheetRow> = schematic
            .hierarchy
            .iter()
            .enumerate()
            .map(|(index, path)| SheetRow {
                page: path.page_number.clone(),
                path: names.sheet(index).to_owned(),
                symbols: schematic.screens[path.screen].screen.items.iter().filter(|item| matches!(item, SchItem::Symbol(symbol) if !is_power(symbol))).count(),
            })
            .collect();
        SchematicFacts { symbols: sheets.iter().map(|sheet| sheet.symbols).sum(), sheets, erc: status(cache.erc.peek(revision), revision) }
    });
    let mut next = Vec::new();
    if let Some(board) = &board {
        if matches!(board.drc, Status::Unknown(_)) {
            next.push(Hint::new("check", "run DRC on the whole board"));
        }
        if board.unrouted > 0 {
            next.push(Hint::new("find", "list the nets with unrouted connections").arg("kind", "net").arg("fields", serde_json::json!(["net", "unrouted"])));
        }
        if schematic.as_ref().is_some_and(|schematic| matches!(schematic.erc, Status::Unknown(_))) {
            next.push(Hint::new("check", "run ERC").arg("erc", true));
        }
        next.push(Hint::new("summary", "look at one part, pad or net").arg("of", "<REF|REF.PAD|NET>"));
        next.push(Hint::new("render", "see the board"));
    } else if schematic.is_some() {
        next.push(Hint::new("check", "run ERC").arg("erc", true));
        next.push(Hint::new("find", "list the symbols").arg("kind", "symbol"));
    }
    Summary {
        project: engine.project.as_ref().map_or_else(|| design.dir.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned()), |project| project.name.clone()),
        revision,
        unsaved: engine.modified().iter().map(|&doc| design.name(doc)).collect(),
        board,
        schematic,
        load_errors: engine.load_errors(),
        next,
    }
}

fn is_power(symbol: &crate::sch::symbol::Symbol) -> bool {
    symbol.fields.iter().any(|field| field.id == FieldId::Reference && field.text.text.starts_with('#'))
}

pub fn outline(board: &Board) -> Option<Box2I> {
    let footprint_edges = board.footprints.iter().flat_map(|footprint| footprint.drawings.iter().map(move |drawing| (Some(&**footprint), drawing)));
    let edges = board.drawings.iter().map(|drawing| (None, drawing)).chain(footprint_edges).filter(|(_, drawing)| drawing.layer() == EDGE_CUTS);
    let mut bbox: Option<Box2I> = None;
    for (footprint, drawing) in edges {
        if let (Drawing::Shape(_), Some(item)) = (drawing, drawing_bbox(board, footprint, drawing)) {
            match bbox.as_mut() {
                Some(bbox) => {
                    bbox.merge(&item);
                }
                None => bbox = Some(item),
            }
        }
    }
    bbox
}

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum Inspected {
    Part(PartFacts),
    Pad(PadFacts),
    Net(NetFacts),
    Symbol(SymbolFacts),
}

#[derive(Debug, Clone, Serialize)]
pub struct PartFacts {
    pub part: String,
    pub value: String,
    pub footprint: String,
    pub x: f64,
    pub y: f64,
    pub rot: f64,
    pub side: String,
    pub dnp: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    pub pads: Vec<PadRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PadRow {
    pub pad: String,
    pub net: String,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PadFacts {
    pub pad: String,
    pub net: String,
    pub x: f64,
    pub y: f64,
    pub shape: String,
    pub size_mm: [f64; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drill_mm: Option<f64>,
    pub layers: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NetFacts {
    pub net: String,
    pub class: String,
    pub unrouted: usize,
    pub tracks: usize,
    pub vias: usize,
    pub length_mm: f64,
    pub pads: Vec<PadRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SymbolFacts {
    pub symbol: String,
    pub value: String,
    pub lib: String,
    pub sheet: String,
    pub x: f64,
    pub y: f64,
}

pub fn inspect(engine: &Engine, names: &Names, target: &str) -> Result<(Inspected, Vec<Hint>), AxError> {
    let design = engine.design();
    let Some((_, board)) = &design.board else {
        return inspect_symbol(engine, names, target);
    };
    if names.is_part(target) {
        let footprint = &board.footprints[names.part(target)? as usize];
        let pads = footprint
            .pads
            .iter()
            .map(|pad| PadRow { pad: format!("{target}.{}", pad.number), net: board.net_name(pad.net).to_owned(), x: mm(pad.pos.x.into()), y: mm(pad.pos.y.into()) })
            .collect();
        let sheet = names.symbols(target).ok().and_then(|symbols| symbols.first()).map(|symbol| names.sheet(symbol.sheet).to_owned());
        let facts = PartFacts {
            part: target.to_owned(),
            value: footprint.value().to_owned(),
            footprint: footprint.fpid.format(),
            x: mm(footprint.pos.x.into()),
            y: mm(footprint.pos.y.into()),
            rot: footprint.orient.degrees(),
            side: if footprint.layer == B_CU { "back" } else { "front" }.to_owned(),
            dnp: footprint.is_dnp(),
            sheet,
            pads,
        };
        let next = vec![
            Hint::new("find", "the parts around it").arg("near", target).arg("radius", 3),
            Hint::new("check", "DRC around it").arg("parts", serde_json::json!([target])),
            Hint::new("render", "see it").arg("focus", target),
        ];
        return Ok((Inspected::Part(facts), next));
    }
    if names.is_net(target) {
        let code = names.net(target)?;
        let stats = net_stats(engine, board);
        let slot = code as usize;
        let mut pads = Vec::new();
        for footprint in board.footprints.iter() {
            for pad in footprint.pads.iter().filter(|pad| pad.net == code) {
                pads.push(PadRow { pad: format!("{}.{}", footprint.reference(), pad.number), net: target.to_owned(), x: mm(pad.pos.x.into()), y: mm(pad.pos.y.into()) });
            }
        }
        let facts = NetFacts {
            net: target.to_owned(),
            class: net_class(engine, target),
            unrouted: stats.unrouted[slot],
            tracks: stats.tracks[slot],
            vias: stats.vias[slot],
            length_mm: mm(stats.length[slot].round() as i64),
            pads,
        };
        let next = vec![Hint::new("render", "see the net").arg("focus", target), Hint::new("find", "its tracks").arg("kind", "track").arg("net", target)];
        return Ok((Inspected::Net(facts), next));
    }
    if target.contains('.') && names.is_part(target.rsplit_once('.').map_or("", |(reference, _)| reference)) {
        let (footprint, pads) = names.pads(board, target)?;
        let pad = &board.footprints[footprint as usize].pads[pads[0] as usize];
        let layer = pad.padstack.layer_set.seq().into_iter().find(|layer| layer.is_copper()).unwrap_or(F_CU);
        let size = pad.size(layer);
        let drill = pad.padstack.drill.size.x;
        let facts = PadFacts {
            pad: target.to_owned(),
            net: board.net_name(pad.net).to_owned(),
            x: mm(pad.pos.x.into()),
            y: mm(pad.pos.y.into()),
            shape: shape_name(pad.shape(layer)).to_owned(),
            size_mm: [mm(size.x.into()), mm(size.y.into())],
            drill_mm: (drill > 0).then(|| mm(drill.into())),
            layers: pad.padstack.layer_set.seq().into_iter().filter(|layer| layer.is_copper()).map(|layer| board.layer_name(layer)).collect(),
        };
        let next = vec![Hint::new("find", "what is close to the pad").arg("near", target).arg("radius", 1)];
        return Ok((Inspected::Pad(facts), next));
    }
    if names.is_symbol(target) {
        return inspect_symbol(engine, names, target);
    }
    Err(AxError::new(Fault::NotFound, Some(target), "no part, pad, net or symbol has this name", "find {ref: \"U*\"} lists parts, find {kind: net} lists nets"))
}

fn inspect_symbol(engine: &Engine, names: &Names, target: &str) -> Result<(Inspected, Vec<Hint>), AxError> {
    let schematic = engine.design().schematic.as_ref().ok_or_else(AxError::no_schematic)?;
    let at = &names.symbols(target)?[0];
    let SchItem::Symbol(symbol) = &schematic.screens[at.screen].screen.items[at.item] else { unreachable!("the index names a symbol") };
    let value = symbol.fields.iter().find(|field| field.id == FieldId::Value).map_or_else(String::new, |field| field.text.text.clone());
    let facts = SymbolFacts {
        symbol: target.to_owned(),
        value,
        lib: symbol.lib_id.format(),
        sheet: names.sheet(at.sheet).to_owned(),
        x: sch_mm(symbol.position.x.into()),
        y: sch_mm(symbol.position.y.into()),
    };
    Ok((Inspected::Symbol(facts), vec![Hint::new("check", "run ERC").arg("erc", true)]))
}

fn shape_name(shape: PadShape) -> &'static str {
    match shape {
        PadShape::Circle => "circle",
        PadShape::Rectangle => "rect",
        PadShape::Oval => "oval",
        PadShape::Trapezoid => "trapezoid",
        PadShape::RoundRect => "roundrect",
        PadShape::ChamferedRect => "chamfered rect",
        PadShape::Custom => "custom",
    }
}
