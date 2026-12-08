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

## Round 2, part A (verification, 2026-12-06): Neon's design for the zone fill, checked

Lab: `~/kelvin-build/tmp-pf-fill/neon-lab/` (a copy of Neon's scratch folder; its originals are untouched). Everything below was built with `rustc --edition=2024 -O` on the MacBook (Apple M4 Pro, 3 to 4 other processes running), single files, nothing on the PC. Each number is marked measured (run here), read (from code) or computed.

### Is `clipper_ref` the kernel that Kelvin ships?

Yes. `diff -r` of all 14 files (`ael.rs build.rs core.rs engine.rs minkowski.rs mod.rs msvc_sort.rs offset.rs polytree.rs rectclip.rs ring_index.rs scanbeam.rs split_scan.rs stripe.rs`) and of `rectclip/` against `crates/engine/src/geom/clipper/` at `cc0fb1965`: 0 differing lines (measured). The shipped pipeline around it also matches what Neon benchmarks: `inflate2` with `simplify` runs `ClipperOffset::execute` and then `Clipper64::execute_tree(Union, Positive)` with `preserve_collinear=false` (`clipper_ops.rs:76-94`, read), and every boolean is `execute_tree` with `FillRule::NonZero` and a `ZCallback` (`clipper_ops.rs:354-370`, read). What the lab does not cover: the arc and `z_values` handling of `ShapePolySet`, and `ClipperBuffers`.

### Reproduction of Neon's numbers

The 8 jetson cases, `clipper_ref` against `clipper_fast`, byte-exact on 8 of 8 (measured, `bin/bench_fast`, best of 3):

| case | ref ms | fast ms | speedup |
| --- | ---: | ---: | ---: |
| `in2_knockouts` union (175k in) | 103.97 | 32.54 | 3.20 |
| `z103` simplify_union (82k in) | 27.58 | 16.92 | 1.63 |
| `z105 - in2_knockouts` difference (241k in) | 133.88 | 48.46 | 2.76 |
| `z105` deflate -149 um square | 81.57 | 46.08 | 1.77 |
| `z105_def` inflate_simplify +149 um round | 238.98 | 84.00 | 2.85 |
| `z110` deflate | 42.65 | 27.89 | 1.53 |
| `z110_def` inflate_simplify | 100.95 | 50.51 | 2.00 |
| `z105_def` SINGLE execute_tree (not a shipped path) | 733.25 | 82.51 | 8.89 |

The geometric mean of the 7 shipped paths is 2.16x. The 8.89x row compares against a configuration that no zone fill runs: `lab` shows that the single `execute_tree` offset is not equal to the two pass `inflate_simplify` (different contour lengths), so the engine cannot use it. Do not quote 8.89x.

The floor witnesses reproduce (measured): the 3 polygon witness of a far away polygon moving an intersection by (5, 4) nm (`bin/lab`: `(52632, 47368)` alone, `(52637, 47364)` with the far triangle), `verify_misc` Test 2 (splitting `in2_knockouts` into its 1,610 bbox components gives 12 changed ring vertices of 2,240 rings), Test 3 (`A - (B1 u B2)` differs from `(A - B1) - B2`), Test 1 (`boolean_add(empty)` after `inflate_simplify` is the identity on 1,705 of 1,705 rings of z104, z105, z110), Test 4 (all 4 fills strictly inside the L shaped `Edge.Cuts`), and `clamp_coverage` and `clamp_coverage2` (0 of 10 remote shifts each). Caveat on the last two: the synthetic track sits at x = 300 mm and the board spans x 60 to 239 mm, so the test adds scanlines but touches no copper. It says that remote scanlines do not move vertices in 20 trials, not that a track inside the dense bus is safe.

### Fuzzing: `clipper_fast` is not exact

Neon ran 500 cases. I ran `fuzz2` (two sweeps per case, `execute_tree` and `execute`, with random `preserve_collinear`, `reverse_solution`, `ZCallback` and open paths in 1 of 5 cases; 4 clip types and 4 fill rules; output compared point by point including `z`) over 9 generators: random dense (4 scales), near parallel slanted quads, grid rectangles (horizontal runs, shared edges), horizontal runs, collinear overlaps, a small vertex pool (coincident vertices and spikes), touching rings, a tiny lattice, and huge coordinates (1e12 up to 4e18, so the 2^62 range of the products). Plus 3,000 `ClipperOffset` plus union cases per seed over all join and end types.

- `clipper_fast`, seeds 1 to 40, 10,000 cases per generator (about 3.9 million cases) plus a second run of 39 seeds on the three degenerate generators (collinear, pool, tiny lattice; 1.17 million cases): 25 cases differ (lattice scale coordinates, at most 15 units), 0 in the near parallel, grid, horizontal run, touching and huge coordinate generators, 0 one sided panics. 120,000 offset plus union cases: 0 differences.
- `fuzz3` on real jetson data (6,000 random windows of 4 to 40 mm, 43.7 million input vertices; per window: union as tree and as paths, rectangle clip, `z - in2` difference, deflate and inflate_simplify of z103, z105, z110): about 75,000 operations, 0 differences.
- The reference itself aborts on 9 of these cases (stack overflow, SIGABRT). They are not differences: both kernels run `check_split_owner`/`check_split_owner_with` (`build.rs:585-640`) and the recursion has no guard on its first call (`pts.is_none() && splits.is_some()`), so a cycle in the split lists recurses forever. Minimal input (Xor, NonZero, `fuzz2 runcase`): subject `(36,27) (63,27) (63,45) (72,45); (27,18) (27,45) (63,45); (27,45) (54,45) (54,36) (54,45) (18,45) (45,45) (45,36)`, clip `(27,45) (72,45) (9,45) (9,36)`; all horizontal collinear overlaps on y = 45. It is in `neon-lab/crash_min.txt`. KiCad's C++ `CheckSplitOwner` overflows on the same input (checked in part B: `~/kelvin-build/tmp-pf-fill/ref/crash.cpp` built with clang from KiCad's own `clipper.engine.cpp` exits with signal 11), so it is a KiCad crash and the fix is a deviation (`docs/deviations.md`, lane pf-fill). It is a pf-fill file (`geom/clipper/build.rs`), so it is mine to report: an abort of the whole process on a degenerate zone is worse than a wrong vertex.

