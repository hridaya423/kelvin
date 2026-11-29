# Speed item B2b: the first triangulation of a large zone fill

Branch `speed/triangulation` (worktree `dev-next`, from `dev` 84d92e3fa). Build directory `C:/kelvin-build/target-bench`, profile `perf`. Scratch `C:/kelvin-build/tmp-bench/tri`.

## Tools

- `cargo xtask triangulation-time <board> [runs] [rank]`: the triangulation of one fill (`ShapePolySet::cache_triangulation(true, false)`, the call of the connectivity cache), largest fill first (rank 0), one thread, seconds per run.
- `cargo xtask triangulation-digest [--unpartitioned] <out-dir> <board>...`: every fill of every zone layer, in board order, triangulated with partition (connectivity, DRC) and with `--unpartitioned` also without it (3D render, DRC, STEP), one FNV-1a hash per board and one text file with the hash of each triangulated polygon (source outline, vertices, triangles in order).
- Board list: `C:/kelvin-build/tmp-bench/tri/list.txt` (the six bench boards and 21 corpus boards with zone fills). Baseline: `C:/kelvin-build/tmp-bench/tri/base.out` (all threads) and `base1.out` (`RAYON_NUM_THREADS=1`): equal.

## The split before any change (2026-11-29, `dev` 84d92e3fa, `perf`, 3 `rustc` processes of other agents beside it)

Temporary stage timers (not committed) inside `cache_triangulation`, one thread:

| stage | vme-wren zone 115, layer 14 (167,342 points) | jetson zone 103, layer 4 (82,334 points) |
| --- | --- | --- |
| `is_self_intersecting` | 8 to 13 ms | 4 ms |
| `fracture(true)`: `split_collinear_outlines` (waist search) | 901 to 1,183 ms | 26 to 31 ms |
| `fracture(true)`: Clipper2 union | 1,044 to 2,239 ms | 233 to 281 ms |
| `fracture(true)`: hole bridges | 18 to 30 ms | 7 to 9 ms |
| `split_self_touching_outlines` (pinch) | 62 to 69 ms | 24 to 29 ms |
| partition into 10 mm cells (two intersections, two fractures of about 85,000 points each) | 372 to 379 ms | 121 to 128 ms |
| earcut of the cells | 69 ms | 20 to 22 ms |
| whole fill | 2.48 to 3.99 s | 0.44 to 0.51 s |

Other large fills of vme-wren: 146,202 points 2.06 s, 123,330 points 1.28 s, 123,263 points 1.55 s.

`engine-open-time`: vme-wren 4,368 and 4,333 ms; jetson 1,867 and 2,634 ms.

The jetson open is not bound by its fills (largest 0.5 s); its board parse took 980 ms in the connectivity agent's split.

## What changed (branch head after the rebase on `dev` 4d8ab2daf)

1. **Exterior waist search** (`geom/shape_poly_set/split.rs`): `is_exterior_waist` asks a crossing index instead of `ShapePolySet::point_inside`. The index keeps, for each outline of the set, the non-horizontal edges in y buckets (about 8 edges a bucket, fewer buckets when long edges would fill too many). A query reads the one bucket of the point's y and applies the crossing rule of `LineChainBase::point_inside` (`rescale`, the same comparisons) to the edges in it. An edge outside that bucket cannot meet the rule, so the parity is the same. The index is built at the first candidate pair only. vme-wren: 901 to 1,183 ms to 48 ms.
2. **Clipper2 horizontal joins** (`geom/clipper/ring_index.rs`, `build.rs`, `stripe.rs`): the cost of the union was not the scan (90 ms) but `process_horz_joins` (2.0 to 2.8 s). Each of about 3,000 hole splits of the fractured fill runs `Path2ContainsPath1`, whose `PointInOpPolygon` walks the whole 167,000-point ring (the C++ library does the same). `RingIndex` copies a ring of 4,096 nodes or more, at its first point query, into one array with the y range of each block of 64 nodes. A ring is a list of segments of that array. A split of an indexed ring (both join nodes in the same ring) gives two segment lists, cut at the offsets of the two nodes; a join of two rings drops their segments. `point_in_op_polygon` is now `point_in_op_polygon_with` plus a closure for its two "skip while the y is on one side" loops; the index skips a block when its whole y range is on that side and the end node of the walk is not in it. Every other step of the function is unchanged. Union of the vme-wren fill with the polytree: 1.46 s to 0.35 s (harness, below).
3. **Partition and cells on threads** (`geom/shape_poly_set/triangulate.rs`): above 20,000 points, the two intersections of the partition (odd and even cells, each with its `fracture`) run on two scoped threads, and the earcut of the cells runs in contiguous chunks on scoped threads. The results are appended in the serial order with the serial rule for empty results; at the first cell that fails, the serial `triangulate` continues from that cell with the same state, so the failure path is KiCad's. Scoped OS threads, not rayon: a rayon worker that waits inside a nested join can steal another whole fill job (the connectivity agent saw this).

New xtask commands: `triangulation-digest`, `triangulation-time` (`xtask/src/triangulation.rs`).

## The split after the change (vme-wren zone 115, layer 14, one thread, temporary timers)

