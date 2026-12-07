use serde::Serialize;

use crate::core::{ArgDef, ArgKind, COMMANDS, QUERIES, VCS_QUERIES};

use super::Hint;
use super::edit::schematic_side;
use super::error::AxError;
use super::units::{Measure, doc_kind, measure};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Doc {
    pub name: String,
    pub via: &'static str,
    pub about: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<DocArg>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DocArg {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub need: &'static str,
    pub about: String,
}

pub fn engine_docs() -> Vec<Doc> {
    let queries = QUERIES.iter().chain(VCS_QUERIES).map(|def| doc(def.name, "query", def.description, def.args));
    let commands = COMMANDS.iter().map(|def| doc(def.name, "edit", def.description, def.args));
    queries.chain(commands).collect()
}

fn doc(name: &str, via: &'static str, about: &str, args: &[ArgDef]) -> Doc {
    let mut seen = std::collections::HashSet::new();
    let args = args.iter().filter(|def| seen.insert(def.name)).map(|def| arg(def, about, schematic_side(name))).collect();
    Doc { name: name.to_owned(), via, about: in_units(&squash(about)), args }
}

fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn in_units(text: &str) -> String {
    ["in schematic units (100 nm)", "in schematic units", "in internal units"].iter().fold(text.to_owned(), |text, phrase| text.replace(phrase, "in nanometres"))
}

fn default_with_mm(default: &str, unit: Measure) -> String {
    match (unit, default.parse::<f64>()) {
        (Measure::Nm, Ok(value)) => format!("{default} (\"{}mm\")", value / 1e6),
        (Measure::Sch, Ok(value)) => format!("{} (\"{}mm\")", value * 100.0, value / 1e4),
        (Measure::Mm, Ok(value)) => format!("{} (\"{value}mm\")", value * 1e6),
        _ => default.to_owned(),
    }
}

fn arg(def: &ArgDef, about: &str, schematic: bool) -> DocArg {
    let kind = match def.kind {
        ArgKind::Id => "id",
        ArgKind::Ids => "id[]",
        ArgKind::Text => "text",
        ArgKind::Texts => "text[]",
        ArgKind::Integer => "int",
        ArgKind::Box => "[x1,y1,x2,y2]",
        ArgKind::Json => "json",
        ArgKind::Bool => "bool",
        ArgKind::Point => "[x,y]",
        ArgKind::Points => "[x,y][]",
        ArgKind::Anchor => "[x,y] or \"REF:PIN\"",
        ArgKind::Anchors => "anchor[]",
        ArgKind::Angle => "0|90|180|270",
        ArgKind::FieldEdits => "{reference,field,value}[]",
        ArgKind::Number => "number",
    };
    let unit = measure(about, def, schematic);
    let kind = doc_kind(unit, def.kind).unwrap_or(kind);
    let kind = if def.values.is_empty() { kind.to_owned() } else { def.values.join("|") };
    let need = match (def.required, def.default) {
        (true, _) => "required",
        (false, Some(_)) => "has default",
        (false, None) => "optional",
    };
    let description = match unit {
        Measure::Mm => squash(def.description).replace("in millimetres", "in nanometres"),
        _ => in_units(&squash(def.description)),
    };
    let about = match def.default {
        Some(default) => format!("{description} Default {}.", default_with_mm(default, unit)),
        None => description,
    };
    DocArg { name: def.name.to_owned(), kind, need, about }
}

const STOP_WORDS: [&str; 12] = ["a", "an", "the", "to", "of", "on", "and", "or", "for", "with", "by", "from"];

pub fn unknown_name(error: AxError, name: &str, what: &str) -> AxError {
    let words = name.replace(['.', '_'], " ");
    let docs = engine_docs();
    match search(&docs, &words, 1) {
        (0, _) => AxError { hint: format!("search with words of what the {what} does, such as the object (track, zone, symbol) and the action (move, set, add)"), ..error },
        (_, closest) => {
            let nearest = closest.first().map(|doc| doc.name.clone()).unwrap_or_default();
            AxError { hint: format!("the nearest {what} is `{nearest}`; search shows its arguments"), ..error }.then(Hint::new("search", "names with these words").arg("query", nearest))
        }
    }
}

pub fn search<'d>(docs: &'d [Doc], query: &str, limit: usize) -> (usize, Vec<&'d Doc>) {
    let exact = query.trim().to_lowercase();
    let intents: Vec<Vec<&Doc>> = query.split([';', ',']).map(|intent| ranked(docs, intent, &exact)).filter(|found| !found.is_empty()).collect();
    let mut seen = std::collections::HashSet::new();
    let mut found = Vec::new();
    let mut left: Vec<std::slice::Iter<&Doc>> = intents.iter().map(|intent| intent.iter()).collect();
    loop {
        let before = found.len();
        for candidates in &mut left {
            if let Some(&doc) = candidates.find(|doc| seen.insert(doc.name.as_str())) {
                found.push(doc);
            }
        }
        if found.len() == before {
            break;
        }
    }
    let total = found.len();
    found.truncate(limit);
    (total, found)
}

