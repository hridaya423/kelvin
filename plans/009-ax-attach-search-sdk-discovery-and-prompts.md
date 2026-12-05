# Plan 009: Fix attached `search` docs, `kelvin.d.ts` SDK discovery, stale agent prompts/hints, truncation mismatch, pad-by-UUID roundtrip, and `droid` install

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report — do not improvise. When done, update the status row for this plan
> in `plans/README.md` — unless a reviewer dispatched you and told you they
> maintain the index.
>
> **Drift check (run first)**:
> `git diff --stat 7a14361b8..HEAD -- crates/app/src/shell/attach.rs crates/app/src/shell/agentbar/agents.rs crates/plugins/kelvin.d.ts crates/plugins/src/reference.rs crates/plugins/src/host.rs crates/plugins/src/report.rs crates/cli/src/codemode.rs crates/cli/src/session.rs crates/cli/src/ax/install.rs crates/engine/src/ax/summary.rs`
> If any in-scope file changed since this plan was written, compare the
> "Current state" excerpts against the live code before proceeding; on a
> mismatch, treat it as a STOP condition.

## Status

- **Priority**: P0
- **Effort**: M
- **Risk**: LOW
- **Depends on**: Plan 001 (if editing `attach.rs` / `session.rs` / `host.rs`, run after Plan 001 merges to avoid trivial merge conflicts)
- **Category**: reliability
- **Planned at**: commit `7a14361b8`, 2026-12-05

## Why this matters

External and in-app agents hit 8 concrete AX friction bugs that waste turns, cause wrong tool calls, and hide live SDK capabilities:

1. **Attached `search` misses all JS SDK and shell docs (`crates/app/src/shell/attach.rs:463-465`)**: Standalone `Session::new` (`crates/cli/src/session.rs:30-32`) loads `engine_docs()` + `plugin_tools::docs()` + `shell_docs()`. Attached `agent_start` (`attach.rs:464`) ONLY loads `engine_docs()`, so an agent attached to the live GUI gets 0 hits when searching `kelvin.board.*`, `kelvin.export.*`, `kelvin.panel.*`, `execute`, or CLI workflows.
2. **Missing `export: KelvinExport` in `crates/plugins/kelvin.d.ts:224-241` & broken namespace parser in `crates/plugins/src/reference.rs:79-91`**: `reference.rs:83-87` infers the owner prefix from raw leading-space count (`0 => ""`, `2 => "kelvin."`, `_ => "kelvin.board."`), mislabeling any 4-space-indented method under `const blender`, `const panel`, `const parts`, or `const export` as `kelvin.board.<method>`! And `export` is missing from `namespace kelvin`.
3. **Misleading unit brief in `crates/app/src/shell/agentbar/agents.rs:9`**: `BRIEF` states `"lengths are mm"` without clarifying that `execute` JS scripts take integer nanometres (`mm(1.5)` / `toMm(x)`) while MCP facade tools (`summary`, `check`, `render`, `find`) take millimetres — causing first-attempt float errors in `execute`.
4. **Stale `argument_hint` in `crates/plugins/src/host.rs:381-391`**: Line 390 tells agents `kelvin.footprint("U1").id` and `kelvin.items({kind, box})` (outdated pre-v0.2 API names — verify actual names in `kelvin.d.ts` / `prelude.js`, e.g., `kelvin.board.footprint("U1").id` / `kelvin.find(...)`).
5. **Double JSON serialization & 24 KB vs 3 KB truncation contradiction (`crates/plugins/src/report.rs:9,33`, `crates/cli/src/codemode.rs:147,171-190`, `crates/plugins/kelvin.d.ts:15`)**: `kelvin.d.ts:15` promises `"A result over 24 KB comes back cut"`, `report.rs:9` cuts at `24_000` bytes (converting to `result_start`), and then `codemode.rs:147,171` immediately re-serializes `result.to_string()` up to 6 times (`[20, 10, 5, 3, 1]`) and cuts at `3_000` bytes! Agents cannot rely on the documented budget and waste CPU re-serializing large payloads.
6. **Pad-by-UUID roundtrip failure in `crates/engine/src/ax/summary.rs:341-345`**: `inspect` resolves `id:<uuid>` / bare UUID of a pad to `let name = pad_label(&board.footprints[footprint as usize], pad as usize); return inspect(engine, names, &name);` — which fails or hits the wrong pad if two footprints share a reference or a footprint has multiple pads with the same pad number (e.g. multiple GND thermal pads `"0"` or `""`), or loops if `pad_label` is unparseable! Inspecting a pad UUID should directly construct `PadFacts` from `(footprint, pad)` without re-parsing by string name.
7. **Over-broad `PROPOSAL_NOTE` in `crates/cli/src/session.rs:129-137`**: Line 137 appends `PROPOSAL_NOTE` ("creates a proposal on the canvas...") to ALL `EXTENSIONS` tools unconditionally, including `plugin` read-only actions (`list`, `info`, `test`) and `execute` with `preview: true`.
8. **Missing `"droid"` installer target in `crates/cli/src/ax/install.rs:9-14`**: `agentbar/agents.rs:21-25` explicitly supports `Like::Droid` alongside Claude and Codex, yet `kelvin mcp --install droid` fails with `"no client is named droid"`.

