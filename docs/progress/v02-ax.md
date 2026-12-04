# v0.2 lane `ax`: AX facade, MCP v2, `kelvin ax`

Scope: `docs/briefs/v02-lanes.md` section "ax" (spec `docs/plans/2026-12-03-kelvin-v02-design.md` 1.1 to 1.4).
Branch `lane/ax`, worktree `/Users/hridyaagrawal/Honey/kelvin-wt/ax`, build dir `~/kelvin-build/target-ax`.

## Measuring

- Script: `tools/ax/mcp_session.py --kelvin BIN --calls FILE.json [--flag ARG]... [--show]` speaks JSON-RPC to `kelvin mcp` over stdio, lists the tools, then runs each call of the file.
  It prints per reply: `wire` (the whole JSON-RPC line), `text` (the bytes of the `content` text blocks), `structured` (the bytes of `structuredContent`), image sizes, and the time.
- Tokens: bytes / 4 for text. An image costs width x height / 750 tokens (Anthropic's vision formula).
- Boards: copies of `~/kelvin-ref/kicad/demos/pic_programmer` and `.../jetson-agx-thor-baseboard` in `~/kelvin-build/tmp-ax/boards`.
- The baseline times are from a debug build; the after times are from a release build (`lane-cargo ax build --release -p kelvin-cli --bin kelvin`), both on this MacBook. Bytes and tokens do not depend on the profile.

## Baseline (before any change, commit aa75078, binary copied to `~/kelvin-build/tmp-ax/kelvin-baseline`)

`tools/list`: 650 tools, 637,111 bytes, ~159,277 tokens.

The five reads with the old surface (the calls files are `~/kelvin-build/tmp-ax/base-{pic,jetson}.json`; "parts near U1" takes two calls today: `components` to find U1, then `items` with a box of +-10 mm in nanometres):

pic_programmer:

```
1 summary                    summary          wire      2139 B  text       951 B ~    237 tok  structured       951 B        0.5 ms
2a parts near U1: locate     components       wire    108821 B  text     51239 B ~  12809 tok  structured     51247 B        9.2 ms
2b parts near U1: box        items            wire       501 B  text       182 B ~     45 tok  structured       182 B        2.2 ms
3 one net                    board_net_items  wire      5465 B  text      2514 B ~    628 tok  structured      2514 B       29.9 ms
4 drc                        drc_markers      wire     40045 B  text     19294 B ~   4823 tok  structured     19306 B      729.0 ms
5 render near U1             render           wire    172211 B  text        66 B ~     16 tok  structured        66 B  1600x1600 png ~3413 tok    845.3 ms
total (with open)                             wire    331321 B  text     75197 B ~  18799 tok  images ~3413 tok
```

jetson-agx-thor-baseboard (open: 7.6 s):

```
1 summary                    summary          wire     13247 B  text      6167 B ~   1541 tok  structured      6167 B       12.9 ms
2a parts near U1: locate     components       wire   2058473 B  text    980039 B ~ 245009 tok  structured    980039 B      212.9 ms
2b parts near U1: box        items            wire      8465 B  text      3916 B ~    979 tok  structured      3916 B      219.5 ms
3 one net                    board_net_items  wire      5359 B  text      2465 B ~    616 tok  structured      2465 B        9.2 ms
4 drc                        drc_markers      wire    482007 B  text    233035 B ~  58258 tok  structured    233050 B    59418.7 ms
5 render near U1             render           wire    896737 B  text        67 B ~     16 tok  structured        67 B  1600x1600 png ~3413 tok  21477.9 ms
total (with open)                             wire   3477535 B  text   1231856 B ~ 307964 tok  images ~3413 tok
```

Observations:
- Every JSON result goes out twice (`content` text and `structuredContent`): the wire is about twice the data.
- `components` on jetson is 980 KB (~245k tokens), ten times Claude Code's 25,000-token default limit for one MCP result; an agent cannot find U1 by its name without it.
- DRC on jetson returns 233 KB and takes 59 s; render takes 21.5 s cold (a new GPU device, a board clone, a connectivity rebuild and a scene build on each call).

## Sources and what I took from each

- MCP specification 2025-06-18, server/tools: `structuredContent` is optional; "For backwards compatibility, a tool that returns structured content SHOULD also return the serialized JSON in a TextContent block." `outputSchema` is optional; when present the server MUST conform. Tool execution errors are results with `isError: true`; unknown tools and malformed requests are JSON-RPC errors. Image content is `{type: image, data: base64, mimeType}`.
- Claude Code's MCP client (docs `code.claude.com/docs/en/mcp`, issues anthropics/claude-code #79944, #111999, #86032): when a result has both, the model receives `JSON.stringify(structuredContent)` and the text blocks are dropped; image blocks survive. Default `MAX_MCP_OUTPUT_TOKENS` 25,000; text over 50,000 characters goes to a file. `outputSchema` is not shown to the model (#90150).
- TOON v4.4 (github.com/toon-format/spec SPEC.md): objects as `key: value` with 2-space nesting; primitive arrays inline `key[N]: a,b`; uniform object arrays as `key[N]{a,b}:` with one row per item; list form `- ` otherwise; `key: []` for empty; quoting rules of 7.2 (empty, leading or trailing space, true/false/null, numeric-like, `:` `"` `\` brackets braces, control characters, the delimiter, a leading `-` or `#`); keys bare only when they match `^[A-Za-z_][A-Za-z0-9_.]*$`; numbers without exponent between 1e-6 and 1e21, `-0` is `0`, NaN and infinities are `null`.
- axi.md (AXI): 3-4 fields per row by default with a `fields` option; totals with every list (`showing 20 of 412`); explicit empty states (`0 matches`); `next` hints as complete commands with placeholders; truncation names its size and the way to get more; errors in the same format with a `help` line that names the fixing command; exit 0 success, 1 error, 2 usage; unknown flags rejected; a SKILL.md generated from the home view, description written as a trigger.
- Anthropic, "Writing effective tools for agents": few tools that target workflows; semantic names instead of UUIDs (a concise mode cut a Slack result from 206 to 72 tokens); pagination, filtering and truncation with steering text; Claude Code's 25,000-token limit; errors that say what to change; descriptions written for a new hire.
- Anthropic, "Code execution with MCP": a `search_tools` step with detail levels (name, description, full schema) instead of loading every schema; keep intermediate data out of the context (150,000 to 2,000 tokens in their workflow).
- Cloudflare, "Code Mode": two tools, `search` (runs over the API spec, returns only the matching pieces) and `execute`; the surface stays about 1,000 tokens however large the API.

## Decisions

1. **One channel for the data: `content` text.** The 2025-06-18 specification makes `structuredContent` optional and asks for a text copy when it is sent. Claude Code gives the model `JSON.stringify(structuredContent)` when both are present and drops the text (issues #79944, #111999). Sending both doubled every reply and would have hidden TOON from Claude Code's model. Kelvin now sends the result once, in `content` text: TOON by default, JSON with `format: "json"`. No `outputSchema`: Claude Code does not show it to the model (#90150), and TOON text is not JSON. Images stay `image` blocks.
2. **Ten default tools:** `summary`, `find`, `check`, `render`, `edit`, `query`, `search`, `open`, `save`, `undo`. `query` is extra to the brief's list: without it a query that `search` finds is callable only through the plugins lane's `execute`. `redo` is `undo {redo: true}`; the inspect view is `summary {of}` (the shell keeps `kelvin ax inspect NAME`). VCS commands, project operations and route steps stay on `kelvin mcp --full-tools`; `edit` takes every engine command.
3. **Names everywhere.** Parts `U1`, pads `U1.3`, nets by name, layers `F.Cu`, sheets by path. A reference that is both a footprint and a symbol needs `pcb:U1` or `sch:U1` in `edit` (the error says so). Lengths take units (`"2.54mm"`, `"10mil"`). A pad without a number is `J12 hole`. Tracks, vias and zones have no other name and carry their id; other kinds show it only when `fields` asks for `id`.
4. **Hints per surface.** The facade returns `Hint {tool, why, args}`; the CLI renders it as `find {near: U1, radius: 3}` over MCP (TOON quotes it when needed), as `kelvin ax find --near U1 --radius 3` in the shell, and as `{tool, args, why}` in JSON. A check's follow-up hints keep the scope of the check. In the shell a `render {violation: n}` hint becomes `render --box ... --annotate drc`, since violation numbers live in one process.
5. **Region DRC** (`check {box}`, `{near, radius}`, `{parts}`): the existing DRC on a sub-board of the items within the area plus a margin. The margin is the board's largest clearance, found by the first run and cached per revision. Zone fills are cut to the window with a linear rectangle clip (Sutherland-Hodgman), so the polygon boolean that follows runs on the few hundred points inside the window and not on a whole-board plane. The boolean is a plain union (`boolean_add` of an empty set) and then `fracture(false)`, not `simplify`: `simplify` first splits a ring at collinear opposite edges as an exterior waist, and the zero-width strip that the clip leaves where it cuts a clearance hole is such a pair, so the hole came back filled (15 invented clearance errors on pic_programmer, see below). 18 board-wide codes are skipped (unconnected items, isolated copper, parity, library checks, lengths, skew, via counts, diff pairs, slivers, creepage). An area check keeps the violations whose marker is inside the area; a parts check keeps those that name an item of the parts. Measured equivalence: see "Region DRC against full DRC" below.
6. **`Box2I::distance` is not used by the facade.** It ports KiCad's `BOX2::SquaredDistance`, which returns 0 for every point right of or below the box (KiCad's own bug, kept by the porting rule). `find {near}` put every via and track of the board at distance 0 through it. The facade has its own `point_box_distance`, pinned by a test.
7. **Render cache.** One wgpu device per session (`kelvin_render::Headless`), one renderer per scene (two kept, so a board and a sheet do not evict each other), the board scene built once per revision from the engine's live connectivity (no board clone, no connectivity rebuild). Overlays (refs, nets, DRC rings with their numbers, ratsnest) and highlights are added for one frame and removed. Default 1024 px on the long side (was 1600): 1,398 image tokens instead of 3,413.
8. **`--attach`:** the app answers the v2 tools itself (`crates/app/src/shell/attach.rs`): reads and renders run on the app's engine with its own `Views`; `edit` resolves names, becomes the usual proposal, and on acceptance replies with the named change; `undo` refreshes the app. The attached list is the v2 list without `open`. `kelvin mcp --attach --full-tools` exits 2: the app answers `save`, `undo` and `summary` with the v2 handlers, so the old attached list could not stay unchanged without a per-session flag in the app protocol.
9. **`kelvin ax setup --install`** runs the clients' own commands (`claude mcp add --scope user kelvin -- KELVIN mcp`, `codex mcp add kelvin -- KELVIN mcp`) instead of editing their config files, and writes the skill to `~/.claude/skills/kelvin/SKILL.md` or `~/.agents/skills/kelvin/SKILL.md` (Codex's user skill folder per developers.openai.com/codex/skills). Cursor has no such command: it merges `~/.cursor/mcp.json` (serde_json re-serializes that file, so its key order is not kept). `--install` was not run against this MacBook's real configs.
10. **Extension hook for the plugins lane:** `session::EXTENSIONS: &[Extension { tools, docs }]` in `crates/cli/src/session.rs`. Each entry adds `Tool<Session>` entries (with `session.engine` and `session.views`) and the `Doc`s that `search` indexes. Committed in 69819b87b.
11. **Shell output never panics on a closed pipe.** `kelvin ax ... | head` printed "failed printing to stdout: Broken pipe" and exited 101; the shell now writes through `say!`, which drops a write error.

## After (commits 333855f5f..fddcb54be)

`tools/list`: 10 tools, 5,933 bytes, ~1,483 tokens (was 650 tools, 637,111 bytes, ~159,277 tokens). Measured 5,900 bytes with the release binary built before 26651d0bf; that commit lengthens the `find` description by 33 bytes.

The five tasks, release build, one stdio session each (`tools/ax/mcp_session.py --calls ~/kelvin-build/tmp-ax/v2-{pic,jetson}.json`; output in `~/kelvin-build/tmp-ax/v2-{pic,jetson}.out`). "Parts near U1" is one call now (`find {kind: part, near: U1, radius: 10}`), the net is `summary {of: NET}`, DRC is `check {}`, the render is a 20 mm box at the default 1024 px:

pic_programmer:

```
open                         open             wire       749 B  text       622 B ~    155 tok        21.4 ms
1 summary                    summary          wire       749 B  text       622 B ~    155 tok         0.1 ms
2 parts near U1              find             wire       251 B  text       157 B ~     39 tok         0.6 ms
3 one net                    summary          wire       520 B  text       411 B ~    102 tok         0.1 ms
4 drc                        check            wire       812 B  text       699 B ~    174 tok        20.4 ms
5 render near U1             render           wire    211675 B  text        80 B ~     20 tok  1024x1024 png ~1398 tok     64.1 ms
total (with open)                             wire    214756 B  text      2591 B ~    647 tok  images ~1398 tok
```

jetson-agx-thor-baseboard:

```
open                         open             wire      1176 B  text      1008 B ~    252 tok       294.5 ms
1 summary                    summary          wire      1176 B  text      1008 B ~    252 tok         4.0 ms
2 parts near U1              find             wire      2033 B  text      1901 B ~    475 tok        10.9 ms
3 one net                    summary          wire       703 B  text       572 B ~    143 tok         0.7 ms
4 drc                        check            wire      3526 B  text      3333 B ~    833 tok      1979.2 ms
5 render near U1             render           wire    836164 B  text        81 B ~     20 tok  1024x1024 png ~1398 tok   1945.6 ms
total (with open)                             wire    844778 B  text      7903 B ~   1975 tok  images ~1398 tok
```

| | before | after |
| --- | --- | --- |
| tools/list | 637,111 B, ~159,277 tok | 5,933 B, ~1,483 tok |
| pic, five tasks, text | 75,197 B, ~18,799 tok, 6 calls | 2,591 B, ~647 tok, 5 calls |
| jetson, five tasks, text | 1,231,856 B, ~307,964 tok, 6 calls | 7,903 B, ~1,975 tok, 5 calls |
| render image | 1600 px, ~3,413 tok | 1024 px, ~1,398 tok |
| structuredContent copy | every JSON reply | none |

The jetson `components` call alone (245k tokens) was over Claude Code's 25,000-token limit; no v2 reply in these sessions is over 1,000 tokens of text.

### Render, jetson, release build (`v2-jetson-perf.json`, `v2-render-loop.json`)

Fast PNG deflate (commit 83c151592); before it, deflate took most of a warm render (`miniz_oxide::deflate::core::compress_inner` led the profile) and warm cropped renders were 67 to 290 ms.

```
render box cold        3916.6 ms   (first render: GPU device, board scene from the live connectivity)
render box warm          20.0 ms
render focus U1          48.6 ms
render focus U1 again    10.6 ms
render U1 refs           24.5 ms
render net focus         41.1 ms
render whole board       54.5 ms
render violation 1       20.2 ms
render box drc           23.3 ms
40 renders in a loop: min 11.6 ms, median 16.1 ms
```

Warm cropped renders are under the 25 ms target. A rerun at HEAD with the machine at load average 30 (other lanes building): box warm 15.9 ms, focus U1 again 19.0 ms, U1 refs 29.9 ms, violation 23.5 ms, box drc 25.0 ms.

Pictures judged by eye in `~/kelvin-build/tmp-ax/png/`: the focus highlight dims the rest of the board; refs and DRC labels are 16 px with a dark halo and stay lit under a focus. On the 10 mm jetson box with 55 violations, labels of close rings overprinted each other ("26 43", "35 10"). Now every violation keeps its own ring and the labels of rings within 80 by 40 px share one label, at most three numbers and a count ("24,25,26 +3"); test `close_markers_share_one_label`.

### Region DRC

Quiet machine, release build before 03820cc16: jetson `parts U1` 19 ms inside the report (`took_ms`) and 64 ms for the whole MCP call, `near U1 radius 3` 44 to 52 ms per call, a 10 mm box 152 ms per call, `parts J1` (a large connector) 536 ms; pic_programmer windows 5 to 18 ms; whole-board DRC on jetson 1,690 ms against 59,419 ms in the debug baseline. The brief's target (under 50 ms on a small jetson region) holds for `near U1 radius 3` and `parts U1` inside the DRC; a whole MCP call for `parts U1` is 64 ms.

Region against full DRC (`~/kelvin-build/tmp-ax/compare.py`: a full check, then each window; a full-board violation counts for a window when its marker is inside the box, or when it names the part or one of its pads, and its code is not one of the 18 skipped):

Before 03820cc16 (release binary `~/kelvin-build/tmp-ax/kelvin-release`):

```
pic_programmer (full: 0 errors)
box 1 [175, 105, 191, 121]  full 0, region 15, extra 15
box 2 [176, 106, 190, 120]  full 0, region 15, extra 15
box 3 [177, 107, 189, 119]  full 0, region 9, extra 9
box 4 [100, 60, 140, 100]   full 0, region 0
parts U1                    full 0, region 8, extra 8
parts U3                    full 0, region 0
jetson (full: 360 errors, 218 warnings)
box A [60, 100, 70, 110]    full 54, region 55, missing 2, extra 3
box B [140, 105, 165, 130]  full 0, region 0
box C [220, 60, 240, 80]    full 3, region 3
box D [100, 80, 130, 100]   full 10, region 10, missing 2, extra 2 (same items, other marker positions)
parts U1                    full 0, region 0
parts J1                    full 3, region 3
```

Every pic extra is "pad or track against zone GND, actual 0.0000 mm" on a window that cuts the bottom plane through a clearance hole.

After 03820cc16 (release binary at HEAD, `~/kelvin-build/tmp-ax/compare-{pic,jetson}-after.txt`):

```
pic_programmer: all six windows equal the full DRC (0 errors each)
jetson: unchanged from the run before the fix
box A  full 54, region 55, missing 2, extra 3
box D  full 10, region 10, missing 2, extra 2
B, C, parts U1, parts J1 equal
```

The jetson differences are therefore not the hole fault. Four of the five extras name the same track, zone and clearance as a full-DRC violation at another point of the same track, 0 to 3.2 mm away, with the same count per pair (KiCad reports a marker at the first closest point it finds, and the cut fill changes which of several equal-distance points that is). The fifth, in box A (`track /CSI/CAM1.CSI1_D1- In2.Cu, zone +3V3 In2.Cu` at 61.4755, 104.7455, actual 0.3255 mm), is a 19.57 mm segment from (61.0875, 85.4534) to (61.0875, 105.025) that crosses the box edge: the full DRC reports that segment once, at its worst point (60.9369, 85.391, actual 0.1005 mm) outside the box, and the region check reports its worst point inside the window. Found with `kelvin ax find --kind track --near 61.4755,104.7455 --radius 1.5 --net '/CSI/CAM1.CSI1_D1-'`. The engine test `a_window_through_a_zone_fill_adds_no_violation` pins the pic windows.

Cost of the union: the pre-fix and HEAD binaries alternated twice on jetson (`v2-ab.json`: five each of `parts U1`, `near U1 radius 3`, a 10 mm box), on a machine at load average 25 to 35 from other lanes' builds. Medians, HEAD against pre-fix: 10 mm box about 236 against 253 ms, near U1 about 165 against 200 ms, parts U1 about 115 against 125 ms. No measurable cost; the absolute times are three to four times the quiet-machine times above because of the load.

## Done (brief items)

1. Baseline: above, with the commands and files.
2. Facade (`crates/engine/src/ax`, commits 333855f5f, d1850200b, 3b623c372, 03820cc16): names, summary, inspect, find, near, region DRC, ERC, typed errors with a hint, TOON encoder (test against the forms of the spec), named edits and undo. Tests: `cargo test -p kelvin-engine --lib ax::` 5 passed (debug, 2026-12-04).
3. MCP v2 (`crates/cli/src/ax`, `session.rs`): 10 tools, ~1,483 tokens; `--full-tools` serves the old 650-tool list; the extension hook for the plugins lane.
4. One channel: text only, TOON by default, JSON on `format: "json"`; images as image blocks (decision 1).
5. Session cache: board scene and margin per `Engine::revision()`, one GPU device, two renderers; warm cropped render 10.6 to 24.5 ms.
6. `--attach`: the app serves the v2 list (render included) on its live engine; tests `shell::attach` 4 passed (debug), including `an_attached_agent_reads_renders_and_proposes_with_names` (summary, render with a PNG, a named edit accepted, undo) and the two older proposal tests, which now open a copy of pic_programmer instead of a Windows path.
7. `kelvin ax`: home view, summary, inspect, find, check, render `--out`, TOON or `--json`, next hints in shell syntax, exit 2 on a bad flag or verb, `setup --print` (SKILL.md and the three registrations), `setup --install claude-code|codex|cursor` run with HOME in a scratch folder and fake `claude` and `codex` on PATH (the real configs were not touched). Tests `cargo test -p kelvin-cli --lib --bins -- ax:: mcp::` 7 passed.
8. Real stdio sessions on pic_programmer and jetson: the tables above.

## Remaining, with reasons

- The disk fell under the floor once (7.7 GB free at 02:50 on 2026-12-04, `lane-cargo` refused to build) and recovered by 03:01; the release measurements after 03820cc16 were taken after that.
- **`lane-cargo` loses cargo's exit code and never prunes.** Line 43 `status=$?` fails in zsh (`status` is read-only): every run prints "read-only variable: status", exits 0 even when tests fail, and stops before `prune-targets`. A failing test run reported exit 0 here. Probably part of why the disk filled. The script is the orchestrator's; renaming the variable fixes it.
- Error hints from the facade are worded as MCP calls (`pass near: "U1"`) also in the shell; turning them into shell flags needs structured hints in errors.
- Each `kelvin ax` process opens the design again (jetson ~0.3 to 1 s release, ~5 s debug). A resident process would remove it; not in this scope.
- The shell has no `--violation` flag: violation numbers live in one process, so its render hints use `--box` with `--annotate drc`.
- `setup --install cursor` rewrites `~/.cursor/mcp.json` with sorted keys (serde_json without `preserve_order`; turning that feature on would change the key order of every JSON the workspace writes).
- `--attach` against a running app window was not run end to end: no window on this MacBook. The in-process test drives the app's `State` with a real engine; the TCP framing has its own test.
- The plugins lane's extension tools are served by `kelvin mcp`; the attached app does not list them (it would have to run the plugin host).
- Region DRC differs from the full DRC in two known ways, both explained above with measured cases: the marker of a pair can sit at another of several equal-distance points, and an item that crosses the window edge is reported at its worst point inside the window even when its worst point overall lies outside (then the full DRC has no marker for it in the box). A region check with exact full-DRC positions would need the whole board, which is the 1.7 s whole-board check.

