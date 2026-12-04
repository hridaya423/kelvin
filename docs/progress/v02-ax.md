# v0.2 lane `ax`: AX facade, MCP v2, `kelvin ax`

Scope: `docs/briefs/v02-lanes.md` section "ax" (spec `docs/plans/2026-12-03-kelvin-v02-design.md` 1.1 to 1.4).
Branch `lane/ax`, worktree `/Users/hridyaagrawal/Honey/kelvin-wt/ax`, build dir `~/kelvin-build/target-ax`.

## Critic round, 2026-12-04 (report `~/kelvin-build/critic/ax.md`, fixes in cbb96c8ca and later)

| Finding | Outcome | Test (fails on the old code's behaviour, passes now) |
| --- | --- | --- |
| B1 region DRC false clean | Fixed. The sub-board holds every item within a margin of the area: whole footprint boxes with fields and dimensions, pads (a seed pad's whole box joins the reach, so a large pad keeps its thermal spokes), fields, footprint drawings, tracks measured along arcs, vias, board drawings, the board outline and every footprint that draws part of it (KiCad's silk test skips items off the outline; tiny_tapeout's USB connector J15 draws a notch of the board edge); zones are clipped to the hull of the reach. The margin covers board-wide zone and pad clearance overrides, the rules' largest clearance and the silk clearance, and the run repeats with a larger margin when the rules need one. The DRC also tests the items within one margin of the area, because a clipped zone fill can move a pair's marker. A violation is kept when the whole-board check would mark it in the area, or when one of its items crosses the area and its marker lies within two margins of it; a dangling end, a starved thermal and a narrow connection are kept only inside the area, where the sub-board holds every partner. A scoped reply hints the whole-board check for the 18 rules that need the whole design. | `a_track_that_crosses_the_box_keeps_its_violation` (jetson [62,92,68,96], the critic's three clearance errors), `a_track_beside_the_box_keeps_the_violation_its_marker_puts_inside` (jetson [60,100,70,110]), `a_box_reports_no_dangling_end_that_its_cut_makes` (jetson, 28 false dangling ends before), `a_part_with_a_dimension_has_its_whole_box` and `a_box_by_a_part_with_a_dimension_keeps_its_violations` (cm5: J701 carries a dimension; its box was the point at its origin, so a box away from the origin lost J701: its mask bridge and a logo silk overlap went missing and a track into its pad dangled), `a_sub_board_keeps_the_whole_board_outline` (tiny_tapeout, a box far from J15), `a_reference_away_from_its_part_is_checked_with_its_box_and_its_part` (openair [124,82,127,85] and `parts [C67]`), `a_scoped_check_points_to_the_whole_board_for_the_rules_it_leaves_out`, gate below |
| I1 bare numbers in `edit` | Fixed. Every length argument of every engine command is classified from its description (`ax/units.rs`, nm, schematic units or a count); a bare number is mm, a string takes a unit (`"10mil"`, `"1e-3mm"`), more than 10 m is refused with a hint, counts stay integers. `search` and the schema say "length" and mm. | `units::a_bare_number_is_millimetres`, `units::lengths_are_told_from_counts` |
| I2 find ignores filters | Fixed. Each kind applies or refuses each filter: parts and pads take ref, value, net, layer, near, box; nets, tracks and vias take ref (on the part's pads), net, layer, near, box; zones net, layer, near, box; symbols ref and value. | `every_hint_runs_as_written` seeds `find {kind: zone, ref: U1}`, `{kind: symbol, layer: F.Cu}` |
| I3 `near` and nets, point hints | Fixed. `near` takes a part, pad, net, `id:UUID` or a point; points stay arrays in hints; a dotted net name resolves as a net. | hint test (`find {near: GND}`, `find {near: [x, y]}`) |
| I4 printed names not accepted | Fixed. Unnumbered pads are `REF.#k`; every tool takes `id:UUID`; a duplicate reference is an ambiguous error with each candidate's id, and the reply carries the same call once per candidate as `next`; `query` resolves names and lengths as `edit` does. | hint test, duplicate-R1 board |
| I5 render rebuilds the scene after each edit | Fixed. The held board scene is patched from the changed items (`BoardScene::patched`, items paired by uuid, pads and vias whose connection state changed are repainted). Numbers below. | `tools/ax/render_cycles.py` |
| I6 attached calls on the UI thread | Fixed for `check` and board `render`: they return a `Send` job (`ax::Started::Away`), which the app runs on a worker thread with the agent's `Views`; later agent calls wait in a queue. Summary, find, search, query and edits stay on the UI thread (milliseconds). | `a_check_runs_beside_the_frame_and_later_calls_wait_their_turn` |
| I7 capped counts | Fixed. A rule that hit KiCad's limit has `capped: true` in its group and in the summary totals; the check names a box around the first capped violation, where a box check counts past the limit. The full run keeps KiCad's limit (a port). | hint test runs the capped hint where it appears |
| I8 `setup --install` | Fixed. Cursor: the file is patched in place, so every key, its order and the entry's `env` stay; the result is verified by parsing before it is written; writes go through a temporary file and a rename. Claude Code and Codex: a different SKILL.md is refused unless `--force`, which keeps the old one as `SKILL.md.bak` (`.bak2` and on); registration runs first, the skill is written second, and the client's own message is in the error. | `install::tests` (3) |
| I9 hints that do not run | Fixed. Every hint is a structured call; errors carry calls in `next` like replies, rendered per surface. `every_hint_runs_as_written` crawls 36 MCP seeds on pic_programmer, 5 on a copy whose R2 is renamed R1, and 7 shell seeds, two levels deep, prints each hint as the surface prints it, reads the text back (a flow-syntax parser for MCP, the shell's own flag parser for `kelvin ax`), checks it equals the call, and runs it. No error hint holds a call in prose. | `ax::tests::every_hint_runs_as_written`, `printed_calls_read_back_as_the_same_call` |
| I10 post-edit check | Fixed. The edit reply hints `check {box}` over where the changed items were and are, gives `unrouted {before, after}`, and hints the nets that lost a connection when it grew. Undo and redo replies carry the same hints. | hint test (an edit and its undo) |
| I11a agent undo, stale proposal | Fixed. An attached agent's `undo` takes back only an entry with its own author on top; otherwise it is refused and names the author. A proposal accepted after the design moved is previewed again on the current design and waits for a second accept. | `an_agent_takes_back_only_its_own_change_and_a_stale_proposal_is_shown_again` |
| I11b project switch | Fixed. `State::install` and the drawing-sheet editor's install drop the agent's views, queued calls, running job and proposal (the proposal is refused with "the user opened another project"); numbering lives in the engine's cache, so a new engine starts with none. | `a_project_switch_forgets_the_agents_check_and_its_proposal` |
| I11c disconnect | Fixed. The proposal card is cleared and a toast says the agent left. | `a_disconnect_drops_the_proposal_card` |
| M1 pad layers | Fixed: enabled copper layers only. | |
| M2 arcs | Fixed: distances run along the arc (`ShapeArc` polyline at 1 um); track rows carry `xm, ym` when an arc is shown. | `geometry::an_arc_is_measured_along_its_curve` |
| M3 search size | Fixed: names and one line by default, the arguments with `detail: true` or an exact name; duplicate argument names dropped. | |
| M4 `ids: [U1]` with a board and a schematic | Fixed: a part that is also a symbol means the footprint unless written `sch:U1`. | |
| M5 escaped net names | Fixed: `/VPP/MCLR` and `/VPP{slash}MCLR` both resolve. | |
| M6 counts as lengths | Fixed with I1. | `units` tests |
| M7 facade shape | Fixed: scope and numbering in the facade (API below); `rules`, `items` and the plural row key are always present; `Inspected` is tagged `kind`. | |
| M8 `annotate: [drc]` after an ERC | Fixed: the ERC's numbers stay; the frame gets an unnumbered DRC and the reply says so. | |
| M9 base64 | Fixed: uses `kelvin_engine::sch::items::base64_encode`. | |
| M10 focus crop | Fixed: `render {violation}` frames every item of the violation; `focus` with `annotate: [drc]` grows the frame by the items of the violations whose rings fall in it. | |

### Facade API for the plugins lane

`kelvin_engine::ax` (one API; `lane/plugins` binds `kelvin.drc.local` and should move from its own `Ax::scope(area, near, radius, parts)` to these):

```
let ax = engine.ax();
ax.scope(&CheckArgs) -> Result<Scope, AxError>              // validates box | near (+radius) | parts | erc
ax.check(&CheckArgs) -> Result<CheckJob, AxError>           // cheap, on the engine thread; CheckJob: Send
CheckJob::run(self) -> Report                               // numbers the violations (last check of this engine)
CheckJob::run_aside(self) -> Report                         // same report, numbering untouched
ax.last_check() -> Option<Arc<Report>>                      // the numbered report at the current revision
ax.violation(n) -> Result<Violation, AxError>               // {check, n, sheet, at, frame}
ax.drc(&Scope, per_rule) / ax.erc(per_rule) -> Result<Report, AxError>   // run() in one call
kelvin_engine::ax::edit(engine, &[Call], preview, Author) -> Result<Edited, AxError>
kelvin_engine::ax::apply_resolved(engine, Vec<Call>, Author) -> Result<(Edited, Applied), AxError>
kelvin_engine::ax::undo(engine, redo, only: Option<&Author>) -> Result<(Edited, Applied), AxError>
```

`CheckArgs {erc, box, near: Place, radius, parts, per_rule}` deserializes from the tool's JSON (unknown keys refused). `Report {check, scope, revision, errors, warnings, took_ms, rules: [RuleGroup {rule, severity, count, capped, hint, violations: [Spot {n, x, y, sheet?, items, detail}]}]}` plus `spots` (every violation, by number) and `next` (hints) that do not serialize. Errors are `AxError {error, target, cause, hint}` with `next` hints and `choices` that do not serialize; the CLI renders `next` per surface.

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
3. **Names everywhere.** Parts `U1`, pads `U1.3`, nets by name (escaped or as KiCad shows them), layers `F.Cu`, sheets by path, any item `id:UUID`. A reference that is both a footprint and a symbol means the footprint in `edit` unless written `sch:U1`. Lengths are mm as bare numbers, or strings with a unit. A pad without a number is `REF.#k`. Tracks, vias and zones have no other name and carry their id; other kinds show it only when `fields` asks for `id`.
4. **Hints per surface.** The facade returns `Hint {tool, why, args}`; the CLI renders it as `find {near: U1, radius: 3}` over MCP (TOON quotes it when needed), as `kelvin ax find --near U1 --radius 3` in the shell, and as `{tool, args, why}` in JSON. A check's follow-up hints keep the scope of the check. In the shell a `render {violation: n}` hint becomes `render --box ... --annotate drc`, since violation numbers live in one process.
5. **Region DRC** (`check {box}`, `{near, radius}`, `{parts}`): the existing DRC on a sub-board of the items within the area plus a margin. The margin is the board's largest clearance, found by the first run and cached per revision. Zone fills are cut to the window with a linear rectangle clip (Sutherland-Hodgman), so the polygon boolean that follows runs on the few hundred points inside the window and not on a whole-board plane. The boolean is a plain union (`boolean_add` of an empty set) and then `fracture(false)`, not `simplify`: `simplify` first splits a ring at collinear opposite edges as an exterior waist, and the zero-width strip that the clip leaves where it cuts a clearance hole is such a pair, so the hole came back filled (15 invented clearance errors on pic_programmer, see below). 18 board-wide codes are skipped (unconnected items, isolated copper, parity, library checks, lengths, skew, via counts, diff pairs, slivers, creepage). Since the critic round a box or `near` check keeps every violation that the whole-board check marks in the area, plus the violations of items that cross the area whose markers lie within two margins of it; a dangling end, a starved thermal and a narrow connection only inside the area. A `parts` check keeps every violation its items take part in. The reply hints the whole-board check for the skipped rules. Measured equivalence: "Gates after the critic round" below.
6. **`Box2I::distance` is not used by the facade.** It ports KiCad's `BOX2::SquaredDistance`, which returns 0 for every point right of or below the box (KiCad's own bug, kept by the porting rule). `find {near}` put every via and track of the board at distance 0 through it. The facade has its own `point_box_distance`, pinned by a test.
7. **Render cache.** One wgpu device per session (`kelvin_render::Headless`), one renderer per scene (two kept, so a board and a sheet do not evict each other), the board scene built once per revision from the engine's live connectivity (no board clone, no connectivity rebuild). Overlays (refs, nets, DRC rings with their numbers, ratsnest) and highlights are added for one frame and removed. Default 1024 px on the long side (was 1600): 1,398 image tokens instead of 3,413.
8. **`--attach`:** the app answers the v2 tools itself (`crates/app/src/shell/attach.rs`): reads run on the app's engine; `check` and board renders run on a worker thread with the agent's `Views`; `edit` resolves names, becomes the usual proposal, and on acceptance replies with the named change; `undo` takes back only the agent's own changes and refreshes the app. The attached list is the v2 list without `open`. `kelvin mcp --attach --full-tools` exits 2: the app answers `save`, `undo` and `summary` with the v2 handlers, so the old attached list could not stay unchanged without a per-session flag in the app protocol.
9. **`kelvin ax setup --install`** runs the clients' own commands (`claude mcp add --scope user kelvin -- KELVIN mcp`, `codex mcp add kelvin -- KELVIN mcp`) instead of editing their config files, and writes the skill to `~/.claude/skills/kelvin/SKILL.md` or `~/.agents/skills/kelvin/SKILL.md` (Codex's user skill folder per developers.openai.com/codex/skills). Cursor has no such command: it patches `~/.cursor/mcp.json` in place (key order, formatting and the entry's other keys stay). A different SKILL.md needs `--force` and is backed up. `--install` was not run against this MacBook's real configs; the tests use scratch folders.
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

### Gates after the critic round (release build of f28ac5042, `~/kelvin-build/tmp-ax/kelvin-f28`)

`tools/ax/region_gate.py BIN PROJECT 40 7 [FIXED_BOXES]`: one MCP session runs the whole-board check, then 40 random 4 to 20 mm windows (seed 7) plus fixed boxes, each with `per_rule: 100000`. A whole-board violation is wanted in a window when its marker is inside it and its rule is not one of the 18 that a scoped check leaves out; violations are compared by rule and items. Every extra is classified: the rule is capped on the whole board (KiCad stopped counting, the window counts past it); an item crosses the window and the whole-board marker for those items lies outside it (the scope promises those); or unexplained.

| Board | Windows | Missing | Extra | Extra classes | Region `took_ms` median, max |
| --- | --- | --- | --- | --- | --- |
| jetson | 44 (40 + the critic's [62,92,68,96], [60,100,70,110], [100,80,130,100] and the dangling box [152.711,65.518,157.081,84.734]) | 0 | 80 | 80 item crosses the window | 178, 388 ms |
| cm5_minima | 40 | 0 | 181 | 181 item crosses the window | 83, 245 ms |
| openair-max | 42 (40 + [124,82,127,85], [120,75,128,90]) | 0 | 366 | 346 capped (`drill_out_of_range`), 20 item crosses the window | 33, 82 ms |

Load average 25 to 27 during the gates (14 cores, other lanes building). Outputs: `~/kelvin-build/tmp-ax/gate-{jetson,cm5,openair}.txt`. Before this round's last two fixes the same gate found, on the release build of the window change: jetson 989 unexplained extras (false dangling ends in the outer band), and after the band fix cm5 14 missing and 9 unexplained (J701's dimension). A tiny_tapeout run (22 windows) gave 0 missing, 29 extras, all explained.

### Speed after the critic round (jetson, release builds, load average 23 to 31 on 14 cores)

Wall times are not usable at this load: the old head's `parts U1` ran 74 to 289 ms within one series. `tools/ax/region_cpu.py PROJECT 15 BIN...` reads the server's CPU time around 15 calls of each scope after a warm-up, two alternating passes per binary; the passes agree within 5 %.

| Scope | head before the critic round (`kelvin-head`, unsound) | f28ac5042 | wall median at load 25, f28ac5042 |
| --- | --- | --- | --- |
| `near U1 radius 3` | 146 ms CPU | 198 ms CPU | 143 to 192 ms (min 97) |
| `parts U1` | 66 ms CPU | 214 ms CPU | 172 to 186 ms (min 107) |
| 10 mm box [140,105,150,115] | 140 ms CPU | 198 ms CPU | 195 to 202 ms (min 87) |

The quiet-machine wall times before the round were 44 to 52 ms for `near U1 radius 3` and 19 ms for `parts U1`; scaled by CPU the new code would take about 60 to 70 ms on a quiet machine, so the 50 ms target is **not met, and not measured on a quiet machine**. The cost is the soundness work: a sub-board now holds every footprint whose whole box (with fields) reaches the area, so `parts U1` grew from the body box plus 1 mm to 44 footprints, 290 tracks and 6 zone fills with 8,135 outline points, the same size as `near U1 radius 3` (37, 232, 5, 8,210). A profile of one `near` run (`sample`, 924 main-thread samples): DRC providers 47 %, `DrcBoard::new` 22 % (it builds connectivity), `rebuild_connectivity` 16 % (it builds connectivity again on the unchanged board), `text_vars::set_project` 6 % (reads the project file on every run), courtyards 3 %, rule compile 3 %. The providers of the 18 skipped rules still run (copper sliver and library parity alone are about 12 % of the provider samples). See Remaining.

### Render after an edit (I5), jetson, release build of f28ac5042, load 25

`tools/ax/render_cycles.py BIN PROJECT 20`: each cycle moves U1 by 0.1 mm, then renders `focus: U1`.

| | before (`kelvin-head`, load 27) | after |
| --- | --- | --- |
| render after an edit, median | 3,158 ms | 150 ms |
| render after an edit, max | 5,677 ms | 198 ms |
| warm render, median | 29 ms | 11 ms |
| RSS after cycle 1, after cycle 20 | 1,283, 1,604 MB (+321) | 1,041, 1,225 MB (+184) |

Memory: edits alone add 0.2 MB a cycle (19 edits, no render); edit and render add about 9.5 MB a cycle at first. 80 cycles: 1,050 MB after cycle 1, 1,223 after 20, 1,225 after 30, 1,401 after 50, 1,318 after 60, 1,407 after 80; GPU regions (`IOAccelerator`, `IOSurface` in `vmmap`) stay flat, and the physical footprint fell from 1.6 GB to 1.3 GB after ten edits without a render. The heap is freed late, not lost per cycle; I did not prove an upper bound.

### Five tasks and tools/list after the critic round (release build of f28ac5042)

`tools/list`: 10 tools, 6,957 bytes, ~1,739 tokens (5,933 bytes before the round: the descriptions now say mm, `id:`, the filters of each kind, what each check scope lists, capped counts and own-change undo).

```
pic_programmer
open                         open             text       607 B ~    151 tok       31.3 ms
1 summary                    summary          text       607 B ~    151 tok        0.1 ms
2 parts near U1              find             text       168 B ~     42 tok        0.1 ms
3 one net                    summary          text       421 B ~    105 tok        0.2 ms
4 drc                        check            text       699 B ~    174 tok       33.4 ms
5 render near U1             render           text        80 B ~     20 tok  1024x1024 png ~1398 tok     72.6 ms
total                                         text      2582 B ~    645 tok  images ~1398 tok

jetson-agx-thor-baseboard (load 25)
open                         open             text       993 B ~    248 tok      576.2 ms
1 summary                    summary          text       993 B ~    248 tok        5.7 ms
2 parts near U1              find             text      1912 B ~    478 tok        0.3 ms
3 one net                    summary          text       582 B ~    145 tok        0.8 ms
4 drc                        check            text      3539 B ~    884 tok     3360.8 ms
5 render near U1             render           text        81 B ~     20 tok  1024x1024 png ~1398 tok   3168.2 ms
total                                         text      8100 B ~   2025 tok  images ~1398 tok
```

The jetson check is larger than before (3,333 to 3,539 bytes): it now carries `capped` and the box hint for the capped rule. Its time and the cold render's are at load 25; at the earlier measurement (lower load) they were 1,979 and 1,946 ms.

## Done (brief items)

1. Baseline: above, with the commands and files.
2. Facade (`crates/engine/src/ax`, commits 333855f5f, d1850200b, 3b623c372, 03820cc16): names, summary, inspect, find, near, region DRC, ERC, typed errors with a hint, TOON encoder (test against the forms of the spec), named edits and undo. Tests: `cargo test -p kelvin-engine --lib ax::` 16 passed (debug, f28ac5042 and later).
3. MCP v2 (`crates/cli/src/ax`, `session.rs`): 10 tools, ~1,739 tokens; `--full-tools` serves the old 650-tool list; the extension hook for the plugins lane.
4. One channel: text only, TOON by default, JSON on `format: "json"`; images as image blocks (decision 1).
5. Session cache: board scene and margin per `Engine::revision()`, one GPU device, two renderers; warm cropped render 10.6 to 24.5 ms.
6. `--attach`: the app serves the v2 list (render included) on its live engine; tests `shell::attach` 8 passed (debug, f28ac5042 and later), including `an_attached_agent_reads_renders_and_proposes_with_names` (summary, render with a PNG, a named edit accepted, undo) and the two older proposal tests, which now open a copy of pic_programmer instead of a Windows path.
7. `kelvin ax`: home view, summary, inspect, find, check, render `--out`, TOON or `--json`, next hints in shell syntax, exit 2 on a bad flag or verb, `setup --print` (SKILL.md and the three registrations), `setup --install claude-code|codex|cursor` run with HOME in a scratch folder and fake `claude` and `codex` on PATH (the real configs were not touched). Tests `cargo test -p kelvin-cli --lib --bins -- ax:: mcp::` 11 and 1 passed (f28ac5042 and later), `cargo xtask comments` 0 forbidden.
8. Real stdio sessions on pic_programmer and jetson: the tables above.

## Remaining, with reasons

- **The region speed target (under 50 ms on a small jetson region) is not met** (see "Speed after the critic round"). Three costs sit in shared DRC code, outside this lane: `DrcInput::run` builds connectivity twice (`DrcBoard::new` and `rebuild_connectivity`; the first build runs `propagate_nets`, which can change item nets, so removing it needs the whole-corpus DRC oracle), every run re-reads the project for text variables, and the providers of rules that a scoped check drops still run. Each of the three is a change to `core/checks.rs` or `pcb/drc/job.rs` that the full DRC gates must cover.
- **Surprise for the owner of `crates/engine/src/pcb/item_bbox.rs`:** `drawing_bbox` returns `None` for a dimension, so `item_bbox::footprint_bbox` returns `None` for every footprint that holds one (cm5's J701, an M.2 socket). KiCad's `FOOTPRINT::GetBoundingBox` includes dimensions (`footprint_bbox.rs` ports that and gets it right). The ax facade now uses `footprint_bbox::footprint_bbox` and its own `drawing_box` (dimension through `dimension_geom::dimension_bbox`); the other users of `item_bbox` (app selection, autoplace, render library, api queries) still see `None`. I did not change the shared file.

- The disk fell under the floor once (7.7 GB free at 02:50 on 2026-12-04, `lane-cargo` refused to build) and recovered by 03:01; the release measurements after 03820cc16 were taken after that.
- `lane-cargo` now keeps cargo's exit code and prunes (fixed by the orchestrator). New: the prune that ends one run of a lane deletes artifacts that a second, concurrent run of the same lane still needs (`extern location for thiserror does not exist: .../libthiserror-1a17bb1678e9c2a8.rmeta` when a CLI test run ended during an engine test build). Run one `lane-cargo` per lane at a time.
- Each `kelvin ax` process opens the design again (jetson ~0.3 to 1 s release, ~5 s debug). A resident process would remove it; not in this scope.
- The shell has no `--violation` flag: violation numbers live in one process, so its render hints use `--box` with `--annotate drc`.
- `--attach` against a running app window was not run end to end: no window on this MacBook. The in-process test drives the app's `State` with a real engine; the TCP framing has its own test.
- The plugins lane's extension tools are served by `kelvin mcp`; the attached app does not list them (it would have to run the plugin host).
- A region violation's marker can sit at another of several equal-distance points than the full DRC's marker, and an item that crosses the region edge is reported at its worst point inside the sub-board. The violation is the same (same rule, same items); only the position differs. A region check with exact full-DRC positions would need the whole board, which is the 1.7 s whole-board check.
- `summary`, `find`, `search`, `query` and edits of an attached agent still run on the app's UI thread; they take milliseconds (jetson summary 5.7 ms and find 0.3 ms in release at load 25).