## Current state

Current code excerpts:

```rust
// crates/app/src/shell/attach.rs:462-466
    fn agent_start(&mut self, tool: &str, args: Value, reply: Sender<Result<Value, String>>) {
        if self.agents.docs.is_empty() {
            self.agents.docs = engine_docs();
        }
```

```rust
// crates/plugins/src/reference.rs:79-91
pub fn docs() -> Vec<Doc> {
    api_blocks()
        .map(|(name, block)| {
            let text: Vec<&str> = block.lines().map(|line| line.trim().trim_start_matches("/**").trim_start_matches('*').trim_end_matches("*/").trim()).filter(|line| !line.is_empty() && *line != "/").collect();
            let owner = match block.len() - block.trim_start().len() {
                0 => "",
                2 => "kelvin.",
                _ => "kelvin.board.",
            };
            Doc { name: format!("{owner}{name}"), via: "execute", about: text.join(" "), args: Vec::new() }
        })
        .collect()
}
```

```rust
// crates/app/src/shell/agentbar/agents.rs:9
pub const BRIEF: &str = "You work inside Kelvin, a PCB editor, on the design the user has open. Reach it only through the kelvin tools. Name parts U1, pads U1.3, nets +3V3, layers F.Cu; lengths are mm. Each edit call becomes one proposal that the user sees on the canvas and accepts or rejects; the call returns when they decide. Answer in two or three plain sentences.";
```

```rust
// crates/plugins/src/host.rs:381-391
fn argument_hint(cause: &str, args: &Value) -> Option<String> {
    if cause.contains("expected an integer, found") && cause.rsplit("found ").next().is_some_and(|found| found.contains('.')) {
        return Some("kelvin.query takes lengths and positions in integer nanometres: write mm(117.5), not 117.5".to_string());
    }
    if !(cause.contains("is not a UUID") || cause.contains("no item has id")) {
        return None;
    }
    let is_uuid = |text: &str| text.len() == 36 && text.bytes().filter(|&b| b == b'-').count() == 4;
    let named = args.as_object()?.values().flat_map(|value| value.as_array().cloned().unwrap_or_else(|| vec![value.clone()])).find_map(|value| value.as_str().filter(|text| !is_uuid(text)).map(str::to_string))?;
    Some(format!("ids are UUIDs, not references or prefixed names: kelvin.footprint({named:?}).id gives a footprint's id, kelvin.items({{kind, box}}) any item's"))
}
```

```rust
// crates/engine/src/ax/summary.rs:341-345
    if let Some(item) = id_of(target).and_then(|uuid| engine.board_item(&uuid)) {
        if let crate::pcb::expr::item::ItemId::Pad { footprint, pad } = item {
            let name = pad_label(&board.footprints[footprint as usize], pad as usize);
            return inspect(engine, names, &name);
        }
```

```rust
// crates/cli/src/ax/install.rs:9-14
    match client {
        "claude-code" => with_skill(&home.join(".claude/skills/kelvin/SKILL.md"), skill, force, &["claude", "mcp", "add", "--scope", "user", "kelvin", "--", exe, "mcp"]),
        "codex" => with_skill(&home.join(".agents/skills/kelvin/SKILL.md"), skill, force, &["codex", "mcp", "add", "kelvin", "--", exe, "mcp"]),
        "cursor" => Ok(vec![cursor(&home.join(".cursor/mcp.json"), exe)?]),
        other => Err(AxError::argument("--install", format!("no client is named {other}"), "pass claude-code, codex or cursor")),
    }
```

