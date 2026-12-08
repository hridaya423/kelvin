use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::{env, fs};

use serde_json::{Value, json};

const STOCK_FOLDERS: [&str; 7] = ["symbols", "footprints", "blocks", "template", "scripting", "schemas", "internat"];
const OPTIONAL_STOCK_FOLDERS: [&str; 3] = ["3dmodels", "colors", "plugins"];
const BUNDLE: &str = "Kelvin.app";
const BUNDLE_ICON: &[u8] = include_bytes!("../../assets/Kelvin.icns");
const INTRO_FILM: (&str, &str) = ("intro", "kelvin-intro.mp4");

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
    copy_tree_without(from, to, &[])
}

fn copy_tree_without(from: &Path, to: &Path, skipped: &[&str]) -> std::io::Result<u64> {
    fs::create_dir_all(to)?;
    let mut bytes = 0;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        if skipped.iter().any(|name| entry.file_name() == *name) {
            continue;
        }
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            bytes += copy_tree_without(&entry.path(), &target, skipped)?;
        } else {
            bytes += fs::copy(entry.path(), &target)?;
        }
    }
    Ok(bytes)
}

fn program_name(name: &str) -> String {
    if cfg!(windows) { format!("{name}.exe") } else { name.to_string() }
}

fn program_folder(folder: &Path) -> PathBuf {
    if cfg!(target_os = "macos") { folder.join(BUNDLE).join("Contents").join("MacOS") } else { folder.join("bin") }
}

fn stock_folder(folder: &Path) -> PathBuf {
    if cfg!(target_os = "macos") { folder.join(BUNDLE).join("Contents").join("SharedSupport") } else { folder.join("share").join("kicad") }
}

fn license_folder(folder: &Path) -> PathBuf {
    if cfg!(target_os = "macos") { folder.join(BUNDLE).join("Contents").join("Resources").join("licenses") } else { folder.join("share").join("doc").join("kelvin").join("licenses") }
}

