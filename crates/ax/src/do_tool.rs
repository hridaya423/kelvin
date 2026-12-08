use std::collections::{BTreeMap, BTreeSet};

use kelvin_engine::ax::toon;
use serde_json::{Map, Value, json};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Answer {
    pub text: String,
    pub png_base64: Vec<String>,
}

const LISTED: usize = 1_000;

pub type Inner<S> = fn(&mut S, &str, Value) -> Result<Answer, String>;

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

type Counts = BTreeMap<(String, String), (usize, Vec<Value>)>;

fn counts(report: &Value) -> (Counts, [u64; 2]) {
    let mut found = Counts::new();
    for group in report["rules"].as_array().into_iter().flatten() {
        let key = (group["rule"].as_str().unwrap_or_default().to_owned(), group["severity"].as_str().unwrap_or_default().to_owned());
        found.insert(key, (group["count"].as_u64().unwrap_or(0) as usize, group["violations"].as_array().cloned().unwrap_or_default()));
    }
    (found, [report["errors"].as_u64().unwrap_or(0), report["warnings"].as_u64().unwrap_or(0)])
}

fn pair(spot: &Value) -> Vec<&str> {
    let mut names: Vec<&str> = spot["items"].as_str().unwrap_or_default().split(", ").collect();
    names.sort_unstable();
    names
}

fn unseen<'a>(spots: &'a [Value], against: &[Value]) -> Vec<&'a Value> {
    let known: BTreeSet<Vec<&str>> = against.iter().map(pair).collect();
    spots.iter().filter(|spot| !known.contains(&pair(spot))).collect()
}

fn delta(before: &Value, after: &Value) -> (Value, bool) {
    let ((was, [errors_before, warnings_before]), (now, [errors_after, warnings_after])) = (counts(before), counts(after));
    let mut worse = Vec::new();
    let mut better = Vec::new();
    let mut new_errors = false;
    let none = (0, Vec::new());
    let keys: BTreeSet<&(String, String)> = was.keys().chain(now.keys()).collect();
    for key in keys {
        let ((old, listed_before), (count, listed_after)) = (was.get(key).unwrap_or(&none), now.get(key).unwrap_or(&none));
        let appeared = unseen(listed_after, listed_before);
        let complete = listed_before.len() == *old && listed_after.len() == *count;
        let (mut more, mut fewer) = (count.saturating_sub(*old), old.saturating_sub(*count));
        if complete {
            more = more.max(appeared.len());
            if !appeared.is_empty() {
                fewer = fewer.max(unseen(listed_before, listed_after).len());
            }
        }
        if more > 0 {
            new_errors |= key.1 == "error";
            let fresh = if appeared.is_empty() { listed_after.iter().filter(|spot| !listed_before.iter().any(|old| old["ids"] == spot["ids"] && old["items"] == spot["items"])).collect() } else { appeared };
            let sample: Vec<&Value> = fresh.into_iter().take(3).collect();
            worse.push(json!({ "rule": key.0, "severity": key.1, "more": more, "spots": sample }));
        }
        if fewer > 0 {
            better.push(json!({ "rule": key.0, "severity": key.1, "fewer": fewer }));
        }
    }
    let mut verify = Map::new();
    verify.insert("errors".into(), json!([errors_before, errors_after]));
    verify.insert("warnings".into(), json!([warnings_before, warnings_after]));
    if !worse.is_empty() {
        verify.insert("worse".into(), Value::Array(worse));
    }
    if !better.is_empty() {
        verify.insert("better".into(), Value::Array(better));
    }
    (Value::Object(verify), new_errors)
}

fn check_args(erc: bool) -> Value {
    with_json(json!({ "erc": erc, "per_rule": LISTED }))
}

