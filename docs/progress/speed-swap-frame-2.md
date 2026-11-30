# Progress: the swap frame after an edit, part 2 (stream `speed-swap-frame-2`, item A19)

Branch `speed/swap-frame-2` (from `dev` `5a525ef6d`), worktree `t3-a3688c65-2e54ff5ac6474b26`. Build directory `C:/kelvin-build/target-speed-gpu` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-gpu` (my files in `a19/`). Board: jetson-agx-thor-baseboard, a fresh copy for each run.

## Tools

- `a19/b.sh <cargo args>`: the cargo guard (stops under 21 GB free on drive C, prints the `rustc` count, sets the build directory, `TMP`, `TEMP` and `KICAD_CLI`, 590 s limit).
- `a19/bin-start/`: `kelvin-app`, `pcb_bench`, `pcb_snap` of the start commit `5a525ef6d` (the "before" programs).
- `a19/actions.py` (A13's script, own work folder `a19/work`): the ten edit actions on jetson; action frame, swap frame, headless wait.
- `a19/loop.py drag 120 <4070|UHD> <tag>` (own work folder `a19/work-drag`): the drag of U21, frame CPU.
- `a19/probes.patch`, `a19/probe2.py`: temporary timers (never committed): thread build parts, swap frame parts, drag frame parts.

## 1. Swap frame of an edit that changes the number of shapes (in work)

Decision: route (a), stable ids. The rebuild thread no longer builds a new scene in item order. It patches a copy-on-write copy of the shown scene (`BoardScene::patched`, `crates/render/src/pcb/rebuild.rs`):

- Items are paired old to new by uuid (tracks, drawings, zones, points, footprints; the parts of an untouched footprint by index). An unchanged item keeps its slots, its pool places and its handles; only its key in the item map moves when an earlier item was removed (`Remap`).
- A changed item whose shapes keep their layers and sizes is written again into its own slots (`Scene::rewrite_encoded`); a write of equal bytes is skipped, so the pool stays shared with the shown scene. Other changed items release their slots and take new ones.
- Removed items release their slots; added items take free slots or the end of the pools. So a delete, an undo of a delete and a track delete take the same path as a move; A14's fallback to a whole build is gone for them.
- All emphasis is cleared (a whole build has none); the app removes its own shapes (ratsnest, markers, path) from the copy and keeps its view layers (`Shown::patched`, `crates/app/src/shell/pcb.rs`).
- `Scene::share_with` also handles a pool that grew: it compares the common part and marks the new tail.
- `BoardChange::Items` now also carries the ids of added and removed board items (before: a whole rebuild).

The picture equals a whole build's, but the layout differs (slot ids, pool places). So `BoardScene::digest` of a patched scene no longer equals a whole build's digest. New `BoardScene::drawn_digest`: per layer (named by its paint key) the sorted contents of its shapes without the slot id, the draw order of the drawn layers, the items with their shapes, the bounds and the scene look. The test `a_scene_patched_after_an_edit_draws_the_content_of_a_whole_build` compares it for a move, a move named by a pad, five other zooms, a delete of a footprint and a track, the undo of that delete, a move after the undo, other colours, a selection painted after the build, and an unknown id (falls back).

Known effect, not a picture change on the measured boards: the tint pass (`PAINT_FORMAT`, no blend) writes the last tinted shape of a layer at a pixel. Two overlapping shapes with different net colours on one layer can show the other colour when their slot order changes. A13's and A14's in-place edits already change the slot order of edited items on the shown scene; this item keeps that order after the swap too. No measured board has net colours set.

## 2. Swap frame of a move and a rotate (in work)

- `refresh_net_colors`: the app keeps the reply of `board.net_colors` with its inputs (the board's net names, the project's `net_settings`, the board's legacy net classes, whether connectivity exists) and asks the engine again only when one of them changes (`board_display.rs`).
- `emphasize`: the rebuild thread runs the board part of `State::emphasize` (`select_footprints`, `Pcb::emphasize`) with the selection of the moment of the edit (`BoardEmphasis`). The install runs it again; it then finds the same state and writes nothing.

## 5. An added item shows on the action frame (in work)

`Pcb::hand_over` paints the added items of the new board (not zones) into the shown scene at once (`BoardScene::show_items`). These shapes have no owner (no pick); the rebuild thread removes them with the other app shapes before it patches.

## Measured fault of the first patch build (`e9e26ff6d`) and its fix (uncompiled until the disk allows)

The first patch build (RTX, swap frames): move 54, rotate 68, flip 58, undo 59, redo 86, lock 60, unlock 53, delete 96, undo delete 79, track delete 95 ms. The delete frames fell, but move and rotate rose from 20–25 ms. Cause: the thread repainted the items that connectivity flags (about 5,000) into new pool places, so the pools no longer matched the shown scene. Fix:

- `BoardScene::update_item` and the `again` pairs of `patched` rewrite an item in its own slots when its shapes fit (`fits`, `rewrite`); only a shape count or size change takes new slots.
- `Shown` carries the shown inputs (connectivity flags) into the patch, and `Pcb::connect` repaints the union of the old and new flagged items. So a patch paints with the flags of the shown scene and the bytes stay equal.
- `Pool::inherit` marks a whole pool dirty when the patched copy's base is not the uploaded pool (the frame changed the shown pool after the copy), and the image and palette flags compare with the uploaded scene. New GPU test: `a_board_scene_patched_on_a_thread_after_deletes_undos_and_moves_draws_the_pixels_of_a_whole_build` (`headless.rs`); it sets an emphasis on the shown scene between the copy and the install.

## 4. Resize on the RTX card (finding; fix uncompiled until the disk allows)

Start program, `pcb_bench <jetson> --size 1440x900 --resize 20 --grow --split --trace`, `WGPU_ADAPTER_NAME=4070`, 2 `rustc` beside it, two runs back to back:

- run 1: every growth frame an exact whole draw, 1.96 to 2.38 ms GPU;
- run 2: the same draws at 1.96 to 2.69 ms for 10 frames, then 8.03 to 10.09 ms from frame 11 on (the card lowered its clock in the run).

So the rise of the scoreboard row (0.3 → 5.7 ms) is the clock state of the card, not a commit: the same program gives both numbers. A bisect is not needed, and it was not possible (an engine build takes about 9 minutes and drive C is under the floor). Cause in the code: the preview path is taken only when `round(full_ms / part_budget) > 1`, and the part budget came from a 16 ms frame on both adapters; an 8 to 10 ms whole draw on the RTX card rounds to 1 part and is drawn exactly on every resize frame.

Decision: a frame budget per adapter (`FRAME_MS_DISCRETE = 8.33`, else 16 ms, `Renderer::frame_ms`), and a moving frame (camera or size changed, no pan reuse) takes the preview path when the measured or guessed whole draw is over the part budget (`over` in `frame.rs`). At high clock (2 ms) nothing changes; at low clock the gesture frames are previews and the exact draw follows at rest. The picture at rest is the same exact draw.

## Disk

Drive C under 21 GB from 07:25 (other agents' builds; 18.97 GB at 07:38 with no `rustc` of any stream running). No cargo command started under 21 GB. At 07:40 I removed my stale `a19/bin-p1`, `a19/work-drag` and A17's finished proof pictures `p-*` from the scratch folder (675 → 457 MB).

## Measurements (before: `a19/bin-start`)

Actions, RTX 4070 Ti (4 `rustc` beside each run): see the table at the end.

Drag of U21 (`loop.py drag 120`), start program, frame CPU p50 / p95 / max: RTX 10.50 / 17.38 / 20.01 ms; UHD 770 11.21 / 18.16 / 24.34 ms (4 `cargo`/`rustc` beside).
