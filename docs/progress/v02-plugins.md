# v0.2 plugins lane

Branch `lane/plugins`, base `aa7507861`. State on 2026-12-04: section "plugins" is built except the part that waits for the `ax` lane (the MCP hook and the `kelvin.find/near/summary/drc.local` bindings).

## The user's task

A hardware engineer who has a repeated edit to make (stitch vias, snap parts to a grid). Occasional use, most often after placement and before fab. Shortest path: `⌘K`, the plugin's name, `Enter`, set values, `Enter`, look at the ghost, `⌘Enter` to accept or `⌘⌫` to reject. An agent uses `execute` for a one-off and `plugin` scaffold, edit, test, run for something it will repeat.

## Done

| Item | Where | Evidence |
| --- | --- | --- |
| QuickJS sandbox: no fs, network, process or timers; 256 MB memory; 1 MB stack; 5 s outside engine calls; 120 s total; 32 KB of logs | `crates/plugins/src/{sandbox,clock,logs}.rs` | tests `endless_scripts_and_memory_hogs_are_stopped`, `the_sandbox_has_no_way_out`; MCP `for(;;){}` answers "time limit (script.js): the script ran for more than 5 s outside engine calls" |
| `kelvin` JS API; `kelvin.d.ts` is the reference | `host.rs`, `reads.rs`, `prelude.js`, `kelvin.d.ts` | tests `a_script_sees_its_own_writes_and_is_one_undo_step`, `a_preview_or_a_throw_leaves_history_and_the_unsaved_state_alone`, `attempts_take_back_only_their_own_changes` |
| Engine drafts: one run is one transaction and one undo step; park, inspect and commit a proposal; edits, undo and save are refused while a run holds a draft | `crates/engine/src/core/draft.rs` | tests `a_stepped_run_blocks_nothing_and_can_be_cancelled`, `parked_changes_are_seen_committed_once_and_refused_when_stale` |
| MCP `execute` and `plugin` (list, scaffold, test, run, reload) | `crates/cli/src/codemode.rs` | real stdio session on a copy of pic_programmer: filter, preview, apply, undo, wrong command, syntax error, endless loop, large result truncated with its size, scaffold, test, run, parameter errors |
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

MCP cost (bytes / 4): `execute` 922 B, about 230 tokens; `plugin` 1212 B, about 303 tokens. The whole `tools/list` of v02 before this lane's hook is 639 KB, about 160,000 tokens for 652 tools; the `ax` surface replaces it.

## Gates

- `lane-cargo plugins test -p kelvin-plugins`: 18 passed.
- `lane-cargo plugins test -p kelvin-app plugin`: 33 passed, 3 ignored. `... palette`: 56 passed.
- `lane-cargo plugins te core::`: 809 passed, 3 failed. Two are listed in `~/kelvin-build/fail3.txt` (drawing_sheet `every_scripted_change...`, footprint_edit read-only footprint save); `sch_symbol_editor ... without_a_cache_entry` passed on a rerun.
- `lane-cargo plugins xtask comments`: 0 forbidden.
- `lane-cargo plugins xtask roundtrip pic_programmer`: 10 byte-identical, 0 failed.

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
- The 5 s budget counts time outside engine calls, so a real DRC does not kill a script; 120 s total bounds the rest. 20,000 `apply` calls bound a runaway writer.
- The app steps a run from its poll. Reads are answered on the UI thread; `apply` and reports go to the engine thread in batches of at most 50 ms plus one call.
- A run is refused while a proposal waits; edits, undo, autosave and save are refused while a run holds a draft.
- Permissions are checked against what changed, not against command names.
- Python is not sandboxed. A project's Python plugin runs only after the user trusts its folder; later edits in that folder stay trusted. Python plugins in the user's own plugin folder need no trust.
- Nested `kelvin.plugin` calls run JavaScript only, three deep, and charge the caller.
- `length_mm` parameters reach the script as millimetre numbers; `ref` parameters default to `@selection`.
- `scaffold` never overwrites a file; an entry script that links out of its folder is refused.

## Remaining

1. **`ax` hook and facade.** Not in `v02` when this was written (`v02` head `64a897fb5`; the work is on `lane/ax`, `69819b87b`). When it lands: `git merge v02`; register `execute` and `plugin` through `EXTENSIONS` in `crates/cli/src/session.rs` (resolve that file in favour of the hook); bind `kelvin.find`, `kelvin.near`, `kelvin.summary`, `kelvin.drc.local` to `crates/engine/src/ax/` as host operations (`host.rs`, then `prelude.js`, `worker.py`, `kelvin.d.ts`); reply in TOON or JSON as the facade does; give `reference.rs` to `search` as the extension's docs; keep both tools reachable through `kelvin mcp --attach` and `crates/app/src/shell/attach.rs`; resolve `core/mod.rs`.
2. Attached `plugin test` returns the path of the before/after strip, not an image.
3. Nothing was tried in a real window (the MacBook screen is the user's). The headless runs wait for engine calls inside a frame, so their worst frames (1.5 to 2.9 s on pic_programmer, a zone refill or DRC) are engine time.
4. Cancel waits for the engine call in progress; a zone refill or a full DRC cannot be interrupted.
5. In views other than Board and Schematic the heavy calls run on the UI thread: one frame per batch or per long call. Not measured.
6. At 960 px width the proposal card (shared with agent proposals) covers the left 50 px of the plugin panel's header.
7. For other lanes: `zone.fill` reports every footprint of pic_programmer as modified although the saved footprints do not change, which inflates the `changes` count of a run; `board.add_via` with DRC is slow enough that 164 vias take seconds.
