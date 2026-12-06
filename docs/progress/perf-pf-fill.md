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

## Next

1. Profile 2 with stage (`scope`) rows: fixed costs of a subset fill, teardrops, connectivity, island passes.
2. Memo of the heavy stages by digest of their input polygons (exact by construction), shared across fills through the board.
3. Run independent stages of the dominant zone layer side by side; shorten the refill chain.
4. Property test: refill after edits equals a whole refill.

## For another lane

(none yet)
