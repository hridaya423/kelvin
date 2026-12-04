use std::path::{Path, PathBuf};

use kelvin_engine::ax::{AxError, Fault, toon};
use kelvin_engine::core::Engine;
use serde::Serialize;
use serde_json::{Map, Value, json};

use super::{Format, Out, Reply, Syntax, Views, call};

macro_rules! say {
    ($($text:tt)*) => {{
        use std::io::Write;
        let _ = writeln!(std::io::stdout().lock(), $($text)*);
    }};
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flag {
    Text,
    Number,
    Integer,
    List,
    Box,
    Place,
    Switch,
}

struct Command {
    name: &'static str,
    tool: &'static str,
    operand: Option<&'static str>,
    flags: &'static [(&'static str, Flag)],
    what: &'static str,
}

const COMMANDS: [Command; 5] = [
    Command { name: "summary", tool: "summary", operand: None, flags: &[], what: "board size, layers, counts, unrouted connections, DRC and ERC totals, sheets" },
    Command { name: "inspect", tool: "summary", operand: Some("of"), flags: &[], what: "one part (U1), pad (U1.3), net (GND) or symbol in detail" },
    Command {
        name: "find",
        tool: "find",
        operand: None,
        flags: &[
            ("kind", Flag::Text),
            ("ref", Flag::Text),
            ("value", Flag::Text),
            ("net", Flag::Text),
            ("layer", Flag::Text),
            ("near", Flag::Place),
            ("radius", Flag::Number),
            ("box", Flag::Box),
            ("fields", Flag::List),
            ("limit", Flag::Integer),
        ],
        what: "parts, symbols, pads, nets, tracks, vias or zones that match, nearest first with --near",
    },
    Command {
        name: "check",
        tool: "check",
        operand: None,
        flags: &[("erc", Flag::Switch), ("box", Flag::Box), ("near", Flag::Place), ("radius", Flag::Number), ("parts", Flag::List), ("per-rule", Flag::Integer)],
        what: "DRC on the board, a box, an area around a target or named parts; ERC with --erc",
    },
    Command {
        name: "render",
        tool: "render",
        operand: None,
        flags: &[("view", Flag::Text), ("focus", Flag::Text), ("box", Flag::Box), ("sheet", Flag::Text), ("annotate", Flag::List), ("size", Flag::Integer), ("out", Flag::Text)],
        what: "a PNG of the board or a sheet, cropped and annotated; --out names the file",
    },
];

const COMMON: &str = "--project PATH, --json";
const DEFAULT_PICTURE: &str = "kelvin-render.png";

pub fn run(argv: &[String]) -> i32 {
    match argv.first().map(String::as_str) {
        Some("setup") => setup(&argv[1..]),
        Some("--help" | "-h" | "help") => {
            say!("{}", home_commands());
            0
        }
        _ => command(argv),
    }
}

fn command(argv: &[String]) -> i32 {
    let (verb, rest) = match argv.first() {
        Some(verb) if !verb.starts_with("--") => (Some(verb.as_str()), &argv[1..]),
        _ => (None, argv),
    };
    let command = match verb {
        None => None,
        Some(verb) => match COMMANDS.iter().find(|command| command.name == verb) {
            Some(command) => Some(command),
            None => return usage(&format!("unknown command `{verb}`"), None),
        },
    };
    let parsed = match parse_flags(command, rest) {
        Ok(parsed) => parsed,
        Err(message) => return usage(&message, command),
    };
    let out = Out { format: if parsed.json { Format::Json } else { Format::Toon }, syntax: Syntax::Shell };
    let mut engine = match open(parsed.project.as_deref()) {
        Ok(engine) => engine,
        Err(error) if command.is_none() => {
            say!("{}", out.text(&Lost { error, home: home() }, &[]));
            return 0;
        }
        Err(error) => {
            say!("{}", out.error(&error));
            return 1;
        }
    };
    let Some(command) = command else {
        let summary = engine.ax().summary();
        say!("{}", out.text(&summary, &summary.next));
        return 0;
    };
    let mut views = Views::default();
    let mut args = parsed.args;
    if parsed.json {
        args.insert("format".to_owned(), json!("json"));
    }
    let picture = args.remove("out").and_then(|path| path.as_str().map(PathBuf::from));
    match call(Some(&mut engine), &mut views, &[], command.tool, Value::Object(args), Syntax::Shell) {
        Ok(reply) => {
            match write_picture(reply, picture, out) {
                Ok(text) => {
                    say!("{text}");
                    0
                }
                Err(error) => {
                    say!("{}", out.error(&error));
                    1
                }
            }
        }
        Err(text) => {
            say!("{text}");
            1
        }
    }
}