Minimal witness (shrunk by `fuzz2 case`): three triangles `(-5,6) (8,-2) (7,-6)`, `(5,-3) (-4,6) (-4,-7)`, `(-10,12) (-13,15) (3,-2)`, Union, NonZero, either `preserve_collinear`. The reference keeps the true corner `(-4,6)` of the second triangle; `clipper_fast` drops it (output `(4,-3) (-4,5) (-4,-7)`). It vanishes at 3x scale. This is a wrong polygon, not a reordering.

Root cause (measured by dumping both AELs): at y = 6 the reference inserts the minimum `(-5,6)` after the joined pair `[-13,15>3,-2] [-10,12>3,-2]` (the `JoinWith::Right` skip in `insert_left_edge`, `ael.rs:67-72`), so the AEL after insertion has `curr_x` sequence -5, -4, -4, -5, -5, -4: not sorted. The next insertion (vertical edge, x = -4) stops at the first invalid resident from the head. Neon's `insert_left_edge` replaces the head scan by `find_last_lt` (binary search for the last edge with `edge_x < newcomer_x`) and its proof (sub-proof 4 of Finding 1) assumes `edge_x` is monotone across the AEL. The `JoinWith::Right` skip makes it non monotone, so the binary search lands after the `-5` pair where the reference stops before it. The two kernels build different AELs and then different intersection nodes.

Fix tested in `clipper_fixed/` (12 lines): a flag `non_monotone` set when the join skip is taken, `insert_left_edge` uses the head scan while it is set, and the flag is cleared at the start of the next insertion phase when a scan finds `edge_x` monotone again (the scan costs O(W) only while the flag is set). Results (measured): the 3 failing seeds and the minimal witness pass; the 8 jetson cases stay byte-exact at the same speed (2.63, 1.72, 2.75, 1.82, 2.83, 1.56, 1.99 with the machine busier); the fixed kernel has 0 differences in about 4.4 million cases (seeds 1 to 40 on 8 to 9 generators with the 9 reference crashes skipped, plus 1.17 million on the degenerate generators where the unfixed kernel fails 15 times) and 0 in 120,000 offset cases.

On real data the AEL is monotone at 100.00 % of the scanlines (44,035 scanlines of `in2` union, 70,178 of `z105 - in2`, measured with a state dump in a copy of the reference), so the failure class does not occur there; it is a rare lattice scale degeneracy. That is why 8 of 8 and 75,000 of 75,000 pass and why a final fill gate cannot find it. A port needs a differential gate over every sweep, not only over the final fills (see the plan).

### Verdict per finding

