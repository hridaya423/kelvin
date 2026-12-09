mod clients;
mod diff;
mod install;
mod picture;
mod reply;
pub mod shell;
mod surface;
#[cfg(test)]
pub(crate) mod tests;

use std::path::Path;

use kelvin_engine::ax::{self as facade, AxError, CheckArgs, DEFAULT_RADIUS_MM, Doc, Fault, Hint, Query, Report, ReviewArgs, SaveArgs, mm, sch_mm};
use kelvin_engine::core::{Author, CREATE_PROJECT_CALL, Call, CommandError, Engine};
use kelvin_engine::sch::items::base64_encode;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub use clients::{Client, Link, Machine, Os, Seen, find_program, search_dirs, survey};
pub use install::connect;
pub use picture::{Drawing, Picture, RenderArgs, Views};
pub use reply::{Format, Out, Syntax, format_of, parse};
pub use surface::{SCRIPTED, TOOLS, ToolDef};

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

pub type Job = Box<dyn FnOnce(&mut Views) -> Result<Reply, String> + Send>;

pub enum Started {
    Done(Result<Reply, String>),
    Away(Job),
}

pub fn call(engine: Option<&mut Engine>, views: &mut Views, docs: &[Doc], tool: &str, args: Value, syntax: Syntax) -> Result<Reply, String> {
    match start(engine, views, docs, tool, args, syntax) {
        Started::Done(reply) => reply,
        Started::Away(job) => job(views),
    }
}

pub fn start(engine: Option<&mut Engine>, views: &mut Views, docs: &[Doc], tool: &str, mut args: Value, syntax: Syntax) -> Started {
    let format = match format_of(&mut args) {
        Ok(format) => format,
        Err(error) => return Started::Done(Err(Out { format: Format::Toon, syntax }.error(&error))),
    };
    let out = Out { format, syntax };
    if tool == "check" && args.get("review") == Some(&Value::Bool(false)) {
        args.as_object_mut().map(|map| map.remove("review"));
    }
    let given = args.clone();
    let answer = match (tool, engine) {
        ("search", _) => search(docs, args, out).map(Started::done),
        (_, None) => Err(no_design(syntax)),
        ("summary", Some(engine)) => summary(engine, args, out).map(Started::done),
        ("find", Some(engine)) => find(engine, args, out).map(Started::done),
        ("check", Some(engine)) if args.get("review").is_some() => review(engine, args, out).map(Started::done),
        ("review", Some(engine)) => review(engine, args, out).map(Started::done),
        ("check", Some(engine)) => check(engine, args, out),
        ("render", Some(engine)) => render(engine, views, args, out),
        ("edit", Some(engine)) => edit(engine, args, out).map(Started::done),
        ("query", Some(engine)) => query(engine, args, out).map(Started::done),
        ("save", Some(engine)) => save(engine, args, out).map(Started::done),
        ("undo", Some(engine)) => undo(engine, args, out).map(Started::done),
        _ => Err(AxError::new(Fault::NotFound, Some(tool), "no tool has this name", "tools/list names the tools")),
    };
    answer.unwrap_or_else(|error| Started::Done(Err(out.error(&with_choices(tool, &given, error)))))
}

const ARG_NAMES: [&str; 30] = [
    "of", "kind", "ref", "value", "net", "layer", "near", "radius", "box", "fields", "limit", "erc", "parts", "per_rule", "view", "focus", "violation", "sheet", "annotate", "size", "calls", "preview", "name", "args",
    "query", "detail", "redo", "review", "checks", "pin",
];
const LISTED_CHOICES: usize = 4;

