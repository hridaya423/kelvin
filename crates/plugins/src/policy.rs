use std::path::{Component, Path};

use kelvin_engine::core::{ArgDef, COMMANDS, Diff, Effect, Engine, FileArg, QUERIES, ReadScope, VCS_COMMANDS, VCS_QUERIES};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::Failure;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Permission {
    #[serde(rename = "board.read")]
    BoardRead,
    #[serde(rename = "board.write")]
    BoardWrite,
    #[serde(rename = "schematic.read")]
    SchematicRead,
    #[serde(rename = "schematic.write")]
    SchematicWrite,
    #[serde(rename = "project.write")]
    ProjectWrite,
    #[serde(rename = "files.read")]
    FilesRead,
    #[serde(rename = "files.write")]
    FilesWrite,
    #[serde(rename = "network")]
    Network,
    #[serde(rename = "programs.open")]
    ProgramsOpen,
}

impl Permission {
    pub fn name(self) -> &'static str {
        match self {
            Permission::BoardRead => "board.read",
            Permission::BoardWrite => "board.write",
            Permission::SchematicRead => "schematic.read",
            Permission::SchematicWrite => "schematic.write",
            Permission::ProjectWrite => "project.write",
            Permission::FilesRead => "files.read",
            Permission::FilesWrite => "files.write",
            Permission::Network => "network",
            Permission::ProgramsOpen => "programs.open",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permissions(Vec<Permission>);

impl Permissions {
    pub fn all() -> Permissions {
        use Permission::{BoardRead, BoardWrite, FilesRead, FilesWrite, Network, ProgramsOpen, ProjectWrite, SchematicRead, SchematicWrite};
        Permissions(vec![BoardRead, BoardWrite, SchematicRead, SchematicWrite, ProjectWrite, FilesRead, FilesWrite, Network, ProgramsOpen])
    }

    pub fn of(list: &[Permission]) -> Permissions {
        Permissions(list.to_vec())
    }

    pub fn within(&self, outer: &Permissions) -> Permissions {
        Permissions(self.0.iter().copied().filter(|permission| outer.has(*permission)).collect())
    }

    pub fn has(&self, wanted: Permission) -> bool {
        use Permission::{BoardRead, BoardWrite, SchematicRead, SchematicWrite};
        self.0.contains(&wanted)
            || match wanted {
                BoardRead => self.0.contains(&BoardWrite),
                SchematicRead => self.0.contains(&SchematicWrite),
                _ => false,
            }
    }

    pub fn require(&self, wanted: Permission, target: &str) -> Result<(), Failure> {
        if self.has(wanted) { Ok(()) } else { Err(denied(target, wanted)) }
    }

    pub fn require_any_read(&self, target: &str) -> Result<(), Failure> {
        if self.has(Permission::SchematicRead) { Ok(()) } else { self.require(Permission::BoardRead, target) }
    }

    pub fn require_writes(&self, engine: &Engine, target: &str, diff: &Diff) -> Result<(), Failure> {
        let design = engine.design();
        let documents = design.documents();
        for change in diff.added.iter().chain(&diff.modified).chain(&diff.removed) {
            let doc = documents.iter().find(|doc| design.name(**doc) == change.document);
            let needed = match doc {
                Some(kelvin_engine::core::DocId::Board) if change.kind != "settings" => Permission::BoardWrite,
                Some(kelvin_engine::core::DocId::Screen(_)) if change.kind != "settings" => Permission::SchematicWrite,
                _ => Permission::ProjectWrite,
            };
            if !self.has(needed) {
                return Err(denied(target, needed));
            }
        }
        Ok(())
    }
}

fn denied(target: &str, needed: Permission) -> Failure {
    Failure::new(
        "permission denied",
        target,
        format!("the plugin does not have the permission {:?}", needed.name()),
        format!("add {:?} to permissions in kelvin-plugin.toml", needed.name()),
    )
}

fn given<'a>(args: &'a Value, def: &ArgDef) -> Option<&'a Value> {
    args.get(def.name).filter(|value| match value {
        Value::Null => false,
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        _ => true,
    })
}

fn named(op: &Operation, args: &Value, role: FileArg) -> Option<&'static str> {
    op.args.iter().find(|def| def.file == Some(role) && given(args, def).is_some()).map(|def| def.name)
}

pub fn read_argument(op: &Operation, args: &Value) -> Option<&'static str> {
    named(op, args, FileArg::Reads)
}

