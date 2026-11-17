use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

use kelvin_engine::pcb;
use kelvin_engine::properties::{self, Cx, ItemMut, PropError, walk};
use kelvin_engine::sch;

const SAMPLE: usize = 60;
const SEED: u64 = 0x4b49_4341_4452_3130;
const MAX_BYTES: u64 = 3_000_000;

/// KiCad's own getter and setter do not round-trip these: `EDA_TEXT::GetTextThicknessProperty` returns the effective pen width of an automatic thickness (stored as 0), and `SetTextThickness` stores that width.
const KNOWN_CHANGES: &[(&str, &str)] = &[("EDA_TEXT", "Thickness")];

#[derive(Default)]
struct Tally {
    known_changes: usize,
    files: usize,
    items: usize,
    read: usize,
    unported_reads: usize,
    set: usize,
    partial_skipped: usize,
    readback_differs: Vec<String>,
    set_errors: Vec<String>,
    byte_failures: Vec<String>,
}

fn shuffled(mut files: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut state = SEED;
    for i in (1..files.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        files.swap(i, (state % (i as u64 + 1)) as usize);
    }
    files
}

struct Subject {
    name: String,
    fresh: Box<dyn Fn() -> Box<dyn Document>>,
}

trait Document {
    fn walk(&mut self, visit: &mut dyn FnMut(ItemMut, &Cx));
    fn text(&self) -> String;
}

struct Board(pcb::board::Board);

impl Document for Board {
    fn walk(&mut self, visit: &mut dyn FnMut(ItemMut, &Cx)) {
        walk::walk_board(&mut self.0, |item, cx| visit(item, cx));
    }

    fn text(&self) -> String {
        pcb::write_board(&self.0)
    }
}

struct Sheet {
    schematic: sch::Schematic,
}

impl Document for Sheet {
    fn walk(&mut self, visit: &mut dyn FnMut(ItemMut, &Cx)) {
        walk::walk_screen(&mut self.schematic.screens[0].screen, |item, cx| visit(item, cx));
    }

    fn text(&self) -> String {
        sch::write_screen(&self.schematic.screens[0].screen, &self.schematic.save_context(0))
    }
}

fn first_difference(want: &str, got: &str) -> String {
    let (w, g): (Vec<&str>, Vec<&str>) = (want.split('\n').collect(), got.split('\n').collect());
    let line = w.iter().zip(&g).position(|(a, b)| a != b).unwrap_or(w.len().min(g.len()));
    format!("line {}: want {:?} got {:?}", line + 1, w.get(line), g.get(line))
}

fn sweep(subject: &Subject, tally: &mut Tally) {
    let mut document = (subject.fresh)();
    let reference = document.text();
    let mut touched: BTreeMap<(String, String), usize> = BTreeMap::new();
    document.walk(&mut |mut item, cx| {
        tally.items += 1;
        let kind = item.kind();
        for listed in properties::available(cx, &item.as_ref()) {
            let prop = listed.prop;
            let read = catch_unwind(AssertUnwindSafe(|| properties::get(cx, &item.as_ref(), prop.name)));
            let Ok(read) = read else {
                tally.set_errors.push(format!("{} {kind:?} {}: get: panic", subject.name, prop.name));
                continue;
            };
            let value = match read {
                Ok(value) => {
                    tally.read += 1;
                    value
                }
                Err(PropError::SetterIncomplete(_)) => {
                    tally.unported_reads += 1;
                    continue;
                }
                Err(e) => {
                    tally.set_errors.push(format!("{} {kind:?} {}: get: {e}", subject.name, prop.name));
                    continue;
                }
            };
            let Some(accessor) = properties::core::accessor_of(&listed) else { continue };
            if accessor.set.is_none() || prop.read_only {
                continue;
            }
            if !accessor.incomplete.is_empty() {
                tally.partial_skipped += 1;
                continue;
            }
            let written = catch_unwind(AssertUnwindSafe(|| properties::set(cx, &mut item, prop.name, value.clone())));
            let Ok(written) = written else {
                tally.set_errors.push(format!("{} {kind:?} {}: set: panic", subject.name, prop.name));
                continue;
            };
            match written {
                Ok(()) => {
                    tally.set += 1;
                    *touched.entry((listed.owner.name.to_string(), prop.name.to_string())).or_default() += 1;
                    match properties::get(cx, &item.as_ref(), prop.name) {
                        Ok(after) if after == value => {}
                        other => tally.readback_differs.push(format!("{} {kind:?} {}: {value:?} then {other:?}", subject.name, prop.name)),
                    }
                }
                Err(PropError::ReadOnly | PropError::NotAvailable) => {}
                Err(e) => tally.set_errors.push(format!("{} {kind:?} {}: set {value:?}: {e}", subject.name, prop.name)),
            }
        }
    });
    if document.text() == reference {
        return;
    }
    for (class, name) in touched.into_keys() {
        let mut single = (subject.fresh)();
        let reference = single.text();
        single.walk(&mut |mut item, cx| {
            let Some(listed) = properties::find(item.kind(), &name) else { return };
            if listed.owner.name != class || !properties::available(cx, &item.as_ref()).iter().any(|l| l.prop.name == name) {
                return;
            }
            if let Ok(value) = properties::get(cx, &item.as_ref(), &name) {
                let _ = properties::set(cx, &mut item, &name, value);
            }
        });
        let written = single.text();
        if written != reference && KNOWN_CHANGES.contains(&(class.as_str(), name.as_str())) {
            tally.known_changes += 1;
        } else if written != reference {
            tally.byte_failures.push(format!("{} {class}.{name}: {}", subject.name, first_difference(&reference, &written)));
        }
    }
}

