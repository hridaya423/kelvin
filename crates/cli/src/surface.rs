use std::path::Path;

use kelvin_ax::do_tool::{self, Answer};
use serde_json::{Value, json};

use crate::mcp::{Tool, ToolOutput};
use crate::session::{Remote, Session, agent_open, agent_tools, forward};

pub(crate) const INSTRUCTIONS: &str = "Kelvin edits KiCad 10 designs: open the file (the digest names the board, layers, counts, pours, net classes, reference ranges and sheets), then do one job per call, then save in the same call.\n\
do takes code (a JavaScript body: read, change, return a short answer), or plan (engine commands in order), or undo. It returns what changed and the DRC and ERC rules that got worse or better; save: true writes the files when no new error appeared; preview: true changes nothing.\n\
In code every kelvin.* call is synchronous and returns plain data (no await, .then or .catch). find kinds: part, symbol, pad, net, track, via, zone. Names: R1, U3.14 (or U3:14), +3V3, F.Cu, or a #handle from a result (any item, also an unnamed track). find, summary and drc take mm; apply and query whole nm or mm(1.27). Names in one apply are read before it runs: place in one apply, route in the next. A hint that names find, summary or check means kelvin.find, kelvin.summary or kelvin.drc in code.\n\
One call does each of these jobs (search \"name\" shows the arguments); do not write your own algorithm for them:\n\
- place: board.place_footprint {footprint, at, reference, value, nets:{\"1\":\"VCC\"}, side:\"back\"}; route: board.route {from:\"C50.1\", to:\"U2.14\", net}; pair: board.route_diff_pair {from:\"J1:2\", to:\"U1:30\", gap}; then zone.fill\n\
- stitching vias: board.stitch_vias {net, spacing, offset}; swap a footprint: board.exchange_footprints {mode:\"change\", match:\"reference\", pattern, footprint}\n\
- schematic: schematic.annotate, wire.add, field.set; board from schematic: board.update_from_schematic; copy a channel: board.repeat_layout, or one sheet to another: board.repeat_sheet {from_sheet, to_sheet, offset}\n\
- review: kelvin.query(\"design.audit\", {check:\"rail_mismatch\", net}) lists pins whose schematic and board nets differ, {check:\"missing_3d\"} parts without a model; check a change: kelvin.drc.local({parts:[\"C50\"]})\n\
- board-house package (Gerbers, drill, BOM, placement, top and bottom pictures): kelvin.export.fab({house, folder}), whose CSVs are in that house's format; plain CSVs come from the shell: kelvin sch export bom, kelvin pcb export pos --format csv; studio picture: kelvin.export.render3d; KiCad's 3D render: shell kelvin pcb render";

type Inner<S> = fn(&mut S, &str, Value) -> Result<ToolOutput, String>;

const OPEN: &str = "Opens a .kicad_pro, .kicad_sch or .kicad_pcb and returns its digest: board, layers, counts, pours, net classes, reference ranges, sheets, unrouted. `focus` adds one part, pad, net or symbol; `check` adds the violations (DRC, or ERC with `erc`). Lengths are mm.";

const DO: &str = "Changes the design in one call; give one of code, plan, plugin or undo. `code` is a JavaScript body that runs with the kelvin.* API (synchronous; `search` finds calls; return a short answer). `plan` is engine commands in order, each one seeing the names the earlier ones made. After a change it runs DRC and ERC (verify narrows the report, none skips) and returns the rules that got worse or better, with new violations as #handles that any name argument takes. `save: true` writes only when the unsaved changes add no error and leave the design rules as they were; verify none writes unchecked. `preview: true` changes nothing.";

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

fn do_schema() -> Value {
    object(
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
    )
}

pub(crate) fn tools() -> Vec<Tool<Session>> {
    let mut kept: Vec<Tool<Session>> = agent_tools().into_iter().filter(|tool| matches!(tool.name.as_str(), "render" | "search")).collect();
    let mut tools = vec![
        Tool { name: "open".to_owned(), description: OPEN.to_owned(), input_schema: open_schema(), call: open_local },
        Tool { name: "do".to_owned(), description: DO.to_owned(), input_schema: do_schema(), call: do_local },
    ];
    tools.append(&mut kept);
    tools
}

pub(crate) fn attached() -> Vec<Tool<Remote>> {
    let attach_open = object(json!({ "focus": { "type": "string" }, "check": { "type": "boolean" }, "erc": { "type": "boolean" } }), &[]);
    let mut tools = vec![
        Tool { name: "open".to_owned(), description: "The digest of the design the app has open: board, layers, counts, pours, net classes, reference ranges, sheets, unrouted. `focus` adds one part, pad, net or symbol; `check` adds the violations.".to_owned(), input_schema: attach_open, call: open_remote },
        Tool { name: "do".to_owned(), description: format!("{DO} Attached: a change is a proposal, and the call returns when the user accepts or rejects it."), input_schema: do_schema(), call: do_remote },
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

fn open_local(session: &mut Session, _: &str, args: Value) -> Result<ToolOutput, String> {
    let unsaved = session.engine.as_ref().is_some_and(|engine| !engine.modified().is_empty());
    let digest = if unsaved && args["discard"] != true {
        let same = session.opened.as_deref().zip(args["path"].as_str()).is_some_and(|(opened, asked)| same_project(opened, Path::new(asked)));
        if !same {
            return Err("the open design has unsaved changes. Save them (do {save: true}), take them back (do {undo: \"undo\"}), or open with discard: true to lose them".to_owned());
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

fn do_local(session: &mut Session, _: &str, args: Value) -> Result<ToolOutput, String> {
    let mut baseline = session.baseline.take();
    let answer = do_tool::run_with(session, |session, tool, args| local_call(session, tool, args).map(answer_of), &mut baseline, args);
    session.baseline = baseline;
    answer.map(output_of)
}

fn do_remote(remote: &mut Remote, _: &str, args: Value) -> Result<ToolOutput, String> {
    let mut baseline = remote.baseline.take();
    let answer = do_tool::run_with(remote, |remote, tool, args| forward(remote, tool, args).map(answer_of), &mut baseline, args);
    remote.baseline = baseline;
    answer.map(output_of)
}