fn info_plist() -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n\t<key>CFBundleDocumentTypes</key>\n\t<array>\n\t\t<dict>\n\t\t\t<key>CFBundleTypeRole</key>\n\t\t\t<string>Editor</string>\n\t\t\t<key>CFBundleTypeExtensions</key>\n\t\t\t<array>\n\t\t\t\t<string>pro</string>\n\t\t\t\t<string>kicad_pro</string>\n\t\t\t</array>\n\t\t\t<key>CFBundleTypeName</key>\n\t\t\t<string>KiCad project file</string>\n\t\t\t<key>LSHandlerRank</key>\n\t\t\t<string>Owner</string>\n\t\t</dict>\n\t</array>\n\t<key>CFBundleName</key>\n\t<string>Kelvin</string>\n\t<key>CFBundleDisplayName</key>\n\t<string>Kelvin</string>\n\t<key>CFBundleIdentifier</key>\n\t<string>dev.kelvin.Kelvin</string>\n\t<key>CFBundleIconFile</key>\n\t<string>Kelvin</string>\n\t<key>CFBundleExecutable</key>\n\t<string>kelvin-app</string>\n\t<key>CFBundlePackageType</key>\n\t<string>APPL</string>\n\t<key>CFBundleVersion</key>\n\t<string>{version}</string>\n\t<key>CFBundleShortVersionString</key>\n\t<string>{version}</string>\n\t<key>LSMinimumSystemVersion</key>\n\t<string>11.0</string>\n\t<key>NSHighResolutionCapable</key>\n\t<true/>\n\t<key>NSPrincipalClass</key>\n\t<string>NSApplication</string>\n</dict>\n</plist>\n",
        version = env!("CARGO_PKG_VERSION")
    )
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
    let bin = program_folder(&options.folder);
    fs::create_dir_all(&bin).map_err(io("create bin"))?;
    for name in ["kelvin", "kelvin-app"] {
        let source = built.join(program_name(name));
        fs::copy(&source, bin.join(program_name(name))).map_err(|error| format!("{}: {error}; build the program first", source.display()))?;
        println!("program {}", program_name(name));
    }
    let share = stock_folder(&options.folder);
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
    let library = if cfg!(target_os = "macos") { install.join("lib").join("libngspice.dylib") } else { install.join("bin").join(if cfg!(windows) { "ngspice.dll" } else { "libngspice.so" }) };
    let code_models = install.join("lib").join("ngspice");
    if library.is_file() {
        fs::copy(&library, bin.join(library.file_name().ok_or("no library name")?)).map_err(io("copy ngspice"))?;
        let bytes = if code_models.is_dir() { copy_tree(&code_models, &bin.parent().ok_or("the program folder has no parent")?.join("lib").join("ngspice")).map_err(io("copy code models"))? } else { 0 };
        println!("ngspice library and {} KB of code models", bytes / 1000);
    } else {
        println!("ngspice not packaged: {} is missing", library.display());
    }
    stage_python(install, &bin)?;
    let licenses = license_folder(&options.folder);
    fs::create_dir_all(&licenses).map_err(io("create licenses"))?;
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).parent().ok_or("no repository folder")?;
    fs::copy(repository.join("LICENSE"), licenses.join("Kelvin-LICENSE.txt")).map_err(io("copy LICENSE"))?;
    fs::copy(repository.join("NOTICE"), licenses.join("Kelvin-NOTICE.txt")).map_err(io("copy NOTICE"))?;
    fs::copy(repository.join("docs").join("credits").join("KICAD-AUTHORS.txt"), licenses.join("KiCad-AUTHORS.txt")).map_err(io("copy KiCad authors"))?;
    let film = share.join(INTRO_FILM.0);
    fs::create_dir_all(&film).map_err(io("create intro"))?;
    let bytes = fs::copy(repository.join("assets").join("brand").join("film").join(INTRO_FILM.1), film.join(INTRO_FILM.1)).map_err(io("copy the intro film"))?;
    println!("intro film: {} KB", bytes / 1000);
    if let Some(copyright) = options.stock_source.parent().and_then(Path::parent).map(|root| root.join("COPYRIGHT.txt")).filter(|path| path.is_file()) {
        fs::copy(copyright, licenses.join("KiCad-COPYRIGHT.txt")).map_err(io("copy COPYRIGHT"))?;
    }
    if cfg!(target_os = "macos") {
        let bundle = options.folder.join(BUNDLE);
        fs::write(bundle.join("Contents").join("Info.plist"), info_plist()).map_err(io("write Info.plist"))?;
        fs::write(bundle.join("Contents").join("Resources").join("Kelvin.icns"), BUNDLE_ICON).map_err(io("write icon"))?;
        let signed = Command::new("codesign").args(["--force", "--deep", "--sign", "-"]).arg(&bundle).output().map_err(io("start codesign"))?;
        if !signed.status.success() {
            return Err(format!("codesign: {}", String::from_utf8_lossy(&signed.stderr)));
        }
        println!("bundle {} signed ad hoc", bundle.display());
    }
    println!("package staged in {}", options.folder.display());
    Ok(())
}

const PYTHON_SKIPPED: [&str; 9] = ["site-packages", "test", "idlelib", "tkinter", "turtledemo", "ensurepip", "lib2to3", "pydoc_data", "__pycache__"];

fn stage_python(install: &Path, bin: &Path) -> Result<(), String> {
    let source = install.join("bin");
    if !cfg!(windows) || !source.join("python.exe").is_file() || !source.join("Lib").is_dir() {
        println!("python runtime not packaged: {} has no python.exe and Lib", source.display());
        return Ok(());
    }
    let runtime = bin.join("python-runtime");
    fs::create_dir_all(&runtime).map_err(io("create python-runtime"))?;
    let mut bytes = 0;
    for entry in fs::read_dir(&source).map_err(io("read the KiCad bin folder"))?.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        let wanted = name == "python.exe" || name == "python3.dll" || name.starts_with("python3") && name.ends_with(".dll") || name.starts_with("vcruntime") || name.starts_with("api-ms-win-") || name == "ucrtbase.dll" || name == "zlib1.dll";
        if wanted && entry.path().is_file() {
            bytes += fs::copy(entry.path(), runtime.join(entry.file_name())).map_err(io("copy python"))?;
        }
    }
    for folder in ["Lib", "DLLs"] {
        bytes += copy_tree_without(&source.join(folder), &runtime.join(folder), &PYTHON_SKIPPED).map_err(io("copy python libraries"))?;
    }
    println!("python runtime for the BOM scripts: {} MB", bytes / 1_000_000);
    Ok(())
}

