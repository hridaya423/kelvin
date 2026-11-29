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
