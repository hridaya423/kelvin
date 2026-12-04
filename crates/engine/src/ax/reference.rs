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
            let about = doc.about.to_lowercase();
            let (mut matched, mut score) = (0, 0);
            for word in &words {
                let hit = if name == *word || name.split(['.', '_']).any(|part| part == word) {
                    10
                } else if name.contains(word.as_str()) {
                    6
                } else if about.contains(word.as_str()) {
                    1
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
