use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use kelvin_engine::core::{Call, DocId, Engine};
use kelvin_engine::kiid::Kiid;
use kelvin_engine::sch::screen::SchItem;
use kelvin_engine::sch::{self};
use kelvin_engine::sexpr;
use serde_json::{Value, json};

const STEPS: usize = 50;
const ATTEMPTS: usize = 400;

#[derive(Default)]
struct Tally {
    files: usize,
    steps: usize,
    rejected: usize,
    previews: usize,
    empty: usize,
    failures: Vec<String>,
}

/// Opens every corpus schematic that the sch gate saves byte-identical to its source through `Engine`, applies seeded
/// random commands to it, and checks after each step that undo and redo give back the exact text.
pub fn fuzz(args: &[&str]) -> ExitCode {
    let mut filter = None;
    let mut seed = 1;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match *arg {
            "--seed" => seed = rest.next().and_then(|value| value.parse().ok()).expect("--seed takes a number"),
            other => filter = Some(other),
        }
    }
    let mut selected: BTreeMap<PathBuf, Vec<DocId>> = BTreeMap::new();
    let mut engines: HashMap<PathBuf, Option<Engine>> = HashMap::new();
    let mut skipped = 0;
    for path in super::corpus(&["kicad_sch"]) {
        let display = path.to_string_lossy().replace('\\', "/");
        if filter.is_some_and(|f| !display.contains(f)) {
            continue;
        }
        let Ok(source) = fs::read_to_string(&path) else { continue };
        let source = source.replace("\r\n", "\n");
        if !source[..source.len().min(200)].contains(&format!("(version {})", sch::SEXPR_SCHEMATIC_FILE_VERSION)) {
            continue;
        }
        let mut owners = super::sch::project_candidates(&path);
        if !path.with_extension("kicad_pro").exists() {
            owners.push(path.clone());
        }
        let found = owners.into_iter().find_map(|owner| {
            let engine = engines.entry(owner.clone()).or_insert_with(|| Engine::open(&owner).ok()).as_ref()?;
            let doc = engine.design.documents().into_iter().find(|&doc| engine.design.file(doc) == path)?;
            (engine.design.render(doc) == source).then_some((owner, doc))
        });
        match found {
            Some((owner, doc)) => selected.entry(owner).or_default().push(doc),
            None => skipped += 1,
        }
    }

    let mut tally = Tally::default();
    for (owner, docs) in selected {
        let mut engine = engines.remove(&owner).flatten().expect("a selected owner opened");
        let name = owner.to_string_lossy().replace('\\', "/");
        let mut rng = Rng::new(seed ^ hash(&name));
        fuzz_engine(&mut engine, &docs, &mut rng, &name, &mut tally);
    }

    println!(
        "files: {}, steps: {}, rejected batches: {}, previews: {}, failures: {}; not fuzzed: {} without items, {skipped} current-format files not saved identical",
        tally.files,
        tally.steps,
        tally.rejected,
        tally.previews,
        tally.failures.len(),
        tally.empty
    );
    for failure in &tally.failures {
        println!("FAIL {failure}");
    }
    if tally.failures.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn render_all(engine: &Engine) -> Vec<String> {
    engine.design.documents().into_iter().map(|doc| engine.design.render(doc)).collect()
}

fn first_difference(a: &[String], b: &[String]) -> String {
    for (index, (x, y)) in a.iter().zip(b).enumerate() {
        if x != y {
            let line = x.lines().zip(y.lines()).position(|(p, q)| p != q).unwrap_or(0);
            return format!("document {index}, line {}: {:?} vs {:?}", line + 1, x.lines().nth(line), y.lines().nth(line));
        }
    }
    format!("{} documents vs {}", a.len(), b.len())
}

