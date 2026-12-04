use serde::Serialize;

use crate::core::{ArgDef, ArgKind, COMMANDS, QUERIES, VCS_QUERIES};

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
    Doc { name: name.to_owned(), via, about: squash(about), args: args.iter().map(arg).collect() }
}

fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn arg(def: &ArgDef) -> DocArg {
    let kind = match def.kind {
        ArgKind::Id => "id",
        ArgKind::Ids => "id[]",
        ArgKind::Text => "text",
        ArgKind::Texts => "text[]",
        ArgKind::Integer => "int",
        ArgKind::Box => "[x1,y1,x2,y2] nm",
        ArgKind::Json => "json",
        ArgKind::Bool => "bool",
        ArgKind::Point => "[x,y] nm",
        ArgKind::Points => "[x,y][] nm",
        ArgKind::Anchor => "[x,y] nm or \"REF:PIN\"",
        ArgKind::Anchors => "anchor[]",
        ArgKind::Angle => "0|90|180|270",
        ArgKind::FieldEdits => "{reference,field,value}[]",
        ArgKind::Number => "number",
    };
    let kind = if def.values.is_empty() { kind.to_owned() } else { def.values.join("|") };
    let need = match (def.required, def.default) {
        (true, _) => "required",
        (false, Some(_)) => "has default",
        (false, None) => "optional",
    };
    let about = match def.default {
        Some(default) => format!("{} Default {default}.", squash(def.description)),
        None => squash(def.description),
    };
    DocArg { name: def.name.to_owned(), kind, need, about }
}

const STOP_WORDS: [&str; 12] = ["a", "an", "the", "to", "of", "on", "and", "or", "for", "with", "by", "from"];

pub fn search<'d>(docs: &'d [Doc], query: &str, limit: usize) -> (usize, Vec<&'d Doc>) {
    let words: Vec<String> = query
        .split(|c: char| !c.is_alphanumeric() && c != '.' && c != '_')
        .map(str::to_lowercase)
        .filter(|word| !word.is_empty() && !STOP_WORDS.contains(&word.as_str()))
        .collect();
    let exact = query.trim().to_lowercase();
    let mut scored: Vec<(usize, u32, &Doc)> = docs
        .iter()
        .filter_map(|doc| {
            let name = doc.name.to_lowercase();
            let parts: Vec<&str> = name.split(['.', '_']).collect();
            let about = doc.about.to_lowercase();
            let about: Vec<&str> = about.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
            let (mut matched, mut score) = (0, 0);
            for word in &words {
                let stem = word.strip_suffix('s').filter(|stem| stem.len() > 2).unwrap_or(word);
                let hit = if name == *word || parts.contains(&word.as_str()) || parts.contains(&stem) {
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
            (matched > 0).then_some((matched, score, doc))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.name.len().cmp(&b.2.name.len())).then(a.2.name.cmp(&b.2.name)));
    let total = scored.len();
    (total, scored.into_iter().take(limit).map(|(_, _, doc)| doc).collect())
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
}
