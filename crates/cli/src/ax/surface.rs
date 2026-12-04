use serde_json::{Value, json};

pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    pub schema: fn() -> Value,
}

pub const TOOLS: [ToolDef; 10] = [
    ToolDef {
        name: "summary",
        description: "State of the open design: board size, copper layers, counts of parts, nets and tracks, unrouted connections, DRC and ERC totals, sheets. With `of`, one part (U1), pad (U1.3; U1.#1 for an unnumbered pad), net (GND), symbol or `id:<uuid>` in detail. All lengths are mm. Replies are TOON with `next` hints that run as written.",
        schema: summary_schema,
    },
    ToolDef {
        name: "find",
        description: "Lists the parts, symbols, pads, nets, tracks, vias or zones that match every filter given, nearest first with `near`. A filter that does not apply to the kind is refused: symbols take ref and value, zones no ref or value. `ref` on nets, tracks and vias means those on the part's pads. With `near` and no `kind`, lists every kind around the target. Tracks, vias and zones carry an `id`; other kinds show it when `fields` asks.",
        schema: find_schema,
    },
    ToolDef {
        name: "check",
        description: "Runs DRC on the whole board, a box, the area around a target, or named parts; ERC with `erc: true`. Groups violations by rule, numbered, with position, items and a fix hint. A box or `near` check reports all the whole-board check finds in the area, plus violations of items crossing it up to 1 mm outside; `parts`, all of the parts' violations. Scoped checks skip 18 board-wide rules and do not stop at KiCad's 199 per rule (`capped`).",
        schema: check_schema,
    },
    ToolDef {
        name: "render",
        description: "Draws the board or a schematic sheet as a PNG. `focus` crops to a part, pad, net, symbol or `id:<uuid>` and highlights it, `violation` to a numbered violation of the last check and all of its items, `box` to an area. `annotate` draws refs, nets, DRC markers or the ratsnest on the board.",
        schema: render_schema,
    },
    ToolDef {
        name: "edit",
        description: "Applies engine commands as one undoable change. Where a command takes an id, pass a name (U1, U1.3, `id:<uuid>`); a part that is also a symbol means its footprint unless written sch:U1. Lengths are mm as bare numbers, or a string with a unit (\"10mil\", \"0.1in\"). `preview: true` reports the change without making it. `search` finds commands and their arguments.",
        schema: edit_schema,
    },
    ToolDef { name: "query", description: "Runs a read-only engine query by name, such as one that `search` lists with `via: query`. Ids and lengths in `args` are read as in `edit`.", schema: query_schema },
    ToolDef {
        name: "search",
        description: "Finds engine commands (for `edit`) and queries (for `query`) by words: names and one line each. An exact name, or `detail: true`, lists the arguments.",
        schema: search_schema,
    },
    ToolDef {
        name: "open",
        description: "Opens a .kicad_pro, .kicad_sch or .kicad_pcb file and returns its summary. Unsaved changes to the open design are dropped.",
        schema: open_schema,
    },
    ToolDef { name: "save", description: "Writes each changed document as KiCad writes it.", schema: save_schema },
    ToolDef { name: "undo", description: "Takes back the last change; with `redo: true`, makes it again. Attached to the app, only the agent's own last change.", schema: undo_schema },
];

fn format() -> Value {
    json!({ "enum": ["toon", "json"], "description": "Default toon." })
}

fn mm_box() -> Value {
    json!({ "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 4, "description": "[x1, y1, x2, y2] in mm." })
}

fn place() -> Value {
    json!({ "type": ["string", "array"], "items": { "type": "number" }, "description": "A part, pad, net or `id:<uuid>`, or [x, y] in mm." })
}

fn object(properties: Value, required: &[&str]) -> Value {
    let mut schema = json!({ "type": "object", "properties": properties, "additionalProperties": false });
    if !required.is_empty() {
        schema["required"] = json!(required);
    }
    schema
}

fn summary_schema() -> Value {
    object(json!({ "of": { "type": "string", "description": "A part, pad, net, symbol or `id:<uuid>`." }, "format": format() }), &[])
}

fn find_schema() -> Value {
    object(
        json!({
            "kind": { "enum": ["part", "symbol", "pad", "net", "track", "via", "zone"], "description": "Default part." },
            "ref": { "type": "string", "description": "Reference glob, such as R* or U1?, or an `id:<uuid>`." },
            "value": { "type": "string", "description": "Value glob." },
            "net": { "type": "string", "description": "Net name glob." },
            "layer": { "type": "string", "description": "Such as F.Cu." },
            "near": place(),
            "radius": { "type": "number", "description": "mm around `near`. Default 5." },
            "box": mm_box(),
            "fields": { "type": "array", "items": { "type": "string" }, "description": "Columns; an unknown name lists the choices." },
            "limit": { "type": "integer", "minimum": 1, "description": "Default 50." },
            "format": format(),
        }),
        &[],
    )
}

fn check_schema() -> Value {
    object(
        json!({
            "erc": { "type": "boolean", "description": "ERC on the schematic instead of DRC." },
            "review": { "type": "boolean", "description": "Design review instead of DRC." },
            "checks": { "type": "array", "items": { "type": "string" }, "description": "Review: of decoupling, pairs, thermal, crystal, power." },
            "pin": { "type": "boolean", "description": "Review: pin shown findings." },
            "box": mm_box(),
            "near": place(),
            "radius": { "type": "number", "description": "mm around `near`. Default 5." },
            "parts": { "type": "array", "items": { "type": "string" }, "description": "Parts, pads or `id:<uuid>` items; keeps the violations they take part in." },
            "per_rule": { "type": "integer", "minimum": 0, "description": "Violations listed per rule. Default 3." },
            "format": format(),
        }),
        &[],
    )
}

fn render_schema() -> Value {
    object(
        json!({
            "view": { "enum": ["board", "schematic"], "description": "Default board, or the schematic when there is no board." },
            "focus": { "type": "string", "description": "A part, pad, net, symbol or `id:<uuid>`." },
            "violation": { "type": "integer", "minimum": 1, "description": "A number from the last check." },
            "box": mm_box(),
            "sheet": { "type": "string", "description": "Schematic page number. Default the sheet of `focus`, or the root." },
            "annotate": { "type": "array", "items": { "enum": ["refs", "nets", "drc", "ratsnest"] } },
            "size": { "type": "integer", "minimum": 64, "maximum": 4096, "description": "Pixels on the long side. Default 1024." },
        }),
        &[],
    )
}

fn edit_schema() -> Value {
    object(
        json!({
            "calls": {
                "type": "array",
                "minItems": 1,
                "items": object(json!({ "command": { "type": "string" }, "args": { "type": "object", "description": "Lengths in mm, or strings with a unit." } }), &["command"]),
            },
            "preview": { "type": "boolean" },
            "format": format(),
        }),
        &["calls"],
    )
}

fn query_schema() -> Value {
    object(json!({ "name": { "type": "string" }, "args": { "type": "object" }, "limit": { "type": "integer", "minimum": 1, "description": "Items kept per list. Default 50." }, "format": format() }), &["name"])
}

fn search_schema() -> Value {
    object(json!({ "query": { "type": "string" }, "detail": { "type": "boolean", "description": "List every argument of each result." }, "limit": { "type": "integer", "minimum": 1, "description": "Default 8." }, "format": format() }), &["query"])
}

fn open_schema() -> Value {
    object(json!({ "path": { "type": "string" } }), &["path"])
}

fn save_schema() -> Value {
    object(json!({}), &[])
}

fn undo_schema() -> Value {
    object(json!({ "redo": { "type": "boolean" } }), &[])
}
