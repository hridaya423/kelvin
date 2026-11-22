use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::{env, fs};

use serde_json::{Value, json};

const STOCK_FOLDERS: [&str; 7] = ["symbols", "footprints", "blocks", "template", "scripting", "schemas", "internat"];
const OPTIONAL_STOCK_FOLDERS: [&str; 3] = ["3dmodels", "demos", "colors"];

struct Options {
    folder: PathBuf,
    stock_source: PathBuf,
    with_3dmodels: bool,
}

fn parse(args: &[&str]) -> Result<Options, String> {
    let mut folder = None;
    let mut stock_source = None;
    let mut with_3dmodels = false;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match *arg {
            "--stock-from" => stock_source = Some(PathBuf::from(rest.next().ok_or("--stock-from takes a folder")?)),
            "--with-3dmodels" => with_3dmodels = true,
            other if folder.is_none() => folder = Some(PathBuf::from(other)),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(Options {
        folder: folder.ok_or("usage: cargo xtask package <folder> [--stock-from <share/kicad folder>] [--with-3dmodels]")?,
        stock_source: stock_source.unwrap_or_else(|| crate::kicad_cli::install().join("share").join("kicad")),
        with_3dmodels,
    })
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<u64> {
    fs::create_dir_all(to)?;
    let mut bytes = 0;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            bytes += copy_tree(&entry.path(), &target)?;
        } else {
            bytes += fs::copy(entry.path(), &target)?;
        }
    }
    Ok(bytes)
}

fn program_name(name: &str) -> String {
    if cfg!(windows) { format!("{name}.exe") } else { name.to_string() }
}

pub fn run(args: &[&str]) -> ExitCode {
    let options = match parse(args) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    match stage(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("package: {message}");
            ExitCode::FAILURE
        }
    }
}

fn io(what: &str) -> impl FnOnce(std::io::Error) -> String {
    let what = what.to_string();
    move |error| format!("{what}: {error}")
}

fn stage(options: &Options) -> Result<(), String> {
    let built = env::current_exe().map_err(io("current exe"))?.parent().ok_or("the program has no folder")?.to_path_buf();
    let bin = options.folder.join("bin");
    fs::create_dir_all(&bin).map_err(io("create bin"))?;
    for name in ["kelvin", "kelvin-app"] {
        let source = built.join(program_name(name));
        fs::copy(&source, bin.join(program_name(name))).map_err(|error| format!("{}: {error}; build the program first", source.display()))?;
        println!("program {}", program_name(name));
    }
    let share = options.folder.join("share").join("kicad");
    let mut missing = Vec::new();
    let wanted = STOCK_FOLDERS.iter().chain(OPTIONAL_STOCK_FOLDERS.iter().filter(|name| **name != "3dmodels" || options.with_3dmodels));
    for name in wanted {
        let source = options.stock_source.join(name);
        if !source.is_dir() {
            missing.push(*name);
            continue;
        }
        let bytes = copy_tree(&source, &share.join(name)).map_err(io(name))?;
        println!("stock {name}: {} MB", bytes / 1_000_000);
    }
    if !missing.is_empty() {
        println!("stock folders not in the source: {}", missing.join(", "));
    }
    let plugin_source = options.stock_source.parent().and_then(Path::parent).map(|root| root.join("bin").join("scripting")).filter(|path| path.is_dir());
    match plugin_source {
        Some(source) if cfg!(windows) => {
            let bytes = copy_tree(&source, &bin.join("scripting")).map_err(io("scripting plugins"))?;
            println!("plugins beside the programs: {} MB", bytes / 1_000_000);
        }
        _ => println!("plugins beside the programs: none"),
    }
    let install = options.stock_source.parent().and_then(Path::parent).ok_or("the stock source has no install folder")?;
    let library = install.join("bin").join(if cfg!(windows) { "ngspice.dll" } else { "libngspice.so" });
    let code_models = install.join("lib").join("ngspice");
    if library.is_file() {
        fs::copy(&library, bin.join(library.file_name().ok_or("no library name")?)).map_err(io("copy ngspice"))?;
        let bytes = if code_models.is_dir() { copy_tree(&code_models, &options.folder.join("lib").join("ngspice")).map_err(io("copy code models"))? } else { 0 };
        println!("ngspice library and {} KB of code models", bytes / 1000);
    } else {
        println!("ngspice not packaged: {} is missing", library.display());
    }
    let licenses = options.folder.join("share").join("doc").join("kelvin").join("licenses");
    fs::create_dir_all(&licenses).map_err(io("create licenses"))?;
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).parent().ok_or("no repository folder")?;
    fs::copy(repository.join("LICENSE"), licenses.join("Kelvin-LICENSE.txt")).map_err(io("copy LICENSE"))?;
    if let Some(copyright) = options.stock_source.parent().and_then(Path::parent).map(|root| root.join("COPYRIGHT.txt")).filter(|path| path.is_file()) {
        fs::copy(copyright, licenses.join("KiCad-COPYRIGHT.txt")).map_err(io("copy COPYRIGHT"))?;
    }
    println!("package staged in {}", options.folder.display());
    Ok(())
}

