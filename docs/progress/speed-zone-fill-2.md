STEP 1 DONE, head 2735ad346

# Speed B1b: zone fill, second item

Branch `speed/zone-fill`, worktree `C:/Users/mukes/.t3/worktrees/kicadrust/t3-27f96e48-4b0fcb39567b1c07`, build directory `C:/kelvin-build/target-speed-zones`, profile `perf`, scratch `C:/kelvin-build/tmp-speed-zones`. Final code head: `bfa7832cb`.

## Step 1: merge of `dev` (2026-11-29)

`git merge dev` (dev `a950904a6`) into `f2b45f5bd`. Merge commit `2735ad346`.

- `geom/shape_poly_set/split.rs` (text conflict). Both sides made `find_exterior_waist` faster. The merge kept `dev`'s exact pre-check (a sweep over the closed boxes of all segment pairs that runs the full waist test in both orders; when it finds no waist, no R-tree is built). It removed this branch's `may_have_waist`, because the sweep supersedes it. `is_exterior_waist` kept this branch's `OutlineIndex`.
- `crates/engine/Cargo.toml`: both sides added `rayon = "1"`; one line kept.
- `pcb/connectivity/algo.rs`: `add_zones` uses `dev`'s `zone_layers_in_parallel` (largest fill first, the board's zone triangulation cache).
- `fracture.rs` and `libeval/vm.rs` merged without change.

Proof of step 1: `zones-digest` 26 of 26 equal to the base (`runs/b2.txt`) with all threads and with `RAYON_NUM_THREADS=1`; `connectivity-digest` 26 of 26 equal to the `dev` binary of `target-bench`; engine tests `zone geom connectivity drc libeval` 601 passed, 0 failed; `cargo check --profile perf --workspace --all-targets` passes.

## Second merge (2026-11-30)

`dev` moved (the `speed/triangulation` merge and others). `dev`'s head `b2f7c4f31` (the `speed/drag` merge) does not compile: `ExprBoard::footprint_changed` in `pcb/expr/mod.rs` uses `OnceCell`, `RefCell` and `get_mut` on caches that `speed/drc` changed to `OnceLock` and sharded maps. That file is not this branch's, so the merge stops at `5ffe86ec1`, the commit before it (merge commit `81cf6c3d3`). The orchestrator must fix `footprint_changed` on `dev`.

