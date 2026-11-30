# Speed item C1: the Clipper2 port at the speed of the C++ library

Branch `speed/clipper` (worktree `dev-next`), based on `dev` 806cf59b9. `dev` 3a145ffea (the merge of `speed/drc-2`) did not compile when this item started (`pcb/expr/mod.rs`: `OnceCell`, `RefCell` and `ShardedMap::get_mut` not found), so the branch stays on 806cf59b9; it touches only `crates/engine/src/geom/clipper` and `tools/clipper-oracle`.

Build directory `C:/kelvin-build/target-bench`, profile `perf`. Scratch `C:/kelvin-build/tmp-bench/clip`.

## Tools

- The oracle without the engine: `C:/kelvin-build/tmp-bench/clip/shim` is a crate named `kelvin-engine` that includes only `geom/clipper` and `sexpr.rs` of the worktree by `#[path]`; `C:/kelvin-build/tmp-bench/clip/oracle` builds `tools/clipper-oracle/src/main.rs` of the worktree against it (release, `CARGO_TARGET_DIR=C:/kelvin-build/target-bench/clipper-oracle`). A rebuild after a Clipper edit takes about 10 s. The C++ side is the unchanged `oracle.cpp` with Clipper2 of KiCad 10.0.8 (`/O2`).
- `clipper-oracle --bench <dir> [--runs N]` (new): replays each captured call (oracle wire format) in C++ and in Rust, N times each, and prints the fastest time of each side and whether the outputs are equal word for word.
- The capture: a temporary patch (not committed, `C:/kelvin-build/tmp-bench/clip/dump.patch` with `dump.rs`) writes every `Clipper64::execute`, `execute_tree` and `ClipperOffset` execution that takes `KELVIN_CLIPPER_DUMP_MS` (10) ms or more to `KELVIN_CLIPPER_DUMP` in the oracle's wire format: subject, open subject and clip paths with their Z values, clip type, fill rule, the options; for an offset the groups with the raw paths, join and end types, delta, miter limit, arc tolerance. Unions inside an offset are not dumped on their own. It ran inside `xtask bench-phases pcb` (load, connectivity, DRC, zone fill) of video, jetson and vme-wren: 62, 355 and 339 calls over 10 ms.
- The 20 calls (`C:/kelvin-build/tmp-bench/clip/c20`): the 4 slowest of video, the 8 slowest of jetson, the 8 slowest of vme-wren. The file name gives the time inside the engine in ms. A replay uses the oracle's Z callback (a hash) on both sides, not KiCad's arc callback.

## Oracle on `dev` before the item

`clipper-oracle --dump C:/kelvin-build/tmp-bench/clip/mismatch` (100,000 random cases and the corpus `D:/kelvin/ref/kicad/demos`), 2026-11-29, about 6 `rustc` processes of other agents beside it: **109,560 cases, 0 mismatches**. Times (c++/rust is the C++ time over the Rust time; over 1 means Rust is faster):

| kind | cases | rust ms | c++ ms | c++/rust |
| --- | --- | --- | --- | --- |
| boolean | 44,811 | 2,798.5 | 2,653.2 | 0.95 |
| boolean_d | 4,975 | 197.7 | 203.3 | 1.03 |
| corpus_board | 51 | 38,431.0 | 30,784.8 | 0.80 |
| corpus_boolean | 2,157 | 4,501.0 | 35,383.6 | 7.86 |
| corpus_offset | 5,141 | 64,197.2 | 47,502.3 | 0.74 |
| corpus_union | 2,211 | 3,888.3 | 32,731.5 | 8.42 |
| inflate_d | 3,071 | 179.0 | 142.4 | 0.80 |
| minkowski | 4,014 | 1,505.8 | 1,130.6 | 0.75 |
| offset | 30,119 | 35,782.0 | 34,947.3 | 0.98 |
| rectclip | 8,017 | 29.2 | 46.5 | 1.59 |
| simplify | 2,944 | 5.5 | 5.1 | 0.93 |
| sort | 2,049 | 15.0 | 14.6 | 0.97 |
| total | 109,560 | 151,530.3 | 185,545.2 | 1.22 |

The corpus booleans and unions are 8 times faster than C++ because of the ring index of `speed/triangulation` (the C++ library walks the whole ring in each `Path2ContainsPath1`).

