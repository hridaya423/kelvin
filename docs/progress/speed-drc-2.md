# Speed item B4b: DRC, second pass

Branch `speed/drc-2`, from `dev` `ed0a00874`. Build directory `C:/kelvin-build/target-speed-drc` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-drc` (timing scripts in `b2/`, the `dev` binaries as `b2/kelvin-dev.exe` and `b2/xtask-dev.exe`).

## Where the time went (`dev` `ed0a00874`, temporary lap timers, not committed)

`kelvin pcb drc` on video: board read 0.05 s, first connectivity build 0.39 s (the zone fill triangulation, KiCad's `CacheTriangulation` at load), second connectivity build 0.055 s (it finds the triangulation cache since the merge of `speed/connectivity`), providers 0.15 s, report under 0.01 s, process start and exit 0.02 s. The footprint library load, the rule file parse and the report write are each under 5 ms. The old 0.66 s of the second build is gone with the triangulation cache.

On `dev` the DRC still triangulated every copper fill a second time: `ExprBoard::zone_fill` did `fill_poly_set` and `cache_triangulation(true, false)` itself, the same work as the connectivity build, and kept a second copy.

vme-wren, providers on all threads (other agents compiled at the same time): `edge_clearance` 7.27 s was the critical path. A zone item collides its whole fill with each board edge; for an arc edge (vme-wren has 9) `ShapePolySet::collide_shape` tests every triangle of the fill, twice (the R-tree query, then the test). The sliver layer union (4.7 s for one layer of 253,000 points) and the connection-width fracture of one plane (4.3 s, 170,000 points) are the next two single units; both are Clipper calls.

jetson: `silk_clearance` 1.6 s on one thread was the critical path; 1.3 s of it is its two R-trees (one entry for each triangle of the F.Cu and B.Cu fills, inserted one by one).

Memory (jetson, working set at each step): 230 MB after the parse, 400 MB after the first connectivity build, 500 MB before the providers, peak 990 to 1,100 MB during the providers. With `RAYON_NUM_THREADS=1` the peak is 883 MB, so most of the provider peak is not concurrency. Per provider with one thread: `silk_clearance` raised the peak by 240 MB (its R-trees, and 57 MB for the pair results), the others by 30 to 80 MB each (caches that stay for the run).

## What changed

1. `ExprBoard::zone_fill` (`pcb/drc/geometry.rs`) takes a board zone's fill from the board's triangulation cache (`connectivity::algo::zone_fill_poly_set`, now `pub(crate)`). The cache checks that its stored outlines equal the zone's present fill, so a refilled zone misses and is triangulated again. No second triangulation, no second copy. Footprint zones keep the old path.
2. Edge clearance (`pcb/drc/edge_clearance.rs`): a zone item uses the shared fill (no clone of the fill per item and layer). Its collision with an edge that is not a segment or a circle tests only the triangles whose box touches the edge's box inflated by the clearance plus 10 µm. A triangle outside that box cannot be nearer than the clearance, so the result, the nearest distance and the location are the ones of `collide_shape`. Segment and circle edges keep `collide_shape`.
3. Silk clearance (`pcb/drc/silk_clearance.rs`, `pcb/drc/rtree.rs`), in four steps:
   - the effective shapes of the silk and target items are computed in parallel;
   - the R-tree entries are listed in the old order, and each layer's R-tree takes its entries in that order on its own thread, so each tree is the one that the serial inserts built;
   - the candidate pairs are found per layer pair and per silk entry in parallel and joined in the old order;
   - each pair is tested in parallel (everything that does not depend on the error limits or the colliding-pair set), then one ordered pass applies the colliding-pair set, the error limit checks in KiCad's order, and the reports.
4. R-tree entries are 16 bytes smaller: a hole entry is boxed, and the subshape indices are `u32`. The pair results of the silk test box their hit (57 MB less on jetson).

Not done:
- The DRC job still builds the connectivity a second time (KiCad's `DRC_CACHE_GENERATOR` rebuilds too). `ConnectivityData::build` takes `&mut Board` and can change it, so reusing the first build would need a proof that the build is idempotent. With the triangulation cache that build costs 0.055 s on video and 0.26 s on vme-wren.
- `solder_mask` still runs on one thread inside: 0.26 s on jetson and 0.83 s on vme-wren, beside the other providers. It is not on the critical path of any bench board. Its R-trees and colliding-pair sets change during the run, so it needs the same two-phase split as the silk test.
- The two Clipper units of vme-wren. No other provider builds the same union, and the connection-width polygon of a plane net is the fill plus its pads and vias, so the board's fractured fill cannot replace it.

## Proof (final commit, `perf` build)

- Saved reports of the agent before (`C:/kelvin-build/tmp-speed-drc/proof`, `proof/compare.py`; it masks only the random board UUID of `issue23515`):
  - all threads, without refill: 50 of 50 equal, 49 byte-identical (the 50th is `issue23515`), exit codes equal;
  - `RAYON_NUM_THREADS=1`, without refill: 50 of 50 equal, exit codes equal;
  - all threads, `--refill-zones`: 45 of 45 equal, exit codes equal;
  - `RAYON_NUM_THREADS=1`, `--refill-zones`: 45 of 45 equal, exit codes equal.
  The console logs differ only in the output folder name.
- `drc-compare`, whole corpus (`perf/xtask.exe` with the variables of `.cargo/config.toml`): boards equal 301, different 0, no oracle 6, errors 0, in 3 min 56 s.
- Engine tests (`cargo test --profile perf -p kelvin-engine --lib`): filter `drc` 236 passed, 0 failed; `teardrop` (a user of the DRC R-tree) 34 passed; `connectivity` 32 passed.
- `cargo check --profile perf --workspace --all-targets`: passes. `xtask comments`: 0 forbidden.

## Numbers

i9-13900K, 32 logical processors; 4 to 6 `rustc` processes of other agents ran during the measurements. `dev` and the new binary ran back to back on the bench copies (`C:/kelvin-build/bench/boards`). KiCad: `docs/speed/scoreboard.md` of 2026-11-29.

`pcb drc` (whole process, `--format json --severity-all`; time and peak working set):

| Board | KiCad | `dev` | New | `dev` / KiCad | New / KiCad | Peak `dev` | Peak new |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| vme-wren | 70.46 s | 16.02, 16.30 s | 8.98, 9.11 s | 0.23 | 0.13 | 1,074 MB | 1,012 to 1,034 MB |
| jetson-agx-thor-baseboard | 39.05 s | 4.88, 5.55 s | 3.59, 3.50 s | 0.13 | 0.09 | 1,027 to 1,104 MB | 923 to 938 MB |
| video | 2.03 s | 1.44, 1.06, 1.05 s | 0.71, 0.63, 0.64 s | 0.52 | 0.32 | 202 to 206 MB | 190 to 195 MB |
| kit-dev-coldfire-xilinx_5213 | 1.03 s | 0.34, 0.35, 0.36 s | 0.23, 0.23, 0.24 s | 0.34 | 0.22 | 144 to 147 MB | 140 to 142 MB |
| pic_programmer | 0.73 s | 0.17 s (3 runs) | 0.15, 0.15, 0.17 s | 0.23 | 0.21 | 92 to 94 MB | 93 to 95 MB |

`phase drc` (`xtask bench-phases pcb`, the `drc` timer: the second connectivity build, the rule engine, the providers and the report):

| Board | KiCad | `dev` | New | New / KiCad |
| --- | ---: | ---: | ---: | ---: |
| vme-wren | 54.28 s | not run (21.46 s in the run before, under more load) | 7.68 s | 0.14 |
| jetson-agx-thor-baseboard | 32.99 s | not run (7.65 s in the run before) | 2.10 s | 0.06 |
| video | 1.32 s | 0.53, 0.50, 0.50 s | 0.20, 0.22, 0.23 s | 0.17 |
| kit-dev-coldfire-xilinx_5213 | 0.74 s | 0.18, 0.16, 0.18 s | 0.10, 0.09, 0.13 s | 0.14 |
| pic_programmer | 0.53 s | 0.10 s (3 runs) | 0.065 s (3 runs) | 0.12 |

Every DRC row is at 0.32 or lower.

## What remains

- Peak memory is 5 to 15 % lower than `dev`, but it is still over the scoreboard values measured before the parallel DRC (jetson 789 MB, vme-wren 736 MB). The main share is the silk clearance's R-trees: one entry for each triangle of the outer copper fills, as in KiCad. The R-tree node layout (`geom/rtree.rs`: a `Vec` of branches and a `stale` `Vec` per node) costs more per entry than the entries themselves. A smaller node layout in `geom/rtree.rs` would cut it for every DRC tree without changing the search order. That file is shared code outside this item.
- vme-wren is now bound by the sliver union of one layer and the connection-width fracture of one plane (4 to 5 s each under load, Clipper2). The `speed/triangulation` item works on that code.
- `solder_mask` two-phase split (see "Not done").
