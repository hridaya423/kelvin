# Performance lane pf-fill: zone fill

Branch of the checkout `t3-ea0fd239...` (lane link `~/Honey/kelvin-wt/pf-fill`). Builds: `~/kelvin-build/pc-sh pf-fill 'cargo build --profile perf -p xtask'` (target dir `C:/kelvin-build/target-v02-pf-fill`, cold build 20 min, edit build 9 min under 16 to 48 `rustc` of other lanes). Scratch scripts: `~/kelvin-build/tmp-pf-fill` (`pcrun.sh`, `env.sh`, `prof1.sh`).

## Gates (names and baseline before the first edit)

- `xtask zones-digest [filter]`: fill, save, FNV-1a of the written board, 26 boards. Baseline of the unchanged `v02` binary (`C:/kelvin-build/perf-bin/xtask.exe`): jetson `e8309666b62c8fe1` (two runs, 11.6 s and 13.1 s on the loaded PC). The instrumented binary gives the same digest `e8309666b62c8fe1`.
- `xtask zones-compare`: Kelvin against KiCad fills in `D:/kelvin/oracle/zones`, whole corpus (earlier records: 159 boards equal, 6,769 zones equal).
- `xtask drc-compare` with refill (earlier record: equal 301, different 0, no oracle 6).
- Engine tests `crates/engine/src/pcb/drc/tests_zone_filler.rs` (KiCad `test_zone_filler.cpp`, about 60 tests, the fill equality and regression tests) and `pcb/zone_fill/dag_tests.rs`; `cargo test -p kelvin-engine --lib -- zone`.
- New: property test, refill after random edits equals a whole refill (not written yet).

## Profile tool (commit 1)

`geom/op_trace.rs`, switched on by `KELVIN_FILL_TRACE=1`: every Clipper op of `ShapePolySet` (union, difference, intersection, xor, inflate, deflate, simplify, split_collinear, fracture, triangulate) records calls, wall time, vertices in and out under the phase path (`/first_pass/job z105 In2.Cu/prune`), and `scope` rows give the time of each stage. The report prints every row to stderr at the end of a fill, plus the concurrency of the traced ops. Times are wall times of one thread inside a loaded machine: use the counts and the ratios.

## Profile 1 (jetson, `zones-digest jetson`, PC with 16 to 48 foreign rustc; file `perf-pf-fill-profile1.txt`)

Wall 10.0 s; traced op time 27.8 s (nested ops counted twice: `triangulate` contains union and intersection rows); 43,115 ops; mean concurrency of the traced ops 2.81 (share of time at 0 ops 14 %, 1 op 32 %, 2 ops 20 %, 3 ops 8 %, 12 or more ops under 1 %). So the run keeps about 3 of 32 logical processors busy: the critical path is a chain, not total work.

The chain (zone 105 on In2.Cu, the largest fill) in the first pass: item clearance union (`holes_simplify`, 251,032 vertices in, 52,064 out) 0.89 s; the `inflate_simplify` after fracture (85,083 in) 1.09 s; the prune `inflate_simplify` (99,026 in) 0.75 s; prune `deflate` 0.30 s; rings/extents/holes difference 0.19 s; `subtract_holes_deflate` 0.14 s; triangulation of its result 0.39 s; then refill wave 0 for the same zone layer: `inflate_simplify` 0.62 s, `deflate` 0.19 s. Zones 103 (four layers In1, In3, In6, In8: about 0.36 s inflate each, 0.4 s triangulation each, run side by side), 110 (0.56 s inflate, wave 0 and wave 1 refills 0.22 and 0.32 s), 112 (0.43 s inflate, refills).

Findings so far (all unverified until counted on a quiet run):
- Unfilled concurrency: 3 of 32 processors busy; the wall time is the chain of zone 105 plus the refill waves (first pass about 4 s, waves about 1.5 s of the 10 s loaded wall).
- The refill wave inflates the fills of higher-priority different-net zones again (`refill_zone_from_cache`), which the first pass inflated already (`zone_fill_to_polygon`): same input, a different function (plain `inflate` against `inflate_with_linked_holes`), so not shareable, but each fill is inflated once per lower zone and per wave.
- 4,748 triangulations and 4,873 `simplify_union` calls (the partition of every fill into cells runs about 196 Clipper intersections and unions per fill).
- `zone.fill_selected`, `zone.fill_dirty`, `zone.fill` clone the whole `Board` first and the subset fill builds whole-board connectivity, bounding boxes and rule parts every time (see the stage rows once profile 2 runs).

## Profile 2 (jetson, quiet PC, 6 foreign rustc; stage rows)

