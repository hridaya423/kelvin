use std::collections::{HashMap, HashSet};

use kelvin_engine::core::{DocId, Engine};
use kelvin_engine::kiid::Kiid;
use kelvin_engine::geom::V2;
use kelvin_engine::pcb::expr::item::ItemId;
use kelvin_engine::pcb::item_bbox::pad_bbox;
use kelvin_engine::pcb::layer::PcbLayerId;
use kelvin_engine::pcb::track::BoardTrack;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::error::Failure;
use crate::policy::Permission;

fn query(engine: &Engine, name: &str, args: Value) -> Result<Value, Failure> {
    engine.query(name, &args).map_err(|error| Failure::new("query failed", name, error.to_string(), format!("kelvin.help({name:?}) lists the arguments")))
}

fn take_list(value: &mut Value, key: &str) -> Vec<Value> {
    match value[key].take() {
        Value::Array(list) => list,
        _ => Vec::new(),
    }
}

pub fn documents(engine: &Engine) -> Result<Vec<Value>, Failure> {
    Ok(take_list(&mut query(engine, "summary", json!({}))?, "documents"))
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemFilter {
    document: Option<String>,
    kind: Option<String>,
    r#box: Option<[i64; 4]>,
}

const SCHEMATIC_ONLY: &[&str] = &["symbol", "sheet", "junction", "no_connect", "bus_entry", "wire", "bus", "label", "global_label", "hierarchical_label", "netclass_flag"];

pub fn item_documents(engine: &Engine, filter: &ItemFilter) -> Result<Vec<(String, String)>, Failure> {
    let all: Vec<(String, String)> = documents(engine)?
        .iter()
        .filter_map(|doc| Some((doc["document"].as_str()?.to_string(), doc["kind"].as_str()?.to_string())))
        .collect();
    let of_kind = |kind: &str| -> Vec<(String, String)> { all.iter().filter(|(_, own)| own == kind).cloned().collect() };
    let schematic_kind = filter.kind.as_deref().is_some_and(|kind| SCHEMATIC_ONLY.contains(&kind));
    Ok(match filter.document.as_deref() {
        Some(kind @ ("board" | "schematic")) => of_kind(kind),
        Some(name) => vec![all.iter().find(|(own, _)| own == name).cloned().unwrap_or_else(|| (name.to_string(), String::new()))],
        None if schematic_kind => of_kind("schematic"),
        None => Some(of_kind("board")).filter(|boards| !boards.is_empty()).unwrap_or_else(|| of_kind("schematic")),
    })
}

pub fn document_of(engine: &Engine, id: &str) -> Permission {
    let design = engine.design();
    let on_sheet = Kiid::parse(id).is_some_and(|id| design.documents().into_iter().any(|doc| matches!(doc, DocId::Screen(_)) && design.locate(doc, id).is_some()));
    if on_sheet { Permission::SchematicRead } else { Permission::BoardRead }
}

pub fn items(engine: &Engine, filter: ItemFilter) -> Result<Vec<Value>, Failure> {
    let mut found = Vec::new();
    for (name, _) in item_documents(engine, &filter)? {
        let mut args = json!({ "document": name, "limit": i32::MAX });
        if let Some(kind) = &filter.kind {
            args["kind"] = json!(kind);
        }
        if let Some(area) = filter.r#box {
            args["box"] = json!(area);
        }
        for mut item in take_list(&mut query(engine, "items", args)?, "items") {
            item["document"] = json!(name);
            found.push(item);
        }
    }
    Ok(found)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartKind {
    Footprint,
    Symbol,
}

impl PartKind {
    fn name(self) -> &'static str {
        match self {
            PartKind::Footprint => "footprint",
            PartKind::Symbol => "symbol",
        }
    }
}

pub fn wanted(refs: &Value) -> Result<Vec<String>, Failure> {
    let split = |text: &str| text.split([',', ' ']).filter(|part| !part.is_empty()).map(str::to_string).collect::<Vec<_>>();
    match refs {
        Value::String(text) => Ok(split(text)),
        Value::Array(list) => list
            .iter()
            .map(|value| value.as_str().map(str::to_string).ok_or_else(|| Failure::new("bad arguments", "references", format!("expected a reference, found {value}"), "")))
            .collect(),
        other => Err(Failure::new("bad arguments", "references", format!("expected \"R1\", \"R*,C3\" or a list, found {other}"), "")),
    }
}

