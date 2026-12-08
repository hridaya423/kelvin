use std::collections::HashSet;
use std::path::PathBuf;

use kelvin_engine::ax::{Doc, Hint, engine_docs, mm};
use kelvin_engine::core::Engine;
use serde_json::{Map, Value, json};

use super::shell::{COMMANDS, parse_flags};
use super::{Format, Out, Syntax, Views, call};

fn copied(project: &str, test: &str, board: impl Fn(String) -> String) -> PathBuf {
    let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad/demos").join(project);
    let dir = std::env::temp_dir().join(format!("kelvin-ax-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for entry in std::fs::read_dir(&source).unwrap().flatten().filter(|entry| entry.path().is_file()) {
        let path = entry.path();
        let target = dir.join(entry.file_name());
        if path.extension().is_some_and(|ext| ext == "kicad_pcb") {
            std::fs::write(&target, board(std::fs::read_to_string(&path).unwrap())).unwrap();
        } else {
            std::fs::copy(&path, &target).unwrap();
        }
    }
    dir.join(format!("{project}.kicad_pro"))
}

struct Crawl {
    engine: Engine,
    views: Views,
    docs: Vec<Doc>,
    syntax: Syntax,
    ran: HashSet<(u64, String)>,
    followed: usize,
    failures: Vec<String>,
}

impl Crawl {
    fn new(project: &PathBuf, syntax: Syntax) -> Crawl {
        Crawl { engine: Engine::open(project).unwrap(), views: Views::default(), docs: engine_docs(), syntax, ran: HashSet::new(), followed: 0, failures: Vec::new() }
    }

    fn ask(&mut self, tool: &str, args: &Value) -> Result<Value, Value> {
        let mut args = args.clone();
        args.as_object_mut().expect("arguments are a map").insert("format".into(), json!("json"));
        match call(Some(&mut self.engine), &mut self.views, &self.docs, tool, args, self.syntax) {
            Ok(reply) => Ok(serde_json::from_str(&reply.text).unwrap_or_else(|_| panic!("{tool} replies in JSON: {}", reply.text))),
            Err(error) => Err(serde_json::from_str(&error).unwrap_or_else(|_| panic!("{tool} fails in JSON: {error}"))),
        }
    }

    fn seed(&mut self, tool: &str, args: Value) {
        self.visit("seed", tool, &args, 2, false);
    }

    fn visit(&mut self, origin: &str, tool: &str, args: &Value, depth: usize, from_hint: bool) {
        let label = format!("{tool} {args}");
        let reads = !matches!(tool, "edit" | "undo" | "save");
        if from_hint && reads && !self.ran.insert((self.engine.revision(), label.clone())) {
            return;
        }
        let (next, failed) = match self.ask(tool, args) {
            Ok(reply) => (reply["next"].clone(), None),
            Err(error) => (error["next"].clone(), Some(error)),
        };
        if let Some(error) = &failed {
            let hint = error["hint"].as_str().unwrap_or_default();
            if hint.contains('{') {
                self.failures.push(format!("{label}\n  the error hint holds a call in prose: {hint}"));
            }
            if from_hint {
                self.failures.push(format!("{origin}\n  -> {label}\n  -> {error}"));
            }
        }
        if depth == 0 {
            return;
        }
        for hint in next.as_array().into_iter().flatten() {
            self.followed += 1;
            let (tool, args) = (hint["tool"].as_str().expect("a hint names its tool"), &hint["args"]);
            match self.printed(tool, args).and_then(|(tool, args)| internal(&tool, &args)) {
                Ok((tool, args)) => self.visit(&label, &tool, &args, depth - 1, true),
                Err(problem) => self.failures.push(format!("{label}\n  -> {problem}")),
            }
        }
    }

    fn printed(&self, tool: &str, args: &Value) -> Result<(String, Value), String> {
        let leak = |text: &str| -> &'static str { Box::leak(text.to_owned().into_boxed_str()) };
        let hint = Hint { tool: leak(tool), why: "", args: args.as_object().expect("hint arguments are a map").iter().map(|(name, value)| (leak(name), value.clone())).collect() };
        let text = Out { format: Format::Toon, syntax: self.syntax }.call(&hint);
        let read = match self.syntax {
            Syntax::Mcp => mcp_call(&text)?,
            Syntax::Shell => shell_call(&text)?,
        };
        if read.0 != tool || !same(&read.1, args) {
            return Err(format!("the hint {text:?} reads back as {read:?}, not {tool} {args}"));
        }
        Ok(read)
    }
}

fn internal(tool: &str, args: &Value) -> Result<(String, Value), String> {
    if tool != "execute" {
        return Ok((tool.to_owned(), args.clone()));
    }
    let code = args["code"].as_str().ok_or("an execute hint holds code")?;
    let (name, rest) = code.strip_prefix("return kelvin.").and_then(|rest| rest.split_once('(')).ok_or_else(|| format!("{code:?} is not one kelvin call"))?;
    let inner = rest.strip_suffix(')').ok_or_else(|| format!("{code:?} is not one kelvin call"))?;
    let mut flow = Flow { text: inner, at: 0 };
    let first = flow.value()?;
    let second = if flow.eat(',') { Some(flow.value()?) } else { None };
    if !flow.rest().trim().is_empty() {
        return Err(format!("{code:?} holds more than one call"));
    }
    match name {
        "find" => Ok(("find".to_owned(), first)),
        "query" => Ok(("query".to_owned(), json!({ "name": first, "args": second.unwrap_or_else(|| json!({})) }))),
        other => Err(format!("kelvin.{other} is not a call that a hint makes")),
    }
}

fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(key, value)| y.get(key).is_some_and(|other| same(value, other))),
        _ => a == b,
    }
}