- `split.rs`: `dev`'s file (the triangulation lane's `CrossingIndex` replaces this branch's `OutlineIndex`).
- `crates/engine/Cargo.toml`: the automatic merge dropped `rayon` (this branch removed `dev`'s duplicate line, `dev` moved its own line). `dev`'s file restored.
- `fracture.rs`: `dev`'s file again in `bfa7832cb`. Reason: the triangulation lane's partition cuts a half on a scoped OS thread (`std::thread::scope` in `triangulate.rs`), and that cut calls `fracture(true)`. This branch's rayon `par_iter_mut` in `Fracture` then waited for a global worker that was blocked in the same scope join. With `RAYON_NUM_THREADS=1` the zone fill hung (seen: 9 minutes, under 1 s of CPU). With all threads it can hang when every worker sits in such a join. After the revert, this branch changes no file under `geom`. Note for the triangulation lane: a scoped OS thread that calls code with rayon inside can deadlock when it runs on a rayon worker.

## Step 2: the changes (commit `09498ed07`)

1. **Island map in one pass** (`ConnectivityAlgo::fill_isolated_islands_map`). KiCad's loop visits every cluster and every item once for each (zone, layer) of the map. The port now walks the clusters once and pushes each zone layer item into the list of its (zone, layer) entry. Each list gets the same entries in the same order. jetson: the island map after a refill wave went from most of 10 s to 0.25 s; the one after the first pass to 0.19 s.
2. **Triangulation inside the fill jobs** (`cache_fill_triangulation`, `algo::cache_zone_fill_triangulation`). KiCad's `tesselate_lambda` triangulates each fill in the fill threads. Each first-pass job and each refill job now triangulates its result into `Board::zone_triangulations`, with the outlines exactly as `publish_fills` writes them (`published_outlines`, `fill_outlines_poly_set`). The island refresh then finds every fill in the cache. jetson: island refresh after the first pass 1,068 ms to 77 ms, after refill wave 0 482 ms to 75 ms.
3. **One rule engine per pass** (`Worker::new`). `ExprBoard` and `DrcEngine` are `Sync` on `dev` since `speed/drc`. A pass (the first pass, each refill wave) builds one `ExprBoard` and one `DrcEngine` for all threads, instead of one copy per rayon worker. The bounding-box fallback cache is a `Mutex`.
4. **Copper item knockouts in parallel** (`build_copper_item_clearances`, `Knockout`). The order and the duplicate checks (pads, vias, tracks) stay sequential and build a job list in KiCad's order. The jobs run in chunks on the thread pool; the chunk results are appended in order (`append_set` only extends), then `Simplify` runs once, as in KiCad.
5. **Independent builders side by side** (`fill_copper_zone`). Item clearances with keepout holes, and thermal spokes with different-net zone clearances, run in `rayon::join`. jetson zone 112 on L10: 810 ms to 728 ms.
6. **`reevaluate_flashing`** builds its containment indexes in parallel. jetson: 362 ms to 77 ms.
7. Work inside a fill job runs on a second rayon pool (`inner_pool`), so a thread that waits for its own parallel work does not steal another whole zone layer.

Tried and dropped:
- A shortcut for `remove_islands_outside_board` (skip the boolean when the island lies inside the board). It is not provably exact: the fill is clipped by the zone outline after the last inflates, not by the board outline.

## Profile after the change (jetson, quiet machine, `KELVIN_ZF_PROF` timers, removed before the commit)

Fill 14.7 s to 16.3 s in single runs. First pass 9.2 to 11.7 s, and one zone layer is that whole time: zone 105 on L6.

| step of zone 105 on L6 | time |
| --- | --- |
| clearance holes `Simplify` (one Clipper union of 251,032 vertices) | 3.15 to 3.8 s |
| `post_knockout_min_width_prune`: `inflate` of 92,836 vertices (round corners, simplify) | 1.44 to 1.52 s |
| re-inflate after the min-width deflate (`inflate`, 85,083 vertices) | 1.27 to 1.49 s |
| prune: `fracture` + `connect_nearby_polys` | 0.34 to 0.43 s |
| prune: `deflate` | 0.24 to 0.26 s |
| fracture + connect, intersect + subtract, final fracture | 0.2, 0.15, 0.07 to 0.09 s |

Refill wave 0 (2.3 to 2.5 s) is zone 105 on L6 again (2.3 s, most of it the prune `inflate`). Each of these is one Clipper call (`geom/clipper`) on the same input that KiCad gives Clipper2 (the zones-compare proves the input geometry is identical). KiCad's `buildCopperItemClearances` appends the same courtyards and knockouts.

video (one zone layer each on L4 and L6, about 1.7 s each): `inflate` after the min-width deflate 840 ms (74,393 to 53,151 vertices), spoke test areas (subtract, deflate and inflate with chamfered corners) 534 ms, intersect + subtract 150 ms, fracture + connect 118 ms, item clearances 92 ms. The port calls the same operations as `fillCopperZone` on the same polygons; it does no extra geometry work. The cost is the speed of the Clipper port.

pic_programmer (one zone layer): the job is 190 ms of 0.33 s; `inflate` 80 ms, test areas 58 ms, item clearances 33 ms. The fixed cost outside the job is small (teardrops 12 ms, connectivity build 9 ms, rule parts 2 ms, board index 7 ms).

## Proof (head `bfa7832cb`)

- `zones-digest`, 26 boards: all threads 26 of 26 equal to the base (`runs/m4.txt`); `RAYON_NUM_THREADS=1` 26 of 26 equal (`runs/m4s.txt`).
- `zones-compare`, whole corpus (run on `81cf6c3d3`, which differs from the head only by the parallel `Fracture` loop; the digests above cover the head): boards 159 equal, 0 different, 0 without oracle; zones 6769 equal, 0 different, 0 open; Kelvin fill 100.7 s against 314.5 s before this item (KiCad 6,880.5 s from the oracle cache).
- `cargo test --profile perf -p kelvin-engine --lib -- zone geom connectivity drc libeval`: 601 passed, 0 failed (on `81cf6c3d3`).
- `cargo check --profile perf --workspace --all-targets`: passes (on `81cf6c3d3`).
- `xtask comments`: 0 forbidden.

## Bench (`xtask bench --runs 1`, 2026-11-30, machine quiet: 0 `rustc` processes)

KiCad's time is from the same run. "Before" is the first item's run under heavy load (from `speed-zone-fill.md`), with the quiet scoreboard time of KiCad for scale.

| Job | Board | KiCad now | Kelvin now | Ratio now | Kelvin peak | Before (Kelvin, loaded) | KiCad scoreboard |
| --- | --- | --- | --- | --- | --- | --- | --- |
| phase zone-fill | jetson-agx-thor-baseboard | 16.51 s | 11.52 s | 0.70 | 1,065 MB | 32.48 s | 16.22 s |
| phase zone-fill | video | 2.09 s | 1.80 s | 0.86 | 250 MB | 6.03 s | 1.77 s |
| phase zone-fill | kit-dev-coldfire-xilinx_5213 | 0.85 s | 0.61 s | 0.73 | 135 MB | 1.30 s | 0.54 s |
| phase zone-fill | pic_programmer | 0.36 s | 0.24 s | 0.66 | 56 MB | 0.46 s | 0.26 s |
| phase zone-fill | vme-wren | not run | 25.9 s (digest run) | 0.29 against the scoreboard | not measured | 61.45 s | 89.76 s |
| pcb drc --refill-zones | jetson-agx-thor-baseboard | 76.76 s | 15.59 s | 0.20 | 1,015 MB | 56.73 s | 68.60 s |
| pcb drc --refill-zones | video | 11.29 s | 2.63 s | 0.23 (0.48 against the scoreboard) | 243 MB | 9.93 s | 5.48 s |
| pcb drc --refill-zones | kit-dev-coldfire-xilinx_5213 | 12.73 s | 1.18 s | 0.09 (0.75 against the scoreboard) | 128 MB | 2.98 s | 1.57 s |
| pcb drc --refill-zones | pic_programmer | 8.33 s | 0.39 s | 0.05 (0.41 against the scoreboard) | 59 MB | 0.93 s | 0.94 s |
| pcb drc --refill-zones | vme-wren | not run | | | | 246.80 s | 408.35 s |

KiCad's `pcb drc --refill-zones` times in this run are 5 to 9 times its scoreboard times on the three small boards; the cause was not found. The ratio against the scoreboard is the safer number for those rows.

Peak memory of jetson's phase run: 1,065 MB, against 880 MB in the first item's run. Not explained yet. Candidates: the triangulations of the first pass stay in the board cache from the moment each job ends; the second thread pool; the triangulation lane's partition threads.

## Rows over 0.5 and what holds them

- **phase zone-fill, jetson (0.70)**: zone 105 on L6, a single chain of Clipper calls: the union in `Simplify` of the clearance holes (3.2 s), the prune `inflate` (1.5 s, in the first pass and again in refill wave 0), the re-inflate (1.3 to 1.5 s). Nothing else of the 11.5 s runs alone.
- **phase zone-fill, video (0.86)**: each of the two zone layers is about 1.7 s of Clipper calls (`inflate` 840 ms, spoke test areas 534 ms). The two run side by side.
- **phase zone-fill, kit-dev (0.73) and pic_programmer (0.66)**: the same; one zone layer's Clipper chain is most of the time (pic_programmer: 190 ms of 0.24 to 0.33 s).
- **pcb drc --refill-zones, kit-dev (0.75 against the scoreboard)**: the zone fill above plus the DRC.

All of these wait on the Clipper port (`geom/clipper`, the triangulation lane's scope). KiCad's Clipper2 runs the same calls about 2 times faster (`docs/speed` and `speed-connectivity.md`). Within the zone filler, these calls are sequential: each one needs the result of the one before it.

## What remains

1. The Clipper port: union and offset (`inflate`) on 50,000 to 250,000 vertices. This decides every row above.
2. Peak memory on jetson (1,065 MB): measure the cache and the second pool.
3. The bench rows of vme-wren (about 15 minutes for both jobs).
4. `dev` head `b2f7c4f31` does not compile (see "Second merge"); after the fix, merge `dev` again and repeat the digests.
