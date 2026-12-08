use std::collections::BTreeMap;
use std::io::Write;

use kelvin_engine::core::{Diff, ItemChange};
use serde_json::{Map, Value, json};

use crate::registry::Registry;
use crate::run::Outcome;

const RESULT_LIMIT: usize = 24_000;
pub const REPLY_RESULT_BYTES: usize = 6_000;
const LONGEST_TEXT: usize = 160;
const MARKER_ROOM: usize = 32;
const TOO_LARGE: &str = "only the start of the result is shown; filter, slice or count in the script for the rest";

struct Measured {
    head: Vec<u8>,
    keep: usize,
    bytes: usize,
    limit: usize,
}

impl Write for Measured {
    fn write(&mut self, part: &[u8]) -> std::io::Result<usize> {
        self.bytes += part.len();
        if self.bytes > self.limit {
            return Err(std::io::ErrorKind::FileTooLarge.into());
        }
        let room = self.keep.saturating_sub(self.head.len()).min(part.len());
        self.head.extend_from_slice(&part[..room]);
        Ok(part.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn measure(value: &Value, keep: usize) -> (usize, Vec<u8>) {
    let mut sink = Measured { head: Vec::new(), keep, bytes: 0, limit: usize::MAX };
    serde_json::to_writer(&mut sink, value).expect("a JSON value serializes");
    (sink.bytes, sink.head)
}

fn fits(value: &Value, limit: usize) -> bool {
    serde_json::to_writer(Measured { head: Vec::new(), keep: 0, bytes: 0, limit }, value).is_ok()
}

enum Step {
    Index(usize),
    Key(String),
}

struct Biggest {
    size: usize,
    path: Vec<Step>,
}

fn cuttable(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.len() >= 4 && !(items.len() <= 4 && items.iter().all(Value::is_number)),
        Value::String(text) => text.len() > LONGEST_TEXT + MARKER_ROOM,
        _ => false,
    }
}

fn weigh(value: &Value, path: &mut Vec<Step>, best: &mut Option<Biggest>) -> usize {
    let size = match value {
        Value::Array(items) => {
            let mut sum = 1 + items.len();
            for (index, item) in items.iter().enumerate() {
                path.push(Step::Index(index));
                sum += weigh(item, path, best);
                path.pop();
            }
            sum
        }
        Value::Object(fields) => {
            let mut sum = 1 + fields.len();
            for (key, field) in fields {
                path.push(Step::Key(key.clone()));
                sum += key.len() + 3 + weigh(field, path, best);
                path.pop();
            }
            sum
        }
        Value::String(text) => text.len() + 2,
        other => other.to_string().len(),
    };
    if cuttable(value) && best.as_ref().is_none_or(|held| size > held.size) {
        let path = path.iter().map(|step| match step {
            Step::Index(index) => Step::Index(*index),
            Step::Key(key) => Step::Key(key.clone()),
        });
        *best = Some(Biggest { size, path: path.collect() });
    }
    size
}

fn shorten(value: &mut Value) {
    match value {
        Value::Array(items) => {
            let earlier = items.last().and_then(Value::as_str).and_then(|text| text.strip_prefix('+')?.split_once(" more of ")).and_then(|(dropped, total)| Some((dropped.parse::<usize>().ok()?, total.parse::<usize>().ok()?))).filter(|&(dropped, total)| dropped.checked_add(items.len() - 1) == Some(total));
            if earlier.is_some() {
                items.pop();
            }
            let total = earlier.map_or(items.len(), |(_, total)| total);
            let keep = (items.len() / 2).max(2);
            items.truncate(keep);
            items.push(json!(format!("+{} more of {total}", total - keep)));
        }
        Value::String(text) => {
            let mut end = (text.len() / 2).max(LONGEST_TEXT);
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            let rest = text.len() - end;
            text.truncate(end);
            text.push_str(&format!("... (+{rest} chars)"));
        }
        _ => {}
    }
}

fn within<'a>(value: &'a mut Value, path: &[Step]) -> &'a mut Value {
    match path.split_first() {
        None => value,
        Some((Step::Index(index), rest)) => within(&mut value.as_array_mut().expect("the path leads through an array")[*index], rest),
        Some((Step::Key(key), rest)) => within(value.get_mut(key.as_str()).expect("the path leads through an object"), rest),
    }
}

