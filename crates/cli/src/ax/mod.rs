mod picture;
mod reply;
pub mod shell;
mod surface;

use std::path::Path;

use kelvin_engine::ax::{self as facade, AxError, DEFAULT_RADIUS_MM, Doc, Fault, Hint, Place, Query, Report, Scope, mm, nm, sch_mm};
use kelvin_engine::core::{Author, Call, CommandError, Engine};
use kelvin_engine::geom::V2;
use kelvin_engine::geom::box2::Box2I;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub use picture::{Picture, RenderArgs, Views};
pub use reply::{Format, Out, Syntax, format_of, parse};
pub use surface::{TOOLS, ToolDef};

const DEFAULT_PER_RULE: usize = 3;
const DEFAULT_SEARCH_LIMIT: usize = 8;
const AROUND_LIMIT: usize = 10;
const DEFAULT_QUERY_LIMIT: usize = 50;

#[derive(Debug, Default)]
pub struct Reply {
    pub text: String,
    pub images: Vec<Vec<u8>>,
}

impl Reply {
    fn text(text: String) -> Reply {
        Reply { text, images: Vec::new() }
    }
}

pub fn call(engine: Option<&mut Engine>, views: &mut Views, docs: &[Doc], tool: &str, mut args: Value, syntax: Syntax) -> Result<Reply, String> {
    let format = format_of(&mut args).map_err(|error| Out { format: Format::Toon, syntax }.error(&error))?;
    let out = Out { format, syntax };
    let answer = match (tool, engine) {
        ("search", _) => search(docs, args, out),
        (_, None) => Err(no_design(syntax)),
        ("summary", Some(engine)) => summary(engine, args, out),
        ("find", Some(engine)) => find(engine, args, out),
        ("check", Some(engine)) => check(engine, views, args, out),
        ("render", Some(engine)) => render(engine, views, args, out),
        ("edit", Some(engine)) => edit(engine, args, out),
        ("query", Some(engine)) => query(engine, args, out),
        ("save", Some(engine)) => save(engine, args, out),
        ("undo", Some(engine)) => undo(engine, args, out),
        _ => Err(AxError::new(Fault::NotFound, Some(tool), "no tool has this name", "tools/list names the tools")),
    };
    answer.map_err(|error| out.error(&error))
}

fn no_design(syntax: Syntax) -> AxError {
    let hint = match syntax {
        Syntax::Mcp => "open {path: \"board.kicad_pro\"} opens a project, a schematic or a board",
        Syntax::Shell => "run in a folder that holds one .kicad_pro, or pass --project PATH",
    };
    AxError::new(Fault::NoDesign, None, "no design is open", hint)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpenArgs {
    path: String,
}

pub fn open(mut args: Value, syntax: Syntax) -> Result<(Engine, Reply), String> {
    let format = format_of(&mut args).map_err(|error| Out { format: Format::Toon, syntax }.error(&error))?;
    let out = Out { format, syntax };
    let args: OpenArgs = parse("open", args).map_err(|error| out.error(&error))?;
    let engine = Engine::open(Path::new(&args.path))
        .map_err(|error| out.error(&AxError::new(Fault::Refused, Some(&args.path), error.to_string(), "pass the path of a .kicad_pro, .kicad_sch or .kicad_pcb file")))?;
    let summary = engine.ax().summary();
    let text = out.text(&summary, &summary.next);
    Ok((engine, Reply::text(text)))
}

pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let group = (u32::from(chunk[0]) << 16) | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8) | u32::from(*chunk.get(2).unwrap_or(&0));
        for (index, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if index <= chunk.len() {
                text.push(ALPHABET[(group >> shift) as usize & 63] as char);
            } else {
                text.push('=');
            }
        }
    }
    text
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SummaryArgs {
    #[serde(default)]
    of: Option<String>,
}

fn summary(engine: &Engine, args: Value, out: Out) -> Result<Reply, AxError> {
    let args: SummaryArgs = parse("summary", args)?;
    let ax = engine.ax();
    match args.of {
        Some(name) => {
            let (facts, next) = ax.inspect(&name)?;
            Ok(Reply::text(out.text(&facts, &next)))
        }
        None => {
            let summary = ax.summary();
            Ok(Reply::text(out.text(&summary, &summary.next)))
        }
    }
}

