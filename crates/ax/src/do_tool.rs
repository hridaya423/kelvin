use std::collections::{BTreeMap, BTreeSet};

use kelvin_engine::ax::toon;
use serde_json::{Map, Value, json};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Answer {
    pub text: String,
    pub png_base64: Vec<String>,
}

pub const INSTRUCTIONS: &str = "Kelvin edits KiCad 10 designs. Do a whole task in one or two `do` calls: {path, code, save: true}. path (a project folder, .kicad_pro, .kicad_pcb or .kicad_sch) opens the design (`open` is only for the digest). The reply lists what changed (`changed` names the properties), the DRC and ERC rules that got worse or better, and the files written with their revision: that is the proof. All below is exact: no `search` needed. Without save a change stays in memory for the next call; do {undo:\"undo\"} takes it back.\n\
code is a JavaScript function body; return a short answer. kelvin.* is synchronous (no await). find, summary and drc.local take and give mm; apply, query and board.* take and give whole nm: write mm(1.27). Names: R1, U3.14 or U3:14, +3V3, F.Cu, a #handle or id from a result.\n\
READ\n\
kelvin.find({kind, ref, value, net, layer, near:\"U1\", radius, box:[x1,y1,x2,y2], fields:[..], limit}) is an ARRAY of rows (r.matches is the count); ref, value, net take *. By kind, default fields (or fields:[\"*\"]):\n\
 part {ref,value,x,y,side} (footprint angle pads id x1 y1 x2 y2 courtyard) | pad {pad:\"U3.14\",net,x,y} (layers w h shape drill id) | net {net,pads,unrouted} (class length vias)\n\
 track {id,net,layer,width,x1,y1,x2,y2} (length) | via {id,net,x,y,size,drill} | zone {id,net,layers,priority} (name keepout x1 y1 x2 y2) | symbol {ref,value,sheet,x,y} (lib unit id)\n\
kelvin.drc() and kelvin.erc() -> {errors, warnings, rules:[{rule,severity,count}], violations:[{rule,severity,text,items:[{id,text}]}], unconnected, parity} (mm: drc items have at, box, tracks from,to,width; erc violations at; item.set Position X/Y moves at). kelvin.drc.local({parts:[\"C50\"]}) checks around a change -> {errors, warnings, rules:[{rule,severity,count,violations:[{x,y,items,detail}]}]}. kelvin.item(\"R1\" or id). kelvin.properties(id). kelvin.board.outline() -> {polygons:[{outline:[[x,y]],holes}]}; kelvin.board.zonesAt([[x,y]]) -> per point the filled copper [{net,layer}].\n\
kelvin.query(name, args): \"board.net_inspector\" {filter} -> {nets:[{name,total_length,track_length,vias,pads}]}; \"design.audit\" {check:\"rail_mismatch\", net} or {check:\"missing_3d\"} -> {rows} (complete, trust it); \"board.footprint_field_table\" {footprint:\"R1\"} -> {fields:[{id,name,text,x,y,layer,shown,width,height,thickness}]}; \"schematic.kicad_netlist\".\n\
EDIT: kelvin.apply(command, args) -> {description, output}; or kelvin.apply([{command,args}]). A script that throws changes nothing. Names in one apply are read before it runs: place in one apply, route in the next. Run zone.fill after placing or routing (autoroute does) on a board with pours. Use these, not your own code:\n\
 board.place_footprint {footprint:\"Lib:Name\", near:\"U2.14\" (a free spot beside it) or at:[x,y], reference, value, nets:{\"1\":\"VCC\"}, side:\"front\"|\"back\", orientation}\n\
 board.route {from:\"C50.1\", to:\"U2.14\", net, layer, width} | board.add_track {layer, start:[x,y], end:[x,y], width} | board.add_via {at:[x,y], net, diameter, drill} | board.autoroute {nets:[\"GND\"]} or {nets:[\"D+\",\"D-\"],pairs:true}\n\
 board.route_diff_pair {from:\"J1:2\", to:\"U1:30\", gap, layer, waypoints:[[x,y]], vias:[[x,y]]} | zone.fill {} | board.stitch_vias {net, spacing, offset, diameter, drill, fill_gaps:true} (refills zones; fill_gaps takes every spot with room, add none by hand; output {placed, removed_for})\n\
 item.move {ids:[\"R1\"], dx, dy} | item.delete {ids} | item.set {id, property, value} with property \"Position X\", \"Width\", \"Visible\", ... (field table ids work, to move a reference text)\n\
 board.edit_text_and_graphics {selection:[\"R1\"], references, values, text_width, text_height, thickness, visible, layer} | board.exchange_footprints {mode:\"change\", match:\"reference\", pattern:\"C6\", footprint:\"Lib:Name\"}\n\
 schematic: field.set {id:\"C6\", field:\"Value\", text, at, visible} | schematic.annotate {scope} | wire.add {document, points} | board.update_from_schematic {} | board.repeat_layout | board.repeat_sheet {from_sheet, to_sheet, offset}";

const LISTED: usize = 1_000;
const CHECKED_FILES: [&str; 4] = [".kicad_pcb", ".kicad_sch", ".kicad_pro", ".kicad_dru"];
const SAME_PLACE_MM: f64 = 1.0;