fn with_choices(tool: &str, given: &Value, mut error: AxError) -> AxError {
    let (Some(target), Some(def)) = (error.target.clone(), TOOLS.iter().find(|def| def.name == tool)) else { return error };
    for choice in error.choices.iter().take(LISTED_CHOICES) {
        let swapped = swapped(given, &target, choice);
        let Value::Object(args) = &swapped else { continue };
        let args: Option<Vec<(&'static str, Value)>> = args.iter().map(|(name, value)| ARG_NAMES.iter().find(|known| *known == name).map(|known| (*known, value.clone()))).collect();
        if let (Some(args), true) = (args, &swapped != given) {
            error.next.push(Hint { tool: def.name, why: "the same call with one of them", args });
        }
    }
    error
}

fn swapped(value: &Value, target: &str, choice: &str) -> Value {
    match value {
        Value::String(text) if text == target || text.strip_prefix("pcb:") == Some(target) => Value::String(choice.to_owned()),
        Value::Array(items) => Value::Array(items.iter().map(|item| swapped(item, target, choice)).collect()),
        Value::Object(map) => Value::Object(map.iter().map(|(key, item)| (key.clone(), swapped(item, target, choice))).collect()),
        other => other.clone(),
    }
}

impl Started {
    fn done(reply: Reply) -> Started {
        Started::Done(Ok(reply))
    }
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

pub fn design_file(path: &Path) -> Option<std::path::PathBuf> {
    if !path.is_dir() {
        return None;
    }
    let files: Vec<std::path::PathBuf> = std::fs::read_dir(path).ok()?.flatten().map(|entry| entry.path()).filter(|path| path.is_file()).collect();
    ["kicad_pro", "kicad_pcb", "kicad_sch"].into_iter().find_map(|wanted| {
        let mut found = files.iter().filter(|file| file.extension().is_some_and(|extension| extension == wanted));
        found.next().filter(|_| found.next().is_none()).cloned()
    })
}

pub fn open(mut args: Value, syntax: Syntax) -> Result<(Engine, Reply), String> {
    let format = format_of(&mut args).map_err(|error| Out { format: Format::Toon, syntax }.error(&error))?;
    let out = Out { format, syntax };
    let mut args: OpenArgs = parse("open", args).map_err(|error| out.error(&error))?;
    if let Some(file) = design_file(Path::new(&args.path)) {
        args.path = file.to_string_lossy().into_owned();
    }
    let engine = Engine::open(Path::new(&args.path))
        .map_err(|error| out.error(&AxError::new(Fault::Refused, Some(&args.path), error.to_string(), "pass the path of a .kicad_pro, .kicad_sch or .kicad_pcb file")))?;
    let ax = engine.ax();
    ax.prepare_check();
    let summary = ax.summary();
    let text = out.text(&summary, &[]);
    Ok((engine, Reply::text(text)))
}

pub fn base64(bytes: &[u8]) -> String {
    base64_encode(bytes)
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
            Ok(Reply::text(out.text(&facts, &out.hints(&next, |_| false))))
        }
        None => {
            let summary = ax.summary();
            Ok(Reply::text(out.text(&summary, &out.hints(&summary.next, |_| false))))
        }
    }
}

fn find(engine: &Engine, args: Value, out: Out) -> Result<Reply, AxError> {
    let query: Query = parse("find", facade::facade_lengths(args)?)?;
    let ax = engine.ax();
    let only_near = Query { near: None, radius: None, limit: None, ..query.clone() } == Query::default();
    if let (Some(place), true) = (&query.near, only_near) {
        let around = ax.near(place, query.radius.unwrap_or(DEFAULT_RADIUS_MM), query.limit.unwrap_or(AROUND_LIMIT))?;
        return Ok(Reply::text(out.text(&around, &around.next)));
    }
    let found = ax.find(&query)?;
    Ok(Reply::text(out.text(&found, &found.next)))
}

fn check(engine: &Engine, args: Value, out: Out) -> Result<Started, AxError> {
    let args: CheckArgs = parse("check", facade::facade_lengths(args)?)?;
    let job = engine.ax().check(&args)?;
    let pages: Vec<String> = match (out.syntax, &engine.design().schematic) {
        (Syntax::Shell, Some(schematic)) => schematic.hierarchy.iter().map(|path| path.page_number.clone()).collect(),
        _ => Vec::new(),
    };
    Ok(Started::Away(Box::new(move |_| {
        let mut report = job.run();
        if out.syntax == Syntax::Shell {
            shell_render_hints(&pages, &mut report);
        }
        let next = out.hints(&report.next, |hint| hint.tool == "check" && hint.args.iter().any(|(name, _)| *name == "box"));
        Ok(Reply::text(out.text(&report, &next)))
    })))
}

fn review(engine: &Engine, mut args: Value, out: Out) -> Result<Reply, AxError> {
    if let Some(map) = args.as_object_mut() {
        match map.remove("review") {
            None | Some(Value::Bool(true)) => {}
            Some(other) => return Err(AxError::argument("review", format!("review is {other}; it takes true or false"), "pass review: true for the design review, false or nothing for DRC")),
        }
    }
    let args: ReviewArgs = parse("check", args)?;
    let review = engine.ax().review(&args)?;
    Ok(Reply::text(out.text(&review, &review.next)))
}

