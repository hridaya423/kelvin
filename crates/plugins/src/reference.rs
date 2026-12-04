use std::collections::BTreeMap;

use kelvin_engine::ax::Doc;
use kelvin_engine::core::{ArgDef, ArgKind};
use serde::Serialize;
use serde_json::{Value, json};

use crate::policy::{self, Operation};

pub const TYPES: &str = include_str!("../kelvin.d.ts");
const GROUPS_SHOWN: usize = 24;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Named {
    pub name: &'static str,
    pub kind: &'static str,
    pub title: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hit {
    pub kind: &'static str,
    pub name: String,
    pub text: String,
}

fn words(filter: &str) -> Vec<String> {
    filter.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect()
}

fn score(words: &[String], name: &str, title: &str, body: &str) -> Option<u32> {
    let (name, title, body) = (name.to_lowercase(), title.to_lowercase(), body.to_lowercase());
    words.iter().try_fold(0, |total, word| {
        let found = if name.contains(word.as_str()) {
            8
        } else if title.contains(word.as_str()) {
            4
        } else if body.contains(word.as_str()) {
            1
        } else {
            return None;
        };
        Some(total + found)
    })
}

fn ranked(filter: &str) -> Vec<(u32, Operation)> {
    let words = words(filter);
    let mut found: Vec<(u32, Operation)> = policy::operations()
        .filter(|op| op.refusal().is_none())
        .filter_map(|op| score(&words, op.name, op.title, op.description).map(|score| (score, op)))
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.name.cmp(b.1.name)));
    found
}

fn kind(op: &Operation) -> &'static str {
    if op.command { "command" } else { "query" }
}

pub fn groups() -> Value {
    let mut sizes: BTreeMap<&str, usize> = BTreeMap::new();
    let (mut commands, mut queries) = (0, 0);
    for op in policy::operations().filter(|op| op.refusal().is_none()) {
        *sizes.entry(op.name.split(['.', '_']).next().unwrap_or(op.name)).or_default() += 1;
        if op.command { commands += 1 } else { queries += 1 }
    }
    let mut sizes: Vec<(&str, usize)> = sizes.into_iter().collect();
    sizes.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let shown: Vec<String> = sizes.iter().take(GROUPS_SHOWN).map(|(group, size)| format!("{group} {size}")).collect();
    json!({
        "commands": commands,
        "queries": queries,
        "groups": format!("{}, and {} smaller groups", shown.join(", "), sizes.len().saturating_sub(GROUPS_SHOWN)),
        "hint": "kelvin.commands(\"words\") lists the commands and queries whose name or text holds every word; kelvin.help(name) gives the arguments",
    })
}

pub fn docs() -> Vec<Doc> {
    api_blocks()
        .map(|(name, block)| {
            let text: Vec<&str> = block.lines().map(|line| line.trim().trim_start_matches("/**").trim_start_matches('*').trim_end_matches("*/").trim()).filter(|line| !line.is_empty() && *line != "/").collect();
            let owner = match block.len() - block.trim_start().len() {
                0 => "",
                2 => "kelvin.",
                _ => "kelvin.board.",
            };
            Doc { name: format!("{owner}{name}"), via: "execute", about: text.join(" "), args: Vec::new() }
        })
        .collect()
}

pub fn operations(filter: &str) -> Vec<Named> {
    ranked(filter).into_iter().map(|(_, op)| Named { name: op.name, kind: kind(&op), title: op.title }).collect()
}

fn type_name(def: &ArgDef) -> String {
    if !def.values.is_empty() && def.values.len() <= 8 {
        return def.values.iter().map(|value| format!("{value:?}")).collect::<Vec<_>>().join("|");
    }
    match def.kind {
        ArgKind::Id => "id",
        ArgKind::Ids => "id[]",
        ArgKind::Text => "string",
        ArgKind::Texts => "string[]",
        ArgKind::Integer => "int",
        ArgKind::Number => "number",
        ArgKind::Box => "[x1,y1,x2,y2]",
        ArgKind::Json => "json",
        ArgKind::Bool => "bool",
        ArgKind::Point => "[x,y]",
        ArgKind::Points => "[x,y][]",
        ArgKind::Anchor => "[x,y]|\"REF:PIN\"",
        ArgKind::Anchors => "([x,y]|\"REF:PIN\")[]",
        ArgKind::Angle => "0|90|180|270",
        ArgKind::FieldEdits => "{reference,field,value}[]",
    }
    .to_string()
}

pub fn signature(name: &str, args: &[ArgDef]) -> String {
    let args: Vec<String> = args.iter().map(|def| format!("{}{}: {}", def.name, if def.required { "" } else { "?" }, type_name(def))).collect();
    format!("{name}({{{}}})", args.join(", "))
}

fn api_blocks() -> impl Iterator<Item = (&'static str, &'static str)> {
    TYPES.split("\n\n").filter_map(|block| {
        let declaration = block.lines().map(str::trim_start).find(|line| !line.starts_with("/*") && !line.starts_with('*') && !line.is_empty())?;
        let declaration = declaration.strip_prefix("declare ").unwrap_or(declaration);
        let mut parts = declaration.splitn(2, ' ');
        let (keyword, rest) = (parts.next()?, parts.next()?);
        if !matches!(keyword, "function" | "interface" | "type" | "const") {
            return None;
        }
        let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len());
        Some((&rest[..end], block.trim_matches('\n')))
    })
}

pub fn search(query: &str, limit: usize) -> Vec<Hit> {
    let wanted = words(query);
    let mut api: Vec<(u32, Hit)> = api_blocks()
        .filter_map(|(name, block)| score(&wanted, name, "", block).map(|score| (score, Hit { kind: "api", name: name.to_string(), text: block.to_string() })))
        .collect();
    api.sort_by(|a, b| b.0.cmp(&a.0));
    let operations = ranked(query).into_iter().map(|(score, op)| {
        let first_sentence = op.description.split_inclusive(". ").next().unwrap_or(op.description).trim();
        (score, Hit { kind: kind(&op), name: op.name.to_string(), text: format!("{} — {first_sentence}", signature(op.name, op.args)) })
    });
    api.truncate(limit.div_ceil(2));
    let mut hits: Vec<Hit> = api.into_iter().map(|(_, hit)| hit).collect();
    hits.extend(operations.take(limit.saturating_sub(hits.len())).map(|(_, hit)| hit));
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_finds_the_api_and_the_command() {
        let hits = search("via", 12);
        assert!(hits.iter().any(|hit| hit.name == "board.add_via" && hit.text.starts_with("board.add_via({at: [x,y]")), "{hits:#?}");
        assert!(search("attempt", 4).iter().any(|hit| hit.kind == "api" && hit.name == "attempt"));
    }
}