pub type Inner<S> = fn(&mut S, &str, Value) -> Result<Answer, String>;

#[cfg(test)]
fn said(text: String) -> Answer {
    Answer { text, png_base64: Vec::new() }
}

fn as_json(output: Answer) -> Result<Value, String> {
    serde_json::from_str(&output.text).map_err(|error| format!("a reply that should be JSON is not: {error}"))
}

fn with_json(mut args: Value) -> Value {
    args["format"] = json!("json");
    args
}

fn script_of(plan: &[Value]) -> Result<String, String> {
    let steps = serde_json::to_string(plan).map_err(|error| error.to_string())?;
    Ok(format!(
        "const plan = {steps}; const made = [];\nplan.forEach((step, at) => {{ try {{ const done = kelvin.apply(step); if (done.output !== undefined) made.push(done.output); }} catch (e) {{ if (e && typeof e === 'object') e.target = 'plan[' + at + '] ' + step.command; throw e; }} }});\nreturn made.length ? made : undefined;"
    ))
}

enum Action {
    Code(String),
    Plan(Vec<Value>),
    Plugin(Map<String, Value>),
    Undo { redo: bool },
}

#[derive(Clone, Copy, PartialEq)]
enum Verify {
    All,
    Drc,
    Erc,
    Off,
}

struct Request {
    action: Option<Action>,
    preview: bool,
    verify: Verify,
    save: bool,
}

const TAKES: [&str; 7] = ["code", "plan", "plugin", "undo", "preview", "verify", "save"];

fn flag(given: &Map<String, Value>, name: &str) -> Result<bool, String> {
    match given.get(name) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(value)) => Ok(*value),
        Some(other) => Err(format!("do: {name} takes true or false, not {other}")),
    }
}

fn parse(args: &Value) -> Result<Request, String> {
    let Some(given) = args.as_object() else { return Err("do takes an object: {code}, {plan}, {plugin} or {undo}".to_owned()) };
    let unknown: Vec<&str> = given.keys().map(String::as_str).filter(|key| !TAKES.contains(key)).collect();
    if !unknown.is_empty() {
        return Err(format!("do has no argument {}; it takes {}", unknown.join(", "), TAKES.join(", ")));
    }
    let (preview, save) = (flag(given, "preview")?, flag(given, "save")?);
    let named: Vec<&str> = TAKES[..4].iter().copied().filter(|key| given.get(*key).is_some_and(|value| !value.is_null())).collect();
    if named.len() > 1 || (named.is_empty() && !save) {
        return Err(format!("do takes one of code, plan, plugin or undo{}; got {}. Example: do {{code: \"return kelvin.find({{kind: 'part', ref: 'R1'}})\"}}", if save { "" } else { ", or save alone" }, if named.is_empty() { "none".to_owned() } else { named.join(" and ") }));
    }
    let action = match named.first().copied() {
        None => None,
        Some("code") => Some(Action::Code(given["code"].as_str().ok_or("do: code is the text of a function body")?.to_owned())),
        Some("plan") => Some(Action::Plan(given["plan"].as_array().filter(|plan| !plan.is_empty() && plan.iter().all(Value::is_object)).ok_or("do: plan is a list of {command, args}, at least one")?.clone())),
        Some("plugin") => Some(Action::Plugin(given["plugin"].as_object().ok_or("do: plugin is an object such as {action: \"list\"}")?.clone())),
        _ => Some(Action::Undo {
            redo: match given["undo"].as_str() {
                Some("undo") => false,
                Some("redo") => true,
                _ => return Err(format!("do: undo takes \"undo\" or \"redo\", not {}", given["undo"])),
            },
        }),
    };
    match &action {
        Some(Action::Undo { .. }) if preview => return Err("do: undo and redo have no preview; do one and take it back with the other".to_owned()),
        Some(Action::Plugin(plugin)) if preview && !matches!(plugin.get("action").and_then(Value::as_str), Some("run" | "list")) => {
            return Err("do: preview goes with plugin action run or list; the other actions write files".to_owned());
        }
        _ => {}
    }
    let verify = match given.get("verify").filter(|value| !value.is_null()).map(|value| value.as_str().ok_or(value)) {
        None => Verify::All,
        Some(Ok("both")) => Verify::All,
        Some(Ok("drc")) => Verify::Drc,
        Some(Ok("erc")) => Verify::Erc,
        Some(Ok("none")) => Verify::Off,
        Some(other) => return Err(format!("do: verify {} is not drc, erc, both or none", other.map_or_else(ToString::to_string, |text| format!("{text:?}")))),
    };
    Ok(Request { action, preview, verify, save })
}

struct Facts {
    board: bool,
    schematic: bool,
    unsaved: Vec<String>,
}

fn unchecked_files(unsaved: &[String]) -> Vec<&str> {
    unsaved.iter().map(String::as_str).filter(|file| !CHECKED_FILES.iter().any(|kind| file.ends_with(kind))).collect()
}

