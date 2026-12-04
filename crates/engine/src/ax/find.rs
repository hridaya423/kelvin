use serde::ser::SerializeMap;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;

use crate::core::Engine;
use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::pcb::board::Board;
use crate::pcb::board_bbox::zone_bbox;
use crate::pcb::drc::describe::track_length;
use crate::pcb::item_bbox::{pad_bbox, track_bbox};
use crate::pcb::layer::{B_CU, PcbLayerId};
use crate::pcb::track::BoardTrack;
use crate::sch::field::FieldId;
use crate::sch::screen::SchItem;

use super::error::{AxError, Fault};
use super::names::{Names, layer, natural, pad_name};
use super::{Hint, mm, nm, sch_mm};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Part,
    Symbol,
    Pad,
    Net,
    Track,
    Via,
    Zone,
}

impl Kind {
    fn plural(self) -> &'static str {
        match self {
            Kind::Part => "parts",
            Kind::Symbol => "symbols",
            Kind::Pad => "pads",
            Kind::Net => "nets",
            Kind::Track => "tracks",
            Kind::Via => "vias",
            Kind::Zone => "zones",
        }
    }

    pub fn fields(self) -> (&'static [&'static str], &'static [&'static str]) {
        match self {
            Kind::Part => (&["ref", "value", "x", "y", "side"], &["footprint", "rot", "pads", "dnp", "id"]),
            Kind::Symbol => (&["ref", "value", "sheet"], &["lib", "x", "y", "unit", "dnp", "id"]),
            Kind::Pad => (&["pad", "net", "x", "y"], &["type", "layers", "id"]),
            Kind::Net => (&["net", "pads", "unrouted"], &["class", "tracks", "vias", "length"]),
            Kind::Track => (&["id", "net", "layer", "width", "x1", "y1", "x2", "y2"], &["length"]),
            Kind::Via => (&["id", "net", "x", "y", "size", "drill"], &[]),
            Kind::Zone => (&["id", "net", "layers", "priority"], &["name", "keepout"]),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Place {
    Name(String),
    Point([f64; 2]),
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    #[serde(default)]
    pub kind: Option<Kind>,
    #[serde(default, rename = "ref")]
    pub reference: Option<String>,
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub net: Option<String>,
    #[serde(default)]
    pub layer: Option<String>,
    #[serde(default)]
    pub near: Option<Place>,
    #[serde(default)]
    pub radius: Option<f64>,
    #[serde(default, rename = "box")]
    pub area: Option<[f64; 4]>,
    #[serde(default)]
    pub fields: Vec<String>,
    #[serde(default)]
    pub limit: Option<usize>,
}

pub const DEFAULT_LIMIT: usize = 50;
pub const DEFAULT_RADIUS_MM: f64 = 5.0;

#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Text(String),
    Number(f64),
    Count(usize),
    Flag(bool),
}

impl Serialize for Cell {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Cell::Text(text) => serializer.serialize_str(text),
            Cell::Number(number) => serializer.serialize_f64(*number),
            Cell::Count(count) => serializer.serialize_u64(*count as u64),
            Cell::Flag(flag) => serializer.serialize_bool(*flag),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row(pub Vec<(&'static str, Cell)>);

impl Serialize for Row {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (key, value) in &self.0 {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub kind: Kind,
    pub matches: usize,
    pub rows: Vec<Row>,
    pub next: Vec<Hint>,
}

impl Serialize for Found {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("matches", &self.matches)?;
        if self.rows.len() < self.matches {
            map.serialize_entry("showing", &format!("{} of {}", self.rows.len(), self.matches))?;
        }
        if !self.rows.is_empty() {
            map.serialize_entry(self.kind.plural(), &self.rows)?;
        }
        map.end()
    }
}

struct Candidate {
    distance: Option<i64>,
    row: Vec<(&'static str, Cell)>,
}

struct Filter<'a> {
    reference: Option<Glob<'a>>,
    value: Option<Glob<'a>>,
    net: Option<Glob<'a>>,
    layer: Option<PcbLayerId>,
    area: Option<Box2I>,
    near: Option<(Box2I, i64)>,
}

pub fn find(engine: &Engine, names: &Names, query: &Query) -> Result<Found, AxError> {
    let kind = query.kind.unwrap_or_default();
    let (defaults, extras) = kind.fields();
    for field in &query.fields {
        if !defaults.contains(&field.as_str()) && !extras.contains(&field.as_str()) && field != "dist" {
            let all: Vec<&str> = defaults.iter().chain(extras).copied().collect();
            return Err(AxError::argument("fields", format!("{field:?} is not a field of a {} row", kind.plural().trim_end_matches('s')), format!("the fields are {}", all.join(", "))));
        }
    }
    let limit = query.limit.unwrap_or(DEFAULT_LIMIT);
    let mut candidates = match kind {
        Kind::Symbol => symbols(engine, names, query)?,
        kind => {
            let board = engine.design().board.as_ref().map(|(_, board)| &**board).ok_or_else(AxError::no_board)?;
            let filter = filter(board, names, query)?;
            match kind {
                Kind::Part => parts(board, names, &filter),
                Kind::Pad => pads(board, &filter),
                Kind::Net => nets(engine, board, &filter),
                Kind::Track | Kind::Via => tracks(board, &filter, kind),
                Kind::Zone => zones(board, &filter),
                Kind::Symbol => unreachable!("symbols are listed above"),
            }
        }
    };
    if let Some(Place::Name(target)) = &query.near {
        candidates.retain(|candidate| !candidate.row.iter().any(|(field, cell)| matches!((*field, cell), ("ref" | "pad", Cell::Text(text)) if text == target)));
    }
    if query.near.is_some() {
        candidates.sort_by_key(|candidate| candidate.distance.unwrap_or(i64::MAX));
    }
    let matches = candidates.len();
    let wanted: Vec<&str> = if query.fields.is_empty() { defaults.to_vec() } else { query.fields.iter().map(String::as_str).collect() };
    let rows = candidates
        .into_iter()
        .take(limit)
        .map(|candidate| {
            let mut row: Vec<(&'static str, Cell)> = Vec::new();
            for field in &wanted {
                if let Some((name, value)) = candidate.row.iter().find(|(name, _)| name == field) {
                    row.push((name, value.clone()));
                }
            }
            if let Some(distance) = candidate.distance.filter(|_| !wanted.contains(&"dist")) {
                row.push(("dist", Cell::Number(mm(distance))));
            }
            Row(row)
        })
        .collect();
    let mut next = Vec::new();
    if matches == 0 {
        next.push(Hint::new("find", "list every item of this kind").arg("kind", kind.plural().trim_end_matches('s')));
    } else if matches > limit {
        let mut hint = Hint::new("find", "the same query with a higher limit");
        hint.args = query_args(query, kind);
        hint.args.push(("limit", Value::from(limit.saturating_mul(4))));
        next.push(hint);
    }
    Ok(Found { kind, matches, rows, next })
}

fn query_args(query: &Query, kind: Kind) -> Vec<(&'static str, Value)> {
    let mut args: Vec<(&'static str, Value)> = vec![("kind", Value::from(kind.plural().trim_end_matches('s')))];
    let texts = [("ref", &query.reference), ("value", &query.value), ("net", &query.net), ("layer", &query.layer)];
    args.extend(texts.into_iter().filter_map(|(name, text)| text.as_ref().map(|text| (name, Value::from(text.as_str())))));
    match &query.near {
        Some(Place::Name(name)) => args.push(("near", Value::from(name.as_str()))),
        Some(Place::Point(point)) => args.push(("near", serde_json::json!(point))),
        None => {}
    }
    args.extend(query.radius.map(|radius| ("radius", Value::from(radius))));
    args.extend(query.area.map(|area| ("box", serde_json::json!(area))));
    if !query.fields.is_empty() {
        args.push(("fields", serde_json::json!(query.fields)));
    }
    args
}

#[derive(Debug, Clone, PartialEq)]
pub struct Around {
    pub near: String,
    pub radius_mm: f64,
    pub found: Vec<Found>,
    pub next: Vec<Hint>,
}

impl Serialize for Around {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("near", &self.near)?;
        map.serialize_entry("radius_mm", &self.radius_mm)?;
        if self.found.iter().all(|found| found.matches == 0) {
            map.serialize_entry("matches", &0)?;
        }
        for found in self.found.iter().filter(|found| found.matches > 0) {
            if found.rows.len() < found.matches {
                map.serialize_entry(&format!("{}_showing", found.kind.plural()), &format!("{} of {}", found.rows.len(), found.matches))?;
            }
            map.serialize_entry(found.kind.plural(), &found.rows)?;
        }
        map.end()
    }
}

pub fn near(engine: &Engine, names: &Names, place: &Place, radius_mm: f64, limit: usize) -> Result<Around, AxError> {
    let own = match place {
        Place::Name(name) if names.is_part(name) => Some(name.as_str()),
        _ => None,
    };
    let mut found = Vec::new();
    for kind in [Kind::Part, Kind::Pad, Kind::Track, Kind::Via, Kind::Zone] {
        let query = Query { kind: Some(kind), near: Some(place.clone()), radius: Some(radius_mm), limit: Some(usize::MAX), ..Query::default() };
        let mut all = find(engine, names, &query)?;
        all.rows.retain(|row| match (own, row.0.first()) {
            (Some(own), Some(("ref", Cell::Text(reference)))) => reference != own,
            (Some(own), Some(("pad", Cell::Text(pad)))) => pad.rsplit_once('.').is_none_or(|(reference, _)| reference != own),
            _ => true,
        });
        all.matches = all.rows.len();
        all.rows.truncate(limit);
        found.push(all);
    }
    let name = match place {
        Place::Name(name) => name.clone(),
        Place::Point([x, y]) => format!("{x},{y}"),
    };
    let mut next = vec![Hint::new("check", "DRC in this neighbourhood").arg("near", name.clone()).arg("radius", radius_mm)];
    if own.is_some() {
        next.push(Hint::new("render", "see the neighbourhood").arg("focus", name.clone()));
    }
    Ok(Around { near: name, radius_mm, found, next })
}

pub fn net_box(board: &Board, names: &Names, net: &str) -> Result<Box2I, AxError> {
    let code = names.net(net)?;
    let mut bbox: Option<Box2I> = None;
    let mut grow = |item: Box2I| match bbox.as_mut() {
        Some(bbox) => {
            bbox.merge(&item);
        }
        None => bbox = Some(item),
    };
    for pad in board.footprints.iter().flat_map(|footprint| &footprint.pads).filter(|pad| pad.net == code) {
        grow(pad_bbox(pad, board.design.max_error));
    }
    for track in board.tracks.iter().filter(|track| net_of(track) == code) {
        grow(track_bbox(board, track));
    }
    bbox.ok_or_else(|| AxError::new(Fault::NotFound, Some(net), "the net has no pad and no track", "summary {of: NET} shows what the net holds"))
}

fn filter<'a>(board: &Board, names: &Names, query: &'a Query) -> Result<Filter<'a>, AxError> {
    let area = query.area.map(|[x1, y1, x2, y2]| Box2I::by_corners(V2::new(nm(x1.min(x2)), nm(y1.min(y2))), V2::new(nm(x1.max(x2)), nm(y1.max(y2)))));
    let near = match &query.near {
        Some(place) => {
            let radius = query.radius.unwrap_or(DEFAULT_RADIUS_MM);
            if !(radius >= 0.0) {
                return Err(AxError::argument("radius", "the radius is a distance in mm, 0 or more", "pass radius: 5 for 5 mm"));
            }
            Some((place_box(board, names, place)?, i64::from(nm(radius))))
        }
        None if query.radius.is_some() => return Err(AxError::argument("radius", "radius needs near", "pass near: \"U1\" or near: [x, y] with it")),
        None => None,
    };
    Ok(Filter {
        reference: query.reference.as_deref().map(Glob),
        value: query.value.as_deref().map(Glob),
        net: query.net.as_deref().map(Glob),
        layer: query.layer.as_deref().map(|name| layer(board, name)).transpose()?,
        area,
        near,
    })
}

pub fn place_box(board: &Board, names: &Names, place: &Place) -> Result<Box2I, AxError> {
    match place {
        Place::Point([x, y]) => Ok(Box2I::by_corners(V2::new(nm(*x), nm(*y)), V2::new(nm(*x), nm(*y)))),
        Place::Name(name) if names.is_part(name) => Ok(names.part_boxes(board)[names.part(name)? as usize]),
        Place::Name(name) if name.contains('.') => {
            let (footprint, pads) = names.pads(board, name)?;
            let footprint = &board.footprints[footprint as usize];
            let mut bbox = pad_bbox(&footprint.pads[pads[0] as usize], board.design.max_error);
            for &pad in &pads[1..] {
                bbox.merge(&pad_bbox(&footprint.pads[pad as usize], board.design.max_error));
            }
            Ok(bbox)
        }
        Place::Name(name) => Err(names.part(name).err().unwrap_or_else(|| AxError::new(Fault::NotFound, Some(name), "no part has this reference", "find {kind: part} lists the parts"))),
    }
}

impl Filter<'_> {
    fn keep(&self, bbox: &Box2I, distance: impl FnOnce(&Box2I) -> i64) -> Option<Option<i64>> {
        if self.area.is_some_and(|area| !area.intersects(bbox)) {
            return None;
        }
        match self.near {
            Some((target, radius)) => {
                let distance = distance(&target);
                (distance <= radius).then_some(Some(distance))
            }
            None => Some(None),
        }
    }
}

fn parts(board: &Board, names: &Names, filter: &Filter) -> Vec<Candidate> {
    let boxes = names.part_boxes(board);
    board
        .footprints
        .iter()
        .enumerate()
        .filter(|(_, footprint)| filter.reference.as_ref().is_none_or(|glob| glob.matches(footprint.reference())))
        .filter(|(_, footprint)| filter.value.as_ref().is_none_or(|glob| glob.matches(footprint.value())))
        .filter(|(_, footprint)| filter.layer.is_none_or(|layer| footprint.layer == layer))
        .filter(|(_, footprint)| filter.net.as_ref().is_none_or(|glob| footprint.pads.iter().any(|pad| glob.matches(board.net_name(pad.net)))))
        .filter_map(|(index, footprint)| {
            let bbox = boxes[index];
            let distance = filter.keep(&bbox, |target| target.distance_box(&bbox))?;
            let row = vec![
                ("ref", Cell::Text(footprint.reference().to_owned())),
                ("value", Cell::Text(footprint.value().to_owned())),
                ("x", Cell::Number(mm(footprint.pos.x.into()))),
                ("y", Cell::Number(mm(footprint.pos.y.into()))),
                ("side", Cell::Text(if footprint.layer == B_CU { "back" } else { "front" }.to_owned())),
                ("footprint", Cell::Text(footprint.fpid.format())),
                ("rot", Cell::Number(footprint.orient.degrees())),
                ("pads", Cell::Count(footprint.pads.len())),
                ("dnp", Cell::Flag(footprint.is_dnp())),
                ("id", Cell::Text(footprint.uuid.to_string())),
            ];
            Some(Candidate { distance, row })
        })
        .collect()
}

fn pads(board: &Board, filter: &Filter) -> Vec<Candidate> {
    let mut found = Vec::new();
    for footprint in board.footprints.iter() {
        let reference = footprint.reference();
        if filter.value.as_ref().is_some_and(|glob| !glob.matches(footprint.value())) {
            continue;
        }
        for pad in &footprint.pads {
            let name = pad_name(reference, &pad.number);
            let referenced = filter.reference.as_ref().is_none_or(|glob| if glob.0.contains('.') { glob.matches(&name) } else { glob.matches(reference) });
            let net = board.net_name(pad.net);
            if !referenced || filter.net.as_ref().is_some_and(|glob| !glob.matches(net)) || filter.layer.is_some_and(|layer| !pad.is_on_layer(layer)) {
                continue;
            }
            let bbox = pad_bbox(pad, board.design.max_error);
            let Some(distance) = filter.keep(&bbox, |target| target.distance_box(&bbox)) else { continue };
            let layers: Vec<String> = pad.padstack.layer_set.seq().into_iter().filter(|layer| layer.is_copper()).map(|layer| board.layer_name(layer)).collect();
            let row = vec![
                ("pad", Cell::Text(name)),
                ("net", Cell::Text(net.to_owned())),
                ("x", Cell::Number(mm(pad.pos.x.into()))),
                ("y", Cell::Number(mm(pad.pos.y.into()))),
                ("type", Cell::Text(format!("{:?}", pad.attribute).to_lowercase())),
                ("layers", Cell::Text(layers.join(" "))),
                ("id", Cell::Text(pad.uuid.to_string())),
            ];
            found.push(Candidate { distance, row });
        }
    }
    found
}

pub struct NetStats {
    pub pads: Vec<usize>,
    pub tracks: Vec<usize>,
    pub vias: Vec<usize>,
    pub length: Vec<f64>,
    pub unrouted: Vec<usize>,
}

pub fn net_stats(engine: &Engine, board: &Board) -> NetStats {
    let count = board.nets.len();
    let mut stats = NetStats { pads: vec![0; count], tracks: vec![0; count], vias: vec![0; count], length: vec![0.0; count], unrouted: vec![0; count] };
    let slot = |net: i32| usize::try_from(net).ok().filter(|&code| code < count);
    for pad in board.footprints.iter().flat_map(|footprint| &footprint.pads) {
        if let Some(code) = slot(pad.net) {
            stats.pads[code] += 1;
        }
    }
    for track in board.tracks.iter() {
        match track {
            BoardTrack::Track(segment) => {
                if let Some(code) = slot(segment.net) {
                    stats.tracks[code] += 1;
                    stats.length[code] += track_length(segment);
                }
            }
            BoardTrack::Via(via) => {
                if let Some(code) = slot(via.net) {
                    stats.vias[code] += 1;
                }
            }
        }
    }
    for edge in engine.design().connectivity().map(|connectivity| connectivity.unconnected_edges()).unwrap_or_default() {
        if let Some(code) = slot(edge.net) {
            stats.unrouted[code] += 1;
        }
    }
    stats
}

pub fn net_class(engine: &Engine, name: &str) -> String {
    let classes = engine.project.as_ref().map(|project| crate::sch::connectivity::netclass::NetClasses::new(&project.file.net_settings(), std::collections::BTreeMap::new()));
    classes.map_or_else(|| "Default".to_owned(), |classes| classes.effective_name(name))
}

fn nets(engine: &Engine, board: &Board, filter: &Filter) -> Vec<Candidate> {
    let stats = net_stats(engine, board);
    let mut found: Vec<Candidate> = board
        .nets
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(_, name)| !name.is_empty() && filter.net.as_ref().is_none_or(|glob| glob.matches(name)))
        .map(|(code, name)| Candidate {
            distance: None,
            row: vec![
                ("net", Cell::Text(name.clone())),
                ("pads", Cell::Count(stats.pads[code])),
                ("unrouted", Cell::Count(stats.unrouted[code])),
                ("class", Cell::Text(net_class(engine, name))),
                ("tracks", Cell::Count(stats.tracks[code])),
                ("vias", Cell::Count(stats.vias[code])),
                ("length", Cell::Number(mm(stats.length[code].round() as i64))),
            ],
        })
        .collect();
    found.sort_by(|a, b| text_of(&a.row, "net").map(natural).cmp(&text_of(&b.row, "net").map(natural)));
    found
}

fn text_of<'a>(row: &'a [(&'static str, Cell)], field: &str) -> Option<&'a str> {
    row.iter().find(|(name, _)| *name == field).and_then(|(_, cell)| match cell {
        Cell::Text(text) => Some(text.as_str()),
        _ => None,
    })
}

fn tracks(board: &Board, filter: &Filter, kind: Kind) -> Vec<Candidate> {
    board
        .tracks
        .iter()
        .filter(|track| matches!((kind, track), (Kind::Track, BoardTrack::Track(_)) | (Kind::Via, BoardTrack::Via(_))))
        .filter(|track| filter.net.as_ref().is_none_or(|glob| glob.matches(board.net_name(net_of(track)))))
        .filter_map(|track| {
            let bbox = track_bbox(board, track);
            match track {
                BoardTrack::Track(segment) => {
                    if filter.layer.is_some_and(|layer| segment.layer != layer) {
                        return None;
                    }
                    let distance = filter.keep(&bbox, |target| (segment_box_distance(segment.start, segment.end, target) - i64::from(segment.width / 2)).max(0))?;
                    let row = vec![
                        ("id", Cell::Text(segment.uuid.to_string())),
                        ("net", Cell::Text(board.net_name(segment.net).to_owned())),
                        ("layer", Cell::Text(board.layer_name(segment.layer))),
                        ("width", Cell::Number(mm(segment.width.into()))),
                        ("x1", Cell::Number(mm(segment.start.x.into()))),
                        ("y1", Cell::Number(mm(segment.start.y.into()))),
                        ("x2", Cell::Number(mm(segment.end.x.into()))),
                        ("y2", Cell::Number(mm(segment.end.y.into()))),
                        ("length", Cell::Number(mm(track_length(segment).round() as i64))),
                    ];
                    Some(Candidate { distance, row })
                }
                BoardTrack::Via(via) => {
                    if filter.layer.is_some_and(|layer| !via.is_on_layer(layer, board)) {
                        return None;
                    }
                    let size = via.width(crate::pcb::layer::F_CU);
                    let distance = filter.keep(&bbox, |target| (point_box_distance(via.pos, target) - i64::from(size / 2)).max(0))?;
                    let row = vec![
                        ("id", Cell::Text(via.uuid.to_string())),
                        ("net", Cell::Text(board.net_name(via.net).to_owned())),
                        ("x", Cell::Number(mm(via.pos.x.into()))),
                        ("y", Cell::Number(mm(via.pos.y.into()))),
                        ("size", Cell::Number(mm(size.into()))),
                        ("drill", Cell::Number(mm(via.padstack.drill.size.x.into()))),
                    ];
                    Some(Candidate { distance, row })
                }
            }
        })
        .collect()
}

fn net_of(track: &BoardTrack) -> i32 {
    match track {
        BoardTrack::Track(segment) => segment.net,
        BoardTrack::Via(via) => via.net,
    }
}

fn zones(board: &Board, filter: &Filter) -> Vec<Candidate> {
    board
        .zones
        .iter()
        .filter(|zone| filter.net.as_ref().is_none_or(|glob| glob.matches(board.net_name(zone.net))))
        .filter(|zone| filter.layer.is_none_or(|layer| zone.layers.contains(layer)))
        .filter_map(|zone| {
            let bbox = zone_bbox(zone);
            let distance = filter.keep(&bbox, |target| target.distance_box(&bbox))?;
            let layers: Vec<String> = zone.layers.seq().into_iter().map(|layer| board.layer_name(layer)).collect();
            let row = vec![
                ("id", Cell::Text(zone.uuid.to_string())),
                ("net", Cell::Text(board.net_name(zone.net).to_owned())),
                ("layers", Cell::Text(layers.join(" "))),
                ("priority", Cell::Count(zone.priority as usize)),
                ("name", Cell::Text(zone.name.clone())),
                ("keepout", Cell::Flag(zone.is_rule_area)),
            ];
            Some(Candidate { distance, row })
        })
        .collect()
}

fn symbols(engine: &Engine, names: &Names, query: &Query) -> Result<Vec<Candidate>, AxError> {
    let schematic = engine.design().schematic.as_ref().ok_or_else(AxError::no_schematic)?;
    if query.near.is_some() || query.area.is_some() || query.layer.is_some() || query.net.is_some() {
        return Err(AxError::argument("kind", "symbols take ref, value and fields only", "use kind part for places on the board"));
    }
    let reference = query.reference.as_deref().map(Glob);
    let value = query.value.as_deref().map(Glob);
    let mut found = Vec::new();
    for (sheet, path) in schematic.hierarchy.iter().enumerate() {
        for item in &schematic.screens[path.screen].screen.items {
            let SchItem::Symbol(symbol) = item else { continue };
            let field = |id| symbol.fields.iter().find(|field| field.id == id).map_or("", |field| field.text.text.as_str());
            let designator = symbol.instance(&path.path).map_or(field(FieldId::Reference), |instance| instance.reference.as_str());
            if designator.starts_with('#') || reference.as_ref().is_some_and(|glob| !glob.matches(designator)) || value.as_ref().is_some_and(|glob| !glob.matches(field(FieldId::Value))) {
                continue;
            }
            let row = vec![
                ("ref", Cell::Text(designator.to_owned())),
                ("value", Cell::Text(field(FieldId::Value).to_owned())),
                ("sheet", Cell::Text(names.sheet(sheet).to_owned())),
                ("lib", Cell::Text(symbol.lib_id.format())),
                ("x", Cell::Number(sch_mm(symbol.position.x.into()))),
                ("y", Cell::Number(sch_mm(symbol.position.y.into()))),
                ("unit", Cell::Count(symbol.unit.max(0) as usize)),
                ("dnp", Cell::Flag(symbol.dnp)),
                ("id", Cell::Text(symbol.uuid.to_string())),
            ];
            found.push(Candidate { distance: None, row });
        }
    }
    Ok(found)
}

pub fn point_box_distance(p: V2, target: &Box2I) -> i64 {
    let gap = |low: i32, high: i32, at: i32| (i64::from(low) - i64::from(at)).max(i64::from(at) - i64::from(high)).max(0);
    let (dx, dy) = (gap(target.left(), target.right(), p.x), gap(target.top(), target.bottom(), p.y));
    (dx as f64).hypot(dy as f64).round() as i64
}

pub fn segment_box_distance(a: V2, b: V2, target: &Box2I) -> i64 {
    if target.intersects_segment(a, b) || target.contains(a) {
        return 0;
    }
    let corners = [V2::new(target.left(), target.top()), V2::new(target.right(), target.top()), V2::new(target.right(), target.bottom()), V2::new(target.left(), target.bottom())];
    let to_segment = |p: V2| {
        let (ax, ay, bx, by, px, py) = (f64::from(a.x), f64::from(a.y), f64::from(b.x), f64::from(b.y), f64::from(p.x), f64::from(p.y));
        let (dx, dy) = (bx - ax, by - ay);
        let span = dx * dx + dy * dy;
        let t = if span == 0.0 { 0.0 } else { (((px - ax) * dx + (py - ay) * dy) / span).clamp(0.0, 1.0) };
        ((ax + t * dx - px).hypot(ay + t * dy - py)).round() as i64
    };
    let ends = point_box_distance(a, target).min(point_box_distance(b, target));
    corners.into_iter().map(to_segment).fold(ends, i64::min)
}

#[derive(Debug, Clone, Copy)]
pub struct Glob<'a>(pub &'a str);

impl Glob<'_> {
    pub fn matches(&self, text: &str) -> bool {
        let pattern: Vec<char> = self.0.to_lowercase().chars().collect();
        let text: Vec<char> = text.to_lowercase().chars().collect();
        let (mut p, mut t, mut star, mut mark) = (0, 0, None, 0);
        while t < text.len() {
            if p < pattern.len() && (pattern[p] == '?' || pattern[p] == text[t]) {
                p += 1;
                t += 1;
            } else if p < pattern.len() && pattern[p] == '*' {
                star = Some(p);
                mark = t;
                p += 1;
            } else if let Some(s) = star {
                p = s + 1;
                mark += 1;
                t = mark;
            } else {
                return false;
            }
        }
        pattern[p..].iter().all(|&c| c == '*')
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_to_a_box_hold_on_every_side() {
        let target = Box2I::by_corners(V2::new(0, 0), V2::new(10, 10));
        assert_eq!([V2::new(5, 5), V2::new(-3, 5), V2::new(13, 5), V2::new(5, 14), V2::new(13, 14)].map(|p| point_box_distance(p, &target)), [0, 3, 3, 4, 5]);
        assert_eq!(segment_box_distance(V2::new(20, 0), V2::new(20, 10), &target), 10);
        assert_eq!(segment_box_distance(V2::new(-5, 5), V2::new(15, 5), &target), 0);
    }
}