fn fuzz_engine(engine: &mut Engine, docs: &[DocId], rng: &mut Rng, name: &str, tally: &mut Tally) {
    let original = render_all(engine);
    for &doc in docs {
        let name = format!("{name} {}", engine.design.name(doc));
        if !fuzz_document(engine, doc, rng, &name, tally) {
            return;
        }
    }
    let before = render_all(engine);
    let doc = docs[0];
    let ids = unique_ids(engine, doc);
    if !ids.is_empty() {
        let id = ids[rng.below(ids.len())].to_string();
        let batch = [
            Call { command: "item.move".into(), args: json!({ "ids": [id], "dx": 2_540_000 }) },
            Call { command: "item.delete".into(), args: json!({ "ids": [id] }) },
            Call { command: "item.move".into(), args: json!({ "ids": [id], "dx": "far" }) },
        ];
        if engine.apply_batch(&batch).is_ok() || render_all(engine) != before {
            tally.failures.push(format!("{name}: a batch with an invalid last call changed the design"));
        }
    }
    while engine.undo().is_some() {}
    let restored = render_all(engine);
    if restored != original {
        tally.failures.push(format!("{name}: undo of everything: {}", first_difference(&restored, &original)));
    }
}

/// Applies `STEPS` random batches to one document and checks each with undo and redo. False after a failure.
fn fuzz_document(engine: &mut Engine, doc: DocId, rng: &mut Rng, name: &str, tally: &mut Tally) -> bool {
    if unique_ids(engine, doc).is_empty() {
        tally.empty += 1;
        return true;
    }
    tally.files += 1;
    let mut applied = 0;
    for attempt in 0..ATTEMPTS {
        if applied >= STEPS {
            break;
        }
        let Some(calls) = random_calls(engine, doc, rng) else { continue };
        let before = render_all(engine);
        if attempt % 10 == 0 {
            match engine.preview_batch(&calls) {
                Ok(diff) => {
                    tally.previews += 1;
                    if render_all(engine) != before {
                        tally.failures.push(format!("{name}: a preview changed the design: {}", first_difference(&before, &render_all(engine))));
                        return false;
                    }
                    if let Ok(done) = engine.apply_batch(&calls) {
                        if done.diff != diff {
                            tally.failures.push(format!("{name}: the preview diff differs from the apply diff for {calls:?}"));
                        }
                        engine.undo();
                    }
                }
                Err(_) if render_all(engine) != before => {
                    tally.failures.push(format!("{name}: a refused preview changed the design"));
                    return false;
                }
                Err(_) => {}
            }
        }
        match engine.apply_batch(&calls) {
            Ok(done) => {
                let after = render_all(engine);
                if done.diff.is_empty() {
                    continue;
                }
                engine.undo();
                let undone = render_all(engine);
                if undone != before {
                    tally.failures.push(format!("{name}: undo of {calls:?}: {}", first_difference(&undone, &before)));
                    return false;
                }
                engine.redo();
                let redone = render_all(engine);
                if redone != after {
                    tally.failures.push(format!("{name}: redo of {calls:?}: {}", first_difference(&redone, &after)));
                    return false;
                }
                applied += 1;
                tally.steps += 1;
            }
            Err(_) => {
                tally.rejected += 1;
                if render_all(engine) != before {
                    tally.failures.push(format!("{name}: refused {calls:?} changed the design"));
                    return false;
                }
            }
        }
    }
    if applied < STEPS {
        tally.failures.push(format!("{name}: only {applied} of {STEPS} steps applied in {ATTEMPTS} attempts"));
    }
    true
}

/// The items of the document whose identifier names only them.
fn unique_ids(engine: &Engine, doc: DocId) -> Vec<Kiid> {
    let mut counts: HashMap<Kiid, usize> = HashMap::new();
    for other in engine.design.documents() {
        for item in &engine.design.screen(other).items {
            *counts.entry(item.uuid()).or_default() += 1;
        }
    }
    engine.design.screen(doc).items.iter().map(SchItem::uuid).filter(|id| counts[id] == 1).collect()
}