fn facts_of<S>(state: &mut S, inner: Inner<S>) -> Result<Facts, String> {
    let summary = inner(state, "summary", with_json(json!({}))).and_then(as_json)?;
    let (board, schematic) = (summary.get("board").is_some(), summary.get("schematic").is_some());
    let unknown = !board && !schematic;
    Ok(Facts { board: board || unknown, schematic: schematic || unknown, unsaved: summary["unsaved"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect() })
}

fn check<S>(state: &mut S, inner: Inner<S>, erc: bool, saved: bool) -> Result<Value, String> {
    let mut args = json!({ "erc": erc, "per_rule": LISTED, "identities": true });
    if saved {
        args["saved"] = json!(true);
    }
    inner(state, "check", with_json(args)).and_then(as_json)
}

fn breaks_parity(verdict: &Value, unsaved: &[String]) -> bool {
    unsaved.iter().any(|file| file.ends_with(".kicad_pcb")) && verdict["worse"].as_array().into_iter().flatten().any(|row| row["rule"] == "net_conflict")
}

type Counts = BTreeMap<(String, String), (usize, bool, Vec<Value>)>;

fn counts(report: &Value) -> (Counts, [u64; 2]) {
    let mut found = Counts::new();
    for group in report["rules"].as_array().into_iter().flatten() {
        let key = (group["rule"].as_str().unwrap_or_default().to_owned(), group["severity"].as_str().unwrap_or_default().to_owned());
        found.insert(key, (group["count"].as_u64().unwrap_or(0) as usize, group["capped"] == true, group["violations"].as_array().cloned().unwrap_or_default()));
    }
    (found, [report["errors"].as_u64().unwrap_or(0), report["warnings"].as_u64().unwrap_or(0)])
}

struct Spot<'a> {
    sheet: &'a str,
    ids: Vec<&'a str>,
    names: Vec<&'a str>,
    at: Option<(f64, f64)>,
    detail: &'a str,
}

impl<'a> Spot<'a> {
    fn of(value: &'a Value) -> Spot<'a> {
        let mut ids: Vec<&str> = match value["uuids"].as_array() {
            Some(uuids) => uuids.iter().filter_map(Value::as_str).collect(),
            None => value["ids"].as_str().unwrap_or_default().split_whitespace().collect(),
        };
        let mut names: Vec<&str> = value["items"].as_str().unwrap_or_default().split(", ").collect();
        ids.sort_unstable();
        names.sort_unstable();
        Spot { sheet: value["sheet"].as_str().unwrap_or_default(), ids, names, at: value["x"].as_f64().zip(value["y"].as_f64()), detail: value["detail"].as_str().unwrap_or_default() }
    }

    fn same_items(&self, other: &Spot) -> bool {
        !self.ids.is_empty() && self.ids == other.ids
    }

    fn same_names_here(&self, other: &Spot) -> bool {
        self.names == other.names
            && (self.names != [""] || self.detail == other.detail)
            && match (self.at, other.at) {
                (Some((x, y)), Some((u, v))) => (x - u).hypot(y - v) <= SAME_PLACE_MM,
                (None, None) => true,
                _ => false,
            }
    }

    fn renamed(&self, other: &Spot) -> bool {
        self.ids.is_empty() && other.ids.is_empty() && self.at.is_some() && self.at == other.at && self.detail == other.detail
    }
}

fn unmatched<'a>(before: &[Value], after: &'a [Value]) -> (Vec<&'a Value>, usize) {
    let old: Vec<Spot> = before.iter().map(Spot::of).collect();
    let mut taken = vec![false; old.len()];
    let mut open: Vec<(&Value, Spot)> = after.iter().map(|value| (value, Spot::of(value))).collect();
    for same in [Spot::same_items, Spot::same_names_here, Spot::renamed] {
        open.retain(|(_, spot)| {
            let found = (0..old.len()).find(|&at| !taken[at] && old[at].sheet == spot.sheet && same(&old[at], spot));
            if let Some(at) = found {
                taken[at] = true;
            }
            found.is_none()
        });
    }
    (open.into_iter().map(|(value, _)| value).collect(), taken.iter().filter(|taken| !**taken).count())
}

fn delta(before: &Value, after: &Value) -> (Value, bool) {
    let ((was, [errors_before, warnings_before]), (now, [errors_after, warnings_after])) = (counts(before), counts(after));
    let mut worse = Vec::new();
    let mut better = Vec::new();
    let mut unproven = Vec::new();
    let mut new_errors = false;
    let none = (0, false, Vec::new());
    let keys: BTreeSet<&(String, String)> = was.keys().chain(now.keys()).collect();
    for key in keys {
        let ((old, capped_before, listed_before), (count, capped_after, listed_after)) = (was.get(key).unwrap_or(&none), now.get(key).unwrap_or(&none));
        let complete = !capped_before && !capped_after && listed_before.len() == *old && listed_after.len() == *count;
        let (fresh, gone) = unmatched(listed_before, listed_after);
        let (more, fewer) = if complete { (fresh.len(), gone) } else { (count.saturating_sub(*old), old.saturating_sub(*count)) };
        if !complete && key.1 == "error" && *count > 0 {
            new_errors = true;
            unproven.push(json!(key.0));
        }
        if more > 0 {
            new_errors |= key.1 == "error";
            let sample: Vec<Value> = fresh
                .into_iter()
                .take(3)
                .map(|spot| {
                    let mut spot = spot.clone();
                    if let Some(fields) = spot.as_object_mut() {
                        fields.remove("uuids");
                    }
                    spot
                })
                .collect();
            worse.push(json!({ "rule": key.0, "severity": key.1, "more": more, "spots": sample }));
        }
        if fewer > 0 {
            better.push(json!({ "rule": key.0, "severity": key.1, "fewer": fewer }));
        }
    }
    let mut verify = Map::new();
    verify.insert("errors".into(), json!([errors_before, errors_after]));
    verify.insert("warnings".into(), json!([warnings_before, warnings_after]));
    for (name, rows) in [("worse", worse), ("better", better), ("not_countable", unproven)] {
        if !rows.is_empty() {
            verify.insert(name.into(), Value::Array(rows));
        }
    }
    (Value::Object(verify), new_errors)
}

