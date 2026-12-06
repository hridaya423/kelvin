# Lane pf-open: open to first frame (campaign of 2026-12-06)

Branch `t3/pf-open-frame-speed`, lane link `~/Honey/kelvin-wt/pf-open`. Build dir on the PC `C:/kelvin-build/target-v02-pf-open`, scratch `D:/kelvin/build/tmp-pf-open` (scripts in `~/kelvin-build/tmp-pf-open`: `env.sh`, `snap.sh`, `cmp.py`, `ot.sh`, `run.ps1`).

## Tools added (commits `ed1cebbf3`, `61f93325d`)

- `kelvin_engine::trace::mark(label)`: prints `trace <ms> <thread> <label>` to stderr when `KELVIN_OPEN_TRACE` is set; marks in `Engine::open_early`, `load_board`, the connectivity build, the ratsnest thread, `shell/open.rs` (scene thread, join, connect, hit index, upload, renderer thread), first frame.
- Scene `board-dark` (Board view, `Appearance::Cold`) for the pixel baselines (`snap.sh <tag>` writes jetson, video, pic_programmer in `board` and `board-dark`; `cmp.py` counts differing pixels).

## Facts established before any change

- The earlier lanes already did the structural parse work: `pcb/board_pieces.rs` parses a board in pieces on rayon and joins in file order (test `piece_parse_equals_serial_parse`), the board scene starts at the parse through the `Early` hook, `Sheets::new` runs beside it, the hit index is built beside the upload.
- Base binaries (v02 head `5f4439333`, no marks): `D:/kelvin/build/tmp-pf-open/base/{kelvin-app,open_times}.exe`.
- `open_times` on jetson with another build running beside it (indicative): `stages` parse 235 to 274 ms, zone triangulation 243 to 270, items 52, search 34 to 40, propagate 5 to 18, ratsnest 34 to 44, schematic 97 to 118, project 3 to 5, libraries 3 to 10. `open` 544 to 623 ms (connectivity ready +40 to 50), drop 95 to 131 ms. `conn` (connectivity with triangulation before the ratsnest) 298 to 335 ms for 30,281 items. So the bare engine open is about 0.55 s, not the 3.8 s of the scoreboard of 2026-11-29 (that scoreboard is stale).
- The app, `kelvin-app <pro> --size 1440x900 --scale 1 --snap x.png --first-pixels` (the bench-app method), loaded PC (about 14 rustc running): engine 552 to 1,230 ms, first sheet scene 38 to 89 ms, board scene 68 to 101 ms; "first frame" 6.6 to 8.7 s after the process start, first full frame 7.0 to 10.1 s, board upload 123 to 377 ms, pick geometry 2.4 to 4.7 s. The 7 s are not explained by those phases: the trace build (second build, running when the PC became unreachable) shows where they go.

## Leads, verdicts so far

| Lead | Verdict | Evidence |
| --- | --- | --- |
| parallel parse | already done (pieces) | `board_pieces.rs`, speed-parse.md |
| `parse_pieces` clones seed board and maps per piece | small (read: 128 pieces x about 6k allocations, spread on all cores) | not measured |
| `Inputs::from_connectivity` walks 32 layers per pad and via | read: inserts `(uuid, layer)` for every layer the item is not on; readers (`via_flash_layer`, `pad_flash_layer` in `paint/geometry.rs`) test `is_on_layer` before the set, and only PTH pads and vias with a mode other than KeepAll/StartEndOnly read it. About 1M dead entries on jetson (to be counted) and `connect` repaints every item that has an entry | to measure |
| open waits on the ratsnest thread (`engine.design().connectivity()` in `open_on`) | read: yes, blocks | to measure |
| two renderers one after the other on the GPU thread | read: yes (`open_on`), marks added | to measure |
| zone fills re-triangulated with earcut in the encoder | read: yes (`paint/zone.rs` emits `Shape::Polygon`, `encode.rs::polygon` runs earcut) | to measure |

## Measurements (PC loaded to 93 % CPU by other lanes: wall times are indicative, counts are not)

`pcb_bench <jetson pcb> --builds 3 --connect --digest` (baseline binary, v02 head):

| Part | Value |
| --- | --- |
| parse (one thread of the bench, pieces on rayon) | 160 to 200 ms |
| connectivity (bench, with zone triangulation) | 296 to 418 ms |
| scene build, 3 builds | 361 / 400 / 445 ms; 109 layers, 3,440,838 primitives |
| of one build (marks) | items listed 0, painted 210 ms, committed +138 ms, restyled +9 ms |
| hit index | 188 to 194 ms |
| repaint of the marked vias and pads (`update_items`) | 466 items, 20 to 32 ms |

`Inputs::from_connectivity` after the change: 2.0 ms and 12,771 marks (`pcb_bench`). Digest of the scene with `--connect` equal to the baseline digest (`cmp` of the files, 109 layer hashes). The old loop called `flash_layer` for every pad and via on all 32 copper layers; its time was not measured before the change (computed: every pad and via times 32 layers instead of only the items that read the marks).

