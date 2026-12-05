# Plan 010: Fix StickHub QFN diff-pair routing, move capability metadata onto CommandDef/QueryDef, retire `edit` into 9-tool MCP, and run 3-repeat `bench-ax`

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report — do not improvise. When done, update the status row for this plan
> in `plans/README.md` — unless a reviewer dispatched you and told you they
> maintain the index.
>
> **Drift check (run first)**:
> `git diff --stat 7a14361b8..HEAD -- crates/engine/src/core/pcb_route_pair.rs crates/engine/src/router/pns_diff_pair/mod.rs crates/engine/src/core/commands.rs crates/engine/src/core/queries.rs crates/plugins/src/policy.rs crates/cli/src/ax/surface.rs crates/cli/src/session.rs crates/app/src/shell/attach.rs`
> If any in-scope file changed since this plan was written, compare the
> "Current state" excerpts against the live code before proceeding; on a
> mismatch, treat it as a STOP condition.

## Status

- **Priority**: P1
- **Effort**: L
- **Risk**: HIGH
- **Depends on**: Plan 001 (Mode::Park host gate) and Plan 009 (doc/hint cleanup)
- **Category**: reliability
- **Planned at**: commit `7a14361b8`, 2026-12-05

## Why this matters

Three high-impact AX & token-efficiency issues remain in `v0.2`:

1. **StickHub QFN hub-leg failure in `board.route_diff_pair` (`crates/engine/src/core/pcb_route_pair.rs:66-80`, `crates/engine/src/router/pns_diff_pair/mod.rs:571`)**: In KiCad's `buildDpContinuation` (`pns_diff_pair.cpp`), line 571 checks `(delta.x - delta.y).abs() < EPSILON` (`x == y` diagonal) and omits `(delta.x + delta.y).abs() < EPSILON` (`x == -y` diagonal — down-right / up-left!). When a diff pair leaves a QFN/hub heading diagonally along `x == -y`, no angled turning gateways are generated and the route refuses to turn. `pcb_route_pair.rs:72` currently only emits a long workaround hint telling the agent to manually move waypoints! Because `pns_diff_pair/mod.rs` is a KiCad port, we must respect `AGENTS.md` porting rules: either fix the routing orchestration in `pcb_route_pair.rs` (e.g. automatic small orthogonal/45° breakout waypoint or clean entry alignment when `heads_along_x_equals_y` stalls) OR get explicit orchestrator approval for a documented deviation in `docs/deviations.md` if modifying `pns_diff_pair/mod.rs:571`.
2. **Fragile string-guessing capability policy (`crates/plugins/src/policy.rs:106-138`)**: `policy.rs` guesses read permissions from `BOARD_GROUPS`/`SCHEMATIC_GROUPS` prefix lists and guesses file-system side effects by checking `FILE_ARGS = &["path", "file", "directory", "dir", "output"]` against arg names! Any new command with an arg named `dest` or `target_path` silently bypasses the policy, while a read-only query with a `file` filter string is falsely refused. Moving explicit capability metadata (`Capability` / `Access` flags) directly onto `CommandDef` and `QueryDef` makes the compiler enforce policy on every new command/query.
3. **Redundant 10th MCP tool `edit` (`crates/cli/src/ax/surface.rs:9-36`, `crates/cli/src/session.rs:129-137`)**: Every MCP turn pays schema tokens for `edit` even though `execute` already runs all engine commands as one undo step — `edit` only existed as a backdoor for commands `policy::refusal` blocked in scripts (like `part.import` which writes files). Once capabilities live on `CommandDef` and interactive agent `execute` (with `Mode::Park` approval from Plan 001) can run approved commands, `edit` can be added to `SCRIPTED` (retiring it from the default agent MCP surface -> **9 tools** total) while keeping backward compatibility in `--full-tools` / CLI!
4. **Hardened 3-repeat `bench-ax` validation**: Verify token counts, turn counts, and StickHub diff-pair routing pass rates with 3 clean repeats on `xtask bench-ax`.

## Current state

Current code excerpts:

```rust
// crates/engine/src/core/pcb_route_pair.rs:66-80
fn stopped(tool: &mut RouterTool, fixed_to: V2, target: V2) -> CommandError {
    let blocking = tool.head_failure().and_then(|failure| failure.blocking);
    let heading = tool.pair_fixed_end().filter(|(p, n)| heads_along_x_equals_y(*p - *n));
    tool.cancel();
    let blocked = blocking.map_or(String::new(), |item| format!(", blocked by item {}", item.uuid));
    let why = match heading {
        Some(_) => "; the pair reaches it heading diagonally down-right or up-left, and from that heading KiCad's diff pair router adds no turning gateways (buildDpContinuation in pns_diff_pair.cpp checks only the other diagonal), so no turn fits: put the waypoint where the pair arrives horizontally, vertically, or heading up-right or down-left",
        None => "",
    };
    CommandError::Refused(format!("the pair does not fit from [{}, {}] to [{}, {}]{blocked}{why}", fixed_to.x, fixed_to.y, target.x, target.y))
}

fn heads_along_x_equals_y(p_to_n: V2) -> bool {
    p_to_n.x != 0 && (p_to_n.x + p_to_n.y).abs() < 5
}
```

