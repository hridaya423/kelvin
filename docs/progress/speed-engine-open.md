# Progress: the engine's own open (stream `speed-engine-open`, item A42)

Branch `speed/engine-open` from `dev` `4a68587fe`. Build directory `C:/kelvin-build/target-speed-open` (profile `perf`), scratch `C:/kelvin-build/tmp-speed-open/a42`. Board copies: `a42/boards/{jetson-agx-thor-baseboard,vme-wren}`. Start binary of the example: `a42/bin-s/open_times.exe` (code of `4a68587fe` plus the example).

## Tools

- `crates/engine/examples/open_times.rs` (committed): `open_times stages <pro> [runs]` times the board parse, `cache_zone_triangulations`, the item build, the connection search, the net propagation, the ratsnest, the schematic load, the project and the library tables one after another; `open_times open <pro> [runs]` times `Engine::open`, the wait for the connectivity, and the drop.
- `a42/geomshim`: a crate that holds only `crates/engine/src/geom` of this worktree (E7's method; 6 to 20 s a build, `CARGO_TARGET_DIR=C:/kelvin-build/target-speed-open/geomshim`). `jobs <pcb> top <runs> <count>` triangulates the largest zone fills one by one (`cache_triangulation(true, false)`), `jobs <pcb> all <runs>` triangulates every (zone, layer) fill on rayon as the open does, and prints a digest of every triangle. `a42/geomshim-s` is the same over a copy of the start commit's `geom` (`a42/geom-s`).
- `a42/kt-timers.patch`: temporary stage timers (`KT=1`) in `cache_triangulation`, `fracture`, `simplify`, the Clipper sweep and `execute_tree`. `a42/kt-engine-full.patch`: timers in `Engine::open` and `ConnectivityAlgo::build`. Not committed.
- `a42/env.sh`: the cargo environment, `comp` (count of `cargo` and `rustc`), `free` (GB free on drive C).

## Profile at the start (`4a68587fe`, `open_times`, 14 to 18 compilers beside)

| Stage | jetson all threads | jetson 1 thread | vme-wren all threads | vme-wren 1 thread |
| --- | ---: | ---: | ---: | ---: |
| parse | 192 to 230 | 959 to 1,361 | 331 to 335 | 767 to 874 |
| zone triangulation | 256 to 277 | 1,500 to 1,596 | 845 to 931 | 2,957 to 3,400 |
| items | 42 to 48 | 50 to 56 | 68 to 72 | 58 to 60 |
| connection search | 31 to 42 | 240 to 257 | 29 to 34 | 180 to 184 |
| net propagation | 8 to 15 | 7 | 4 to 7 | 10 to 11 |
| ratsnest | 30 to 37 | 65 to 73 | 40 to 48 | 90 to 96 |
| schematic (beside the board parse) | 84 to 93 | 235 to 260 | 242 to 283 | 503 to 521 |
| `Engine::open` total | 600 to 649 | | 1,145 to 1,463 | |

The triangulation is the largest part and its parallel gain is low on vme-wren (3.5 against 5.8 on jetson): it is bound by the largest fill. vme-wren has 133 (zone, layer) fills with 928,318 points; the largest (In6.Cu) has one outline of 167,342 points and took 680 ms alone (`jobs top`).

Stages of that fill (timers, 1 thread for it, other jobs off): self-intersection test 7, `fracture(true)` 380 (of it `simplify` 283: `split_collinear_outlines` 25 and the Clipper union 257; the hole bridging 22), `split_self_touching_outlines` 42, partition 127 (two Clipper intersections with the cell masks on two threads, 65 to 72 each, then `fracture` of each, 37 to 50), triangulation of 400 cells 10 ms.

The Clipper union: sweep 126 ms (of it `process_horz_joins` 72 ms for 4,010 joins), `build_tree64` 238 ms. In `build_tree64`, `check_split_owner` made 16,070,252 steps for 12,680 outrecs: each of about 4,000 holes scans the whole split tree of the main ring (895 entries in the top list, 484 of them with their own split lists). jetson: 1,550,062 steps, 34 ms.

## Cuts

1. **`check_split_owner` skips settled split subtrees** (`cf3f02c35`, `geom/clipper/split_scan.rs`). A split with points, computed bounds and only such splits below it keeps all three for the rest of `build_tree64` (only `clean_collinear` changes a ring, and only for an outrec whose bounds are still empty; `do_split_op` appends only to the list of that outrec). For such a subtree a scan step can return true only where a bounds rectangle contains the outrec's bounds; otherwise its only effect is the `recursive_split` marker, which is read only to skip a second visit of the same split for the same outrec, and that visit would fail again. So the scan jumps to the next entry whose subtree is not settled, or whose bounds union contains the outrec's bounds (a grid over the unions of the list, rebuilt with a doubling call count while entries are still unsettled). Every other step runs the old code. Result (`jobs`, start and new in turn, 6 compilers): vme-wren all fills 482 to 522 → 345 to 381 ms wall; the largest fill 537 to 675 → 258 to 447 ms; jetson all fills 191 to 219 → 182 to 199 ms. Triangle digests equal (vme-wren `ed079ac1c269aa2b`, jetson `3d58ae46ea62362d`, each top fill equal).
2. **Pad shapes in parallel, ratsnest on its thread at the open** (`1bc7e43a6`). `ConnectivityAlgo::build` adds the pads through `add_footprint_pads` (shapes on rayon, adds in the old order). `Engine::open` builds and propagates (`ConnectivityData::build_before_ratsnest`; the read-only path and its copy fallback stay) and then hands the ratsnest to `LiveConnectivity::rebuild_ratsnest_later`, the thread that edits already use; `connectivity()` waits for it. Test: `core::pcb_connectivity_tests::a_ratsnest_built_on_its_thread_at_the_open_equals_the_ratsnest_of_an_eager_build` (pic_programmer, video, kit-dev: edges with item uuids, net count, unconnected count, saved board text).

`open_times open`, start and new in turn (11 to 14 compilers beside): jetson 1,543 / 808 / 772 → 1,049 / 803 / 715 ms (connectivity ready 60 to 160 ms later); vme-wren 1,336 / 1,403 / 2,938 → 1,113 / 1,203 / 1,491 ms. In these runs the triangulation took 355 to 437 ms (jetson) and 622 to 870 ms (vme-wren): the machine was loaded (the shim's all-fills run took 410 to 463 ms on jetson at the same moment).

3. **Items beside the triangulation** (`430eb908c`). A zone-layer item takes its id, box, layer and R-tree slot from the zone outline and the number of fill outlines; only its `ZoneLayer` (triangle index) needs the triangulation, and the connection search is its first reader. `ConnectivityAlgo::build` now runs `build_items` (zone-layer slots, tracks, pads, copper shapes, in the old order) on one side of a `rayon::join` and `zone_layers_in_parallel` on the other, then attaches each zone layer to its slot (it asserts one item for each fill outline). `Engine::open` no longer calls `cache_zone_triangulations` first; every full build (DRC load, cleanup, autoplace) gets the overlap. Timers (8 to 10 compilers): the items end at 57 to 84 ms, the zone layers at 330 to 670 ms; after them the search and the propagation take 35 to 70 ms. `open_times open`, start and new in turn: jetson 1,595 / 869 / 760 → 760 / 711 / 689 ms (connectivity ready 39 to 63 ms later); vme-wren 1,921 / 1,325 / 1,480 → 1,098 / 978 / 838 ms.

## Decisions

- **The connectivity build stays eager in the open.** A lazy build is exact only if it can write no net, because the open returns the board. Net writes come from two places: the propagation over clusters without zones (decidable without zones), and `search_connections`, where a changeable via that touches only zones takes the lowest zone net when none of its zones has its own net. Ruling that out needs the via-to-zone contact, that is the zone geometry the lazy build should defer. A conservative test by bounding boxes fails on every board with a plane of another net. So the triangulation stays on the open path, and the cuts go into its kernel, which the DRC load and the fill share.

## Proof (head `430eb908c`, binaries `a42/fin/{kelvin,xtask}.exe`, logs `D:/kelvin/build/run-speed-open/a42/gates`)

- `connectivity-digest`, `triangulation-digest`, `triangulation-digest --unpartitioned` on the 27 boards of `boards27.txt`: every per-board file equal to E7's final digests (`D:/kelvin/build/run-speed-fill/e7/dig`, which equal E7's start), all threads and `RAYON_NUM_THREADS=1`.
- `zones-digest`: 26 of 26 equal to `C:/kelvin-build/tmp-speed-zones/runs/b2.txt` (digest and board), all threads (40 s) and one thread (102 s).
- `zones-compare demos`: boards 17 equal, 0 different; zones 773 equal, 0 different, 0 open.
- `drc-compare`: equal 301, different 0, no oracle 6, errors 0.
- `pcb-roundtrip`: identical 602 (4 of them up to KiCad's heap-address order), identical to the kicad-cli re-save only 47, rejected by both 3, different 0, error 0.
- Engine tests (`a42/etest/summary.txt`): library 2,815 passed, 0 failed, 19 ignored (the new ratsnest test and A38's `a_board_whose_connectivity_writes_a_net_opens_as_the_plain_engine_open_does` among them); the 12 integration test programs 100 passed, 0 failed.
- Clipper oracle (`a42/clip/oracle.log`, E7's harness over the new `clipper`): 109,560 cases, 0 mismatches.
- px (`a42/px42.txt`, A38's `n38a` app against `a42/fin`): UHD 770 and RTX 4070 Ti, 6 cases each, 60 of 60 pictures with 0 different pixels.
- Snapshot cases (`a42/snaps.py`, `n38a` against `a42/fin`, 14 cases, every run exit 0): RTX 14 of 14 with 0 different pixels; UHD 13 of 14 with 0, `drag` 118 pixels at the crosshair and the hovered pad. Control runs of `drag` on the UHD: new against new 75 pixels, start against new 43, start against start 0. This is the timing noise of the case that A38 measured (43 and 26 pixels).

## Incidents

- 04:38: the engine test build started at 20 GB free on drive C (the command printed the free space and I misread it); the brief's start floor is 21 GB. The repository's build guard let it run; drive C was at 21 GB a minute later. From then on each cargo command waits for 21 GB.
- Later, the build of the render examples (`pcb_snap`, `pcb_bench`) started at 20 GB free. Once more, a `guard && cd ... ; cargo` chain ran cargo after a failed guard; that cargo stopped at the target selection and built nothing. The guard is now an `if guard; then ...; fi` block. After 05:00 drive C stayed at 20 GB, so the app tests and `cargo check --workspace --all-targets` wait for 21 GB.

## Quiet measurement (`open_times`, start `a42/bin-s` and new in turn, 0 compilers beside)

- `open`, 5 runs: jetson start 495 / 400 / 397 / 456 / 376 (best 376, median 400) → new 403 / 448 / 338 / 358 / 359 (best 338, median 359) ms; vme-wren start 758 / 916 / 1,005 / 1,236 / 1,118 (best 758, median 1,005) → new 577 / 715 / 844 / 745 / 711 (best 577, median 715) ms.
- `conn` (the connectivity build with the triangulation, before the ratsnest; the engine's own open after the parse): jetson 186 to 233 ms; vme-wren 418 to 552 ms.
- Batch on vme-wren (`a42/bt.sh`, `cli-s` and `fin` in turn, 0 compilers): `kelvin pcb drc` 4,690 / 4,407 / 4,306 → 3,621 / 3,988 / 3,484 ms; Gerber plot 3,249 / 3,859 / 2,759 → 3,144 / 3,097 / 2,873 ms. The DRC reports are equal apart from the date line.

## Targets

- Engine open, jetson under 300 ms: met (186 to 233 ms).
- Engine open, vme-wren under 400 ms: **not met** (418 to 552 ms).
- App open to the first full frame, RTX under 1,000 ms: jetson met (median 800 ms; 807 ms with A38's app in the same session), vme-wren **not met** (1,127 ms).
- App open, UHD under 1,500 ms: jetson met (median 994 ms), vme-wren **not met** (1,634 ms, with 9 to 10 compilers beside in 3 of the 5 runs).

## App open timeline (`a42/openrt.py`, `--realtime`, 1440x900, start `n38a` and new `a42/fin` in turn, 5 runs each, `a42/openrt42.txt`)

The start app is A38's final build (`n38a`, `speed/scene-build-2` `0f3b14c80`). It is not this branch's start: `dev` `4a68587fe` also holds the merges of `speed-edit-command`, `speed-pick-panic` and `speed-shown-board` (changes in `crates/app/src/shell` and `core/design.rs`). So this table measures those merges together with the three cuts; the clean before and after of the cuts alone is the engine measurement above (`a42/bin-s` is built from `4a68587fe`). No app was built from `4a68587fe`: drive C was under the floor.

| Board, adapter | start: first full frame (median) | new | start: engine step | new: engine step | compilers beside |
| --- | --- | --- | --- | --- | --- |
| jetson, RTX 4070 Ti | 807 / 749 / 793 / 846 / 821 (807) | 790 / 783 / 800 / 839 / 897 (800) | 537 to 653 | 563 to 663 | 0 to 2 |
| vme-wren, RTX 4070 Ti | 1,200 / 1,292 / 1,231 / 1,420 / 1,367 (1,292) | 1,110 / 1,116 / 1,199 / 1,127 / 1,157 (1,127) | 944 to 1,118 | 835 to 900 | 0 to 3 |
| jetson, UHD 770 | 965 / 858 / 840 / 939 / 1,388 (939) | 958 / 796 / 994 / 1,109 / 3,911 (994) | 596 to 941 | 533 to 745 | 0 to 2 |
| vme-wren, UHD 770 | 6,363 / 1,205 / 1,988 / 1,712 / 1,910 (1,910) | 1,071 / 1,346 / 1,634 / 1,744 / 1,708 (1,634) | 881 to 1,391 | 772 to 1,267 | 1 to 10 |

vme-wren gains 120 to 270 ms on both adapters. jetson does not move: its engine step in the app stays at 530 to 700 ms, while `open_times open` (the plain `Engine::open`, no early hook) went from 400 to 359 ms. So in the app the jetson open is bound by the work beside the connectivity (the early hook with the scene build and `Sheets::new`, the schematic, the libraries), not by the connectivity. Not measured further.

## What remains

- vme-wren's engine open is bound by its largest fill (In6.Cu, one outline of 167,342 points); the other 132 fills finish before it. Its chain after cut 1 (timers, 1 thread for it): `split_collinear_outlines` 18 to 26 ms; the Clipper union about 120 ms, of it the sweep about 45 ms and `process_horz_joins` 65 ms (point-in-polygon tests 39 ms, relink 19 ms, fix 4 ms), the polytree about 10 ms; the hole bridging 16 to 34 ms; `split_self_touching_outlines` 31 to 56 ms; the partition about 106 ms (two Clipper intersections with the cell masks on two threads, then `fracture` of each). Each of these is serial inside one fill. The next cuts: the partition's intersections on more than two threads (one per cell band, if the output order can be kept), and the point tests of `process_horz_joins`.
- jetson in the app: find which part of `Engine::open_early` beside the connectivity bounds the 530 to 700 ms engine step (A38's `early.py` with the app's timers).
- The app tests (`cargo test --profile perf -p kelvin-app --bin kelvin-app`) and `cargo check --profile perf --workspace --all-targets` did not run: drive C stayed at 20 GB free from 05:00 to the end of the slice, under the 21 GB start floor. The code that they would check: only `crates/engine` changed (no app change); the engine library, the examples and the app binary built at the head `430eb908c` (`a42/fin`).
- `TriangleIndex::new` sorts with unique keys (the id is the last key part), so `par_sort_unstable_by_key` gives the same order; not done, because drive C stayed under 21 GB and no build could prove it.