fn name_of(path: &Path, ref_root: &Path) -> String {
    path.strip_prefix(ref_root).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

fn pcb_subjects(ref_root: &Path) -> Vec<Subject> {
    let mut out = Vec::new();
    for path in shuffled(super::corpus(&["kicad_pcb"])) {
        if out.len() == SAMPLE {
            break;
        }
        if fs::metadata(&path).is_ok_and(|m| m.len() > MAX_BYTES) {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else { continue };
        let source = String::from_utf8_lossy(&bytes).into_owned();
        let Ok(board) = pcb::parse_board(&source) else { continue };
        if pcb::write_board(&board) != source {
            continue;
        }
        let text = source.clone();
        out.push(Subject {
            name: name_of(&path, ref_root),
            fresh: Box::new(move || Box::new(Board(pcb::parse_board(&text).expect("a parsed board parses again")))),
        });
    }
    out
}

fn sch_subjects(ref_root: &Path) -> Vec<Subject> {
    let mut out = Vec::new();
    for path in shuffled(super::corpus(&["kicad_sch"])) {
        if out.len() == SAMPLE {
            break;
        }
        if fs::metadata(&path).is_ok_and(|m| m.len() > MAX_BYTES) {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else { continue };
        let source = String::from_utf8_lossy(&bytes).into_owned();
        let Ok(schematic) = sch::load_schematic(&path, "") else { continue };
        if (Sheet { schematic }).text() != source {
            continue;
        }
        let file = path.clone();
        out.push(Subject {
            name: name_of(&path, ref_root),
            fresh: Box::new(move || Box::new(Sheet { schematic: sch::load_schematic(&file, "").expect("a loaded schematic loads again") })),
        });
    }
    out
}

fn report(label: &str, subjects: &[Subject], failed: &mut bool) {
    let mut tally = Tally::default();
    let only = env::var("KELVIN_SWEEP_ONLY").ok();
    for subject in subjects.iter().filter(|s| only.as_ref().is_none_or(|o| s.name.contains(o.as_str()))) {
        tally.files += 1;
        sweep(subject, &mut tally);
    }
    println!(
        "{label}: files {}, items {}, properties read {}, not readable (getter not ported) {}, properties set {}, partial setters skipped {}",
        tally.files, tally.items, tally.read, tally.unported_reads, tally.set, tally.partial_skipped
    );
    println!(
        "{label}: known KiCad non-identity sets {}
{label}: failures: get or set errors {}, read-back differs {}, saved bytes differ {}",
        tally.known_changes,
        tally.set_errors.len(),
        tally.readback_differs.len(),
        tally.byte_failures.len()
    );
    let all: Vec<&String> = tally.set_errors.iter().chain(&tally.readback_differs).chain(&tally.byte_failures).collect();
    let mut counted: BTreeMap<String, usize> = BTreeMap::new();
    for line in &all {
        let key = line.split_once(' ').map_or(line.as_str(), |(_, rest)| rest).split(": ").next().unwrap_or_default().to_string();
        *counted.entry(key).or_default() += 1;
    }
    for (key, n) in counted.iter().take(80) {
        println!("  FAIL {key} x{n}");
    }
    let mut shown = std::collections::BTreeSet::new();
    for line in &all {
        let key = line.split_once(' ').map_or(line.as_str(), |(_, rest)| rest).split(": ").next().unwrap_or_default();
        if shown.insert(key.to_string()) && shown.len() <= 80 {
            println!("  e.g. {line}");
        }
    }
    *failed |= !all.is_empty();
}

/// Reads every property of every item of a seeded sample of files and sets each complete writable property to the value it read; the saved bytes must not change.
pub fn sweep_all() -> ExitCode {
    let ref_root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad");
    let mut failed = false;
    report("pcb", &pcb_subjects(&ref_root), &mut failed);
    report("sch", &sch_subjects(&ref_root), &mut failed);
    if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
