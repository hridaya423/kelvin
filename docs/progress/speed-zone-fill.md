# Speed B1: zone fill

Branch `speed/zone-fill`, worktree `C:/Users/mukes/.t3/worktrees/kicadrust/t3-27f96e48-4b0fcb39567b1c07`, build directory `C:/kelvin-build/target-speed-zones`, profile `perf`.

Goal: `phase zone-fill` faster than KiCad 10.0.8 on every bench board, at least 2× faster on jetson; the saved board stays byte-identical.

## Profile before the change (2026-11-29, one thread, machine loaded by other lanes)

Stage split of `fill_board_zones`, measured with a temporary profiler (removed again in `100425cdd`):

| Stage | jetson | vme-wren | video |
| --- | --- | --- | --- |
| Total | 61 s | 142 s | 9.3 s |
| First pass (all zone layers, sequential) | 28.4 s | 45.9 s | 4.4 s |
| of which item clearances | 12.2 s | | |
| of which minimum width prune | 3.9 s | | |
| of which different-net zone clearances | 1.4 s | | |
| Island connectivity refresh | 7.0 s | 38.4 s | 1.3 s |
| Island map | 1.7 s | | |
| Refill waves (knockout refill) | 8.3 s | 8.3 s | |
| Island removal after refill | 9.8 s | 20.7 s | 1.2 s |
| Islands outside the board | 2.2 s | 14.7 s | |
| Teardrops | 1.9 s | 5.7 s | |
| Connectivity build | 1.5 s | 4.6 s | |

Longest single zone layer: jetson zone 105 on L6, 9.0 s; vme-wren zone 115 on L14, 14.7 s, and zone 111 on L12, 12.0 s plus 8.3 s in refill. On video, two zone layers take about 2.2 s each, mostly in `inflate`.

Inside the geometry: `split_collinear_outlines` (called from every Simplify) spent most of its time in the waist check, which tested a point against every outline of the set (jetson 8.8 s, vme-wren 37.9 s over 209,000 calls). Footprint drawings on non-copper layers were each visited for every zone layer (jetson 112,500 visits, 6.4 s).

## Changes

1. **Dependency-ordered parallel first pass** (`zone_fill/mod.rs`, `first_pass`, `run_dag`). Like KiCad's `ZONE_FILLER::Fill`, a zone layer waits only for the zone layers whose fill it reads: higher-priority zones of another net on the same layer whose knockout may reach it. Ready items run on the rayon pool, largest first. Each result goes into its own slot and is joined in KiCad's order, so the output does not depend on the thread count.
2. **Per-worker rule engines** (`Workers`). `ExprBoard` keeps `RefCell` caches and is not `Sync`; each rayon worker takes its own `ExprBoard` and `DrcEngine` from a pool. Item bounding boxes are computed once for the board in parallel (`BoardIndex`).
3. **Fill caches move into the result** (`FillCaches`, `Refilled`): `fill_copper_zone` and `refill_zone_from_cache` take `&self` and return the pre-knockout fill, the same-net apron, the pre-hatch fill and the refill hash, instead of writing shared state.
4. **Parallel refill waves**: a wave reads one snapshot, and each item refills independently (as in KiCad). Different-net knockouts are inflated in parallel in both the first pass and the refill, then appended in order.
5. **Parallel island checks**: the connectivity refresh triangulates the refilled zone layers in parallel (`ConnectivityData::add_zones`); the test for islands outside the board runs in parallel per outline and deletes in the original order.
6. **Thermal spoke test areas** are built only when the zone layer has spokes (the result was unused otherwise).
7. **Footprint drawings**: per footprint, the drawings on a copper layer, Edge.Cuts or Margin are listed once; other drawings return early in `knockout_graphic_clearance` anyway.
8. **Waist search in `split_collinear_outlines`**: an exact ray index (R-tree of all outline edges, crossing-number test) replaces the scan over every outline; outlines under 32 points without any collinear segment pair skip the R-tree build. `Fracture` runs per polygon in parallel.

### Shared code changed

- `geom/shape_poly_set/split.rs`: `OutlineIndex` (exact same crossing test as `SHAPE_LINE_CHAIN::PointInside` with accuracy 0, restricted to edges whose box reaches the ray), `may_have_waist` brute-force pre-check. Same pairs are tested in the same order; only pairs that cannot be collinear are skipped.
- `geom/shape_poly_set/fracture.rs`: `Fracture` fractures each polygon on the rayon pool (each polygon is independent; order kept).
- `libeval/vm.rs`: `VarRef` and `Resolver` are `Send + Sync`, so a `DrcEngine` can move to a worker.
- `pcb/connectivity/algo.rs`, `connectivity/mod.rs`: new `add_zones` (adds several zones; the zone layers are built in parallel and inserted in the order of `add`).
- `zone_fill/zone_geom.rs`: `zone_fill_to_polygon`, the body of `transform_zone_to_polygon` as a free function.

## Proof