const NEW_ERROR: &str = "an error is new";
const UNCOUNTED: &str = "a rule has more errors than are listed, so a new one cannot be ruled out";
const RULES_CHANGED: &str = "the design rules changed too";
const NOT_CHECKED: &str = "a check did not run";
const PARITY: &str = "a pad's net no longer matches the schematic";
const NO_CHECK_FOR_THE_FILE: &str = "the save would write a file that no check covers";
const MOVED: &str = "the design changed while it was checked";

type Stamp = (Option<u64>, Option<String>);

fn stamp_of(report: &Value) -> Stamp {
    (report["revision"].as_u64(), report["project"].as_str().map(str::to_owned))
}

pub fn run<S>(state: &mut S, inner: Inner<S>, args: Value) -> Result<Answer, String> {
    let Request { action, preview, verify, save } = parse(&args)?;
    let output = match &action {
        None => None,
        Some(Action::Code(code)) => Some(inner(state, "execute", with_json(json!({ "code": code, "preview": preview })))?),
        Some(Action::Plan(plan)) => Some(inner(state, "execute", with_json(json!({ "code": script_of(plan)?, "preview": preview })))?),
        Some(Action::Plugin(plugin)) => {
            let mut plugin = Value::Object(plugin.clone());
            if preview {
                plugin["preview"] = json!(true);
            }
            Some(inner(state, "plugin", with_json(plugin))?)
        }
        Some(Action::Undo { redo }) => Some(inner(state, "undo", with_json(json!({ "redo": redo })))?),
    };
    let png_base64 = output.as_ref().map(|output| output.png_base64.clone()).unwrap_or_default();
    let mut reply = match &output {
        None => json!({}),
        Some(output) => serde_json::from_str(&output.text).ok().filter(Value::is_object).unwrap_or_else(|| json!({ "result": output.text })),
    };
    if let Some(object) = reply.as_object_mut() {
        object.remove("ok");
    }
    let applied = !preview && (reply["applied"] == true || matches!(action, Some(Action::Undo { .. })));
    let checks = !preview && if save { verify != Verify::Off } else { applied && verify != Verify::Off };
    let facts = checks.then(|| facts_of(state, inner));
    let unwritten = (applied && !save)
        .then(|| match &facts {
            Some(Ok(facts)) => facts.unsaved.clone(),
            _ => facts_of(state, inner).map(|facts| facts.unsaved).unwrap_or_default(),
        })
        .filter(|files| !files.is_empty());
    let mut verified = Map::new();
    let mut held: Vec<&str> = Vec::new();
    let mut unchecked = Vec::new();
    let mut seen: Vec<Stamp> = Vec::new();
    let mut clean = false;
    if save && let Some(Ok(facts)) = &facts {
        unchecked = unchecked_files(&facts.unsaved).into_iter().map(str::to_owned).collect();
        if !unchecked.is_empty() {
            held.push(NO_CHECK_FOR_THE_FILE);
        }
    }
    match &facts {
        Some(Err(_)) => held.push(NOT_CHECKED),
        Some(Ok(facts)) if applied || !facts.unsaved.is_empty() => {
            for (name, erc, present, asked) in [("drc", false, facts.board, Verify::Drc), ("erc", true, facts.schematic, Verify::Erc)] {
                let gated = save && present;
                if !gated && !(verify == asked || (verify == Verify::All && present)) {
                    continue;
                }
                let before = check(state, inner, erc, true).and_then(|report| match report["unread"].as_str() {
                    Some(why) => Err(format!("the saved files could not be read: {why}")),
                    None => Ok(report),
                });
                let verdict = match before.map(|before| (before, check(state, inner, erc, false))) {
                    Ok((before, Ok(after))) => {
                        seen.extend([stamp_of(&before), stamp_of(&after)]);
                        let (mut verdict, new_errors) = delta(&before, &after);
                        if verdict.get("not_countable").is_some() {
                            held.push(UNCOUNTED);
                        } else if new_errors {
                            held.push(NEW_ERROR);
                        }
                        if breaks_parity(&verdict, &facts.unsaved) {
                            held.push(PARITY);
                        }
                        if !after["not_checked"].is_null() {
                            held.push(NOT_CHECKED);
                            verdict["not_checked"] = after["not_checked"].clone();
                        }
                        if before["rules_changed"].as_array().is_some_and(|changed| !changed.is_empty()) {
                            held.push(RULES_CHANGED);
                            verdict["rules_changed"] = before["rules_changed"].clone();
                        }
                        verdict
                    }
                    Ok((_, Err(why))) => {
                        held.push(NOT_CHECKED);
                        json!({ "failed_after_the_change": why.lines().next().unwrap_or_default() })
                    }
                    Err(why) => {
                        held.push(NOT_CHECKED);
                        json!({ "skipped": why.lines().next().unwrap_or_default() })
                    }
                };
                verified.insert(name.to_owned(), verdict);
            }
        }
        Some(Ok(_)) => clean = true,
        None => {}
    }
    seen.dedup();
    if save && seen.len() > 1 {
        held.push(MOVED);
    }
    let saved = if !save {
        None
    } else if preview {
        Some(json!({ "no": "a preview changes nothing" }))
    } else if !held.is_empty() {
        held.dedup();
        Some(json!({ "no": format!("{}. Nothing was written; fix what is named, or leave it unsaved for the user to review", held.join("; ")) }))
    } else {
        let mut args = json!({});
        if checks {
            let (revision, project) = seen.pop().unwrap_or_default();
            args["checked"] = if clean { json!({ "clean": true }) } else { json!({ "revision": revision.unwrap_or_default(), "project": project }) };
        }
        match inner(state, "save", with_json(args)).and_then(as_json) {
            Ok(saved) => Some(saved),
            Err(why) if verified.is_empty() && reply.as_object().is_some_and(Map::is_empty) => return Err(why),
            Err(why) => Some(json!({ "failed": why })),
        }
    };
    if let Some(object) = reply.as_object_mut() {
        if !verified.is_empty() {
            object.insert("verify".into(), Value::Object(verified));
        }
        if !unchecked.is_empty() {
            object.insert("no_check_covers".into(), json!(unchecked));
        }
        if let Some(saved) = saved {
            object.insert("saved".into(), saved);
        }
        if let Some(files) = unwritten {
            object.insert("not_written_yet".into(), json!(format!("{}; do {{save: true}} writes the change", files.join(", "))));
        }
    }
    Ok(Answer { text: toon::to_string(&reply), png_base64 })
}

