# Performance lane pf-router (2026-12-06)

The user's words: "even the auto router. i want that to feel 10x faster and 10x better." Brief: `docs/briefs/perf-lanes.md`. Branch: the worktree's own branch (symlink `~/Honey/kelvin-wt/pf-router`). Builds: `~/kelvin-build/pc-sh pf-router '...'` (a call that must outlast ten minutes goes through the Bash tool with `run_in_background`; `nohup` on the PC dies with the ssh session: 0xc0000142).

Three stages, each committed and written up before the next: (1) the benchmark, (2) speed of both layers with results unchanged, (3) autorouter quality.

## The autorouter contract (2026-12-08, after the merge of `t3/ar`)

Merge `66970e91a`. Plan step 1 of `docs/progress/ar.md` and the findings of critic c-router round two (`~/kelvin-build/critic/pf-router.md`) are fixed once, for the field path and the old path.

| Finding | Fix | Test that failed first |
| --- | --- | --- |
| B1: a kept world judges a committed track as a default 0.2 mm track | `KicadIface::committed` returns false on a board with a custom rule, so the next route builds a world | `a_rule_that_reads_a_committed_track_holds_for_the_next_route` |
| B2: a default run replaces existing tracks | Without `shove` the run has its own world with every track and via locked, and `Worlds::keep` refuses a change that removes one | `a_default_autoroute_keeps_every_stub_the_same_item`, `..._partly_routed_boards_...` |
| I1: a run that ends in another view starts the router there | `finished` hands over on the board view only; `take` waits for the select tool to rest | app test `a_run_that_ends_while_another_view_shows_starts_no_router_there` |
| I2: a graphic in the selection refuses the run | The app sends `Engine::routable_items`; the command keeps its error for agents | app test `a_graphic_in_the_selection_does_not_stop_the_autoroute` |
| I3: hole to hole | Via sites are checked against every drilled hole and against the other hop (`Holes`) | `the_autorouter_drills_no_hole_too_close_to_another` |
| I3 other codes, I4 `disallow` | After the run, DRC placement codes on the result with copper zones hidden; the connection loses the layer or the vias, or is refused, and the run is laid again | `a_layer_that_a_rule_closes_to_tracks_gets_none` |
| I5: other copper after undo | The plan reads a ratsnest built from the board | `the_same_autoroute_after_an_undo_gives_the_same_copper` |
| ar 1a: a route cuts a zone | Zones that the new copper crosses are filled before and after; a zone net that lost a connection gets the same layer ban and retry | `a_track_that_would_cut_a_zone_in_two_is_refused` |
| ar 1b: length and skew | `LengthOutOfRange`, `SkewOutOfRange` refuse the connection | bench `--set ddr4` |

Deviation from the plan: 1a does not stamp the zone fill into the field as an obstacle. It bans the layer for that connection and lays the run again, which is simpler and refuses some connections that a stamp would route around. Plan step 2 or 9 can replace it.

The critic's engine attack tests on `66970e91a`: 19 of 20 pass. `critic_a_selection_with_a_graphic_still_autoroutes_its_pads` gives the unfiltered selection to the command, which still refuses it, as the report asks ("keep the command's error for agents"); the app test above covers the button.

### Critic c-router2 (`~/kelvin-build/critic/pf-router-3.md`), fixed in `3b50c8867`

The critic's 18 tests without a corpus board are in `core/route_critic_tests.rs`; all pass.

| Finding | Fix |
| --- | --- |
| B1: two zone fills under `rayon::join` deadlock | The fills run one after the other |
| B2: mass refusals | The offender is found by bisection of the run log; the prefix of the run is kept; a refusal drops entries without a new lay |
| B3: a higher priority zone that was never filled, a track beside a zone's box, a cancel | Zones above a touched zone are filled too; the box has a 5 mm reach; a cancelled run is checked again |
| B4: a skew rule that the board already broke | Measured rules are compared with the board before the run |
| I1: an unfilled zone | "Before" includes the net's own new copper |
| I2: via count and custom size rules | Both are checked after the run |
| I3: a via in a solder pad | `ViaBan` (`core/pcb_route_limits.rs`) |
| I4: the rules file changed after the world was built | The kept world is dropped when its inputs differ |
| I5: a track without a net in the kept world | The world is built again |
| I6: v02 merge | Merged |

`70dd374c3`: the I3 fix first hit-tested every solder pad of the board for every cell that the search expanded, which built the pad's polygon each time (91 % of the samples of a jetson run). `ViaBan` now looks up one 1 mm square and builds a pad's shape once. The route tests went from 1981 s to 333 s (debug).

## Plan step 2: exact corners (`9ac522f75`)

- One search pitch (50 um) replaces the ladder of four.
- A corner, a via, and the first, narrowest and last cell of each run in the tight band move to the point of largest exact slack inside their cell (rasters of 6 um, 600 nm, 60 nm, 6 nm, 1 nm). A bend between two moved points takes the posture with more exact room.
- When the placer cannot lay a path, the cells that were short are closed and the search runs again (at most 4 rounds), then once with margin. If only cells with no legal point were closed and no way is left, the failure reports a proven neck.
- When the signal layers give no route, the layers that both ends have are searched too. ecc83 `Net-(P4-PM)` needed this: B.Cu has a zone and no track once its nets are removed, so the field never searched it. The cause was the missing layer, not grid precision as `ar.md` section 3 says.
- Test: `a_channel_with_no_margin_is_routed_and_a_narrower_one_is_a_proven_neck` (an 800 um track between two 30 mm round pads at 1.600, 1.610 and 1.590 mm).
- Not done: `direct_variants`, `free_sites`, `hop_variants`, `start_variant`, `finish_variant`, the `variants` argument and explain's escape probe stay until `--no-variants` equals the default on every bench set.
- `core/pcb_route_connect.rs` is new: laying one connection or one pair leg.

Also in the head:

- `fa4c9fad8`: a layer that a zone covers for half the board or more is searched only when the other layers give no route (when at least two such other layers exist). jetson `In4.Cu` is the `+1V8` plane: 4 of 8 before, 6 of 8 after. The neck search skips places where no via may stand, which had given "-14 um too narrow".
- `b3eb80bd5`: merge of `t3/pf-route2`. The specification reader and the length tuner are in the tree but `board.autoroute` does not call them yet.
- `48c0dc302`: the neck ring of a connection goes when the connection is completed.
- `4ee4f7c20`: the DRC deadlocked on a board with a `fromTo` rule. A worker held the from-to cache lock while its cluster search waited on the rayon pool, took another length job there, and locked again. Seen in the merged head's route tests (0 % CPU, 14 threads in the lock); the code was in v02 before the merge. The paths are now searched without the lock.

## Bench of this head (PC, `perf`, `route-bench --router auto --kicad-drc`, code of `48c0dc302`)

`existing_changed` 0 and `other_nets_cut` 0 on every row. No DRC type added by Kelvin or KiCad except `unconnected_items` for the open connections and, on `partial`, the dangling tracks that the stripping leaves.

