# Speed: connectivity build and engine open (B2, A4, A5)

Branch `speed/connectivity`, worktree `t3-9462c698-a253bee72365f6f7`, build directory `C:/kelvin-build/target-speed-conn`, profile `perf`.

## The split before any change (2026-11-29, `dev` 60525951d)

Stage timers inside `ConnectivityAlgo::build`, `propagate_nets` and `internal_recalculate_ratsnest`, `perf` build, 32 logical processors, other lanes compiled at the same time (7 to 24 `rustc` processes). First build after the parse / second build on the same board:

| stage | vme-wren | jetson-agx-thor-baseboard | video |
| --- | --- | --- | --- |
| zone layers (fill triangulation and the island R-trees) | 3,401 / 4,849 ms | 967 / 948 ms | 512 / 503 ms |
| add tracks | 32 / 27 ms | 26 / 20 ms | 9 / 9 ms |
| add pads and shapes | 25 / 21 ms | 16 / 15 ms | 6 / 6 ms |
| search of connections | 196 / 234 ms | 218 / 199 ms | 33 / 35 ms |
| cluster search (propagate) | 7 / 7 ms | 2 / 4 ms | 1 ms |
| cluster search (ratsnest) | 6 / 6 ms | 4 / 2 ms | 1 ms |
| clusters into nets | 16 / 18 ms | 12 / 9 ms | 3 ms |
| ratsnest (Delaunay and MST per net) | 46 / 47 ms | 33 / 30 ms | 11 ms |
| whole build | 3,730 / 5,211 ms | 1,280 / 1,227 ms | 577 / 570 ms |

The zone layers are 91 % to 93 % of the build on vme-wren. Inside them, per fill outline of 123,000 to 167,000 points (vme-wren has six such outlines, one per plane), single thread:

