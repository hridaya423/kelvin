use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const SOURCES_THAT_NAME_THE_PROGRAM: [&str; 5] = [
    "xtask/src/kicad_cli.rs",
    "crates/engine/src/project/env_vars.rs",
    "crates/engine/src/sch/bom_plugins.rs",
    "crates/engine/tests/font_oracle.rs",
    "tools/release/macos.sh",
];

fn program() -> PathBuf {
    PathBuf::from(env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml"))
}

pub fn install() -> PathBuf {
    program().parent().and_then(Path::parent).expect("kicad-cli is in <install>/bin").to_path_buf()
}

pub fn agent_wrappers() -> [(&'static str, String); 2] {
    let environment: String = private_environment().iter().map(|(name, value)| format!("{name}='{}' ", value.display())).collect();
    let (python, _) = python();
    [
        ("kicad-cli", format!("#!/bin/sh\n{environment}exec '{}' \"$@\"\n", program().display())),
        ("kipython", format!("#!/bin/sh\n{environment}exec '{}' \"$@\"\n", python.display())),
    ]
}

pub fn private_environment() -> [(&'static str, PathBuf); 2] {
    let private = PathBuf::from(env::var("KELVIN_KICAD_CONFIG").expect("KELVIN_KICAD_CONFIG is set in .cargo/config.toml"));
    let set = |name: &str| env::var_os(name).filter(|folder| !folder.is_empty()).map(PathBuf::from);
    [
        ("KICAD_CONFIG_HOME", set("KICAD_CONFIG_HOME").unwrap_or_else(|| private.clone())),
        ("KICAD_CACHE_HOME", set("KICAD_CACHE_HOME").unwrap_or_else(|| private.with_file_name("kicad-cache"))),
    ]
}

pub fn command() -> Command {
    let mut command = Command::new(program());
    command.envs(private_environment());
    command
}

pub fn python() -> (PathBuf, [(&'static str, PathBuf); 2]) {
    let interpreter = install().join("bin").join(if cfg!(windows) { "python.exe" } else { "python3" });
    (interpreter, private_environment())
}

fn names_the_program(name: &str, line: &str) -> bool {
    if name.ends_with(".rs") {
        line.contains("\"KICAD_CLI\"") || line.contains("kicad-cli.exe") || (line.contains("Command::new(\"") && line.contains("kicad-cli"))
    } else {
        line.contains("KICAD_CLI") || line.to_ascii_lowercase().contains("kicad-cli")
    }
}

pub fn check() -> ExitCode {
    let top = Command::new("git").args(["rev-parse", "--show-toplevel"]).output().expect("git names the worktree of the current directory");
    let root = PathBuf::from(String::from_utf8(top.stdout).expect("git prints a UTF-8 path").trim_end());
    let listed = Command::new("git")
        .current_dir(&root)
        .args(["ls-files", "--cached", "--others", "--exclude-standard", "--", "*.rs", "*.py", "*.sh", "*.ps1", "*.cmd", "*.bat"])
        .output()
        .expect("git lists the source files");
    let listing = String::from_utf8(listed.stdout).expect("git prints UTF-8 paths");
    let mut found = 0;
    for name in listing.lines().filter(|name| !name.starts_with("vendor/") && !SOURCES_THAT_NAME_THE_PROGRAM.contains(name)) {
        let Ok(source) = std::fs::read_to_string(root.join(name)) else { continue };
        for (index, line) in source.lines().enumerate().filter(|(_, line)| names_the_program(name, line)) {
            println!("{name}:{}: {}", index + 1, line.trim());
            found += 1;
        }
    }
    println!("kicad-cli-check: {found} places name the kicad-cli program outside xtask/src/kicad_cli.rs; start it with crate::kicad_cli::command() and find KiCad's folders with crate::kicad_cli::install()");
    if found == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