| set, board | routed | vias | s | step 1 head before the critic | ar head | old router |
| --- | --- | ---: | ---: | --- | --- | --- |
| small, ecc83 | 14/14 | 0 | 0.34 | 14/14, 0.74 s | | |
| small, pic_programmer | 22/22 | 1 | 2.02 | 22/22, 1.89 s | | |
| medium, multichannel | 21/21 | 0 | 0.49 | 21/21, 0.38 s | | |
| medium, CM5 | 25/25 | 15 | 3.47 | 25/25, 3.68 s | 25/25, 1.4 to 2.8 s | 23/25, 2.07 s |
| jetson, 8 nets | 6/8 | 10 | 327 | 3/8, 132 s | 8/8, 17 to 24 s, 1 zone cut | 6/8, 2.76 s |
| ddr4 | 0/9 | 0 | 56 | 0/9, 265 s | 2/9, 45 to 52 s, 1 length violation | |
| openair, `--nets 60` | 86/92 | 17 | 66 | | | |
| pairs, `--pairs` (off by default) | 3/4 | 4 | 41 | | | |
| partial, StickHub | 11/12 | 7 | 0.64 | | | |

jetson is slower and routes 2 fewer than the ar head. The ar head cut a `+1V8` zone; both open connections here are refused for that. ddr4 needs the specification (sizes by area) and the tuner, which are the next wiring.

## Where the time goes (same bench records; no extra build)

Seconds. "search" holds the field tiles ("of which tiles") and the corner placement. "rest" is the total less search, laying and world builds: the check after the run (DRC, zone fills, bisection), re-lays, the old fixed variants and, on `pairs`, the old gate search. The records do not time those apart.

| board | total | search | of which tiles | laying | world builds (count) | rest |
| --- | ---: | ---: | ---: | ---: | --- | ---: |
| ecc83 | 0.34 | 0.28 | 0.01 | 0.00 | 0.00 (1) | 0.05 |
| pic_programmer | 2.02 | 1.59 | 0.14 | 0.01 | 0.03 (1) | 0.39 |
| multichannel | 0.49 | 0.07 | 0.04 | 0.01 | 0.00 (1) | 0.41 |
| CM5 | 3.47 | 1.65 | 1.05 | 0.07 | 0.01 (1) | 1.74 |
| jetson | 327 | 211 | 77 | 6.4 | 3.3 (16) | 107 |
| ddr4 | 56 | 38 | 25 | 1.7 | 1.3 (7) | 15 |
| openair | 66 | 15 | 3.9 | 0.3 | 0.1 (9) | 51 |
| pairs | 41 | 0.45 | 0.37 | 0.01 | 0.04 (6) | 40 (34 in walkaround: the gate search) |

Changes that cut seconds without changing a routed result, largest first. The gains are estimates, not measurements:

1. Keep the field tiles of a connection while the world is the same (pinch rounds, the margin search, the second layer set and each re-lay build them again: 21 searches for 8 connections on jetson), and stamp neighbour tiles ahead on other threads. Tiles are 77 of 327 s on jetson, 25 of 56 s on ddr4. Expected: jetson 327 to about 260 s, ddr4 56 to about 35 s.
2. In the check after the run, fill each zone of the base board once per call and reuse it. Today every bisection step fills "before" again. Expected: up to half of the zone fill time; openair 66 to about 45 s, jetson 327 to about 290 s.
3. A cheaper open list and stamp loop (a bucket queue with the same order; scanline stamping of segments). The search without tiles is 134 s of jetson. Expected: a fifth to a third of that, 30 to 45 s.

Larger gains need results to change: plan step 4a (a lower bound that sees copper) cuts the 380 M cells that jetson expands.

## Interfaces for the second router lane

The second lane owns `core/pcb_route_spec.rs`, then `core/pcb_route_tune.rs`, then the app half of plan step 11. pf-router owns `core/pcb_route_field.rs`, `core/pcb_route_auto.rs`, `core/pcb_route_verify.rs` and every call from them into the new files. The second lane adds one `mod` line per new file to `core/mod.rs` and nothing else there. All lengths are nanometres. Both modules are pure: same input, same output, no clock, no map with random order in an output.

### `core/pcb_route_spec.rs` (plan step 3, the reader only)

```rust
pub(super) struct Window { pub(super) min: Option<i64>, pub(super) max: Option<i64>, pub(super) rule: String }

pub(super) struct NetSpec {
    pub(super) net: i32,
    pub(super) class: String,
    pub(super) partner: Option<i32>,
    pub(super) length: Option<Window>,
    pub(super) skew: Option<Window>,
    pub(super) uncoupled_max: Option<i64>,
    pub(super) via_count_max: Option<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Sizes { pub(super) width: i32, pub(super) clearance: i32, pub(super) via_diameter: i32, pub(super) via_drill: i32, pub(super) pair_gap: Option<i32> }

impl Spec {
    pub(super) fn read(board: &Board, file: &Path, project: Option<&ProjectFile>, nets: &BTreeSet<i32>) -> Spec;
    pub(super) fn net(&self, net: i32) -> Option<&NetSpec>;
    pub(super) fn sizes(&mut self, net: i32, layer: PcbLayerId, at: V2) -> Sizes;
    pub(super) fn allows_track(&mut self, net: i32, layer: PcbLayerId, at: V2) -> bool;
    pub(super) fn allows_via(&mut self, net: i32, at: V2) -> bool;
    pub(super) fn order(&self, connections: &[Connection]) -> Vec<usize>;
    pub(super) fn json(&self) -> serde_json::Value;
}
```

`sizes` and the two `allows_*` are called once per search tile and layer, thousands of times in a run: the second call with the same answer area must not run the rule engine again. `order` returns indexes into `connections` (`pcb_route_auto::Connection`): pairs with a length window, pairs, length groups (the longest direct way first), singles shortest first; equal keys keep their input order. `Window` comes from the `length` and `skew` constraints through `DrcEngine`, `fromTo` rules included. `json` is the `spec` value that `board.autoroute` will print; the app half of step 11 reads it: `{ "order": [net names], "nets": [{ "net", "class", "partner", "length": { "min", "max", "rule" }, "skew": {..}, "via_count_max" }] }`, absent keys for absent limits.

### `core/pcb_route_tune.rs` (plan step 6)

```rust
pub(super) enum Tuned {
    Reached { changes: Vec<BoardChange>, length: i64 },
    Short { length: i64, reason: String },
    Long { length: i64, reason: String },
}

pub(super) fn measure(board: &Board, file: &Path, project: Option<&ProjectFile>, net: i32) -> Option<i64>;
pub(super) fn tune(board: &Board, inputs: &RouterInputs, laid: &[BoardChange], net: i32, window: &Window) -> Result<Tuned, String>;
```

`board` is the board before `laid`; `laid` is what this run added for the net (`BoardChange::Add` only). `Reached.changes` replaces `laid` as a whole, again `Add` only, and applied to `board` puts the measured length inside the window with no new DRC placement violation. `tune` never changes an item of `board`. `measure` is the length that the DRC `length` test measures. A skew rule is a window that pf-router computes for the shorter net.

### Changes decided 2026-12-08, from `perf-pf-route2.md` "For pf-router"

