# Speed item B4: DRC on all cores

Branch `speed/drc`, from `dev` `60525951d`. Build directory `C:/kelvin-build/target-speed-drc`, scratch `C:/kelvin-build/tmp-speed-drc`.

## Profile before any change (2026-11-29, `perf` build of `60525951d`)

Method: `KELVIN_DRC_TRACE=1 kelvin pcb drc --format json --severity-all` on the bench copies, with a temporary profiler (patch `C:/kelvin-build/tmp-speed-drc/prof.patch`, not committed). The profiler counts exclusive time per category on one thread:

- `eval`: the rule evaluation (`DrcEngine::eval`: constraint lookup, condition VM), without the geometry inside rule functions.
- `eval-geometry`: the geometry inside rule functions (`collides_with_area`: keepout and area collision).
- `index`: the R-tree queries (`DrcRtree::query_colliding`, `objects_at`), without the narrow-phase collision.
- `geometry`: shape conversion (`effective_shape`, `effective_hole_shape`, `transform_shape_to_polygon`), the narrow-phase collisions, polygon build and fracture, the sliver and kink scans.
- `rest`: everything else in the provider.

Other agents loaded the machine during the run, so the absolute times are 10 to 30 % over the scoreboard.

The cache generator (`DrcCaches::generate` and the copper item R-tree): jetson 0.08 s, vme-wren 0.19 s.

### jetson-agx-thor-baseboard (providers over 0.1 s)

| Provider | Time | eval | eval-geometry | index | geometry | rest |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| copper_clearance (tracks 9.44 s, pads 0.69 s, zones 0.12 s) | 10.26 s | 2.86 | 0 | 0.73 | 5.84 | 0.83 |
| connection_width | 6.02 s | 0 | 0 | 0 | 3.64 | 2.37 |
| sliver_checker | 4.12 s | 0 | 0 | 0 | 4.12 | 0 |
| disallow | 3.27 s | 0.55 | 2.64 | 0.01 | 0 | 0.07 |
| silk_clearance | 1.61 s | 0.07 | 0 | 0 | 0.21 | 1.33 |
| diff_pair_coupling | 0.89 s | 0.10 | 0 | 0 | 0 | 0.79 |
| edge_clearance | 0.67 s | 0 | 0 | 0 | 0.24 | 0.43 |
| track_width | 0.33 s | 0.32 | 0 | 0 | 0 | 0.01 |
| solder_mask | 0.31 s | 0 | 0 | 0.04 | 0.05 | 0.22 |
| misc | 0.14 s | 0 | 0 | 0 | 0 | 0.14 |

### vme-wren (providers over 0.1 s)

| Provider | Time | eval | eval-geometry | index | geometry | rest |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| sliver_checker | 17.43 s | 0 | 0 | 0 | 17.41 | 0.02 |
| disallow | 17.05 s | 0.11 | 16.90 | 0.01 | 0 | 0.02 |
| copper_clearance (tracks 12.26 s, pads 1.97 s, zones 0.24 s) | 14.48 s | 9.30 | 0.01 | 1.10 | 2.32 | 1.76 |
| connection_width | 14.16 s | 0 | 0 | 0.01 | 12.74 | 1.41 |
| edge_clearance | 6.55 s | 0 | 0 | 0 | 0.03 | 6.51 |
| solder_mask | 0.65 s | 0 | 0 | 0.20 | 0.13 | 0.32 |
| matched_length | 0.46 s | 0.43 | 0 | 0 | 0 | 0.03 |
| hole_size | 0.43 s | 0.43 | 0 | 0 | 0 | 0 |
| via_diameter | 0.39 s | 0.38 | 0 | 0 | 0 | 0 |
| track_width | 0.38 s | 0.38 | 0 | 0 | 0 | 0 |
| diff_pair_coupling | 0.23 s | 0.02 | 0 | 0 | 0 | 0.21 |
| silk_clearance | 0.20 s | 0 | 0 | 0 | 0.02 | 0.18 |
| misc | 0.13 s | 0 | 0 | 0 | 0 | 0.13 |

### What the profile says

- Geometry is the largest share, not the rule evaluation: on vme-wren 47 s of 72 s are geometry (sliver layer polygons, keepout collision inside `intersectsKeepout`, connection-width polygons). These units are independent per item, per layer or per (net, layer): KiCad runs them on its thread pool.
- The rule evaluation is large only in the copper clearance of vme-wren (9.3 s), which has a custom rules file: the clearance constraint of each item pair runs the rule conditions.
- The index queries are small (at most 1.1 s).
- `edge_clearance` on vme-wren spends 6.5 s outside the marked geometry.

## Proof set

- Boards: the six bench boards and 44 corpus boards (list in `C:/kelvin-build/tmp-speed-drc/proof/boards.txt`; some folders hold two boards), copied to `C:/kelvin-build/tmp-speed-drc/proof/corpus`.
- Script: `C:/kelvin-build/tmp-speed-drc/proof/run.sh <outdir> [refill]`. It writes the JSON report (`--severity-all`) of each board without its `date` line, the console log and the exit code.
- Baseline of `60525951d` (binary kept as `proof/kelvin-base.exe`): `proof/base` (50 boards, 13,466 violations, all exit 0) and `proof/base-refill` (45 boards; the four largest and `video` left out).

## What changed (commit `7401e45e9`)

- `DrcRun::for_each_unit` (`provider.rs`): runs the units of a loop on `rayon`. Each unit runs on a child run with a copy of the error limits at the start of the pass and records which limit codes it read or reported. The parent replays the units in their order: it takes the error slots of each unit's violations; a unit whose limit codes changed state, or that asked for an ordered run, runs again on the parent. When a later unit reads a code that changed state, the rest of the units run again in parallel with the new limits. The violations, their order and the cut of each error limit are the ones of a sequential run.
- Units: disallow (per item), edge clearance (per item; an item whose UUID is not unique runs in order against the shared report set), copper clearance tracks (per track; a track that touches a free pad runs in order against the shared free-pad map) and pads (per footprint), connection width (polygons per net and layer, then per net, layer and width), track width, via diameter, hole size (per pad footprint and per via).
- Pure parallel maps: sliver layer polygons and their sliver points (cached in `DrcCaches::copper_slivers`), diff-pair coupled segments per pair, matched-length constraint lookup per item, the track mask margins, the courtyards of `ExprBoard::new`, and the triangulation of each copper zone fill before the providers (`ExprBoard::cache_zone_fills`; KiCad caches these at board load on its thread pool).
- The providers themselves are units of one `for_each_unit` (`run.rs`). When a rule calls `fromTo`, the from-to cache is empty before `matched_length` and built after it; then the providers before `matched_length` form one parallel group, the cache is built, and the rest form a second group, while the sliver polygons are computed beside the first group.
- Thread safety: the lazy caches of `ExprBoard` (zone outlines, deflated outlines, zone fills), `DrcEngine` (own clearance) and `DrcCaches` (copper zone trees) are `expr::sharded::OnceMap` (64 shards, each key built once); the function memo of the rule functions is a `ShardedMap`; the other cells are `OnceLock`, `RwLock` or `Mutex`. The traits `VarRef` and `Resolver` of `libeval/vm.rs` require `Send + Sync` (shared code outside `drc`; all implementations were plain data already). `rayon = "1"` was added to the engine manifest (already in the lock file through the render crate).
- No change to the zone filler, the connectivity build or the geometry code.