fn write_picture(reply: Reply, path: Option<PathBuf>, out: Out) -> Result<String, AxError> {
    let Some(png) = reply.images.first() else { return Ok(reply.text) };
    let path = path.unwrap_or_else(|| PathBuf::from(DEFAULT_PICTURE));
    std::fs::write(&path, png).map_err(|error| AxError::new(Fault::Refused, Some(&path.to_string_lossy()), error.to_string(), "pass --out with a path that can be written"))?;
    let png = path.display().to_string();
    Ok(match out.format {
        Format::Toon => format!("{}\n{}", reply.text, toon::to_string(&json!({ "png": png }))),
        Format::Json => {
            let mut picture: Value = serde_json::from_str(&reply.text).expect("a JSON reply parses");
            picture["png"] = json!(png);
            picture.to_string()
        }
    })
}

struct Parsed {
    project: Option<String>,
    json: bool,
    args: Map<String, Value>,
}

fn parse_flags(command: Option<&Command>, words: &[String]) -> Result<Parsed, String> {
    let mut parsed = Parsed { project: None, json: false, args: Map::new() };
    let mut words = words.iter();
    while let Some(word) = words.next() {
        let Some(flag) = word.strip_prefix("--") else {
            match command.and_then(|command| command.operand) {
                Some(operand) if !parsed.args.contains_key(operand) => {
                    parsed.args.insert(operand.to_owned(), json!(word));
                    continue;
                }
                _ => return Err(format!("unexpected word `{word}`")),
            }
        };
        let (flag, inline) = match flag.split_once('=') {
            Some((flag, value)) => (flag, Some(value.to_owned())),
            None => (flag, None),
        };
        let mut value = |name: &str| inline.clone().or_else(|| words.next().cloned()).ok_or_else(|| format!("--{name} needs a value"));
        match flag {
            "project" => parsed.project = Some(value("project")?),
            "json" => parsed.json = true,
            _ => {
                let kind = command.and_then(|command| command.flags.iter().find(|(name, _)| *name == flag)).map(|(_, kind)| *kind).ok_or_else(|| format!("unknown flag --{flag}"))?;
                let given = if kind == Flag::Switch { None } else { Some(value(flag)?) };
                parsed.args.insert(flag.replace('-', "_"), typed(flag, kind, given)?);
            }
        }
    }
    if let Some(operand) = command.and_then(|command| command.operand).filter(|operand| !parsed.args.contains_key(*operand)) {
        return Err(format!("{} needs a {}", command.expect("an operand belongs to a command").name, operand_word(operand)));
    }
    Ok(parsed)
}

fn operand_word(operand: &str) -> &'static str {
    match operand {
        "of" => "name, such as U1, U1.3 or GND",
        _ => "value",
    }
}

