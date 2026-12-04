use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::Path;

use kelvin_engine::core::{COMMANDS, CREATE_PROJECT_CALL, Call, Engine, PROJECT_OPS, QUERIES, ROUTE_STEPS, VCS_COMMANDS, VCS_QUERIES, args, project_op, vcs_command as run_vcs_command};
use serde_json::{Value, json};

use crate::mcp::{self, Tool, ToolOutput};
use crate::render;

#[derive(Default)]
pub struct Session {
    engine: Option<Engine>,
}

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

const ATTACH_PORT: u16 = 47913;

pub struct Remote {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
}

pub fn attach(port: Option<&str>) -> i32 {
    let port = port
        .map(str::to_string)
        .or_else(|| std::env::var("KELVIN_ATTACH_PORT").ok())
        .map_or(Ok(ATTACH_PORT), |p| p.parse::<u16>())
        .unwrap_or(ATTACH_PORT);
    let stream = match TcpStream::connect(("127.0.0.1", port)) {
        Ok(stream) => stream,
        Err(error) => {
            eprintln!("no Kelvin app accepts agents on port {port} ({error}); start kelvin-app with a project first");
            return 1;
        }
    };
    let name = std::env::var("KELVIN_AGENT_NAME").unwrap_or_else(|_| "Agent".to_string());
    let mut remote = match stream.try_clone() {
        Ok(writer) => Remote { reader: BufReader::new(stream), writer },
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    if let Err(error) = writeln!(remote.writer, "{}", json!({ "hello": name })) {
        eprintln!("{error}");
        return 1;
    }
    let edits: Vec<String> = COMMANDS.iter().map(|def| tool_name(def.name)).chain(["apply_batch".to_string()]).collect();
    let tools: Vec<Tool<Remote>> = tools()
        .into_iter()
        .filter(|tool| tool.name != "open" && tool.name != "render" && !PROJECT_OPS.iter().any(|def| tool_name(def.name) == tool.name))
        .map(|tool| {
            let review = if edits.contains(&tool.name) { " In an attached session the change is a proposal: the call returns when the user accepts or rejects it." } else { "" };
            Tool { description: format!("{}{review}", tool.description), name: tool.name, input_schema: tool.input_schema, call: forward }
        })
        .collect();
    let stdin = std::io::stdin();
    match mcp::serve(&mut remote, &tools, stdin.lock(), std::io::stdout().lock()) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

fn forward(remote: &mut Remote, tool: &str, args: Value) -> Result<ToolOutput, String> {
    writeln!(remote.writer, "{}", json!({ "tool": tool, "args": args })).map_err(|error| error.to_string())?;
    let mut line = String::new();
    if remote.reader.read_line(&mut line).map_err(|error| error.to_string())? == 0 {
        return Err("the app closed the session".to_string());
    }
    let reply: Value = serde_json::from_str(&line).map_err(|error| error.to_string())?;
    match reply.get("error") {
        Some(message) => Err(message.as_str().unwrap_or("the app refused the call").to_string()),
        None => Ok(ToolOutput::json(reply["ok"].clone())),
    }
}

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
            "Writes each document that a change touched since the last save, as KiCad writes it, and returns the documents written. A schematic opened without a project file loses its bus aliases on the save, as in KiCad; the reply's `warnings` names them and the call that keeps them.",
            no_args(),
            save,
        ),
        tool(
            CREATE_PROJECT_CALL,
            "Creates <name>.kicad_pro and <name>.kicad_prl beside a schematic that was opened without a project file, as KiCad's Save As with \"Create a new project for this schematic\" writes them, holding the schematic's bus aliases, so that the next save keeps them. Refuses when a project is open or the project file exists. Returns the files written.",
            no_args(),
            create_project,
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
    tools.push(tool("render", render::DESCRIPTION, render::schema(), render));
    tools.extend(QUERIES.iter().chain(VCS_QUERIES).map(|def| tool(&tool_name(def.name), def.description, args::schema(def.args), query)));
    tools.extend(VCS_COMMANDS.iter().map(|def| tool(&tool_name(def.name), def.description, args::schema(def.args), vcs_command)));
    tools.extend(COMMANDS.iter().map(|def| tool(&tool_name(def.name), def.description, args::schema(def.args), command)));
    tools.extend(PROJECT_OPS.iter().map(|def| tool(&tool_name(def.name), def.description, args::schema(def.args), project)));
    tools.extend(ROUTE_STEPS.iter().map(|def| tool(&tool_name(def.name), def.description, args::schema(def.args), route_step)));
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

fn written_names(engine: &Engine, written: &[std::path::PathBuf]) -> Vec<String> {
    let dir = &engine.design().dir;
    written.iter().map(|path| path.strip_prefix(dir).unwrap_or(path).to_string_lossy().replace('\\', "/")).collect()
}

fn save(session: &mut Session, _: &str, _: Value) -> Result<ToolOutput, String> {
    let engine = engine(session)?;
    let warning = engine.save_warning();
    let written = engine.save().map_err(|error| error.to_string())?;
    let mut reply = json!({ "written": written_names(engine, &written) });
    if let Some(warning) = warning {
        reply["warnings"] = json!([warning]);
    }
    output(reply)
}

fn create_project(session: &mut Session, _: &str, _: Value) -> Result<ToolOutput, String> {
    let engine = engine(session)?;
    let written = engine.create_schematic_project().map_err(|error| error.to_string())?;
    output(json!({ "written": written_names(engine, &written) }))
}

fn render(session: &mut Session, _: &str, args: Value) -> Result<ToolOutput, String> {
    render::render(engine(session)?, &args)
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

fn project(_: &mut Session, tool: &str, args: Value) -> Result<ToolOutput, String> {
    let def = PROJECT_OPS.iter().find(|def| tool_name(def.name) == tool).expect("project tools come from PROJECT_OPS");
    output(project_op(def.name, &args).map_err(|error| error.to_string())?)
}

fn route_step(session: &mut Session, tool: &str, args: Value) -> Result<ToolOutput, String> {
    let def = ROUTE_STEPS.iter().find(|def| tool_name(def.name) == tool).expect("route step tools come from ROUTE_STEPS");
    output(engine(session)?.route_step(def.name, &args).map_err(|error| error.to_string())?)
}