Repo conventions to follow:
- **No comments** in Rust code (`xtask comments`). (TypeScript `.d.ts` comments in `kelvin.d.ts` are parsed by `reference.rs` and are NOT checked by `xtask comments`.)
- Keep tool descriptions concise to minimize MCP system-prompt token overhead.

## Commands you will need

| Purpose | Command | Expected on success |
| --- | --- | --- |
| Check engine + plugins + cli + app | `~/kelvin-build/lane-cargo <lane> check -p kelvin-engine -p kelvin-plugins -p kelvin-cli -p kelvin-app` | exit 0, 0 errors |
| Comment gate | `~/kelvin-build/lane-cargo <lane> xtask comments` | exit 0, 0 violations |
| Engine AX tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-engine ax::` | all pass |
| Plugins tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-plugins` | all pass |
| CLI tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-cli` | all pass |
| App attach/agentbar tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app agent` | all pass |

## Scope

**In scope** (the only files you should modify):
- `crates/app/src/shell/attach.rs` (lines 462–466 doc initialization + imports)
- `crates/app/src/shell/agentbar/agents.rs` (line 9 `BRIEF`)
- `crates/plugins/kelvin.d.ts`
- `crates/plugins/src/reference.rs`
- `crates/plugins/src/host.rs` (lines 381–391 `argument_hint` only)
- `crates/plugins/src/report.rs`
- `crates/cli/src/codemode.rs`
- `crates/cli/src/session.rs` (lines 129–137 `PROPOSAL_NOTE` scoping only)
- `crates/cli/src/ax/install.rs`
- `crates/engine/src/ax/summary.rs` (lines 320–355 pad inspection)

**Out of scope** (do NOT touch):
- `crates/app/src/shell/attach.rs:173-217` TCP auth (Plan 001)
- `crates/app/src/shell/attach.rs:659-756` ghost offloading (Plan 006)
- `crates/cli/src/ax/surface.rs` 9-tool MCP reduction (Plan 010)
- `crates/plugins/src/policy.rs` (Plan 010)

## Git workflow

- Branch: `lane/p009-ax-docs-sdk` from `v02`
- Commit per logical step; no comments in Rust code; do not push/merge into `v02`

## Steps

### Step 1: Load full docs (`engine_docs` + `plugin_tools::docs` + `shell_docs`) in `attach.rs`

1. Check `crates/cli/src/lib.rs` (or `crates/cli/src/plugin_tools.rs` / `crates/cli/src/codemode.rs`) to see which `docs()` functions are public from `kelvin_cli` (note `crates/cli/src/session.rs:30-32` uses `engine_docs()`, `plugin_tools::docs()`, and `kelvin_cli::cli::shell_docs()`).
2. Expose a single shared helper `pub fn all_docs() -> Vec<Doc>` in `kelvin_cli` (or call `engine_docs()`, `kelvin_cli::codemode::docs()`, `kelvin_cli::cli::shell_docs()` — verify whether `plugin_tools::docs()` wraps `codemode::docs()`).
3. Update both `crates/cli/src/session.rs:30-32` and `crates/app/src/shell/attach.rs:463-465` to call that exact same doc builder so standalone MCP and attached GUI MCP expose identical `search` coverage.
   - **Verify**: Add/run a test asserting `search(&docs, "stitchPlan", ...)` and `search(&docs, "export", ...)` return hits in attached mode.

### Step 2: Add `export: KelvinExport` to `kelvin.d.ts` and fix `reference.rs` namespace parser