| finding | verdict | number |
| --- | --- | --- |
| 1 kernel: 2.7 to 2.8x on the real sweeps | confirmed, with a haircut | 1.53 to 3.20x per sweep, 2.16x geometric mean; the stage mix on z105 gives about 2.2x, not 3x; the 64 byte `Active` (+15 to 25 %) is not built, so not measured |
| 1 kernel: exact | refuted as stated, repaired | 25 mismatches in about 5 million fuzz cases (lattice scale), 0 on 75,000 real data operations; cause `JoinWith::Right` skip vs binary search; 12 line guard in the lab copy: 0 in 4.4 million |
| 1 SINGLE `execute_tree` 8.89x | refuted as relevant | the single pass is not equal to the shipped two pass `inflate_simplify` |
| 1 `process_horz_joins` 25 to 67x | confirmed for tree sweeps | the engine runs every boolean as `execute_tree`, so this lands on every boolean (z103 simplify_union spends 44 % there) |
| 1 no `ZCallback` on zero arc booleans 10 to 12 % | changed | the callback costs 2 % in the kernel (`zcb`: +2.2 %, +2.4 %, +10.9 %, -1.2 % on two inputs, noisy); the allocation of `z_values` in `clipper_ops.rs` is not measured here |
| 2 dirty zone pipeline (persistent index, connectivity, flashing) | plausible, not measured by Neon; matches my round 1 rows | the 0.2 s warm floor of round 1 is exactly these structures |
| 2 CLEIP with the `S_Y` certificate | unproven; replaced in my plan | the evidence is 20 synthetic edits at x = 300 mm outside the board, none inside the bus; no proof that a missing recorded interval is impossible; see "sweep journal" below |
| 3 `z105` wave 0 `inflate_simplify` equals the first pass | not settled | vertex counts equal (99,026 in, 75,659 out in both), hashes not checked; settle with a hash log in part B |
| 3 `z == changed_zone` skip | changed | z103's 0.10 s is off the critical path (wave 0 waits for z105's 0.77 s), so no wall gain until z105 is under 0.1 s; Neon's own guard text shows the skip needs the net wide condition |
| 4 teardrops 0.16 to 0.19 s | confirmed by reading | `rebuild` builds `ExprBoard` and `DrcEngine` eagerly and clones every track (`teardrop/mod.rs:73-110`); my round 1 trace shows 0.23 s; not my files |
| 4 `reevaluate_flashing` lazy | confirmed for cold fills | my round 1 memo already takes the warm cost to 0.014 s; cold 0.10 s becomes about 0.01 s |
| 4 `outside_board` exact containment | confirmed by reading | the predicate is `area(O n island) < area/2` over each outline without holes (`mod.rs:929-943`); an outline inside O that crosses no edge and misses all holes gives `area(O n I) = area(I)`; 0.07 s on the giant z105 outline |
| 4 empty `boolean_add(thermal_rings)` | needs the corpus | 1,705 of 1,705 rings equal on three zones; no corpus run yet; 20 to 90 ms on the z105 chain |
| 5 splitting by box or X is refuted | confirmed | 12 vertex diffs on 2,240 rings; the giant component holds 66.9 % of the vertices |
| 6 DCEL, GPU | confirmed refuted | no number needed beyond Finding 5 |
| (new) reference kernel aborts on degenerate input | found here | 9 aborts in about 5 million fuzz cases, same recursion in both kernels; minimal input in `neon-lab/crash_min.txt` |

### Attacking the floor claim (0.55 to 0.85 s cold, exact)

What is proven: a split by bounding box or by X is not exact (witness plus 12 real vertex diffs) and the giant component caps it at 1.31x. What is not proven: that no exact parallel sweep exists. The floor figure itself is an engineering estimate (1.5 million serial sweep vertices times 200 to 250 ns), not a lower bound.

Things Neon did not try, with what I measured:

1. A split into Y bands with a state transfer. The sweep state at a scanline is not a function of the geometry: the reference AEL is not sorted by `curr_x` after a joined pair skip (above), and the pairing of hot edges into output rings is almost never the adjacent pairing (measured on the real sweeps: only 8.1 % of the scanlines of the `in2` union and 2.1 % of `z105 - in2` have hot edges paired as 1-2, 3-4, ...; mean 88.9 and 32.0 hot edges per scanline). So a band cannot start from a guessed state and a verification of the guess would fail almost everywhere. A cheap topology only pre pass is the same work as the sweep. Verdict: not a way to a 10x.
2. Sharing sweep state between the nine layers or between the zones of one layer. The inputs differ per layer (items), per zone (own net items are not knocked out), and the union output is not associative in form (Test 3 witness). The only share is by the memo, which the round 1 design already does for equal inputs.
3. A sweep journal (my proposal; the part that does give a large factor for edits, not for the cold fill). A Clipper sweep is deterministic from the top scanline down. After one added or removed knockout, the AEL state before the first changed scanline is the base run's state, and after the last changed scanline the state equals the base run's again. I measured it: state hash of every scanline (all AEL edges with bot, top, `curr_x`, winding counts, join flag, and the position of the partner edge of each hot edge) in the base run and in a run with one extra copy of a real track (12 random positions in the dense bus, each sweep):
   - `in2_knockouts` union (44,035 scanlines): the states differ on 0.24 to 3.21 % of the scanlines (median 0.59 %), then equal for the rest of the sweep.
   - `z105 - in2` difference (70,178 scanlines): 0.24 to 2.52 % (median 1.00 %).
   - The output rings: 2,238 to 2,240 of 2,240 rings are vertex for vertex equal to the base run and in the same relative order, in 24 of 24 trials (0 to 3 rings change).
   So a runtime verified resume (restore the saved state above the first changed scanline, sweep the window, compare the state hash with the saved one at each scanline until it matches, then replay the saved output events) would recompute 0.2 to 3 % of a sweep, exact by determinism plus the explicit equality check, with no certificate and no board level argument. The compare also catches the case of the minima order changing the AEL. What it needs: checkpoints of the AEL (about 100 edges to 600 edges, tens of KB) every N scanlines, an undo log for in place changes of output points, and an event log for the suffix. Cost model (computed): memcpy of 1M vertices per stage is about 3 to 5 ms, so a chain of 8 stages is 25 to 40 ms unless the fill is stored in a chunked structure that shares unchanged rings between versions. So 1 ms is not reachable for a giant zone with copying data structures; 10 to 40 ms is.