pub fn run<S>(state: &mut S, inner: Inner<S>, args: Value) -> Result<Answer, String> {
    let Some(given) = args.as_object() else { return Err("do takes an object: {code}, {plan}, {plugin} or {undo}".to_owned()) };
    let unknown: Vec<&String> = given.keys().filter(|key| !["code", "plan", "plugin", "undo", "preview", "verify", "save"].contains(&key.as_str())).collect();
    if !unknown.is_empty() {
        return Err(format!("do has no argument {}; it takes code, plan, plugin, undo, preview, verify, save", unknown.iter().map(|key| key.as_str()).collect::<Vec<_>>().join(", ")));
    }
    let actions: Vec<&str> = ["code", "plan", "plugin", "undo"].into_iter().filter(|key| given.contains_key(*key)).collect();
    let save = given.get("save").and_then(Value::as_bool) == Some(true);
    let preview = given.get("preview").and_then(Value::as_bool) == Some(true);
    if actions.len() > 1 || (actions.is_empty() && !save) {
        return Err(format!("do takes one of code, plan, plugin or undo{}; got {}. Example: do {{code: \"return kelvin.find({{kind: 'part', ref: 'R1'}})\"}}", if save { "" } else { ", or save alone" }, if actions.is_empty() { "none".to_owned() } else { actions.join(" and ") }));
    }
    let verify = given.get("verify").and_then(Value::as_str).unwrap_or("drc");
    if !["drc", "erc", "both", "none"].contains(&verify) {
        return Err(format!("verify {verify:?} is not drc, erc, both or none"));
    }
    let Some(action) = actions.first().copied() else {
        let saved = as_json(inner(state, "save", with_json(json!({})))?)?;
        return Ok(said(toon::to_string(&json!({ "saved": saved }))));
    };
    let changes = !preview && (action != "plugin" || given["plugin"]["action"] == "run");
    let checks: Vec<bool> = match verify {
        "drc" => vec![false],
        "erc" => vec![true],
        "both" => vec![false, true],
        _ => Vec::new(),
    };
    let mut before = Vec::new();
    if changes {
        for &erc in &checks {
            before.push(inner(state, "check", check_args(erc)).and_then(as_json));
        }
    }
    let output = match action {
        "code" => inner(state, "execute", with_json(json!({ "code": given["code"], "preview": preview })))?,
        "plan" => {
            let plan = given["plan"].as_array().filter(|plan| !plan.is_empty()).ok_or("plan is a list of {command, args}, at least one")?;
            inner(state, "execute", with_json(json!({ "code": script_of(plan)?, "preview": preview })))?
        }
        "plugin" => {
            let mut plugin = given["plugin"].clone();
            if preview {
                plugin["preview"] = json!(true);
            }
            inner(state, "plugin", with_json(plugin))?
        }
        _ => inner(state, "undo", with_json(json!({ "redo": given["undo"] == "redo" })))?,
    };
    let png_base64 = output.png_base64.clone();
    let mut reply = serde_json::from_str(&output.text).unwrap_or_else(|_| json!({ "result": output.text }));
    if let Some(object) = reply.as_object_mut() {
        object.remove("ok");
    }
    let applied = reply["applied"] == true || (action == "undo" && !preview);
    let mut verified = Map::new();
    let mut new_errors = false;
    let mut unchecked = false;
    if applied {
        for (&erc, before) in checks.iter().zip(&before) {
            let name = if erc { "erc" } else { "drc" };
            let after = inner(state, "check", check_args(erc)).and_then(as_json);
            match (before, after) {
                (Ok(before), Ok(after)) => {
                    let (verdict, errors) = delta(before, &after);
                    new_errors |= errors;
                    verified.insert(name.to_owned(), verdict);
                }
                (Err(why), _) => {
                    verified.insert(name.to_owned(), json!({ "skipped": why.lines().next().unwrap_or_default() }));
                }
                (Ok(_), Err(why)) => {
                    unchecked = true;
                    verified.insert(name.to_owned(), json!({ "failed_after_the_change": why.lines().next().unwrap_or_default() }));
                }
            }
        }
    }
    if let Some(object) = reply.as_object_mut() {
        if !verified.is_empty() {
            object.insert("verify".into(), Value::Object(verified));
        }
        if save && applied {
            if unchecked {
                object.insert("saved".into(), json!({ "no": "the check ran before the change and not after it; run check, or save with verify none" }));
            } else if new_errors {
                object.insert("saved".into(), json!({ "no": "an error is new; fix it, or save with verify none" }));
            } else {
                object.insert("saved".into(), as_json(inner(state, "save", with_json(json!({})))?)?);
            }
        } else if save && preview {
            object.insert("saved".into(), json!({ "no": "a preview changes nothing" }));
        }
    }
    Ok(Answer { text: toon::to_string(&reply), png_base64 })
}

#[cfg(test)]
mod tests {
    use super::*;

    type Log = Vec<(String, Value)>;

    fn recorded(log: &mut Log, tool: &str, args: Value) -> Result<Answer, String> {
        log.push((tool.to_owned(), args));
        let text = match tool {
            "check" => {
                let more = log.iter().filter(|(name, _)| name == "execute").count();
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
        if tool == "check" && log.iter().any(|call| call.0 == "execute") {
            log.push((tool.to_owned(), args));
            return Err("error: the check could not run".to_owned());
        }
        recorded(log, tool, args)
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
    fn another_segment_of_the_same_pair_in_place_of_an_error_is_not_new() {
        let (verdict, new_errors) = delta(&report(&[("C11.1, track N B.Cu", "x"), ("E, F", "y")]), &report(&[("track N B.Cu, C11.1", "x"), ("C11.1, track N B.Cu", "x")]));
        assert!(!new_errors && verdict.get("worse").is_none() && verdict.get("better").is_none(), "{verdict}");
    }

    #[test]
    fn the_same_items_with_another_measure_are_the_same_error() {
        let (verdict, new_errors) = delta(&report(&[("A, B", "actual 0.10 mm"), ("E, F", "x")]), &report(&[("A, B", "actual 0.20 mm")]));
        assert!(!new_errors && verdict.get("worse").is_none(), "{verdict}");
        assert_eq!(verdict["better"][0]["fewer"].as_u64(), Some(1), "{verdict}");
    }
}