```rust
// crates/engine/src/router/pns_diff_pair/mod.rs:569-575
        let delta = pair.anchor_p() - pair.anchor_n();

        if delta.x.abs() < EPSILON || delta.y.abs() < EPSILON || (delta.x - delta.y).abs() < EPSILON {
            add_angled_gateways(&mut self.gateways, ki_round(self.gap as f64 * SIN_22_5), 20);
            add_angled_gateways(&mut self.gateways, ki_round(self.gap as f64 * SIN_23_5), 5);
        }
```

```rust
// crates/plugins/src/policy.rs:125-138
const FILE_ARGS: &[&str] = &["path", "file", "directory", "dir", "output"];

pub fn refusal(name: &str, args: &[ArgDef]) -> Option<&'static str> {
    if name.starts_with("sim.") {
        return Some("it starts the simulator, a separate program");
    }
    if name.starts_with("vcs.") {
        return Some("it runs Git on the project folder");
    }
    if args.iter().any(|def| FILE_ARGS.contains(&def.name)) {
        return Some("it reads or writes a file, and scripts have no file system");
    }
    None
}
```

```rust
// crates/cli/src/ax/surface.rs:9-36
pub const SCRIPTED: [&str; 2] = ["find", "query"];

pub const TOOLS: [ToolDef; 10] = [
    ...
    ToolDef {
        name: "edit",
        description: "Runs engine commands a script cannot, such as ones that write files (part.import), as one undo step. Names and lengths as in `execute`'s apply; `preview: true` changes nothing.",
        schema: edit_schema,
    },
```