fn mcp_call(text: &str) -> Result<(String, Value), String> {
    let (tool, rest) = text.split_once(' ').unwrap_or((text, ""));
    if rest.is_empty() {
        return Ok((tool.to_owned(), json!({})));
    }
    let mut flow = Flow { text: rest, at: 0 };
    let args = flow.value()?;
    if flow.at != rest.len() || !args.is_object() {
        return Err(format!("{text:?} is not one call"));
    }
    Ok((tool.to_owned(), args))
}

struct Flow<'a> {
    text: &'a str,
    at: usize,
}

impl Flow<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn eat(&mut self, c: char) -> bool {
        self.at += self.rest().len() - self.rest().trim_start().len();
        let found = self.rest().starts_with(c);
        if found {
            self.at += 1;
        }
        found
    }

    fn value(&mut self) -> Result<Value, String> {
        let text = self.text;
        let unclosed = move || format!("an unclosed list in {text:?}");
        if self.eat('{') {
            let mut map = Map::new();
            if self.eat('}') {
                return Ok(Value::Object(map));
            }
            loop {
                let key = match self.quoted()? {
                    Some(key) => key,
                    None => self.word(),
                };
                if !self.eat(':') {
                    return Err(format!("no colon after {key:?} in {:?}", self.text));
                }
                map.insert(key, self.value()?);
                if self.eat(',') {
                    continue;
                }
                return if self.eat('}') { Ok(Value::Object(map)) } else { Err(unclosed()) };
            }
        }
        if self.eat('[') {
            let mut items = Vec::new();
            if self.eat(']') {
                return Ok(Value::Array(items));
            }
            loop {
                items.push(self.value()?);
                if self.eat(',') {
                    continue;
                }
                return if self.eat(']') { Ok(Value::Array(items)) } else { Err(unclosed()) };
            }
        }
        if let Some(text) = self.quoted()? {
            return Ok(Value::String(text));
        }
        if self.rest().starts_with('"') {
            let mut stream = serde_json::Deserializer::from_str(self.rest()).into_iter::<Value>();
            let value = stream.next().ok_or("an empty string")?.map_err(|error| error.to_string())?;
            self.at += stream.byte_offset();
            return Ok(value);
        }
        let word = self.word();
        if word.is_empty() {
            return Err(format!("no value at byte {} of {:?}", self.at, self.text));
        }
        Ok(serde_json::from_str(&word).unwrap_or(Value::String(word)))
    }

    fn quoted(&mut self) -> Result<Option<String>, String> {
        self.at += self.rest().len() - self.rest().trim_start().len();
        let Some(body) = self.rest().strip_prefix('\'') else { return Ok(None) };
        let mut text = String::new();
        let mut chars = body.char_indices();
        while let Some((at, c)) = chars.next() {
            match c {
                '\\' => text.extend(chars.next().map(|(_, next)| next)),
                '\'' => {
                    self.at += at + 2;
                    return Ok(Some(text));
                }
                c => text.push(c),
            }
        }
        Err(format!("an unclosed string in {:?}", self.text))
    }

    fn word(&mut self) -> String {
        self.at += self.rest().len() - self.rest().trim_start().len();
        let end = self.rest().find([',', ':', ']', '}', ' ']).unwrap_or(self.rest().len());
        let word = self.rest()[..end].to_owned();
        self.at += end;
        word
    }
}