fn random_calls(engine: &Engine, doc: DocId, rng: &mut Rng) -> Option<Vec<Call>> {
    let ids = unique_ids(engine, doc);
    if ids.is_empty() {
        return None;
    }
    let pick = |rng: &mut Rng| ids[rng.below(ids.len())];
    let some = |rng: &mut Rng| -> Vec<String> { (0..1 + rng.below(3)).map(|_| pick(rng).to_string()).collect() };
    let call = |command: &str, args: Value| Call { command: command.to_string(), args };
    let roll = rng.below(20);
    let roll = if ids.len() < 6 && (roll < 4 || roll == 19) { 11 } else { roll };
    let calls = match roll {
        0..4 => vec![call("item.delete", json!({ "ids": some(rng) }))],
        4..11 => {
            let step = if rng.below(4) == 0 { 100 } else { 1_270_000 };
            let (dx, dy) = ((rng.below(11) as i64 - 5) * step, (rng.below(11) as i64 - 5) * step);
            vec![call("item.move", json!({ "ids": some(rng), "dx": dx, "dy": dy }))]
        }
        11..16 => vec![call("item.add", json!({ "document": engine.design.name(doc), "text": copy_text(engine, doc, pick(rng), rng)? }))],
        16..19 => {
            let id = pick(rng);
            let text = engine.query("item", &json!({ "id": id.to_string() })).ok()?["text"].as_str()?.to_string();
            vec![call("item.replace", json!({ "id": id.to_string(), "text": shift_first_point(&text)? }))]
        }
        _ => {
            let id = pick(rng).to_string();
            let last = if rng.below(3) == 0 { json!({ "ids": [rng.uuid()] }) } else { json!({ "ids": some(rng) }) };
            vec![
                call("item.move", json!({ "ids": [id], "dx": 1_270_000 })),
                call("item.move", json!({ "ids": [id], "dy": -1_270_000 })),
                call("item.delete", last),
            ]
        }
    };
    Some(calls)
}

/// The item's text with every quoted identifier replaced by a new one, and with its library symbol when it is a symbol.
fn copy_text(engine: &Engine, doc: DocId, id: Kiid, rng: &mut Rng) -> Option<String> {
    let shown = engine.query("item", &json!({ "id": id.to_string() })).ok()?;
    let text = shown["text"].as_str()?;
    if text.is_empty() {
        return None;
    }
    let mut fresh: HashMap<String, String> = HashMap::new();
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('"') {
        let candidate = rest.get(start + 1..start + 37);
        if let Some(uuid) = candidate.filter(|c| Kiid::parse(c).is_some() && c.len() == 36 && rest.as_bytes().get(start + 37) == Some(&b'"')) {
            out.push_str(&rest[..start + 1]);
            out.push_str(fresh.entry(uuid.to_string()).or_insert_with(|| rng.uuid()));
            rest = &rest[start + 37..];
        } else {
            out.push_str(&rest[..start + 1]);
            rest = &rest[start + 1..];
        }
    }
    out.push_str(rest);
    let index = engine.design.locate(doc, id)?;
    if let SchItem::Symbol(symbol) = &engine.design.screen(doc).items[index] {
        let name = symbol.sch_symbol_library_name();
        let document = engine.design.render(doc);
        let tree = sexpr::parse(&document).ok()?;
        let library = tree.child("lib_symbols")?.children().find(|lib| lib.atom(0).is_some_and(|atom| atom.text() == name.as_str()))?;
        out = format!("(lib_symbols {})\n{out}", &document[library.span.clone()]);
    }
    Some(out)
}

/// The text with the first coordinate pair moved by 2.54 mm, so that a replace changes the item.
fn shift_first_point(text: &str) -> Option<String> {
    let start = ["(at ", "(xy ", "(start ", "(center "].iter().filter_map(|token| text.find(token).map(|at| at + token.len())).min()?;
    let end = start + text[start..].find([' ', ')'])?;
    let value: f64 = text[start..end].parse().ok()?;
    Some(format!("{}{}{}", &text[..start], value + 2.54, &text[end..]))
}

fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn uuid(&mut self) -> String {
        let mut bytes = [0u8; 16];
        bytes[..8].copy_from_slice(&self.next().to_le_bytes());
        bytes[8..].copy_from_slice(&self.next().to_le_bytes());
        bytes[6] = (bytes[6] & 0x0f) | 0x40;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        Kiid(bytes).to_string()
    }
}