| step of `ShapePolySet::cache_triangulation` | 123,330 points |
| --- | --- |
| `is_self_intersecting` (KiCad's sweep sorted by x: long horizontal bridge edges of a fractured fill make it near quadratic) | about 1,300 ms |
| `fracture(true)`: `split_collinear_outlines` (R-tree of all edges, search of each edge, no split found) | 873 ms |
| `fracture(true)`: Clipper2 union | 682 to 987 ms |
| `fracture(true)`: hole bridges (`fracture_single_cache_friendly`, a scan of all earlier edges for each of 2,976 holes) | 147 to 189 ms |
| `split_self_touching_outlines` (R-tree, no pinch found) | 150 to 220 ms |
| partition into 10 mm cells (two Clipper2 intersections) | 140 to 440 ms |
| earcut of the 387 cells | 31 to 60 ms |
| R-tree of the island triangles (`ZoneLayer::new`) | 60 to 90 ms |

KiCad does the same work, but in `BOARD::CacheTriangulation` at load (thread pool) and keeps the result in the fill's `SHAPE_POLY_SET`; its "connectivity" phase (`BuildConnectivity` after `LoadBoard`) finds the triangulation cached. Kelvin triangulated every fill again at each build.

Engine open (`Engine::open`, the call that the app makes, timer program `cargo xtask engine-open-time <project>`):

| stage | vme-wren | jetson |
| --- | --- | --- |
| project file | 3 ms | 2 ms |
| schematic load | 373 ms | 185 ms |
| board parse | 519 ms | 980 ms |
| library manager | 9 ms | 5 ms |
| `Design::new` (a whole connectivity build) | 3,788 ms | 874 ms |
| whole open | 4,694 ms | 2,046 ms |

The app then builds the connectivity a second time, on a clone of the board, on its own thread (`spawn_connectivity`).

## What changed

1. **Zone triangulation cache on the board** (`Board::zone_triangulations`, type `ZoneTriangulations` in `pcb/connectivity/algo.rs`). Key: zone index and layer. A hit needs the stored fill outlines to equal the zone's present fill outlines exactly (no hash), so an edited, moved, refilled or renumbered zone misses and is triangulated again. A clone of the board copies the cache (the entries are `Arc`s). KiCad keeps the same cache in the fill's `SHAPE_POLY_SET`. Effect: every build after the first one on a board (the bench row, the app's second build on its clone, the DRC rebuild) finds the triangulations.
2. **Zone layer jobs on rayon, largest fill first** (`largest_first`): FIFO tasks in descending order of fill points, results stored by job index, so the order of items does not depend on the threads. The old pool used at most 8 threads. A first attempt with parallelism inside `cache_triangulation` (per outline, and the two partition intersections) made the open slower: a thread that waited inside a nested `join` stole another large fill. It is not in the branch; `cache_triangulation` is KiCad's sequential code again.
3. **`ShapePolySet::is_polygon_self_intersecting`** (`geom/shape_poly_set/query.rs`): the sweep is sorted by the lowest y and skips pairs whose x ranges do not touch. At clearance 0, two segments collide only when they share a point, so both boxes overlap and every colliding pair is still tested. The result is the same boolean. On a 123,000-point fill: about 1,300 ms to 10 ms.
4. **Exact "is there any" pre-checks** before KiCad's R-tree searches in `find_pinch` and `find_exterior_waist` (`geom/shape_poly_set/split.rs`). A sweep over the same closed-box pairs tests the same predicate (both orders for the waist, whose tests are not symmetric). When it finds nothing, the function returns `None` at once. When it finds a pair, KiCad's R-tree search runs unchanged and returns the same first pair. On the fills over 50,000 points of the 26 digest boards, no pinch and no waist was found. The pinch search went from 150 to 260 ms to about 50 ms. The waist search stays at 0.7 to 1.2 s: its cost is `is_exterior_waist`, which runs `point_inside` over the whole outline for each candidate pair.
5. **Hole bridges by y bucket** (`fracture_single_cache_friendly`, `geom/shape_poly_set/fracture.rs`): edges sit in buckets of y. A query reads the bucket of the hole's y and takes the lowest (distance, index) pair. That equals the first strict minimum of KiCad's scan in index order. A shortened edge stays in its old buckets, and the query checks `matches(y)` on the present edge.
6. **Search of connections in parallel per candidate pair** (`ConnectivityAlgo::search_connections`): the R-tree queries and the pair tests (`link`, formerly `visit` and `check_zone_item_connection`, now pure) run on rayon. `connect` calls and the deferred via nets are applied after them, in the original order. A large zone island no longer runs as one task.
7. **Ratsnest per net in parallel** (`update_ratsnest`): `RnNet::update_net` reads the list and returns its anchor tags. The tags are written afterwards, net by net, in the original order. `optimize_rn_edges` runs in parallel on the nets that were dirty.
8. **Engine open** (`Engine::open`): the schematic load runs beside the board parse, and the board side fills the zone triangulation cache before `Design::new` builds the connectivity.

New dependency of `kelvin-engine`: `rayon = "1"` (already in `Cargo.lock` through `kelvin-render`). Shared geometry files changed: `geom/shape_poly_set/query.rs`, `split.rs`, `fracture.rs` (items 3 to 5). `pcb/board.rs` has one new field.

## Numbers

All measurements: `perf` profile, 32 logical processors. Other processes kept the machine at 92 % to 97 % CPU during the final runs (Windows reports it; 6 to 24 `rustc` processes of other lanes ran during the session). The parallel stages suffer most from that load, so the first-build times are noisy (vme-wren engine open measured 4.8, 7.6 and 6.5 s in three runs).

Second build on the same board (the bench row "phase connectivity" measures this build: `bench-phases` times `build_connectivity` after `DrcBoard::load` has built once), from `connectivity-digest`:

| board | KiCad 10.0.8 (scoreboard) | Kelvin before (scoreboard / digest) | Kelvin after, all threads | after, `RAYON_NUM_THREADS=1` |
| --- | --- | --- | --- | --- |
| vme-wren | 0.63 s | 4.50 s / 5.21 s | 0.22 s | 1.07 s |
| jetson-agx-thor-baseboard | 0.50 s | 1.03 s / 1.23 s | 0.19 s | 0.70 s |
| video | 0.11 s | 0.39 s / 0.57 s | 0.06 s | 0.15 s |
| kit-dev-coldfire-xilinx_5213 | 0.04 s | 0.09 s / 0.13 s | 0.02 s | 0.07 s |
| pic_programmer | 0.01 s | 0.04 s / 0.06 s | 0.007 s | 0.013 s |

`bench-phases pcb` (the program of the scoreboard row), one run each, the `dev` binary of `target-bench` and this branch back to back, machine at 92 % to 97 % CPU from other processes: video 0.84 → 0.12 s, kit-dev-coldfire 0.18 → 0.08 s, pic_programmer 0.085 → 0.038 s. Under this load the small boards do not beat KiCad's scoreboard times (0.11, 0.04 and 0.01 s, measured on a quieter machine). On pic_programmer the one-thread digest run (0.013 s) is faster than the loaded parallel run, so the parallel overhead on tiny boards needs a quiet measurement. vme-wren and jetson were not run through `bench-phases`: their zone fill phase takes 50 to 130 s.

First build (the one inside the engine open, no cache): vme-wren 3.73 s to 2.43 s, jetson 1.28 s to 1.45 s (no gain under this load), video 0.58 to 0.61 s. Engine open (`engine-open-time`): vme-wren 4,694 ms before, 4,810 / 7,636 / 6,537 ms after; jetson 2,046 ms before, 1,754 / 3,081 / 2,633 ms after. These runs give no reliable result: a quiet machine must measure them again. The first build is bound by the slowest single fill: on vme-wren one fill of 167,342 points needs about 2.4 s on one thread (Clipper2 union 0.7 to 1.0 s, waist search 0.7 to 1.2 s, partition about 0.2 s).

## Proof

- Digests: equal on all 26 boards after every step, with all threads and with `RAYON_NUM_THREADS=1` (final run: `C:/kelvin-build/tmp-speed-conn/d4.out`, `d4s.out` against `base.out`).
- `connectivity-compare`, whole corpus, `perf` xtask: boards without zone fills equal 181, different 0; boards with zone fills equal 120, different 0; no oracle 6; errors 0. Time 49 s (177 s in `finish-gates-board.md`).
- `ipc356-compare`, whole corpus: equal 304, different 0 (79,550 KiCad records), refused by KiCad as expected 3, errors 0. Time 29 s (96 s before). Stored oracle output; no `kicad-cli` process ran.

## What remains

- The first triangulation of a large fill (engine open of vme-wren). The two large costs are KiCad's own algorithms in shared geometry code: the Clipper2 union in `simplify` (the port runs at about half the speed of C++) and `is_exterior_waist`, whose `point_inside` scans the whole outline once for each collinear candidate pair. An exact cure for the second: a y-bucket index of the outline edges with the same crossing rule as `LineChainBase::point_inside`. The zone-fill lane works in the same files, so this needs coordination.
- The app (`crates/app/src/shell/open.rs`) still builds the connectivity a second time on a clone of the board. With the cache that build costs about 0.2 s on vme-wren; it can go once the app takes the engine's connectivity.
- Pads: `add_pad` builds the effective shapes of each pad in series (about 25 ms on vme-wren).
- Other users of zone fill triangulation (DRC, the scene build) can use `Board::zone_triangulations` through the same function; they do not today.

## Proof

- `cargo xtask connectivity-digest <out-dir> <board>...` (new, `xtask/src/connectivity.rs`): builds the connectivity twice on each board and writes, for each build, every item (parent, type, layer, net, island, connected items, anchors with tag and cluster), both cluster lists in order (serial, net, orphan, conflict, items), the net changes, the node count per net, every unconnected edge in order, the isolated-island map and the edge count after it. It prints an FNV-1a hash of that text per board. Board list: `C:/kelvin-build/tmp-speed-conn/boards.txt` (the six bench boards, ten demo boards, ten `qa/data/pcbnew` boards). Baseline digests: `C:/kelvin-build/tmp-speed-conn/base.out`.
