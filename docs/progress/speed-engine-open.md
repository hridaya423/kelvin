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

## Decisions

- **The connectivity build stays eager in the open.** A lazy build is exact only if it can write no net, because the open returns the board. Net writes come from two places: the propagation over clusters without zones (decidable without zones), and `search_connections`, where a changeable via that touches only zones takes the lowest zone net when none of its zones has its own net. Ruling that out needs the via-to-zone contact, that is the zone geometry the lazy build should defer. A conservative test by bounding boxes fails on every board with a plane of another net. So the triangulation stays on the open path, and the cuts go into its kernel, which the DRC load and the fill share.

## What remains

(Being updated.)
