use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::args::{ArgDef, ArgKind, Args};
use super::design::DocId;
use super::{CommandError, Engine, sch_item};

pub struct QueryDef {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub args: &'static [ArgDef],
    pub run: fn(&Engine, &Args) -> Result<Value, CommandError>,
}

pub static QUERIES: &[QueryDef] = &[
    QueryDef {
        name: "summary",
        title: "Summary",
        description: "Returns the project, the revision, the undo and redo depth, each document with its item counts per \
                      kind and whether a save would write it, and the sheet hierarchy.",
        args: &[],
        run: summary,
    },
    QueryDef {
        name: "items",
        title: "List items",
        description: "Lists the items of one document in file order with id, kind, position in nanometres, and a short \
                      label, one page at a time.",
        args: &[
            ArgDef::new("document", ArgKind::Text, "The document, as summary names it.").required(),
            ArgDef::new("kind", ArgKind::Text, "Only items of this kind.").values(sch_item::KINDS),
            ArgDef::new("box", ArgKind::Box, "Only items whose position is inside [x1, y1, x2, y2], in nanometres."),
            ArgDef::new("offset", ArgKind::Integer, "The number of matching items to skip.").default("0"),
            ArgDef::new("limit", ArgKind::Integer, "The largest number of items to return.").default("100"),
        ],
        run: items,
    },
    QueryDef {
        name: "item",
        title: "Show item",
        description: "Returns one item as KiCad file text, exactly as a save writes it, with its document and kind.",
        args: &[ArgDef::new("id", ArgKind::Id, "The item.").required()],
        run: item,
    },
];

pub fn find_query(name: &str) -> Option<&'static QueryDef> {
    QUERIES.iter().find(|def| def.name == name)
}

/// Schematic units are 100 nm.
fn nanometres(value: i32) -> i64 {
    i64::from(value) * 100
}

fn summary(engine: &Engine, _: &Args) -> Result<Value, CommandError> {
    let design = &engine.design;
    let documents: Vec<Value> = design
        .documents()
        .into_iter()
        .map(|doc| {
            let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
            for item in &design.screen(doc).items {
                *counts.entry(sch_item::kind(item)).or_default() += 1;
            }
            json!({
                "document": design.name(doc),
                "kind": "schematic",
                "items": design.item_count(doc),
                "counts": counts,
                "modified": engine.modified.contains(&doc),
            })
        })
        .collect();
    let (sheets, errors) = match &design.schematic {
        Some(schematic) => (
            schematic
                .hierarchy
                .iter()
                .map(|path| {
                    json!({
                        "path": path.path.as_string(),
                        "page": path.page_number,
                        "document": design.name(DocId::Screen(path.screen)),
                    })
                })
                .collect(),
            schematic.errors.clone(),
        ),
        None => (Vec::new(), Vec::new()),
    };
    Ok(json!({
        "project": engine.project.as_ref().map(|project| project.name.clone()),
        "directory": design.dir.to_string_lossy(),
        "revision": engine.revision,
        "undo": engine.undo.len(),
        "redo": engine.redo.len(),
        "documents": documents,
        "sheets": sheets,
        "load_errors": errors,
    }))
}

fn items(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let design = &engine.design;
    let doc = design.document(args.text("document"))?;
    let DocId::Screen(index) = doc;
    let ordinal_path = design.schematic().hierarchy.iter().find(|path| path.screen == index).map(|path| &path.path);
    let kind = args.opt_text("kind");
    let area = args.opt_box("box");
    let (offset, limit) = (args.int("offset").max(0) as usize, args.int("limit").max(0) as usize);
    let mut total = 0;
    let mut listed = Vec::new();
    for item in &design.screen(doc).items {
        if kind.is_some_and(|kind| kind != sch_item::kind(item)) {
            continue;
        }
        let position = sch_item::position(item).map(|at| (nanometres(at.x), nanometres(at.y)));
        if let Some([x1, y1, x2, y2]) = area {
            let inside = position.is_some_and(|(x, y)| x >= x1.min(x2) && x <= x1.max(x2) && y >= y1.min(y2) && y <= y1.max(y2));
            if !inside {
                continue;
            }
        }
        total += 1;
        if total <= offset || listed.len() >= limit {
            continue;
        }
        let mut entry = json!({ "id": item.uuid().to_string(), "kind": sch_item::kind(item) });
        if let Some((x, y)) = position {
            entry["x"] = json!(x);
            entry["y"] = json!(y);
        }
        let label = sch_item::label(item, ordinal_path);
        if !label.is_empty() {
            entry["label"] = json!(label);
        }
        listed.push(entry);
    }
    Ok(json!({ "document": design.name(doc), "total": total, "offset": offset, "items": listed }))
}

fn item(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let id = args.id("id");
    let design = &engine.design;
    let (doc, index) = design.find_one(id)?;
    let DocId::Screen(screen) = doc;
    let schematic = design.schematic();
    let item = &schematic.screens[screen].screen.items[index];
    Ok(json!({
        "document": design.name(doc),
        "id": id.to_string(),
        "kind": sch_item::kind(item),
        "text": crate::sch::write_item(item, &schematic.save_context(screen)),
    }))
}
