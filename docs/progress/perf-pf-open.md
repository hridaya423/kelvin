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