1. Read `crates/plugins/src/prelude.js` and `crates/plugins/src/host.rs` to verify every method and signature on `kelvin.export` (e.g., `fab`, `ibom`, `model`, etc.) and any other namespace (`kelvin.blender`, `kelvin.parts`, `kelvin.panel`, `kelvin.drc`, `kelvin.board`).
2. Add `interface KelvinExport { ... }` and `const export: KelvinExport;` (or inline `const export: { ... };` matching `blender` and `panel`) inside `declare namespace kelvin` in `crates/plugins/kelvin.d.ts` with accurate JSDoc blocks.
3. Read `crates/plugins/src/reference.rs:1-95` completely to inspect `api_blocks()`.
4. Replace the naive indentation heuristic (`0 => ""`, `2 => "kelvin."`, `_ => "kelvin.board."`) in `reference.rs:83-88` with a lightweight brace-depth / scope tracker over `kelvin.d.ts` lines:
   - Track the active `namespace <name> {` and `const <name>: {` stack as lines are scanned.
   - Emit exact qualified names: top-level functions (`mm`, `mil`, `toMm`, `toMil`), `kelvin.<fn>`, `kelvin.board.<fn>`, `kelvin.drc.<fn>`, `kelvin.blender.<fn>`, `kelvin.panel.<fn>`, `kelvin.export.<fn>`, `kelvin.parts.<fn>`, etc.
   - **Verify**: Unit test in `crates/plugins/src/reference.rs` asserts:
     - `kelvin.blender.open` is emitted as `"kelvin.blender.open"` (NOT `"kelvin.board.open"`).
     - `kelvin.panel.plan` and `kelvin.panel.write` are emitted as `"kelvin.panel.plan"` / `"kelvin.panel.write"`.
     - `kelvin.export.*` methods appear with `"kelvin.export."` prefix.
     - No doc entry has a wrong `"kelvin.board."` prefix for a non-board member.

### Step 3: Fix `BRIEF` in `agentbar/agents.rs` and stale `argument_hint` in `plugins/host.rs`

1. In `crates/app/src/shell/agentbar/agents.rs:9`, update `BRIEF` to accurately state units and proposal behavior without bloating tokens:
   - Clarify: MCP tools (`summary`, `check`, `render`) use mm; `execute` JS scripts use integer nm via `mm(1.5)` / `toMm(x)`. State that mutating `execute` / `edit` calls become one proposal on the canvas.
2. Read `crates/plugins/src/prelude.js` to confirm the exact current helper names for looking up footprints and items in JS scripts (e.g. `kelvin.board.footprint(ref)` vs `kelvin.find(...)`).
3. Update `crates/plugins/src/host.rs:381-391` so `argument_hint` quotes the **exact real live API names** from `kelvin.d.ts` / `prelude.js` (and cover both `kelvin.query` and `kelvin.apply` when floats are passed where integer nm is expected).
   - **Verify**: Unit test in `crates/plugins/src/host.rs` verifies `argument_hint` references real symbols present in `kelvin.d.ts`.

### Step 4: Unify truncation limit and eliminate redundant JSON serialization in `report.rs` / `codemode.rs` / `kelvin.d.ts`