## The 20 captured calls before the item

`clipper-oracle --bench c20 --runs 2`, fastest of 2, other agents' builds beside it. "in words" is the input size in oracle words (3 words a point).

| call | in words | C++ ms | Rust ms | Rust/C++ | equal |
| --- | --- | --- | --- | --- | --- |
| jetson off 300 | 170,643 | 160.2 | 285.6 | 1.78 | yes |
| jetson off 154 | 230,903 | 221.5 | 337.0 | 1.52 | yes |
| jetson booltree 78 | 515,074 | 159.4 | 248.2 | 1.56 | yes |
| jetson offtree 228 | 246,628 | 475.9 | 689.6 | 1.45 | yes |
| jetson off 232 | 255,407 | 596.4 | 794.6 | 1.33 | yes |
| jetson off 290 | 297,236 | 922.7 | 1,401.4 | 1.52 | yes |
| jetson off 241 | 297,236 | 961.8 | 1,421.4 | 1.48 | yes |
| jetson booltree 223 | 762,484 | 2,506.9 | 3,178.6 | 1.27 | yes |
| video offtree 37 | 209,917 | 363.8 | 482.6 | 1.33 | yes |
| video offtree 23 | 203,807 | 362.2 | 464.9 | 1.28 | yes |
| video off 27 | 212,499 | 415.0 | 531.0 | 1.28 | yes |
| video off 41 | 223,225 | 421.4 | 576.3 | 1.37 | yes |
| vme off 145 | 479,386 | 639.4 | 893.5 | 1.40 | yes |
| vme offtree 227 | 550,314 | 729.7 | 1,053.1 | 1.44 | yes |
| vme offtree 203 | 626,708 | 900.5 | 1,296.7 | 1.44 | yes |
| vme off 231 | 661,810 | 1,130.7 | 1,643.3 | 1.45 | yes |
| vme off 207 | 694,777 | 1,388.2 | 1,870.1 | 1.35 | yes |
| vme off 286 | 809,799 | 2,351.4 | 3,486.6 | 1.48 | yes |
| vme off 240 | 809,811 | 2,274.8 | 3,487.5 | 1.53 | yes |
| vme off 216 | 926,851 | 3,224.5 | 4,565.1 | 1.42 | yes |
| total | | 20,206.4 | 28,707.1 | 1.42 | yes |

## Phases before the item (`xtask bench-phases pcb`, `perf`, the capture build with the dump off)

| board | load s | connectivity s | DRC s | zone fill s |
| --- | --- | --- | --- | --- |
| video | 0.31 | 0.05 | 0.54 | 3.84 |
| jetson | 1.10 | 0.13 | 2.43 | 38.33 |
| vme-wren | 1.58 | 0.20 | 8.69 | 61.16 |

## What changed (branch head 942d49585)

Profile of the 20 calls with temporary stage timers (not committed): 99 % of the time is the sweep of the union (the union inside each offset, or the boolean itself). The offset of the paths, the output build and the horizontal joins take under 3 %. In the sweep, before the change: `do_intersections` 69 % (of it the merge sort of `BuildIntersectList` about two thirds), `DoTopOfScanbeam` 16 %, the insertion of local minima 8 %, the scanline queue 3 %. The active list held about 220 edges on average at each of about 3 million scanbeams.

