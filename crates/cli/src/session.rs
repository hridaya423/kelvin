use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};

use kelvin_ax::attach::{DEFAULT_PORT, MAX_LINE_BYTES, TOKEN_VAR, token_file, tool_name};
use kelvin_ax::ax::{self, SCRIPTED, Syntax, TOOLS, Views};
use kelvin_ax::codemode;
use kelvin_engine::ax::Doc;
use kelvin_engine::core::{COMMANDS, Call, Engine, PROJECT_OPS, QUERIES, ROUTE_STEPS, VCS_COMMANDS, VCS_QUERIES, args, project_op, vcs_command as run_vcs_command};
use serde_json::{Value, json};

use crate::plugin_tools;
use crate::mcp::{self, Tool, ToolOutput};
use crate::render;

pub struct Session {
    pub(crate) engine: Option<Engine>,
    pub(crate) views: Views,
    docs: Vec<Doc>,
    pub(crate) plugins: kelvin_ax::codemode::Plugins,
    pub(crate) opened: Option<PathBuf>,
}

pub struct Extension {
    pub tools: fn() -> Vec<Tool<Session>>,
}

pub const EXTENSIONS: &[Extension] = &[Extension { tools: plugin_tools::tools }];

impl Session {
    pub(crate) fn new(engine: Option<Engine>) -> Session {
        Session { engine, views: Views::default(), docs: kelvin_ax::codemode::docs(), plugins: Default::default(), opened: None }
    }

    fn adopt(&mut self, engine: Engine, path: Option<PathBuf>) {
        self.engine = Some(engine);
        self.opened = path;
        self.views = Views::default();
        self.plugins = Default::default();
    }
}

