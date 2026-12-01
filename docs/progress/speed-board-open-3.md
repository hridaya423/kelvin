# Progress: board open, third stage (stream `speed-board-open-3`, item A34)

Branch `speed/board-open-3` from `dev` `e19ec16fc`. Build directory `C:/kelvin-build/target-speed-open` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-open` (tools in `t8/`, copied from A29's `t7/` with the paths changed), run output `D:/kelvin/build/run-speed-open`. Start binary with trace marks: `D:/kelvin/build/run-speed-open/s0t`.

## Tools

- `t8/traces-b1.patch`: A29's trace marks rebased on `e19ec16fc`, plus engine marks (`kelvin_engine::ktrace`, unix milliseconds) for the board read, the parse, the triangulation and `Design::new`, and marks around the headless `vcs_refresh`. Not committed.
- `t8/tl.sh <app> <4070|UHD> <board> <out>`: one traced `--realtime --fps 120` run (A29's `trace.py`), prints the timeline and the compiler count.
- `t8/cb.sh`, `t8/wait.sh`: a detached cargo command with a log and an exit file (A29's).

## Timeline at the start (`e19ec16fc` + trace marks, milliseconds after the process start)

| Step | jetson RTX | jetson UHD | vme-wren RTX | vme-wren UHD |
| --- | ---: | ---: | ---: | ---: |
| compilers beside | 0 | 2 | 2 | 2 |
| board parsed | 210 | 240 | 557 | 340 |
| zone triangulation (engine) ends | 420 | 532 | 1,319 | 1,187 |
| `Design::new` (engine connectivity) | 421 → 521 | 534 → 688 | 1,322 → 1,486 | 1,190 → 1,322 |
| board scene build (with pick data beside) | 527 → 1,483 | 694 → 1,542 | 1,488 → 2,848 | 1,325 → 2,596 |
| sheets, document, first sheet scene | → 872 | → 1,070 | → 2,254 | → 1,992 |
| hit index | → 1,652 | → 1,634 | → 2,926 | → 2,670 |
| connectivity marks (`connect`) | → 1,739 | → 1,715 | → 3,203 | → 2,924 |
| board upload | → 1,888 | → 1,903 | → 3,355 | → 3,101 |
| install (of it `vcs_refresh`, headless only) | 1,897 → 1,951 (46) | 1,921 → 2,356 (426) | 3,359 → 3,408 (32) | 3,106 → 3,148 (27) |
| **first full frame** | **1,972** | **2,392** | **3,435** | **3,193** |
| Rune `gpu init` | 402 | 165 | 460 | 134 |

Where vme-wren's 3.4 s go: the engine's zone triangulation alone takes 760 to 850 ms (jetson: 210 to 290 ms), and the board scene waited for it and for `Design::new`; the scene build itself then took 1,270 to 1,360 ms; `connect` took 250 to 280 ms (jetson 80 to 90 ms).

## Cuts

1. **The board scene starts right after the parse** (`Engine::open_with`). The engine calls a hook after the parse, the legacy view, the embedded drawing sheets and `resolve_drawing_sheets`, before the zone triangulation and the connectivity build. The hook gets the board as a shared `Arc`, its file and the project; the app computes the view from them (`listing::board_layers`, `board_page_sheet`; the same values that `layer_rows(&engine)` and `board_page_source(&engine)` give after the open, since nothing after the hook changes the project's local settings, the board layers or the drawing sheet paths) and starts `Pcb::new` on a thread.
   - What `Design::new` changes on the board: only item net codes, through `write_item_net` in `propagate_connections` (an item whose net differs from its cluster's origin net). Nothing else in `build_connectivity` takes the board mutably; the zone triangulation cache is behind a `Mutex` and the painter does not read it (it uses `earcut`); the painter takes connectivity only through `Inputs`, which the app applies after the scene build (`Pcb::connect`), as before.
   - So the connectivity build runs on a read-only view (`ReadOnly`) when the board is shared. If it would write a net, its result is dropped and the build runs again on a copy (`Arc::make_mut`), exactly as before; the engine holds its own clone of the board while it builds, so a write always makes a copy, and the app sees a different `Arc` and paints the scene again from the final board (the old path). `Engine::open` without a hook keeps the old path (`Arc::get_mut` succeeds, one mutable build).
2. **`Sheets::new` beside the triangulation and the connectivity build.** The hook runs on a scoped thread of the engine, with the schematic and the project; `Sheets::new` needs only those (it took 340 ms on jetson and 790 ms on vme-wren, after `Design::new`).
3. **The connectivity inputs beside the scene** (`Connected::from_connectivity` on a thread while the board thread waits for the scene). They took 40 to 70 ms; the rest of `connect` is `update_items` (repaint of the pads and vias whose flashing changed: 10,679 items on vme-wren, 5,250 on jetson) and stays on the path.
4. **The hit index beside the board upload.** `Pcb::new` (the open path) no longer builds the index; `Pcb::rebuilt` still builds it at the same place as before (a flag of `Pcb::built`). The open thread builds it on a clone of the scene (its vectors are `Arc`s) while the upload runs, and `Scene::adopt_hit_index` takes it only if the slots and every layer's prims and tris are the same `Arc`s, so the index was made from the same data. It is also built after `connect` now, so `update_items` no longer updates it item by item. `HitIndex::query` gives a sorted, deduplicated set and `hits` filters by exact geometry, so a later build gives the same hits (A29's reading).
5. **Version control in `--realtime` runs on a thread**, as a window does (`vcs_spawn` runs inline only in a headless run that waits for loads). This removes 27 to 426 ms of headless-only work from the measured install frame; snapshots and tests (which wait for loads) still run it inline.

Commit: `d879bb083`.

## Timeline after (`d879bb083` + trace marks, RTX 4070 Ti)

| Step | jetson (10 compilers beside) | vme-wren (10 compilers beside) |
| --- | ---: | ---: |
| board parsed | 252 | 408 |
| board scene build (starts at the parse) | 323 → 1,431 | 481 → 1,918 |
| `Sheets::new` (beside the engine) | → 939 | → 1,366 |
| triangulation, connectivity built | → 1,003, → 1,163 | → 1,901, → 2,215 |
| connectivity inputs (beside the scene) | 1,165 → 1,185 | 2,221 → 2,288 |
| `connect` (`update_items`) | 1,431 → 1,509 | 2,288 → 2,498 |
| hit index beside the upload | → 2,034 | → 2,674 |
| board upload | → 2,035 | → 2,745 |
| install (vcs on a thread) | 2,044 → 2,052 | 2,747 → 2,765 |
| **first full frame** | **2,076** | **2,802** |

The same build at 4 to 5 compilers (cuts 1 to 3 only, `c2t`): jetson 1,989 (scene 331 → 1,474), vme-wren 2,110 (scene 263 → 1,581). At 10 compilers the board scene build alone (`pcb_bench --builds 3`, 7 compilers) took 1,102 to 1,315 ms on jetson and 1,977 to 2,543 ms on vme-wren; A29 measured 500 to 575 ms for jetson on a quieter machine. The load of the other agents sets most of these numbers.

## Results, start `e19ec16fc` (`s0t`) → final `d879bb083` (`f3`)

Open to the first full frame, `t8/openrt.py` (`--realtime --fps 120`, the window path; milliseconds after the process start), 3 interleaved runs each, warm shader cache. The machine was loaded: 4 to 17 `cargo`/`rustc` processes of other agents beside each run (log `C:/kelvin-build/tmp-speed-open/openrt8.txt`). The spread inside one case is larger than many of the differences.

| Case | RTX start runs → median | RTX final runs → median | UHD start runs → median | UHD final runs → median | Target RTX / UHD |
| --- | --- | --- | --- | --- | --- |
| jetson board | 6,954, 1,766, 1,431 → 1,766 | 6,814, 2,110, 1,403 → 2,110 | 1,520, 1,902, 2,081 → 1,902 | 1,447, 2,217, 1,645 → 1,645 | 1,000 / 1,500 |
| vme-wren | 3,641, 3,928, 3,473 → 3,641 | 2,886, 2,782, 2,734 → 2,782 | 3,278, 3,604, 4,274 → 3,604 | 1,996, 3,168, 4,162 → 3,168 | 1,000 / 1,500 |
| video | 1,286, 1,091, 673 → 1,091 | 726, 628, 736 → 726 | 518, 728, 729 → 728 | 414, 933, 426 → 426 | 400 / 400 |
| jetson schematic | 905, 547, 512 → 547 | 887, 571, 554 → 571 | 399, 615, 638 → 615 | 351, 735, 610 → 610 | 400 / 400 |
| pic_programmer | 518, 601, 550 → 550 | 616, 664, 505 → 616 | 341, 560, 388 → 388 | 283, 325, 344 → 325 | 400 / 400 |

Worst UI-thread frame up to the first full frame (frame CPU from `--trace`; vcs now on a thread in these runs): jetson RTX 45 to 53 ms final (start 79 to 91 ms with vcs inline), UHD 142 to 438 ms final (start 166 to 252 ms); vme-wren RTX 66 to 135 ms (start 96 to 123 ms), UHD 110 to 226 ms (start 191 to 339 ms); small boards 29 to 92 ms RTX and UHD, with single outliers to 481 and 1,292 ms under load.

Met: none of the targets is met in the medians under this load. vme-wren gained 860 ms on the RTX 4070 Ti (3,641 → 2,782) and 440 ms on the UHD 770; the traced timelines show the structural gain (the scene starts at the parse instead of after triangulation, `Design::new` and `Sheets::new`): vme-wren at 2 to 4 compilers 3,435 → 2,110 ms on the RTX. jetson: the best runs are equal (1,431 / 1,403 RTX, 1,520 / 1,447 UHD); the scene build itself is the long step and it now shares the cores with the triangulation, the connectivity build and `Sheets::new`, so the gain of the earlier start is eaten when the machine is busy. Not met: every target; no UI frame over 16.7 ms (the install frame is 29 to 140 ms on the RTX and 90 to 440 ms on the UHD).

## Proof (final `d879bb083` against the start `e19ec16fc`)

- `cargo check --profile perf --workspace --all-targets`: passes (0 errors).
- `xtask comments`: 0 forbidden.
- `cargo test --profile perf -p kelvin-app --bin kelvin-app --no-fail-fast`: 1,526 passed, 2 failed, 26 ignored. Failed: the known `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`, and `simulator_tests::the_plot_fills_while_the_run_goes_and_the_end_of_the_run_gives_the_final_traces` (a timing test; it ran beside my snapshot runs and other agents' builds; alone it passed 3 of 3).
- `cargo test --profile perf -p kelvin-render`: 82 passed.
- `cargo test --profile perf -p kelvin-engine --lib core::`: 804 passed, 2 ignored. (A detached run died without a result line, exit 127; the foreground run passed.)
- App snapshots (`t8/snaps.py`, the 14 cases, jetson 1440x900, start `s0t` against final `f3`): RTX 4070 Ti 0 different pixels in each of the 14. UHD 770: 0 in 13; `drag` 23,882 pixels in the first round, which ran while the app tests loaded the machine. Two more rounds: final against start 118 and 75 pixels, start against start 43 to 118, final against final 118; the first final picture differs from the later final pictures by 23,814. Judged by eye (`D:/kelvin/build/run-speed-open/snaps8/drag-outlier-pair.png`): the same board, panels and selected U21; the difference covers the whole board area, a drag picture taken at another step of the move under load. Known UHD `drag` noise, larger under load. `edit-click` was 0 on both adapters in this run. Files: `D:/kelvin/build/run-speed-open/snaps8`.
- `px` (`t8/pxallb.sh`, 60 `pcb_snap` pictures, both adapters): 0 different pixels in each of the 60. The reference is A29's final `pcb_snap` (`f1`, `a3d4d2144`), not a build of `e19ec16fc`: no `pcb_snap` of the start commit was built (a second engine build of 10 to 15 minutes). This branch changes nothing that `pcb_snap` runs (`Scene::adopt_hit_index` is new and not called there). Log: `C:/kelvin-build/tmp-speed-open/px8.txt`.
- Scene digests (`pcb_bench --digest --builds 2`, pic_programmer, complex_hierarchy, video, kit-dev-coldfire-xilinx_5213, jetson, vme-wren, against `f1`): 6 of 6 equal. They do not go through the app's open; the app snapshots cover the new path.
- Early input (`t8/early.py`, click, hover and Cmd+F at 0.5, 2.0 and 6.0 s, `--realtime`): 0 different pixels between the three, on both adapters. Files: `D:/kelvin/build/run-speed-open/early8`.
- pcb roundtrip: not run. `xtask pcb-roundtrip` parses and writes boards without `Engine::open` or `Design::new`, and `Engine::open` without a hook keeps the old path (one mutable connectivity build, the same order of changes); the read-only build runs only in the app's open. No writer changed.
- Not covered by a test: the fallback when the read-only connectivity build would write a net (the copy, the second build and the second scene build). No corpus board was found that takes it in this item.

## What remains, with the measured cause

1. **The board scene build** is the critical path: 1,100 to 1,440 ms in the app at 5 to 10 compilers (jetson), 1,300 to 1,440 ms (vme-wren); `pcb_bench` alone took 1,100 to 1,300 / 2,000 to 2,500 ms at 7 compilers. It is CPU-bound on all cores, so it gains nothing from the earlier start when the cores are busy. Next: profile `BoardScene::build` (`paint_runs`, `commit_all`, `restyle`) on a quiet machine; A25 found the earcut of the largest zone polygon at its end.
2. **The pick fill** (`spawn_pick_fill`, half the cores for 2 to 3 s) starts when the scene ends and competes with `connect`, the hit index and the upload (jetson hit index 525 ms beside it at 10 compilers, 68 to 131 ms without it). Starting it after the install would need a start signal in `Pcb::built` (A31's file).
3. **`update_items` in `connect`**: 66 to 229 ms (jetson / vme-wren), the repaint of 5,250 / 10,679 pads and vias whose flashing changes with the connectivity. Its painting is parallel; the commit loop is serial.
4. **The engine's zone triangulation** (vme-wren 760 to 850 ms): already parallel per zone layer and per partition cell; it now runs beside the scene, so it matters only through the shared cores.
5. **The install frame** (29 to 140 ms RTX, 90 to 440 ms UHD with vcs on a thread): not split in this item.
6. **Rune's device start** (`gpu init` 400 to 540 ms on the RTX 4070 Ti at this load, 134 to 165 ms on the UHD 770): not changed in this item.
7. **No test of the copy fallback** of the read-only connectivity build (above).
