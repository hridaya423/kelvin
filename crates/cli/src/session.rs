use std::path::Path;

use kelvin_engine::core::{COMMANDS, Call, Engine, QUERIES, VCS_COMMANDS, VCS_QUERIES, args, vcs_command as run_vcs_command};
use serde_json::{Value, json};

use crate::mcp::{self, Tool, ToolOutput};

/// The state behind `kelvin mcp`: at most one open project.
#[derive(Default)]
pub struct Session {
    engine: Option<Engine>,
}

/// Serves the engine over MCP on standard input and output. Opens `project` first when it is given.
pub fn serve(project: Option<&str>) -> i32 {
    let mut session = Session::default();
    if let Some(project) = project {
        match Engine::open(Path::new(project)) {
            Ok(engine) => session.engine = Some(engine),
            Err(error) => {
                eprintln!("{error}");
                return 1;
            }
        }
    }
    let stdin = std::io::stdin();
    match mcp::serve(&mut session, &tools(), stdin.lock(), std::io::stdout().lock()) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

/// MCP tool names allow no `.`, so `item.move` is the tool `item_move`.
fn tool_name(name: &str) -> String {
    name.replace('.', "_")
}

pub fn tools() -> Vec<Tool<Session>> {
    let no_args = || args::schema(&[]);
    let calls_schema = json!({
        "type": "object",
        "properties": {
            "calls": {
                "type": "array",
                "minItems": 1,
                "description": "The calls in order. Each call's args follow the schema of the tool of the same name.",
                "items": {
                    "type": "object",
                    "properties": {
                        "command": { "type": "string", "enum": COMMANDS.iter().map(|def| def.name).collect::<Vec<_>>() },
                        "args": { "type": "object" },
                    },
                    "required": ["command"],
                    "additionalProperties": false,
                },
            },
        },
        "required": ["calls"],
        "additionalProperties": false,
    });
    let tool = |name: &str, description: &str, input_schema: Value, call| Tool {
        name: name.to_string(),
        description: description.to_string(),
        input_schema,
        call,
    };
    let mut tools = vec![
        tool(
            "open",
            "Opens a KiCad project (.kicad_pro), schematic (.kicad_sch), or board (.kicad_pcb) and returns its summary. A project holds its schematic and its board. A project that is open closes without a save.",
            json!({
                "type": "object",
                "properties": { "path": { "type": "string", "description": "The path of the .kicad_pro, .kicad_sch, or .kicad_pcb file." } },
                "required": ["path"],
                "additionalProperties": false,
            }),
            open,
        ),
        tool(
            "save",
            "Writes each document that a change touched since the last save, as KiCad writes it, and returns the documents written.",
            no_args(),
            save,
        ),
        tool("undo", "Undoes the last change and returns its revision and diff.", no_args(), undo),
        tool("redo", "Redoes the last undone change and returns its revision and diff.", no_args(), redo),
        tool(
            "apply_batch",
            "Runs commands as one change and one undo step, and returns the revision and the diff. If a call fails, nothing changes and the error names the call. The command names have a dot where the tool names have an underscore.",
            calls_schema.clone(),
            apply_batch,
        ),
        tool(
            "preview_batch",
            "Returns the diff that apply_batch would return for the same calls, and changes nothing.",
            calls_schema,
            preview_batch,
        ),
    ];
    tools.extend(QUERIES.iter().chain(VCS_QUERIES).map(|def| tool(&tool_name(def.name), def.description, args::schema(def.args), query)));
    tools.extend(VCS_COMMANDS.iter().map(|def| tool(&tool_name(def.name), def.description, args::schema(def.args), vcs_command)));
    tools.extend(COMMANDS.iter().map(|def| tool(&tool_name(def.name), def.description, args::schema(def.args), command)));
    tools
}

fn engine(session: &mut Session) -> Result<&mut Engine, String> {
    session.engine.as_mut().ok_or_else(|| "no project is open; call open first".to_string())
}

fn output<T: serde::Serialize>(value: T) -> Result<ToolOutput, String> {
    Ok(ToolOutput::json(serde_json::to_value(value).expect("engine results serialize")))
}

fn open(session: &mut Session, _: &str, args: Value) -> Result<ToolOutput, String> {
    let path = args["path"].as_str().ok_or("argument `path`: expected a string")?;
    let engine = Engine::open(Path::new(path)).map_err(|error| error.to_string())?;
    let summary = engine.query("summary", &json!({})).map_err(|error| error.to_string())?;
    session.engine = Some(engine);
    output(summary)
}

fn save(session: &mut Session, _: &str, _: Value) -> Result<ToolOutput, String> {
    let engine = engine(session)?;
    let written = engine.save().map_err(|error| error.to_string())?;
    let dir = engine.design().dir.clone();
    let names: Vec<String> =
        written.iter().map(|path| path.strip_prefix(&dir).unwrap_or(path).to_string_lossy().replace('\\', "/")).collect();
    output(json!({ "written": names }))
}

fn undo(session: &mut Session, _: &str, _: Value) -> Result<ToolOutput, String> {
    output(engine(session)?.undo().ok_or("there is nothing to undo")?)
}

fn redo(session: &mut Session, _: &str, _: Value) -> Result<ToolOutput, String> {
    output(engine(session)?.redo().ok_or("there is nothing to redo")?)
}

fn calls(args: Value) -> Result<Vec<Call>, String> {
    serde_json::from_value(args["calls"].clone()).map_err(|error| format!("argument `calls`: {error}"))
}

fn apply_batch(session: &mut Session, _: &str, args: Value) -> Result<ToolOutput, String> {
    let calls = calls(args)?;
    output(engine(session)?.apply_batch(&calls).map_err(|error| error.to_string())?)
}

fn preview_batch(session: &mut Session, _: &str, args: Value) -> Result<ToolOutput, String> {
    let calls = calls(args)?;
    output(json!({ "diff": engine(session)?.preview_batch(&calls).map_err(|error| error.to_string())? }))
}

fn query(session: &mut Session, tool: &str, args: Value) -> Result<ToolOutput, String> {
    let def = QUERIES.iter().chain(VCS_QUERIES).find(|def| tool_name(def.name) == tool).expect("query tools come from QUERIES");
    output(engine(session)?.query(def.name, &args).map_err(|error| error.to_string())?)
}

fn command(session: &mut Session, tool: &str, args: Value) -> Result<ToolOutput, String> {
    let def = COMMANDS.iter().find(|def| tool_name(def.name) == tool).expect("command tools come from COMMANDS");
    let call = Call { command: def.name.to_string(), args };
    output(engine(session)?.apply_batch(&[call]).map_err(|error| error.error.to_string())?)
}

fn vcs_command(session: &mut Session, tool: &str, args: Value) -> Result<ToolOutput, String> {
    let def = VCS_COMMANDS.iter().find(|def| tool_name(def.name) == tool).expect("Git command tools come from VCS_COMMANDS");
    output(run_vcs_command(session.engine.as_ref(), def.name, &args).map_err(|error| error.to_string())?)
}
