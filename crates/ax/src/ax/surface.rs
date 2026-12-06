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
        description: "The open design at a glance: board, layers, counts, unrouted, DRC and ERC totals, sheets. `of` details one part (U1), pad (U1.3), net or symbol. Lengths are mm; `next` hints run as written.",
        schema: summary_schema,
    },
    ToolDef {
        name: "find",
        description: "Lists the parts, symbols, pads, nets, tracks, vias or zones that match every filter given, nearest first with `near`. A filter that does not apply to the kind is refused: symbols take ref and value, zones no ref or value. `ref` on nets, tracks and vias means those on the part's pads. With `near` and no `kind`, lists every kind around the target. Tracks, vias and zones carry an `id`; other kinds show it when `fields` asks.",
        schema: find_schema,
    },
    ToolDef {
        name: "check",
        description: "DRC on the board, a `box`, `near` a target, or `parts`; ERC with `erc`; a design review with `review`. Violations by rule with place, items, fix hint; `box`/`near` add items crossing up to 1 mm out. Scoped checks skip 18 board-wide rules and pass KiCad's 199-per-rule cap (`capped`).",
        schema: check_schema,
    },
    ToolDef {
        name: "render",
        description: "Draws the board or a schematic sheet as a PNG. `focus` crops to a part, pad, net or symbol and highlights it; `violation` to a violation of the last check; `box` to an area.",
        schema: render_schema,
    },
    ToolDef {
        name: "edit",
        description: "Runs engine commands a script cannot, such as ones that write files (part.import), as one undo step. Names and lengths as in `execute`'s apply; `preview: true` changes nothing.",
        schema: edit_schema,
    },
    ToolDef { name: "query", description: "Runs a read-only engine query by name, such as one that `search` lists with `via: query`. Ids and lengths in `args` are read as in `edit`.", schema: query_schema },
    ToolDef {
        name: "search",
        description: "Finds engine commands, queries and kelvin API calls by words; one line each with its signature. Separate needs with `;` or `,`. An exact name, or `detail: true` (a hit per need), explains the arguments.",
        schema: search_schema,
    },
    ToolDef {
        name: "open",
        description: "Opens a .kicad_pro, .kicad_sch or .kicad_pcb and returns its summary; unsaved changes are dropped.",
        schema: open_schema,
    },
    ToolDef { name: "save", description: "Writes each changed document as KiCad writes it; a change to any sheet writes every sheet, as eeschema does.", schema: save_schema },
    ToolDef { name: "undo", description: "Takes back the last change; with `redo: true`, makes it again.", schema: undo_schema },
];


fn mm_box() -> Value {
    json!({ "type": "array", "items": { "type": "number" }, "description": "[x1, y1, x2, y2] mm." })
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
            "limit": { "type": "integer", "description": "Default 50." },
        }),
        &[],
    )
}

fn check_schema() -> Value {
    object(
        json!({
            "erc": { "type": "boolean" },
            "review": { "type": "boolean" },
            "checks": { "type": "array", "items": { "type": "string" }, "description": "Review: power, decoupling, crystal, pairs, thermal; `pin` adds pin findings." },
            "pin": { "type": "boolean" },
            "box": mm_box(),
            "near": place(),
            "radius": { "type": "number", "description": "mm around `near`. Default 5." },
            "parts": { "type": "array", "items": { "type": "string" }, "description": "Parts, pads or `id:<uuid>` items; keeps the violations they take part in." },
            "per_rule": { "type": "integer", "description": "Default 3." },
        }),
        &[],
    )
}

fn render_schema() -> Value {
    object(
        json!({
            "view": { "enum": ["board", "schematic"], "description": "Default board." },
            "focus": { "type": "string" },
            "violation": { "type": "integer" },
            "box": mm_box(),
            "sheet": { "type": "string", "description": "Page number." },
            "annotate": { "type": "array", "items": { "enum": ["refs", "nets", "drc", "ratsnest"] } },
            "size": { "type": "integer", "description": "Long side in px, at most 1000. Default 800." },
        }),
        &[],
    )
}

fn edit_schema() -> Value {
    object(
        json!({
            "calls": {
                "type": "array",
                "items": object(json!({ "command": { "type": "string" }, "args": { "type": "object" } }), &["command"]),
            },
            "preview": { "type": "boolean" },
        }),
        &["calls"],
    )
}

fn query_schema() -> Value {
    object(json!({ "name": { "type": "string" }, "args": { "type": "object" }, "limit": { "type": "integer", "description": "Items kept per list. Default 50." } }), &["name"])
}

fn search_schema() -> Value {
    object(json!({ "query": { "type": "string" }, "detail": { "type": "boolean", "description": "List every argument of each result." }, "limit": { "type": "integer", "description": "Default 8." } }), &["query"])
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
