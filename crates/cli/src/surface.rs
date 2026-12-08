use std::path::Path;

use kelvin_ax::do_tool::{self, Answer};
use serde_json::{Value, json};

use crate::mcp::{Tool, ToolOutput};
use crate::session::{Remote, Session, agent_open, agent_tools, forward};

pub(crate) const INSTRUCTIONS: &str = kelvin_ax::do_tool::INSTRUCTIONS;

type Inner<S> = fn(&mut S, &str, Value) -> Result<ToolOutput, String>;

const OPEN: &str = "Opens a .kicad_pro, .kicad_sch or .kicad_pcb and returns its digest: board, layers, counts, pours, net classes, reference ranges, sheets, unrouted. Needed only for this digest: `do` opens a design itself when given path. `focus` adds one part, pad, net or symbol; `check` adds the violations (DRC, or ERC with `erc`). Lengths are mm.";

const DO: &str = "Changes the design in one call; give one of code, plan, plugin or undo, and path on the first call instead of a separate open. `code` is a JavaScript body that runs with the kelvin.* API (synchronous; `search` finds calls; return a short answer). `plan` is engine commands in order, each one seeing the names the earlier ones made. After a change it runs DRC and ERC (verify narrows the report, none skips) and returns what is worse or better than the saved files, with new violations as #handles that any name argument takes. `save: true` writes only when the files would gain no error, keep their design rules and no pad leaves its schematic net; verify none writes unchecked. `preview: true` changes nothing (try geometry so, not apply and undo). A plugin: plugin {action: \"scaffold\", id} returns the text of its two files; overwrite them (the same kelvin.* API), then {action: \"test\" or \"run\", id, params}, with save: true on the run. Files, in code: kelvin.export.layers({layers:[\"F.Cu\",\"Edge.Cuts\"], file, width, picture:true}) writes a PNG of board layers and shows it in the reply (no Read needed; file optional, inside the project); kelvin.export.fab({house, folder}) is a board-house package in that house's formats. 3D render, from the shell: kelvin pcb render --side top -o 3d.png X.kicad_pcb (or bottom; kelvin.export.render3d only for a studio or Blender look). Plain KiCad fab files, from the shell (no --help needed): kelvin pcb export gerbers -o fab/ -l F.Cu,B.Cu,F.Mask,B.Mask,F.SilkS,B.SilkS,Edge.Cuts X.kicad_pcb; kelvin pcb export drill -o fab/ X.kicad_pcb; kelvin pcb export pos --format csv --units mm --side both -o fab/cpl.csv X.kicad_pcb; kelvin sch export bom --fields 'Reference,Value,Footprint,${QUANTITY}' --labels 'References,Value,Footprint,Quantity' --group-by Value,Footprint --ref-range-delimiter '' -o fab/bom.csv X.kicad_sch (no ranges).";

fn object(properties: Value, required: &[&str]) -> Value {
    let mut schema = json!({ "type": "object", "properties": properties });
    if !required.is_empty() {
        schema["required"] = json!(required);
    }
    schema
}

fn open_schema() -> Value {
    object(
        json!({
            "path": { "type": "string" },
            "focus": { "type": "string", "description": "A part, pad, net or symbol to detail." },
            "check": { "type": "boolean", "description": "Add the violations." },
            "erc": { "type": "boolean", "description": "With check: the schematic." },
            "discard": { "type": "boolean", "description": "Lose unsaved changes and read the files again." },
        }),
        &["path"],
    )
}

fn do_schema(takes_path: bool) -> Value {
    let mut schema = object(
        json!({
            "code": { "type": "string", "description": "The body of a function; `return` the answer." },
            "plan": { "type": "array", "items": object(json!({ "command": { "type": "string" }, "args": { "type": "object" } }), &["command"]), "description": "Engine commands, in order." },
            "plugin": { "type": "object", "description": "Arguments of the plugin tool: action list, scaffold, test, run, reload; id, params." },
            "undo": { "enum": ["undo", "redo"] },
            "preview": { "type": "boolean" },
            "verify": { "enum": ["drc", "erc", "both", "none"], "description": "Default both." },
            "save": { "type": "boolean" },
        }),
        &[],
    );
    if takes_path {
        schema["properties"]["path"] = json!({ "type": "string", "description": "Opens this design first: a project folder, .kicad_pro, .kicad_pcb or .kicad_sch." });
    }
    schema
}

pub(crate) fn tools() -> Vec<Tool<Session>> {
    let mut kept: Vec<Tool<Session>> = agent_tools().into_iter().filter(|tool| matches!(tool.name.as_str(), "render" | "search")).collect();
    let mut tools = vec![
        Tool { name: "open".to_owned(), description: OPEN.to_owned(), input_schema: open_schema(), call: open_local },
        Tool { name: "do".to_owned(), description: DO.to_owned(), input_schema: do_schema(true), call: do_local },
    ];
    tools.append(&mut kept);
    tools
}