pub fn wire_file_argument(op: &Operation, args: &Value) -> Option<&'static str> {
    named(op, args, FileArg::Path).or_else(|| read_argument(op, args))
}

pub(crate) fn worksheet_outside(op: &Operation, args: &Value) -> Option<&'static str> {
    let leaves = |name: &str| {
        if name.starts_with("kicad-embed://") {
            return false;
        }
        let relative = name.strip_prefix("${KIPRJMOD}/").unwrap_or(name);
        let inside = |part: Component| matches!(part, Component::Normal(_) | Component::CurDir);
        relative.contains(['$', '%', ':']) || relative.starts_with('\\') || relative.split(['/', '\\']).any(|part| part == "..") || !Path::new(relative).components().all(inside)
    };
    let worksheet = |def: &&ArgDef| def.file == Some(FileArg::Worksheet) && given(args, def).and_then(Value::as_str).is_some_and(leaves);
    op.args.iter().find(worksheet).map(|def| def.name)
}

pub fn file_arguments<'a>(command: &str, args: &'a Value) -> Vec<(&'static str, &'a Value)> {
    let Some(op) = operation(command) else { return Vec::new() };
    op.args.iter().filter(|def| def.file.is_some()).filter_map(|def| given(args, def).map(|value| (def.name, value))).collect()
}

pub fn refusal(effects: &[Effect], args: &[ArgDef]) -> Option<&'static str> {
    if effects.contains(&Effect::RunsSimulator) {
        return Some("it starts the simulator, a separate program");
    }
    if effects.contains(&Effect::RunsGit) {
        return Some("it runs Git on the project folder");
    }
    if effects.contains(&Effect::DownloadsPart) {
        return Some("it downloads a part from the network; use kelvin.parts.import");
    }
    if args.iter().any(|def| matches!(def.file, Some(FileArg::Path | FileArg::TextPath))) {
        return Some("it reads or writes a file, and scripts have no file system");
    }
    None
}

pub struct Operation {
    pub name: &'static str,
    pub command: bool,
    pub title: &'static str,
    pub description: &'static str,
    pub args: &'static [ArgDef],
    pub effects: &'static [Effect],
    pub scope: ReadScope,
}

impl Operation {
    pub fn refusal(&self) -> Option<&'static str> {
        refusal(self.effects, self.args)
    }

    pub fn also_reads(&self) -> Option<Permission> {
        (self.scope == ReadScope::Both).then_some(Permission::SchematicRead)
    }

    pub fn reads(&self) -> Option<Permission> {
        if self.effects.contains(&Effect::SearchesParts) {
            return Some(Permission::Network);
        }
        match self.scope {
            ReadScope::Board | ReadScope::Both => Some(Permission::BoardRead),
            ReadScope::Schematic => Some(Permission::SchematicRead),
            ReadScope::Any => None,
        }
    }
}

pub fn operations() -> impl Iterator<Item = Operation> {
    let commands = COMMANDS.iter().map(|def| Operation { name: def.name, command: true, title: def.title, description: def.description, args: def.args, effects: def.effects, scope: ReadScope::Any });
    let queries = QUERIES.iter().chain(VCS_QUERIES).map(|def| Operation { name: def.name, command: false, title: def.title, description: def.description, args: def.args, effects: def.effects, scope: def.scope });
    let vcs = VCS_COMMANDS.iter().map(|def| Operation { name: def.name, command: true, title: def.title, description: def.description, args: def.args, effects: &[Effect::RunsGit], scope: ReadScope::Any });
    commands.chain(queries).chain(vcs)
}

pub fn operation(name: &str) -> Option<Operation> {
    operations().find(|op| op.name == name)
}

pub fn similar(name: &str, limit: usize) -> Vec<&'static str> {
    let words: Vec<String> = name.split(['.', '_', ' ']).filter(|word| word.len() > 1).map(str::to_lowercase).collect();
    let mut scored: Vec<(usize, &'static str)> = operations()
        .filter(|op| op.refusal().is_none())
        .filter_map(|op| {
            let own = op.name.to_lowercase();
            let score = words.iter().filter(|word| own.contains(word.as_str())).map(|word| word.len()).sum::<usize>();
            (score > 2).then_some((score, op.name))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.len().cmp(&b.1.len())).then(a.1.cmp(b.1)));
    scored.into_iter().take(limit).map(|(_, name)| name).collect()
}
