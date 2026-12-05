use serde_json::{Value, json};

pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    pub schema: fn() -> Value,
}

pub const SCRIPTED: [&str; 2] = ["find", "query"];

pub const TOOLS: [ToolDef; 10] = [
    ToolDef {
        name: "summary",
        description: "The open design at a glance: board, layers, counts, unrouted, DRC and ERC totals, sheets. `of` details one part (U1), pad (U1.3), net, symbol or `id:<uuid>`. Lengths are mm; `next` hints run as written.",
        schema: summary_schema,
    },
    ToolDef {
        name: "find",
        description: "Lists the parts, symbols, pads, nets, tracks, vias or zones that match every filter given, nearest first with `near`. A filter that does not apply to the kind is refused: symbols take ref and value, zones no ref or value. `ref` on nets, tracks and vias means those on the part's pads. With `near` and no `kind`, lists every kind around the target. Tracks, vias and zones carry an `id`; other kinds show it when `fields` asks.",
        schema: find_schema,
    },
    ToolDef {
        name: "check",
        description: "Runs DRC on the board, a box, the area around `near`, or `parts`; ERC with `erc: true`. Violations come grouped by rule and numbered, with position, items and a fix hint. Scoped checks skip 18 board-wide rules.",
        schema: check_schema,
    },
    ToolDef {
        name: "render",
        description: "Draws the board or a schematic sheet as a PNG. `focus` crops to a part, pad, net, symbol or `id:<uuid>` and highlights it; `violation` to a numbered violation of the last check; `box` to an area.",
        schema: render_schema,
    },
    ToolDef {
        name: "edit",
        description: "Runs engine commands that a script cannot, such as ones that write files (part.import, project.create), as one undo step. Names and lengths as in `execute`; `preview: true` changes nothing.",
        schema: edit_schema,
    },
    ToolDef { name: "query", description: "Runs a read-only engine query by name, such as one that `search` lists with `via: query`. Ids and lengths in `args` are read as in `edit`.", schema: query_schema },
    ToolDef {
        name: "search",
        description: "Finds engine commands (for kelvin.apply), queries and the kelvin API of `execute` by words; one line each with its signature. Separate needs with `;` or `,`. An exact name, or `detail: true` (a hit per need), explains the arguments.",
        schema: search_schema,
    },
    ToolDef {
        name: "open",
        description: "Opens a .kicad_pro, .kicad_sch or .kicad_pcb file and returns its summary. Unsaved changes to the open design are dropped.",
        schema: open_schema,
    },
    ToolDef { name: "save", description: "Writes each changed document as KiCad writes it.", schema: save_schema },
    ToolDef { name: "undo", description: "Takes back the last change; with `redo: true`, makes it again.", schema: undo_schema },
];


fn mm_box() -> Value {
    json!({ "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 4, "description": "[x1, y1, x2, y2] mm." })
}

fn place() -> Value {
    json!({ "type": ["string", "array"], "items": { "type": "number" }, "description": "A name, or [x, y] mm." })
}

fn object(properties: Value, required: &[&str]) -> Value {
    let mut schema = json!({ "type": "object", "properties": properties });
    if !required.is_empty() {
        schema["required"] = json!(required);
    }
    schema
}

fn summary_schema() -> Value {
    object(json!({ "of": { "type": "string", "description": "A part, pad, net, symbol or `id:<uuid>`." } }), &[])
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
        }),
        &[],
    )
}

fn check_schema() -> Value {
    object(
        json!({
            "erc": { "type": "boolean" },
            "box": mm_box(),
            "near": place(),
            "radius": { "type": "number", "description": "mm around `near`. Default 5." },
            "parts": { "type": "array", "items": { "type": "string" } },
            "per_rule": { "type": "integer", "minimum": 0, "description": "Default 3." },
        }),
        &[],
    )
}

fn render_schema() -> Value {
    object(
        json!({
            "view": { "enum": ["board", "schematic"], "description": "Default board." },
            "focus": { "type": "string" },
            "violation": { "type": "integer", "minimum": 1 },
            "box": mm_box(),
            "sheet": { "type": "string", "description": "Page number." },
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
                "items": object(json!({ "command": { "type": "string" }, "args": { "type": "object" } }), &["command"]),
            },
            "preview": { "type": "boolean" },
        }),
        &["calls"],
    )
}

fn query_schema() -> Value {
    object(json!({ "name": { "type": "string" }, "args": { "type": "object" }, "limit": { "type": "integer", "minimum": 1, "description": "Items kept per list. Default 50." } }), &["name"])
}

fn search_schema() -> Value {
    object(json!({ "query": { "type": "string" }, "detail": { "type": "boolean", "description": "List every argument of each result." }, "limit": { "type": "integer", "minimum": 1, "description": "Default 8." } }), &["query"])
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