1. Read `crates/plugins/src/report.rs` and `crates/cli/src/codemode.rs:145-210`.
2. Decide on a single source-of-truth truncation contract:
   - Keep MCP reply target compact (`REPLY_RESULT_BYTES = 3_000` or `4_000` bytes for `execute` tool replies so agents don't burn context tokens, OR expose a clear configurable limit passed into `kelvin_plugins::outcome_with_limit(ran, limit)`).
   - Update `crates/plugins/kelvin.d.ts:15` to state the **exact** limit accurately (e.g., `"A result over 3 KB in execute (24 KB in plugins) comes back cut, with its size."`).
3. Eliminate double serialization in `codemode.rs:171-190`:
   - In `codemode::answer`, build the compacted `result` ONCE before calling `outcome` (or pass the byte budget into a single helper in `report.rs` that does structured `cut(value, keep)` instead of `report.rs` first serializing to 24 KB + slicing `result_start` and then `codemode.rs` re-serializing `result.to_string()` up to 6 times).
   - Estimate/measure size via a counting `std::io::Write` sink (`CountWriter`) with early bail-out once `written > limit` so a 5 MB returned array does NOT allocate a 5 MB `String` just to learn `len > 3000`!
   - **Verify**: Unit tests in `crates/cli/src/codemode.rs` and `crates/plugins/src/report.rs` verify small results pass through unchanged, large arrays/strings compact cleanly within the byte budget in a single pass, and `result_bytes` reports the true size.

### Step 5: Fix pad-by-UUID roundtrip in `crates/engine/src/ax/summary.rs`

1. Read `crates/engine/src/ax/summary.rs:295-360`.
2. Extract a helper `fn pad_facts(board: &Board, footprint: usize, pad_index: usize, target: &str) -> (Inspected, Vec<Hint>)` that builds `PadFacts` directly from `&board.footprints[footprint]` and `&board.footprints[footprint].pads[pad_index]`.
3. Call `pad_facts` both from the named pad branch (lines 325–336) AND directly from the `ItemId::Pad { footprint, pad }` UUID branch (lines 342–345) — removing the fragile recursive `inspect(engine, names, &name)` call.
   - **Verify**: Unit test in `crates/engine/src/ax/summary.rs` creates a board with two footprints sharing a reference (or a footprint with two pads numbered `"1"` having different coordinates/UUIDs), calls `inspect` with the second pad's `id:<uuid>`, and asserts it returns the second pad's exact coordinates without error or mismatch.

### Step 6: Scope `PROPOSAL_NOTE` in `crates/cli/src/session.rs` and add `"droid"` to `crates/cli/src/ax/install.rs`

1. In `crates/cli/src/session.rs:129-137`:
   - Inspect `EXTENSIONS` tool names (`execute`, `plugin`).
   - Append a tailored note per tool rather than blindly slapping `PROPOSAL_NOTE` onto everything:
     - On `execute`: note that mutating runs (`preview` not true) become a canvas proposal; read-only or `preview: true` runs return immediately.
     - On `plugin`: note that `action: "run"` becomes a canvas proposal; `list`/`info`/`test` return immediately.
2. In `crates/cli/src/ax/install.rs:7-15`:
   - Check how Factory Droid configures MCP servers and skills (e.g. `~/.factory/skills/kelvin/SKILL.md` or `~/.agents/skills/kelvin/SKILL.md` and `droid mcp add kelvin ...` — check `crates/app/src/shell/agentbar/agents.rs` to see how Kelvin already launches `droid` and passes `--mcp-config` or skills).
   - Add the `"droid"` arm in `install()` and update the error hint on line 13 to `"pass claude-code, codex, droid or cursor"`.
   - Update CLI `--help` text if it enumerates `--install` clients (grep `claude-code.*codex.*cursor` across `crates/cli`).
   - **Verify**: Unit tests in `crates/cli/src/ax/install.rs` and `crates/cli/src/session.rs` pass.

## Test plan

- `crates/plugins/src/reference.rs`: test `docs()` covers `kelvin.blender.open`, `kelvin.panel.plan`, `kelvin.panel.write`, `kelvin.export.*`, `kelvin.board.*` with exact namespace prefixes.
- `crates/app/src/shell/attach.rs`: test attached `search` finds `kelvin.board.stitchPlan` and `kelvin.export` and shell docs.
- `crates/plugins/src/host.rs`: test `argument_hint` suggests valid API names from `kelvin.d.ts`.
- `crates/cli/src/codemode.rs`: test large-result compaction does not double-serialize or exceed `REPLY_RESULT_BYTES`.
- `crates/engine/src/ax/summary.rs`: test pad inspection by UUID works on duplicate pad numbers / duplicate references.
- `crates/cli/src/ax/install.rs`: test `"droid"` client dispatch and updated error hint.
- `~/kelvin-build/lane-cargo <lane> xtask comments` -> 0 violations.

## Done criteria

- Attached `search` returns engine, plugin SDK, and shell docs identically to standalone MCP.
- `kelvin.d.ts` documents `kelvin.export` and `reference.rs` emits accurate qualified names for every namespace.
- `BRIEF` and `argument_hint` accurately match v0.2 units and API names.
- Truncation budget is consistent across `kelvin.d.ts`, `report.rs`, and `codemode.rs` with single-pass bounded measurement.
- Inspecting any pad by `id:<uuid>` returns its exact `PadFacts`.
- `PROPOSAL_NOTE` is accurate per tool and `kelvin mcp --install droid` is supported.
- All tests and `xtask comments` pass.

## STOP conditions

- If `droid mcp add` CLI syntax differs from `claude mcp add` / `codex mcp add` and cannot be verified locally via `droid mcp --help`, STOP and check the exact CLI invocation or write `~/.factory/mcp.json` safely like `cursor()` does rather than guessing a broken CLI flag.
- If `kelvin_cli::plugin_tools` is only in the binary crate (`crates/cli/src/main.rs`) and not exported from `kelvin_cli` library (`crates/cli/src/lib.rs`), move the pure `docs()` builder into `kelvin_cli::codemode` or `kelvin_cli::ax` rather than duplicating code; if that introduces a cyclic crate dependency, STOP and report.

## Maintenance notes

- Whenever a new namespace is added to `crates/plugins/kelvin.d.ts`, the `reference.rs` parser test should automatically pick it up and assert no unknown/mislabeled `kelvin.board.*` fallback occurred.
