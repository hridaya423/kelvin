use kelvin_engine::core::{ArgDef, Effect, FileArg};

use crate::policy::{self, Operation};

const GATE: &str = include_str!("policy_gate.txt");

fn line(op: &Operation) -> String {
    let reads = if op.command { "-" } else { op.reads().map_or("any", |permission| permission.name()) };
    let refusal = match op.refusal() {
        None => "-",
        Some(reason) if reason.contains("simulator") => "simulator",
        Some(reason) if reason.contains("Git") => "git",
        Some(reason) if reason.contains("downloads") => "download",
        Some(_) => "file",
    };
    let alone = op.command && crate::outside::runs_alone(&[kelvin_engine::core::Call { command: op.name.to_string(), args: serde_json::json!({}) }]);
    let effects: Vec<String> = op.effects.iter().map(|effect| format!("{effect:?}")).collect();
    let files: Vec<String> = op.args.iter().filter_map(|def| def.file.map(|role| format!("{}:{role:?}", def.name))).collect();
    format!("{} | reads {reads} | refused {refusal} | alone {alone} | {} | {}", op.name, effects.join(","), files.join(","))
}

#[test]
fn every_operation_with_a_file_program_or_network_capability_is_listed_with_its_gate() {
    let mut actual: Vec<String> = policy::operations().filter(|op| !op.effects.is_empty() || op.args.iter().any(|def| def.file.is_some())).map(|op| line(&op)).collect();
    actual.sort();
    if let Ok(path) = std::env::var("KELVIN_GATE_OUT") {
        std::fs::write(path, actual.join("\n") + "\n").unwrap();
    }
    let expected: Vec<&str> = GATE.lines().collect();
    let missing: Vec<&&str> = expected.iter().filter(|line| !actual.iter().any(|known| known == **line)).collect();
    let added: Vec<&String> = actual.iter().filter(|line| !expected.contains(&line.as_str())).collect();
    assert!(missing.is_empty() && added.is_empty(), "src/policy_gate.txt differs from the definitions\nonly in the file: {missing:#?}\nonly in the definitions: {added:#?}");
}

const PATH_NAMES: [&str; 16] = ["path", "file", "files", "dir", "directory", "directories", "folder", "output", "source", "dest", "archive", "input", "netlist", "ssh_key", "ngspice", "drawing_sheet"];
const PATH_ENDINGS: [&str; 8] = ["_file", "_files", "_filename", "_path", "_dir", "_directory", "_folder", "_netlist"];
const NO_FILE: &[(&str, &str)] = &[
    ("wire.add", "source"),
    ("bus.add", "source"),
    ("line.add", "source"),
    ("board.set_embedded_files", "files"),
    ("board.set_footprint_properties", "exclude_from_position_files"),
    ("footprint.set_properties", "exclude_from_position_files"),
    ("lib_symbol.set_properties", "exclude_from_pos_files"),
    ("plot_settings.set", "create_gerber_job_file"),
    ("plot_settings.set", "single_file"),
    ("bom_presets.set", "bom_export_filename"),
];

fn looks_like_a_file(def: &ArgDef) -> bool {
    def.name != "sheet_path" && (PATH_NAMES.contains(&def.name) || PATH_ENDINGS.iter().any(|ending| def.name.ends_with(ending)))
}

#[test]
fn an_argument_that_looks_like_a_file_says_what_the_gate_does_with_it() {
    let found: Vec<(&str, &str)> = policy::operations().flat_map(|op| op.args.iter().filter(|def| def.file.is_none() && looks_like_a_file(def) && def.name != "document").map(move |def| (op.name, def.name))).collect();
    let unsaid: Vec<&(&str, &str)> = found.iter().filter(|pair| !NO_FILE.contains(pair)).collect();
    let stale: Vec<&(&str, &str)> = NO_FILE.iter().filter(|pair| !found.contains(pair)).collect();
    assert!(unsaid.is_empty() && stale.is_empty(), "give each of these a FileArg, or list it in NO_FILE: {unsaid:?}\nno longer needed: {stale:?}");
}

#[test]
fn every_simulator_and_git_operation_declares_its_program() {
    for op in policy::operations() {
        for (prefix, effect) in [("sim.", Effect::RunsSimulator), ("vcs.", Effect::RunsGit)] {
            assert_eq!(op.name.starts_with(prefix), op.effects.contains(&effect), "{}", op.name);
        }
        assert!(op.args.iter().all(|def| def.file != Some(FileArg::TextPath) || !op.command), "{}: TextPath is a query's output name", op.name);
    }
}

fn like(name: &str, sibling: &str) {
    let (new, old) = (policy::operation(name).unwrap_or_else(|| panic!("{name} is an operation")), policy::operation(sibling).expect("the sibling is an operation"));
    assert_eq!(line(&new).replacen(name, "-", 1), line(&old).replacen(sibling, "-", 1), "{name} is gated as {sibling}");
}

#[test]
fn a_verb_for_agents_has_the_gate_of_the_verb_it_sits_beside() {
    like("board.repeat_sheet", "board.repeat_layout");
}
