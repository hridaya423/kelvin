# v0.2 plugins lane

Branch `lane/plugins`, base `aa7507861`. State on 2026-12-04: section "plugins" is built, every finding of the critic (`~/kelvin-build/critic/plugins.md`, review of `48db9031e`) has an outcome below, and `v02` is merged at `226e3595b` (it carries `lane/ax`). `execute` and `plugin` reach the agent through the `ax` extension hook, and scripts call the `ax` facade's one API.

## The user's task

A hardware engineer who has a repeated edit to make (stitch vias, snap parts to a grid). Occasional use, most often after placement and before fab. Shortest path: `⌘K`, the plugin's name, `Enter`, set values, `Enter`, look at the ghost, `⌘Enter` to accept or `⌘⌫` to reject. An agent uses `execute` for a one-off and `plugin` scaffold, edit, test, run for something it will repeat.

## Done

| Item | Where | Evidence |
| --- | --- | --- |
| QuickJS sandbox: no fs, network, process or timers; 256 MB memory; 1 MB stack; 5 s outside engine calls; 120 s total; 32 KB of logs | `crates/plugins/src/{sandbox,clock,logs}.rs` | tests `endless_scripts_and_memory_hogs_are_stopped`, `the_sandbox_has_no_way_out`; MCP `for(;;){}` answers "time limit (script.js): the script ran for more than 5 s outside engine calls" |
| `kelvin` JS API; `kelvin.d.ts` is the reference | `host.rs`, `reads.rs`, `prelude.js`, `kelvin.d.ts` | tests `a_script_sees_its_own_writes_and_is_one_undo_step`, `a_preview_or_a_throw_leaves_history_and_the_unsaved_state_alone`, `attempts_take_back_only_their_own_changes` |
| Engine drafts: one run is one transaction and one undo step; park, inspect and commit a proposal; edits, undo and save are refused while a run holds a draft | `crates/engine/src/core/draft.rs` | tests `a_stepped_run_blocks_nothing_and_can_be_cancelled`, `parked_changes_are_seen_committed_once_and_refused_when_stale` |
| MCP `execute` and `plugin` (list, scaffold, test, run, reload), one implementation for stdio and the attached app | `crates/cli/src/codemode.rs`, `plugin_tools.rs`, `shell/plugins/agent.rs` | real stdio session on a copy of pic_programmer: filter, preview, apply, undo, wrong command, syntax error, endless loop, large result truncated with its size, scaffold, test, run, parameter errors |
| Manifests, discovery in `<project>/.kelvin/plugins` and `<config>/kelvin/10.0/plugins`, hot reload | `manifest.rs`, `registry.rs` | numbers below |
| `kelvin plugin list, scaffold, test, run, trust, api` | `crates/cli/src/plugin.rs`, `strip.rs` | `plugin test` of both examples below; the board file is unchanged by `test` (`cmp`) |
| Warm Python worker, 4-byte length-prefixed JSON over stdio, trust per folder for project plugins | `python.rs`, `worker.py`, `trust.rs` | test `python_reloads_edits_and_a_lost_worker_changes_nothing`; stdio session: `sys.exit`, missing module, NaN result, lost process, then recovery |
| Examples: via stitching around the board edge, align parts to grid | `crates/plugins/examples/` | below |
| App: palette entries, side-panel form, ghost proposal, accept or reject, cancel, hot reload, `execute` and `plugin` for an attached agent | `crates/app/src/shell/plugins/` | app tests (`plugin` filter), headless keyboard runs and snapshots below; a temporary TCP attach test with the `kelvin` binary |

### Example plugins on a copy of pic_programmer (debug build)

```
kelvin plugin test crates/plugins/examples/align-to-grid --board pic_programmer.kicad_pcb --param refs='*' --param grid_mm=2.54
  passed; moved 6, already on grid 4, held back 53 (routed or locked); DRC new 0, fixed 0; engine 9311 ms, script 14.6 ms
kelvin plugin test crates/plugins/examples/via-stitch --board pic_programmer.kicad_pcb --param min_layers=1
  passed; placed 164 of 167 (3 refused by DRC, 32 positions without zone copper); DRC new 164, all via_dangling warnings, no new error;
  engine 7960 to 21110 ms across three runs at load average 35 to 49, script 56 to 92 ms
```