#[cfg(test)]
mod tests {
    use super::*;

    type Log = Vec<(String, Value)>;

    fn recorded(log: &mut Log, tool: &str, args: Value) -> Result<Answer, String> {
        let saved_files = args["saved"] == true;
        log.push((tool.to_owned(), args));
        let text = match tool {
            "check" => {
                let more = if saved_files { 0 } else { log.iter().filter(|(name, _)| name == "execute").count() };
                json!({ "errors": more, "warnings": 0, "rules": if more > 0 { json!([{ "rule": "clearance", "severity": "error", "count": more, "violations": [{ "items": "#abc123", "detail": "x" }] }]) } else { json!([]) } }).to_string()
            }
            "execute" => json!({ "applied": log.last().is_some_and(|(_, args)| args["preview"] != true), "changed": 1 }).to_string(),
            "save" => json!({ "saved": ["a.kicad_pcb"] }).to_string(),
            _ => "{}".to_owned(),
        };
        Ok(said(text))
    }

    fn refused(log: &mut Log, tool: &str, args: Value) -> Result<Answer, String> {
        log.push((tool.to_owned(), args));
        if tool == "execute" { Err("error: the design has unaccepted changes".to_owned()) } else { recorded(log, "check", json!({})) }
    }

    #[test]
    fn the_instructions_fit_what_claude_code_passes_on() {
        let length = super::INSTRUCTIONS.chars().count();
        assert!(length < 4_096, "Claude Code cuts MCP server instructions at about 4,096 characters: {length}");
    }

    #[test]
    fn a_do_with_code_sends_the_tools_the_same_calls_one_by_one_would() {
        let mut log = Log::new();
        run(&mut log, recorded, json!({ "code": "return 1;", "save": true, "verify": "none" })).unwrap();
        let names: Vec<&str> = log.iter().map(|call| call.0.as_str()).collect();
        assert_eq!(names, ["execute", "save"]);
        assert_eq!(log[0].1["code"], "return 1;");
        assert_eq!(log[1].1, json!({ "format": "json" }));
    }

    #[test]
    fn the_refusal_of_the_gate_comes_back_unchanged() {
        let mut log = Log::new();
        let error = run(&mut log, refused, json!({ "code": "kelvin.apply({})" })).err().unwrap();
        assert_eq!(error, "error: the design has unaccepted changes");
        assert!(log.iter().all(|call| call.0 != "save"));
    }

    #[test]
    fn a_new_error_stops_the_save_and_names_the_rule() {
        let mut log = Log::new();
        let reply = run(&mut log, recorded, json!({ "code": "return 1;", "save": true })).unwrap().text;
        assert!(reply.contains("clearance") && reply.contains("#abc123") && reply.contains("an error is new"), "{reply}");
        assert!(log.iter().all(|call| call.0 != "save"));
    }

