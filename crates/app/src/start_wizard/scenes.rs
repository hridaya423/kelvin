use std::path::{Path, PathBuf};

use kelvin_ax::ax::{Client, Machine, Os};
use kelvin_engine::project::env_vars::{Environment, versioned_env_var_name};

use super::{Agents, Choices, StartWizard};
use crate::shell::{State, View};
use crate::theme::kit;

const KELVIN: &str = "/Applications/Kelvin.app/Contents/MacOS/kelvin";

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap_or(path)).expect("scene start_wizard put: create fixture directory");
    std::fs::write(path, text).expect("scene start_wizard put: write fixture file");
}

fn base() -> PathBuf {
    std::env::temp_dir().join("kelvin-start-wizard-scene")
}

fn kicad_folders(home: &Path) -> Vec<PathBuf> {
    let projects = home.join("Projects");
    let recent: Vec<String> = ["sensor-hub", "motor-driver", "usb-c-breakout", "synth-voice"].iter().map(|name| projects.join(name).join(format!("{name}.kicad_pro"))).map(|project| {
        put(&project, "{}");
        project.to_string_lossy().replace('\\', "/")
    }).collect();
    let tables = |kind: &str, names: &[&str]| format!("({kind}_lib_table\n{})\n", names.iter().map(|name| format!("  (lib (name \"{name}\")(type \"KiCad\")(uri \"/libs/{name}\")(options \"\")(descr \"\"))\n")).collect::<String>());
    ["10.0", "9.0"]
        .iter()
        .map(|version| {
            let folder = home.join("Library/Preferences/kicad").join(version);
            put(&folder.join("kicad_common.json"), "{}");
            let history = recent.iter().map(|file| format!("\"{file}\"")).collect::<Vec<_>>().join(",");
            put(&folder.join("kicad.json"), &format!("{{\"system\":{{\"file_history\":[{history}]}}}}"));
            put(&folder.join("sym-lib-table"), &tables("sym", &["Sensors", "Power", "Connectors_Own"]));
            put(&folder.join("fp-lib-table"), &tables("fp", &["Sensors", "Mechanical"]));
            folder
        })
        .collect()
}

fn fake_home(name: &str) -> Machine {
    let home = base().join(name);
    let mut machine = Machine::at(&home);
    machine.os = Os::Mac;
    machine.app_data = home.join("Library/Application Support");
    put(&Client::ClaudeCode.config(&machine), "{}");
    put(&home.join(".claude/settings.json"), "{}");
    put(&Client::Cursor.config(&machine), "{\n  \"mcpServers\": {}\n}\n");
    machine
}

fn open(s: &mut State, found: Vec<PathBuf>, machine: Machine) {
    s.set_view(View::Board);
    let dir = base().join("settings");
    let templates = base().join("template");
    put(&templates.join("sym-lib-table"), "(sym_lib_table\n)\n");
    put(&templates.join("fp-lib-table"), "(fp_lib_table\n)\n");
    let mut environment = Environment::new();
    environment.set(&versioned_env_var_name("TEMPLATE_DIR"), &templates.to_string_lossy());
    let mut wizard = StartWizard::new(dir, environment, found, kit(&s.theme.c)).expect("an empty settings folder needs setup");
    wizard.agents = Agents::of(machine, Some(KELVIN.to_owned()));
    wizard.installed = (!wizard.found.is_empty()).then(|| PathBuf::from("/Applications/KiCad/KiCad.app"));
    s.open_start_wizard(wizard);
}

fn found_kicad(s: &mut State) {
    let machine = fake_home("home");
    let found = kicad_folders(&machine.home);
    open(s, found, machine);
}

fn at(s: &mut State, page: usize) {
    let wizard = s.start_wizard.as_mut().expect("open");
    wizard.at = page;
}

pub fn welcome(s: &mut State) {
    found_kicad(s);
    s.start_wizard.as_mut().expect("open").pictures.draw_now(true, &[]);
}

pub fn kicad(s: &mut State) {
    found_kicad(s);
    at(s, 1);
}

pub fn kicad_none(s: &mut State) {
    open(s, Vec::new(), fake_home("home-none"));
    at(s, 1);
}

pub fn agents(s: &mut State) {
    found_kicad(s);
    at(s, 2);
}

pub fn agents_files(s: &mut State) {
    agents(s);
    s.start_wizard_show_files();
}

pub fn agents_connected(s: &mut State) {
    let machine = fake_home("home-connected");
    put(&Client::ClaudeCode.config(&machine), &format!("{{\"mcpServers\":{{\"kelvin\":{{\"command\":\"{KELVIN}\",\"args\":[\"mcp\"]}}}}}}"));
    put(&Client::Cursor.config(&machine), "{\"mcpServers\":{\"kelvin\":{\"command\":\"/usr/local/bin/kelvin-old\",\"args\":[\"mcp\"]}}}");
    put(&Client::Zed.config(&machine), "{}");
    open(s, Vec::new(), machine);
    at(s, 2);
}

pub fn start(s: &mut State) {
    found_kicad(s);
    let wizard = s.start_wizard.as_mut().expect("open");
    wizard.choices = Choices::of(&wizard.contents);
    let demos: Vec<PathBuf> = wizard.choices.demos.iter().map(|demo| demo.file.clone()).collect();
    wizard.pictures.draw_now(false, &demos);
    at(s, 3);
}

pub fn asking(s: &mut State) {
    agents(s);
    s.start_wizard_ask_cancel();
}

pub fn intro(s: &mut State) {
    welcome(s);
    s.start_intro();
}
