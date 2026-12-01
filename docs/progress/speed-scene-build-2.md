# Progress: board scene build, second stage (stream `speed-scene-build-2`, item A38)

Branch `speed/scene-build-2` from `dev` `4938326fb` (the name `speed/scene-build` was taken by item A2, merged on 2026-11-29; this file continues that item's file `speed-scene-build.md`). Build directory `C:/kelvin-build/target-speed-open` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-open/t9`, run output `D:/kelvin/build/run-speed-open`. Start binaries (`kelvin-app`, `pcb_bench`, `pcb_snap` of `4938326fb`): `D:/kelvin/build/run-speed-open/s38`. Final binaries (`f0752f4d5`; the later commits change tests only): `D:/kelvin/build/run-speed-open/n38a`.

## Tools

- `t9/dg.sh <pcb_bench> <tag> [boards]`: scene digests of the six bench boards (`pcb_bench --digest --builds 2`) into `t9/dg/<board>-<tag>.txt`. Start digests: tag `s`; final: tag `fin`.
- `pcb_bench --connect`: builds with empty marks, then repaints the marked vias and pads with `update_items`, as `Pcb::connect` does.
- `t9/prof2.patch`, `t9/mod.rs.prof`, `t9/scene.rs.prof`: temporary timers (`KPROF=1`): paint and encode time per item kind (thread sums), the zone and the rest runs, the commit phases, `insert_all` phases. Not committed.
- `t9/kinstall.py`: adds temporary `KINSTALL=1` timers to `State::install`. `t9/openrt.py` with `KSHOW=1` prints the timer lines of each run.
- `t9/ec/lab`: a scratch cargo project that runs the original `earcut` 0.4.12 and a copy (`t9/ec/fast`, with counters) on polygons dumped from the bench (`t9/poly/*.bin`, i32 pairs), and compares the triangles.
- `t9/cb.sh`, `t9/go.sh`, `t9/wait.sh`: a detached cargo command with a log and an exit file.
- `t9/pxallb.sh` (`NEWB`, `OLDB`), `t9/snaps.py`, `t9/early.py`, `t9/openrt.py`: the picture, snapshot, early-input and open-time checks (output under `D:/kelvin/build/run-speed-open/{px9,snaps9,early9,work9}`).

## Goal 0: the copy path of the read-only connectivity build

Test `shell::open::tests::a_board_whose_connectivity_writes_a_net_opens_as_the_plain_engine_open_does` (`crates/app/src/shell/open_tests.rs`, `f2278623d`, `696c7314d`): a board whose track and via have no net and touch a pad of net `N1`. It checks that the file gives net 0, that `Engine::open` writes net 1 to both, that the app's open (`open::open`: read-only build, copy, second build, scene from the final board) gives the same nets, the same saved board text, and the same scene digest as a scene painted from `Engine::open`'s board with the same view and connectivity. Result: passes. The open path needed no fix. The first run failed only on the saved text: the test board had no Value, Datasheet and Description fields, so each parse made them with new random uuids; the board now has them with fixed uuids.

## Profile at the start (`4938326fb`, `pcb_bench`, 32 logical cores)

Whole build, 7 to 11 compilers beside: jetson 892 to 975 ms (one thread 3,363 to 3,582 ms: parallel gain 3.9), vme-wren 1,640 to 2,274 ms (one thread 7,456 to 7,712 ms: gain 4.4).

Timers (10 compilers beside), jetson / vme-wren:

| Part | jetson | vme-wren |
| --- | ---: | ---: |
| paint (all items, parallel) | 661 to 668 ms | 1,586 to 2,200 ms |
| of it, the zone runs end at | 660 to 666 ms | 1,586 to 2,199 ms |
| largest `earcut` (one polygon, one thread) | 77,389 points: 385 to 573 ms | 159,766 points: 1,414 to 1,560 ms |
| commit (one thread) | 238 to 274 ms | 129 to 751 ms |
| restyle | 13 to 16 ms | 8 to 13 ms |

One thread, jetson, paint per kind: zones 455 ms (encode), footprint fields 486 ms (11,258 items), footprint drawings 387 + 50 ms (333,501 items), tracks 158 + 39 ms, pads 125 + 24 ms, drawings 112 + 34 ms. On all threads the same work sums to about 4,400 ms: contention (allocation, memory) more than doubles it.

`earcut` counters on the dumped polygons: no split, no cure, no stuck loop. The time is the z-order walk of `is_ear_hashed`: 201 million node visits for the 159,766-point polygon (about 1,260 for each ear test), 73 million for jetson's 77,389 points. The fractured zone fills have long slits, so a triangle's box covers a long z range.

## Cuts

1. **`earcut` asks a grid** (`73dc9fcac`). `vendor/earcut` is earcut 0.4.12 with one change (`vendor/earcut/KELVIN.md`, `Cargo.toml` patch). The hashed ear test asks a uniform grid of the ring's nodes for the live nodes in the triangle's box widened by a proven floating-point margin, with the same z range and the same test; nodes outside that box cannot pass `point_in_triangle` (the bound is in the comment above `Grid`). Thin triangles, wide boxes, short rings and non-integer coordinates take the old walk. Lab, one thread, original to grid, triangles equal on all 9 dumped polygons: jetson 36,834 points 43 to 25 ms, 64,701: 174 to 43 ms, 77,389: 414 to 53 ms; vme-wren 117,991: 850 to 85 ms, 139,177: 1,077 to 114 ms, 159,766: 1,373 to 194 ms (another run 1,623 to 121 ms). Grid visits about 40 for each ear test; the fallback walks about 5 nodes each.
2. **Item entries beside the scene insert** (`a71cafa0b`, `commit_all`, item map and owners on a second rayon task): jetson commit 200 to 100 ms.
3. **Slit edges beside `earcut`** (`cd6c063cb`, `encode::polygon`, polygons of 20,000 points or more): the slit pass took 40 to 90 ms of each large vme-wren polygon.
4. **Repaint in `connect` reads only items whose flash reads the marks** (`f0752f4d5`): `flash_reads_connectivity` (`pcb/paint/mod.rs`) is true for a via, or a PTH pad, whose `unconnected_layer_mode` is not `KeepAll` or `StartEndOnly`; only those items read `inputs.unconnected`. `pcb_bench --connect`: jetson 5,250 to 466 items, 51 to 75 ms to 13 to 16 ms; vme-wren 10,679 to 4,318 items, 155 to 300 ms to 206 ms under load. `--connect` digests equal to the start on the six boards.
5. **Pick fill after the first full frame** (`f0752f4d5`, smallest edit in A35's `shell/pcb.rs`): `Pcb::opened` builds without starting the fill and sets `fill_waits`; `Pcb::new` and `Pcb::rebuilt` start it at once as before; `State::frame_drawn` (`shell/mod.rs`) calls `start_pick_fill` once the opening is `Ready` and a frame is drawn. `open.rs` uses `Pcb::opened`.

Scene digests after each cut: equal to the start on the six bench boards.

`pcb_bench --builds 3` after cuts 1 and 2: jetson 342, 369, 353 ms (4 compilers beside); after cut 3: vme-wren 414, 347 ms, jetson 482, 416 ms (7 compilers). Final digest run (`fin`, 8 to 11 compilers beside): jetson builds 489, 493 ms; vme-wren 532, 607 ms.

App open on the RTX (`t9/openrt.py`, first full frame, 3 runs, 4 to 8 compilers): jetson start 1194, 1556, 1681 (median 1,556) ms, new 923, 1086, 1259 (median 1,086) ms; vme-wren start 2286, 2078, 1940 (median 2,078) ms, new 1531, 1761, 2588 (median 1,761) ms. The engine open (zone fill triangulation and connectivity, 720 to 2,040 ms) is now the critical path of the open; it is outside this item's paths.

## Goal 2: the install frame (findings; no cut committed)

Temporary timers (not committed) in `State::install`, `poll`, `canvas.render_with`, the compositor and `render_layers`, on the UHD 770, 1440x900, 8 to 11 compilers beside:

- `State::install`: 5 to 10 ms. The poll that installs: 7 to 23 ms.
- `render_layers` of the install frame: 40 to 96 ms, almost all of it `Coverage::new` of the coverage target (1536 x 1024, 23 slices for jetson, 30 for vme-wren, `Rgba8Unorm`: 145 to 189 MB): 36 to 89 ms, once 131 and 247 ms.
- UI layout and composite of the install frame: 7 to 37 ms (97 ms once).
- On the RTX the layer recording takes about 13 ms.

Tried and reverted: make the coverage target on the open thread (`GpuParts::uploaded` after `sync`, size from the board canvas's slot). It failed for two measured reasons. (1) Before a board opens the board canvas has no slot, so the open thread does not know the canvas size that the install layout gives; the guess (1 x 1) made the install frame make a larger target (1792 x 1280, because `target_capacity` grows past a too-small target). (2) While the open thread allocated, UI frames took 676 to 824 ms against 405 to 446 ms on the old app (two runs each, 11 compilers): the allocation contends with the UI thread in the driver. A correct cut needs the post-install canvas size before install (a layout pass on the open side) or a smaller target (the capacity rounds up to 256 px steps and every visible layer gets a lane); both are in the renderer and the shell layout, outside this item's paths.

## End proof

- `cargo check --profile perf --workspace --all-targets`: passes.
- `cargo test --profile perf -p kelvin-render`: 83 passed, 0 failed.
- Scene digests (`t9/dg.sh`, tag `fin` against `s`): equal on all six boards.
- px (`t9/pxallb.sh`, 60 pictures, both adapters): 0 different pixels on all 60.
- `cargo test --profile perf -p kelvin-app --bin kelvin-app`: 1,530 passed, 1 failed (the known `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`), 26 ignored. The Goal 0 test passes.
- `cargo test --profile perf -p kelvin-engine --lib core::`: 805 passed, 0 failed, 2 ignored.
- `xtask comments`: 0 forbidden.
- Snapshot cases (`t9/snaps.py`, start `s38` against `n38a`): RTX 14 of 14 with 0 different pixels; UHD 13 of 14 with 0, `drag` 43 pixels. The start app against itself also differs in `drag` by 43 pixels (`s-UHD` against `s2-UHD`), and the new app against itself by 26: the known noise.
- Early input (click, hover and Cmd+F at 0.5, 2.0 and 6.0 s, `t9/early.py`): on both adapters every picture equals the 6.0 s picture, and each new picture equals the start app's picture (0 pixels).

### Final numbers

Scene build (`pcb_bench --digest --builds 1`, which makes 2 builds; 5 processes for each binary, start and new in turn, 2 to 19 compilers beside, mostly 5 to 7):

| Board | Start first builds | Start best / median | New first builds | New best / median | New, all 10 builds: best / median |
| --- | --- | --- | --- | --- | --- |
| jetson | 876, 847, 752, 740, 888 | 740 / 847 ms | 488, 383, 326, 419, 404 | 326 / 404 ms | 324 / 394 ms |
| vme-wren | 1456, 1360, 1540, 1321, 1394 | 1,321 / 1,394 ms | 292, 361, 279, 347, 360 | 279 / 347 ms | 279 / 338 ms |

The goal (under 400 ms on a quiet machine): vme-wren meets it. jetson meets it in the best run and in 5 of 10 builds, but its median is 394 to 404 ms; at 2 compilers it took 404 and 405 ms. Not met with margin.

App open, first full frame (`t9/openrt.py`, 1440x900, 5 runs each, start and new in turn, 8 to 11 compilers beside):

| Adapter, board | Start runs | Start best / median | New runs | New best / median |
| --- | --- | --- | --- | --- |
| RTX, jetson | 2330, 2274, 1943, 1565, 2551 | 1,565 / 2,274 ms | 1572, 1200, 1312, 1216, 1155 | 1,155 / 1,216 ms |
| RTX, vme-wren | 2404, 2219, 2384, 2935, 2666 | 2,219 / 2,404 ms | 2030, 1996, 2129, 1776, 1734 | 1,734 / 1,996 ms |
| UHD, jetson | 1954, 3372, 2617, 3037, 1688 | 1,688 / 2,617 ms | 1271, 1363, 1295, 1836, 1628 | 1,271 / 1,363 ms |
| UHD, vme-wren | 2615, 2513, 2253, 2790, 2591 | 2,253 / 2,591 ms | 1925, 3304, 2567, 2583, 1940 | 1,925 / 2,567 ms |

The engine open is now most of the time to the first full frame (new runs: jetson 860 to 1,343 ms, vme-wren 1,376 to 2,255 ms).

The install frame (Goal 2) is not met: the longest UI frame in the new runs is 46 to 81 ms on the RTX and 118 to 1,265 ms on the UHD (start: 43 to 113 ms and 124 to 1,343 ms).

## What remains (measured cause)

- Goal 2, the install frame: `Coverage::new` of the coverage target (36 to 247 ms on the UHD) and the UI layout and composite (7 to 97 ms). See the Goal 2 section for the failed attempt and what a correct cut needs.
- jetson scene build: the paint of the other items is the critical path (the rest of the runs end at 170 to 225 ms with 4 compilers; thread sums are 2.3 times the one-thread time), then the commit (inserts about 32 ms, `insert_all` about 65 ms serial).
- vme-wren `connect` repaint: 4,318 items, about 206 ms under load, almost all in `Scene::remove` and `insert_more` (about 1 µs for each handle), in A36's `scene.rs`.
- The engine open (zone triangulation and connectivity) is the critical path of the app open; it is outside this item's paths.