fn typed(flag: &str, kind: Flag, given: Option<String>) -> Result<Value, String> {
    let text = given.unwrap_or_default();
    let numbers = || text.split(',').map(|part| part.trim().parse::<f64>().map_err(|_| format!("--{flag}: `{part}` is not a number"))).collect::<Result<Vec<f64>, String>>();
    Ok(match kind {
        Flag::Switch => json!(true),
        Flag::Text => json!(text),
        Flag::Number => json!(text.parse::<f64>().map_err(|_| format!("--{flag}: `{text}` is not a number"))?),
        Flag::Integer => json!(text.parse::<u64>().map_err(|_| format!("--{flag}: `{text}` is not a whole number"))?),
        Flag::List => json!(text.split(',').map(str::trim).filter(|part| !part.is_empty()).collect::<Vec<_>>()),
        Flag::Box => match numbers()?.as_slice() {
            [x1, y1, x2, y2] => json!([x1, y1, x2, y2]),
            _ => return Err(format!("--{flag} takes X1,Y1,X2,Y2 in mm")),
        },
        Flag::Place => match numbers() {
            Ok(point) if point.len() == 2 => json!(point),
            _ => json!(text),
        },
    })
}

fn usage(message: &str, command: Option<&Command>) -> i32 {
    let help = match command {
        Some(command) => format!("usage: kelvin ax {}{}{} [{COMMON}]", command.name, command.operand.map_or(String::new(), |_| " NAME".to_owned()), flags_of(command)),
        None => home_commands(),
    };
    say!("error: {message}\n{help}");
    2
}

fn flags_of(command: &Command) -> String {
    command.flags.iter().map(|(name, kind)| format!(" [--{name}{}]", placeholder(*kind))).collect()
}

fn placeholder(kind: Flag) -> &'static str {
    match kind {
        Flag::Switch => "",
        Flag::Text => " TEXT",
        Flag::Number => " MM",
        Flag::Integer => " N",
        Flag::List => " A,B",
        Flag::Box => " X1,Y1,X2,Y2",
        Flag::Place => " NAME|X,Y",
    }
}

#[derive(Serialize)]
struct Row {
    command: String,
    what: &'static str,
}

fn rows() -> Vec<Row> {
    let mut rows = vec![Row { command: "kelvin ax".to_owned(), what: "the state of the project in this folder" }];
    rows.extend(COMMANDS.iter().map(|command| Row { command: format!("kelvin ax {}{}", command.name, command.operand.map_or("", |_| " NAME")), what: command.what }));
    rows.push(Row { command: "kelvin ax setup --print".to_owned(), what: "a SKILL.md and the MCP registration for Claude Code, Codex and Cursor" });
    rows
}

#[derive(Serialize)]
struct Home {
    commands: Vec<Row>,
    flags: &'static str,
}

#[derive(Serialize)]
struct Lost {
    #[serde(flatten)]
    error: AxError,
    #[serde(flatten)]
    home: Home,
}

fn home() -> Home {
    Home { commands: rows(), flags: COMMON }
}

fn home_commands() -> String {
    toon::to_string(&home())
}

fn open(project: Option<&str>) -> Result<Engine, AxError> {
    let path = match project {
        Some(path) => PathBuf::from(path),
        None => find_project(Path::new("."))?,
    };
    Engine::open(&path).map_err(|error| AxError::new(Fault::Refused, Some(&path.to_string_lossy()), error.to_string(), "pass --project with a .kicad_pro, .kicad_sch or .kicad_pcb file"))
}

