# Progress: the drag frame (stream `speed-drag-frame`, item A27)

Branch `speed/drag-frame` (from `dev` `60555b3d1`), worktree `t3-35aa4e82-b279f34d0d7a51c1`. Start 2026-11-30 17:40, time limit 4 hours, end of work 20:25. Board: jetson-agx-thor-baseboard (a fresh copy for each app run).

Build directory `C:/kelvin-build/target-speed-drag`, profile `perf` only. Scratch `C:/kelvin-build/tmp-speed-drag` (my files in `a27/`). Programs and run output under `D:/kelvin/build/run-speed-drag/a27/`.

## Tools (`C:/kelvin-build/tmp-speed-drag/a27/`)

- `b.sh <cargo args>`: the cargo guard (stops under 21 GB free on drive C, sets the build directory, `TMP`, `TEMP`, `KICAD_CLI`; 590 s limit). `blong.sh`: the same without the limit, run in the background with a log, for the cold build and the test suites (the engine crate alone took more than 590 s with other builds beside).
- `probe.py`, `probe2.py`, `probe3.py`: temporary timers and a per-thread counting allocator (`kprobe <name> <ms> <allocations>`; `f_frame` is the main-thread allocations between two polls). Never committed. `stats.py <log>`: p50/p95 per probe.
- `loop.py drag|pan <n> <4070|UHD> <tag>` (A24's, own work folder), `actions.py` (A24's), `proof/snaps.py`, `proof/dd.py`, `proof/pxall.sh` with `proof/px2.sh` (A24's, own folders).
- Programs: `D:/kelvin/build/run-speed-drag/a27/bin-start/` (`kelvin-app`, `pcb_snap` of `60555b3d1`), `bin-c/` and `bin-end/` (the branch).
- Tests (ignored, in `crates/app/src/shell/tools/snap_drag_tests.rs`): `the_parts_of_a_drag_frame_on_jetson` prints the parts of the snap; `the_snap_of_a_drag_with_the_part_boxes_equals_the_snap_of_the_start_commit_on_real_boards` is the equivalence proof. Run: `cargo test --profile perf -p kelvin-app --bin kelvin-app snap_drag_tests -- --ignored --nocapture --test-threads=1` (about 5 minutes; the cargo run of the test program can pass 590 s, so run the test program from `target-speed-drag/perf/deps` directly, `a27/t.sh`).

## Changes

1. `00d34ff2c` The part boxes of the snap. `footprint_anchors` joined the scene bounds of every pad and drawing of a footprint for its centre anchor, on every snap. On jetson one footprint has 699 pads and 10,800 drawings: 4 to 7 ms per snap, in both snaps of a frame (move handler and cursor view). The move tool now keeps `grid::PartBoxes`: one lazily filled box per footprint, valid while the scene's slot table is the same `Arc` (the cache holds a clone, so any slot write makes a new table), the engine revision is the same, and the scene's moving set is the same list. A footprint with no moving part keeps its box; a footprint whose parts all move keeps its box and the scene offset of the fill, and returns it shifted by the present offset (exact: the join of translated boxes is the translated join); a footprint with some moving parts is computed as before. The cache is dropped at commit and cancel before the engine edit, so no slot table is copied there. Render: three read accessors on `Scene` (`moved` made public, `moving_handles`, `handle_moves`) and `Scene::slots_stamp` with `SlotsStamp` (compares by `Arc::ptr_eq`).
2. `1e3dc00a9` The engine snap keeps the expanded skip set. `board.snap` expanded the skipped ids (the dragged footprint) into a set of all its children on every call: 11,500 ids. `SnapIndex` (one per board revision) now keeps the last skip list with its expanded set (`pcb_snap.rs`).
3. `42f42b08a` The grid is a Rune `memo`. The grid built one stroke (one `Vec`) per mark on every frame: about 3,000 allocations at the fit zoom of jetson, also while the camera stands still in a drag or a hover. `grid_view::paint` now wraps the marks in `rune::memo("grid", version, ...)`; the version holds every input of the marks (step, origin, scale, screen origin, width, colour, index range, style; floats by their bits). The app used no `memo` before this.

## Decisions

- **Two snaps stay two snaps.** The move snap and the cursor snap are not the same computation: the move snap runs at the pointer plus the grip offset, with the moving items left out, a held snapper (hysteresis, snap lines, construction) and the selection's grid; the cursor view snaps the bare pointer with every item and a fresh snapper. Reusing one result for the other changes the crosshair position, so the picture. Both are now cheap instead: the cursor snap p50 0.85 → 0.49 ms, p95 4.0 → 0.64 ms (RTX probes).
- **No spatial index of the candidates.** Measured: the anchors' time was the footprint centre (above), not the candidate search. The candidate search is `Scene::query` (0.4 ms p50 per snap). An app-side index must reproduce its exact rule (grid cells of the hit index, visibility, level of detail, handle bounds), which is render's code; I did not copy it.
- **Courtyard shades not touched.** The largest part left in the move handler (1.5 ms p50, 1,941 allocations) is the engine query `pcb.courtyard_conflicts` (`crates/engine/src/core/pcb_courtyard_conflicts.rs`, A26's area): it clones the moving footprint (11,500 children) from the source board on every frame, moves it, builds its courtyard and its bounding box, and serializes the outlines to JSON. A safe cut needs the bounding box and the courtyard of the moved footprint without the full clone; not done.

## Measurements

RTX 4070 Ti unless named. Probe numbers come from probed programs (timers print), not from the clean programs.

Snap parts (probes, drag of U21, 120 frames, p50 / p95 ms):

| Part | start (`probe0`, 7 compilers beside) | end (`probe3`, 7 beside) |
| --- | --- | --- |
| move handler | 3.17 / 6.86 | 3.28 / 4.18 |
| move snap | 1.51 / 5.23 | 1.31 / 1.99 |
| – anchors | 0.41 / 3.53 | 0.41 / 0.64 |
| – engine anchor | 0.56 / 1.10 | 0.33 / 0.78 |
| – hover | 0.36 / 0.41 | 0.37 / 0.41 |
| cursor snap | 0.85 / 4.03 | 0.50 / 0.65 |
| shades (engine courtyard query and ratsnest) | 1.43 / 1.72 | 1.46 / 1.70 |
| view build | 1.69 / 4.96 | 1.46 / 1.78 |

Test program, all items kept, the 240 positions of the drag circle: anchors p50 1.73 → 1.10 ms, p95 10.45 → 2.03 ms; cursor snap p50 0.83 → 0.45, p95 7.10 → 0.61.

Allocations on the main thread (probes, per drag frame, p95 of the frames with a view): start 12,687; end 9,582. View build 5,008 → 1,915 (stage 3,172 → 79). Move handler 2,537 → 2,525 (shades 1,941 of it, engine JSON). The remainder (about 5,000) is Rune's commit, layout and paint, in `vendor/rune`. A pan frame: 8,493 (start); its view build is the same 5,003 at the start, because the grid moves with the camera.

Whole frames (`loop.py <kind>`, CPU ms, p50 / p95 / max), start program `bin-start` against the branch `bin-c` (`42f42b08a`), interleaved, 2026-11-30 19:58–20:15, 1 to 6 compiler processes of other streams and one other kelvin-app beside:

| Kind | Adapter | start | end |
| --- | --- | --- | --- |
| drag (120 frames) | RTX | 7.85 / 13.69 / 15.8; 9.35 / 16.81 / 18.6 | 7.49 / 10.56 / 110.8; 7.69 / 8.78 / 19.0 |
| drag | UHD 770 | 11.26 / 17.24 / 24.3; 11.13 / 18.67 / 21.2 | 9.18 / 10.86 / 20.8; 9.22 / 10.71 / 19.9 |
| hover (the same pointer moves, no tool) | RTX | 3.90 / 7.56; 4.37 / 7.91 | 3.85 / 7.17; 3.90 / 7.16 |
| hover | UHD 770 | 5.76 / 9.64; 5.55 / 9.57 | 5.21 / 9.42; 4.87 / 8.80 |
| pan, p50 of 6 runs | RTX | 6.92, 7.52, 7.69, 6.70, 6.80, 7.33 (median 7.1) | 7.88, 7.20, 6.91, 6.54, 7.58, 7.36 (median 7.3) |
| pan, p50 of 5 runs | UHD 770 | 10.98, 11.48, 10.64, 9.67, 9.78 (median 10.6) | 12.21, 10.96, 10.49, 8.50, 9.91 (median 10.5) |

Earlier RTX drag pairs (other load): start 10.09 / 40.27 and 10.48 / 35.57; end 8.60 / 13.81 and 8.97 / 11.71.

Pan: the ranges overlap on both adapters; I see no change. Pan frames build the grid each frame (the camera moves), so the memo stores a new entry per frame; its cost is under the noise of these runs.

## Proof

| Check | Result |
| --- | --- |
| Equivalence test (old `board_anchors` and `footprint_anchors` of the start commit kept in the test) | 4 boards (jetson, pic_programmer, video, complex_hierarchy; royalblue54L_feather starts no drag) × 2 zooms × 240 pointer positions: the anchor lists for all items and for the fixed items (2 box sizes × 2 centres), the cursor snap and the move snap equal the start commit's on every position; the part boxes were in use on 239 of 240 frames |
| `snaps.py`, RTX | 9 of 9 pictures, 0 different pixels |
| `snaps.py`, UHD | 9 of 9 with 0, after repeats: `drag` differed by 3,766 pixels between start run 1 and end run 1; start runs 2 and 3 equal end runs 1, 2, 3 with 0 pixels, and start run 1 differs from start run 2 by the same 3,766 pixels (the start program's own noise: the pad text of the dragged footprint at another drawing state). Judged by eye. |
| Action script end picture | 0 different pixels on both adapters |
| Saved files after Ctrl+S | 23 project files per adapter; equal except `power.kicad_sch` line 11,329 (the known fresh uuid) |
| `cargo test --profile perf -p kelvin-app --bin kelvin-app` | 1,527 passed, 1 failed (the known `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`), 26 ignored |
| `cargo test --profile perf -p kelvin-render` | 81 passed, 0 failed |

| Engine snap tests (`cargo test --profile perf -p kelvin-engine --lib snap`) | 48 passed, 0 failed |
| Engine `core::` group (same test program, the env of `.cargo/config.toml`) | 804 passed, 0 failed, 2 ignored |
| `cargo check --profile perf --workspace --all-targets` | passes |
| Comments check (`xtask comments`, perf build, the env of `.cargo/config.toml`) | 0 forbidden in 0 files |
| px (`pxall.sh`, 60 pictures, `pcb_snap` of the start commit's render sources against the branch) | 0 different pixels in all 60 |

## Bar of the item, met or not

- Drag, RTX, every frame under 8.33 ms: **not met.** p50 7.5–7.7 ms (start 7.9–10.5), p95 8.8–10.6 ms (start 13.7–16.8), single frames up to 19 ms (one run 110.8 ms: a lone frame, cause not found; the start's runs had 124 and 257 ms maxima under other load).
- Drag, UHD 770, every frame under 16.7 ms: **not met.** p50 9.2 ms (start 11.1–11.3), p95 10.7–10.9 ms (start 17.2–18.7), maxima 19.9–20.8 ms (start 21.2–24.3).
- Hover and pan frames: not slower (tables above).

## What is left of a drag frame (RTX probes, p50)

- Move handler 3.3 ms: courtyard shades and ratsnest 1.46 ms (engine queries, JSON; see "Decisions"), move snap 1.31 ms (`Scene::query` 0.41, engine snap 0.33, hover hit 0.37).
- View build 1.46 ms, 1,915 allocations: the left panel 863, the board strip 281, the right panel 233, the cursor snap 0.50 ms (`Scene::query` 0.41).
- Rune commit, layout and paint: about 5,000 allocations per frame, about 4 ms not timed (vendor code).
- Canvas encode 0.8 ms.

Next cuts, largest first: the engine's courtyard query (no full clone of the moving footprint per frame; typed reply instead of JSON); the two `Scene::query` calls (a faster query in render, A28's area); Rune's per-frame allocations.
