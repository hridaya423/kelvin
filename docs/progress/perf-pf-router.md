# Performance lane pf-router (2026-12-06)

The user's words: "even the auto router. i want that to feel 10x faster and 10x better." Brief: `docs/briefs/perf-lanes.md`. Branch: the worktree's own branch (symlink `~/Honey/kelvin-wt/pf-router`). Builds: `~/kelvin-build/pc-sh pf-router '...'` (a call that must outlast ten minutes goes through the Bash tool with `run_in_background`; `nohup` on the PC dies with the ssh session: 0xc0000142).

Three stages, each committed and written up before the next: (1) the benchmark, (2) speed of both layers with results unchanged, (3) autorouter quality.

## What the code does today

### The interactive router (KiCad's PNS, exact port)

- `RouterTool::new` (`router_tool.rs`) is one route session. `ToolBase::new` deep-clones the board (`SessionBoard.board`), then `BoardRules::new` clones it again (`rules.board`, plus nine dummy tracks for the DRC engine), then `KicadIface::new` builds the resolver (an `FxHashMap` of every board item), the length model, and the tuning geometry of every pad and via, then `Router::sync_world` adds every pad, track, via, zone and drawing to the root node.
- A commit of the router's own changes (`Engine::commit_route`) drops the tool, so the next route builds all of it again.
- `board.route` and `board.autoroute_selected` build a tool for each call.

### The autorouter (what `board.autoroute_selected` does)

KiCad's Attempt Finish Selected (Autoroute), as one command; it is not a search. For each item of the selection, in selection order, and each ratsnest edge that touches it (`UnconnectedEdge` order of the connectivity), the command starts a route at the item's anchor (`RouterTool::start`), then `Router::finish`: it takes the nearest unconnected anchor of the same net (`get_nearest_ratnest_anchor`), moves the head to it up to five times in the chosen mode (walkaround, shove, mark obstacles; the line placer, with its optimizer), and fixes the route when the head reached that anchor and the anchor's layers include the current layer. No layer change and no via is ever tried; no net order; a failed connection is left unrouted and listed (`failed`), with no rip-up. All connections of one call share one tool and are one undo step. The app's autoroute (`crates/app/src/shell/tools/route/autoroute.rs`) calls the command once for each anchor of each selected item (so one tool build per anchor) and hands each failed connection to the user for a by-hand finish.

## Stage 1: benchmark

`cargo xtask route-bench` (`xtask/src/route_bench.rs`, counters in `crates/engine/src/router/pns_counters.rs`). Sets: `small` (ecc83, pic_programmer), `medium` (multichannel_mixer, CM5_MINIMA_3), `jetson` (jetson-agx-thor-baseboard). `--nets N` picks N routed nets of two to eight pads without a zone (by a seeded hash of the net name, seed 1), strips their tracks and vias into a temp copy, and routes the open connections with today's `board.autoroute_selected` (`--mode walkaround|shove|mark`). The designer's routing is the reference (length, vias). `--steps` is the interactive bench (route start cold and again, cancel, one step). One JSON line per run: completion (connections routed / connections), nets complete, seconds per connection (median, p95, max) and total, load-independent counts per connection and per run (world builds, board clones, node branches, collision pairs, shove iterations, rules builds, tuning items built), allocation bytes and calls, peak live bytes, vias and total length against the designer's, `result_hash` (FNV of the routed items, for fresh-versus-persistent equality) and the DRC of the result (violations added over the stripped board; must be 0).