pub fn matches(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().map(|c| c.to_ascii_uppercase()).collect();
    let text: Vec<char> = text.chars().map(|c| c.to_ascii_uppercase()).collect();
    let (mut p, mut t, mut star, mut resume) = (0, 0, None, 0);
    while t < text.len() {
        if p < pattern.len() && pattern[p] == '*' {
            star = Some(p);
            resume = t;
            p += 1;
        } else if p < pattern.len() && (pattern[p] == '?' || pattern[p] == text[t]) {
            p += 1;
            t += 1;
        } else if let Some(at) = star {
            p = at + 1;
            resume += 1;
            t = resume;
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|&c| c == '*')
}

pub fn parts(engine: &Engine, kind: PartKind, refs: Option<&[String]>) -> Result<Vec<Value>, Failure> {
    let mut listed = query(engine, "components", json!({}))?;
    let list = take_list(&mut listed, if kind == PartKind::Footprint { "footprints" } else { "symbols" });
    let Some(refs) = refs else { return Ok(list) };
    let reference = |part: &Value| part["reference"].as_str().unwrap_or_default().to_string();
    let mut chosen = vec![false; list.len()];
    for pattern in refs {
        let mut hit = false;
        for (index, part) in list.iter().enumerate() {
            if matches(pattern, &reference(part)) {
                chosen[index] = true;
                hit = true;
            }
        }
        if !hit && !pattern.contains(['*', '?']) {
            let prefix = pattern.trim_end_matches(|c: char| c.is_ascii_digit());
            let near: Vec<String> = list.iter().map(reference).filter(|other| other.trim_end_matches(|c: char| c.is_ascii_digit()).eq_ignore_ascii_case(prefix)).take(8).collect();
            let hint = match near.is_empty() {
                true => format!("kelvin.{}s() lists them", kind.name()),
                false => format!("similar references: {}", near.join(", ")),
            };
            return Err(Failure::new(&format!("no {} has this reference", kind.name()), pattern.clone(), format!("the design has {} {}s", list.len(), kind.name()), hint));
        }
    }
    Ok(list.into_iter().zip(chosen).filter_map(|(part, chosen)| chosen.then_some(part)).collect())
}

pub fn properties(engine: &Engine, id: &str) -> Result<Value, Failure> {
    let mut listed = query(engine, "item.properties", json!({ "id": id }))?;
    let mut out = Map::new();
    for mut property in take_list(&mut listed, "properties") {
        let Some(name) = property["name"].as_str().map(str::to_string) else { continue };
        let mut value = property["value"].take();
        if let Some(choice) = value.as_object_mut().and_then(|object| object.remove("name")) {
            value = choice;
        }
        out.insert(name, value);
    }
    Ok(Value::Object(out))
}

pub fn zones_at(engine: &Engine, points: &[[i64; 2]]) -> Result<Value, Failure> {
    let Some((_, board)) = engine.design().board.as_ref() else {
        return Err(Failure::new("no board", "kelvin.board.zonesAt", "the open design has no board", ""));
    };
    let coordinate = |value: i64| i32::try_from(value).map_err(|_| Failure::new("bad arguments", "kelvin.board.zonesAt", format!("{value} is out of range"), "lengths are in nanometres"));
    let zones: Vec<_> = board.zones.iter().filter(|zone| !zone.is_rule_area).map(|zone| (zone, zone.layers.copper_only().seq())).collect();
    points
        .iter()
        .map(|&[x, y]| {
            let at = V2::new(coordinate(x)?, coordinate(y)?);
            let mut covering = Vec::new();
            for (zone, layers) in &zones {
                for &layer in layers {
                    if zone.hit_test_filled_area(layer, at, 0) {
                        covering.push(json!({ "net": board.net_name(zone.net.max(0)), "layer": layer.standard_name() }));
                    }
                }
            }
            Ok(Value::Array(covering))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Value::Array)
}

const CELL: i32 = 2_000_000;

pub fn pads(engine: &Engine, refs: Option<&[String]>) -> Result<Vec<Value>, Failure> {
    let wanted = parts(engine, PartKind::Footprint, refs)?;
    let Some((_, board)) = engine.design().board.as_ref() else { return Ok(Vec::new()) };
    let mut ends: HashMap<(i32, i32), Vec<(V2, i32, Option<PcbLayerId>)>> = HashMap::new();
    let mut end = |at: V2, net: i32, layer: Option<PcbLayerId>| ends.entry((at.x.div_euclid(CELL), at.y.div_euclid(CELL))).or_default().push((at, net, layer));
    for track in &board.tracks {
        match track {
            BoardTrack::Track(track) => {
                end(track.start, track.net, Some(track.layer));
                end(track.end, track.net, Some(track.layer));
            }
            BoardTrack::Via(via) => end(via.pos, via.net, None),
        }
    }
    let ids: HashSet<&str> = wanted.iter().filter_map(|part| part["id"].as_str()).collect();
    let mut out = Vec::new();
    for footprint in board.footprints.iter().filter(|footprint| ids.contains(footprint.uuid.to_string().as_str())) {
        for pad in &footprint.pads {
            let area = pad_bbox(pad, board.design.max_error);
            let (low, high) = (area.origin(), area.end());
            let mut connected = 0;
            for x in low.x.div_euclid(CELL)..=high.x.div_euclid(CELL) {
                for y in low.y.div_euclid(CELL)..=high.y.div_euclid(CELL) {
                    for &(at, net, layer) in ends.get(&(x, y)).into_iter().flatten() {
                        let reaches = net == pad.net && layer.is_none_or(|layer| pad.padstack.layer_set.contains(layer));
                        if reaches && pad.hit_test(at, 0, board.design.max_error) {
                            connected += 1;
                        }
                    }
                }
            }
            let layers: Vec<String> = pad.padstack.layer_set.copper_only().seq().into_iter().map(|layer| layer.standard_name()).collect();
            out.push(json!({
                "id": pad.uuid.to_string(),
                "reference": footprint.reference(),
                "number": pad.number,
                "net": board.net_name(pad.net.max(0)),
                "x": pad.pos.x,
                "y": pad.pos.y,
                "layers": layers,
                "tracks": connected,
            }));
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    Drc,
    Erc,
}

pub fn report(engine: &Engine, check: Check, options: Value) -> Result<Value, Failure> {
    let name = match check {
        Check::Drc => "drc.markers",
        Check::Erc => "erc.markers",
    };
    let mut report = query(engine, name, if options.is_null() { json!({}) } else { options })?;
    let mut pages = take_list(&mut report, "pages").into_iter().map(|mut page| {
        take_list(&mut page, "markers")
            .into_iter()
            .map(|mut marker| {
                let mut key = marker["key"].as_str().unwrap_or_default().split('|');
                let rule = key.next().unwrap_or_default().to_string();
                let at: Vec<f64> = key.take(2).filter_map(|part| part.parse::<i64>().ok()).map(|iu| iu as f64 / 1e4).collect();
                let mut items = marker["items"].take();
                if let (Check::Drc, Some(items)) = (check, items.as_array_mut()) {
                    items.iter_mut().for_each(|item| place(engine, item));
                }
                let mut violation = json!({ "rule": rule, "severity": marker["severity"].take(), "text": marker["text"].take(), "items": items });
                if let (Check::Erc, [x, y]) = (check, at.as_slice()) {
                    violation["at"] = json!([x, y]);
                }
                violation
            })
            .collect::<Vec<_>>()
    });
    let mut next = || pages.next().unwrap_or_default();
    let (violations, unconnected, parity) = (next(), next(), next());
    Ok(json!({
        "errors": report["errors"],
        "warnings": report["warnings"],
        "exclusions": report["exclusions"],
        "violations": violations,
        "unconnected": unconnected,
        "parity": parity,
    }))
}

fn place(engine: &Engine, item: &mut Value) {
    let Some(uuid) = item["id"].as_str().and_then(Kiid::parse) else { return };
    let mm = |nm: i32| (f64::from(nm) / 1e3).round() / 1e3;
    let Some((_, board)) = engine.design().board.as_ref() else { return };
    let found = engine.board_item(&uuid);
    if let Some(ItemId::Track(index)) = found {
        if let Some(BoardTrack::Track(segment)) = board.tracks.get(index as usize) {
            item["from"] = json!([mm(segment.start.x), mm(segment.start.y)]);
            item["to"] = json!([mm(segment.end.x), mm(segment.end.y)]);
            item["width"] = json!(mm(segment.width));
            return;
        }
    }
    if let Ok(listed) = properties(engine, &uuid.to_string()) {
        if let (Some(x), Some(y)) = (listed["Position X"].as_i64(), listed["Position Y"].as_i64()) {
            item["at"] = json!([mm(x as i32), mm(y as i32)]);
        }
    }
    if let Some(bbox) = found.and_then(|found| engine.ax().item_box(found)) {
        item["box"] = json!([mm(bbox.left()), mm(bbox.top()), mm(bbox.right()), mm(bbox.bottom())]);
    }
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn globs_match_references() {
        for (pattern, reference, expected) in [("R1", "r1", true), ("R1", "R10", false), ("R*", "R10", true), ("*1", "C1", true), ("C?", "C12", false), ("U*A*", "U3A", true)] {
            assert_eq!(matches(pattern, reference), expected, "{pattern} {reference}");
        }
    }
}