4. Persistence across sessions. "Cold" is the first computation of a board ever. The memo keys are content digests, so the store can live on disk (mmap, 76 MB for jetson). A refill of an unchanged board then costs the digests of the zone inputs plus the read: with per item digests kept up to date by the edit core, a few ms. That is exact by construction and it is the only route I see to the 3.5 ms whole refill target; it does not make the first ever fill faster.

Conclusion on the floor: first ever fill of jetson, exact: about 0.6 to 0.9 s on the PC (kernel 2.2x, F3, F4, serial passes), not under 0.3 s without a new idea. Whole refill 3.5 ms: only as a cache hit (persistent memo plus dirty tracking). Refill after one edit: 1 ms for edits that touch no giant zone (small zones, memo and dirty tracking), 10 to 40 ms for a giant zone with the sweep journal, 0.4 to 0.65 s without it.

### Port plan, in order of gain per risk

Every step: `cargo xtask zones-compare` (159 boards, 6,769 zones equal), `cargo xtask drc-compare` (empty differences file), `triangulation-digest` and `--unpartitioned` (26 of 26), `connectivity-digest`, `zones-digest`, `roundtrip`, `zones-incremental`, `cargo xtask comments`. Steps 4 to 6 add the kernel differential gate.

0. The reference crash (stack overflow in `check_split_owner`, minimal input in `crash_min.txt`). First read KiCad's C++ for the same recursion; if C++ also recurses without bound, a guard is a deviation that stops a crash (allowed by the porting rules, needs an entry in `docs/deviations.md` in the same commit). Gate: `zones-compare` unchanged, plus the fuzz crash cases return instead of aborting.
1. Intra run memo of the prune `inflate_simplify` and of the refill after `boolean_subtract` (Finding 3). First a hash log (5 minutes, no behaviour change) to see whether the first pass and wave 0 polygons are byte equal. Content addressed, so exact by construction. Expected: up to 0.6 s of the critical path if equal. My files.
2. Dead work in my files: `reevaluate_flashing` by net and layer with a `ForceFlashed` item (cold 0.10 s), `outside_board` containment shortcut (0.07 s), `BoardIndex` as a flat vector (0.045 s). Gate: `zones-compare` plus `drc-compare` (islands feed the DRC).
3. Dead work in other lanes' files: `update_teardrops` (0.16 to 0.19 s), net filtered island search in `connectivity/algo.rs`. Give to pf-drc and the teardrop owner.
4. Kernel step A: `process_horz_joins` with ring tags and the stripe index (`horz_index.rs`). Lands on every boolean because the engine runs `execute_tree`. New gate: `xtask kernel-diff`, which runs both kernels on every Clipper call of the corpus fills and compares the trees; the lab `fuzz2` and `fuzz3` go in as unit gates (10,000 cases per generator, 6,000 real windows).
5. Kernel step B: the empty `boolean_add` guard (copper.rs:771) together with the first corpus run of step 4's gate. Only after `zones-compare` is equal on all 159 boards.
6. Kernel step C: the kinetic AEL with the `non_monotone` guard and the 4 ary heap; keep the reference kernel in the tree behind a runtime switch for `kernel-diff` and for bisecting. Expected 2.2x on the sweeps, 2.0 to 2.5x on the z105 chain.
7. Dirty zone persistence (Finding 2 step 1): persistent `BoardIndex`, `RuleParts`, connectivity and the memo store, no board clone in the fill commands. Gives the whole refill of an unchanged board in the ms range. Needs pf-drc and pf-edit (shared structures).
8. Research with a measured start: sweep journal (point 3 above) in `Clipper64`; a disk memo.

### Reproduce

`cd ~/kelvin-build/tmp-pf-fill/neon-lab; ./bin/bench_fast; ./bin/fuzz2 10000 <seed>` (`FUZZ_KINDS=a,b` to select generators, `fuzz2 case` shrinks the stored witness); `./bin/fuzz3 3000 <seed>`; `./bin/sigexp in2 12` and `./bin/sigexp diff 12` (the state hash experiment); `./bin/dbg_case` (the two AEL dumps); `bin/fuzz2f` and `bin/bench_fixed` use `clipper_fixed/`.


## Round 2, part B (new worktree `pf-fill2`, branch `t3/pf-fill-round2` from `cc0fb1965`)

State at the first disk stop (nothing committed yet, nothing of part B built or run; edits in the worktree, see `git status`):