1. `NetSpec.length` becomes `Vec<Window>`, one per rule that applies, in file order. `Window` stays `{ min, max, rule }`; `rule` names the rule, and with it the `fromTo` path. `measure` and `tune` take windows: `measure(board, file, project, net, window: &Window) -> Option<i64>` measures what that rule measures; `tune(board, inputs, laid, net, windows: &[Window])` ends inside all of them, or returns `Short` or `Long` whose reason names the rule that cannot be met. `json` prints `"length": [..]`.
2. `NetSpec.skew` becomes `Option<Skew>`, `pub(super) struct Skew { pub(super) window: Window, pub(super) within_pair: bool }`. `json` adds `"within_pair"`.
3. Time-domain rules give no window. The check after routing refuses what breaks them. No interface change.
4. `tune` may return plain tracks (no tuning-pattern item) in this version.
5. The check for cut zones and rules runs on tuned copper: pf-router puts `Tuned::Reached.changes` into the run before the check. `tune` needs no zone test.

### The app half of step 11

Reads from the output of `board.autoroute`: `failed[]` with `net`, `at`, `to`, `reason`, and where present `neck` = `{ "at": [x, y], "layer": name or null, "via": bool, "short_nm", "proven": bool, "blocker_net", "gap_nm", "needed_nm" }`. The tick "may move existing tracks" sets the argument `"shove": true`. `spec` appears after pf-router wires step 3.

## For the orchestrator

Ruled on 2026-12-08: the work-count clock has an entry in `docs/deviations.md` (Lane router). The kept routing world is not a deviation while each output equals a fresh world's; if a difference is found, the world is dropped in that case.

## Handoff to the autorouter agent (2026-12-07, written at the end of this lane)

The autorouter's algorithm is yours from this head (the user's order of 2026-12-07 22:05, passed on by the orchestrator). This lane made no further algorithm change after it. Everything below this section is the lane's log, oldest first; where it disagrees with this section, this section is newer.

### State at the end (2026-12-08 01:57)

Code head `6e7a7e727`; the commit that adds this text sits on top of it. The `ar` lane started from `ca96c787e`, so it must take `6e7a7e727`: it turns `shove` off by default.

PC results on this head's code:

- `cargo check -p kelvin-app -p xtask --all-targets` passes. Engine `router::` and `core::route` tests: 201 passed. App route tests: 57 passed. The CM5 test (below): passed.
- `xtask comments` passes. `pns-regressions`, `pns-regressions kicad7` and `route-oracle 1 1` are identical to the baseline files. `kicad-cli-check` fails on one place that this lane did not touch (`tools/mem/first_drag.py:6`, from v02).
- DRC violations added: 0 on all six bench boards.
- Snapshots `route-autoroute-failed`, `route-autoroute-running`, `route-selected` (tree `b7e4bc886`): judged correct.

`shove` is off by default. The Neon investigator measured that the default run moved 21 tracks and vias of two unselected nets on CM5_MINIMA_3. `core/route_world_tests.rs::a_default_autoroute_of_cm5_moves_no_track_or_via_that_was_there` failed first (9 items that were there before the run changed or gone) and passes now. With `shove: true` the run still moves existing copper of any net.

| `board.autoroute`, default | routed | vias (designer) | collision pairs |
| --- | --- | --- | ---: |
| ecc83 | 14/14 | 0 (0) | 10,603 |
| pic_programmer | 22/22 | 0 (3) | 257,829 |
| multichannel_mixer | 21/21 | 0 (0) | 44,894 |
| CM5_MINIMA_3 | 23/25 (24 with shove) | 16 (16) | 6.92 M |
| jetson | 6/8 (as with shove) | 6 (10) | 3.99 M (7.48 M with shove) |
| StickHub | 3/4 | 4 (4) | 116,986 |