fn shell_words(line: &str) -> Vec<String> {
    let (mut words, mut word, mut quoted, mut escaped, mut any) = (Vec::new(), String::new(), false, false, false);
    for c in line.chars() {
        match c {
            _ if escaped => {
                word.push(c);
                escaped = false;
            }
            '\\' if !quoted => escaped = true,
            '\'' => {
                quoted = !quoted;
                any = true;
            }
            ' ' if !quoted => {
                if any || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                any = false;
            }
            c => word.push(c),
        }
    }
    if any || !word.is_empty() {
        words.push(word);
    }
    words
}

fn shell_call(text: &str) -> Result<(String, Value), String> {
    let words = shell_words(text);
    let [kelvin, ax, verb, rest @ ..] = words.as_slice() else { return Err(format!("{text:?} is not a kelvin ax line")) };
    if (kelvin.as_str(), ax.as_str()) != ("kelvin", "ax") {
        return Err(format!("{text:?} is not a kelvin ax line"));
    }
    let command = COMMANDS.iter().find(|command| command.name == verb).ok_or_else(|| format!("{text:?}: the shell has no command {verb}"))?;
    let parsed = parse_flags(Some(command), rest).map_err(|error| format!("{text:?}: {error}"))?;
    Ok((command.tool.to_owned(), Value::Object(parsed.args)))
}

fn reads_back(syntax: Syntax, hint: Hint) -> (String, Value) {
    let text = Out { format: Format::Toon, syntax }.call(&hint);
    match syntax {
        Syntax::Mcp => mcp_call(&text),
        Syntax::Shell => shell_call(&text),
    }
    .unwrap()
}

#[test]
fn printed_calls_read_back_as_the_same_call() {
    let tricky = ["/VPP{slash}MCLR", "-12V", "a b, c: d", "05", "true", "U1.8", "\"quoted\"", "it's"];
    for name in tricky {
        let hint = Hint::new("find", "").arg("near", name).arg("radius", 0.5).arg("fields", json!(["net", "id"])).arg("box", json!([1.5, -2, 3e-3, 4]));
        let args = json!({ "near": name, "radius": 0.5, "fields": ["net", "id"], "box": [1.5, -2, 3e-3, 4] });
        for syntax in [Syntax::Mcp, Syntax::Shell] {
            let (tool, read) = reads_back(syntax, hint.clone());
            let (tool, read) = internal(&tool, &read).unwrap();
            assert!(tool == "find" && same(&read, &args), "{syntax:?} {name}: {read}");
        }
    }
    let (tool, read) = reads_back(Syntax::Mcp, Hint::new("edit", "").arg("calls", json!([{ "command": "item.move", "args": { "ids": ["U1"], "dx": 1 } }])));
    assert_eq!((tool.as_str(), read), ("edit", json!({ "calls": [{ "command": "item.move", "args": { "ids": ["U1"], "dx": 1 } }] })));
    let (tool, read) = reads_back(Syntax::Mcp, Hint::new("query", "").arg("name", "item.properties").arg("args", json!({ "id": "it's", "Sim.Device": "a\\b" })));
    assert_eq!(internal(&tool, &read).unwrap(), ("query".to_owned(), json!({ "name": "item.properties", "args": { "id": "it's", "Sim.Device": "a\\b" } })));
}