fn shell_render_hints(pages: &[String], report: &mut Report) {
    let Report { next, spots, .. } = report;
    for hint in next.iter_mut().filter(|hint| hint.tool == "render") {
        let n = hint.args.iter().find(|(name, _)| *name == "violation").and_then(|(_, n)| n.as_u64()).unwrap_or(0) as usize;
        let Some(spot) = spots.get(n.wrapping_sub(1)) else { continue };
        let (sheet, at) = (spot.sheet, spot.at);
        let (x, y, span) = match sheet {
            Some(_) => (sch_mm(i64::from(at.x)), sch_mm(i64::from(at.y)), 10.0),
            None => (mm(i64::from(at.x)), mm(i64::from(at.y)), 3.0),
        };
        let area = json!([x - span, y - span, x + span, y + span]);
        *hint = match sheet.and_then(|index| pages.get(index)) {
            Some(page) => Hint::new("render", hint.why).arg("view", "schematic").arg("sheet", page.as_str()).arg("box", area),
            None => Hint::new("render", hint.why).arg("box", area).arg("annotate", json!(["drc"])),
        };
    }
}

fn render(engine: &Engine, views: &mut Views, args: Value, out: Out) -> Result<Started, AxError> {
    let args: RenderArgs = parse("render", facade::facade_lengths(args)?)?;
    let reply = move |(picture, png): (Picture, Vec<u8>)| Reply { text: out.text(&picture, &[]), images: vec![png] };
    Ok(match picture::start(engine, views, args)? {
        Drawing::Done(picture, png) => Started::done(reply((picture, png))),
        board => Started::Away(Box::new(move |views| board.finish(views).map(reply).map_err(|error| out.error(&error)))),
    })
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
    let next = out.hints(&edited.next, |hint| !edited.applied && hint.tool == "edit");
    Ok(Reply::text(out.text(&briefly(&edited), &next)))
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
    if args.limit == Some(0) {
        return Err(AxError::argument("limit", "the limit is 1 or more", format!("leave it out for {DEFAULT_QUERY_LIMIT}")));
    }
    let given = if args.args.is_null() { Value::Object(serde_json::Map::new()) } else { args.args };
    let resolved = engine.ax().resolve_query(&args.name, &given)?;
    let value = engine.query(&args.name, &resolved).map_err(|error| match error {
        CommandError::UnknownCommand(_) => facade::unknown_name(AxError::new(Fault::NotFound, Some(&args.name), "no engine query has this name", ""), &args.name, "query"),
        CommandError::Argument { name, reason } => AxError::argument(&name, reason, "search lists the arguments").then(Hint::new("search", "the arguments of the query").arg("query", args.name.as_str()).arg("detail", true)),
        other => AxError::new(Fault::Refused, Some(&args.name), other.to_string(), "fix the arguments and call again"),
    })?;
    let value = facade::answer(&args.name, &resolved, value);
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
    #[serde(default)]
    detail: bool,
}

const DETAIL_HITS: usize = 3;
const DETAIL_HITS_MOST: usize = 6;
const DETAIL_BYTES_PER_HIT: usize = 500;
const DETAIL_ENVELOPE_BYTES: usize = 100;

#[derive(Serialize)]
struct Searched {
    matches: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    showing: Option<String>,
    results: Vec<String>,
}

#[derive(Serialize)]
struct Explained {
    name: String,
    via: &'static str,
    about: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    args: Vec<String>,
}

#[derive(Serialize)]
struct Detailed {
    matches: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    showing: Option<String>,
    results: Vec<Explained>,
}

pub const KEYWORDS: &str = " Also found by:";

fn shown(about: &str) -> &str {
    about.split(KEYWORDS).next().unwrap_or(about)
}

fn first_sentence(text: &str) -> &str {
    let text = shown(text);
    text.find(". ").map_or(text, |end| &text[..=end])
}

const GIST_CHARS: usize = 100;

fn gist(about: &str) -> String {
    let sentence = first_sentence(about).trim_end_matches('.');
    let quoted = |at: usize| sentence[..at].matches('"').count() % 2 == 1 || sentence[..at].matches('{').count() > sentence[..at].matches('}').count();
    let end = [", as KiCad", " as KiCad", ": "].iter().flat_map(|cut| sentence.match_indices(cut)).map(|(at, _)| at).filter(|&at| !quoted(at)).min().unwrap_or(sentence.len());
    let short = &sentence[..end];
    if short.chars().count() <= GIST_CHARS {
        return format!("{short}.");
    }
    let cut: String = short.chars().take(GIST_CHARS).collect();
    format!("{}...", cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head))
}

const SIGNATURE_OPTIONALS: usize = 6;