| stage | before | after |
| --- | --- | --- |
| waist search | 901 to 1,183 ms | 48 ms |
| Clipper2 union | 1,044 to 2,239 ms (of it `process_horz_joins` 2,024 to 2,828 ms, scan 89 to 99 ms, `build_tree64` 237 to 299 ms) | 421 to 475 ms |
| hole bridges | 18 to 30 ms | 30 to 42 ms |
| pinch search | 62 to 69 ms | 70 to 81 ms |
| partition | 372 to 379 ms | 212 to 272 ms |
| earcut of the cells | 69 ms | 13 to 30 ms |
| whole fill | 2.48 to 3.99 s | 0.81 to 0.96 s |

## Before and after (perf, back to back, 3 `rustc` processes of other agents beside the runs)

"Before" is `dev` 4d8ab2daf with this branch's xtask (binaries kept in `C:/kelvin-build/tmp-bench/tri/base-bin`); "after" is the branch head.

| measurement | before | after |
| --- | --- | --- |
| largest fill, vme-wren (167,342 points), `triangulation-time` | 4.60 s, 3.03 s | 0.79 s, 0.69 s |
| largest fill, jetson (82,334 points) | 0.42 s, 0.51 s | 0.27 s, 0.24 s |
| `engine-open-time` vme-wren | 4,643, 4,353, 4,847 ms | 2,042, 1,783, 1,912 ms |
| `engine-open-time` jetson | 1,961, 1,787, 1,592 ms | 1,531, 1,559, 1,899 ms |
| first connectivity build (`connectivity-digest`), vme-wren | 6.06 s | 1.23 s |
| first connectivity build, jetson | 1.14 s | 0.51 s |
| first connectivity build, video | 0.55 s | 0.39 s |
| `kelvin pcb render --width 1600 --height 900`, vme-wren | 19.2 s, 21.1 s | 11.7 s, 10.2 s |
| every fill of a board with and without partition, one after the other (`triangulation-digest`): vme-wren, jetson, video | 52.8 s, 11.7 s, 2.08 s | 13.4 s, 3.32 s, 1.19 s |

The second connectivity build (a cache hit) does not triangulate and did not change (vme-wren 0.30 and 0.26 s, jetson 0.14 and 0.20 s: load noise). The small boards (largest fill under 20,000 points) take no new path; their differences are load noise.

Engine open with temporary timers (after): vme-wren board parse 946 to 1,070 ms, zone triangulation cache 840 to 1,073 ms, `Design::new` 223 to 263 ms; jetson parse 1,012 to 1,071 ms, triangulation 304 to 307 ms, `Design::new` 146 to 165 ms. The targets (vme-wren under 1.5 s, jetson under 1.0 s) are not reached: the parse alone is about 1.0 s on both boards, and on vme-wren the largest fill still takes 0.7 to 0.9 s.

## Proof

- Triangles: `triangulation-digest --unpartitioned` on the 27 boards of `list.txt`, every fill with and without partition: equal to the baseline after each step (`s1`, `s2`, `a3`), with all threads and with `RAYON_NUM_THREADS=1` (`a3t`). Files: `C:/kelvin-build/tmp-bench/tri/b2.out` (before), `a3.out` and `a3t.out` (after).
- Connectivity: `connectivity-digest` on the same 27 boards, before (`cb.out`) and after with all threads (`ca.out`) and with one thread (`cat.out`): 27 of 27 hashes equal.
- 3D render: the 57 reference pictures of `C:/kelvin-build/tmp-bench/rt/ref` rendered again with the branch head (`rt/refs.sh` and `rt/persp.sh` into `tri/rt-after`): 57 of 57 byte-identical.
- Clipper2: a standalone harness (`C:/kelvin-build/tmp-bench/tri/clipbench`) compiles the original port (the files of `dev`) and the changed port side by side. It compares the full polytree and path outputs (points with their Z values) of five operations (union with polytree, union to paths, intersection with odd cells, intersection with even cells, difference with polytree) on 70 zone fill outlines of 7 boards (13 to 167,342 points): all equal. During development a consistency check walked each changed ring after each join and compared it with the index. It found the fault of the first design (a sub-ring that wraps its own end is not one array range) and passed on the segment design. `tools/clipper-oracle` against the C++ library did not run: it builds the whole engine again in its own release build, and drive C was under its floor at the end (16 GB free).
- Tests: the whole engine unit suite in `perf` (the `kelvin_engine` test binary of the branch head): 2,800 passed, 0 failed, 16 ignored. `cargo check --workspace --all-targets`: compiled through `kelvin-app` and `xtask` with no error. `xtask comments`: 0 forbidden.

## What remains

1. The board parse (about 1.0 s on vme-wren and jetson under load) now bounds the engine open. It is outside this item's files (item A4).
2. The largest vme-wren fill still takes 0.7 to 0.9 s on one thread. The largest parts: `build_tree64` of the union (about 0.25 s: `check_split_owner` runs, for each of about 3,000 holes, over the 3,000 splits of the outer ring; an exact cure must keep the order of its side effects, the `recursive_split` marks and the first `check_bounds`), the two partition halves (about 0.2 s, in parallel), the pinch search (0.07 s).
3. Other callers still triangulate a fill again: DRC (`pcb/drc/geometry.rs`, partition on) and the board scene (`render/src/pcb/paint/zone.rs`, partition and simplify on) could read `Board::zone_triangulations` where their flags give the same result. Not done: no time was left to prove that the simplify flag changes nothing on fractured fills.
4. A `tools/clipper-oracle` run on the changed Clipper port, when drive C has room for its release build.
