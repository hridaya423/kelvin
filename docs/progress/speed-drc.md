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
- With a progress reporter (the app), the providers run one after another as before, so the phase messages and the cancel points between providers stay in KiCad's order; the loops inside each provider stay parallel (commit after `7401e45e9`). Without a reporter (`kelvin pcb drc`, jobs, the bench) the providers run at the same time. Cause: the test `core::checks_tests::reporter_cancels_and_filters_after_the_run` checks the last phase message.

## Proof (commit `7401e45e9`, `perf` build)

- Reports of `kelvin pcb drc --format json --severity-all`, compared with the baseline (`proof/compare.py`; it compares the whole JSON with the violation order):
  - all threads, without refill: 50 of 50 equal; 49 byte-identical, and `issue23515` equal after masking the UUID of the board item of its `invalid_outline` violation. That UUID is `Kiid::random()` (`BoardState::board_uuid`, `pcb/drc/job.rs`): the base binary writes a new one on each run too (checked with two runs of `kelvin-base.exe`). Exit codes equal.
  - all threads, with `--refill-zones`: 45 of 45 equal, exit codes equal.
  - `RAYON_NUM_THREADS=1`, without refill: 50 of 50 equal; with refill: 45 of 45 equal; exit codes equal.
- Gate `drc-compare` (the comparison of `oracle drc`, whole corpus, run from the `perf` `xtask.exe` with the environment of `.cargo/config.toml`): boards equal 301, different 0, no oracle 6, errors 0, in 6 min 14 s. Recorded result of `dev` (`docs/progress/pcb-io-2.md`): equal 301, different 0, no oracle 6, errors 0.
- Engine tests (`cargo test --profile perf -p kelvin-engine --lib`) on the final commit: 2,798 passed, 1 failed, 16 ignored. The failure is `core::sch_symbol_editor_tests::the_save_takes_the_current_sheet_path_...`: its project file in the temp folder was empty ("EOF while parsing"); it passed in the run before and three times alone, and it does not reach DRC code, so it is flaky. The DRC filter alone: 236 passed, 0 failed. `cargo check --workspace --all-targets`: passes.
- The final binary on the 50 boards with all threads: 50 of 50 equal, exit codes equal.

## Numbers

Machine: i9-13900K, 32 logical processors. Other agents compiled during every measurement (4 to 23 `rustc.exe` processes), so absolute times are high; the base and new binaries ran back to back.

`pcb drc` process time (`--format json --severity-all`, base `60525951d` and new, alternating on the same board):

| Board | Base | New | KiCad (scoreboard) |
| --- | ---: | ---: | ---: |
| vme-wren | 137.88 s | 31.10 s | 70.46 s |
| jetson-agx-thor-baseboard | 38.52 s | 9.11 s | 39.05 s |
| video | 4.26, 4.81, 4.02 s | 2.85, 2.83, 2.74 s | 2.03 s |
| kit-dev-coldfire-xilinx_5213 | 2.34, 1.73, 1.66 s | 1.06, 0.90, 0.90 s | 1.03 s |
| pic_programmer | 0.99, 0.74, 0.73 s | 0.75, 0.62, 0.50 s | 0.73 s |
| complex_hierarchy | 0.72, 0.80, 0.71 s | 0.60, 0.59, 0.52 s | n/a |

`phase drc` (Kelvin: `xtask bench-phases pcb`, the `drc` timer: the second connectivity build, the rule engine, the providers and the report; 4 to 6 `rustc.exe` processes running). Before: the scoreboard of 2026-11-29 18:14.

| Board | KiCad | Kelvin before | Kelvin after | After / KiCad |
| --- | ---: | ---: | ---: | ---: |
| vme-wren | 54.28 s | 65.89 s | 21.46 s | 0.40 |
| jetson-agx-thor-baseboard | 32.99 s | 28.78 s | 7.65 s | 0.23 |
| video | 1.32 s | 1.45 s | 1.58 s | 1.20 |
| kit-dev-coldfire-xilinx_5213 | 0.74 s | 0.59 s | 0.35 s | 0.47 |
| pic_programmer | 0.53 s | 0.19 s | 0.21 s | 0.40 |

The same run measured board load and connectivity at 1.5 to 2.5 times their scoreboard times (vme-wren load 9.00 s against 3.60 s), so the after column is high by about that factor.

## What remains

- The `phase drc` timer includes `DrcBoard::rebuild_connectivity` (vme-wren 8 s, video 0.66 s in this run). That is the item of `speed/connectivity`; it is why video stays over KiCad, where the providers together take about 0.3 s.
- vme-wren is bound by single units: the edge clearance of the large zones (each zone item collides its whole fill with each board edge, about 8 s while the other providers run), one `fracture` of a plane in connection width (5 to 6 s) and one layer union in the sliver checker (5 s). The union and the fracture are Clipper2 calls (`geom::clipper`), at about half the speed of the C++ library; KiCad has the same single units. Next cut for edge clearance: compute the collision and the constraint of each (layer, edge) of a large item in parallel, then run the report logic in order.
- `solder_mask` and `silk_clearance` keep shared per-run state (the colliding-pair set, the mask trees); they still run on one thread inside, but at the same time as the other providers.
- The whole bench (`cargo xtask bench --job drc`) was not rerun: its KiCad side takes about 10 minutes for vme-wren with refill alone. The orchestrator's next scoreboard run gives the quiet-machine numbers.