All runs on 2026-11-29 with the `perf` build of `100425cdd`, machine at 100 % CPU from other lanes.

- **Digests** (`xtask zones-digest`: fill, save, FNV-1a of the saved text with uuids that the source lacks renumbered): 26 boards (the 6 bench boards and 20 corpus boards). All threads: 26 of 26 equal to the digests of the base commit `60525951d`. `RAYON_NUM_THREADS=1`: 26 of 26 equal.
- **Zone gates**: `xtask zones-oracle`: refilled 0, cached 159, failed 0. `xtask zones-compare` on the whole corpus: boards 159 equal, 0 different, 0 without oracle; zones 6769 equal, 0 different, 0 open; Kelvin fill 314.5 s against KiCad 6880.5 s (KiCad times from the oracle cache).
- **Tests**: `cargo test --profile perf -p kelvin-engine --lib zone`: 117 passed, 0 failed. The same test binary with the filters `geom connectivity libeval drc`: 554 passed, 0 failed.
- `cargo check --workspace --all-targets`: passes.
- `xtask comments`: 0 forbidden.

### Bench (`xtask bench --runs 1`)

The KiCad column was measured again in the same run; under the load it is about 2× the scoreboard of 2026-11-28.

| Job | Board | KiCad before | Kelvin before | KiCad now | Kelvin now | Ratio now |
| --- | --- | --- | --- | --- | --- | --- |
| phase zone-fill | jetson-agx-thor-baseboard | 16.22 s | 50.41 s | 29.88 s | 32.48 s | 1.09 |
| phase zone-fill | vme-wren | 89.76 s | 127.73 s | 152.00 s | 61.45 s | 0.40 |
| phase zone-fill | video | 1.77 s | 6.42 s | 3.48 s | 6.03 s | 1.73 |
| phase zone-fill | kit-dev-coldfire-xilinx_5213 | 0.54 s | 1.58 s | 0.88 s | 1.30 s | 1.48 |
| phase zone-fill | pic_programmer | 0.26 s | 0.31 s | 0.43 s | 0.46 s | 1.07 |
| pcb drc --refill-zones | jetson-agx-thor-baseboard | 68.60 s | 76.17 s | 125.37 s | 56.73 s | 0.45 |
| pcb drc --refill-zones | vme-wren | 408.35 s | 394.54 s | 368.21 s | 246.80 s | 0.67 |
| pcb drc --refill-zones | video | 5.48 s | 8.93 s | 13.75 s | 9.93 s | 0.72 |
| pcb drc --refill-zones | kit-dev-coldfire-xilinx_5213 | 1.57 s | 2.38 s | 2.65 s | 2.98 s | 1.12 |
| pcb drc --refill-zones | pic_programmer | 0.94 s | 0.60 s | 1.24 s | 0.93 s | 0.75 |

The DRC rows contain only this branch's zone fill change; the DRC itself is the code of `60525951d`.

Digest-run fill times (seconds, base commit at one thread → this branch at all threads, same loaded machine): jetson 60.6 → 32.3, vme-wren 203.3 → 94.8, video 10.5 → 8.1, coldfire 3.1 → 2.4, issue14559 14.3 → 3.0, issue5093 19.2 → 10.6.

## What remains

The goal is not reached: Kelvin is faster than KiCad on vme-wren only. On jetson the ratio went from 3.11 to 1.09, on video from 3.63 to 1.73.

Profile of jetson after the change (all threads, loaded machine, CPU seconds summed over threads unless marked wall):

- First pass 11.8 s wall. The long pole is one zone layer; inside it, Clipper boolean operations (38.8 s CPU over the run) and offsets (19.3 s CPU) dominate.
- Refill 15.2 s wall: refill waves 5.2 s, island removal after each wave 9.9 s (connectivity refresh and `fill_isolated_islands_map`).
- Island refresh after the first pass 3.9 s wall, island map 1.9 s, connectivity build 1.9 s, islands outside the board 1.7 s, teardrops 1.3 s.
- Triangulation inside the connectivity refresh: `Fracture` with Simplify (26.2 s CPU), cell partition (8.1 s CPU).
- `split_collinear_outlines` 11.6 s CPU: the per-outline R-tree build (4.1 s) and search (4.9 s); the waist check itself is now 2.4 s.

Next steps, largest first:

1. The Clipper port: a single boolean or offset of a large zone is the long pole on every board (video: two zone layers of about 2.2 s each, nearly all `inflate`). KiCad's Clipper2 is faster on the same call. This needs work in `geom/clipper` with `tools/clipper-oracle` as proof, outside B1's scope.
2. Island removal after a refill wave: the connectivity refresh and the island map run once per wave over all refilled zones; `fill_isolated_islands_map` is in `pcb/connectivity` (speed/connectivity's scope).
3. `split_collinear_outlines`: build the per-outline segment R-tree only when a cheap test finds a collinear pair; the visit order of the R-tree decides which waist is split first, so a replacement must keep that order.
4. Speculative parallel triangulation of the cell partitions.
