use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use kelvin_engine::core::{Diff, DocId, Engine, ItemChange};
use kelvin_engine::kiid::Kiid;
use kelvin_plugins::{FILE_NAME, Failure, Invocation, Mode, Outcome, Plugin, Registry, Runner, Runtime, Scope, Test};
use serde_json::{Map, Value, json};

use crate::strip::Camera;

const USAGE: &str = "usage: kelvin plugin <command>
  list [--project DIR]                      the installed plugins
  scaffold ID [--project DIR|--dir DIR]     a new plugin (default: the user's plugin folder)
      [--name NAME] [--description TEXT] [--python]
  test PLUGIN --board FILE                  run on a copy: errors, DRC delta, before/after PNG
      [--param NAME=VALUE]... [--select R1,C*] [--png OUT.png]
  run PLUGIN --board FILE                   run on a design and save it
      [--param NAME=VALUE]... [--select R1,C*] [--preview]
  trust DIR                                 let a Python plugin of a project run
  api                                       the TypeScript declarations of the script API
PLUGIN is a plugin folder or the id of an installed plugin.";

const RESULT_LIMIT: usize = 24_000;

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
    let mut out = Map::new();
    out.insert("ok".into(), json!(outcome.result.is_ok()));
    match &outcome.result {
        Ok(Some(value)) => {
            let text = value.to_string();
            if text.len() <= RESULT_LIMIT {
                out.insert("result".into(), value.clone());
            } else {
                let mut end = RESULT_LIMIT / 4;
                while !text.is_char_boundary(end) {
                    end -= 1;
                }
                out.insert("result_start".into(), json!(&text[..end]));
                out.insert("result_bytes".into(), json!(text.len()));
                out.insert("hint".into(), json!("the result is too large to show; filter, slice or count it in the script and return less"));
            }
        }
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

pub struct Tested {
    pub report: Value,
    pub png: Option<Vec<u8>>,
    pub passed: bool,
}

pub fn test(runner: &mut Runner, dir: &Path, board: &Path, params: &Map<String, Value>, selection: &[String]) -> Result<Tested, Failure> {
    let mut before = None;
    let run = kelvin_plugins::test(runner, dir, board, params, selection, |engine| {
        before = Camera::of(engine).and_then(|camera| camera.picture(engine).map(|picture| (camera, picture, crate::strip::boxes(engine))));
    })?;
    let Test { plugin, engine, outcome: ran, drc, erc, .. } = &run;
    let changed: Vec<Kiid> = ran.diff.added.iter().chain(&ran.diff.modified).filter_map(|change| Kiid::parse(&change.id)).collect();
    let schematic_sheet = ran.diff.added.iter().chain(&ran.diff.modified).chain(&ran.diff.removed).find_map(|change| {
        let design = engine.design();
        design.documents().into_iter().find(|doc| matches!(doc, DocId::Screen(_)) && design.name(*doc) == change.document)
    });
    let png = match (schematic_sheet, ran.result.is_ok()) {
        (_, false) => None,
        (Some(sheet), true) => crate::strip::sheet_pair(&open(board)?, engine, sheet, &changed),
        (None, true) => before.and_then(|(camera, picture, old)| camera.picture(engine).map(|after| camera.compare(picture, after, &old, &crate::strip::boxes(engine), &ran.diff))),
    };
    let new_errors = [drc, erc].into_iter().flatten().any(|delta| delta.rules.iter().any(|rule| rule.severity == "error" && rule.after > rule.before));
    let passed = ran.result.is_ok() && !new_errors;
    let mut report = outcome(ran);
    report["plugin"] = json!(format!("{} {}", plugin.manifest.id, plugin.manifest.version));
    report["passed"] = json!(passed);
    for (name, delta) in [("drc", drc), ("erc", erc)] {
        if let Some(delta) = delta {
            let rules: Vec<Value> = delta.rules.iter().map(|rule| json!(rule)).collect();
            let mut value = json!({ "new": delta.new_total, "fixed": delta.fixed_total, "rules": rules });
            if !delta.new.is_empty() {
                value["new_violations"] = json!(delta.new);
            }
            report[name] = value;
        }
    }
    Ok(Tested { report, png, passed })
}

fn open(board: &Path) -> Result<Engine, Failure> {
    Engine::open(board).map_err(|error| Failure::new("cannot open the design", board.display().to_string(), error.to_string(), ""))
}

pub fn find(argument: &str, project: Option<&Path>) -> Result<PathBuf, Failure> {
    let path = Path::new(argument);
    if path.join(FILE_NAME).is_file() {
        return Ok(path.to_path_buf());
    }
    Ok(Registry::new(project).get(argument)?.dir.clone())
}

#[derive(Default)]
struct Options {
    positional: Vec<String>,
    project: Option<PathBuf>,
    dir: Option<PathBuf>,
    board: Option<PathBuf>,
    name: Option<String>,
    description: String,
    python: bool,
    preview: bool,
    json: bool,
    png: Option<PathBuf>,
    select: Vec<String>,
    params: Map<String, Value>,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let mut value = || words.next().cloned().ok_or_else(|| format!("{word} needs a value"));
        match word.as_str() {
            "--project" => options.project = Some(PathBuf::from(value()?)),
            "--dir" => options.dir = Some(PathBuf::from(value()?)),
            "--board" => options.board = Some(PathBuf::from(value()?)),
            "--name" => options.name = Some(value()?),
            "--description" => options.description = value()?,
            "--png" => options.png = Some(PathBuf::from(value()?)),
            "--python" => options.python = true,
            "--preview" => options.preview = true,
            "--json" => options.json = true,
            "--select" => options.select = value()?.split([',', ' ']).filter(|part| !part.is_empty()).map(str::to_string).collect(),
            "--param" => {
                let text = value()?;
                let (name, value) = text.split_once('=').ok_or_else(|| format!("--param needs NAME=VALUE, found {text:?}"))?;
                options.params.insert(name.to_string(), json!(value));
            }
            flag if flag.starts_with('-') => return Err(format!("unknown option {flag}")),
            _ => options.positional.push(word.clone()),
        }
    }
    Ok(options)
}

fn text(value: &Value) -> String {
    serde_json::to_string_pretty(value).expect("a JSON value serializes") + "\n"
}

struct Ran {
    stdout: String,
    code: i32,
}

fn ok(stdout: String) -> Result<Ran, String> {
    Ok(Ran { stdout, code: 0 })
}

fn command(args: &[String]) -> Result<Ran, String> {
    let Some((name, rest)) = args.split_first() else { return Err(USAGE.to_string()) };
    let options = parse(rest).map_err(|message| format!("{message}\n{USAGE}"))?;
    let argument = || options.positional.first().cloned().ok_or_else(|| format!("{name} needs a plugin\n{USAGE}"));
    let board = || options.board.clone().ok_or_else(|| format!("{name} needs --board FILE\n{USAGE}"));
    let said = |failure: Failure| failure.to_string();
    match name.as_str() {
        "list" => {
            let project = options.project.clone().or_else(|| std::env::current_dir().ok());
            ok(text(&listing(&Registry::new(project.as_deref()))))
        }
        "api" => ok(kelvin_plugins::reference::TYPES.to_string()),
        "scaffold" => {
            let root = options.dir.clone().unwrap_or_else(|| options.project.as_deref().map_or_else(kelvin_plugins::user_plugins, kelvin_plugins::project_plugins));
            let runtime = if options.python { Runtime::Python } else { Runtime::Js };
            let made = kelvin_plugins::scaffold(&root, &argument()?, options.name.as_deref(), &options.description, runtime).map_err(said)?;
            ok(format!("created {}\nfiles: {}\nnext: kelvin plugin test {} --board <board.kicad_pcb> --param refs=R*\n", made.dir.display(), made.files.join(", "), made.dir.display()))
        }
        "trust" => {
            let dir = PathBuf::from(argument()?);
            let plugin = Plugin::load(&dir, Scope::Project).map_err(said)?;
            kelvin_plugins::trust(&dir).map_err(said)?;
            ok(format!("trusted {} at {}\n", plugin.manifest.id, dir.display()))
        }
        "test" => {
            let board = board()?;
            let dir = find(&argument()?, options.project.as_deref().or_else(|| board.parent())).map_err(said)?;
            let mut tested = test(&mut Runner::default(), &dir, &board, &options.params, &options.select).map_err(said)?;
            if let Some(png) = &tested.png {
                let id = tested.report["plugin"].as_str().unwrap_or("plugin").split(' ').next().unwrap_or("plugin").to_string();
                let path = options.png.clone().unwrap_or_else(|| std::env::temp_dir().join(format!("kelvin-plugin-{id}.png")));
                std::fs::write(&path, png).map_err(|error| format!("{}: {error}", path.display()))?;
                tested.report["strip"] = json!(path.display().to_string());
            }
            Ok(Ran { stdout: text(&tested.report), code: i32::from(!tested.passed) })
        }
        "run" => {
            let board = board()?;
            let dir = find(&argument()?, options.project.as_deref().or_else(|| board.parent())).map_err(said)?;
            let installed = Registry::new(options.project.as_deref().or_else(|| board.parent()));
            let scope = installed.plugins().iter().find(|plugin| plugin.dir == dir).map_or(Scope::Project, |plugin| plugin.scope);
            let plugin = Plugin::load(&dir, scope).map_err(said)?;
            let mut engine = open(&board).map_err(said)?;
            let mode = if options.preview { Mode::Preview } else { Mode::Apply };
            let invocation = Invocation { params: &options.params, selection: &options.select, callable: Vec::new(), mode, limits: None };
            let ran = Runner::default().run(&mut engine, &plugin, invocation).map_err(said)?;
            let mut report = outcome(&ran);
            if ran.result.is_ok() && !options.preview && !ran.diff.is_empty() {
                let written = engine.save().map_err(|error| error.to_string())?;
                report["saved"] = json!(written.iter().map(|path| path.display().to_string()).collect::<Vec<_>>());
            }
            Ok(Ran { stdout: text(&report), code: i32::from(ran.result.is_err()) })
        }
        _ => Err(format!("unknown command {name}\n{USAGE}")),
    }
}

pub fn run(args: &[String]) -> kelvin_cli::cli::Outcome {
    match command(args) {
        Ok(ran) => kelvin_cli::cli::Outcome { code: ran.code, stdout: ran.stdout, ..Default::default() },
        Err(message) => kelvin_cli::cli::Outcome { code: 2, stderr: format!("{message}\n"), ..Default::default() },
    }
}