fn query(folder: &Path, scratch: &Path, calls: &[(&str, Value)]) -> Result<Vec<Value>, String> {
    let mut command = Command::new(program_folder(folder).join(program_name("kelvin")));
    command.args(["mcp", "--full-tools"]).env_clear().envs(["SystemRoot", "SYSTEMROOT", "WINDIR"].iter().filter_map(|name| env::var_os(name).map(|value| (*name, value))));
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

#[cfg(not(windows))]
fn bom_script_run(_: &Path, _: &Path) -> Result<String, String> {
    Ok("not run: the package check of the script is Windows only".into())
}

#[cfg(windows)]
fn bom_script_run(folder: &Path, scratch: &Path) -> Result<String, String> {
    let system: Vec<_> = ["SystemRoot", "SYSTEMROOT", "WINDIR"].iter().filter_map(|name| env::var_os(name).map(|value| (*name, value))).collect();
    let xml = scratch.join("rectifier.xml");
    let schematic = scratch.join("rectifier").join("rectifier.kicad_sch");
    let exported = Command::new(folder.join("bin").join(program_name("kelvin")))
        .args(["sch", "export", "python-bom", "--output"]).arg(&xml).arg(&schematic)
        .env_clear().envs(system.clone()).env("TEMP", scratch).env("TMP", scratch).output().map_err(|e| format!("start kelvin: {e}"))?;
    if !exported.status.success() || !xml.is_file() {
        return Err(format!("python-bom export failed: {}", String::from_utf8_lossy(&exported.stderr)));
    }
    let runtime = folder.join("bin").join("python-runtime");
    let script = folder.join("bin").join("scripting").join("plugins").join("bom_csv_grouped_by_value.py");
    let csv = scratch.join("rectifier-bom");
    let line = kelvin_engine::sch::bom_plugins::make_command_line(&format!("python \"{}\" \"%I\" \"%O\"", script.display()), &xml, &csv, &scratch.to_string_lossy());
    let path = kelvin_engine::sch::bom_plugins::path_with_runtime(&runtime, None).ok_or("no search path")?;
    let mut command = Command::new("cmd");
    std::os::windows::process::CommandExt::raw_arg(command.arg("/S").arg("/C"), format!("\"{line}\""));
    let ran = command.env_clear().envs(system).env("PATH", path).env("TEMP", scratch).env("TMP", scratch).output().map_err(|e| format!("start cmd: {e}"))?;
    let written = fs::read_to_string(scratch.join("rectifier-bom.csv")).or_else(|_| fs::read_to_string(&csv)).unwrap_or_default();
    if !ran.status.success() || written.lines().count() < 2 {
        return Err(format!("the stock script did not write a BOM (exit {:?}): {}", ran.status.code(), String::from_utf8_lossy(&ran.stderr)));
    }
    Ok(format!("{} lines, {} bytes", written.lines().count(), written.len()))
}

fn model_export_run(folder: &Path, scratch: &Path) -> Result<String, String> {
    if !stock_folder(folder).join("3dmodels").is_dir() {
        return Ok("not checked: the package was staged without --with-3dmodels".into());
    }
    let demo = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad").join("demos").join("pic_programmer");
    copy_tree(&demo, &scratch.join("pic_programmer")).map_err(|error| format!("cannot copy {}: {error}", demo.display()))?;
    let output = scratch.join("pic_programmer.glb");
    let mut command = Command::new(program_folder(folder).join(program_name("kelvin")));
    command.args(["pcb", "export", "glb", "--output"]).arg(&output).arg(scratch.join("pic_programmer").join("pic_programmer.kicad_pcb")).env_clear().envs(["SystemRoot", "SYSTEMROOT", "WINDIR"].iter().filter_map(|name| env::var_os(name).map(|value| (*name, value))));
    command.env("HOME", scratch).env("USERPROFILE", scratch).env("APPDATA", scratch).env("LOCALAPPDATA", scratch).env("TMP", scratch).env("TEMP", scratch).env("XDG_CONFIG_HOME", scratch);
    let ran = command.output().map_err(|error| format!("start kelvin: {error}"))?;
    let text = format!("{}{}", String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
    let missing = text.matches("Could not add 3D model").count();
    if !ran.status.success() || missing > 0 {
        return Err(format!("exit {:?}, {missing} models not found by the resolver of the package: {}", ran.status.code(), text.lines().take(3).collect::<Vec<_>>().join(" | ")));
    }
    let bytes = fs::metadata(&output).map_err(|error| format!("no GLB written: {error}"))?.len();
    Ok(format!("every stock model of pic_programmer found in the package, {bytes} bytes written"))
}

#[cfg(not(target_os = "macos"))]
fn system_libraries_run(_: &Path) -> Result<String, String> {
    Ok("not checked: macOS only".into())
}

#[cfg(target_os = "macos")]
fn system_libraries_run(folder: &Path) -> Result<String, String> {
    for name in ["kelvin", "kelvin-app"] {
        let listed = Command::new("otool").arg("-L").arg(program_folder(folder).join(name)).output().map_err(|error| format!("start otool: {error}"))?;
        if !listed.status.success() {
            return Err(format!("otool -L {name}: {}", String::from_utf8_lossy(&listed.stderr)));
        }
        let foreign: Vec<_> = String::from_utf8_lossy(&listed.stdout).lines().skip(1).filter_map(|line| line.split_whitespace().next()).filter(|path| !path.starts_with("/usr/lib/") && !path.starts_with("/System/")).map(str::to_string).collect();
        if !foreign.is_empty() {
            return Err(format!("{name} needs {}, which another Mac does not have", foreign.join(", ")));
        }
    }
    Ok("the programs load system libraries only".into())
}

#[cfg(not(target_os = "macos"))]
fn minimum_system_run(_: &Path) -> Result<String, String> {
    Ok("not checked: macOS only".into())
}

#[cfg(target_os = "macos")]
fn minimum_system_run(folder: &Path) -> Result<String, String> {
    use std::io::Read;

    let version = |text: &str| {
        let mut parts = text.split('.').map(|part| part.parse::<u32>().unwrap_or(0));
        (parts.next().unwrap_or(0), parts.next().unwrap_or(0))
    };
    let contents = folder.join(BUNDLE).join("Contents");
    let plist = fs::read_to_string(contents.join("Info.plist")).map_err(|error| format!("read Info.plist: {error}"))?;
    let declared = plist.split("<key>LSMinimumSystemVersion</key>").nth(1).and_then(|rest| rest.split("<string>").nth(1)).and_then(|rest| rest.split("</string>").next()).ok_or("Info.plist has no LSMinimumSystemVersion")?;
    let mut checked = 0;
    let mut newer = Vec::new();
    for path in files_under(&contents)? {
        let mut magic = [0u8; 4];
        let read = fs::File::open(&path).and_then(|mut file| file.read_exact(&mut magic));
        if read.is_err() || !matches!(magic, [0xcf, 0xfa, 0xed, 0xfe] | [0xca, 0xfe, 0xba, 0xbe]) {
            continue;
        }
        let listed = Command::new("otool").arg("-l").arg(&path).output().map_err(|error| format!("start otool: {error}"))?;
        let text = String::from_utf8_lossy(&listed.stdout);
        let mut command = "";
        let mut needs = Vec::new();
        for line in text.lines() {
            let mut words = line.split_whitespace();
            match (words.next(), words.next()) {
                (Some("cmd"), Some(name)) => command = name,
                (Some("minos"), Some(value)) if command == "LC_BUILD_VERSION" => needs.push(value),
                (Some("version"), Some(value)) if command == "LC_VERSION_MIN_MACOSX" => needs.push(value),
                _ => {}
            }
        }
        checked += 1;
        let name = path.strip_prefix(&contents).unwrap_or(&path).display().to_string();
        match needs.iter().max_by_key(|value| version(value)) {
            None => newer.push(format!("{name} declares no version")),
            Some(highest) if version(highest) > version(declared) => newer.push(format!("{name} needs {highest}")),
            Some(_) => {}
        }
    }
    if !newer.is_empty() {
        return Err(format!("Info.plist says {declared}, but {}", newer.join(", ")));
    }
    Ok(format!("all {checked} programs and libraries run on {declared}"))
}

fn files_under(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let mut folders = vec![folder.to_path_buf()];
    let mut files = Vec::new();
    while let Some(next) = folders.pop() {
        for entry in fs::read_dir(&next).map_err(|error| format!("read {}: {error}", next.display()))? {
            let path = entry.map_err(|error| error.to_string())?.path();
            if path.is_dir() { folders.push(path) } else { files.push(path) }
        }
    }
    Ok(files)
}

fn user_folder_run(folder: &Path) -> Result<String, String> {
    let home = env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).ok_or("the home folder is not set")?;
    let name = home.file_name().and_then(|name| name.to_str()).ok_or("the home folder has no name")?;
    let parent = home.parent().and_then(Path::file_name).and_then(|parent| parent.to_str()).unwrap_or("");
    let needles = [format!("{parent}/{name}"), format!("{parent}\\{name}")];
    let programs = program_folder(folder);
    let libraries = programs.parent().ok_or("the program folder has no parent")?.join("lib");
    let mut files = files_under(&programs)?;
    if libraries.is_dir() {
        files.extend(files_under(&libraries)?);
    }
    let mut naming = Vec::new();
    for path in &files {
        let bytes = fs::read(path).map_err(|error| format!("read {}: {error}", path.display()))?;
        if needles.iter().any(|needle| bytes.windows(needle.len()).any(|window| window == needle.as_bytes())) {
            naming.push(path.strip_prefix(folder).unwrap_or(path).display().to_string());
        }
    }
    if !naming.is_empty() {
        return Err(format!("the user folder of this machine is named in {}", naming.join(", ")));
    }
    Ok(format!("none of {} program files names it", files.len()))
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
    let bom = bom_script_run(&folder, &scratch);
    let models = model_export_run(&folder, &scratch);
    let _ = fs::remove_dir_all(&scratch);
    let answers = match answers {
        Ok(answers) => answers,
        Err(message) => {
            eprintln!("package-check: {message}");
            return ExitCode::FAILURE;
        }
    };
    let mut failed = false;
    for (subject, outcome) in [("system libraries", system_libraries_run(&folder)), ("macOS version", minimum_system_run(&folder)), ("user folder", user_folder_run(&folder))] {
        match outcome {
            Ok(text) => println!("{subject}: {text}"),
            Err(message) => {
                println!("{subject}: failed: {message}");
                failed = true;
            }
        }
    }
    for ((name, _), answer) in calls.iter().zip(&answers).skip(1) {
        let text = answer["result"]["content"][0]["text"].as_str().unwrap_or("");
        let inside = text.replace('\\', "/").replace("//", "/").contains(&folder.to_string_lossy().replace('\\', "/"));
        let error = answer["error"].is_object() || answer["result"]["isError"].as_bool().unwrap_or(false);
        let verdict = if error { "failed" } else if *name == "sim_run" { "ran" } else if *name == "sim_ngspice" { if inside { "found in the package" } else { "not in the package" } } else if inside { "libraries in the package" } else { "libraries not in the package" };
        println!("{name}: {verdict} ({} bytes){}", text.len(), if error { format!(": {answer}") } else { String::new() });
        failed |= error || (*name != "sim_ngspice" && *name != "sim_run" && !inside);
    }
    match bom {
        Ok(text) => println!("bom script: ran with the python runtime of the package ({text})"),
        Err(message) => {
            println!("bom script: failed: {message}");
            failed = true;
        }
    }
    match models {
        Ok(text) => println!("3d models: {text}"),
        Err(message) => {
            println!("3d models: failed: {message}");
            failed = true;
        }
    }
    if answers.len() != calls.len() {
        println!("package-check: {} of {} answers", answers.len(), calls.len());
        failed = true;
    }
    if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