1. **`build_intersect_list`** (`scanbeam.rs`, `ael.rs`): the C++ library sorts the active edges by `curr_x` with a bottom-up merge sort over the linked SEL list. It visits every edge in each of its log2(n) passes, also when nothing crosses. The port now copies `(curr_x, edge, ends here)` into an array during `AdjustCurrXAndCopyToSEL` and runs the same merge sort on it: the same run boundaries (pairs of runs of width 1, 2, 4, ... from the left, the last odd run unpaired) and the same crossing nodes in the same order (for a right element that moves, the remaining left elements from last to first). A merge whose last left element is not greater than its first right element has no crossing, and the port skips it. When the whole list is in order, the sort does not run. The SEL links `prev_in_sel` and `jump` are gone; `next_in_sel` stays for the stack of horizontals.
2. **`do_top_of_scanbeam`**: the C++ walk sets `curr_x = TopX(e, y)` for every edge that does not end at `y`. `AdjustCurrXAndCopyToSEL` already set that value for the same `y`, and the port now sets it again after `ProcessIntersectList` for the two edges of each crossing node. So the walk visits only the edges that end at `y`, in their order in the active list. That order is the sorted array of step 1: the crossings turn the active list into the sorted order (each inverted pair is swapped once), and `DoMaxima` moves only the edge that it deletes. A temporary check compared the order and every `curr_x` with the full walk at every scanbeam of the whole oracle set (109,560 cases): no difference. When the active list had fewer than two edges, the full walk runs as before.
3. **Scanline queue** (`engine.rs`, `scanbeam.rs`): `Reset` pushed the y of every local minimum into the priority queue. The sorted local minima now give their y values from a list, and the heap holds only the edge tops. `pop_scanline` takes the larger head and drops equal values in both. The sequence of scanlines is the same.
4. Smaller: a deleted active edge gives its slot back (the C++ library frees it), so the arena stays the size of the live list. Exact SSE2 forms of `nearbyint` and `round`: the plain build has no SSE4.1 and called the library functions; the new forms give the same value for every input under 2^52 and fall back above it.

Tried and dropped (no gain over the noise of a loaded machine): a cache-aligned `Active` with the hot fields first; a separate array of AEL links; a branch-free `TopX`; a precomputed-key sort of the local minima. A test without `TopX` showed that about 80 % of the remaining adjust time is the walk itself (one dependent load per edge).

## After (back to back with the `dev` port, same window, machine at 60 to 100 % CPU from other agents)

The oracle built twice: once with the `dev` Clipper source (`C:/kelvin-build/tmp-bench/clip/clipper-dev`, equal to 806cf59b9), once with the branch head. `--bench c20 --runs 2`, two rounds each: `dev` 1.47 and 1.48 times the C++ time; head 0.50 and 0.50.

| call | in words | C++ ms | Rust ms before | Rust ms after | after/C++ | equal |
| --- | --- | --- | --- | --- | --- | --- |
| jetson off 300 | 170,643 | 162.2 | 266.3 | 110.4 | 0.66 | yes |
| jetson off 154 | 230,903 | 203.7 | 335.9 | 129.0 | 0.65 | yes |
| jetson booltree 78 | 515,074 | 160.6 | 259.1 | 87.2 | 0.53 | yes |
| jetson offtree 228 | 246,628 | 393.2 | 692.4 | 177.9 | 0.62 | yes |
| jetson off 232 | 255,407 | 570.9 | 805.9 | 302.9 | 0.70 | yes |
| jetson off 290 | 297,236 | 845.3 | 1,271.6 | 448.9 | 0.56 | yes |
| jetson off 241 | 297,236 | 842.0 | 1,289.2 | 398.2 | 0.50 | yes |
| jetson booltree 223 | 762,484 | 2,397.1 | 3,232.7 | 668.7 | 0.28 | yes |
| video offtree 37 | 209,917 | 306.8 | 462.0 | 195.3 | 0.63 | yes |
| video offtree 23 | 203,807 | 330.3 | 441.5 | 192.9 | 0.56 | yes |
| video off 27 | 212,499 | 352.1 | 530.2 | 218.4 | 0.56 | yes |
| video off 41 | 223,225 | 408.0 | 568.0 | 230.1 | 0.54 | yes |
| vme off 145 | 479,386 | 585.9 | 904.3 | 358.0 | 0.60 | yes |
| vme offtree 227 | 550,314 | 739.8 | 1,068.7 | 428.0 | 0.58 | yes |
| vme offtree 203 | 626,708 | 918.0 | 1,370.8 | 561.7 | 0.64 | yes |
| vme off 231 | 661,810 | 1,134.0 | 1,755.8 | 638.4 | 0.54 | yes |
| vme off 207 | 694,777 | 1,241.5 | 1,818.5 | 697.1 | 0.57 | yes |
| vme off 286 | 809,799 | 2,269.6 | 3,521.4 | 1,153.3 | 0.49 | yes |
| vme off 240 | 809,811 | 2,394.5 | 3,522.5 | 1,098.4 | 0.46 | yes |
| vme off 216 | 926,851 | 3,121.4 | 4,575.7 | 1,484.6 | 0.47 | yes |
| total | | 19,377.0 | 28,692.4 | 9,579.2 | 0.50 | yes |