    #[test]
    fn a_preview_runs_no_check_and_no_save() {
        let mut log = Log::new();
        run(&mut log, recorded, json!({ "code": "return 1;", "preview": true, "save": true })).unwrap();
        assert_eq!(log.iter().map(|call| call.0.as_str()).collect::<Vec<_>>(), ["execute"]);
    }

    #[test]
    fn a_wrong_argument_says_what_do_takes() {
        let mut log = Log::new();
        for args in [json!({ "script": "x" }), json!({ "code": "x", "plan": [] }), json!({}), json!({ "code": "x", "verify": "all" })] {
            let error = run(&mut log, recorded, args).err().unwrap();
            assert!(error.contains("do ") || error.contains("verify"), "{error}");
        }
        assert!(log.is_empty());
    }

    fn breaks(log: &mut Log, tool: &str, args: Value) -> Result<Answer, String> {
        if tool == "check" && args["saved"] != true {
            log.push((tool.to_owned(), args));
            return Err("error: the check could not run".to_owned());
        }
        recorded(log, tool, args)
    }

    fn writes_a_library(log: &mut Log, tool: &str, args: Value) -> Result<Answer, String> {
        log.push((tool.to_owned(), args));
        let changed = log.iter().any(|call| call.0 == "execute");
        Ok(said(match tool {
            "summary" => json!({ "board": {}, "unsaved": if changed { json!(["a.kicad_pcb", "parts.kicad_sym"]) } else { json!([]) } }).to_string(),
            "execute" => json!({ "applied": true }).to_string(),
            "check" => json!({ "errors": 0, "warnings": 0, "rules": [] }).to_string(),
            _ => json!({ "saved": [] }).to_string(),
        }))
    }

    #[test]
    fn a_save_that_would_write_a_library_is_held_back() {
        let mut log = Log::new();
        let reply = run(&mut log, writes_a_library, json!({ "code": "x", "save": true })).unwrap().text;
        assert!(reply.contains("no check covers") && reply.contains("parts.kicad_sym") && log.iter().all(|call| call.0 != "save"), "{reply}");
    }

    fn repoints_a_pad(log: &mut Log, tool: &str, args: Value) -> Result<Answer, String> {
        let saved_files = args["saved"] == true;
        log.push((tool.to_owned(), args));
        let rules = if saved_files { json!([]) } else { json!([{ "rule": "net_conflict", "severity": "warning", "count": 1, "violations": [{ "items": "R1.1", "detail": "d" }] }]) };
        Ok(said(match tool {
            "summary" => json!({ "board": {}, "unsaved": ["a.kicad_pcb"] }).to_string(),
            "execute" => json!({ "applied": true }).to_string(),
            "check" => json!({ "errors": 0, "warnings": 0, "rules": rules }).to_string(),
            _ => json!({ "saved": [] }).to_string(),
        }))
    }

    #[test]
    fn a_save_that_moves_a_pad_off_its_schematic_net_is_held_though_the_rule_only_warns() {
        let mut log = Log::new();
        let reply = run(&mut log, repoints_a_pad, json!({ "code": "x", "save": true })).unwrap().text;
        assert!(reply.contains("no longer matches the schematic") && log.iter().all(|call| call.0 != "save"), "{reply}");
    }

    fn never_matches_parity(log: &mut Log, tool: &str, args: Value) -> Result<Answer, String> {
        log.push((tool.to_owned(), args));
        Ok(said(match tool {
            "summary" => json!({ "board": {}, "unsaved": ["a.kicad_pcb"] }).to_string(),
            "execute" => json!({ "applied": true }).to_string(),
            "check" => json!({ "errors": 0, "warnings": 0, "rules": [], "not_checked": "schematic parity: the netlist of the schematic could not be made" }).to_string(),
            _ => json!({ "saved": [] }).to_string(),
        }))
    }

    #[test]
    fn a_save_is_held_while_parity_cannot_be_checked_even_if_it_never_could() {
        let mut log = Log::new();
        let reply = run(&mut log, never_matches_parity, json!({ "code": "x", "save": true })).unwrap().text;
        assert!(reply.contains("a check did not run") && reply.contains("netlist") && log.iter().all(|call| call.0 != "save"), "{reply}");
    }

    #[test]
    fn a_check_that_fails_only_after_the_change_stops_the_save() {
        let mut log = Log::new();
        let reply = run(&mut log, breaks, json!({ "code": "return 1;", "save": true })).unwrap().text;
        assert!(reply.contains("failed_after_the_change") && log.iter().all(|call| call.0 != "save"), "{reply}");
    }

    fn report(items: &[(&str, &str)]) -> Value {
        let violations: Vec<Value> = items.iter().map(|(items, detail)| json!({ "items": items, "detail": detail })).collect();
        json!({ "errors": items.len(), "warnings": 0, "rules": [{ "rule": "clearance", "severity": "error", "count": items.len(), "violations": violations }] })
    }

    #[test]
    fn an_error_that_takes_the_place_of_another_of_its_rule_is_new() {
        let (verdict, new_errors) = delta(&report(&[("A, B", "actual 0.10 mm")]), &report(&[("C, D", "actual 0.10 mm")]));
        assert!(new_errors, "{verdict}");
        assert_eq!((verdict["worse"][0]["more"].as_u64(), verdict["better"][0]["fewer"].as_u64()), (Some(1), Some(1)), "{verdict}");
    }