pic_programmer has a pour on one side only, so with the default `min_layers=2` the via plugin stops with an error that says so. On StickHub it placed 5 of 16 tried with 0 new violations (run at commit `bda878243`; the script's logic has not changed since).

### Keyboard flow, driven headless in the real app

`kelvin-app --size 1440x900 --scale 1 --realtime --script flow.json --at 38 --snap out.png <copy of pic_programmer with .kelvin/plugins/align-to-grid>`, with `flow.json`:

```json
[{"t":2.0,"type":"key","name":"k","cmd":true},{"t":2.5,"type":"type","text":"align"},{"t":3.3,"type":"key","name":"Enter"},
 {"t":4.0,"type":"type","text":"P10*"},{"t":4.6,"type":"key","name":"Tab"},{"t":4.8,"type":"key","name":"a","cmd":true},
 {"t":5.0,"type":"type","text":"2.54"},{"t":5.6,"type":"key","name":"Enter"},
 {"t":30,"type":"key","name":"Enter","cmd":true},{"t":33,"type":"key","name":"s","cmd":true}]
```

- The saved board differs from the corpus file in the `(at ...)` of P101 to P106 and in zone fill points. History reads "Align to Grid · You".
- With `⌘⌫` in place of `⌘Enter`, the saved board equals the corpus file byte for byte.
- A via-stitch run with `min_layers=1` and `Esc` one second after `Enter` ends with "Stopped. The design is as it was." and an unchanged file.

## Critic findings (review of `48db9031e`) and their outcomes

Commits: `3c7bbbe33` (merge of `lane/ax`), `2b21a7c06` (runtime), `cf17a9121` (one shared tool implementation), `6dd554c07` (app tests), `045ce6ed7` (second merge of `lane/ax`), `50c064ae3` (end of a run off the UI thread), `65ce1041c` (copy-budget test), `16dce422f` (merge of `v02`; `kelvin.drc.local` bound to the facade's check API). Each fix has a test that failed before it, unless the line says otherwise. MCP evidence comes from `~/kelvin-build/tmp-plugins/probe/regress.json` run with `tools/ax/mcp_session.py` against a copy of the critic's pic_programmer project and its plugin folder.

| # | Finding | Outcome | Evidence |
| --- | --- | --- | --- |
| 1 | `plugin test` ran an untrusted project Python plugin | Fixed. `testing.rs` loads with `registry::scope_of(dir)`; only a folder inside the user's plugin folder is the user's | test `testing_honours_the_trust_of_a_project_plugin`; MCP `plugin test evil` and `plugin run evil` both answer "plugin not trusted" with the file to read and the `kelvin plugin trust` command; attached app: test `an_attached_agent_uses_the_shared_plugin_tool` |
| 2 | Reads ran on the app's UI thread | Fixed. The light step answers only `selection`, `plugins`, `commands`, `help`, `mark`, `release`; every other call goes to the engine thread. The end of a run (finish, ghost inspection) and the commit of an accepted proposal go there too, and a board ghost rebuilds only the board | test `a_light_step_hands_every_engine_read_to_the_engine_step`; headless jetson run below |
| 3 | No bound on a runaway writer; one script held the stdio server for 120 s | Fixed by limits, not by MCP cancellation: 100,000 kelvin calls and 20,000 applied commands per run, nesting included; `execute` has 30 s wall, plugins 120 s | test `a_run_is_bounded_by_its_calls_and_changes`; MCP: endless `apply` loop stops at 30.2 s with "time limit", endless read loop at 2.3 s with "too many engine calls" |
| 4 | Warm Python worker kept module state | Fixed. Every run imports the entry module fresh | test `python_runs_start_from_a_fresh_module_and_cannot_panic_the_host`; MCP `pystate` answers 1 on the first and the second run |
| 5 | `execute` description lacked limits and API | Fixed. The description names every entry point, which calls speak mm and names, the limits, and TOON; `code` has its own description; `plugin` says that testing Python runs it unsandboxed and that attached writes wait for the user; `kelvin.commands()` with no words gives a grouped index | `tools/list` below; MCP `kelvin.commands()` answers 119 tokens |
| 6 | The MCP `plugin` tool was written twice | Fixed. `crates/cli/src/codemode.rs` (library) is the one implementation; the stdio server (`plugin_tools.rs`) and the app (`shell/plugins/agent.rs`) are thin callers. Scaffold gives next steps, test warns about unsaved edits, pictures are unique and inline, two tests run at a time | app tests `an_attached_agent_*`; stdio probes |
| 7 | A guest could panic the host through `mark_index` | Fixed. `mark`/`release` take a typed `{mark}`; a wrong value is "bad arguments" | MCP `pyrelease` answers "bad arguments … missing field `mark`" |
| 8 | `throw null` reported as memory limit | Fixed. Memory limit only when the shared heap says it was exhausted | MCP: "the script threw … null" with a hint |
| 9 | `module_syntax` changed the script's data | Fixed. `export` is stripped only on code lines | test `only_code_lines_lose_export`; MCP template literal keeps "export b" |
| 10 | A looping `toJSON` hung for 5 s, then misdescribed | Bounded and described: "time limit … while the thrown value was turned into text" (the 5 s stays: QuickJS cannot stop `JSON.stringify` sooner than the interrupt) | MCP 5.0 s |
| 11 | `plugin test` attached a PNG when nothing changed | Fixed | MCP test of `reader` has no image |
| 12 | Diff not net; preview moved the revision | Fixed. A change taken back in the same run is no change; take-back restores the revision (caches use a high-water mark, so no revision number is reused) | test `a_change_taken_back_in_the_same_run_is_no_change`; MCP preview answers `revision: 0` and the next read sees 0 |
| 13 | Read permissions were one permission | Fixed. `board.read` and `schematic.read` are separate; each query maps to one | test `board_and_schematic_reads_are_separate_permissions` |
| 14 | CLI worker cleanup for removed plugins never fired | Fixed. `reload` stops workers of plugins that are gone | test `workers_of_gone_plugins_stop`; `probe/worker_gone.py`: 1 worker after a run, 0 after the folder is deleted and reloaded |
| 15 | Watcher test did not hold its target | Fixed. The test asserts the 19th of 20 edits within 50 ms | test `an_edit_reaches_the_app_within_fifty_milliseconds` |
| S1 | Draft guard holes | Fixed. `begin_draft` refuses a second draft (`Busy`); `merge_undo_since` and route steps are refused during a draft; `mark_unsaved` during a draft survives the take-back | busy checks in `tests.rs` |
| S2 | Trust keyed by folder path | Fixed. Trust is keyed by the folder and the SHA-256 of its Python files; an edit needs a new trust; `scaffold` never trusts | test `project_python_needs_trust_of_its_content` |
| S3 | Python not under the network rule | Fixed for sockets: with `KELVIN_OFFLINE=1` or in a scene the worker patches `socket` to refuse and the host records each refusal. Python is still not a sandbox (a subprocess can reach the network) | test `python_runs_start_from_a_fresh_module_…` (socket part) |
| S4 | `copy_design` unbounded | Fixed. 200 MB and 5,000 entries; over it, "the design folder is too large to copy" | test `a_test_refuses_to_copy_a_crowded_design_folder` |
| S5 | Nested plugins multiplied the heap | Fixed. One counted allocator heap (256 MB) is shared by a run and every nested plugin | test `nested_plugins_share_one_memory_budget`; MCP memory hog stops at 0.6 s |

## The `ax` binding

- `execute` and `plugin` are registered through `EXTENSIONS` in `crates/cli/src/session.rs` and appear in `kelvin mcp --attach` and in `crates/app/src/shell/attach.rs` with the attach note (writes wait for the user).
- `kelvin.find`, `kelvin.near`, `kelvin.summary` and `kelvin.drc.local` are host operations in `crates/plugins/src/facade.rs` that call `kelvin_engine::ax`; `prelude.js`, `worker.py` and `kelvin.d.ts` expose them. Replies are TOON by default, `format: "json"` gives JSON.
- `kelvin.drc.local` deserializes the facade's `CheckArgs` (unknown keys refused by the facade) and runs `ax.check(&args)?.run_aside()`, so a script's DRC, which runs inside a draft, leaves the agent's violation numbering alone. A script gets every violation (`per_rule` defaults to all). The binding is the 4 lines of `facade::drc_local`; the lane's own `Ax::scope` is gone, and `crates/engine/src/ax` and `crates/cli/src/ax` equal `v02`.
- Rebinding check on jetson, box `[62,92,68,96]` (the ax critic's false clean): before, `kelvin.drc.local` answered 0 errors and had no `rules` key; after, 4 clearance errors, as the MCP `check` answers. `kelvin.drc.local({radius: 2})` answers the facade's "radius needs near".

## Agent cost (MacBook, debug build)

| What | Before the `v02` merge (`65ce1041c`) | After (`16dce422f`) |
| --- | --- | --- |
| `tools/list`, whole default surface (12 tools) | 8,945 B, about 2,236 tokens | 9,969 B, about 2,492 tokens (target under 2,500) |
| of which `execute` / `plugin` | 1,459 B / 1,655 B | unchanged; the growth is in the `ax` tools (`check` +319 B, `find` +194 B, `search` +143 B, `edit` +139 B, others less) |
| `tools/list` with `--full-tools` (652 tools) | 640,123 B, about 160,030 tokens | not re-measured |

One jetson task (`jetson-agx-thor-baseboard`): parts within 5 mm of U1, U1's pads and nets with the power nets picked out, DRC around U1.

| Route | Calls | Reply tokens | Wall |
| --- | --- | --- | --- |
| old flat tools (`--full-tools`), before | 5, plus one more (item_properties wants a UUID, not `U1`) | about 305,800 | about 53 s (DRC 46 s) |
| `ax` tools, before | 4 | about 1,306 | about 7.4 s |
| `execute`, before | 2 | about 323 (script reply 71) | script engine 532 to 764 ms |
| `execute`, after | 2 | about 320 (script reply 72) | script engine 1,138 to 1,410 ms; the facade's region DRC now loads more of the board; same answer |

## Headless jetson DRC from a plugin (finding 2)

`~/kelvin-build/tmp-plugins/drcflow/flow.sh`: the `drc-probe` project plugin runs `kelvin.query("drc.markers")` and moves R1 by 0.1 mm; `⌘K`, "DRC Probe", `Enter`, `Enter`, then `⌘Enter` to accept. A headless frame waits for the engine thread inside the frame and logs the wait, so UI time is frame time minus that wait (`drcflow/frames.py`).

| Frame | Before (`045ce6ed7`) | After (`50c064ae3`) |
| --- | --- | --- |
| the DRC call (30 to 45 s on the engine thread) | 9.4 ms UI | 6.3 ms UI |
| the frame that shows the proposal | 2,344 ms UI (finish 35 ms, inspection 85 ms, documents refresh the rest) | 54 ms UI; finish and inspection moved to the engine thread |
| the accept frame | not measured | 16.9 ms UI; the commit runs on the engine thread |
| run window 29.4 to 31.0 s | | 97 frames, UI p50 5.9 ms, p95 8.8 ms, max 119.8 ms (the `Enter` that starts the run) |

At load average 30 the idle frames before the run already reach p95 40 ms and max 193 ms, so a sub-16.7 ms worst frame cannot be shown on this machine now. The snapshot `drcflow/drc-accepted.png` shows `errors: 360` in the panel, "DRC Probe · You" in history and the board marked edited.

## Latency (MacBook, debug build, dependencies at opt-level 2)

| What | Measured |
| --- | --- |
| `execute` `1`, first call of a fresh server (cold context) | wall 3.3, 1.4, 1.3, 1.2 ms |
| `execute` `1`, second call | wall 0.9 to 1.0 ms |
| 10-line script, first call | wall 7.4 to 8.4 ms on a quiet machine; 8.0, 18.6, 51.4 ms at load average 35 to 49 |
| 10-line script, warm | wall 6.5 to 7.2 ms (up to 42 ms under load); script part 1.9 to 2.0 ms |
| Python plugin, first run (starts the worker) | wall 50 ms, script 46 ms |
| Python plugin, warm | wall 4.1 to 4.3 ms, script 0.2 ms |
| Python plugin, first run after an edit | about 30 ms |
| Hot reload, CLI/MCP: 12 plugins, nothing changed | 1.1 ms |
| Hot reload: edit, then run | wall 4.6 to 5.4 ms |
| Hot reload: edit, then `reload` | 1.4 ms |
| Hot reload, app watcher: edit to reloaded registry, worst of 20 | 32.9 ms (target 50 ms) |
| Attached app: `execute` accept reply, `plugin` list, run, test | 48.6, 6.5, 23.9, 744 ms; an endless loop answers after 5.0 s |


## Gates

- `lane-cargo plugins test -p kelvin-plugins`: 29 passed (2026-12-04).
- `lane-cargo plugins test -p kelvin-app --bin kelvin-app plugin`: 34 passed, 3 ignored. `... attach`: 11 passed (after the `v02` merge).
- `lane-cargo plugins test -p kelvin-cli --lib`: 24 passed, 1 failed: `cli::pcb_render::tests::the_ray_tracer_draws_a_demo_board_with_copper_and_models` reads `D:/kelvin/ref/...`, a Windows path; not this lane's code.
- `lane-cargo plugins xtask comments`: 0 forbidden. `check --workspace --all-targets`: passes.
- Earlier, before the critic fixes: `te core::` 809 passed, 3 failed (listed in `~/kelvin-build/fail3.txt`, other lanes' code); `xtask roundtrip pic_programmer` 10 byte-identical.

## Snapshots judged (`~/kelvin-build/tmp-plugins/snaps/`, not committed)

Scenes at 1440x900: `plugin-palette`, `plugin-form`, `plugin-form-dark`, `plugin-suggestions`, `plugin-proposal`, `plugin-proposal-dark`, `plugin-proposal-sheet`, `plugin-aligned`, `plugin-failed`, `plugin-running`. At 960x640: `small/plugin-form`, `small/plugin-proposal`, `small/plugin-failed`. Keyboard runs: `flow-proposal`, `flow-accepted`, `flow-cancel`.

Faults found there and in the keyboard runs, all corrected:

- `⌘Enter` did nothing after a run started from a field: Rune's editor consumes it. The field handler now passes the accept and reject bindings on.
- A heavy engine step did not return while the script kept calling (43 s in the pin test `a_heavy_step_returns_while_the_script_keeps_calling`), so cancel waited for the whole run. A step now returns after 50 ms plus the call in progress.
- A user's run was recorded with the plugin as an agent author; history and the card said the name twice. It is now the user's edit.
- "164 via", "63 footprints" for a zone refill that moved nothing, underscores in result keys, "0.0" defaults, "3 items" for a list of references, "0 items" for an empty list.
- The failure block named the parameter `refs` and not the field "Parts", repeated the field's hint, and printed the source line of a thrown error.
- Net suggestions showed `{slash}`; they now show the name and pass the stored one to the script.
- Misaligned integer fields, a lower-case error title, a hint that spoke of the command line, a hint that named a tool that does not exist yet.

## Decisions

- Writes apply to the live engine inside a draft, so a script reads its own writes. Commit makes one undo step; a throw, cancel or preview takes everything back and leaves undo, redo and the modified flags as they were.
- The 5 s budget counts time outside engine calls, so a real DRC does not kill a script; the wall limit bounds the rest: 120 s for a plugin, 30 s for `execute`, so a stdio client waits at most that long. 100,000 kelvin calls and 20,000 applied commands per run bound a runaway script, nesting included. The stdio server does not take MCP cancellation; the limits are the bound.
- The app steps a run from its poll. Only engine-free calls are answered on the UI thread; every read, `apply` and report goes to the engine thread in batches of at most 50 ms plus one call, and so do the end of a run and the commit of an accepted proposal.
- A run is refused while a proposal waits; edits, undo, autosave and save are refused while a run holds a draft.
- Permissions are checked against what changed, not against command names.
- Python is not sandboxed. A project's Python plugin runs, and is tested, only after the user trusts its folder; trust holds the SHA-256 of the folder's Python files, so an edit needs a new trust. `scaffold` never trusts. Python plugins in the user's own plugin folder need no trust. Each run imports the entry module fresh. Under `KELVIN_OFFLINE=1` Python sockets refuse and each refusal is recorded.
- Nested `kelvin.plugin` calls run JavaScript only, three deep, and charge the caller: one heap, one call count, one change count.
- `length_mm` parameters reach the script as millimetre numbers; `ref` parameters default to `@selection`.
- `scaffold` never overwrites a file; an entry script that links out of its folder is refused.

## Remaining

1. In views other than Board and Schematic (`may_go_away` is false there) the heavy calls and the end of a run still run on the UI thread: one frame per batch or per long call. Not measured.
2. The schematic ghost of a proposal is built by `State::ghost` in `crates/app/src/shell/attach.rs` (shared with agent proposals) through `inspect_parked` on the UI thread at each sheet rebuild. Not measured on a large schematic.
3. Starting a run (`Session::start`, panel state) costs one frame; 119.8 ms at load average 30 on jetson, not separated from the load.
4. Cancel waits for the engine call in progress; a zone refill or a full DRC cannot be interrupted.
5. Python is not a sandbox; offline covers sockets only.
6. The app watcher polls at 40 Hz.
7. Nothing was tried in a real window (the MacBook screen is the user's).
8. At 960 px width the proposal card (shared with agent proposals) covers the left 50 px of the plugin panel's header.
9. For other lanes: `zone.fill` reports every footprint of pic_programmer as modified although the saved footprints do not change, which inflates the `changes` count of a run; `board.add_via` with DRC is slow enough that 164 vias take seconds; `cli::pcb_render` test uses a Windows path.