fn cut_to(value: &Value, limit: usize) -> Option<Value> {
    let mut shorter = value.clone();
    while !fits(&shorter, limit) {
        let mut best = None;
        weigh(&shorter, &mut Vec::new(), &mut best);
        shorten(within(&mut shorter, &best?.path));
    }
    Some(shorter)
}

fn started(value: &Value, out: &mut Map<String, Value>) {
    let (bytes, head) = measure(value, RESULT_LIMIT / 4);
    if bytes <= RESULT_LIMIT {
        out.insert("result".into(), value.clone());
        return;
    }
    let start = head.utf8_chunks().next().map_or("", |chunk| chunk.valid());
    out.insert("result_start".into(), json!(start));
    out.insert("result_bytes".into(), json!(bytes));
    out.insert("hint".into(), json!(TOO_LARGE));
}

fn compacted(value: &Value, out: &mut Map<String, Value>) {
    let (bytes, _) = measure(value, 0);
    if bytes <= REPLY_RESULT_BYTES {
        out.insert("result".into(), value.clone());
        return;
    }
    out.insert("result_bytes".into(), json!(bytes));
    match cut_to(value, REPLY_RESULT_BYTES) {
        Some(shorter) => {
            out.insert("result".into(), shorter);
            out.insert("hint".into(), json!("long lists and texts are cut; filter or count in the script for the rest"));
        }
        None => {
            let (_, head) = measure(value, REPLY_RESULT_BYTES);
            out.insert("result_start".into(), json!(head.utf8_chunks().next().map_or("", |chunk| chunk.valid())));
            out.insert("hint".into(), json!(TOO_LARGE));
        }
    }
}

pub fn changes(diff: &Diff) -> Value {
    let count = |changes: &[ItemChange]| {
        let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
        for change in changes {
            *kinds.entry(change.kind).or_default() += 1;
        }
        kinds
    };
    let mut out = Map::new();
    for (name, list) in [("added", &diff.added), ("modified", &diff.modified), ("removed", &diff.removed)] {
        if !list.is_empty() {
            out.insert(name.to_string(), json!(count(list)));
        }
    }
    Value::Object(out)
}

pub fn outcome(outcome: &Outcome) -> Value {
    reported(outcome, started)
}

pub fn reply(outcome: &Outcome) -> Value {
    reported(outcome, compacted)
}

fn reported(outcome: &Outcome, shown: fn(&Value, &mut Map<String, Value>)) -> Value {
    let mut out = Map::new();
    out.insert("ok".into(), json!(outcome.result.is_ok()));
    match &outcome.result {
        Ok(Some(value)) => shown(value, &mut out),
        Ok(None) => {
            out.insert("result".into(), Value::Null);
        }
        Err(failure) => {
            out.insert("failure".into(), serde_json::to_value(failure).expect("a failure serializes"));
        }
    }
    if !outcome.logs.lines.is_empty() {
        out.insert("logs".into(), json!(outcome.logs.lines));
    }
    if outcome.logs.dropped > 0 {
        out.insert("logs_dropped".into(), json!(outcome.logs.dropped));
    }
    if !outcome.diff.is_empty() {
        out.insert("changes".into(), changes(&outcome.diff));
    }
    if !outcome.outputs.changed.is_empty() {
        out.insert("changed".into(), json!(outcome.outputs.changed));
    }
    if !outcome.outputs.files.is_empty() {
        out.insert("files".into(), json!(outcome.outputs.files));
    }
    let ms = |spent: std::time::Duration| (spent.as_secs_f64() * 10_000.0).round() / 10.0;
    out.insert("ms".into(), json!({ "script": ms(outcome.timing.script), "engine": ms(outcome.timing.engine) }));
    Value::Object(out)
}