- Memo repair (critic findings Important 1 to 3): `geom/memo.rs` is a `Memo` value with an owner (the registry in `zone_fill/memo.rs` holds one `Memo` per board path, `release_fill_memo` and `release_all_fill_memos` free it), a byte budget charged with true heap bytes (`heap_bytes` on `ShapeLineChain`, `ShapePolySet`, triangulations, `RTree`, `PolyContainmentIndex`), a random seed per `Memo` in the hasher, and no global store. A policy switch `set_fill_memo_enabled` replaces the old global switch; the gates read `KELVIN_FILL_MEMO=on`, `KELVIN_FILL_MEMO_MIN_VERTICES` and `KELVIN_FILL_MEMO_WARM=1` so that each gate runs once with the memo off and once on, and both runs must print equal results.
- Property test `a_refill_after_random_edits_equals_a_whole_refill` (module `incremental` in `zone_fill/tests.rs`) compares against a memo-off refill, counts hits, requires hits after an undo, and covers 10 edit kinds.
- Reference crash: the C++ build crashes on the same input, so the guard in `check_split_owner` (`geom/clipper/build.rs`) is a deviation. Entry in `docs/deviations.md` (lane pf-fill); test `geom::clipper::tests::split_owner_cycle_ends_instead_of_overflowing_the_stack`. The decision belongs to the orchestrator: see "For the orchestrator".
- Finding 3: `post_knockout_min_width_prune` is memoized as a function (key tag 9: the fill, the same-net apron, `min_thickness`, `max_error`). Real hit count on the cold jetson is not measured yet.
- Dead work: `reevaluate_flashing` is lazy by (net, layer); `remove_islands_outside_board` skips Clipper for an island whose bounding box no outline edge touches (inside or outside by one vertex test). Neither is built or measured yet.

## For the orchestrator

- Disk stop (2026-12-06 21:0x): drive D has 14.7 GB free and the build guard (rule 27) refuses every build under 15 GB. No build, gate or test of part B has run. Everything above is uncompiled except that the first `cargo check` (snapshot before the crash guard, the prune memo and the lazy flashing) found one error, `self` in the free function `zone_fill_to_polygon`, which is fixed by a `memo` parameter (not rechecked). I resume when drive D is back over 15 GB, or when you say that another drive may be used.
- Deviation to decide: the `check_split_owner` guard (entry in `docs/deviations.md`, lane pf-fill). The exact port aborts the process on the lattice input of the entry; the guard changes no output of an input that does not crash.

## Round 2 fixes asked by the critic (branch `t3/pf-fill-fixes`)

1. Gates with the memo on: `KELVIN_FILL_MEMO=on` (policy from process start), `KELVIN_FILL_MEMO_MIN_VERTICES=<n>`, `KELVIN_FILL_MEMO_WARM=1` (fill twice, compare written boards) are read by every `xtask` command. The gate script `~/kelvin-build/tmp-pf-fill/gateall.sh` runs each digest gate, `zones-compare` and `drc-compare` once with the memo off, once on at the shipped threshold, and once on at threshold 1 with the warm check.
2. Property test: `xtask zones-attack gate` is the critic's harness (31 edit kinds, memo-paused baseline with the store kept warm, written boards and every zone triangulation compared, undo and redo). It runs the 13 runs of the critic's table 2 and fails on a mismatch, on a run with 0 hits and on an undo with no hit. The in-engine test `a_memoized_refill_after_random_edits_equals_a_refill_without_the_memo` stays as the quick check that runs on the Mac (10 edit kinds, memo-off baseline, undo hit asserted).
3. The arc check in `Hasher::chain` is reached by a chain with a real arc (unit test `geom::memo::tests::a_set_with_an_arc_is_never_keyed`); the critic's runs never reached it because zone outlines carry no arcs into the hashed stages. It stays as the guard of that key: it costs one field read.
4. Digest width: 128 bits (`Digest = u128`, two 64-bit lanes with a per-`Memo` random seed in both). A hit returns the stored value on digest equality alone. For `n` entries the chance of any collision is below `n^2 / 2^129`: 1.5e-29 for 100,000 entries and 6.5e-27 at the most that the 192 MB budget can hold (2.1 million entries of 96 bytes of bookkeeping each). The mixer is not a cryptographic hash, so a project file cannot be assumed harmless against a chosen collision, but the seed is drawn per `Memo` from the process's random state and never leaves it, so a file written in advance cannot steer it.
5. Memory ownership: `Engine::open` holds a `FillMemoOwner` for its board file; dropping the engine (project closed or replaced) releases the memo of that board, and a fill of another board replaces it.

## Fixes after the second critic (branch `t3/pf-fill-final`, from `e6ead1ac3`)

Report: `~/kelvin-build/critic/pf-fill2.md` (0 blockers, 1 important, 7 minor).