fn query(folder: &Path, scratch: &Path, calls: &[(&str, Value)]) -> Result<Vec<Value>, String> {
    let mut command = Command::new(folder.join("bin").join(program_name("kelvin")));
    command.arg("mcp").env_clear().envs(["SystemRoot", "SYSTEMROOT", "WINDIR"].iter().filter_map(|name| env::var_os(name).map(|value| (*name, value))));
    command.env("HOME", scratch).env("USERPROFILE", scratch).env("APPDATA", scratch).env("LOCALAPPDATA", scratch).env("TMP", scratch).env("TEMP", scratch).env("XDG_CONFIG_HOME", scratch);
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|error| format!("start kelvin: {error}"))?;
    let mut input = child.stdin.take().ok_or("no stdin")?;
    writeln!(input, "{}", json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {"protocolVersion": "2025-03-26"}})).map_err(|e| e.to_string())?;
    for (index, (name, arguments)) in calls.iter().enumerate() {
        let request = json!({"jsonrpc": "2.0", "id": index + 1, "method": "tools/call", "params": {"name": name, "arguments": arguments}});
        writeln!(input, "{request}").map_err(|e| e.to_string())?;
    }
    drop(input);
    let mut answers = Vec::new();
    for line in BufReader::new(child.stdout.take().ok_or("no stdout")?).lines() {
        let value: Value = serde_json::from_str(&line.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        if value["id"].as_u64().is_some_and(|id| id > 0) {
            answers.push(value);
        }
    }
    let _ = child.wait();
    Ok(answers)
}

pub fn check(folder: &str) -> ExitCode {
    let folder = PathBuf::from(folder);
    let scratch = env::temp_dir().join(format!("kelvin-package-check-{}", std::process::id()));
    if fs::create_dir_all(&scratch).is_err() {
        eprintln!("package-check: cannot create {}", scratch.display());
        return ExitCode::FAILURE;
    }
    let demo = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad").join("demos").join("simulation").join("rectifier");
    if copy_tree(&demo, &scratch.join("rectifier")).is_err() {
        eprintln!("package-check: cannot copy {}", demo.display());
        return ExitCode::FAILURE;
    }
    let project = scratch.join("rectifier").join("rectifier.kicad_pro");
    let calls = [
        ("open", json!({"path": project.to_string_lossy()})),
        ("library_list", json!({"kind": "symbol"})),
        ("library_list", json!({"kind": "footprint"})),
        ("sim_ngspice", json!({})),
        ("sim_run", json!({})),
    ];
    let answers = query(&folder, &scratch, &calls);
    let _ = fs::remove_dir_all(&scratch);
    let answers = match answers {
        Ok(answers) => answers,
        Err(message) => {
            eprintln!("package-check: {message}");
            return ExitCode::FAILURE;
        }
    };
    let mut failed = false;
    for ((name, _), answer) in calls.iter().zip(&answers).skip(1) {
        let text = answer["result"]["content"][0]["text"].as_str().unwrap_or("");
        let inside = text.replace('\\', "/").replace("//", "/").contains(&folder.to_string_lossy().replace('\\', "/"));
        let error = answer["error"].is_object() || answer["result"]["isError"].as_bool().unwrap_or(false);
        let verdict = if error { "failed" } else if *name == "sim_run" { "ran" } else if *name == "sim_ngspice" { if inside { "found in the package" } else { "not in the package" } } else if inside { "libraries in the package" } else { "libraries not in the package" };
        println!("{name}: {verdict} ({} bytes){}", text.len(), if error { format!(": {answer}") } else { String::new() });
        failed |= error || (*name != "sim_ngspice" && *name != "sim_run" && !inside);
    }
    if answers.len() != calls.len() {
        println!("package-check: {} of {} answers", answers.len(), calls.len());
        failed = true;
    }
    if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
