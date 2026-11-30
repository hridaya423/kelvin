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