Untraced `zones-digest jetson` on this PC: 3.1 to 8.1 s over runs depending on load (the brief's 3.1 to 4.2 s is the quiet floor); the trace's own report costs about 1.5 s of the 6.2 s the command prints (it prints 5,500 rows), so use the `wall` of the trace line, 4.0 to 4.5 s.

| stage | seconds |
| --- | ---: |
| first_pass (critical path: job z105 on In2.Cu, 1.79 s) | 1.99 |
| refill (wave 0 0.95 to 1.36, wave 1 0.52) | 1.47 to 1.91 |
| teardrops (`update_teardrops`, before the fill) | 0.24 to 0.26 |
| reevaluate_flashing | 0.10 |
| outside_board | 0.07 to 0.08 |
| island_map | 0.06 to 0.09 |
| island_refresh | 0.02 to 0.03 |
| rule_parts | 0.02 |
| rules_load, connectivity_build (inside teardrops), conditional_flashing | under 0.01 |

Job z105 In2.Cu (1.79 s): item clearances 0.63 (union of 251,032 vertices 0.55; the 657 knockout chunks sum to 0.55 s of thread time but run side by side), prune 0.57, inflate 0.20, triangulation 0.14, fracture and connect 0.09, rings, extents and holes 0.06. Refill wave 0 for z105: 0.77 (the prune inflate of 99,026 vertices 0.62). Total traced op time 13.1 s (nested ops counted twice) against 4.0 s wall; mean concurrency 3.38 ops (15 % of the time at 0 ops, 24 % at 1, 27 % at 2).

Verdicts on the leads:
- Zone 105 on the inner layer dominates through the union, inflate and prune: confirmed (the chain above; each of its Clipper calls takes the output of the one before).
- `execute_tree` without simplify is the fast path: the fill calls `inflate(..., simplify = true)` where KiCad does; not changeable (the output differs).
- The fill commands clone the whole board first: confirmed (`zone_fill`, `fill_selected`, `fill_dirty`); cost not yet measured.
- A whole refill under 0.4 s: not reachable by exact means on this structure. The first pass is one dependent chain of about 14 Clipper sweeps (z105: 1.8 s), then two refill waves with barriers (1.5 to 1.9 s), then 0.6 s of serial passes. A split of one sweep into strips or clusters is not provably the same output: the intersection point of two edges is clamped to the scanbeam where rounding detects the crossing, and the beams of a strip or cluster differ from the beams of the whole input (a vertex can move by 1 nm). The floor and what sets it are in "Floor".

## Memo of the heavy stages (commits 2 to 4)

`geom/memo.rs` (generic store keyed by a 128-bit digest of the input vertices, cost-aware eviction, 192 MB budget, off until a fill command or the app turns it on: `set_fill_memo_enabled`; the CLI jobs leave it off) and `pcb/zone_fill/memo.rs`. A hit returns what the same call returned for exactly the same input polygons, so the output is the same by construction; the digest covers every vertex, the vertex order, the closed flag and the width of each chain, and a polygon set with arcs is never memoized. Memoized: the union of the clearance holes and of the different-net clearances (`holes.simplify()`), the inflate of a higher-priority fill (first pass: `inflate_with_linked_holes`; refill: `inflate`), the whole back half of a polygon-fill zone layer (from the spoke test to the final fracture, keyed by the fill after the thermal knockouts, the unioned holes, the zone clearances, the spokes, the thermal pad holes, the same-net higher-priority outlines, the smoothed outline and the extents, plus min thickness, max error and the iterative flag), the refill of a polygon-fill zone layer, and `cache_triangulation` (keyed by the polygon set and the two flags). Hatch zones are not memoized (their back half reads more of the board).

`xtask zones-incremental [filter]` (jetson, PC, 7 foreign rustc, the cold digest equals the baseline `e8309666b62c8fe1` in every run):

| run | seconds |
| --- | ---: |
| cold fill (memo on, empty) | 3.06 to 4.07 |
| the same board again | 0.92 to 1.39 (memo hits 137 of 137) |
| fill after moving one track, memo warm from the unedited fill | 1.2 to 2.2, equal to the whole refill of the edited board in 3 of 3 edits |
| whole refill of the same edited board, memo cleared | 4.9 to 8.2 (loaded) |

Memo size after the cold fill: 113 entries, 76.6 MB. Warm floor by stage (the same board again, 1.13 s): first_pass 0.30, refill 0.26, teardrops 0.23, flashing 0.14, outside_board 0.08, island passes 0.09, rule parts 0.03.

## Fixed cost of a subset fill (commit 6)

A subset fill with no zone (`fill_board_zones_subset(board, path, &[])`, the app's `zone.fill_dirty` path with nothing to do) on jetson, `zones-incremental` trace, one block each:

| stage | before | after |
| --- | ---: | ---: |
| wall | 0.678 s | 0.234 s |
| connectivity_build (whole board, `ConnectivityData::build`) | 0.229 | 0.077 |
| first_pass setup (zone infos, board index, rule engine) | 0.187 | 0.085 (board_index 0.067, worker 0.010) |
| reevaluate_flashing | 0.104 | 0.014 |
| rule_parts | 0.076 | 0.022 |
| conditional_flashing | 0.063 | 0.032 |
| island_map | 0.017 | 0.002 |

The numbers are single runs on a PC with 4 to 10 foreign `rustc`; the connectivity row moves most with load (0.077 to 0.229 s). What changed: `reevaluate_flashing` builds a containment index of every fill: it is memoized by a digest of the fill's outline points, so the unchanged zones cost nothing; `set_conditional_flashing` runs vias and pads on rayon (each result depends on one via or pad and the zone outlines only, collected in order).
What is left is whole-board work that the engine redoes for every fill because nothing persists between fills: connectivity (`pcb/connectivity`, pf-drc's files), the bounding box of every item, the rule engine, the clone of the board in the fill commands. See "Floor".

## Per-outline triangulation (commit 6)

`cache_triangulation` with `partition = true` handled the outlines of a fill one after the other; each outline is independent, so they run on rayon now and their results are joined in outline order (the rule that pops a trailing empty polygon before the next push is applied at the join). Gate: `triangulation-digest` (partitioned and `--unpartitioned`) 26 of 26 board files equal to the baseline binary, `connectivity-digest` 26 of 26 equal.

## Gates run on commit 6 (PC, against `C:/kelvin-build/perf-bin/xtask.exe`, the unchanged `v02` build)

- `triangulation-digest`: per-board files equal (26 files). `--unpartitioned`: equal (26). `connectivity-digest`: equal (26).
- `zones-digest`: 26 of 26 equal.
- `zones-incremental jetson`: the fill after the edit equals the whole refill of the edited board (3 of 3), the subset fill with the memo warm equals the one with the memo cold (3 of 3).

## Gates run on the head build (PC)

- `zones-compare` (every corpus board against the KiCad oracle): boards 159 equal, 0 different, 0 without oracle; zones 6769 equal, 0 different, 0 open; our fill 72.7 s in all (jetson 4.9 s, vme-wren 13.5 to 15.9 s).
- `drc-compare` (with refill): every rule count equal to the oracle column; the differences file is empty (0 bytes).
- `cargo xtask comments`: 0 forbidden in 0 files.
- Property test `a_refill_after_random_edits_equals_a_whole_refill` and the other 130 zone tests: ok.

## After one edit on the other boards (`zones-incremental`, PC under load, single runs)

| board | cold fill | edit, memo warm | whole refill of the edited board | equal |
| --- | ---: | ---: | ---: | --- |
| pic_programmer | 0.131 | 0.10 (below the memo threshold, no gain) | 0.10 | yes |
| kit-dev | 0.325 | 0.067 to 0.075 | 0.29 to 0.32 | yes |
| video | 1.077 | 0.144, 0.243, 0.988 | 1.2 to 1.55 | yes |
| cm5_minima | 0.61 to 0.72 | 0.39 to 0.98 | 0.59 to 1.06 | yes |
| stickhub | 0.104 | 0.03 to 0.085 | 0.10 | yes |

The same board again on cm5_minima costs 0.107 to 0.143 s. One run printed 11.23 s; two reruns did not reproduce it (PC load).

## Floor

- Cold whole refill of jetson is about 3 s: the dependent chain of Clipper sweeps for zone 105 (In2.Cu) is 1.8 s, the refill waves with their barriers about 1.5 s, the serial passes about 0.6 s. Mean concurrency of traced ops is about 3 of 32 processors. A split of one sweep into strips or clusters is not provably the same output (scanbeam clamping of intersection points moves vertices), so the 0.4 s target is not reachable with exact output.
- After an edit the zone layers that read the edit recompute (1 to 2 s on jetson for the big zone). The memo cannot help there. What the smaller zones and the unaffected layers cost is the 0.2 to 0.3 s warm floor listed above, plus whole-board structures that every fill rebuilds (connectivity 0.08 to 0.23 s, bounding-box index 0.067 s, rule engine, board clone, `merge_filled` compare).
- 50 ms after an edit holds only on boards whose zone layers are small (stickhub, kit-dev).

## Next

1. Lazy board index and no board clone for subset fills.
2. Memo of the outside-board islands check.
3. Run `zones-compare` and `drc-compare` with refill on the head commit.

## For another lane

- pf-drc (`pcb/connectivity`): `ConnectivityData::build` costs 0.08 to 0.23 s on jetson for every fill; a connectivity that persists between fills and updates by the edited items would remove it.
- `pcb/teardrop`: `update_teardrops` costs about 0.23 s per fill on jetson (warm); not parallel and not memoized.
- pf-edit: the fill commands clone the whole `Board` and compare in `merge_filled`; patching only the zones whose fill changed would remove both.
