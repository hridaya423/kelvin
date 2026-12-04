use kelvin_engine::core::Engine;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::error::Failure;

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

pub fn items(engine: &Engine, filter: ItemFilter) -> Result<Vec<Value>, Failure> {
    let all = documents(engine)?;
    let named = |kind: &str| -> Vec<String> {
        all.iter().filter(|doc| doc["kind"] == kind).filter_map(|doc| doc["document"].as_str().map(str::to_string)).collect()
    };
    let schematic_kind = filter.kind.as_deref().is_some_and(|kind| SCHEMATIC_ONLY.contains(&kind));
    let names = match filter.document.as_deref() {
        Some(kind @ ("board" | "schematic")) => named(kind),
        Some(name) => vec![name.to_string()],
        None if schematic_kind => named("schematic"),
        None => Some(named("board")).filter(|boards| !boards.is_empty()).unwrap_or_else(|| named("schematic")),
    };
    let mut found = Vec::new();
    for name in names {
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
                let rule = marker["key"].as_str().and_then(|key| key.split('|').next()).unwrap_or_default().to_string();
                json!({ "rule": rule, "severity": marker["severity"].take(), "text": marker["text"].take(), "items": marker["items"].take() })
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
