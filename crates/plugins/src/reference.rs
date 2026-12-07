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

pub fn usage(name: &str) -> Option<String> {
    policy::operation(name).map(|op| signature(op.name, op.args))
}

pub fn sdk(name: &str) -> Option<Doc> {
    let wanted = name.strip_prefix("kelvin.").unwrap_or(name);
    docs().into_iter().find(|doc| doc.name.strip_prefix("kelvin.").is_some_and(|own| own.eq_ignore_ascii_case(wanted)))
}

pub fn docs() -> Vec<Doc> {
    let mut docs = Vec::new();
    let mut scopes: Vec<Scope> = Vec::new();
    let mut interfaces: Vec<Interface> = Vec::new();
    let mut comment: Vec<&str> = Vec::new();
    for line in TYPES.lines().map(str::trim) {
        if line.starts_with("/*") || line.starts_with('*') {
            comment.push(line.trim_start_matches("/**").trim_start_matches('*').trim_end_matches("*/").trim());
            comment.retain(|text| !text.is_empty() && *text != "/");
            continue;
        }
        if line.is_empty() {
            comment.clear();
            continue;
        }
        let mut text = std::mem::take(&mut comment);
        let declaration = line.strip_prefix("declare ").unwrap_or(line);
        let (keyword, rest) = declaration.split_once(' ').unwrap_or((declaration, ""));
        let name = identifier(if matches!(keyword, "namespace" | "function" | "const" | "interface" | "type") { rest } else { declaration });
        if line.starts_with('}') {
            if let Some(Scope::Interface) = scopes.pop() {
                interfaces.last_mut().expect("the interface was opened").body.push(line);
            }
        } else if let Some(Scope::Interface) = scopes.last() {
            let held = interfaces.last_mut().expect("the interface was opened");
            held.body.extend(text.iter().copied().chain([line]));
            text.push(line);
            held.members.push((name, text.join(" ")));
        } else if keyword == "namespace" {
            scopes.push(Scope::Names(name));
        } else if keyword == "interface" && line.ends_with('{') {
            let mut body = text.clone();
            body.push(line);
            interfaces.push(Interface { name, header: text, body, members: Vec::new() });
            scopes.push(Scope::Interface);
        } else if matches!(keyword, "function" | "interface" | "type" | "const") {
            let group = path(&scopes, name);
            if line.ends_with('{') {
                add(&mut docs, group, text.join(" "));
                scopes.push(Scope::Names(name));
                continue;
            }
            let held = rest.split_once(": ").and_then(|(_, kind)| interfaces.iter().position(|held| held.name == kind.trim_end_matches(';')));
            if let Some(held) = held.filter(|_| keyword == "const" && !scopes.is_empty()) {
                let held = interfaces.remove(held);
                text.extend(held.header);
                for (member, about) in held.members {
                    add(&mut docs, format!("{group}.{member}"), about);
                }
            }
            text.push(line);
            add(&mut docs, group, text.join(" "));
        } else if matches!(scopes.last(), Some(Scope::Names(_))) && keyword != "export" {
            text.push(line);
            add(&mut docs, path(&scopes, name), text.join(" "));
        }
    }
    for held in interfaces {
        add(&mut docs, held.name.to_string(), held.body.join(" "));
    }
    docs
}

struct Interface<'a> {
    name: &'a str,
    header: Vec<&'a str>,
    body: Vec<&'a str>,
    members: Vec<(&'a str, String)>,
}

enum Scope<'a> {
    Names(&'a str),
    Interface,
}

fn identifier(text: &str) -> &str {
    &text[..text.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(text.len())]
}

fn path(scopes: &[Scope], name: &str) -> String {
    let names = scopes.iter().filter_map(|scope| match scope {
        Scope::Names(name) => Some(*name),
        Scope::Interface => None,
    });
    let parts: Vec<&str> = names.chain([name]).map(|part| part.trim_start_matches('_')).filter(|part| !part.is_empty()).collect();
    parts.join(".")
}

fn add(docs: &mut Vec<Doc>, name: String, about: String) {
    match docs.iter_mut().find(|doc| doc.name == name) {
        Some(doc) => {
            doc.about.push(' ');
            doc.about.push_str(&about);
        }
        None => docs.push(Doc { name, via: "execute", about, args: Vec::new() }),
    }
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

    #[test]
    fn the_docs_name_every_member_of_the_prelude_and_no_other() {
        let prelude = include_str!("prelude.js");
        let object = &prelude[prelude.find("const kelvin = Object.freeze({").unwrap()..prelude.find("Object.defineProperties").unwrap()];
        let mut wanted = vec!["kelvin.drc.local".to_string()];
        let mut group = None;
        for line in object.lines().skip(1) {
            let indent = line.len() - line.trim_start().len();
            let (name, rest) = line.trim().split_once([':', ',']).unwrap_or((line.trim(), ""));
            if name.starts_with('}') || name == "...units" {
                group = None;
            } else if let (6, Some(group)) = (indent, group) {
                wanted.push(format!("kelvin.{group}.{name}"));
            } else if indent == 4 {
                wanted.push(format!("kelvin.{name}"));
                group = rest.trim_end().ends_with("Object.freeze({").then_some(name);
                if name == "blender" {
                    wanted.push("kelvin.blender.open".to_string());
                }
            }
        }
        wanted.retain(|name| name != "kelvin.board");
        wanted.sort();
        let docs = docs();
        let mut named: Vec<String> = docs.iter().map(|doc| doc.name.clone()).filter(|name| name.starts_with("kelvin.")).collect();
        named.sort();
        assert_eq!(named, wanted);
        let about = |name: &str| docs.iter().find(|doc| doc.name == name).unwrap_or_else(|| panic!("no doc {name}")).about.clone();
        assert!(about("kelvin.export.fab").contains("fab(options: { house: string"), "{}", about("kelvin.export.fab"));
        assert!(about("kelvin.export").starts_with("File outputs") && about("kelvin.export").contains("a link must not lead out of it"));
        assert!(about("kelvin.export.fab").starts_with("Gerbers"));
        assert!(about("kelvin.parts").contains("undo does not remove them"));
        assert!(docs.iter().filter(|doc| doc.name.starts_with("kelvin.")).all(|doc| !doc.about.starts_with("kelvin.")), "a text that starts with its own name is cut to that name in a list");
        assert!(about("kelvin.panel.write").contains("write(options: KelvinPanelOptions)"));
        assert!(about("kelvin.drc").contains("Runs the whole DRC") && about("kelvin.drc").contains("(options?: object): Report;"));
        assert!(about("kelvin.commands").contains("Without words") && about("kelvin.commands").contains("holds all words"));
        assert!(about("Footprint").contains("reference: string;"));
        assert!(about("KelvinPanelOptions").contains("rows?: number"));
        assert!(!docs.iter().any(|doc| doc.name == "KelvinExport" || doc.name == "KelvinParts" || doc.name.contains("._")));
        for global in ["params", "mm", "mil", "toMm", "toMil", "Place", "Row", "Net"] {
            about(global);
        }
    }
}
