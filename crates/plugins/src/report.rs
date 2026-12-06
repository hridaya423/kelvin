use std::collections::BTreeMap;
use std::io::Write;

use kelvin_engine::core::{Diff, ItemChange};
use serde_json::{Map, Value, json};

use crate::registry::Registry;
use crate::run::Outcome;

const RESULT_LIMIT: usize = 24_000;
pub const REPLY_RESULT_BYTES: usize = 3_000;
const LONGEST_TEXT: usize = 160;
const TOO_LARGE: &str = "the result is too large to show; filter, slice or count it in the script and return less";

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

fn cut(value: &Value, keep: usize) -> Value {
    match value {
        Value::Array(items) if items.len() <= 4 && items.iter().all(Value::is_number) => value.clone(),
        Value::Array(items) if items.len() > keep => {
            let mut kept: Vec<Value> = items[..keep].iter().map(|item| cut(item, keep)).collect();
            kept.push(json!(format!("+{} more of {}", items.len() - keep, items.len())));
            Value::Array(kept)
        }
        Value::Array(items) => Value::Array(items.iter().map(|item| cut(item, keep)).collect()),
        Value::Object(fields) => Value::Object(fields.iter().map(|(key, field)| (key.clone(), cut(field, keep))).collect()),
        Value::String(text) if text.len() > LONGEST_TEXT => {
            let mut end = LONGEST_TEXT;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            json!(format!("{}... (+{} chars)", &text[..end], text.len() - end))
        }
        other => other.clone(),
    }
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
    match [20, 10, 5, 3, 1].into_iter().map(|keep| cut(value, keep)).find(|shorter| fits(shorter, REPLY_RESULT_BYTES)) {
        Some(shorter) => {
            out.insert("result".into(), shorter);
            out.insert("hint".into(), json!("long lists and texts are cut; filter or count in the script for the rest"));
        }
        None => {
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
    fn a_result_that_cannot_be_cut_to_the_budget_is_left_out() {
        let wide: Map<String, Value> = (0..2000).map(|n| (format!("key{n}"), json!(n))).collect();
        let result = Value::Object(wide);
        let report = reply(&returned(result.clone()));
        assert!(report.get("result").is_none());
        assert_eq!((&report["result_bytes"], &report["hint"]), (&json!(bytes_of(&result)), &json!(TOO_LARGE)));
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