pub fn listing(registry: &Registry) -> Value {
    let plugins: Vec<Value> = registry
        .plugins()
        .iter()
        .map(|plugin| {
            let manifest = &plugin.manifest;
            let params: Vec<String> = manifest.params.iter().map(|param| format!("{}: {}", param.name, param.kind.name())).collect();
            json!({
                "id": manifest.id,
                "name": manifest.name,
                "version": manifest.version,
                "description": manifest.description,
                "runtime": manifest.runtime,
                "mounts": manifest.mounts,
                "scope": plugin.scope.name(),
                "params": params.join(", "),
                "dir": plugin.dir.display().to_string(),
            })
        })
        .collect();
    let mut out = json!({ "count": plugins.len(), "plugins": plugins });
    let broken: Vec<Value> = registry.broken().iter().map(|broken| json!({ "id": broken.id, "dir": broken.dir.display().to_string(), "failure": broken.failure })).collect();
    if !broken.is_empty() {
        out["broken"] = json!(broken);
    }
    if plugins.is_empty() && broken.is_empty() {
        out["folders"] = json!(registry.roots().map(|root| root.display().to_string()).collect::<Vec<_>>());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn returned(value: Value) -> Outcome {
        Outcome { result: Ok(Some(value)), logs: Default::default(), diff: Default::default(), revision: 0, parked: None, timing: Default::default(), outputs: Default::default() }
    }

    fn bytes_of(value: &Value) -> usize {
        value.to_string().len()
    }

    #[test]
    fn a_large_result_is_compacted_to_the_reply_budget_and_says_its_size() {
        let parts: Vec<_> = (0..400).map(|n| json!({ "ref": format!("R{n}"), "at": [n as f64 * 1.27, 2.54] })).collect();
        let result = json!({ "count": 400, "parts": parts });
        let report = reply(&returned(result.clone()));
        assert!(bytes_of(&report["result"]) <= REPLY_RESULT_BYTES, "{report}");
        assert_eq!(report["result_bytes"], json!(bytes_of(&result)));
        assert_eq!(report["result"]["count"], json!(400));
        let shown = report["result"]["parts"].as_array().unwrap();
        assert_eq!(shown[0], json!({ "ref": "R0", "at": [0.0, 2.54] }));
        assert_eq!(shown.last().unwrap(), &json!(format!("+{} more of 400", 400 - (shown.len() - 1))));
        let small = json!({ "count": 3, "refs": ["R1", "R2", "R3"] });
        let report = reply(&returned(small.clone()));
        assert_eq!(report["result"], small);
        assert!(report.get("hint").is_none() && report.get("result_bytes").is_none());
    }

    #[test]
    fn a_compacted_result_keeps_its_points_and_boxes_whole() {
        let zones: Vec<_> = (0..200).map(|n| json!({ "net": format!("N{n}"), "box": [n, n + 1, n + 2, n + 3], "at": [n, n] })).collect();
        let report = reply(&returned(json!({ "zones": zones })));
        let shown = report["result"]["zones"].as_array().unwrap();
        assert!(shown.len() < 200, "{report}");
        assert_eq!(shown[0], json!({ "net": "N0", "box": [0, 1, 2, 3], "at": [0, 0] }));
    }

    #[test]
    fn the_budget_is_spent_on_the_biggest_list_and_leaves_a_short_one_whole() {
        let pads: Vec<_> = (1..=14).map(|n| json!({ "number": n.to_string(), "net": format!("N{n}"), "x": n * 1270, "y": 2540 })).collect();
        let violations: Vec<_> = (0..300).map(|n| json!({ "rule": "clearance", "text": format!("Clearance violation between track {n} and pad {n}"), "at": [n, n] })).collect();
        let result = json!({ "u2_pads": pads, "violations": violations, "errors": 300 });
        let report = reply(&returned(result.clone()));
        assert_eq!(report["result"]["u2_pads"], result["u2_pads"], "{report}");
        assert!(report["result"]["violations"].as_array().unwrap().len() < 300);
        assert!(bytes_of(&report["result"]) <= REPLY_RESULT_BYTES);
    }

    #[test]
    fn a_list_of_the_script_that_ends_like_a_cut_marker_is_cut_as_any_other_list() {
        let mut rows: Vec<Value> = (0..400).map(|n| json!(format!("row {n} of the script's own list"))).collect();
        rows.push(json!("+5 more of 3"));
        let report = reply(&returned(json!({ "rows": rows })));
        let shown = report["result"]["rows"].as_array().unwrap();
        assert_eq!(shown[0], json!("row 0 of the script's own list"));
        assert!(shown.last().unwrap().as_str().unwrap().ends_with("more of 401"), "{report}");
        assert!(bytes_of(&report["result"]) <= REPLY_RESULT_BYTES);
    }

    #[test]
    fn a_long_text_is_cut_only_as_far_as_the_budget_needs() {
        let table = (0..60).map(|n| format!("R{n} {n}.5 {n}.25 0 f")).collect::<Vec<_>>().join("\n");
        assert!(table.len() > 160 && table.len() < REPLY_RESULT_BYTES);
        let report = reply(&returned(json!({ "table": table.clone() })));
        assert_eq!(report["result"]["table"], json!(table));
        let long = "x".repeat(10_000);
        let report = reply(&returned(json!({ "table": long })));
        let shown = report["result"]["table"].as_str().unwrap();
        assert!(shown.len() > 1_000 && shown.len() <= REPLY_RESULT_BYTES && shown.contains("(+"), "{}", shown.len());
    }

    #[test]
    fn a_result_that_cannot_be_cut_to_the_budget_shows_its_start() {
        let wide: Map<String, Value> = (0..2000).map(|n| (format!("key{n}"), json!(n))).collect();
        let result = Value::Object(wide);
        let report = reply(&returned(result.clone()));
        assert!(report.get("result").is_none());
        assert_eq!((&report["result_bytes"], &report["hint"]), (&json!(bytes_of(&result)), &json!(TOO_LARGE)));
        assert_eq!(report["result_start"], json!(&result.to_string()[..REPLY_RESULT_BYTES]));
    }

    #[test]
    fn the_budgets_hold_to_the_byte() {
        for (limit, shown) in [(REPLY_RESULT_BYTES, reply as fn(&Outcome) -> Value), (RESULT_LIMIT, outcome)] {
            let numbers = |bytes: usize| {
                let mut list = vec![json!(1); (bytes - 1) / 2];
                if bytes % 2 == 0 {
                    list[0] = json!(10);
                }
                Value::Array(list)
            };
            assert_eq!((bytes_of(&numbers(limit)), bytes_of(&numbers(limit + 1))), (limit, limit + 1));
            assert_eq!(shown(&returned(numbers(limit)))["result"], numbers(limit));
            assert_eq!(shown(&returned(numbers(limit + 1)))["result_bytes"], json!(limit + 1));
        }
    }

    #[test]
    fn outside_a_reply_a_result_over_the_limit_keeps_its_start_on_a_character() {
        let text = "é".repeat(20_000);
        let whole = Value::String(text).to_string();
        let report = outcome(&returned(serde_json::from_str(&whole).unwrap()));
        let mut end = RESULT_LIMIT / 4;
        while !whole.is_char_boundary(end) {
            end -= 1;
        }
        assert_eq!(report["result_start"], json!(&whole[..end]));
        assert_eq!(report["result_bytes"], json!(whole.len()));
        assert!(report.get("result").is_none());
    }
}
