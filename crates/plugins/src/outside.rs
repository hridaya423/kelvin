use std::path::{Path, PathBuf};

use kelvin_engine::core::{Call, Engine};
use serde_json::Value;

use crate::error::Failure;
use crate::outputs;
use crate::policy;

#[derive(Clone, Copy)]
enum Effect {
    File(&'static str, &'static str),
    Pictures,
    Download,
}

const COMMANDS: [(&str, Effect); 6] = [
    ("table.export_csv", Effect::File(".csv", "csv")),
    ("board.export_table_csv", Effect::File(".csv", "csv")),
    ("lib_symbol.export", Effect::File("", "kicad_sym")),
    ("sheet.save_copy", Effect::File(".kicad_sch", "kicad_sch")),
    ("lib_symbol.export_svg", Effect::Pictures),
    ("part.import", Effect::Download),
];

const PARTS_PLACES: [&str; 5] = ["libs/kelvin-parts.kicad_sym", "libs/kelvin-parts.pretty", "libs/kelvin-parts.3dshapes", "sym-lib-table", "fp-lib-table"];

fn effect(command: &str) -> Option<Effect> {
    COMMANDS.iter().find(|(name, _)| *name == command).map(|(_, effect)| *effect)
}

pub(crate) fn downloads(command: &str) -> bool {
    matches!(effect(command), Some(Effect::Download))
}

pub fn runs_alone(calls: &[Call]) -> bool {
    matches!(calls, [call] if effect(&call.command).is_some())
}

pub fn barred_query(name: &str, args: &Value) -> Option<Failure> {
    let refused = |cause: String, hint: &str| Some(Failure::new("not allowed for an attached agent", name, cause, hint));
    if name.starts_with("sim.") {
        return refused("the simulator runs commands and loads libraries on the user's computer".to_string(), "ask the user to run the simulation in Kelvin");
    }
    if name == "board.export_vrml" && args["copy_models"] == Value::Bool(true) {
        return refused("copy_models writes model files".to_string(), "leave copy_models out; the reply holds the VRML text");
    }
    let arg = policy::operation(name).and_then(|op| policy::wire_file_argument(&op, args))?;
    refused(format!("`{arg}` names a file, and an attached agent reads no files through a query"), "pass the text itself where the query takes it")
}

pub fn staged_inside(engine: &Engine, op: &str, targets: &[PathBuf]) -> Result<(), Failure> {
    targets.iter().try_for_each(|target| outputs::staged(engine, op, target))
}

pub fn refused_in_preview(calls: &[Call]) -> Result<(), Failure> {
    match calls.iter().find(|call| effect(&call.command).is_some()) {
        Some(call) => Err(Failure::new(
            "it cannot be previewed",
            &*call.command,
            "it writes a file or uses the network, which a preview must not do",
            "send it as the only call, without preview",
        )),
        None => Ok(()),
    }
}

pub fn admit(engine: &Engine, calls: &mut [Call]) -> Result<(), Failure> {
    let Some((call, effect)) = calls.iter_mut().find_map(|call| effect(&call.command).map(|effect| (call.clone(), effect))) else { return Ok(()) };
    let op = call.command.as_str();
    if calls.len() > 1 {
        return Err(Failure::new("run it on its own", op, "it writes a file or uses the network, which the review of a batch cannot take back", "send it as the only call"));
    }
    let args = &mut calls[0].args;
    let text = |args: &Value, key: &str| args[key].as_str().unwrap_or_default().to_string();
    match effect {
        Effect::Download => {
            let root = outputs::project_dir(engine, op)?;
            PARTS_PLACES.iter().try_for_each(|place| outputs::confined(engine, op, &root.join(place)))
        }
        Effect::File(suffix, writes) => {
            let mut named = text(args, "path");
            if named.is_empty() {
                return Ok(());
            }
            if !named.to_lowercase().ends_with(suffix) {
                if suffix == ".kicad_sch" && named.ends_with('.') {
                    named.pop();
                }
                named.push_str(suffix);
            }
            let relative = in_project(engine, op, &named)?;
            args["path"] = Value::String(outputs::target(engine, op, &relative, writes)?.display().to_string());
            Ok(())
        }
        Effect::Pictures => {
            let (file, folder) = (text(args, "file"), text(args, "directory"));
            if !file.is_empty() {
                let relative = in_project(engine, op, &file)?;
                args["file"] = Value::String(outputs::target(engine, op, &relative, "svg")?.display().to_string());
            } else if !folder.is_empty() {
                let relative = in_project(engine, op, &folder)?;
                let full = outputs::inside(engine, op, &relative)?;
                for entry in std::fs::read_dir(&full).into_iter().flatten().flatten() {
                    if entry.path().is_symlink() {
                        outputs::confined(engine, op, &entry.path())?;
                        outputs::replaceable(engine, op, &entry.path(), "svg")?;
                    }
                }
                args["directory"] = Value::String(full.display().to_string());
            }
            Ok(())
        }
    }
}

fn in_project(engine: &Engine, op: &str, named: &str) -> Result<String, Failure> {
    let root = outputs::project_dir(engine, op)?;
    let path = Path::new(named);
    if !path.is_absolute() {
        return Ok(named.to_string());
    }
    let canonical = std::fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
    let relative = [&root, &canonical].into_iter().find_map(|root| path.strip_prefix(root).ok().map(PathBuf::from));
    match relative {
        Some(relative) if relative.as_os_str().is_empty() => Ok(".".to_string()),
        Some(relative) => Ok(relative.display().to_string()),
        None => Err(Failure::new("bad output path", op, format!("{named:?} does not stay inside the project folder"), "name a path inside the project folder")),
    }
}