App open of jetson (`kelvin-app <pro> --snap --first-pixels`, base binary): process start to `open_on` start 3.5 to 3.9 s (Rune and GPU start under that load), engine open 0.55 to 1.2 s, board scene 68 to 101 ms after the engine, first frame 6.6 to 8.7 s after the process start; total process CPU of one run 39.8 s (of it the pick fill, which runs after the first frame and is lane pf-mem's).

## Changes

| Commit | Change | Evidence |
| --- | --- | --- |
| `ed1cebbf3`, `61f93325d` | trace marks and `board-dark` scene | baseline PNGs |
| next | `Inputs::from_connectivity`: marks only for items that read them (`flash_reads_connectivity`); pin test `the_unconnected_marks_are_the_old_marks_of_the_items_that_read_them` | scene digest equal; 2.0 ms |
| next | renderers of the open thread made in parallel | trace marks `gpu thread:` |

## Open timeline on the C: drive (the earlier 3.5 to 3.9 s before `open_on` were disk waits)

The runs above on `D:` (hard disk, with other lanes linking beside) showed seconds between the marks. The same binary with exe, board copy and outputs on `C:` (NVMe), `--realtime --fps 60 --frames 150` (the window path, headless), jetson, two runs, marks in ms after `main`, CPU in process CPU ms:

| Step | run 1 | run 2 |
| --- | ---: | ---: |
| `open_on` starts | 63 | 73 |
| empty shell first frame | 208 | 172 |
| GPU device and parts received (`kelvin-open-gpu`) | 255 | 223 |
| `load_board` start, read done (85 MB) | 123, 182 | 171, 269 |
| parsed | 328 | 426 |
| scene start, connectivity start | 366 | 457 |
| scene painted, commit end, restyled, built | 634, 849, 887, 939 | 698, 874, 886, 937 |
| connectivity built, engine open done | 727, 809 | 759, 804 |
| open_on: connected, then upload (wait for renderer to uploaded) | 1003, 1022 to 1177 | 965, 974 to 1108 |
| `open_on` done, first full frame | 1196, 1277 | 1119, 1181 |

CPU at the marks (run 1): 0.1 s before the parse, 1.7 s after it, 7.1 s when the engine open is done, 9.1 s after the upload. The upload of the board (`Renderer::sync`, 134 to 155 ms) costs 1.05 s of CPU: that is `renderer/upload.rs` (per layer `scan_layer`, `chunks.write`, `lean.sort`), not this lane's file. In the headless `--snap` mode the upload takes 17 ms (no real device), so only the realtime mode shows it.

So what stands before `open_on` is 63 to 73 ms (runtime, settings, Rune); the GPU device arrives at 223 to 255 ms, beside the parse, and is not on the critical path. The 3.5 s were I/O waits of the exe, the board copy and the shader cache on the hard disk under other lanes' builds.

## Allocator experiment (not adopted)

`mimalloc` as the global allocator of `kelvin-app` (feature build, jetson `--snap --first-pixels`, same machine, interleaved): process CPU between the start of the connectivity build and the end of its algorithm (scene beside it) 3.9 s with the system allocator, 2.8 s with mimalloc (-27 %); `open_on` done 0.93 to 1.02 s against 0.75 to 0.79 s. Peak working set 1,336 to 1,378 MB with the system allocator, 1,578 to 2,025 MB with mimalloc (`MIMALLOC_PURGE_DELAY=0` does not lower it: 1,581 to 1,596 MB). The memory target (600 MB) is worth more than 150 ms: not adopted, removed again. For lane pf-mem: allocation contention is a real cost of the parallel phases (a custom arena for the scene build or fewer small allocations would give part of it without the resident growth).

## Chunked read (not adopted)

`read_exact_at` on 8 MB chunks in parallel for the 85 MB board: read 59 to 65 ms against 72 ms serial (marks), 280 ms of CPU; no gain worth keeping, removed. `mmap` would need `unsafe` and a new direct dependency (`memmap2` is only transitive).

## Parallel scene commit (tried, reverted)

`insert_runs` (layer keys by run-length segments), the slot plan of `Scene::insert_all` (chunked prefix sums) and the look ids (segments) were made parallel with the same first-appearance order; digests equal on jetson, video, pic_programmer. Marks painted to committed on jetson, interleaved: serial 87 and 99 ms, parallel 122 and 147 ms (`insert_runs` list 28 to 35 ms against 28, slot plan 5 against 12, looks 20 against 11). `pcb_bench` build p50 on pic_programmer 10 to 11 ms against 11 to 23 ms. The three serial loops are cheap beside the cost of waking the pool on a loaded machine: no gain, reverted. The serial tail is not the lever; the time of the commit is the 3.4 M primitives written once (137 MB) and the contention with the connectivity build.

## Hit index adopted after the install (tried, reverted)

`open_on` returned a join handle and the shell adopted the index when it finished. Realtime runs (`--realtime`, jetson, 4 interleaved pairs): `open_on` done 987 to 1,007 ms (base) against 991 to 1,259 ms; first full frame 1,045 to 1,071 ms (base) against 1,180 to 1,457 ms. The index (about 190 ms of CPU on all cores) now competes with the install and the first frame; built beside the GPU upload it hides in the wait for the device. Reverted.