Seconds on the PC at low load, median of 5, interleaved (v02 = the lane-start harness running `board.autoroute_selected` per connection, which is v02's button):

| board | v02 button | this button (`board.autoroute`) | `board.autoroute_selected` here |
| --- | --- | --- | --- |
| ecc83 | 0.04 s, 13/14 | 0.01 s, 14/14 | 0.02 s, 13/14 |
| pic_programmer | 0.56 s, 20/22 | 0.09 s, 22/22 | 0.16 s, 20/22 |
| multichannel_mixer | 0.14 s, 20/21 | 0.03 s, 21/21 | 0.05 s, 20/21 |
| CM5_MINIMA_3 | **1.14 s, 13/25** | **1.92 s, 23/25** | 0.89 s, 13/25 |
| jetson | 3.40 s, 3/8 | 1.83 s, 6/8 | 1.29 s, 3/8 |

- Slower than v02: only the app's Autoroute button on CM5, by 0.78 s (1.7 times), with 10 more connections routed. It now runs beside the frame; v02's ran on the frame.
- `board.autoroute_selected`: faster on all five, same completion.
- `board.autoroute`: not in v02.
- Interactive route start on jetson, median of 7: cold 532 ms before, 547 ms now (range 386 to 921, no measurable difference); the start after a commit is 0.5 ms (a cold start before).

The button also behaves differently from v02:

- It sends only the selected items, so it ignores the router mode and the active layer, which v02 passed on.
- It routes every connection and then hands the failed ones to the user; v02 stopped at each failure.
- It may place vias.

### Unmerged

`v02` holds none of this lane. All of it is one branch: the benchmark and counters, the speed work, the persistent router world, the via fix, `board.autoroute` with its pair option, and the app's background autoroute. The button calls `board.autoroute`, so the background autoroute does not merge without the algorithm. A textual merge with `v02` at `8ccbbf1c5` is clean; it was not built against that head.

### Where the code is

- `board.autoroute`: `crates/engine/src/core/pcb_route_auto.rs` (`Plan::read`, `route`, `try_connection`, `hop_variants`, `Worlds`), pairs in `pcb_route_pairs.rs` (opt-in `pairs`, unsolved), the background form in `pcb_route_auto_job.rs`.
- `board.autoroute_selected` (KiCad's Attempt Finish Selected): `pcb_autoroute.rs`, unchanged in behaviour.
- App: `crates/app/src/shell/tools/route/autoroute.rs` runs `AutorouteInput::run` on its own thread and merges with `board.merge_autorouted` while the engine stamp holds.
- Router port: `crates/engine/src/router/`. It is an exact port; do not change its behaviour for the autorouter (`docs/deviations.md`, rule 37).
- Pair design note, not built: `docs/progress/perf-pf-router-pairs-design.md`.

### Bench and census

- `xtask route-bench --set small|medium|jetson|pairs [--nets N] --router auto|today [--shove] [--explain] [--no-drc] [--steps] [--out FILE]`. The numbers here use `--nets 12` for medium and `--nets 8` for jetson. `today` is one `board.autoroute_selected` per connection, which is what v02's Autoroute button does. One JSON line per board: `seconds_total`, `connections`, `connections_left`, `vias`, `designer_vias`, `drc.added`, `counts` (collision pairs and nanoseconds by phase: `walkaround`, `shove`, `optimizer`; the phases nest), `failed`.
- `--explain` adds the failure census: for each failure the stage that gave up, the collision pairs of each pass, and whether each end pad can be left and has via sites. It builds a second world and probes, so never time a run with it.
- Run on the PC with the `perf` profile: `cargo build --profile perf -p xtask`, copy the exe aside, export `KELVIN_REF`, `KELVIN_ORACLE`, `KICAD_CLI`, `KELVIN_KICAD_CONFIG`, `KELVIN_OFFLINE=1` for the run only (not for cargo). Baseline harness from before this lane's router changes: `C:/kelvin-build/tmp-pf-router/xtask-baseline.exe`.
- Collision pairs are deterministic and equal on the Mac debug build and the PC, so a change can be screened on the Mac with a focused engine test; seconds only mean something on the PC.
- Gates: `xtask pns-regressions` and `pns-regressions kicad7` (identical to `gate-base-*.txt`; kicad7 fails 2 of 4 before and after), `xtask route-oracle 1 1` (identical to `h1-base-route-oracle_1_1.txt` except times), `core::route` and `router::` tests, `core/route_attack_tests.rs` (a kept world against a fresh one), `core/route_world_tests.rs` (DRC-visible faults of a kept world).

### Where the work goes (with the via fix and `shove` on)

| collision pairs | CM5 (24 of 25) | jetson (6 of 8) |
| --- | ---: | ---: |
| all | 7.47 M | 7.48 M |
| walkaround attempts that succeed | 2.19 M | 2.14 M |
| walkaround attempts that fail | 4.25 M | 1.46 M |
| shove retry that succeeds | 0.41 M | 0 |
| shove retry that fails | 0.06 M | 3.20 M |
| search for via sites | 0.53 M | 0.56 M |
| of all: inside the optimizer | 4.26 M | 3.91 M |

- Open failures: CM5 `/CM5/PCIE_PI.PWR_EN`; jetson `/CSI/CAM0.CSI2_D1-` (no via site near the far end) and `/Expansion connector/CAN3.DOUT` (one site).
- One variant can cost far more than the budget, which is only checked between variants: jetson's `CAN3.DOUT` spends 2.46 M pairs in one shove variant.
- On CM5 the first middle layer tried (`In3.Cu`, the least used) often fails where the next succeeds (one net: 1.42 M pairs, then success at 0.29 M).

### Refuted, with numbers (do not repeat)

Base: CM5 24/25 at 7.47 M pairs, jetson 6/8 at 7.48 M.

| idea | CM5 | jetson |
| --- | --- | --- |
| optimizer effort Low | 24/25, 7.30 M | 6/8, 6.99 M |
| shove time limit 100 ms | 24/25, 7.32 M | 6/8, 6.90 M |
| shove iteration limit 60 | 24/25, 7.36 M | 6/8, 6.96 M |
| walkaround iteration limit 15 | 23/25, 8.08 M | 5/8, 11.04 M |
| budget of 300 k pairs for the shove pass, between variants | 24/25, 7.47 M | 6/8, 7.46 M |
| shove retry tries almost nothing (first variant only, none where the ends share no layer) | 23/25, 7.07 M (loses `PCIE_PI.TX_N`) | 6/8, 4.29 M (saves 3.2 M) |
| middle layers ordered by past failures | identical | identical |

Started and stopped without a result: skipping only the single-via shove variants (jetson's wasted shove is all single-via; CM5's successful one has two vias), and reversing the middle layer order.

Also refuted earlier (log below): rip-up and reroute (0 accepted on every board, removed `db2530bc6`); board clones, `World::branch` copies and `query_joints` as costs.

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

`board.autoroute` (`core/pcb_route_auto.rs`, `core/pcb_route_pairs.rs`) is Kelvin's own layer over KiCad's router. One call routes the open connections of the board, of the given nets, or of the given items; the output is `{routed, connections, vias, failed[{net, at, reason}], passes[...]}`; the batch is one undo step; the same input gives the same output (wall-clock limits of the port are switched off by `time_limit::deterministic()`; the work limits count collision pairs).

Ingredients, in the order of the call:

1. Order: shortest connection first (ties by net and coordinates).
2. Variants per connection: each copper layer that both ends share; then a through via at the start (any layer of the target); then two vias with a waypoint 1.8 mm before the end. The first variant that the router completes is kept. A variant that fixed a segment and then failed is rolled back (see "Finding: failed attempts leaked").
3. Rip-up and reroute (`ripup`, default 2 rounds): for a connection that failed, up to 3 earlier routes that run within 1.5 mm of its straight line are removed from a scratch board, the failed connection is routed first and the removed ones after it; accepted only if all of them route.
4. Shove pass (`shove`): the connections that still fail are retried in shove mode, which may move tracks.
5. Pairs (`pairs`, opt-in): see below.

Numbers (PC, perf profile, `route-bench`, nets as in stage 1; time is indicative, counts are exact). "Today" is `board.autoroute_selected` (KiCad's Attempt Finish Selected) with the shared world of stage 2; "auto" is `board.autoroute`:

| board | completion today -> auto | vias auto (designer) | length / designer | DRC added | total s today -> auto | collision pairs today -> auto |
|---|---|---|---|---|---|---|
| ecc83 | 92.9 % -> 100 % | 0 (0) | 0.97 -> 0.76 | 0 -> 0 | 0.15 -> 0.01 | 27 k -> 11 k |
| pic_programmer | 90.9 % -> 100 % | 0 (3) | 0.82 -> 0.93 | 0 -> 0 | 3.6 -> 0.22 | 434 k -> 258 k |
| multichannel | 95.2 % -> 100 % | 0 (0) | 1.02 -> 1.03 | 0 -> 0 | 0.14 -> 0.12 | 49 k -> 45 k |
| CM5_MINIMA | 52 % -> 68 % | 4 (16) | 1.06 -> 1.05 | 0 -> 0 | 3.7 -> 16.2 | 4.0 M -> 25.3 M |
| jetson | 37.5 % -> 37.5 % | 0 (10) | 0.95 -> 0.95 | 0 -> 0 | 2.95 -> 10.4 | 4.2 M -> 16.1 M |
| StickHub USB pair (`--set pairs`) | 50 % -> 75 % | 2 (4) | 1.22 | 0 -> 0 | -> 3.1 | -> 0.94 M |

Reading: completion rises on four of five boards and nothing adds a DRC violation, but the connections that fail cost more than before (CM5 and jetson: the variants, the rip-up trials and the shove pass search again, 25 M and 16 M collision pairs; the target of 1 ms per connection is not met by a factor of 10^3 to 10^4 on the failing connections). The designer routes CM5 with 16 vias and jetson with 10; the autorouter completes fewer connections, so its via and length numbers are for the routed part only. The "every connection routed, fewer vias and less length than the designer" target is **not met** on CM5, jetson and StickHub.

Shared world equal to a fresh world per call: `result_hash` equal on small, medium and jetson (`--fresh`).

### Finding: failed attempts leaked (confirmed, fixed, 6b9dfc2f2)

A variant or pair attempt that fixed a waypoint (`DiffPairPlacer::fix_route`, `LinePlacer::fix_route` commit into the root of the world each time, as in KiCad) and then failed kept those segments in the routing world and in the pending changes of the tool. The next attempt collided with its own leftovers, and `take_changes` returned them as tracks that end nowhere. Evidence: `route-bench` before: DRC added `DanglingTrack` 9 (StickHub), 2 (jetson); after: 0 on the five sets. The fix is `Worlds` (`pcb_route_auto.rs`): after a failed attempt `abort`, and if the tool still holds commits, rebuild the world from the board plus the changes that were kept (`Worlds::clean`). A tool that was rebuilt is not handed back to the session. Cost: a rebuild per failed attempt that fixed something (10 to 14 per run on CM5 and StickHub).

### Differential pairs: the StickHub USB pair (not solved)

What works: `J1:3/J1:2 -> D23:2/D22:2` routes as a pair inside `board.autoroute` (pairs on) with one via pair and a skew of 0.020 mm (gate search below), also on the synthetic pair board (test `the_autorouter_routes_a_differential_pair_as_a_pair_when_asked_and_keeps_it_matched`).

What does not: `D23/D22 -> U1:30/U1:29`. Measured facts (the debug probes of this session, `zz_probe_pair`, not kept):

- `board.route_diff_pair` from `U1:30` to `D23:2` on B.Cu is "blocked by item" `D23:1` (a GND pad, 0.9 mm north of `D23:2`); the pair cannot reach the diode pads from the north. From the south the J1 leg already arrives. With a waypoint it is blocked by `C13:1` near U1.
- U1 is a QFN turned 135 degrees with pads 1.48 x 0.30 mm at 0.5 mm along a diagonal; the room around `U1:29/30` on B.Cu is taken by nets 4, 5 and 18; a via pair fits only on a strip along the 45 degree exit (a 0.4 mm grid of via waypoints finds three cells).
- The designer's route (read from the board file) leaves `U1:30` for 0.9 mm on B.Cu, drops a via at (146.95, 102.65), runs on F.Cu west of the diodes (x 145.2 to 146.5) and comes back with a via at (146.49, 108.26) south-west of `D23:2`; the F.Cu corridor has a 17.9 um free band (the investigator's measure, `router.md` Finding 4).
- 105 chained plans (gates at the pads, corners between them) all fail at the second waypoint, also with a 400 M collision-pair budget (954 s in a debug build).
- A lattice A* over the routing world as collision oracle (0.25 mm grid, fat track of the pair width) finds no corridor on F.Cu or B.Cu and cost 105 M collision pairs, 34 GB of allocation and 227 s on this board. Removed (commit 69a82b89b). The single-net variant of it (3D with vias) added DRC violations (EdgeClearance, HoleClearance) and was removed with it.

Result: with `pairs` on, StickHub completes 25 to 50 % of its connections in 66 to 92 s and adds 1 to 4 DRC violations; with `pairs` off (the default now) it completes 75 % in 3.1 s with 0 violations. The pair pass is therefore **opt-in** (`pairs: true`, `route-bench --pairs`), and the agent task t06 (StickHub USB pair in one call) is **not solved by this lane**. What would solve it, by the investigator's design and my probes: a centerline router with continuous legalization inside the 17.9 um band and a staggered via-pair finder for the QFN exit (`router.md` Finding 4); a grid cannot, a coarse grid with the PNS as oracle costs 10^8 collision pairs.

## Verdicts on the investigator's design (`neon2/router.md`)

| finding | verdict | my number |
|---|---|---|
| 1 persistent world | changed | the world now outlives the router's own commits and the commands `board.route`, `board.autoroute_selected`, `board.autoroute` (stage 2: 22 -> 1 builds on CM5, 8 -> 3 on jetson, hash equal to a fresh world). Undo, redo, footprint moves and edits still rebuild; per-edit incremental update of the world, the flashed-mask cache and the digest property test are not built. The 0.15 to 0.45 ms start on jetson is what a start costs once a world exists (0.6 ms measured after a commit). |
| 2 clearance bounds, lazy A* | not built; A* over the world as oracle refuted for speed | 105 M collision pairs on StickHub, 227 s (see above); the occupancy-bitmap variant was not tried |
| 3 autorouter quality above the designer | not reproduced | completion 100 % on three of five boards, 68 % and 37.5 % on CM5 and jetson, not above the designer |
| 4 pairs | partly confirmed | the leg to the QFN is limited by pad pitch, a GND pad and a 17.9 um neck; my failures were "does not reach its end point", not the diagonal-continuation refusal, so `buildDpContinuation` (`heads_along_x_equals_y`) was not the cause of my failures |
| 5 agent verbs | not built | `REF.PIN` for the pair verb is lane pf-ax's parser change |

For the orchestrator (a deviation, not built): the missing `(delta.x + delta.y).abs() < EPSILON` branch of `DpGateways::build_dp_continuation` makes KiCad refuse pair headings down-right and up-left; `pcb_route_pair.rs` reports it. A fix belongs to Layer 2 only (a flag), never to the interactive port.

## Gates

Run on the PC at commit 9c208fe3e (perf profile for the programs):

- Engine tests `router::` and `core::route`: 183 passed, 0 failed (182 at the end of stage 2, one new: the synthetic pair test; the StickHub test was removed with the lattice).
- `xtask pns-regressions` and `xtask pns-regressions kicad7`: output byte-identical to the baseline files recorded before the first edit (`cmp`; the baseline state of kicad7 is unchanged: `simple_drag_shove1` and `via_drag_walkaround1` fail as before, `simple_shove1` and `backspace1` pass).
- `route-bench`: DRC added 0 on small, medium, jetson and pairs for `--router auto` (the dangling-track violations of the first stage-3 runs are gone); shared world equals fresh world (`result_hash`) on small, medium, jetson.
- `xtask comments`: 0 forbidden (it listed 0 files from the PC checkout, so this gate is weak there); `xtask kicad-cli-check`: 0 places.
- Not run: `route-oracle` (needs kicad-cli and the corpus; the interactive router is unchanged apart from speed), `roundtrip`, `drc-compare` (no file writer touched).
- Not run: the app tests that reference `autoroute_selected`. The app still calls `board.autoroute_selected` once per item and anchor (it gets the shared world); the one-call `board.autoroute` conversion of `crates/app/src/shell/tools/route/autoroute.rs` is not done: it changes the app's behaviour (order, rip-up, shove, hand-over of the failures) and needs an app build and its tests, which this lane did not have the disk for.

`unsafe` proof note (`xtask/src/route_bench.rs`, `Counting`): a `GlobalAlloc` wrapper that forwards every call to `System` with the same `layout` and pointer, and only adds relaxed atomic counters. Its obligations are those of `GlobalAlloc` and they hold because nothing but the counters is added: `alloc`/`alloc_zeroed` return `System`'s pointer unchanged; `dealloc` and `realloc` receive the pointer and layout that `System` produced; the counters never allocate (no recursion). A failure would show as wrong `alloc` numbers or a crash at the first allocation, and every `route-bench` run exercises it (the bench reads the counters and the live bytes return to near zero after each run). It is in `xtask`, not in the engine or the app.

## For another lane

- Lane pf-ax: `board.route_diff_pair` takes `U1:30` and not `U1.30`; the pair verb parser should accept `REF.PIN` (parser only). The command that an agent needs in one call for StickHub's USB pair does not exist yet: `board.autoroute { nets, pairs: true }` routes the J1 leg as a pair and fails the U1 leg (see Stage 3).
- Any lane that edits the world (footprint moves, padstack changes): the shared routing world (`RouteSession`) is dropped when `committed()` is false or the `BoardShape` changed; an in-place update per edit would remove the remaining builds (jetson 3 of 8, undo, redo, footprint edits).
- Whoever works on the interactive router: `Worlds::clean` rebuilds after every failed autorouter attempt that fixed something; an undo of the root of the world (remove the items of a failed attempt) would make that free.

## What a reviewer should attack first

1. The validity rule of the persistent world: "tool exists implies board = what the tool saw plus its own commits" (`KicadIface::committed`, the overlay, `BoardShape`, `RouterInputs::same_rules`). Anything that changes a board without ending the session breaks it. The equality tests compare hashes of routed items on five boards; they do not cover a footprint moved between two routes.
2. `Worlds::clean` decides by `tool.idle()`; a failed attempt that left a commit in the overlay but not in `has_commits` would stay in the world.
3. Determinism: the autorouter uses counts of collision pairs as work limits and `time_limit::deterministic()`; the shove limits of the port are wall-clock in the interactive router and are only off inside `board.autoroute`.
4. The rip-up acceptance (`all` removed routes must route again) and `blockers` (non-pair entries within 1.5 mm): they accepted 0 rip-ups on every board of `route-bench`, so that code is unproven beyond its unit test.
5. The pair pass: `match_pairs` pairs nets by name suffix and end distance (8 mm); the plans are generated, not searched.

## Critic round (`~/kelvin-build/critic/pf-router.md`): fixes and answers

Head after the fixes: see the last commit of this file. `core::route_attack_tests` (the critic's tests, kept as they are, extended) is part of the suite: 8 tests, the property test runs 40 seeds × 14 steps by default and 150 × 20 with `ATTACK_SEEDS`, `ATTACK_STEPS`, `ATTACK_UNDOCHECK=1`.

| Finding | Fix | Evidence |
| --- | --- | --- |
| B1 previewed route stays in the kept world | The invariant is in `RouteSession`: a tool is kept only with the address of the board's `tracks` that it was built for (`keep`, `stamp`, `expire`), `put_back` drops the tool, `run_with` drops it when it does not lend it. A preview, a revert or an undo restores another `tracks`, so the tool expires. No call-site flag. | `attack_a_previewed_route_*` (2 tests) and the property test |
| B2 cancelled drag leaves a locked track unlocked | `start_drag` marks the tool `dirty`; a dirty tool is not kept (`idle()`), is dropped by `route_tool()` when no route runs, and a failed attempt does not reclaim it. Same class: any route that ends by `abort` or `cancel` leaves `dirty` or `committed` false, so no state of the tool survives into the kept world. | `attack_a_cancelled_drag_of_a_locked_track_*` |
| I1 failed route drops the user's sizes, layer pair and settings | `run_with` saves them before a lend and restores them on error, on panic and when no tool is kept (`RouteSession::restore`). | 3 `attack_the_users_route_sizes_*` tests |
| I2 pair pass counts the N leg without checking where it landed | `lands(changes, p, n, leg)` requires both nets' tracks to end at the connection's ends, else the leg is rolled back (`forget`) and counted failed. | `the_autorouter_routes_a_differential_pair_*` |
| M0 / M0b | Accepted: the bench's DRC baseline is the designer's board; the critic measured the stripped baseline too (0 added on ecc83, pic_programmer, multichannel, CM5_MINIMA). Result order: the property test compares the track list in order and passes. | critic file |
| M1 work limit only between variants | Accepted and open: one variant is bounded by the router's own iteration limits (jetson: 3.8 M collision pairs for one connection). It is the cost of a failing connection; step 3 of the order (cheap failure) addresses it. | step 3 |
| M2 `route_tests.rs` is 1,236 lines | Open, mechanical (split along `route_world_*` and the autorouter tests); done when step 4 changes the file again. | |
| M3 `pcb_route_pairs.rs` is opt-in code without a working corpus case | Kept: the synthetic pair test and the J1 leg of StickHub use it; removed when the U1 leg design (step 7) shows another way. Pairs stay off by default. | |
| M4 `SCAN` keeps 400 KB per thread | Accepted: one buffer per router thread, bounded; the worker thread of an engine lives as long as the session. | |

The property test now has previews, cancelled and fixed drags, flips, moves, deletes, undo, zones (copper on F.Cu or B.Cu), rule areas and a custom rules file (`drc_rules.set`) in its operation set. A guard asserts that each of the zone, rule area and rules-file edits succeeded at least once in the run, so the test does not pass by failing the new operations. A net-class change cannot be tested this way: the test boards have no `.kicad_pro`, so `net_classes.set` is refused; `RouterInputs::same_rules` compares the project file and is covered by `a_start_on_a_warmed_or_lent_tool...`.

`v02` at `0c935d397` test-merged with `git merge-tree --write-tree`: clean (no conflicts).

### Why the stamp cannot match a different vector

`RouteSession::keep` stores `Shared::addr(&board.tracks)`, the address of the `Arc` that holds the tracks. The tool owns a clone of the board (`ToolBase::new`: `session_board = board.clone()`), and that clone holds a strong reference to the same `Arc`, for as long as the tool lives. Two consequences: (1) the address cannot be freed and handed to another vector while the world exists, because the world's own board keeps the allocation alive; (2) the engine's board cannot mutate the vector in place, because `DerefMut` is `Arc::make_mut` and the count is at least 2, so an edit copies and the board gets a new address, which `expire` sees. A revert (undo, preview rollback) puts the earlier `Arc` back, so the board's address equals the stamp again; that is the same allocation with the same content that the world was synced to, so keeping the tool is correct. The kept world therefore holds the `Arc` it was synced to, not only its address.

### Deterministic work clock

Inside `board.autoroute` (`time_limit::deterministic()`), the port's four time limits (shove 1000 ms, walkaround cluster 100 ms, topology branch following 500 ms twice) count collision pairs, `PAIRS_PER_MS = 500`, instead of wall-clock time. Before, they were off, so one variant of a failing connection had no bound but the iteration limits (M1). A count does not depend on the load of the machine, so the result of a call is the same on every run. The interactive router is unchanged.

## Failure census (2026-12-07, head d96514f41, `route-bench --router auto`, `explain`)

All 14 failed connections of the bench have a free exit on a pad layer at both ends (0.8 mm in one of 8 directions), so no failure is a boxed-in pad.

| board | failed | needs a layer change | same layer | collision pairs of the failures: walkaround / shove | all pairs of the run | seconds |
| --- | ---: | ---: | ---: | --- | ---: | ---: |
| CM5_MINIMA_3 | 8 | 6 | 2 | 11.6 M / 7.9 M | 25.7 M | 14.4 |
| jetson | 5 | 5 (4 are CSI pair nets) | 0 | 6.5 M / 9.6 M | 16.4 M | 14.1 |
| StickHub | 1 | 0 | 1 | 0.08 M / 0.49 M | 0.95 M | 3.2 |

Seconds are indicative (loaded machine). For comparison, `board.autoroute_selected` (KiCad's Attempt Finish Selected) takes 3.7 s on CM5 and 2.95 s on jetson with 52 % and 37.5 %.

Rip-up: 0 connections accepted on every bench board (ecc83, pic_programmer, multichannel, CM5, jetson, StickHub), also in the earlier runs with 1 to 8 rounds. Removed (`db2530bc6`); each trial built a routing world (CM5: 6 builds per run).

The deterministic work clock reached no limit on any bench board (`timeouts` 0): it bounds a pathological single search and does not reduce the cost above.

What the via variants did before this census: a toggled via at the start of a route lands at the cursor when the route is fixed, so the "via at the start" variant was a via in the target pad. `c8f61eeb6` adds a single via at a free site near either end for connections whose ends share no layer (test `the_autorouter_places_the_via_along_the_route_when_no_via_fits_at_its_far_end`, which fails without the sites). Its effect on the bench is not measured yet.

Reference corpus: no command of this lane opens a file under `D:/kelvin/ref` for writing or through `Engine::open` in place. `route-bench` (`copy_project`) and `route-oracle` copy the project first, the StickHub engine test copies the folder to the temporary directory, and the app snapshots open a copy of `pic_programmer` in the lane's scratch folder.

## Step 4, per-edit world update: open

**Cost today (measured):** one routing world on jetson takes about 0.47 s: rules 227 ms (176 ms of it the board settings), item sync 189 ms (pads 73, tracks 90), interface 57 ms, board clone 0.5 ms. Mean of 8 builds, `route-bench --fresh`, perf profile, loaded PC, head d96514f41. Far over 1 ms, so the step stays open.

**Done:** the autorouter builds one world per call (no rebuild after a failed attempt, no rip-up trial worlds), and the router's own commits keep the world. Footprint moves, undo, redo and deletes drop it.

**What KiCad has in memory after an edit** (read in KiCad 10.0.8): a fresh sync, not an in-place update.

- `TOOL_MANAGER::runTool` calls `Reset( RUN )` before an inactive tool runs (`common/tool/tool_manager.cpp`), and `TOOL_BASE::Reset` deletes the router, makes a new one and calls `SyncWorld()` (`pns_tool_base.cpp`). So every start of the routing tool is a new world.
- While the tool runs, `TA_UNDO_REDO_PRE` calls `ClearWorld()`, and `TA_UNDO_REDO_POST` and `TA_MODEL_CHANGE` call `SyncWorld()` (`router_tool.cpp`).
- `InlineDrag` calls `SyncWorld()` first, with the comment that the world may be stale after a move.

`PNS::NODE` changes in place only for the router's own work (branches and commits). So Kelvin's fresh world is the one that equals KiCad's after an edit. A world updated in place for an external edit would insert the changed items last, query them in another order, and could shove differently from KiCad; the sorted `World::digest` cannot see that.

**Options that keep equality:**

1. Keep the built rules across edits that touch neither rules nor net classes, and run only the item sync: about 0.47 s to about 0.25 s.
2. Build the next world on a worker right after the edit. The app already does this while the routing tool is active (`tools/route/loan.rs` `keep_warm`, `Engine::warm_route_tool`), so a user who clicks more than about 0.5 s after an edit does not wait. A command that routes (`board.route`, `board.autoroute`) still pays the build.
3. An in-place update needs the tool's `self_cell` borrow of its board replaced and an order-independent query order, which is a change inside the port.

**Order of 2026-12-07 (orchestrator):** keep the world in step across the router's own commits and shoves, and measure against the 0.47 s. This part does not break equality: KiCad keeps its world across commits of one session.

**Why a commit still drops the world** (`KicadIface::committed`, `pns_kicad_iface/commit.rs`):

1. The board has pads or vias that remove unused layers (jetson: 466). The connectivity that decides flashing was built with the world and cannot follow, so `committed` returns false after every commit.
2. A change modifies a track or via that was on the board when the world was built (a shove pushed an existing via).
3. A footprint moved (drag).

**Design for 1 and 2:**

- `BoardRules` owns a board copy already (`RefCell<Board>`); put the connectivity behind a `RefCell` too.
- `committed` applies each change to that copy: an added track is appended; a removed one keeps its slot and leaves the connectivity; a modified one is removed from the connectivity, replaced and added again (`ConnectivityData::add`, `remove`, `update` exist).
- The resolver's uuid map learns the appended tracks, and `flashing_parent` and `flash_layer` read the rules' copy, so a via that the router added flashes by its connections, as in a fresh world.
- Appended tracks count as transient in the expression board (the index is past the dummy tracks), which only stops memoisation.
- The resolver caches are cleared after the changes.
- Footprint moves (3) keep rebuilding.

**Proof:** after each commit of the attack tests' sequences, the kept world's `World::digest` and the flashing of every via and pad layer equal a fresh world's. Measure "start after a commit" on jetson with `route-bench --steps` (568 ms today).

Undo, redo, deletes and moves from outside the router still drop the world (see the order argument above).

## The dropped via move (found and fixed 2026-12-07)

CM5 added 1 or 2 DRC clearance violations (first seen on the h2 bench, tree 2091f471c). `KicadIface::record_update` looked the pushed via up on the board that the world was built from. A via that the same world had committed earlier is not there, so the move was dropped: the board kept the via at its old position and its tracks ended at the new one. KiCad's `Commit` pushes to the board at once; the interface now remembers what it committed (`BoardChanges::written`).

- Only a via keeps its board identity through a shove, so `board.autoroute` (it places vias) had the fault and `board.autoroute_selected` (it places none) did not: 3,270 random boards through it gave 0 violations.
- Tests, both failing before the fix: `core/route_world_tests.rs` (a router-level shove of an own via; a 12-pad board on which `board.autoroute` left 2 colliding items).
- After the fix: 70 `core::route` tests pass; 2,249 random boards give 0 violations; Mac debug census: CM5 24/25, 18 vias, DRC added `IsolatedCopper +1` only (a zone island on In3.Cu beside the PCIe vias, warning); jetson 6/8, 6 vias, DRC added nothing.
- Open failures: CM5 `/CM5/PCIE_PI.PWR_EN`; jetson `/CSI/CAM0.CSI2_D1-`, `/Expansion connector/CAN3.DOUT`.

## After the third-critic head (2026-12-08, from `0cddfe834`)

- **Length tuner wired** (`core/pcb_route_close.rs`): each net with a `length` window, all its connections laid, is tuned before the post-run check, and again after every re-lay. A net that cannot reach its window is refused with the reason. The tuner hides zones, so the post-run check sees the tuned copper: `a_meander_that_would_cut_a_pour_is_not_kept` has two pour strips inside the meander's reach and outside the pads' clearance, and the net is refused with "would cut a zone of GND".
- **The result card follows undo** (`4dee3749b`): the card holds the undo depth of its run and closes with its neck marks when the history goes below it. App route tests on the PC: 73 passed.
- **Speed cut (2)** (`ce40fdb66`): the post-run check keeps the base board's unconnected counts per zone set, so the search for the offending route fills the base board once, not at every step.
- Engine route tests on the Mac: 256 passed, 0 failed, 2 ignored.

## Third critic (`~/kelvin-build/critic/pf-router-4.md`, MERGE AFTER FIXES) and v02 merge

Its tests are in `core/route_run_tests.rs` and `shell/route_autoroute_tests.rs` under plain names.

| Finding | What changed |
| --- | --- |
| I1 from-to race | v02's `is_on_from_to_path` (answer from the paths just found), with `nets_taken_as_routed` kept |
| I2 vias below the board minimum | The autorouter sets `keep_vias_at_board_minimum`: a layer switch takes max(board minimum, net class), as `ImportSizes` does in `pns_kicad_iface.cpp`. KiCad's `handleLayerSwitch` (`router_tool.cpp:1326`) takes the class value alone; hand routing keeps that. The post-run check now counts implicit size rules on new items; a via size violation turns the connection's vias off and names the rule |
| I3 card in the next project | `forget` closes the card |
| I4 merge | v02 merged; its changes to `core/mod.rs` carried into `engine_apply.rs`, `engine_open.rs`, `engine_route.rs`; lookups moved to `engine_lookups.rs` (`mod.rs` under 1,000 lines) |
| M1 via moved onto a pad | A laid path with a via on a place that takes none is dropped and the world rebuilt |
| M2 stale neck | The shove pass drops the neck with the failure |
| M3 neck after undo | The neck is kept and hidden while its connection is complete |
| M4 pinch layer at a via waypoint | Later, below |
| walk: autoroute on the frame | The Autoroute button already routes on a worker (`6e7a7e727`, not in v02 at the walk). The plan is now read on the worker too. Frame test: `the_press_of_autoroute_and_the_frames_beside_the_route_stay_under_a_frame_of_work` |

Later:

- **M4.** No case built. With one clearance for all items and a via wider than the track, the via probe is shorter than either track probe at the same point, so the report names the via and no layer. A wrong layer needs a track wider than the via, or a rule that gives tracks on the far layer more clearance than vias.
- c-router3 under M2: a net that broke no rule is refused with another net's length rule when it had shoved that net, and is not tried again without it (`shove` only).
- M5: the specification reader and the tuner are wired in since `0cddfe834` and need a critic.

## Head 2: pf-route3 merged, M4 fixed (2026-12-08)

- **M4 was real** (replaces the Later entry above): a track wider than the via, the near layer exactly wide enough and the far layer 20 um short gave "too narrow ... on F.Cu: W is 700 um away and the rules need 699 um". A pinch now takes the probe with the least room at the chosen point (`a_neck_beside_a_via_names_the_layer_that_has_no_room`).
- pf-route3 (`8d00a68d0`) merged. Its tile reuse is guarded by `clearances_read_only_item_classes`, which covers the six constraint types `PcbnewRuleResolver::clearance` queries. The allowed fields (net, net name, net class, type, layer) are fixed by the tile key or by the obstacle; areas, widths and other properties rebuild. Test: `field_tiles_are_kept_only_when_no_clearance_rule_reads_more_than_the_tile_key_holds`.
- openair, critic's form (every net, 60 nets, build before the critic fixes): 131 of 169 routed (60 before c-router2's fix), no faults. DRC added `DrillOutOfRange +20` (class drill 0.4 under the board's 0.508: I2, fixed since, `a_class_drill_under_the_board_minimum_gives_a_via_with_the_minimum_drill`) and `IsolatedCopper +3`.

- openair again at head 2's code (`18e6b18bd`): 131 of 169, no faults, DRC added `IsolatedCopper +3` only (`DrillOutOfRange` 0 added). KiCad 10.0.8 `pcb drc --refill-zones` on the same two boards: `isolated_copper` 3 to 6, `drill_out_of_range` 88 to 88, `unconnected_items` 190 to 59. The new islands are in the `/Solar_module/SW2` pours (priorities 12 and 37); one `BAT-` island goes away.
- Isolated copper stays: KiCad's own refill makes the same islands for the same copper, and KiCad's router does not avoid a pour either (`PNS_KICAD_IFACE::syncZone`, `pns_kicad_iface.cpp:1897`, adds only rule areas to the world).
- Bench at head 2 (PC, `perf`): CM5 25/25, 15 vias, 3.54 s; jetson 6/8, 10 vias, 209 s (363 s before pf-route3); result hashes equal to h12; no DRC added.

## Tuner critic (`~/kelvin-build/critic/c-tune.md`, BLOCK) (2026-12-08)

Its tests are in `core/route_tune_run_tests.rs` under plain names. Six failed before the fixes (B1, I1 twice, I2, I3, B2) and pass now.

| Finding | What changed |
| --- | --- |
| B1 routed with no copper | A cut or a refusal that reaches a net whose copper was moved to its last log entry takes every entry of that net (`lowered`, `refuse`) |
| I1 outside the window, reported routed | The post-run check asks the DRC for every routed net and refuses the ones outside, whatever the tuner returned. A net that stays open is judged on `max` only. A window that matches no copper is dropped alone |
| B2 meanders over their own net | The tuner rejects a pattern that adds a touch between copper of its net that is not joined within four widths, and offers only stretches of the routed copper, not of earlier patterns. KiCad's placer checks a pattern against itself only (`MEANDERED_LINE::CheckSelfIntersections`) and treats the same net as no collision, so it has no rule to match for a second pattern |
| I2 pair violations | `diff_pair_gap_out_of_range` and `diff_pair_uncoupled_length_too_long` on new items are checked by the tuner and after the run |
| I3 part of a net meandered | The tuner runs only when the net has no open connection left |
| M1 no cancel inside `tune` | Asked before each pattern |
| M3 time-domain rules | Covered by the post-run DRC measurement; no test |

StickHub `D19-1`, `D20-1`, `D21-1` cross their own copper before any tuning (two branches of the router, same net, no DRC violation). The tuner test skips those three.

Later:

- **I4 skew is not tuned.** The release notes must not claim skew matching.
- M2: sizes by rule area (`Spec::sizes`) have no caller in the router.
- The router's own branches of one net can cross each other (StickHub above).

## Violations are compared by identity (2026-12-08)

The post-run check compared counts for length, skew and via count, so a violation that moved to another item passed: net B laid at 26 mm beside net A at 20 mm with `skew (max 1mm)` was reported routed.

- A violation is the same one only with the same code and the same items. One that is new refuses the routed nets it names; a skew violation refuses every routed net of its rule (the two of the pair for `within_diff_pairs`).
- A net that stays open and was already flagged by that rule is left alone, and is not held to a minimum length or via count.
- A via count over the maximum is still routed again without vias first.
- Tests: `a_skew_violation_that_moves_to_the_partner_refuses_the_routed_net`, `a_via_count_violation_that_stays_on_the_routed_copper_refuses_the_net` (both failed before), `a_net_inside_the_skew_of_its_routed_partner_is_kept`.
- A net that a shove only moved is judged too, and the refusal takes the entry that moved it. A refusal also takes every later entry that removes or changes copper of the refused one (`refuse`), and the tuner leaves a net alone whose copper a later entry replaces. The first version of this change broke both without the shove tests of `route_run_tests`.
- Gate: route, matched_length and from_to tests 302 passed, 3 ignored; `check --workspace --all-targets` 0; comments 0. No bench rerun: the nine bench boards were not re-measured since head 2.