fn signature(doc: &Doc) -> String {
    if doc.args.is_empty() {
        return doc.name.clone();
    }
    let required = doc.args.iter().filter(|arg| arg.need == "required").map(|arg| format!("{}: {}", arg.name, arg.kind));
    let optional: Vec<&str> = doc.args.iter().filter(|arg| arg.need != "required").map(|arg| arg.name.as_str()).collect();
    let mut args: Vec<String> = required.chain(optional.iter().take(SIGNATURE_OPTIONALS).map(|name| format!("{name}?"))).collect();
    if optional.len() > SIGNATURE_OPTIONALS {
        args.push(format!("+{} more", optional.len() - SIGNATURE_OPTIONALS));
    }
    format!("{}({})", doc.name, args.join(", "))
}

fn explained(doc: &Doc) -> Explained {
    let args = doc
        .args
        .iter()
        .map(|arg| {
            let default = if arg.need == "has default" { arg.about.rsplit_once(" Default ").map(|(_, default)| format!(" Default {default}")).unwrap_or_default() } else { String::new() };
            let optional = if arg.need == "required" { "" } else { "?" };
            format!("{}{optional}: {}. {}{default}", arg.name, arg.kind, gist(&arg.about))
        })
        .collect();
    let about = if doc.args.is_empty() { shown(&doc.about).to_owned() } else { first_sentence(&doc.about).to_owned() };
    Explained { name: doc.name.clone(), via: doc.via, about, args }
}

fn compact(doc: &Doc) -> Explained {
    Explained { name: doc.name.clone(), via: doc.via, about: gist(&doc.about), args: vec![format!("{}; search {:?} explains each argument", signature(doc), doc.name)] }
}

fn within_detail_budget(docs: &[&Doc], needs: usize) -> Vec<Explained> {
    let hits = needs.clamp(DETAIL_HITS, DETAIL_HITS_MOST);
    let budget = hits * DETAIL_BYTES_PER_HIT - DETAIL_ENVELOPE_BYTES;
    let size = |one: &Explained| serde_json::to_string(one).map_or(0, |text| text.len());
    let docs = &docs[..hits.min(docs.len())];
    let mut kept: Vec<(Explained, bool)> = docs.iter().map(|doc| (explained(doc), false)).collect();
    while kept.iter().map(|(one, _)| size(one)).sum::<usize>() > budget {
        let Some(largest) = kept.iter().enumerate().filter(|(_, (_, compacted))| !compacted).max_by_key(|(_, (one, _))| size(one)).map(|(index, _)| index) else { break };
        kept[largest] = (compact(docs[largest]), true);
    }
    kept.into_iter().map(|(one, _)| one).collect()
}

const EDITOR_GROUPS: [&str; 17] = [
    "footprint.", "footprint_item.", "footprint_library.", "lib_symbol.", "lib_pin.", "lib_item.", "lib_shape.", "lib_field.", "symbol_library.", "library.", "ds_item.", "ds_settings.", "design_block.", "vcs.", "pcm.", "sim.",
    "viewports_",
];
const EDITOR_WORDS: [&str; 15] = ["editor", "lib_", "symbol library", "footprint library", "library table", "libraries", "design block", "worksheet", "drawing sheet", " git", "vcs", "pcm", "simulat", "spice", "viewport"];

fn searched<'d>(docs: &'d [Doc], query: &str, limit: usize) -> (usize, Vec<&'d Doc>) {
    let wanted = query.to_lowercase();
    let editors = EDITOR_WORDS.iter().any(|word| wanted.contains(word)) || docs.iter().any(|doc| doc.name == query.trim());
    if !editors {
        let board: Vec<&Doc> = docs.iter().filter(|doc| !EDITOR_GROUPS.iter().any(|group| doc.name.starts_with(group))).collect();
        let owned: Vec<Doc> = board.into_iter().cloned().collect();
        let (matches, found) = facade::search(&owned, query, limit);
        if matches > 0 {
            let names: Vec<&str> = found.iter().map(|doc| doc.name.as_str()).collect();
            let kept: Vec<&Doc> = names.iter().filter_map(|name| docs.iter().find(|doc| doc.name == *name)).collect();
            return (matches, kept);
        }
    }
    facade::search(docs, query, limit)
}