pub(crate) fn attached() -> Vec<Tool<Remote>> {
    let attach_open = object(json!({ "focus": { "type": "string" }, "check": { "type": "boolean" }, "erc": { "type": "boolean" } }), &[]);
    let mut tools = vec![
        Tool { name: "open".to_owned(), description: "The digest of the design the app has open: board, layers, counts, pours, net classes, reference ranges, sheets, unrouted. `focus` adds one part, pad, net or symbol; `check` adds the violations.".to_owned(), input_schema: attach_open, call: open_remote },
        Tool { name: "do".to_owned(), description: format!("{DO} Attached: a change is a proposal, and the call returns when the user accepts or rejects it."), input_schema: do_schema(false), call: do_remote },
    ];
    tools.extend(agent_tools().into_iter().filter(|tool| matches!(tool.name.as_str(), "render" | "search")).map(|tool| Tool { name: tool.name, description: tool.description, input_schema: tool.input_schema, call: forward }));
    tools
}

fn local_call(session: &mut Session, tool: &str, args: Value) -> Result<ToolOutput, String> {
    let tools = agent_tools();
    let def = tools.iter().find(|def| def.name == tool).ok_or_else(|| format!("no tool {tool}"))?;
    (def.call)(session, tool, args)
}

fn same_project(one: &Path, other: &Path) -> bool {
    let stem = |path: &Path| std::fs::canonicalize(path).ok().map(|path| path.with_extension(""));
    stem(one).is_some_and(|one| stem(other) == Some(one))
}

const UNSAVED: &str = "the open design has unsaved changes. Save them (do {save: true}), take them back (do {undo: \"undo\"}), or open with discard: true to lose them";

fn has_unsaved(session: &Session) -> bool {
    session.engine.as_ref().is_some_and(|engine| !engine.modified().is_empty() || engine.project_modified() || engine.drc_rules_modified())
}

fn is_open(session: &Session, asked: &str) -> bool {
    session.opened.as_deref().is_some_and(|opened| same_project(opened, &kelvin_ax::ax::design_file(Path::new(asked)).unwrap_or_else(|| asked.into())))
}

fn open_local(session: &mut Session, _: &str, args: Value) -> Result<ToolOutput, String> {
    let unsaved = has_unsaved(session);
    let digest = if unsaved && args["discard"] != true {
        if !args["path"].as_str().is_some_and(|asked| is_open(session, asked)) {
            return Err(UNSAVED.to_owned());
        }
        let mut digest = local_call(session, "summary", json!({}))?;
        digest.text = format!("note: this is the open design with its unsaved changes; discard: true reads the files again\n{}", digest.text);
        digest
    } else {
        agent_open(session, "open", json!({ "path": args["path"] }))?
    };
    open_more(session, local_call, &args, digest)
}

fn open_remote(remote: &mut Remote, _: &str, args: Value) -> Result<ToolOutput, String> {
    let digest = forward(remote, "summary", json!({}))?;
    open_more(remote, forward, &args, digest)
}

fn open_more<S>(state: &mut S, inner: Inner<S>, args: &Value, mut digest: ToolOutput) -> Result<ToolOutput, String> {
    if let Some(focus) = args["focus"].as_str() {
        let detail = inner(state, "summary", json!({ "of": focus }))?;
        digest.text = format!("{}\n{}", digest.text, detail.text);
    }
    if args["check"].as_bool() == Some(true) {
        let erc = args["erc"].as_bool() == Some(true);
        let report = inner(state, "check", if erc { json!({ "erc": true }) } else { json!({}) })?;
        digest.text = format!("{}\n{}", digest.text, report.text);
    }
    Ok(digest)
}

fn answer_of(output: ToolOutput) -> Answer {
    Answer { text: output.text, png_base64: output.png_base64 }
}

fn output_of(answer: Answer) -> ToolOutput {
    ToolOutput { text: answer.text, png_base64: answer.png_base64 }
}

fn do_local(session: &mut Session, _: &str, mut args: Value) -> Result<ToolOutput, String> {
    if let Some(path) = args.as_object_mut().and_then(|given| given.remove("path")).filter(|path| !path.is_null()) {
        let path = path.as_str().ok_or("do: path is the text of a file or folder path")?;
        if !is_open(session, path) {
            if has_unsaved(session) {
                return Err(UNSAVED.to_owned());
            }
            agent_open(session, "open", json!({ "path": path }))?;
        }
    }
    do_tool::run(session, |session, tool, args| local_call(session, tool, args).map(answer_of), args).map(output_of)
}

fn do_remote(remote: &mut Remote, _: &str, args: Value) -> Result<ToolOutput, String> {
    do_tool::run(remote, |remote, tool, args| forward(remote, tool, args).map(answer_of), args).map(output_of)
}