Repo conventions to follow:
- **Porting rule (`AGENTS.md`)**: `crates/engine/src/router/pns_diff_pair/mod.rs` is a KiCad 10.0.8 port! Do NOT silently alter it without an explicit orchestrator-approved deviation in `docs/deviations.md`. Fixing `board.route_diff_pair` inside `crates/engine/src/core/pcb_route_pair.rs` (Kelvin's own agent command wrapper) avoids violating KiCad's interactive router port while solving the QFN hub-leg failure cleanly!
- **No comments** in Rust code (`xtask comments`).

## Commands you will need

| Purpose | Command | Expected on success |
| --- | --- | --- |
| Check workspace | `~/kelvin-build/lane-cargo <lane> check --workspace --all-targets` | exit 0, 0 errors |
| Comment gate | `~/kelvin-build/lane-cargo <lane> xtask comments` | exit 0, 0 violations |
| Engine router & pair tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-engine pcb_route_pair` | all pass |
| Plugins policy tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-plugins policy` | all pass |
| CLI AX & MCP tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-cli` | all pass |
| Bench AX (3 repeats, clean machine) | `~/kelvin-build/pc-sh <lane> 'cargo xtask bench-ax --repeats 3'` (check exact flags with `--help`) | improved pass rate & lower tokens |

## Scope

**In scope** (the only files you should modify):
- `crates/engine/src/core/pcb_route_pair.rs`
- `crates/engine/src/core/commands.rs` (add capability/access metadata on `CommandDef` and command table entries)
- `crates/engine/src/core/queries.rs` (add capability/access metadata on `QueryDef` and query table entries)
- `crates/engine/src/core/` (only command/query definition files if `CommandDef`/`QueryDef` struct literals need a `cap` field or builder helper)
- `crates/plugins/src/policy.rs`
- `crates/plugins/src/host.rs` (allow interactive agent `execute` with appropriate permission to invoke file/external commands only when gated through Plan 001's `Mode::Park` approval, or expose `kelvin.parts.import` cleanly)
- `crates/cli/src/ax/surface.rs`
- `crates/cli/src/session.rs`
- `crates/cli/src/ax/tests.rs` & `crates/cli/src/ax/skill.md` (or embedded skill text referencing `edit`)
- `xtask/src/bench_ax/` (if adding hardened StickHub QFN diff-pair check)

**Out of scope** (do NOT touch):
- `crates/engine/src/router/pns_diff_pair/mod.rs` (KiCad port — do NOT modify unless orchestrator explicitly approves a `docs/deviations.md` entry)
- `crates/app/src/shell/attach.rs` TCP auth (Plan 001) or ghost offload (Plan 006)
- `crates/plugins/kelvin.d.ts` `export` docs (Plan 009 — only update if adding a new JS capability helper)

## Git workflow

- Branch: `lane/p010-ax-diffpair-9tools` from `v02`
- Commit per logical step; no comments in Rust code; do not push/merge into `v02`

## Steps

### Step 1: Fix StickHub QFN hub-leg failure in `crates/engine/src/core/pcb_route_pair.rs`

1. Read `crates/engine/src/core/pcb_route_pair.rs` completely (lines 1–200) and find any existing `pcb_route_pair` tests or StickHub diff-pair test cases in `crates/engine/src/` and `xtask/src/bench_ax/`.
2. Reproduce the exact StickHub QFN hub-leg failure in a unit test inside `crates/engine/src/core/pcb_route_pair.rs` (a diff pair arriving along `x == -y` where `heads_along_x_equals_y(*p - *n)` is true and `tool.fix_route(...)` refuses the turn).
3. Fix the failure inside `pcb_route_pair.rs` **without modifying `pns_diff_pair/mod.rs`**:
   - When stepping through a waypoint `target` in `route_diff_pair`, if `tool.move_to(target)` / `fix_route` fails AND `tool.pair_fixed_end()` satisfies `heads_along_x_equals_y(*p - *n)` (meaning the current fixed pair ends on the `x == -y` diagonal where KiCad's `buildDpContinuation` lacks angled gateways):
     - Automatically synthesize a short orthogonal lead-in helper waypoint (e.g., nudging `±1` step / `2 * (width + gap)` along the dominant horizontal or vertical axis toward `next_target` before turning, trying the two orthogonal break directions in order of closeness to `next_target`) and retry `move_to` + `fix_route`.
     - If the previous leg ended on `x == -y` solely because the preceding waypoint landed on a 45° diagonal, also try a slight pre-waypoint alignment offset (`±gap`) so the pair arrives horizontally or vertically at the turn and `buildDpContinuation` generates all turning gateways!
     - Keep all commits atomic: if none of the deterministic lead-in candidates fit with zero DRC violations, cancel cleanly and return the descriptive error.
4. Verify the StickHub QFN hub-leg test now routes cleanly end-to-end with 0 DRC violations, and verify all existing `pcb_route_pair` tests still pass.
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-engine pcb_route_pair` passes.

### Step 2: Move capability metadata onto `CommandDef` and `QueryDef`

1. Read `crates/engine/src/core/commands.rs`, `crates/engine/src/core/queries.rs`, and `crates/plugins/src/policy.rs` completely.
2. Define a compact, explicit capability enum/bitflag in `crates/engine/src/core/` (e.g., `pub enum Capability` or `pub struct Access` / `pub enum Scope { Board, Schematic, Project, FileIo, ExternalProcess, Network }`, or `const fn` builder methods on `CommandDef` / `QueryDef` so existing definitions stay terse):
   - Every `CommandDef` and `QueryDef` explicitly declares:
     - `domain`: `Board | Schematic | Project | Vcs | Sim | Library`
     - `effect`: `Read | MutateDesign | FileIo | ExternalProcess | Network`
   - Prefer `const fn` defaults only if verified by an exhaustive unit test over `COMMANDS` + `QUERIES` + `VCS_COMMANDS` + `VCS_QUERIES` that no command taking a filesystem path (`FILE_ARGS`) lacks `Effect::FileIo`! Even better: make the field explicit on `CommandDef`/`QueryDef` or use typed constructor helpers (`CommandDef::board(...)`, `CommandDef::schematic(...)`, `CommandDef::file_io(...)`, `CommandDef::external(...)`, etc.).
3. Refactor `crates/plugins/src/policy.rs` to derive `reads()`, `writes()`, and `refusal()` directly from the structured `CommandDef` / `QueryDef` capability metadata instead of `BOARD_GROUPS`, `SCHEMATIC_GROUPS`, `FILE_ARGS`, and `name.starts_with("sim.")` string heuristics!
4. Add a regression test asserting every single operation in `COMMANDS`, `QUERIES`, `VCS_COMMANDS`, and `VCS_QUERIES` maps to the exact expected `Permission` and `refusal` (and flagging any command whose args contain a path-like parameter without `FileIo`).
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-plugins policy` and `test -p kelvin-engine` pass.

### Step 3: Retire `edit` into interactive agent `execute` (9-tool MCP surface)

1. Read `crates/cli/src/ax/surface.rs`, `crates/cli/src/session.rs`, `crates/app/src/shell/attach.rs:355-460`, and grep `"edit"` across `crates/cli/src/` and `crates/engine/src/ax/` to find every reference (including skill text, `next` hints, and tests).
2. Verify which commands previously required `edit` instead of `execute`:
   - Inspect all commands in `COMMANDS` that had `refusal() == Some(...)`.
   - Ensure `part.import` and other design-mutating commands with `FileIo` are callable from agent `execute` (via `kelvin.parts.import` or `kelvin.apply` when `Permissions::all()` is granted to the interactive agent AND Plan 001's `Mode::Park` approval gate ensures nothing writes to disk until the user accepts), while untrusted third-party plugins continue to be blocked unless their manifest grants `files.write`.
3. Add `"edit"` to `pub const SCRIPTED: [&str; 3] = ["find", "query", "edit"];` in `crates/cli/src/ax/surface.rs:9` so the default agent MCP tool list (`agent_tools()` in `session.rs` and attached `attach()` in `session.rs:129-137`) exposes **9 tools** (`summary`, `check`, `render`, `search`, `open` [standalone only, 8 when attached], `save`, `undo`, `execute`, `plugin`) while `--full-tools` and internal `ax::call("edit", ...)` keep working cleanly!
4. Update every `Hint::new("edit", ...)` in `crates/engine/src/ax/` and `crates/cli/src/ax/` and embedded `SKILL.md` so no hint directs an agent to a tool that isn't registered in the 9-tool MCP surface!
   - **Verify**: Run `crates/cli/src/ax/tests.rs` crawl tests (which verify every `next` hint executes cleanly!) and assert `agent_tools().len() == 9` (standalone) and attached tool count == 8.

### Step 4: Run 3-repeat `bench-ax` on clean machine and record results

1. Inspect `xtask/src/bench_ax/` to see existing benchmark tasks, assertions, and CLI flags (`--repeats`, `--task`, etc.).
2. Add or verify a hardened check in `bench-ax` that asserts StickHub QFN diff-pair routing completes with 0 DRC violations (and fails if the pair is left unrouted or with DRC errors).
3. Run 3 clean repeats of `bench-ax` via `~/kelvin-build/pc-sh <lane>` (or local runner if configured) and record before/after:
   - Task pass rate across all 3 repeats
   - Median & worst-case input/output tokens per task
   - Median turns per task

## Test plan

- `crates/engine/src/core/pcb_route_pair.rs`: unit test reproducing the `x == -y` diagonal / StickHub QFN hub-leg turn and asserting `board.route_diff_pair` succeeds with 0 DRC violations and preserves KiCad `pns_diff_pair` unchanged.
- `crates/plugins/src/policy.rs`: exhaustive test over all `COMMANDS`/`QUERIES`/`VCS_*` verifying structured capability metadata matches expected permissions and catches any path-bearing command lacking `FileIo`.
- `crates/cli/src/ax/tests.rs` & `crates/cli/src/session.rs`:
  - Assert `agent_tools()` exposes 9 tools (no `edit`, `find`, `query`), attached mode exposes 8 tools (no `open`, `edit`, `find`, `query`), and `--full-tools` still works.
  - Crawl test verifies zero `next` hints reference `"edit"`, `"find"`, or `"query"` when running in MCP mode.
- `xtask bench-ax` 3-repeat run with recorded metrics.
- `~/kelvin-build/lane-cargo <lane> xtask comments` -> 0 violations.

## Done criteria

- StickHub QFN hub-leg diff-pair scenario routes cleanly via `board.route_diff_pair` without breaking KiCad's `pns_diff_pair` port.
- `policy.rs` derives all permissions/refusals from structured metadata on `CommandDef`/`QueryDef` with zero string-prefix guessing.
- Default MCP surface is reduced to 9 tools (8 attached) with zero dangling `"edit"` hints.
- 3-repeat `bench-ax` passes and shows reduced token overhead.
- All workspace checks and `xtask comments` pass.

## STOP conditions

- If the StickHub QFN hub-leg failure cannot be solved in `pcb_route_pair.rs` via orthogonal lead-in/alignment waypoints (e.g., tight QFN pin pitch leaves zero room for an orthogonal break before hitting adjacent pads), STOP and request an explicit orchestrator decision on adding a `docs/deviations.md` entry for `pns_diff_pair/mod.rs:571` (`|| (delta.x + delta.y).abs() < EPSILON`).
- If retiring `edit` leaves any real user/agent command unreachable through `execute` (check `sim.*`, `vcs.*`, `part.import`, `board.update_from_schematic`), STOP and list the unreachable commands before removing `edit` from `TOOLS`.
- If `bench-ax` requires paid external API keys that are unavailable in this environment, complete Steps 1–3 with full unit/integration tests and report Step 4 as blocked on API credentials.

## Maintenance notes

- The exhaustive capability test in `policy.rs` guarantees that any future `CommandDef`/`QueryDef` added to `kelvin-engine` must declare its domain and side effects explicitly.