    #[test]
    fn another_segment_of_the_same_pair_at_the_same_place_is_not_new() {
        let at = |segment: &str, x: f64| json!({ "errors": 1, "warnings": 0, "rules": [{ "rule": "clearance", "severity": "error", "count": 1, "violations": [{ "items": "C11.1, track N B.Cu", "uuids": ["pad", segment], "x": x, "y": 1.0, "detail": "d" }] }] });
        let (verdict, new_errors) = delta(&at("one", 5.0), &at("other", 5.0));
        assert!(!new_errors && verdict.get("worse").is_none() && verdict.get("better").is_none(), "{verdict}");
        assert!(delta(&at("one", 5.0), &at("other", 9.0)).1, "the same names 4 mm away are another error");
    }

    #[test]
    fn the_same_items_with_another_measure_are_the_same_error() {
        let (verdict, new_errors) = delta(&report(&[("A, B", "actual 0.10 mm"), ("E, F", "x")]), &report(&[("A, B", "actual 0.20 mm")]));
        assert!(!new_errors && verdict.get("worse").is_none(), "{verdict}");
        assert_eq!(verdict["better"][0]["fewer"].as_u64(), Some(1), "{verdict}");
    }
}

#[cfg(test)]
mod attack {
    use super::*;

    fn spot(items: &str, ids: &str, sheet: &str, x: f64) -> Value {
        json!({ "items": items, "ids": ids, "sheet": sheet, "x": x, "y": 1.0, "detail": "d" })
    }

    fn one_rule(spots: Vec<Value>, capped: bool) -> Value {
        json!({ "errors": spots.len(), "warnings": 0, "rules": [{ "rule": "r", "severity": "error", "count": spots.len(), "capped": capped, "violations": spots }] })
    }

    #[test]
    fn attack_an_error_on_two_other_tracks_of_the_same_nets_is_new() {
        let before = one_rule(vec![spot("track GND F.Cu, track VCC F.Cu", "#aaaaaa #bbbbbb", "", 10.0)], false);
        let after = one_rule(vec![spot("track GND F.Cu, track VCC F.Cu", "#cccccc #dddddd", "", 90.0)], false);
        let (verdict, new_errors) = delta(&before, &after);
        assert!(new_errors, "{verdict}");
    }

    #[test]
    fn attack_a_second_error_of_a_known_name_that_replaces_another_is_new() {
        let x = |id: &str, at: f64| spot("via GND, track VCC F.Cu", id, "", at);
        let y = spot("R1.1, R2.1", "", "", 5.0);
        let before = one_rule(vec![x("#a1a1a1 #b1b1b1", 1.0), x("#a2a2a2 #b2b2b2", 2.0), y], false);
        let after = one_rule(vec![x("#a1a1a1 #b1b1b1", 1.0), x("#a2a2a2 #b2b2b2", 2.0), x("#a3a3a3 #b3b3b3", 3.0)], false);
        let (verdict, new_errors) = delta(&before, &after);
        assert!(new_errors, "{verdict}");
    }

    #[test]
    fn attack_an_erc_error_that_moves_to_another_sheet_is_new() {
        let before = one_rule(vec![spot("wire", "#aaaaaa", "/A/", 10.0)], false);
        let after = one_rule(vec![spot("wire", "#eeeeee", "/B/", 10.0)], false);
        let (verdict, new_errors) = delta(&before, &after);
        assert!(new_errors, "{verdict}");
    }

    #[test]
    fn attack_a_capped_rule_cannot_prove_that_nothing_is_new() {
        let held = vec![spot("U1.1, U1.2", "", "", 1.0); 3];
        let (verdict, new_errors) = delta(&one_rule(held.clone(), true), &one_rule(held, true));
        assert!(new_errors, "a rule that KiCad stopped counting is reported as unchanged: {verdict}");
    }

    #[test]
    fn attack_a_renamed_part_does_not_turn_its_old_errors_into_new_ones() {
        let before = one_rule(vec![spot("R1.1, R2.1", "", "", 5.0)], false);
        let after = one_rule(vec![spot("R101.1, R2.1", "", "", 5.0)], false);
        let (verdict, new_errors) = delta(&before, &after);
        assert!(!new_errors, "{verdict}");
    }

    type Log = Vec<(String, Value)>;

    fn clean(log: &mut Log, tool: &str, args: Value) -> Result<Answer, String> {
        log.push((tool.to_owned(), args.clone()));
        Ok(said(match tool {
            "check" => json!({ "errors": 0, "warnings": 0, "rules": [] }).to_string(),
            "execute" => json!({ "applied": args["preview"] != true }).to_string(),
            "undo" => json!({ "applied": true }).to_string(),
            "save" => json!({ "written": ["a.kicad_pcb"] }).to_string(),
            _ => "{}".to_owned(),
        }))
    }

    fn names(log: &Log) -> Vec<&str> {
        log.iter().map(|call| call.0.as_str()).collect()
    }