fn stem(word: &str) -> &str {
    word.strip_suffix("ing").filter(|stem| stem.len() > 3).or_else(|| word.strip_suffix('s').filter(|stem| stem.len() > 2)).unwrap_or(word)
}

fn ranked<'d>(docs: &'d [Doc], intent: &str, exact: &str) -> Vec<&'d Doc> {
    let words: Vec<String> =
        intent.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).filter(|word| !word.is_empty() && !STOP_WORDS.contains(&word.as_str())).collect();
    let mut scored: Vec<(u32, usize, &Doc)> = docs
        .iter()
        .filter_map(|doc| {
            let name = doc.name.to_lowercase();
            let parts: Vec<&str> = name.split(['.', '_', ' ']).collect();
            let named = |word: &str| parts.iter().any(|part| *part == word || stem(part) == word);
            let about = doc.about.to_lowercase();
            let about: Vec<&str> = about.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
            let (mut matched, mut score) = (0, 0);
            for word in &words {
                let stem = stem(word);
                let hit = if named(word) || named(stem) {
                    10
                } else if parts.iter().any(|part| part.starts_with(stem)) {
                    6
                } else if about.iter().any(|about| about.starts_with(stem)) {
                    2
                } else {
                    0
                };
                if hit > 0 {
                    matched += 1;
                    score += hit;
                }
            }
            if name == exact {
                score += 100;
            }
            (matched > 0).then_some((score, matched, doc))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.name.len().cmp(&b.2.name.len())).then(a.2.name.cmp(&b.2.name)));
    scored.into_iter().map(|(_, _, doc)| doc).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_matches_whole_name_parts_before_the_text() {
        let docs = engine_docs();
        let (_, found) = search(&docs, "move footprint", 50);
        let names: Vec<&str> = found.iter().map(|doc| doc.name.as_str()).collect();
        assert_eq!(names[0], "footprint_item.move");
        assert!(names.contains(&"item.move"));
        assert!(!names.iter().any(|name| name.contains("remove")), "{names:?}");
        assert_eq!(search(&docs, "item.move", 1).1[0].name, "item.move");
    }

    #[test]
    fn each_intent_of_a_query_gets_its_best_matches_and_a_dotted_name_matches_its_parts() {
        let docs = engine_docs();
        let names = |query: &str, limit: usize| -> Vec<String> { search(&docs, query, limit).1.iter().map(|doc| doc.name.clone()).collect() };
        let found = names("refill zones; move footprint field text position", 4);
        assert!(found.contains(&"zone.fill".to_string()), "{found:?}");
        let found = names("edit footprint reference text field position; set track width", 8);
        assert!(found.contains(&"board.edit_footprint_fields".to_string()) && found.contains(&"board_item.set_track_via_properties".to_string()), "{found:?}");
        assert_eq!(names("board_item.move", 1), ["board_item.move_exact"]);
    }
}