fn find_project(dir: &Path) -> Result<PathBuf, AxError> {
    let entries: Vec<PathBuf> = std::fs::read_dir(dir).map(|entries| entries.flatten().map(|entry| entry.path()).collect()).unwrap_or_default();
    for extension in ["kicad_pro", "kicad_pcb", "kicad_sch"] {
        let mut found: Vec<&PathBuf> = entries.iter().filter(|path| path.extension().is_some_and(|ext| ext == extension)).collect();
        found.sort();
        match found.as_slice() {
            [] => continue,
            [one] => return Ok((*one).clone()),
            many => {
                let names: Vec<String> = many.iter().map(|path| path.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect();
                return Err(AxError::new(Fault::Ambiguous, None, format!("this folder holds {} .{extension} files: {}", many.len(), names.join(", ")), "pass --project with one of them"));
            }
        }
    }
    Err(AxError::new(Fault::NoDesign, None, "this folder holds no .kicad_pro, .kicad_pcb or .kicad_sch file", "run in a project folder, or pass --project PATH"))
}

pub fn skill() -> String {
    let mut text = String::from(
        "---\nname: kelvin\ndescription: Read, check, picture and edit KiCad designs with the kelvin CLI. Use for any task on a .kicad_pro, .kicad_pcb or .kicad_sch file: board facts, parts near a part, nets, DRC and ERC, pictures of a part, net or violation.\n---\n\n# Kelvin\n\n`kelvin ax` reads the KiCad project in the current folder, or the file that `--project PATH` names, and replies in TOON: `key: value` lines, and tables written `name[N]{col,col}:` with one row per line. `--json` replies in JSON instead.\n\n## Commands\n\n| Command | Replies with |\n| --- | --- |\n",
    );
    for row in rows() {
        text.push_str(&format!("| `{}` | {} |\n", row.command, row.what));
    }
    text.push_str("\n## Flags\n\n");
    for command in &COMMANDS {
        if !command.flags.is_empty() {
            text.push_str(&format!("- `kelvin ax {}`:{}\n", command.name, flags_of(command)));
        }
    }
    text.push_str(
        "\nNames work everywhere: parts `U1`, pads `U1.3`, nets `GND` or `/USB/D_P`, layers `F.Cu`. Lengths and positions are in mm.\n\n## Reading replies\n\n- `next` lists commands that follow from the reply; run them as written.\n- `showing: 50 of 312` means the list was cut; raise `--limit` or narrow the filters.\n- An error has `error`, `cause` and `hint`; the hint says what to change. Exit codes: 0 done, 1 error, 2 bad flag.\n- `render` writes a PNG (`--out FILE`, default `kelvin-render.png`) and prints its path; open the picture to look at it.\n\n## Editing\n\nEdits go through MCP: `kelvin mcp PROJECT` serves the tools summary, find, check, render, edit, query, search, open, save and undo. `edit` takes engine commands with names in place of ids, `preview: true` for a dry run, and makes one undo step.\n",
    );
    text
}

fn setup(argv: &[String]) -> i32 {
    let exe = std::env::current_exe().map(|path| path.to_string_lossy().into_owned()).unwrap_or_else(|_| "kelvin".to_owned());
    match argv {
        [flag] if flag == "--print" => {
            say!("{}", skill());
            say!("---\n\n# MCP registration\n\n{}", registration(&exe));
            0
        }
        [flag, client] if flag == "--install" => match install(client, &exe) {
            Ok(done) => {
                say!("{}", toon::to_string(&json!({ "installed": client, "done": done })));
                0
            }
            Err(error) => {
                say!("{}", Out { format: Format::Toon, syntax: Syntax::Shell }.error(&error));
                1
            }
        },
        _ => {
            say!("error: setup takes --print or --install claude-code|codex|cursor\nusage: kelvin ax setup --print\n       kelvin ax setup --install claude-code|codex|cursor");
            2
        }
    }
}

fn registration(exe: &str) -> String {
    format!(
        "Claude Code (skill in ~/.claude/skills/kelvin/SKILL.md):\n  claude mcp add --scope user kelvin -- {exe} mcp\n\nCodex (skill in ~/.agents/skills/kelvin/SKILL.md):\n  codex mcp add kelvin -- {exe} mcp\n\nCursor (~/.cursor/mcp.json):\n  {}\n",
        json!({ "mcpServers": { "kelvin": { "command": exe, "args": ["mcp"] } } })
    )
}

fn install(client: &str, exe: &str) -> Result<Vec<String>, AxError> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).ok_or_else(|| AxError::new(Fault::Refused, None, "HOME is not set", "set HOME and run again"))?;
    match client {
        "claude-code" => Ok(vec![write_skill(&home.join(".claude/skills/kelvin/SKILL.md"))?, register(&["claude", "mcp", "add", "--scope", "user", "kelvin", "--", exe, "mcp"])?]),
        "codex" => Ok(vec![write_skill(&home.join(".agents/skills/kelvin/SKILL.md"))?, register(&["codex", "mcp", "add", "kelvin", "--", exe, "mcp"])?]),
        "cursor" => Ok(vec![cursor(&home.join(".cursor/mcp.json"), exe)?]),
        other => Err(AxError::argument("--install", format!("no client is named {other}"), "pass claude-code, codex or cursor")),
    }
}