#[test]
fn every_hint_runs_as_written() {
    let project = copied("pic_programmer", "hints", |board| board);
    let mut mcp = Crawl::new(&project, Syntax::Mcp);
    let (x, y) = {
        let board = &mcp.engine.design().board.as_ref().unwrap().1;
        let u1 = board.footprints.iter().find(|footprint| footprint.reference() == "U1").unwrap();
        (mm(u1.pos.x.into()), mm(u1.pos.y.into()))
    };
    let moved = json!([{ "command": "item.move", "args": { "ids": ["U1"], "dx": 1 } }]);
    let seeds = [
        ("summary", json!({})),
        ("summary", json!({ "of": "U1" })),
        ("summary", json!({ "of": "U1.8" })),
        ("summary", json!({ "of": "GND" })),
        ("find", json!({})),
        ("find", json!({ "kind": "net" })),
        ("find", json!({ "kind": "track", "ref": "U1" })),
        ("find", json!({ "kind": "via" })),
        ("find", json!({ "kind": "symbol", "ref": "R*" })),
        ("find", json!({ "ref": "C*", "net": "/pic_sockets/VCC_PIC", "near": "U1.8" })),
        ("find", json!({ "near": [x, y] })),
        ("find", json!({ "near": "U1" })),
        ("find", json!({ "near": "GND", "radius": 1 })),
        ("find", json!({ "kind": "pad", "ref": "ZZ*" })),
        ("check", json!({ "parts": ["U1"] })),
        ("check", json!({ "near": "U1", "radius": 3 })),
        ("check", json!({ "erc": true, "per_rule": 1 })),
        ("check", json!({ "per_rule": 1 })),
        ("render", json!({ "focus": "U1" })),
        ("edit", json!({ "preview": true, "calls": moved })),
        ("edit", json!({ "calls": moved })),
        ("search", json!({ "query": "move item" })),
        ("query", json!({ "name": "item.properties", "args": { "id": "U1" } })),
        ("summary", json!({ "of": "NOPE" })),
        ("summary", json!({ "of": "U1.99" })),
        ("find", json!({ "kind": "zone", "ref": "U1" })),
        ("find", json!({ "kind": "symbol", "layer": "F.Cu" })),
        ("find", json!({ "near": "/NOT_A_NET" })),
        ("check", json!({ "radius": 2 })),
        ("render", json!({ "violation": 999 })),
        ("render", json!({ "focus": "NOPE" })),
        ("edit", json!({ "calls": [{ "command": "item.nope", "args": {} }] })),
        ("edit", json!({ "calls": [{ "command": "item.move", "args": { "ids": ["U1"], "dx": "3 parsecs" } }] })),
        ("edit", json!({ "calls": [{ "command": "item.move", "args": { "ids": ["GND"], "dx": 1 } }] })),
        ("query", json!({ "name": "nope" })),
        ("query", json!({ "name": "item.properties", "args": { "nope": 1 } })),
    ];
    for (tool, args) in seeds {
        mcp.seed(tool, args);
    }
    let twin = copied("pic_programmer", "hints-twin", |board| board.replacen("(property \"Reference\" \"R2\"", "(property \"Reference\" \"R1\"", 1));
    let mut twins = Crawl::new(&twin, Syntax::Mcp);
    for (tool, args) in [
        ("summary", json!({ "of": "R1" })),
        ("find", json!({ "near": "R1" })),
        ("check", json!({ "parts": ["R1"] })),
        ("render", json!({ "focus": "R1" })),
        ("edit", json!({ "preview": true, "calls": [{ "command": "item.move", "args": { "ids": ["R1"], "dx": 1 } }] })),
    ] {
        twins.seed(tool, args);
    }
    let mut shell = Crawl::new(&project, Syntax::Shell);
    for (tool, args) in [
        ("summary", json!({})),
        ("summary", json!({ "of": "U1" })),
        ("summary", json!({ "of": "NOPE" })),
        ("find", json!({ "near": "U1" })),
        ("find", json!({ "ref": "C*", "net": "/pic_sockets/VCC_PIC", "near": "U1.8" })),
        ("check", json!({ "parts": ["U1"] })),
        ("check", json!({ "erc": true, "per_rule": 1 })),
    ] {
        shell.seed(tool, args);
    }
    let failures: Vec<String> = [&mcp, &twins, &shell].iter().flat_map(|crawl| crawl.failures.clone()).collect();
    assert!(failures.is_empty(), "{} hints failed:\n{}", failures.len(), failures.join("\n"));
    assert!(mcp.followed > 15 && twins.followed >= 10 && shell.followed > 20, "followed {} {} {}", mcp.followed, twins.followed, shell.followed);
    for path in [project, twin] {
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}

#[test]
fn a_save_that_drops_bus_aliases_warns_and_its_hint_runs_project_create_so_the_next_save_keeps_them() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../engine/tests/data/bus-alias-v9");
    let dir = std::env::temp_dir().join(format!("kelvin-ax-no-project-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["alias.kicad_sch", "sub.kicad_sch"] {
        std::fs::copy(fixture.join(name), dir.join(name)).unwrap();
    }
    let mut engine = Engine::open(&dir.join("alias.kicad_sch")).unwrap();
    let (mut views, docs) = (Views::default(), engine_docs());
    let mut ask = |engine: &mut Engine, tool: &str, mut args: Value| -> Value {
        args["format"] = json!("json");
        let reply = call(Some(engine), &mut views, &docs, tool, args, Syntax::Mcp).unwrap_or_else(|error| panic!("{tool}: {error}"));
        serde_json::from_str(&reply.text).unwrap()
    };
    let saved = ask(&mut engine, "save", json!({}));
    assert_eq!(saved["written"], json!(["alias.kicad_sch", "sub.kicad_sch"]));
    let warning = saved["warning"].as_str().expect("the reply warns");
    assert!(warning.contains("(ADDR, DATA)") && warning.contains("project.create"), "{warning}");
    let hint = &saved["next"][0];
    assert_eq!(hint["tool"], "edit");
    let edited = ask(&mut engine, "edit", hint["args"].clone());
    assert!(dir.join("alias.kicad_pro").is_file() && dir.join("alias.kicad_prl").is_file(), "{edited}");
    let found = ask(&mut engine, "search", json!({ "query": "project.create" }));
    assert!(found.to_string().contains("project.create"), "search lists the command: {found}");
    let saved = ask(&mut engine, "save", json!({}));
    assert!(saved.get("warning").is_none(), "{saved}");
    let project: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("alias.kicad_pro")).unwrap()).unwrap();
    assert_eq!(project["schematic"]["bus_aliases"], json!({ "ADDR": ["A0", "A1"], "DATA": ["D0", "D1"] }));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_search_reply_gives_one_signature_line_per_hit_and_detail_stays_within_its_budget() {
    let mut docs = engine_docs();
    docs.extend(crate::cli::shell_docs());
    let mut views = Views::default();
    let mut ask = |args: Value| -> (usize, Value) {
        let mut args = args;
        args["format"] = json!("json");
        let reply = call(None, &mut views, &docs, "search", args, Syntax::Mcp).unwrap();
        (reply.text.len(), serde_json::from_str(&reply.text).unwrap())
    };
    let (bytes, listed) = ask(json!({ "query": "add via stitching zone refill" }));
    let lines = listed["results"].as_array().unwrap();
    assert!(lines.iter().all(|line| line.as_str().is_some_and(|line| !line.contains('\n') && line.contains(" ["))), "{listed}");
    assert!(lines.iter().any(|line| line.as_str().unwrap().contains("(")), "a command line shows its arguments: {listed}");
    assert!(bytes < 2500, "{bytes} B: {listed}");
    for query in ["export gerber drill bom position placement render fabrication", "route differential pair tracks", "add via stitching zone refill"] {
        let (bytes, detailed) = ask(json!({ "query": query, "detail": true, "limit": 20 }));
        let results = detailed["results"].as_array().unwrap();
        assert_eq!(results.len(), 3, "{query}: {detailed}");
        assert!(bytes <= 1500, "{query}: {bytes} B with {} hits", results.len());
    }
    for (query, needs) in [("add footprint from library; flip footprint; assign pad net; add track; add via; refill zones", 6), ("add footprint from library; set pad net; add track; add via; refill zones", 5)] {
        let (bytes, many) = ask(json!({ "query": query, "detail": true }));
        let results = many["results"].as_array().unwrap();
        assert!(results.len() == needs && bytes <= 3000, "{query}: {} hits, {bytes} B", results.len());
    }
    for query in ["add via; stitching vias; refill zones; board default via size; zone filled polygons", "add via; stitching vias; zone refill; board setup default via size netclass; drc local"] {
        let (_, found) = ask(json!({ "query": query, "detail": true }));
        assert!(found["results"].as_array().unwrap().iter().any(|hit| hit["name"] == "board.stitch_vias"), "{query}: {found}");
    }
    let (_, exact) = ask(json!({ "query": "zone.fill" }));
    assert_eq!(exact["results"].as_array().map(Vec::len), Some(1), "{exact}");
    let (_, placing) = ask(json!({ "query": "board.place_footprint" }));
    let nets = placing["results"][0]["args"].as_array().unwrap().iter().filter_map(Value::as_str).find(|line| line.starts_with("nets")).map(str::to_owned);
    assert!(nets.as_deref().is_some_and(|line| line.contains(r#"{"pad number": "net name"}"#)), "{placing}");
    let (_, pair) = ask(json!({ "query": "board.route_diff_pair" }));
    let width = pair["results"][0]["args"].as_array().unwrap().iter().filter_map(Value::as_str).find(|line| line.starts_with("width")).map(str::to_owned);
    assert!(width.as_deref().is_some_and(|line| line.contains(": nm.")), "{pair}");
}

#[test]
fn a_render_is_at_most_1000_pixels_on_its_long_side() {
    let project = copied("pic_programmer", "render-cap", |board| board);
    let mut engine = Engine::open(&project).unwrap();
    let (mut views, docs) = (Views::default(), engine_docs());
    let reply = call(Some(&mut engine), &mut views, &docs, "render", json!({ "size": 4000, "format": "json" }), Syntax::Mcp).unwrap();
    let picture: Value = serde_json::from_str(&reply.text).unwrap();
    let long_side = picture["size"].as_array().unwrap().iter().map(|side| side.as_u64().unwrap()).max().unwrap();
    assert_eq!(long_side, 1000, "{picture}");
    let png = &reply.images[0];
    let (width, height) = (u32::from_be_bytes(png[16..20].try_into().unwrap()), u32::from_be_bytes(png[20..24].try_into().unwrap()));
    assert_eq!(width.max(height), 1000);
}

#[test]
fn a_render_box_refuses_nanometres_and_takes_lengths_with_their_unit() {
    let project = copied("pic_programmer", "render-box", |board| board);
    let mut engine = Engine::open(&project).unwrap();
    let (mut views, docs) = (Views::default(), engine_docs());
    let refused = call(Some(&mut engine), &mut views, &docs, "render", json!({ "box": [86630500, 117110000, 88630500, 119110000], "format": "json" }), Syntax::Mcp).unwrap_err();
    assert!(refused.contains("looks like nanometres") && refused.contains("toMm("), "{refused}");
    let reply = call(Some(&mut engine), &mut views, &docs, "render", json!({ "box": ["86mm", "117mm", "89mm", "120mm"], "size": 200, "format": "json" }), Syntax::Mcp).unwrap();
    let picture: Value = serde_json::from_str(&reply.text).unwrap();
    let corners: Vec<f64> = picture["box_mm"].as_array().unwrap().iter().map(|mm| mm.as_f64().unwrap()).collect();
    assert!(corners[0] <= 86.0 && corners[2] >= 89.0 && corners[2] < 100.0 && corners[1] <= 117.0 && corners[3] < 130.0, "{picture}");
}

#[test]
fn the_queries_of_the_recorded_runs_find_the_one_call_job_in_the_first_hits() {
    let docs = crate::codemode::docs();
    let mut views = Views::default();
    let cases = [
        ("add footprint from library; flip to bottom; assign pad net; add track; add via; refill zones", &["board.place_footprint", "zone.fill"][..]),
        ("replace footprint; move footprint; move field text; drc", &["board.exchange_footprints"]),
        ("change footprint of placed part from library; update footprint; move footprint on board; edit footprint field position; silkscreen text move", &["board.exchange_footprints"]),
        ("route differential pair; add track; add via; track length; net class diff pair gap; remove tracks", &["board.route_diff_pair"]),
        ("add GND stitching vias around the board edge", &["board.stitch_vias"]),
        ("export gerber excellon drill; BOM csv; component placement position file; render png", &["kelvin.export.fab"]),
        ("annotate; set symbol reference; update board from schematic; symbols with positions and instances", &["schematic.annotate", "board.update_from_schematic"]),
        ("refill zones", &["zone.fill"]),
        ("copy channel layout to another sheet", &["board.repeat_layout"]),
    ];
    let mut before_total = 0;
    let mut after_total = 0;
    for (query, wanted) in cases {
        let reply = call(None, &mut views, &docs, "search", json!({ "query": query, "limit": 12, "format": "json" }), Syntax::Mcp).unwrap();
        let found: Value = serde_json::from_str(&reply.text).unwrap();
        let lines: Vec<String> = found["results"].as_array().unwrap().iter().map(|line| line.as_str().unwrap().to_owned()).collect();
        let (_, plain) = kelvin_engine::ax::search(&docs, query, 12);
        let before: Vec<&str> = plain.iter().map(|doc| doc.name.as_str()).collect();
        for name in wanted {
            let after_rank = lines.iter().position(|line| line.starts_with(&format!("{name}(")) || line.starts_with(&format!("{name} ")));
            let before_rank = before.iter().position(|own| own == name);
            println!("search {query:?}: {name} rank before {before_rank:?} after {after_rank:?}");
            assert!(after_rank.is_some_and(|rank| rank < 10), "{query}: {name} is not in the first 10: {lines:?}");
            before_total += before_rank.unwrap_or(12);
            after_total += after_rank.unwrap_or(12);
        }
    }
    println!("search ranks summed: before {before_total}, after {after_total}");
}

fn half_loaded_project(test: &str) -> PathBuf {
    let head = "(kicad_sch (version 20250114) (generator \"eeschema\") (uuid \"11111111-1111-4111-8111-111111111111\") (paper \"A4\") (lib_symbols)\n";
    let sheet = "(sheet (at 127 76.2) (size 12.7 12.7) (uuid \"55555555-5555-4555-8555-555555555555\") (property \"Sheetname\" \"SUB\" (at 127 75 0)) (property \"Sheetfile\" \"sub.kicad_sch\" (at 127 90 0)))\n";
    let dir = std::env::temp_dir().join(format!("kelvin-ax-half-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("t.kicad_sch"), format!("{head}{sheet})\n")).unwrap();
    std::fs::write(dir.join("sub.kicad_sch"), format!("{head}(not_a_schematic_item))\n")).unwrap();
    dir
}

fn half_loaded_call(state: &mut (Engine, Views), tool: &str, args: Value) -> Result<crate::do_tool::Answer, String> {
    let reply = call(Some(&mut state.0), &mut state.1, &engine_docs(), tool, args, Syntax::Mcp)?;
    Ok(crate::do_tool::Answer { text: reply.text, png_base64: Vec::new() })
}

#[test]
fn an_agent_save_names_the_half_loaded_sheet_and_leaves_its_file() {
    let dir = half_loaded_project("save");
    let before = std::fs::read(dir.join("sub.kicad_sch")).unwrap();
    let mut state = (Engine::open(&dir.join("t.kicad_sch")).unwrap(), Views::default());
    state.0.mark_unsaved(kelvin_engine::core::DocId::Screen(0));

    let saved = half_loaded_call(&mut state, "save", json!({ "format": "json" })).unwrap();
    let saved: Value = serde_json::from_str(&saved.text).unwrap();
    assert_eq!(saved["written"], json!(["t.kicad_sch"]), "{saved}");
    assert!(saved["not_written"][0].as_str().is_some_and(|why| why.contains("sub.kicad_sch") && why.contains("Expecting")), "{saved}");
    assert_eq!(std::fs::read(dir.join("sub.kicad_sch")).unwrap(), before);

    state.0.mark_unsaved(kelvin_engine::core::DocId::Screen(0));
    let done = crate::do_tool::run(&mut state, half_loaded_call, json!({ "save": true, "verify": "none" })).unwrap();
    assert!(done.text.contains("not_written") && done.text.contains("sub.kicad_sch"), "{}", done.text);
    assert_eq!(std::fs::read(dir.join("sub.kicad_sch")).unwrap(), before);
    let _ = std::fs::remove_dir_all(&dir);
}