1. `DynamicStripeIndex::point_in_ring` returned `IsOn` on a ring whose every vertex lies on the query line; the ring test returns `IsOutside`. Fixed. Unit tests compare the two on random and flat rings at both threshold sets and fail without the fix. No end-to-end run showed it: the stripe branch runs only for an output ring of more than 64 points, and such a ring would have to lie wholly on one scan line. The critic found no such case in 4.6 million kernel cases and 353,211 corpus calls, and I could not build one through the sweep, so the proof is the direct test.
2. The stripe thresholds are a `StripeThresholds` value; the lowered set exists only under `cfg(test)` or the `kernel-oracle` feature (a thread-local switch). The fuzz has `flat_rings` and three large generators (`big_rects`, `big_orthogonal`, `big_frame`) that build the stripe index at the shipped thresholds; a test requires that they do.
3. The reference kernel holds no guard. It counts the depth of `check_split_owner` and unwinds with `ReferenceWouldOverflow` at 4,000. A case is `reference would overflow` only when the reference unwinds and the shipped guard fired; either one alone is a difference. In the fuzz 473 of 4,132,000 cases are of this kind: the recursion that does not end is not a ten-input curiosity.
4. `kernel-diff` compares the accepted flag.
5. A fuzz seed mixes a hash of the whole generator name.
6. Flashing and island passes are in `zone_fill/flashing.rs`; `zone_fill/mod.rs` has 930 lines.
7. `Memo::clear` is removed.
8. Memo memory, below.

Step A numbers on `e6ead1ac3`: `kernel-diff` 159 boards, 353,211 boolean and 57,678 offset calls, 0 different, 0 guard hits (memo off and on); `kernel-fuzz` 3,720,000 cases, 0 different. The critic added the same with the thresholds lowered (fuzz 3,720,000 cases, corpus 0 different) and 920 large cases.

### Memo memory

Policy: an entry unused for three fills is dropped; the budget is twice what stays, from 16 to 192 MB; each open board has its own memo and all of them together hold at most 192 MB (the least recently used board is released); a memo with no fill for 60 s is released by a thread that sleeps until the earliest memo is due (without a memo it sleeps until one is added; a memo that a fill holds past its due time gets a further 60 s, and the release still comes 60 s after the fill ends).

PC, `zones-attack profile` (first fill, then ten random edits with a refill each):

| board | held after the first fill | held after 10 edits | a flat 192 MB budget would hold | hit rate | refill median | freed by the release / counted |
| --- | --- | --- | --- | --- | --- | --- |
| jetson | 134.0 MB (122 entries) | 189.8 MB | 192.0 MB | 80.9 % (1,132 of 1,399) | 2.08 s | 189.9 / 189.8 MB |
| video | 12.7 MB (8) | 17.9 MB | 41.5 MB | 79.5 % (62 of 78) | 0.29 s | 17.9 / 17.9 MB |
| CM5 | 12.9 MB (34) | 20.2 MB | 68.9 MB | 64.4 % (282 of 438) | 0.78 s | 20.2 / 20.2 MB |

- The counted bytes equal the live heap bytes (counting allocator, feature `alloc-count`): ratio 1.00. Process private bytes are higher: on jetson they grow 250 to 275 MB with the memo and 44 to 62 MB without it, for 134 MB held. The rest is memory that the Windows heap keeps committed. Private bytes after a release are not measured.
- Jetson gains little: an edit that changes every key (custom rule, board outline) keeps the old and the new entries for three fills, up to the cap.
- The first refill after a release is a cold refill. Nine runs each, fresh process, 34 to 38 foreign rustc, median with an empty memo against no memo: jetson 5.00 against 5.39 s, video 0.85 against 0.93 s, CM5 0.60 against 0.62 s.
- 60 s: a release costs one cold refill instead of a warm one (jetson about 5 s instead of 2 s, the small boards under 1 s) and returns up to 190 MB. The time is a judgment on those numbers; I have no record of the pauses between real edits.
- Not done: release when the app goes to the background. Rune's `AppSpec` (rev `eb5ae6c`) gives the app no focus or occlusion callback; the idle release covers that case after 60 s.
- Aging costs hits in the edit gate: 54,110 against 56,402 before, and every undo still hits.

### Final gates (2026-12-07)

On the fix head before the merge of `v02` (`9e40ab282`), PC:

- `kernel-diff` memo off: 159 boards, 353,211 boolean and 57,678 offset calls, 0 different, 0 guard hits. Memo on (min 1): 345,758 and 55,383 calls, 0 different, 0 guard hits.
- `zones-attack gate`, 13 runs: 349 steps, 54,110 hits, 7,252 misses, 0 mismatches, 0 undo without hit.
- Digests (zones, triangulation, unpartitioned triangulation, connectivity) equal to `v02` with the memo off, on, and warm at min 1. `zones-compare` 159 boards and 6,769 zones equal in all three. `drc-compare` 301 equal, 0 different, 6 without oracle, memo off and on.
- `roundtrip`: the 3 failures of the base. `comments`: 0.

On the head with `v02` `12cf575c4` merged (`02f451e0f`), PC:

- `cargo check --workspace --all-targets`: exit 0.
- `kernel-fuzz 10000 40`, stripe thresholds lowered: 4,132,000 cases, 0 different, 473 reference would overflow, 643,223 stripe builds. Shipped: the same counts, 6,405 stripe builds.
- `zones-digest`: 26 boards equal to base with the memo off, on, and warm at min 1.
- `zones-compare`: 159 boards, 6,769 zones equal, memo off and on.
- No file under `D:/kelvin/ref/kicad` was written by these runs or since 2026-12-06 20:00.
- Not repeated on the merged head: `kernel-diff`, `zones-attack`, `drc-compare`, the other digests and `roundtrip`. The merge brought no change under `geom/` or `pcb/zone_fill/`.

## Kernel step C: kinetic active edge list (branch `t3/pf-fill-stepc2`)

PC, drive D, builds of `930c3e0f5` on `v02`:

- `kernel-diff` memo off: 159 boards, 353,211 boolean and 57,678 offset calls, 0 different, 0 guard hits. Memo on (min 1): 346,163 and 55,384 calls, 0 different, 0 guard hits.
- `kernel-fuzz 10000 40`: lowered 4,132,000 cases, 0 different, 473 reference would overflow, 643,223 stripe builds, 50,101,898 block splits. Shipped: 4,132,000, 0 different, 473, 6,405 stripe builds, 133,381 block splits.
- `zones-attack gate`: 349 steps, 54,111 hits, 0 mismatches, 0 undo without hit.
- Zones, triangulation and connectivity digests equal to base with the memo off, on and warm. `zones-compare` 159 boards and 6,769 zones equal in all three. `drc-compare` 301 equal, 0 different, 6 without oracle, memo off and on.
- `roundtrip`: the 3 failures of the base. `comments`: 0. `cargo check --workspace --all-targets`: exit 0.

Cold fill, memo off, step C merged with `v02` `530b277b2` against that `v02`, both built the same day, PC, all runs under foreign load (indicative only). The ratio is the median of the per-pair ratios. An earlier table here gave 1.9, 1.5 and 1.3: its baseline had outliers and it is withdrawn.

| board | pairs | v02 median | step C median | v02 / step C |
| --- | --- | --- | --- | --- |
| jetson | 28 | 5.18 s | 4.18 s | 1.22 |
| vme-wren | 19 | 13.74 s | 10.33 s | 1.18 |
| video | 33 | 0.81 s | 0.69 s | 1.19 |
| CM5 | 40 | 0.55 s | 0.49 s | 1.11 |

Peak working set is about flat (at most 10 MB more on the large boards). On the merged tree `f71665f71`: `kernel-diff` 159 boards, 0 different with the memo off and on; `zones-compare` 6,769 zones equal with the memo off and on.

### Third critic (`~/kelvin-build/critic/pf-fill-stepc.md`)