fn write_skill(path: &Path) -> Result<String, AxError> {
    let failed = |error: std::io::Error| AxError::new(Fault::Refused, Some(&path.to_string_lossy()), error.to_string(), "check that the folder can be written");
    std::fs::create_dir_all(path.parent().expect("a skill path has a folder")).map_err(failed)?;
    std::fs::write(path, skill()).map_err(failed)?;
    Ok(format!("wrote {}", path.display()))
}

fn register(command: &[&str]) -> Result<String, AxError> {
    let line = command.join(" ");
    let status = std::process::Command::new(command[0]).args(&command[1..]).status();
    match status {
        Ok(status) if status.success() => Ok(format!("ran {line}")),
        Ok(status) => Err(AxError::new(Fault::Refused, Some(command[0]), format!("`{line}` ended with {status}"), "run the line by hand to see its message")),
        Err(error) => Err(AxError::new(Fault::Refused, Some(command[0]), format!("could not run {}: {error}", command[0]), format!("install the client, or run `{line}` where it is"))),
    }
}

fn cursor(path: &Path, exe: &str) -> Result<String, AxError> {
    let failed = |error: String| AxError::new(Fault::Refused, Some(&path.to_string_lossy()), error, "fix or move the file, then run again");
    let mut config: Value = match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(|error| failed(format!("the file is not JSON: {error}")))?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => json!({}),
        Err(error) => return Err(failed(error.to_string())),
    };
    let servers = config.as_object_mut().ok_or_else(|| failed("the file is not a JSON object".to_owned()))?.entry("mcpServers").or_insert_with(|| json!({}));
    let servers = servers.as_object_mut().ok_or_else(|| failed("mcpServers is not an object".to_owned()))?;
    servers.insert("kelvin".to_owned(), json!({ "command": exe, "args": ["mcp"] }));
    std::fs::create_dir_all(path.parent().expect("a config path has a folder")).map_err(|error| failed(error.to_string()))?;
    std::fs::write(path, serde_json::to_string_pretty(&config).expect("JSON serializes")).map_err(|error| failed(error.to_string()))?;
    Ok(format!("wrote {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn flags_become_typed_tool_arguments() {
        let find = COMMANDS.iter().find(|command| command.name == "find");
        let parsed = parse_flags(find, &words("--near 10,20 --radius 2.5 --fields ref,net --limit 5 --box 0,0,1,1 --json")).unwrap();
        assert!(parsed.json);
        assert_eq!(Value::Object(parsed.args), json!({ "near": [10.0, 20.0], "radius": 2.5, "fields": ["ref", "net"], "limit": 5, "box": [0.0, 0.0, 1.0, 1.0] }));
        let parsed = parse_flags(find, &words("--near U1 --net=GND")).unwrap();
        assert_eq!(Value::Object(parsed.args), json!({ "near": "U1", "net": "GND" }));
        assert_eq!(parse_flags(find, &words("--erc")).err().unwrap(), "unknown flag --erc");
        let check = COMMANDS.iter().find(|command| command.name == "check");
        assert_eq!(Value::Object(parse_flags(check, &words("--erc --per-rule 2")).unwrap().args), json!({ "erc": true, "per_rule": 2 }));
        let inspect = COMMANDS.iter().find(|command| command.name == "inspect");
        assert_eq!(Value::Object(parse_flags(inspect, &words("U1.3")).unwrap().args), json!({ "of": "U1.3" }));
        assert!(parse_flags(inspect, &[]).is_err());
    }

    #[test]
    fn the_skill_lists_every_command() {
        let skill = skill();
        for command in &COMMANDS {
            assert!(skill.contains(&format!("`kelvin ax {}", command.name)), "{}", command.name);
        }
        assert!(skill.starts_with("---\nname: kelvin\n"));
    }
}