    #[test]
    fn attack_a_preview_given_as_a_string_never_applies() {
        let mut log = Log::new();
        let reply = run(&mut log, clean, json!({ "code": "x", "preview": "true", "save": true }));
        assert!(reply.is_err() || log.iter().all(|call| call.0 != "save" && (call.0 != "execute" || call.1["preview"] == true)), "{:?}", names(&log));
    }

    #[test]
    fn attack_undo_false_or_null_undoes_nothing() {
        for undo in [json!(false), json!(null), json!("no")] {
            let mut log = Log::new();
            let _ = run(&mut log, clean, json!({ "undo": undo, "save": true }));
            assert!(log.iter().all(|call| call.0 != "undo"), "undo {undo}: {:?}", names(&log));
        }
    }

    fn no_board(log: &mut Log, tool: &str, args: Value) -> Result<Answer, String> {
        if tool == "check" && args["erc"] != true {
            log.push((tool.to_owned(), args));
            return Err("error: the project has no board".to_owned());
        }
        clean(log, tool, args)
    }

    #[test]
    fn attack_a_save_that_no_check_looked_at_is_held_back() {
        let mut log = Log::new();
        let reply = run(&mut log, no_board, json!({ "code": "x", "save": true })).unwrap().text;
        assert!(log.iter().all(|call| call.0 != "save"), "{reply}");
    }

    #[test]
    fn attack_a_plugin_that_is_not_an_object_is_an_error_not_a_panic() {
        for plugin in [json!("list"), json!(["list"]), json!(7), json!(true)] {
            for preview in [false, true] {
                let outcome = std::panic::catch_unwind(|| {
                    let mut log = Log::new();
                    run(&mut log, clean, json!({ "plugin": plugin, "preview": preview })).map(|answer| answer.text)
                });
                assert!(outcome.is_ok(), "plugin {plugin} preview {preview} panics");
            }
        }
    }
}

#[cfg(test)]
mod attack2 {
    use super::*;

    type Log = Vec<(String, Value)>;

    fn clean(log: &mut Log, tool: &str, args: Value) -> Result<Answer, String> {
        log.push((tool.to_owned(), args.clone()));
        Ok(said(match tool {
            "check" => json!({ "errors": 0, "warnings": 0, "rules": [] }).to_string(),
            "execute" => json!({ "applied": args["preview"] != true }).to_string(),
            "save" => json!({ "written": ["a.kicad_pcb"] }).to_string(),
            _ => "{}".to_owned(),
        }))
    }

    #[test]
    fn gate2_every_flag_of_do_refuses_other_types_and_unknown_fields_reach_no_tool() {
        let odd = [json!("true"), json!("false"), json!(""), json!(0), json!(1), json!([]), json!([true]), json!({}), json!("none ")];
        for name in ["preview", "save", "verify", "undo", "code", "plan", "plugin"] {
            for value in &odd {
                if (name == "code" && value.is_string()) || (name == "plugin" && value.is_object()) {
                    continue;
                }
                let mut args = json!({});
                if !["code", "plan", "plugin", "undo"].contains(&name) {
                    args["code"] = json!("x");
                }
                args[name] = value.clone();
                let mut log = Log::new();
                let answer = run(&mut log, clean, args.clone()).map(|answer| answer.text);
                assert!(answer.is_err() && log.is_empty(), "{args} was taken: {answer:?} {log:?}");
            }
        }
        for args in [json!({ "code": "x", "Save": true }), json!({ "code": "x", "verify_": "none" }), json!([1]), json!("save"), json!(null), json!({ "save": null })] {
            let mut log = Log::new();
            assert!(run(&mut log, clean, args.clone()).is_err() && log.is_empty(), "{args}");
        }
    }

    fn pairs(rows: &[(&str, [&str; 2], f64)]) -> Value {
        let violations: Vec<Value> = rows.iter().map(|(items, uuids, x)| json!({ "items": items, "uuids": uuids, "x": x, "y": 1.0, "detail": "d" })).collect();
        json!({ "errors": rows.len(), "warnings": 0, "rules": [{ "rule": "clearance", "severity": "error", "count": rows.len(), "violations": violations }] })
    }

    #[test]
    fn gate2_two_errors_that_swap_partners_are_new() {
        let before = pairs(&[("A, B", ["a", "b"], 1.0), ("C, D", ["c", "d"], 50.0)]);
        let after = pairs(&[("A, D", ["a", "d"], 1.0), ("C, B", ["c", "b"], 50.0)]);
        let (verdict, new_errors) = delta(&before, &after);
        assert!(new_errors, "{verdict}");
    }

    fn reads(log: &mut Log, tool: &str, args: Value) -> Result<Answer, String> {
        if tool == "execute" {
            log.push((tool.to_owned(), args));
            return Ok(said(json!({ "result": 1 }).to_string()));
        }
        clean(log, tool, args)
    }

    #[test]
    fn attack2_a_script_that_only_reads_runs_no_full_check() {
        let mut log = Log::new();
        for _ in 0..3 {
            run(&mut log, reads, json!({ "code": "return 1;" })).unwrap();
        }
        let checks = log.iter().filter(|call| call.0 == "check").count();
        assert_eq!(checks, 0, "three reads ran {checks} full DRC and ERC runs");
    }
}