Verdict: merge after fixes, no blocker. Fixed in `9c827cb83`: above a coordinate magnitude of 2^31 the intersections are built from the whole list (they were missed from about 2^53 on, outside the product's `i32` range); a test for the per-phase ordering scan; the minor items. Slower crossing-heavy unions: measured on the corpus and put under "Later" (numbers in `docs/clipper-kernel.md`).

## Refill after an edit

- Connectivity triangulation from the fill memo (`4de9f8adb`). The connectivity build triangulated zone fills again on each refill because its cache is keyed by zone index and teardrop zones shift it. Mac, medians of 24 runs with and without, warm refill: jetson 0.84 to 0.67 s, video 0.81 to 0.67 s, CM5 0.59 to 0.49 s, vme-wren 1.96 to 2.05 s (no gain). The memo holds 8 to 10 MB more on the large boards.
- `connect_nearby_polys` (`50b33b79d`): parallel candidate search with the same sequential replay, and one rebuild of each outline in place of one insert per point. Mac, 5 alternating runs, medians: vme-wren refill after a moved via 5.9 to 3.5 s, cold fill 9.3 to 5.7 s; jetson 2.7 to 2.2 s and 3.3 to 2.7 s.
- A moved via changes the inputs of the largest zone, so its stages run again. A re-sweep of only the changed region is not the same output (scanbeams are set by vertices anywhere in the input), so there is no incremental prune.

Gates on `50b33b79d` (third critic's fixes and both changes above), PC, 2026-12-08:

- Clipper and kernel unit tests pass. With the per-phase ordering scan removed exactly its test fails; with the large-coordinate fallback off exactly its test fails (Mac).
- `kernel-diff` memo off: 159 boards, 353,211 boolean and 57,678 offset calls, 0 different, 0 guard hits. Memo on (min 1): 346,196 and 55,430, 0 different.
- `kernel-fuzz 10000 40`: lowered and shipped, 4,132,000 cases each, 0 different, 473 reference would overflow.
- Zones, triangulation (both) and connectivity digests of 26 boards equal to `v02` `530b277b2` with the memo off, on and warm at min 1.
- `zones-compare`: 159 boards, 6,769 zones equal in all three. `drc-compare`: 301 equal, 0 different, 6 without oracle, memo off and on.
- `zones-attack gate`: 349 steps, 61,561 hits, 0 mismatches, 0 undo without hit.
- `roundtrip`: the 3 failures of the base. `comments`: 0. `cargo check -p kelvin-engine -p xtask --all-targets`: exit 0. No file under the reference corpus was written.

## After step C (branch `t3/pf-fill-wild2`, merged into `v02` as `ea3b72263`)

- Wildcard match of rule conditions without allocation (`b69730534`): jetson warm refill about 7 % less (Mac, indicative).
- Fourth critic's follow-ups (`3dd7e6aed`): parallel-search test, order assertion on `insert_after_vertices`, `geom/clipper/engine.rs` under 1,000 lines, "about 2^53" in `docs/clipper-kernel.md`.
- Sample gate on `0c49b0299`: 103 focused tests; `zones-compare` jetson, video, issue5093, vme-wren equal with the memo off and on; `drc-compare` 8 boards with custom rules equal; `comments` 0.

## "vertex is linked" panics (fourth critic)

- Triangulation: a port fault, fixed. When `remove_null_triangles` empties a list, KiCad compares `p == p->next` (false on a removed vertex), leaves the loop and returns success with no triangles. Any ring that the 50 nm simplification makes collinear reaches it, for example a sliver a few nanometres wide.
- Known KiCad crash path, ported as it is (no deviation entry, orchestrator's ruling of 2026-12-08): `connect_nearby_polys` in the post-knockout prune. `VERTEX_SET::createList` returns the vertex that it removed when the first outline keeps one vertex after the 50 nm filter, and the next `createList` or `updateList` dereferences null. The closing-duplicate test of `createList` can also remove the head vertex, which `FindResults` starts from. In the first fill pass the island extent filter deletes such outlines before the connector. The post-knockout prune has no filter: it takes a leftover about (min_thickness - 0.002 mm) square, within 50 nm, to reach it. No board was built that reaches it and no corpus board does. A user report of a fill panic with "vertex is linked" in `VertexConnector` points here.

## Last candidate and close (the user's wind-down order of 2026-12-08)

- `ebb65f3a9` sliver ring panic fixed; `0aecd659c` the outside-board island test comes from the fill memo (key: board outline points and island points; bounded by the memo's byte budget).
- Sample gate on `0aecd659c`, PC drive D: 340 engine tests, 0 failed; `zones-compare` jetson, video, vme-wren, issue5093 equal with the memo off, on and warm at min 1; `drc-compare` jetson, vme-wren, issue6945 equal; both triangulation digests of 26 boards equal to base; `comments` 0.
- No before/after number for the island memo: skipped on the orchestrator's order under the wind-down. The expected gain (about 0.13 s of a 0.93 s vme-wren refill) is the stage's measured time before the change, not a measurement of the change.
- Merged into `v02` as `a465e1477`. Closed 2026-12-08. Open items are under "Later"; no correctness item is open in this lane.
- Build folders removed: `D:/kelvin/build/target-v02-pf-fill`, the lane's gate folders and binaries on the PC, and the test binaries on the Mac. `D:/kelvin/build/v02-pf-fill` (source checkout) and `tmp-v02-pf-fill` (scratch) remain.

## Later

| item | measured gain | size of change |
| --- | --- | --- |
| the union inside the inflate | it is 0.35 to 0.86 s of the 3.5 s vme-wren via move (offset generation 0.015 s at most) | a faster sweep; one sweep cannot be split exactly |
| incremental prune | up to the prune time of a via move | checkpoints of the Clipper sweep |
| crossing-heavy unions slower than before step C | none on the corpus beyond tens of milliseconds | a cheaper path for equal intersection points |
| release the memo when the app goes to the background | memory only; the idle release covers it after 60 s | a focus callback in Rune |
| stalls seen by the first critic with the trace off | not reproduced | unknown |
| containment indexes of large planes are rebuilt on every warm refill (vme-wren) | six or seven indexes of 22 to 45 MB are built again each time, longest 0.12 to 0.14 s, in parallel; the memo (192 MB budget, about 190 MB full) evicts them | a smaller index than an R-tree entry per edge, or a budget decision |
| rule conditions in item clearances | about 19 % of warm refill CPU on vme-wren; passed to pf-drc | in the rule engine |

## Stalls outside the traced fill (first critic, item 7)

`zones-attack repeat 40` on CM5. Two trace lines now time the project file read before the traced fill and the memo pass after it.

- Not the project file read (0.098 s at most), not the memo pass (0.001 s at most), not the harness rewriting the project files: with the rewrite off, one plain fill took 13.9 s, of which 0.57 s were traced.
- With the trace off: 240 fills, none over 0.81 s. Trace discarded: 240 fills, longest 1.19 s. Trace written to drive D (hard disk, about 150 KB per fill): longest 3.1 s in that series, 13.9 s in the series before it. In traced runs the lost time is the trace writing its own report.
- Open: the critic also saw stalls with the trace off (up to 5.6 s). They did not reproduce here at 4 to 5 foreign rustc, so their cause is not known.