fn search(docs: &[Doc], args: Value, out: Out) -> Result<Reply, AxError> {
    let args: SearchArgs = parse("search", args)?;
    if args.limit == Some(0) {
        return Err(AxError::argument("limit", "the limit is 1 or more", format!("leave it out for {DEFAULT_SEARCH_LIMIT}")));
    }
    let limit = args.limit.unwrap_or(DEFAULT_SEARCH_LIMIT);
    let (matches, results) = searched(docs, &args.query, limit);
    if matches == 0 {
        return Err(AxError::new(Fault::NotFound, Some(&args.query), format!("no command or query of {} matches these words", docs.len()), "try other words, such as the object (track, zone, symbol) and the action (move, set, add)"));
    }
    if let Some(doc) = results.iter().find(|doc| doc.name == args.query.trim()) {
        return Ok(Reply::text(out.text(&Detailed { matches: 1, showing: None, results: vec![explained(doc)] }, &[])));
    }
    if args.detail {
        let needs = args.query.split([';', ',']).filter(|need| !need.trim().is_empty()).count();
        let results = within_detail_budget(&results, needs);
        let showing = (matches > results.len()).then(|| format!("{} of {matches}", results.len()));
        return Ok(Reply::text(out.text(&Detailed { matches, showing, results }, &[])));
    }
    let showing = (matches > results.len()).then(|| format!("{} of {matches}", results.len()));
    let lines = results.iter().map(|doc| format!("{} [{}] {}", signature(doc), doc.via, gist(&doc.about))).collect();
    Ok(Reply::text(out.text(&Searched { matches, showing, results: lines }, &[])))
}

#[derive(Serialize)]
struct Saved {
    written: Vec<String>,
    revision: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    upgraded: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    warning: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    not_written: Vec<String>,
}

fn older_schematic_format(engine: &Engine) -> Option<i32> {
    let schematic = engine.design().schematic.as_ref()?;
    let version = schematic.screens[schematic.top_levels[0].screen].screen.version;
    (version < kelvin_engine::sch::SEXPR_SCHEMATIC_FILE_VERSION).then_some(version)
}

fn save(engine: &mut Engine, args: Value, out: Out) -> Result<Reply, AxError> {
    if let Some(checked) = parse::<SaveArgs>("save", args)?.checked {
        engine.checked_save_holds(&checked).map_err(|why| AxError::new(Fault::Refused, None, format!("nothing was written: {why}"), "save again, which checks what is there now"))?;
    }
    let older = older_schematic_format(engine);
    let written = engine.save().map_err(|error| AxError::new(Fault::Refused, None, error.to_string(), "the files written before the error stay written; fix the cause and save again"))?;
    let upgraded = older.filter(|_| written.iter().any(|path| path.extension().is_some_and(|ext| ext == "kicad_sch"))).map(|version| {
        format!("the schematic was in the older file format {version}; as in KiCad 10, a changed schematic writes every sheet in format {}", kelvin_engine::sch::SEXPR_SCHEMATIC_FILE_VERSION)
    });
    let warning = engine.save_warning(&written);
    let next: Vec<Hint> = warning.iter().map(|_| Hint::new("edit", "create the project file, then save again").arg("calls", json!([{ "command": CREATE_PROJECT_CALL }]))).collect();
    let dir = engine.design().dir.clone();
    let written = written.iter().map(|path| path.strip_prefix(&dir).unwrap_or(path).to_string_lossy().replace('\\', "/")).collect();
    let not_written = engine.kept_sheets().to_vec();
    Ok(Reply::text(out.text(&Saved { written, revision: engine.revision(), upgraded, warning, not_written }, &next)))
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
    let (edited, _) = facade::undo(engine, args.redo, None)?;
    Ok(Reply::text(out.text(&briefly(&edited), &out.hints(&edited.next, |_| false))))
}

const WARNINGS_SHOWN: usize = 3;
const CHANGES_SHOWN: usize = 8;

fn briefly<T: Serialize>(reply: &T) -> Value {
    let mut value = serde_json::to_value(reply).expect("replies serialize");
    let Some(fields) = value.as_object_mut() else { return value };
    if let Some(Value::Array(warnings)) = fields.get_mut("warnings")
        && warnings.len() > WARNINGS_SHOWN + 1
    {
        let total = warnings.len();
        warnings.truncate(WARNINGS_SHOWN);
        warnings.push(json!(format!("+{} more of {total}", total - WARNINGS_SHOWN)));
    }
    if let Some(Value::Array(items)) = fields.get_mut("items")
        && items.len() > CHANGES_SHOWN + 1
    {
        let more = items.len() - CHANGES_SHOWN;
        items.truncate(CHANGES_SHOWN);
        fields.insert("items_more".to_owned(), json!(more));
    }
    value
}