"C++ ms" comes from the `dev` round; "after/C++" is the head's Rust time over the C++ time of its own round. Every call is under the C++ time. The smallest calls gain least (0.62 to 0.70), the largest most.

Oracle on the head (`clipper-oracle`, 100,000 random cases and the corpus): **109,560 cases, 0 mismatches**.

| kind | before c++/rust | after c++/rust |
| --- | --- | --- |
| boolean | 0.95 | 0.98 |
| boolean_d | 1.03 | 1.05 |
| corpus_board | 0.80 | 2.16 |
| corpus_boolean | 7.86 | 14.65 |
| corpus_offset | 0.74 | 1.80 |
| corpus_union | 8.42 | 13.39 |
| inflate_d | 0.80 | 0.93 |
| minkowski | 0.75 | 0.78 |
| offset | 0.98 | 1.56 |
| rectclip | 1.59 | 1.54 |
| simplify | 0.93 | 0.98 |
| sort | 0.97 | 0.99 |
| total | 1.22 | 2.81 |

The random part alone (100,000 cases, without the corpus): 1.39 (Rust faster).

Phases after (`xtask bench-phases pcb`, `perf` build of the head, one run, machine at 60 % CPU):

| board | load s | connectivity s | DRC s (before) | zone fill s (before) | KiCad zone fill (scoreboard) |
| --- | --- | --- | --- | --- | --- |
| video | 0.25 | 0.05 | 0.70 (0.54) | 1.61 (3.84) | 1.77 |
| jetson | 0.97 | 0.12 | 1.90 (2.43) | 22.16 (38.33) | 16.22 |
| vme-wren | 1.24 | 0.16 | 7.79 (8.69) | 38.56 (61.16) | 89.76 |

DRC violation counts are the same as before (video 0, jetson 578, vme-wren 610). On this base (806cf59b9, before `speed/drc-2` and `speed/zone-fill`) the DRC phase has no single Clipper call over 1 s; the DRC differences are within the noise of one run. The plane fracture and the layer union that the brief names come with `speed/drc-2`.

## Proof (head 942d49585)

- `clipper-oracle` (whole set): 109,560 cases, 0 mismatches. The 20 captured calls: output equal to C++ word for word before and after, so equal to each other.
- `perf/xtask.exe triangulation-digest --unpartitioned` on the 27 boards of `C:/kelvin-build/tmp-bench/tri/list.txt`: 27 of 27 hashes equal to `a3.out`, and every per-polygon file equal to `a3/` (`C:/kelvin-build/tmp-bench/clip/proof/tri.out`).
- `perf/xtask.exe connectivity-digest` on the same 27 boards: 27 of 27 equal to `ca.out`, files equal to `ca/` (`proof/con.out`).
- `perf/xtask.exe zones-compare` (whole corpus): boards 159 equal, 0 different, 0 without oracle; zones 6,769 equal, 0 different, 0 open; fill 170.1 s, KiCad 6,880.5 s (`proof/zones.out`).
- Engine unit suite (`perf`): 2,802 passed, 0 failed, 16 ignored (the geometry and zone tests are in it).
- `cargo check --profile perf --workspace --all-targets`: passes. `xtask comments`: 0 forbidden.

## What remains

- **Minkowski** (random cases at 0.78 of the C++ speed), **inflate_d** (0.93) and the random booleans (0.98): small calls with many crossings in each scanbeam, where `ProcessIntersectList` and the merges do real work. No sampling profiler runs in this session, and the timers distort calls of under a millisecond. No board job was measured on them.
- **The adjust walk** is now about half of the sweep: one visit per active edge per scanbeam, with a dependent load per edge. C++ does the same walk. A cut needs a kinetic structure (the scanline at which each adjacent pair can first change order) and a lazy `curr_x`. That is a redesign; not done.
- **The insertion of local minima** (about 15 % of the sweep) walks the active list from its head for each new bound, as C++ does.
- **More cores inside one call**: the union of an offset is one sweep, and its output order depends on the whole sweep, so it cannot split without a change of result. The offset of the paths before the union is under 3 % of an offset, so it is not split. The gain from cores is in the callers (one call per zone and layer): the zone-fill and DRC items.
- The capture patch (`C:/kelvin-build/tmp-bench/clip/dump.patch` with `dump.rs`) and the timer module are not committed; `tools/clipper-oracle --bench` is.
