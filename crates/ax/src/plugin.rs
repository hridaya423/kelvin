use std::path::{Path, PathBuf};

use kelvin_engine::core::{DocId, Engine};
use kelvin_engine::kiid::Kiid;
use kelvin_plugins::{FILE_NAME, Failure, Invocation, Mode, Plugin, Registry, Runner, Runtime, Scope, Test, listing, outcome, scope_of};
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
  preview PLUGIN --board FILE               the live preview of a plugin that has one, drawn over the board
      [--param NAME=VALUE]... [--png OUT.png]
  trust DIR                                 let a Python plugin of a project run
  api                                       the TypeScript declarations of the script API
PLUGIN is a plugin folder or the id of an installed or built-in plugin.";

pub struct Tested {
    pub report: Value,
    pub png: Option<Vec<u8>>,
    pub passed: bool,
}

pub fn test(runner: &mut Runner, plugin: &Plugin, board: &Path, params: &Map<String, Value>, selection: &[String]) -> Result<Tested, Failure> {
    let mut before = None;
    let mut previewed = None;
    let run = kelvin_plugins::test(runner, plugin, board, params, selection, |engine| {
        before = Camera::of(engine).and_then(|camera| camera.picture(engine).map(|picture| (camera, picture, crate::strip::boxes(engine))));
    })?;
    if plugin.preview.is_some() {
        let mut engine = open(board)?;
        let shown = runner.preview(&mut engine, plugin, params, selection)?;
        previewed = Some((crate::strip::preview(&engine, &shown), shown));
    }
    let Test { plugin, engine, outcome: ran, drc, erc, .. } = &run;
    let changed: Vec<Kiid> = ran.diff.added.iter().chain(&ran.diff.modified).filter_map(|change| Kiid::parse(&change.id)).collect();
    let schematic_sheet = ran.diff.added.iter().chain(&ran.diff.modified).chain(&ran.diff.removed).find_map(|change| {
        let design = engine.design();
        design.documents().into_iter().find(|doc| matches!(doc, DocId::Screen(_)) && design.name(*doc) == change.document)
    });
    let pair = match (schematic_sheet, ran.result.is_ok() && !ran.diff.is_empty()) {
        (_, false) => None,
        (Some(sheet), true) => crate::strip::sheet_pair(&open(board)?, engine, sheet, &changed),
        (None, true) => before.as_ref().and_then(|(camera, picture, old)| camera.picture(engine).map(|after| camera.compare(picture.clone(), after, old, &crate::strip::boxes(engine), &ran.diff))),
    };
    let overlay = previewed.as_ref().and_then(|(png, _)| png.clone());
    let png = crate::strip::compose(
        pair,
        &[("Preview, before the run", overlay), ("What the run produced", ran.outputs.picture.clone())],
    )?;
    let new_errors = [drc, erc].into_iter().flatten().any(|delta| delta.rules.iter().any(|rule| rule.severity == "error" && rule.after > rule.before));
    let passed = ran.result.is_ok();
    let mut report = outcome(ran);
    report["plugin"] = json!(format!("{} {}", plugin.manifest.id, plugin.manifest.version));
    report["passed"] = json!(passed);
    if passed && new_errors {
        report["note"] = json!("the plugin ran; the change adds DRC or ERC errors, listed below");
    }
    if let Some((_, shown)) = &previewed {
        report["preview"] = json!({ "shapes": shown.shapes.len(), "facts": shown.facts, "problems": shown.problems });
    }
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

pub fn find(argument: &str, project: Option<&Path>) -> Result<Plugin, Failure> {
    let path = Path::new(argument);
    if path.join(FILE_NAME).is_file() {
        return Plugin::load(path, scope_of(path));
    }
    Ok(Registry::new(project).get(argument)?.clone())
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
            let plugin = find(&argument()?, options.project.as_deref().or_else(|| board.parent())).map_err(said)?;
            let mut tested = test(&mut Runner::default(), &plugin, &board, &options.params, &options.select).map_err(said)?;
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
            let plugin = find(&argument()?, options.project.as_deref().or_else(|| board.parent())).map_err(said)?;
            let mut engine = open(&board).map_err(said)?;
            let mode = if options.preview { Mode::Preview } else { Mode::Apply };
            let invocation = Invocation { params: &options.params, selection: &options.select, callable: Vec::new(), mode, limits: None, external: true };
            let ran = Runner::default().run(&mut engine, &plugin, invocation).map_err(said)?;
            let mut report = outcome(&ran);
            if ran.result.is_ok() && !options.preview && !ran.diff.is_empty() {
                let written = engine.save().map_err(|error| error.to_string())?;
                report["saved"] = json!(written.iter().map(|path| path.display().to_string()).collect::<Vec<_>>());
                if !engine.kept_sheets().is_empty() {
                    report["not_written"] = json!(engine.kept_sheets());
                }
            }
            Ok(Ran { stdout: text(&report), code: i32::from(ran.result.is_err()) })
        }
        "preview" => {
            let board = board()?;
            let plugin = find(&argument()?, options.project.as_deref().or_else(|| board.parent())).map_err(said)?;
            let mut engine = open(&board).map_err(said)?;
            let shown = Runner::default().preview(&mut engine, &plugin, &options.params, &options.select).map_err(said)?;
            let mut report = json!({ "shapes": shown.shapes.len(), "facts": shown.facts, "problems": shown.problems });
            if let Some(png) = crate::strip::preview(&engine, &shown) {
                let path = options.png.clone().unwrap_or_else(|| std::env::temp_dir().join(format!("kelvin-plugin-{}-preview.png", plugin.manifest.id)));
                std::fs::write(&path, png).map_err(|error| format!("{}: {error}", path.display()))?;
                report["picture"] = json!(path.display().to_string());
            }
            ok(text(&report))
        }
        _ => Err(format!("unknown command {name}\n{USAGE}")),
    }
}

pub fn run(args: &[String]) -> crate::cli::Outcome {
    match command(args) {
        Ok(ran) => crate::cli::Outcome { code: ran.code, stdout: ran.stdout, ..Default::default() },
        Err(message) => crate::cli::Outcome { code: 2, stderr: format!("{message}\n"), ..Default::default() },
    }
}
