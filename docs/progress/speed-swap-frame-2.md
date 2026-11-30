# Progress: the swap frame after an edit, part 2 (stream `speed-swap-frame-2`, item A19)

Branch `speed/swap-frame-2` (from `dev` `5a525ef6d`), worktree `t3-a3688c65-2e54ff5ac6474b26`. Build directory `C:/kelvin-build/target-speed-gpu` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-gpu` (my files in `a19/`). Board: jetson-agx-thor-baseboard, a fresh copy for each run.

## Tools

- `a19/b.sh <cargo args>`: the cargo guard (stops under 21 GB free on drive C, prints the `rustc` count, sets the build directory, `TMP`, `TEMP` and `KICAD_CLI`, 590 s limit).
- `a19/bin-start/`: `kelvin-app`, `pcb_bench`, `pcb_snap` of the start commit `5a525ef6d` (the "before" programs).
- `a19/actions.py` (A13's script, own work folder `a19/work`): the ten edit actions on jetson; action frame, swap frame, headless wait.
- `a19/loop.py drag 120 <4070|UHD> <tag>` (own work folder `a19/work-drag`): the drag of U21, frame CPU.
- `a19/probe3.py` (and `a19/probes4.patch`, which adds the `hand_over` and `rebuild_board` timers): temporary timers, never committed. `a19/swaps.py <runs>`: swap frame and wait of each action.

## 1. Swap frame of an edit that changes the number of shapes (done: `e9e26ff6d`, `9e2ffa2b8`, `ca2b7cefc`)

Decision: route (a), stable ids. The rebuild thread no longer builds a new scene in item order. It patches a copy-on-write copy of the shown scene (`BoardScene::patched`, `crates/render/src/pcb/rebuild.rs`):

- Items are paired old to new by uuid (tracks, drawings, zones, points, footprints; the parts of an untouched footprint by index). An unchanged item keeps its slots, its pool places and its handles; only its key in the item map moves when an earlier item was removed (`Remap`).
- A changed item whose shapes keep their layers and sizes is written again into its own slots (`Scene::rewrite_encoded`); a write of equal bytes is skipped, so the pool stays shared with the shown scene. Other changed items release their slots and take new ones.
- Removed items release their slots; added items take free slots or the end of the pools. So a delete, an undo of a delete and a track delete take the same path as a move; A14's fallback to a whole build is gone for them.
- All emphasis is cleared (a whole build has none); the app removes its own shapes (ratsnest, markers, path) from the copy and keeps its view layers (`Shown::patched`, `crates/app/src/shell/pcb.rs`).
- `Scene::share_with` also handles a pool that grew: it compares the common part and marks the new tail.
- `BoardChange::Items` now also carries the ids of added and removed board items (before: a whole rebuild).

The picture equals a whole build's, but the layout differs (slot ids, pool places). So `BoardScene::digest` of a patched scene no longer equals a whole build's digest. New `BoardScene::drawn_digest`: per layer (named by its paint key) the sorted contents of its shapes without the slot id, the draw order of the drawn layers, the items with their shapes, the bounds and the scene look. The test `a_scene_patched_after_an_edit_draws_the_content_of_a_whole_build` compares it for a move, a move named by a pad, five other zooms, a delete of a footprint and a track, the undo of that delete, a move after the undo, other colours, a selection painted after the build, and an unknown id (falls back).

Known effect, not a picture change on the measured boards: the tint pass (`PAINT_FORMAT`, no blend) writes the last tinted shape of a layer at a pixel. Two overlapping shapes with different net colours on one layer can show the other colour when their slot order changes. A13's and A14's in-place edits already change the slot order of edited items on the shown scene; this item keeps that order after the swap too. No measured board has net colours set.

## 2. Swap frame of a move and a rotate (done)

- `refresh_net_colors`: the app keeps the reply of `board.net_colors` with its inputs (the board's net names, the project's `net_settings`, the board's legacy net classes, whether connectivity exists) and asks the engine again only when one of them changes (`board_display.rs`).
- `emphasize`: the rebuild thread runs the board part of `State::emphasize` (`select_footprints`, `Pcb::emphasize`) with the selection of the moment of the edit (`BoardEmphasis`). The install runs it again; it then finds the same state and writes nothing.

## 5. An added item shows on the action frame (done; it costs time on the action frame, see "Still over the bar")

`Pcb::hand_over` paints the added items of the new board (not zones) into the shown scene at once (`BoardScene::show_items`). These shapes have no owner (no pick); the rebuild thread removes them with the other app shapes before it patches.

## Measured fault of the first patch build (`e9e26ff6d`) and its fix (`9e2ffa2b8`)

The first patch build (RTX, swap frames): move 54, rotate 68, flip 58, undo 59, redo 86, lock 60, unlock 53, delete 96, undo delete 79, track delete 95 ms. The delete frames fell, but move and rotate rose from 20–25 ms. Cause: the thread repainted the items that connectivity flags (about 5,000) into new pool places, so the pools no longer matched the shown scene. Fix:

- `BoardScene::update_item` and the `again` pairs of `patched` rewrite an item in its own slots when its shapes fit (`fits`, `rewrite`); only a change of shape count or size takes new slots.
- `Shown` carries the shown inputs (connectivity flags) into the patch, and `Pcb::connect` repaints the union of the old and new flagged items. So a patch paints with the flags of the shown scene and the bytes stay equal.
- `Pool::inherit` marks a whole pool dirty when the patched copy's base is not the uploaded pool (the frame changed the shown pool after the copy). The image and palette flags compare with the uploaded scene.

New GPU test: `a_board_scene_patched_on_a_thread_after_deletes_undos_and_moves_draws_the_pixels_of_a_whole_build` (`headless.rs`). It hides 400 shapes of the shown scene between the copy and the install (`ca2b7cefc`). Break checks:

- With the whole-pool mark of `Pool::inherit` removed, the test fails with 3,684 different pixels.
- With `rewrite_encoded` skipping every write, this test and `a_scene_patched_after_an_edit_draws_the_content_of_a_whole_build` fail.
- A first version of the test set a highlight instead. A lost highlight word draws no other pixel, because the lit list is rebuilt, so that version did not fail when broken.

## 4. Resize on the RTX card (finding and fix, `9e2ffa2b8`)

Start program, `pcb_bench <jetson> --size 1440x900 --resize 20 --grow --split --trace`, `WGPU_ADAPTER_NAME=4070`, 2 `rustc` beside it, two runs back to back:

- run 1: every growth frame an exact whole draw, 1.96 to 2.38 ms GPU;
- run 2: the same draws at 1.96 to 2.69 ms for 10 frames, then 8.03 to 10.09 ms from frame 11 on (the card lowered its clock during the run).

So the rise of the scoreboard row (0.3 → 5.7 ms) comes from the clock state of the card, not from a commit: the same program gives both numbers. A bisect is not needed. It was also not possible: an engine build takes about 9 minutes, and drive C was under the floor. Cause in the code: the preview path was taken only when `round(full_ms / part_budget) > 1`, and the part budget came from a 16 ms frame on both adapters. An 8 to 10 ms whole draw on the RTX card rounds to 1 part, so every resize frame drew the whole board exactly.

Decision: a frame budget per adapter (`FRAME_MS_DISCRETE = 8.33`, else 16 ms, `Renderer::frame_ms`). A moving frame (camera or size changed, no pan reuse) takes the preview path when the measured or guessed whole draw is over the part budget (`over` in `frame.rs`). At a high clock (2 ms) nothing changes. At a low clock the gesture frames are previews, and the exact draw follows at rest. The picture at rest is the same exact draw.

After the change (branch `pcb_bench`, same command, 6 `rustc` beside it, three runs, the card at its low clock with a first frame of 13 to 17 ms): the 20 growth frames are previews at 0.05 to 0.07 ms GPU (before: 8.0 to 10.1 ms at the low clock). The exact frame at rest costs 11.1 to 12.9 ms once, or 6.56 + 5.79 ms when the estimate splits it.

## Not committed: exact damage on the swap frame (`a19/damage.patch`)

Swap frame parts of a rotate (RTX, probed build `a19/bin-p2`): install 1.6 ms, view 1.3 ms, `render_layers` 1.6 ms, canvas encode 2.5 ms. The frame takes 13.3 ms, against 2.7 ms at rest. The remainder is the GPU cost of the whole board draw that `patched` forces (`redraw_whole`).

The patch file keeps the patched scene's slot damage instead:

- `Pool::inherit` returns whether its ranges are exact.
- `Scene::inherit_upload` keeps the damage, plus the shown scene's pending damage, only when every pool is exact and the images and palettes are equal.
- `clear_emphasis` damages each slot that it clears.
- The GPU test hides 400 shapes after the install at frame 3, so the patch at frame 4 must clear them.

`cargo test -p kelvin-render` passed with it (79). Then drive C fell under the floor, so its break checks, its app pictures and its swap times did not run, and it is not committed. Next step: apply it; break the `clear_emphasis` damage and the `exact` fallback on purpose (the GPU test must fail each time); then measure with `actions.py`.

## Disk

Drive C was under 21 GB from 07:25 to 08:03, and again from about 08:30 to the end of the slot (other streams' builds; 15.8 GB at 09:17 with 6 `rustc` of other streams). No cargo command started under 21 GB; the guard stopped one. At 07:40 I removed my stale `a19/bin-p1`, `a19/work-drag` and A17's finished proof pictures `p-*` from the scratch folder (675 → 457 MB). The proof below used the programs built before 08:30.

## Measurements

Actions on jetson (`a19/actions.py`, `a19/swaps.py`):

- "Swap" is the frame that installs the thread's scene, minus the headless wait.
- "Ready" is the time from the action to the thread's result. The headless run waits at a fixed frame about 500 ms after the action, so "≤ 500" means that the result was ready before that frame.
- Start program `a19/bin-start` against branch `a19/bin-p2` (`9e2ffa2b8` with timers that only print), back to back. RTX: runs start2 and p2b, 2 `rustc` beside. UHD 770: 6 `rustc` beside the start run, then 3 beside the branch run.

All times in ms, before → after:

| Action | RTX action frame | RTX swap | RTX ready | UHD action frame | UHD swap | UHD ready |
| --- | --- | --- | --- | --- | --- | --- |
| drop (move) | 205 → 168 | 26.2 → 10.6 | 1,128 → 758 | 170 → 156 | 32.7 → 11.5 | 800 → ≤ 592 |
| rotate | 310 → 281 | 25.3 → 11.7 | 1,253 → 687 | 284 → 282 | 22.2 → 10.6 | 736 → ≤ 510 |
| flip | 332 → 240 | 92.0 → 9.7 | 1,158 → 616 | 277 → 231 | 69.3 → 12.0 | 712 → ≤ 508 |
| undo | 315 → 208 | 62.5 → 9.3 | 1,331 → 570 | 234 → 220 | 44.3 → 11.8 | 625 → ≤ 500 |
| redo | 304 → 239 | 74.8 → 10.2 | 1,362 → 642 | 480 → 214 | 82.1 → 12.1 | 1,831 → ≤ 500 |
| lock | 278 → 229 | 109.9 → 9.6 | 1,005 → 659 | 477 → 242 | 108.9 → 11.1 | 952 → ≤ 500 |
| unlock | 236 → 410 | 113.1 → 7.5 | 1,122 → 642 | 238 → 205 | 124.5 → 10.0 | 932 → ≤ 508 |
| delete | 410 → 215 | 178.8 → 32.6 | 2,472 → 2,287 | 318 → 196 | 208.5 → 27.6 | 2,675 → 1,513 |
| undo of the delete | 585 → 695 | 203.3 → 29.9 | 3,147 → 1,689 | 341 → 540 | 194.2 → 21.2 | 2,004 → 1,145 |
| track delete | 140 → 137 | 187.6 → 39.8 | 3,734 → 2,093 | 153 → 130 | 174.8 → 19.2 | 3,163 → 1,520 |

Other RTX runs of the same programs, swap frames in table order: start 20.5, 25.2, 85.3, 57.9, 86.8, 117.9, 97.2, 155.2, 169.4, 179.4; branch (p2c) 12.1, 13.3, 13.0, 10.7, 12.2, 14.3, 13.3, 51.0, 35.9, 28.4. The action frame of an unlock varies between runs: 233.9 and 293 ms in the other branch runs.

Upload size: not measured in bytes. The upload CPU time (`Renderer::sync`) of the swap frame is under 1 ms for the move-type actions, and 1.1 to 1.6 ms for the deletes (RTX, p2c).

Swap frame parts, branch (RTX, p2b and p2c):

- `inherit_upload`: 0.1 to 0.4 ms (deletes: 1.2 to 5.9);
- `mark_board`: under 0.02 ms;
- `emphasize`: 0.5 to 1.0 ms (before: 5.5 to 12);
- net colours: 0.6 to 1.4 ms (deletes: 2.3 to 6.1; before: 5 to 10.6).

Thread parts (RTX, p2c): carry 80 to 400 ms, patch 190 to 490 ms, connect 230 to 260 ms (deletes: 930 to 1,210 ms, because the union of the flagged items is repainted), emphasis 4 to 7 ms, share 3 to 8 ms.

Drag of U21 (`loop.py drag 120`), frame CPU p50 / p95 / max, start → branch (the branch has no drag change), back to back:

- RTX: 10.13 / 18.10 / 29.65 → 11.00 / 18.57 / 21.39 ms (2 `rustc` beside);
- UHD 770: 10.62 / 18.18 / 21.37 → 10.43 / 16.79 / 22.30 ms (3, then 2 `rustc` beside).

Drag frame parts (branch timers, p50 / p95, RTX; UHD in brackets):

- move handler: 4.05 / 7.91 ms (3.71 / 6.99). Inside it: snap 2.28 / 6.08 (2.19 / 5.50), courtyard 0.84 / 1.05, ratsnest 0.67 / 0.93.
- view: 1.48 / 4.82 ms.
- canvas encode: under 2 ms.

The largest part is the snap (`grid::best_snap_on`): `board_anchors` in the box, and, near an anchor, the engine's `board.snap`. I made no cut, because no build was possible after 08:30.

## Proof

Programs built before 08:30; reference: start commit `5a525ef6d` (`a19/bin-start`).

- Pictures (`a19/proof/pxall.sh`: A14's `px2.sh` with the branch `pcb_snap` of the render tree): 60 pictures, 0 different pixels.
- `pcb_bench --digest` on 6 boards × 2 adapters: 12 of 12 equal.
- `pcb_bench --rebuild U21,1,0.5` on jetson: the patched scene's drawn digest equals a whole build's for the move and for the delete. Patch 147 to 160 ms, whole build 937 to 1,350 ms.
- App pictures (`a19/proof/snaps.py`, branch app `a19/bin-p2`):
  - RTX: 8 of 8 with 0 different pixels.
  - UHD 770: 7 of 8 with 0; `drag` differs by 130 pixels (167 against a second start run). Two runs of the start program differ by 236 pixels in `drag`.
  - `snaps_rest.py`: 3 of 3 with 0 on both adapters.
- `cargo test --profile perf -p kelvin-render`: 79 passed, 0 failed (78 at the start, plus the GPU test).
- A13's app test groups, run from the test program of `ca2b7cefc` with the env of `.cargo/config.toml`: 728 passed, 1 failed (`a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`, the known failure), 6 ignored.
- `cargo check --profile perf -p kelvin-render --lib --tests --examples` and `-p kelvin-app --lib --tests` passed at `9e2ffa2b8`. `cargo check --workspace --all-targets` did not run, because drive C was under the floor.
- Memory at rest on jetson (`a19/proof/mem.py`, RTX, 3 `rustc` beside): start 1,376 and 1,396 MB, branch 1,370 and 1,371 MB.

## Still over the bar (measured causes)

- Swap frame of a move-type action: 7.5 to 14.3 ms (RTX), 10.0 to 12.1 ms (UHD). Cause: the patched scene forces a whole board draw (`redraw_whole`), whose GPU time adds to the frame. The fix is the uncommitted `a19/damage.patch`.
- Swap frame of a delete, an undo of a delete and a track delete: 19 to 51 ms. Causes: the whole draw as above, `inherit_upload` 1.2 to 5.9 ms, net colours 2.3 to 6.1 ms (the net list changed, so the engine is asked again), and view 4.5 to 6.4 ms.
- Action frames: 130 to 695 ms. They hold the engine's commit (A16's area). The undo of a delete rose by about 100 to 300 ms, because `hand_over` paints the restored footprint's items into the shown scene on that frame (item 5). Timers for its parts are in `a19/probes4.patch` but were not built.
- Thread result of a delete: 1.1 to 2.3 s. Causes: `connect` repaints the union of the flagged items (930 to 1,210 ms), the patch takes 350 to 490 ms, and the carry 270 to 330 ms.
- Drag frame: p50 10.4 to 11.0 ms. Largest part: the snap, 2.2 to 2.3 ms p50 and 5.5 to 6.1 ms p95.
- Resize on the RTX card at a low clock: the exact frame at rest costs 11.1 to 12.9 ms, once per resize.
