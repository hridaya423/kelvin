use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Duration;
use std::{env, fs};

use kelvin_engine::core::{Call, DocId, Engine, sch_item};
use kelvin_engine::jobs::SchNetlistFormat;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::sch::{self, GENERATOR_VERSION, SEXPR_SCHEMATIC_FILE_VERSION};
use kelvin_engine::sexpr;
use serde_json::{Value, json};

use crate::netlist::{first_difference, normalize, run_captured};

const BUILD_SCRIPT: &str = include_str!("../data/sch-build.json");
const KICAD_TIMEOUT: Duration = Duration::from_secs(180);

fn work_root() -> PathBuf {
    PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("sch-edit")
}

fn kicad_cli() -> PathBuf {
    PathBuf::from(env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml"))
}

fn stock_data() -> PathBuf {
    kicad_cli().parent().and_then(Path::parent).expect("kicad-cli is in <install>/bin").join("share/kicad")
}

fn library_table(kind: &str, libraries: &[String], uri: impl Fn(&str) -> String) -> String {
    let mut table = format!("({kind}_lib_table\n\t(version 7)\n");
    for library in libraries {
        table.push_str(&format!("\t(lib (name \"{library}\") (type \"KiCad\") (uri \"{}\") (options \"\") (descr \"\"))\n", uri(library)));
    }
    table.push_str(")\n");
    table
}

/// The files of a project that KiCad's new-project command makes: the stock project template and a root schematic with
/// no items. The project library tables name the stock libraries that the script uses, because this machine has no
/// global tables.
fn write_empty_project(dir: &Path, name: &str, symbols: &[String], footprints: &[String]) -> Result<(), String> {
    let template = stock_data().join("template/kicad.kicad_pro");
    let project = fs::read_to_string(&template).map_err(|error| format!("{}: {error}", template.display()))?;
    let project = project.replace("\"kicad.kicad_pro\"", &format!("\"{name}.kicad_pro\""));
    fs::write(dir.join(format!("{name}.kicad_pro")), project).map_err(|error| error.to_string())?;
    let root = format!(
        "(kicad_sch\n\t(version {SEXPR_SCHEMATIC_FILE_VERSION})\n\t(generator \"eeschema\")\n\t(generator_version \"{GENERATOR_VERSION}\")\n\
         \t(uuid \"{}\")\n\t(paper \"A4\")\n\t(lib_symbols)\n\t(sheet_instances\n\t\t(path \"/\"\n\t\t\t(page \"1\")\n\t\t)\n\t)\n\
         \t(embedded_fonts no)\n)\n",
        Kiid::random()
    );
    fs::write(dir.join(format!("{name}.kicad_sch")), root).map_err(|error| error.to_string())?;
    let stock = stock_data().to_string_lossy().replace('\\', "/");
    let symbol_table = library_table("sym", symbols, |library| format!("{stock}/symbols/{library}.kicad_sym"));
    fs::write(dir.join("sym-lib-table"), symbol_table).map_err(|error| error.to_string())?;
    let footprint_table = library_table("fp", footprints, |library| format!("{stock}/footprints/{library}.pretty"));
    fs::write(dir.join("fp-lib-table"), footprint_table).map_err(|error| error.to_string())
}

/// The text that `kicad-cli sch upgrade` writes for a file that Kelvin wrote. The upgrade job saves a sheet that it
/// loads again outside the schematic's top-level sheets, so it never writes the top-level `(embedded_fonts ...)`
/// token that `SCH_IO_KICAD_SEXPR::Format` anchors to the first top-level sheet.
fn upgrade_view(text: &str) -> String {
    text.lines().filter(|line| *line != "\t(embedded_fonts no)").map(|line| format!("{line}\n")).collect()
}

fn run_kicad(dir: &Path, args: &[&str], log: &str) -> Result<String, String> {
    let mut command = Command::new(kicad_cli());
    command.args(args).current_dir(dir).env("TMP", env::var("TMP").unwrap_or_default());
    match run_captured(&mut command, &dir.join(log), KICAD_TIMEOUT) {
        Some((true, text)) => Ok(text),
        Some((false, text)) => Err(format!("kicad-cli {} failed: {text}", args.join(" "))),
        None => Err(format!("kicad-cli {} timed out", args.join(" "))),
    }
}

/// The nets of a KiCad S-expression netlist: the name and the `REF:PIN` nodes of each, without power symbols.
fn netlist_nets(text: &str) -> Result<Vec<(String, BTreeSet<String>)>, String> {
    let root = sexpr::parse(text).map_err(|error| format!("the netlist does not parse: {error:?}"))?;
    let nets = root.child("nets").ok_or("the netlist has no (nets)")?;
    let mut out = Vec::new();
    for net in nets.children().filter(|list| list.name() == "net") {
        let name = net.child("name").and_then(|list| list.atom(0)).map(|atom| atom.text().into_owned()).unwrap_or_default();
        let mut pins = BTreeSet::new();
        for node in net.children().filter(|list| list.name() == "node") {
            let field = |key: &str| node.child(key).and_then(|list| list.atom(0)).map(|atom| atom.text().into_owned()).unwrap_or_default();
            let reference = field("ref");
            if !reference.starts_with('#') {
                pins.insert(format!("{reference}:{}", field("pin")));
            }
        }
        out.push((name, pins));
    }
    Ok(out)
}

/// The script's expected nets that the netlist lacks, each as a message.
fn missing_nets(nets: &[(String, BTreeSet<String>)], expected: &Value) -> Vec<String> {
    let mut missing = Vec::new();
    for want in expected.as_array().into_iter().flatten() {
        let pins: BTreeSet<String> = want["pins"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        let name = want["name"].as_str();
        let found = nets.iter().find(|(_, net_pins)| *net_pins == pins);
        match (found, name) {
            (Some((found_name, _)), Some(name)) if found_name != name => {
                missing.push(format!("the net of {pins:?} is named {found_name:?}, not {name:?}"))
            }
            (Some(_), _) => {}
            (None, _) => missing.push(format!("no net holds exactly {pins:?}")),
        }
    }
    missing
}

fn erc_violations(report: &str) -> Result<Vec<String>, String> {
    let json: Value = serde_json::from_str(report).map_err(|error| format!("the ERC report does not parse: {error}"))?;
    let mut out = Vec::new();
    for sheet in json["sheets"].as_array().into_iter().flatten() {
        for violation in sheet["violations"].as_array().into_iter().flatten() {
            out.push(format!(
                "{} {}: {} ({})",
                sheet["path"].as_str().unwrap_or_default(),
                violation["severity"].as_str().unwrap_or_default(),
                violation["description"].as_str().unwrap_or_default(),
                violation["type"].as_str().unwrap_or_default()
            ));
        }
    }
    Ok(out)
}

/// `cargo xtask sch-build`: builds the design of `xtask/data/sch-build.json` from an empty project in one batch, saves
/// it, and checks it with `kicad-cli`: the netlist equals the port's, holds the nets the script names, ERC reports
/// nothing, and `sch upgrade --force` writes the saved bytes again.
pub fn build() -> ExitCode {
    match run_build() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("sch-build: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run_build() -> Result<bool, String> {
    let script: Value = serde_json::from_str(BUILD_SCRIPT).map_err(|error| format!("sch-build.json: {error}"))?;
    let names = |key: &str| -> Vec<String> { script[key].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect() };
    let calls: Vec<Call> = serde_json::from_value(script["calls"].clone()).map_err(|error| format!("sch-build.json calls: {error}"))?;
    let dir = work_root().join("build");
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    }
    fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    write_empty_project(&dir, "build", &names("symbol_libraries"), &names("footprint_libraries"))?;

    let mut engine = Engine::open(&dir.join("build.kicad_pro")).map_err(|error| error.to_string())?;
    let applied = engine.apply_batch(&calls).map_err(|error| error.to_string())?;
    let written = engine.save().map_err(|error| error.to_string())?;
    println!(
        "batch: {} calls, {} items added, {} files written",
        calls.len(),
        applied.diff.added.len(),
        written.len()
    );

    let root = dir.join("build.kicad_sch");
    let root_arg = root.to_string_lossy().into_owned();
    let mut passed = true;

    let annotation = engine.query("annotation.check", &Value::Object(Default::default())).map_err(|error| error.to_string())?;
    let annotation_errors = annotation.as_array().map_or(0, Vec::len);
    println!("annotation: the port reports {annotation_errors} errors");
    if annotation_errors > 0 {
        passed = false;
        println!("  {annotation}");
    }

    let port = sch::netlist::export_file(&root, SchNetlistFormat::KicadSexpr)?;
    fs::write(dir.join("build.kelvin.net"), &port).map_err(|error| error.to_string())?;
    run_kicad(&dir, &["sch", "export", "netlist", "--format", "kicadsexpr", "--output", "build.kicad.net", &root_arg], "netlist.log")?;
    let kicad = fs::read_to_string(dir.join("build.kicad.net")).map_err(|error| error.to_string())?.replace("\r\n", "\n");
    match first_difference(&normalize(&port, &dir), &normalize(&kicad, &dir)) {
        None => println!("netlist: equal"),
        Some(difference) => {
            passed = false;
            println!("netlist: different, {difference}");
        }
    }
    let missing = missing_nets(&netlist_nets(&kicad)?, &script["nets"]);
    println!("intended nets: {} of {} present", script["nets"].as_array().map_or(0, Vec::len) - missing.len(), script["nets"].as_array().map_or(0, Vec::len));
    for message in &missing {
        passed = false;
        println!("  {message}");
    }

    run_kicad(&dir, &["sch", "erc", "--format", "json", "--output", "build.erc.json", &root_arg], "erc.log")?;
    let report = fs::read_to_string(dir.join("build.erc.json")).map_err(|error| error.to_string())?;
    let violations = erc_violations(&report)?;
    println!("erc: kicad-cli reports {} violations; the port has no ERC on this branch", violations.len());
    for violation in &violations {
        passed = false;
        println!("  {violation}");
    }

    let upgrade = dir.join("upgrade");
    fs::create_dir_all(&upgrade).map_err(|error| error.to_string())?;
    let mut saved = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|error| error.to_string())?.flatten() {
        let path = entry.path();
        if path.is_file() && !path.extension().is_some_and(|extension| extension == "net" || extension == "json") {
            fs::copy(&path, upgrade.join(entry.file_name())).map_err(|error| error.to_string())?;
            if path.extension().is_some_and(|extension| extension == "kicad_sch") {
                saved.push(entry.file_name());
            }
        }
    }
    for file in &saved {
        let target = upgrade.join(file).to_string_lossy().into_owned();
        run_kicad(&upgrade, &["sch", "upgrade", "--force", &target], "upgrade.log")?;
        let ours = upgrade_view(&fs::read_to_string(dir.join(file)).map_err(|error| error.to_string())?);
        let theirs = fs::read_to_string(upgrade.join(file)).map_err(|error| error.to_string())?.replace("\r\n", "\n");
        match first_difference(&ours, &theirs) {
            None => println!("upgrade {}: equal", file.to_string_lossy()),
            Some(difference) => {
                passed = false;
                println!("upgrade {}: different, {difference}", file.to_string_lossy());
            }
        }
    }
    println!("sch-build: {}", if passed { "passed" } else { "failed" });
    Ok(passed)
}

/// One random call of a schematic command for `cargo xtask core-fuzz`, on the items `ids` of the document. Points lie
/// on the 50 mil grid near an item, and a symbol comes from the document's library cache.
pub fn fuzz_calls(engine: &Engine, doc: DocId, ids: &[Kiid], below: &mut dyn FnMut(usize) -> usize) -> Option<Vec<Call>> {
    const GRID_NM: i64 = 1_270_000;
    let design = engine.design();
    let document = design.name(doc);
    let screen = design.screen(doc);
    let anchors: Vec<[i64; 2]> = screen
        .items
        .iter()
        .filter_map(sch_item::position)
        .map(|at| [i64::from(at.x) * 100 / GRID_NM * GRID_NM, i64::from(at.y) * 100 / GRID_NM * GRID_NM])
        .collect();
    if anchors.is_empty() {
        return None;
    }
    let point = |below: &mut dyn FnMut(usize) -> usize| {
        let [x, y] = anchors[below(anchors.len())];
        let step = |below: &mut dyn FnMut(usize) -> usize| (below(7) as i64 - 3) * GRID_NM;
        json!([x + step(below), y + step(below)])
    };
    let some: Vec<String> = (0..1 + below(3)).map(|_| ids[below(ids.len())].to_string()).collect();
    let call = |command: &str, args: Value| Call { command: command.to_string(), args };
    let calls = match below(10) {
        0 | 1 => vec![call("item.rotate", json!({ "ids": some, "clockwise": below(2) == 0 }))],
        2 | 3 => {
            let flip = ["left_right", "top_bottom"][below(2)];
            vec![call("item.mirror", json!({ "ids": some, "flip": flip }))]
        }
        4 => {
            let names: Vec<&String> = screen.lib_symbols.keys().filter(|name| name.contains(':')).collect();
            if names.is_empty() {
                return None;
            }
            let lib_id = names[below(names.len())];
            vec![call("symbol.place", json!({ "document": document, "lib_id": lib_id, "at": point(below), "angle": 90 * below(4) }))]
        }
        5 => {
            let start = point(below);
            let end = point(below);
            vec![call("wire.add", json!({ "document": document, "points": [start, [end[0].clone(), start[1].clone()]] }))]
        }
        6 => {
            let kind = ["label", "global_label", "hierarchical_label", "netclass_flag"][below(4)];
            vec![call("label.add", json!({ "document": document, "kind": kind, "text": format!("FUZZ{}", below(4)), "at": point(below) }))]
        }
        7 => {
            let command = ["junction.add", "no_connect.add"][below(2)];
            vec![call(command, json!({ "document": document, "at": point(below) }))]
        }
        8 => vec![call("wire.connect", json!({ "document": document, "from": point(below), "to": point(below) }))],
        _ if below(2) == 0 => vec![call("annotate", json!({ "scope": "sheet", "document": document, "reset": below(2) == 0 }))],
        _ => vec![call("annotation.clear", json!({ "scope": "sheet", "document": document }))],
    };
    Some(calls)
}