fn find(engine: &Engine, args: Value, out: Out) -> Result<Reply, AxError> {
    let query: Query = parse("find", args)?;
    let ax = engine.ax();
    let only_near = Query { near: None, radius: None, limit: None, ..query.clone() } == Query::default();
    if let (Some(place), true) = (&query.near, only_near) {
        let around = ax.near(place, query.radius.unwrap_or(DEFAULT_RADIUS_MM), query.limit.unwrap_or(AROUND_LIMIT))?;
        return Ok(Reply::text(out.text(&around, &around.next)));
    }
    let found = ax.find(&query)?;
    Ok(Reply::text(out.text(&found, &found.next)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckArgs {
    #[serde(default)]
    erc: bool,
    #[serde(default, rename = "box")]
    area: Option<[f64; 4]>,
    #[serde(default)]
    near: Option<Place>,
    #[serde(default)]
    radius: Option<f64>,
    #[serde(default)]
    parts: Vec<String>,
    #[serde(default)]
    per_rule: Option<usize>,
}

fn check(engine: &Engine, views: &mut Views, args: Value, out: Out) -> Result<Reply, AxError> {
    let args: CheckArgs = parse("check", args)?;
    let ax = engine.ax();
    let per_rule = args.per_rule.unwrap_or(DEFAULT_PER_RULE);
    let scope = scope_args(&args);
    if args.radius.is_some() && args.near.is_none() {
        return Err(AxError::argument("radius", "radius needs near", "pass near: \"U1\" or near: [x, y] with it"));
    }
    let report = if args.erc {
        if args.area.is_some() || args.near.is_some() || !args.parts.is_empty() {
            return Err(AxError::argument("erc", "ERC runs on the whole schematic", "leave box, near and parts out, or erc out for a DRC"));
        }
        ax.erc(per_rule)?
    } else {
        let scope = match (args.area, args.near, args.parts.is_empty()) {
            (None, None, true) => Scope::Board,
            (Some([x1, y1, x2, y2]), None, true) => Scope::Area(Box2I::by_corners(V2::new(nm(x1), nm(y1)), V2::new(nm(x2), nm(y2)))),
            (None, Some(place), true) => {
                let mut area = ax.place_box(&place)?;
                let radius = nm(args.radius.unwrap_or(DEFAULT_RADIUS_MM));
                area.inflate(radius, radius);
                Scope::Area(area)
            }
            (None, None, false) => Scope::Parts(args.parts.clone()),
            _ => return Err(AxError::argument("box", "box, near and parts each pick the area", "pass one of them")),
        };
        ax.drc(&scope, per_rule)?
    };
    let mut report = report;
    for hint in report.next.iter_mut().filter(|hint| hint.tool == "check") {
        let mut args = scope.clone();
        args.append(&mut hint.args);
        hint.args = args;
    }
    if out.syntax == Syntax::Shell {
        shell_render_hints(engine, &mut report);
    }
    let text = out.text(&report, &report.next);
    views.checked = Some(report);
    Ok(Reply::text(text))
}

fn scope_args(args: &CheckArgs) -> Vec<(&'static str, Value)> {
    let mut scope: Vec<(&'static str, Value)> = Vec::new();
    if args.erc {
        scope.push(("erc", json!(true)));
    }
    scope.extend(args.area.map(|area| ("box", json!(area))));
    scope.extend(args.near.as_ref().map(|near| ("near", json!(near))));
    scope.extend(args.radius.map(|radius| ("radius", json!(radius))));
    if !args.parts.is_empty() {
        scope.push(("parts", json!(args.parts)));
    }
    scope
}

fn shell_render_hints(engine: &Engine, report: &mut Report) {
    let Report { next, spots, .. } = report;
    for hint in next.iter_mut().filter(|hint| hint.tool == "render") {
        let n = hint.args.iter().find(|(name, _)| *name == "violation").and_then(|(_, n)| n.as_u64()).unwrap_or(0) as usize;
        let Some(&(sheet, at)) = spots.get(n.wrapping_sub(1)) else { continue };
        let (x, y, span) = match sheet {
            Some(_) => (sch_mm(i64::from(at.x)), sch_mm(i64::from(at.y)), 10.0),
            None => (mm(i64::from(at.x)), mm(i64::from(at.y)), 3.0),
        };
        let area = json!([x - span, y - span, x + span, y + span]);
        *hint = match sheet.and_then(|index| engine.design().schematic.as_ref().map(|schematic| schematic.hierarchy[index].page_number.clone())) {
            Some(page) => Hint::new("render", hint.why).arg("view", "schematic").arg("sheet", page).arg("box", area),
            None => Hint::new("render", hint.why).arg("box", area).arg("annotate", json!(["drc"])),
        };
    }
}

fn render(engine: &Engine, views: &mut Views, args: Value, out: Out) -> Result<Reply, AxError> {
    let args: RenderArgs = parse("render", args)?;
    let (picture, png) = picture::render(engine, views, args)?;
    Ok(Reply { text: out.text(&picture, &[]), images: vec![png] })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EditArgs {
    calls: Vec<Call>,
    #[serde(default)]
    preview: bool,
}

fn edit(engine: &mut Engine, args: Value, out: Out) -> Result<Reply, AxError> {
    let args: EditArgs = parse("edit", args)?;
    if args.calls.is_empty() {
        return Err(AxError::argument("calls", "the batch is empty", "pass at least one {command, args}"));
    }
    let author = Author::Agent { name: std::env::var("KELVIN_AGENT_NAME").unwrap_or_else(|_| "Agent".to_owned()) };
    let edited = facade::edit(engine, &args.calls, args.preview, author)?;
    Ok(Reply::text(out.text(&edited, &edited.next)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QueryArgs {
    name: String,
    #[serde(default)]
    args: Value,
    #[serde(default)]
    limit: Option<usize>,
}

fn query(engine: &Engine, args: Value, out: Out) -> Result<Reply, AxError> {
    let args: QueryArgs = parse("query", args)?;
    let given = if args.args.is_null() { Value::Object(serde_json::Map::new()) } else { args.args };
    let value = engine.query(&args.name, &given).map_err(|error| match error {
        CommandError::UnknownCommand(_) => AxError::new(Fault::NotFound, Some(&args.name), "no engine query has this name", format!("search {{query: {:?}}} finds queries by words", args.name.replace(['.', '_'], " "))),
        CommandError::Argument { name, reason } => AxError::argument(&name, reason, format!("search {{query: {:?}}} lists the arguments", args.name)),
        other => AxError::new(Fault::Refused, Some(&args.name), other.to_string(), "fix the arguments and call again"),
    })?;
    let limit = args.limit.unwrap_or(DEFAULT_QUERY_LIMIT);
    let (value, cut) = trimmed(value, limit);
    let next = if cut { vec![Hint::new("query", "the same query with a higher limit").arg("name", args.name.as_str()).arg("args", given).arg("limit", limit * 4)] } else { Vec::new() };
    Ok(Reply::text(out.text(&value, &next)))
}

fn trimmed(value: Value, limit: usize) -> (Value, bool) {
    let cut_list = |items: Vec<Value>| {
        let total = items.len();
        let shown: Vec<Value> = items.into_iter().take(limit).collect();
        json!({ "showing": format!("{} of {total}", shown.len()), "items": shown })
    };
    match value {
        Value::Array(items) if items.len() > limit => (cut_list(items), true),
        Value::Object(fields) => {
            let mut cut = false;
            let fields = fields
                .into_iter()
                .map(|(key, field)| match field {
                    Value::Array(items) if items.len() > limit => {
                        cut = true;
                        (key, cut_list(items))
                    }
                    field => (key, field),
                })
                .collect();
            (Value::Object(fields), cut)
        }
        value => (value, false),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SearchArgs {
    query: String,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Serialize)]
struct Searched {
    matches: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    showing: Option<String>,
    results: Vec<Doc>,
}

fn first_sentence(text: &str) -> &str {
    text.find(". ").map_or(text, |end| &text[..=end])
}

fn search(docs: &[Doc], args: Value, out: Out) -> Result<Reply, AxError> {
    let args: SearchArgs = parse("search", args)?;
    let limit = args.limit.unwrap_or(DEFAULT_SEARCH_LIMIT);
    let (matches, results) = facade::search(docs, &args.query, limit);
    if matches == 0 {
        return Err(AxError::new(Fault::NotFound, Some(&args.query), format!("no command or query of {} matches these words", docs.len()), "try other words, such as the object (track, zone, symbol) and the action (move, set, add)"));
    }
    let showing = (matches > results.len()).then(|| format!("{} of {matches}", results.len()));
    let results = results.into_iter().map(|doc| Doc { about: first_sentence(&doc.about).to_owned(), ..doc.clone() }).collect();
    Ok(Reply::text(out.text(&Searched { matches, showing, results }, &[])))
}

#[derive(Serialize)]
struct Saved {
    written: Vec<String>,
}

fn save(engine: &mut Engine, args: Value, out: Out) -> Result<Reply, AxError> {
    parse::<NoArgs>("save", args)?;
    let written = engine.save().map_err(|error| AxError::new(Fault::Refused, None, error.to_string(), "nothing was written past the error; fix the cause and save again"))?;
    let dir = engine.design().dir.clone();
    let written = written.iter().map(|path| path.strip_prefix(&dir).unwrap_or(path).to_string_lossy().replace('\\', "/")).collect();
    Ok(Reply::text(out.text(&Saved { written }, &[])))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoArgs {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UndoArgs {
    #[serde(default)]
    redo: bool,
}

fn undo(engine: &mut Engine, args: Value, out: Out) -> Result<Reply, AxError> {
    let args: UndoArgs = parse("undo", args)?;
    let verb = if args.redo { "redo" } else { "undo" };
    let applied = if args.redo { engine.redo() } else { engine.undo() };
    let applied = applied.ok_or_else(|| AxError::new(Fault::Refused, None, format!("there is nothing to {verb}"), "edit makes a change that undo can take back"))?;
    let edited = facade::undone(engine, &applied, args.redo);
    Ok(Reply::text(out.text(&edited, &edited.next)))
}