pub fn serve(project: Option<&str>, full_tools: bool) -> i32 {
    let engine = match project.map(|project| Engine::open(Path::new(project))).transpose() {
        Ok(engine) => engine,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    if !full_tools && let Some(engine) = &engine {
        engine.ax().prepare_check();
    }
    let mut session = Session::new(engine);
    let tools = if full_tools { tools() } else if legacy_surface() { agent_tools() } else { crate::surface::tools() };
    let stdin = std::io::stdin();
    let instructions = if full_tools || legacy_surface() { codemode::INSTRUCTIONS } else { crate::surface::INSTRUCTIONS };
    match mcp::serve(&mut session, &tools, instructions, stdin.lock(), std::io::stdout().lock()) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

pub(crate) fn agent_tools() -> Vec<Tool<Session>> {
    let mut tools: Vec<Tool<Session>> = TOOLS
        .iter()
        .filter(|def| !SCRIPTED.contains(&def.name))
        .map(|def| Tool {
            name: def.name.to_owned(),
            description: def.description.to_owned(),
            input_schema: (def.schema)(),
            call: if def.name == "open" { agent_open } else { agent_call },
        })
        .collect();
    tools.extend(EXTENSIONS.iter().flat_map(|extension| (extension.tools)()));
    tools
}

pub(crate) fn agent_call(session: &mut Session, tool: &str, args: Value) -> Result<ToolOutput, String> {
    ax::call(session.engine.as_mut(), &mut session.views, &session.docs, tool, args, Syntax::Mcp).map(output_of)
}

pub(crate) fn agent_open(session: &mut Session, _: &str, args: Value) -> Result<ToolOutput, String> {
    let path = args["path"].as_str().map(PathBuf::from).map(|path| ax::design_file(&path).unwrap_or(path));
    let (engine, reply) = ax::open(args, Syntax::Mcp)?;
    session.adopt(engine, path);
    Ok(output_of(reply))
}

fn output_of(reply: ax::Reply) -> ToolOutput {
    ToolOutput { text: reply.text, png_base64: reply.images.iter().map(|png| ax::base64(png)).collect() }
}

fn attached_note(tool: &str) -> &'static str {
    match tool {
        "edit" => " Attached: a design change is a proposal, and the call returns when the user accepts or rejects it. A lone export or part import that changes nothing in the design runs without review.",
        "execute" => " Attached: a run that changes the design is a proposal, and the call returns when the user accepts or rejects it. A run that changes nothing does not wait, so its file writes are not reviewed; preview writes nothing. After a change, a run cannot write files.",
        "plugin" => " Attached: a `run` that changes the design is a proposal that waits for the user; other actions and preview runs do not wait. A Python plugin's own use of files, network and programs is not reviewed.",
        _ => "",
    }
}

pub(crate) struct Remote {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
}

impl mcp::Recover for Remote {
    fn recover(&mut self) {}
}

impl mcp::Recover for Session {
    fn recover(&mut self) {
        self.engine = None;
        self.opened = None;
        self.views = Views::default();
        self.plugins = Default::default();
    }
}

pub fn attach(port: Option<&str>) -> i32 {
    let port = match port.map(str::to_string).or_else(|| std::env::var("KELVIN_ATTACH_PORT").ok()) {
        None => DEFAULT_PORT,
        Some(word) => match word.parse::<u16>() {
            Ok(port) => port,
            Err(_) => {
                eprintln!("{word} is not a port number; pass a port from 1 to 65535 or leave it out for {DEFAULT_PORT}");
                return 2;
            }
        },
    };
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
    let run = std::env::var("KELVIN_AGENT_RUN").ok();
    let token = match attach_token(port) {
        Ok(token) => token,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    if let Err(error) = writeln!(remote.writer, "{}", json!({ "hello": name, "run": run, "token": token })) {
        eprintln!("{error}");
        return 1;
    }
    let tools = attached_tools();
    let stdin = std::io::stdin();
    let instructions = if legacy_surface() { codemode::INSTRUCTIONS } else { crate::surface::INSTRUCTIONS };
    match mcp::serve(&mut remote, &tools, instructions, stdin.lock(), std::io::stdout().lock()) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

fn legacy_surface() -> bool {
    std::env::var("KELVIN_MCP_TOOLS").is_ok_and(|word| word == "legacy")
}

fn attached_tools() -> Vec<Tool<Remote>> {
    if legacy_surface() { attached_legacy_tools() } else { crate::surface::attached() }
}

fn attached_legacy_tools() -> Vec<Tool<Remote>> {
    agent_tools()
        .into_iter()
        .filter(|tool| tool.name != "open")
        .map(|tool| Tool { description: format!("{}{}", tool.description, attached_note(&tool.name)), name: tool.name, input_schema: tool.input_schema, call: forward })
        .collect()
}

fn attach_token(port: u16) -> Result<String, String> {
    if let Some(token) = std::env::var(TOKEN_VAR).ok().filter(|token| !token.is_empty()) {
        return Ok(token);
    }
    let Some(folder) = kelvin_engine::project::user_settings_dir() else {
        return Err(format!("the settings folder of the user is not known; set {TOKEN_VAR} to the token of the Kelvin app on port {port}"));
    };
    let file = token_file(&folder, port);
    std::fs::read_to_string(&file).map_err(|error| format!("cannot read the attach token of the Kelvin app on port {port}, {}: {error}; run kelvin-app and this command as the same user with the same KICAD_CONFIG_HOME, or set {TOKEN_VAR}", file.display()))
}

pub(crate) fn forward(remote: &mut Remote, tool: &str, args: Value) -> Result<ToolOutput, String> {
    let request = json!({ "tool": tool, "args": args }).to_string();
    if request.len() > MAX_LINE_BYTES {
        return Err(format!("the call is {} bytes and the app takes at most {MAX_LINE_BYTES}; split it into smaller calls", request.len()));
    }
    let closed = |cause: String| format!("the app did not answer{cause}; check that Kelvin runs, then restart this MCP server");
    let lost = |error: std::io::Error| closed(format!(" ({error})"));
    writeln!(remote.writer, "{request}").map_err(lost)?;
    let mut line = String::new();
    if remote.reader.read_line(&mut line).map_err(lost)? == 0 {
        return Err(closed(String::new()));
    }
    let reply: Value = serde_json::from_str(&line).map_err(|error| error.to_string())?;
    if let Some(message) = reply.get("error") {
        return Err(message.as_str().unwrap_or("the app refused the call").to_string());
    }
    match (reply["ok"]["text"].as_str(), reply["ok"]["png_base64"].as_array()) {
        (Some(text), pngs) => Ok(ToolOutput {
            text: text.to_owned(),
            png_base64: pngs.into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect(),
        }),
        (None, _) => Ok(ToolOutput::json(reply["ok"].clone())),
    }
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
            "Writes each document that a change touched since the last save, as KiCad writes it, and returns the documents written. A schematic without a project file loses its bus aliases on the save, as in KiCad; `warnings` names them and the command that keeps them.",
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
    tools.push(tool("render", render::DESCRIPTION, render::schema(), render));
    tools.extend(EXTENSIONS.iter().flat_map(|extension| (extension.tools)()));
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
    session.adopt(engine, Some(PathBuf::from(path)));
    output(summary)
}

fn save(session: &mut Session, _: &str, _: Value) -> Result<ToolOutput, String> {
    let engine = engine(session)?;
    let written = engine.save().map_err(|error| error.to_string())?;
    let dir = engine.design().dir.clone();
    let names: Vec<String> =
        written.iter().map(|path| path.strip_prefix(&dir).unwrap_or(path).to_string_lossy().replace('\\', "/")).collect();
    let mut reply = json!({ "written": names });
    let warnings: Vec<String> = engine.save_warning(&written).into_iter().chain(engine.kept_sheets().iter().cloned()).collect();
    if !warnings.is_empty() {
        reply["warnings"] = json!(warnings);
    }
    output(reply)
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

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    #[test]
    fn the_agent_tool_list_is_ten_tools_within_6000_bytes() {
        let tools = super::agent_tools();
        let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_str()).collect();
        assert_eq!(names, ["summary", "check", "render", "edit", "search", "open", "save", "undo", "execute", "plugin"]);
        let listed: Vec<Value> = tools.iter().map(|tool| json!({ "name": tool.name, "description": tool.description, "inputSchema": tool.input_schema })).collect();
        let bytes = serde_json::to_vec(&json!({ "tools": listed })).unwrap().len();
        assert!(bytes <= 6_000, "tools/list is {bytes} B");
        let instructions = kelvin_ax::codemode::INSTRUCTIONS.len();
        assert!(bytes + instructions <= 6_900, "tools/list {bytes} B + instructions {instructions} B");
    }

    #[test]
    fn an_attached_session_says_per_tool_what_waits_for_the_user() {
        let tools = super::attached_legacy_tools();
        let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_str()).collect();
        assert_eq!(names, ["summary", "check", "render", "edit", "search", "save", "undo", "execute", "plugin"]);
        let noted: Vec<&str> = tools.iter().filter(|tool| tool.description.contains(" Attached: ")).map(|tool| tool.name.as_str()).collect();
        assert_eq!(noted, ["edit", "execute", "plugin"]);
        let said = |name: &str| tools.iter().find(|tool| tool.name == name).unwrap().description.clone();
        assert!(said("edit").contains("runs without review"));
        assert!(said("execute").contains("file writes are not reviewed"));
        assert!(said("plugin").contains("A Python plugin's own use of files, network and programs is not reviewed."));
        let listed: Vec<Value> = tools.iter().map(|tool| json!({ "name": tool.name, "description": tool.description, "inputSchema": tool.input_schema })).collect();
        let bytes = serde_json::to_vec(&json!({ "tools": listed })).unwrap().len();
        assert!(bytes <= 6_500, "attached tools/list is {bytes} B");
    }

    #[test]
    fn the_full_surface_open_forgets_what_the_session_held_of_the_last_design() {
        let dir = std::env::temp_dir().join(format!("kelvin-cli-open-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let board = dir.join("t.kicad_pcb");
        std::fs::write(&board, "(kicad_pcb (version 20260206) (generator \"pcbnew\") (generator_version \"10.0\") (general (thickness 1.6)) (paper \"A4\") (layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal) (25 \"Edge.Cuts\" user)))").unwrap();
        let mut session = super::Session::new(None);
        session.opened = Some(dir.join("earlier.kicad_pcb"));
        let open = super::tools().into_iter().find(|tool| tool.name == "open").unwrap();
        (open.call)(&mut session, "open", json!({ "path": board })).unwrap();
        assert_eq!(session.opened, Some(board));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_default_surface_is_four_tools_within_4600_bytes() {
        let local = crate::surface::tools();
        let attached = crate::surface::attached();
        let local: Vec<(&str, Value)> = local.iter().map(|tool| (tool.name.as_str(), json!({ "name": tool.name, "description": tool.description, "inputSchema": tool.input_schema }))).collect();
        let attached: Vec<(&str, Value)> = attached.iter().map(|tool| (tool.name.as_str(), json!({ "name": tool.name, "description": tool.description, "inputSchema": tool.input_schema }))).collect();
        for tools in [local, attached] {
            assert_eq!(tools.iter().map(|tool| tool.0).collect::<Vec<_>>(), ["open", "do", "render", "search"]);
            let bytes = serde_json::to_vec(&json!({ "tools": tools.iter().map(|tool| &tool.1).collect::<Vec<_>>() })).unwrap().len();
            println!("surface tools/list {bytes} B");
            assert!(bytes <= 4_600, "tools/list is {bytes} B");
            let instructions = crate::surface::INSTRUCTIONS.len();
            assert!(bytes + instructions <= 8_700, "surface tools/list {bytes} B + instructions {instructions} B");
        }
    }
}