Baseline (commit e68d4ba1d plus the counters only; perf profile, Windows PC under other lanes' load, so seconds are indicative and the counts are exact):

| board | nets | completion | conns left | total s | median s/conn | p95 s/conn | vias (designer) | length / designer | DRC added | peak MB | world builds | board clones | collision pairs | alloc GB |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| ecc83 | 8 | 0.929 | 1 | 0.05 | 0.004 | 0.005 | 0 (0) | 0.972 | 0 | 2 | 12 | 24 | 27,046 | 0.11 |
| pic_programmer | 8 | 0.909 | 2 | 0.75 | 0.033 | 0.053 | 0 (3) | 0.816 | 0 | 7 | 20 | 40 | 433,972 | 0.96 |
| multichannel_mixer | 12 | 0.952 | 1 | 0.66 | 0.034 | 0.064 | 0 (0) | 1.022 | 0 | 9 | 17 | 34 | 48,688 | 0.40 |
| CM5_MINIMA_3 | 12 | 0.520 | 12 | 5.30 | 0.188 | 0.492 | 0 (16) | 1.064 | 0 | 31 | 22 | 44 | 3,998,686 | 2.09 |
| jetson | 8 | 0.375 | 5 | 10.77 | 1.129 | 3.317 | 0 (10) | 0.950 | 0 | 338 | 8 | 16 | 4,248,466 | 3.74 |

Reading: every connection builds a whole world (world builds = connections) from two board clones and a rules build, and on jetson that is 0.94 s and 326 MB of allocation (1.9 M allocation calls) for connections whose search touches 88 to 613 collision pairs. The tool build is the cost, not the routing. The autorouter completes 52 % (CM5) and 37.5 % (jetson); it never places a via.

Interactive step bench, jetson, net Net-(D35-A) (baseline):

| | cold start | start again (warm tool) | cancel | step median | step p95 | step max |
|---|---|---|---|---|---|---|
| ms | 568.3 | 0.65 | 1.41 | 0.17 | 0.39 | 0.80 |

The cold start allocates 299.6 MB in 1.88 M calls (2 board clones, 1 rules build, 1 world build, 1 tuning-items build). Once a tool exists, starts and steps are far inside the 16 ms and 8.3 ms targets; the target is the cold path, which runs after every commit (`commit_route` drops the tool), after every edit and undo (`end_route`), and for every `board.route` and every autoroute connection.

Baseline gates (baseline exe, PC; outputs kept as `gate-base-pns.txt`, `gate-base-kicad7.txt` in `C:/kelvin-build/tmp-pf-router`):

- `xtask pns-regressions`: SUMMARY 10/10 PASSED, STRICT 10/10 commits equal the log.
- `xtask pns-regressions kicad7`: SUMMARY 2/4 PASSED, STRICT 0/4 (already failing before this lane: `simple_drag_shove1` and `via_drag_walkaround1` fail, `simple_shove1` and `backspace1` pass). The gate for this lane is that this output stays identical (md5 of the file).
- engine `router::` and `core::route*` tests: 176 passed, 0 failed (`baseline-tests.log`).

## Stage 2: speed

Leads checked by counting (jetson cold start, 300 MB and 1.9 M allocations, 568 ms under load):

| lead | verdict | evidence |
|---|---|---|
| two board clones, `Rules::new` clone | refuted | `ns_board_clone` 0.2 ms: `Board` shares footprints, tracks, zones and drawings by `Arc` |
| `World::branch` copies | refuted | `branch_items_copied` 0 on every run; 2 to 6 branches per connection |
| linear `query_joints` | not hit | `joint_scans` 0 |
| the cold build itself | confirmed | rules 121 ms, iface 90 ms (resolver 63), world sync 117 ms of 328 ms; the search of a connection that routes is 1 to 30 ms |
| one world build per route / per autoroute connection | confirmed | `world_builds` = connections on every baseline run |
| eager tuning geometry | confirmed, fixed | `tuning_items_built` 1 per build; now built on first use (`OnceCell`) |
| `assemble_line` allocation | confirmed, fixed | 3 vectors of 16,385 entries (about 400 KB) per call; now one reusable scan per thread |
| optimizer corner-count constraint | confirmed, fixed | KiCad returns true on both branches; the port built and simplified a line for it. Now a unit variant that returns true |

Structural fix: **one routing world per board that outlives its commits** (`RouteSession`, `KicadIface::committed`).

- After the router's own commit (`Engine::commit_route`) the tool is kept, not dropped. The iface keeps an overlay of the tracks and vias that the commit added or changed (`board_track`, `parent_group`, tuning vias, `knows_track` read it first), so a later shove or drag finds them. Anything the overlay cannot answer drops the tool, as before: a footprint moved by the router, a changed original item, a generator group, a board whose padstacks remove unused layers (`needs_connectivity`: jetson), a commit that changed footprints, zones, drawings, groups, generators or nets (teardrops), a route still in progress.
- `board.route`, `board.autoroute_selected` and `board.autoroute` (a batch of only these) take the session's tool through the `Commit` (`command_tool`, `finish_command`, `Engine::run_with`), reset its sizes, layer pairs, settings and diff-pair mode to the command's defaults, give them back after, and keep the tool again. Any other command, undo and redo end the session (`end_route`), as before. The inputs of the tool (project file, auto track width, rules file stamp) are compared before each lend.
- Equality: `result_hash` (FNV over every routed item) of a fresh world per call (`--fresh`) and of the shared world are equal on ecc83, pic_programmer, multichannel, CM5_MINIMA and jetson. Tests: `autoroute_commands_share_one_routing_world_and_route_as_a_fresh_world_does` (walkaround and shove), `board_route_commands_share_...`, `interactive_routes_share_...` (3 routes, 1 world build against 3, equal tracks), `an_edit_or_an_undo_retires_the_shared_routing_world`.

Numbers (PC, perf profile, other lanes running, so seconds are indicative; counts are exact). Per-connection autoroute, `board.autoroute_selected` one call per connection as the app does, baseline against the shared world:

| board | world builds | total s | median ms/conn | p95 ms/conn | alloc GB |
|---|---|---|---|---|---|
| ecc83 | 12 -> 1 | 0.05 -> 0.05 | 4 -> 1 | 5 -> 3 | 0.11 -> 0.01 |
| pic_programmer | 20 -> 1 | 0.75 -> 0.15 (0.43 loaded) | 33 -> 2 | 53 -> 20 | 0.96 -> 0.09 |
| multichannel | 17 -> 1 | 0.66 -> 0.05 | 34 -> 1 | 64 -> 7 | 0.40 -> 0.03 |
| CM5_MINIMA | 22 -> 1 | 5.30 -> 0.79 | 188 -> 14 | 492 -> 135 | 2.09 -> 0.28 |
| jetson | 8 -> 3 | 10.77 -> 4.12 | 1129 -> 384 | 3317 -> 1487 | 3.74 -> 2.48 |

Jetson keeps 3 world builds because its padstacks remove unused layers and every commit changes which layers flash, so the world is rebuilt after each routed connection (the failed connections reuse it); the remaining time there is the three searches that fail (3.8 M collision pairs for one connection).

Interactive, jetson (`--steps`, indicative): cold route start 568 ms (653 ms in the last run under load); start after a commit 0.6 ms; start again after a cancel 0.6 ms; routing step median 0.17 ms, p95 0.47 ms. The 16 ms and 8.3 ms targets hold once a world exists (they did before); the world now survives commits and commands, so the cold start is paid once per edit or undo (the app's `keep_warm` builds it in the background after an edit). On jetson itself a commit still drops it (see above), so the cold start remains there; its parts today: rules 141 ms (expression board 22, engine 5, the rest is settings, the nine dummy tracks and class evaluation), iface 38 ms (resolver 33), world sync 136 ms (footprints 51, tracks 65).

Gates after the changes: `pns-regressions` and `pns-regressions kicad7` output byte-identical to the baseline files (`cmp`), engine `router::` and `core::route` tests 182 passed 0 failed (176 before, 6 new).

Not done in stage 2, with the reason: the R-tree is KiCad's (query order decides shove results), so no bulk load; the world's joint map keeps KiCad's order; the 5x gain on cold start would need the three build phases (rules, resolver, world sync) to be rebuilt incrementally after a footprint edit, which touches the port's board model.

## Stage 3: autorouter quality

(to fill)

## Gates

(to fill)

## For another lane

(none yet)

## What a reviewer should attack first

(to fill)
