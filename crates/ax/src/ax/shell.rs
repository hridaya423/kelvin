use std::path::{Path, PathBuf};

use kelvin_engine::ax::{AxError, Fault, nm_of, toon};
use kelvin_engine::core::Engine;
use serde::Serialize;
use serde_json::{Map, Value, json};

use super::{Format, Out, Reply, Syntax, Views, call, diff};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operand {
    None,
    Name(&'static str),
    Versions,
}

pub(super) struct Command {
    pub(super) name: &'static str,
    pub(super) tool: &'static str,
    operand: Operand,
    flags: &'static [(&'static str, Flag)],
    what: &'static str,
}

pub(super) const COMMANDS: [Command; 7] = [
    Command { name: "summary", tool: "summary", operand: Operand::None, flags: &[], what: "board size, layers, counts, unrouted connections, DRC and ERC totals, sheets" },
    Command { name: "inspect", tool: "summary", operand: Operand::Name("of"), flags: &[], what: "one part (U1), pad (U1.3), net (GND) or symbol in detail" },
    Command {
        name: "find",
        tool: "find",
        operand: Operand::None,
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
        operand: Operand::None,
        flags: &[("erc", Flag::Switch), ("box", Flag::Box), ("near", Flag::Place), ("radius", Flag::Number), ("parts", Flag::List), ("per-rule", Flag::Integer)],
        what: "DRC on the board, a box, an area around a target or named parts; ERC with --erc",
    },
    Command {
        name: "review",
        tool: "review",
        operand: Operand::None,
        flags: &[("checks", Flag::List), ("per-rule", Flag::Integer), ("pin", Flag::Switch)],
        what: "design review: power rails, decoupling, crystals, diff pairs, thermal reliefs, silkscreen; --pin drops review pins",
    },
    Command {
        name: "render",
        tool: "render",
        operand: Operand::None,
        flags: &[("view", Flag::Text), ("focus", Flag::Text), ("box", Flag::Box), ("sheet", Flag::Text), ("annotate", Flag::List), ("size", Flag::Integer), ("out", Flag::Text)],
        what: "a PNG of the board or a sheet, cropped and annotated; --out names the file",
    },
    Command {
        name: "diff",
        tool: "diff",
        operand: Operand::Versions,
        flags: &[("view", Flag::Text), ("limit", Flag::Integer), ("out", Flag::Text), ("theme", Flag::Text), ("crops", Flag::Integer)],
        what: "what changed since HEAD, or between revisions or files: the items added, removed, moved and changed, and an annotated before/after PNG of each changed document",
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
    if command.is_some_and(|command| command.operand == Operand::Versions) {
        return compare_versions(parsed, out);
    }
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

fn compare_versions(parsed: Parsed, out: Out) -> i32 {
    let answered = std::env::current_dir()
        .map_err(|error| AxError::new(Fault::Refused, None, format!("the current folder: {error}"), "run in a folder that can be read"))
        .and_then(|cwd| diff::diff(Value::Object(parsed.args), parsed.project.as_deref(), &cwd, out));
    match answered {
        Ok(answer) => {
            say!("{}", answer.text);
            i32::from(answer.undrawn)
        }
        Err(error) => {
            say!("{}", out.error(&error));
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

pub(super) struct Parsed {
    project: Option<String>,
    json: bool,
    pub(super) args: Map<String, Value>,
}

pub(super) fn parse_flags(command: Option<&Command>, words: &[String]) -> Result<Parsed, String> {
    let mut parsed = Parsed { project: None, json: false, args: Map::new() };
    let mut words = words.iter();
    while let Some(word) = words.next() {
        let Some(flag) = word.strip_prefix("--") else {
            match command.map(|command| command.operand) {
                Some(Operand::Name(operand)) if !parsed.args.contains_key(operand) => {
                    parsed.args.insert(operand.to_owned(), json!(word));
                }
                Some(Operand::Versions) => {
                    let versions = parsed.args.entry("versions").or_insert_with(|| json!([]));
                    versions.as_array_mut().expect("versions are a list").push(json!(word));
                }
                _ => return Err(format!("unexpected word `{word}`")),
            }
            continue;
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
    if let Some(command) = command
        && let Operand::Name(operand) = command.operand
        && !parsed.args.contains_key(operand)
    {
        return Err(format!("{} needs a {}", command.name, operand_word(operand)));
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
    let length = |part: &str| match part.trim().parse::<f64>() {
        Ok(mm) => Ok(json!(mm)),
        Err(_) if nm_of(part.trim()).is_some() => Ok(json!(part.trim())),
        Err(_) => Err(format!("--{flag}: `{part}` is not a number of mm or a length with its unit, such as 2.54mm")),
    };
    let numbers = || text.split(',').map(length).collect::<Result<Vec<Value>, String>>();
    Ok(match kind {
        Flag::Switch => json!(true),
        Flag::Text => json!(text),
        Flag::Number => length(&text)?,
        Flag::Integer => json!(text.parse::<u64>().map_err(|_| format!("--{flag}: `{text}` is not a whole number"))?),
        Flag::List => json!(text.split(',').map(str::trim).filter(|part| !part.is_empty()).collect::<Vec<_>>()),
        Flag::Box => match numbers()?.as_slice() {
            [x1, y1, x2, y2] => json!([x1, y1, x2, y2]),
            _ => return Err(format!("--{flag} takes X1,Y1,X2,Y2 in mm or with their unit")),
        },
        Flag::Place => match numbers() {
            Ok(point) if point.len() == 2 => json!(point),
            _ => json!(text),
        },
    })
}

fn usage(message: &str, command: Option<&Command>) -> i32 {
    let help = match command {
        Some(command) => format!("usage: kelvin ax {}{}{} [{COMMON}]", command.name, operand_help(command.operand), flags_of(command)),
        None => home_commands(),
    };
    say!("error: {message}\n{help}");
    2
}

fn operand_help(operand: Operand) -> &'static str {
    match operand {
        Operand::None => "",
        Operand::Name(_) => " NAME",
        Operand::Versions => " [REV[..REV]] [FILE]",
    }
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
    rows.extend(COMMANDS.iter().map(|command| Row { command: format!("kelvin ax {}{}", command.name, operand_help(command.operand)), what: command.what }));
    rows.push(Row { command: "kelvin ax setup --print".to_owned(), what: "a SKILL.md and the MCP registration for Claude Code, Codex, Droid and Cursor" });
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

pub(super) fn find_project(dir: &Path) -> Result<PathBuf, AxError> {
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

pub const SKILL_API_FILE: &str = "kelvin.d.ts";

pub const EARLIER_SKILL_OPENINGS: [&str; 1] = ["---\nname: kelvin\ndescription: Read, check, picture, compare and edit KiCad designs with the kelvin CLI."];

pub fn skill() -> String {
    let mut text = format!(
        "---\nname: kelvin\ndescription: Use for any task on a KiCad design (.kicad_pro, .kicad_pcb, .kicad_sch, .kicad_sym, .kicad_mod): reading or editing a board or schematic, placing, routing, DRC or ERC, pictures, fabrication files, comparing git revisions.\n---\n\n# Kelvin\n\nKelvin is a KiCad 10 engine. It reaches the same design through two doors:\n\n- **MCP server `kelvin`** with the tools `open`, `do`, `render` and `search`: every edit, check and picture of an open design. Use it whenever it is connected.\n- **Shell**: `kelvin ax ...` reads, pictures and compares the project in the current folder; `kelvin pcb ...` and `kelvin sch ...` write files with kicad-cli's commands and flags (Gerbers, drill, BOM, positions, SVG, PDF).\n\n## Editing through MCP\n\n1. `do` takes `path` (the .kicad_pro, .kicad_pcb, .kicad_sch or project folder) and opens it; call `open` only for the digest, which names the board, layers, counts, pours, net classes, reference ranges and sheets.\n2. Read `{api}` in this skill's folder before the first `code` body: it declares every `kelvin.*` call with its arguments and the shape of its result. `search \"name\"` gives one command's arguments.\n3. One `do` call per job: a `code` body that reads, changes, and returns a short answer. Put the reads, the edits and the check of one job in the same script.\n4. `save: true` on the call that finishes the job. The reply carries the DRC and ERC rules that got worse or better.\n5. `render` a box in mm with `annotate` when the position of parts matters.\n\n## The MCP server's own notes\n\n{instructions}\n\n## Shapes to write code against\n\n- `kelvin.find({{kind: \"pad\", ref: \"U1\"}})` returns an array of rows that also carries `matches` and the plural of the kind (`parts`, `symbols`, `pads`, `nets`, `tracks`, `vias`, `zones`). Filters: `kind`, `ref` (with `*`), `value`, `net`, `layer`, `near`, `radius`, `box`, `fields`, `limit`.\n- `kelvin.drc()` and `kelvin.erc()` check the whole design; `kelvin.drc.local({{parts: [\"C50\"]}})` checks around a change and groups by `rules`.\n- Names: parts `R1`, pads `U3.14`, nets `+3V3` or `/USB/D+`, layers `F.Cu`, or a `#handle` from a reply. `find`, `summary` and `drc` take mm; `apply` and `query` take whole nm, `mm(1.27)` or `\"1.27mm\"`.\n\n## Shell commands\n\n`kelvin ax` reads the project in the current folder, or the file that `--project PATH` names, and replies in TOON: `key: value` lines, and tables written `name[N]{{col,col}}:` with one row per line. `--json` replies in JSON instead.\n\n| Command | Replies with |\n| --- | --- |\n",
        instructions = crate::do_tool::INSTRUCTIONS,
        api = SKILL_API_FILE,
    );
    for row in rows() {
        text.push_str(&format!("| `{}` | {} |\n", row.command, row.what));
    }
    text.push_str("\n### Flags\n\n");
    for command in &COMMANDS {
        if !command.flags.is_empty() {
            text.push_str(&format!("- `kelvin ax {}`:{}\n", command.name, flags_of(command)));
        }
    }
    text.push_str(
        "\n### Reading replies\n\n- `next` lists commands that follow from the reply; run them as written.\n- `showing: 50 of 312` means the list was cut; raise `--limit` or narrow the filters.\n- An error has `error`, `cause` and `hint`; the hint says what to change. Exit codes: 0 done, 1 error, 2 bad flag.\n- `render` writes a PNG (`--out FILE`, default `kelvin-render.png`) and prints its path; open the picture to look at it.\n- `diff` alone compares HEAD with the saved files; `diff main..HEAD` compares two revisions. It writes `kelvin-diff-schematic.png` and `kelvin-diff-board.png` (or `--out FILE`) for a pull request; `differences: 0` means nothing changed.\n",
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
        [flag, client, rest @ ..] if flag == "--install" && (rest.is_empty() || rest == ["--force"]) => match super::install::install(client, &exe, &skill(), !rest.is_empty()) {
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
            say!("error: setup takes --print or --install CLIENT [--force]\nusage: kelvin ax setup --print\n       kelvin ax setup --install CLIENT [--force]\nCLIENT is {}\n--force replaces a kelvin server or a SKILL.md that differs from kelvin's and keeps the old file as .bak", super::clients::names());
            2
        }
    }
}

fn registration(exe: &str) -> String {
    format!(
        "Claude Code (skill in ~/.claude/skills/kelvin/SKILL.md):\n  claude mcp add --scope user kelvin -- {exe} mcp\n\nCodex (skill in ~/.agents/skills/kelvin/SKILL.md):\n  codex mcp add kelvin -- {exe} mcp\n\nDroid (~/.factory/mcp.json, skill in ~/.factory/skills/kelvin/SKILL.md) and Cursor (~/.cursor/mcp.json):\n  {}\n",
        json!({ "mcpServers": { "kelvin": { "command": exe, "args": ["mcp"] } } })
    )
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
        let parsed = parse_flags(find, &words("--near 87.6305mm,118.11mm --radius 2mm --box 86mm,117mm,89mm,120mm")).unwrap();
        assert_eq!(Value::Object(parsed.args), json!({ "near": ["87.6305mm", "118.11mm"], "radius": "2mm", "box": ["86mm", "117mm", "89mm", "120mm"] }));
        assert!(parse_flags(find, &words("--radius far")).err().unwrap().contains("2.54mm"));
        let parsed = parse_flags(find, &words("--near U1 --net=GND")).unwrap();
        assert_eq!(Value::Object(parsed.args), json!({ "near": "U1", "net": "GND" }));
        assert_eq!(parse_flags(find, &words("--erc")).err().unwrap(), "unknown flag --erc");
        let check = COMMANDS.iter().find(|command| command.name == "check");
        assert_eq!(Value::Object(parse_flags(check, &words("--erc --per-rule 2")).unwrap().args), json!({ "erc": true, "per_rule": 2 }));
        let inspect = COMMANDS.iter().find(|command| command.name == "inspect");
        assert_eq!(Value::Object(parse_flags(inspect, &words("U1.3")).unwrap().args), json!({ "of": "U1.3" }));
        assert!(parse_flags(inspect, &[]).is_err());
        let diff = COMMANDS.iter().find(|command| command.name == "diff");
        assert_eq!(Value::Object(parse_flags(diff, &words("main HEAD hw/x.kicad_pro --view board")).unwrap().args), json!({ "versions": ["main", "HEAD", "hw/x.kicad_pro"], "view": "board" }));
        assert_eq!(Value::Object(parse_flags(diff, &[]).unwrap().args), json!({}));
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
