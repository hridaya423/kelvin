# Progress: the frame of an edit, part 3 (stream `speed-edit-frame-3`, item A21)

Branch `speed/edit-frame-3` (from `dev` `20ce04136`), worktree `t3-33797968-3df9a0fc59906103`. Start 2026-11-30 10:42, time limit 4 hours. Board: jetson-agx-thor-baseboard, a fresh copy for each run.

Build directory: `C:/kelvin-build/target-speed-gpu` until 11:21, then `D:/kelvin/build/target-speed-ui` (profile `perf` only; see "For the orchestrator"). Scratch `C:/kelvin-build/tmp-speed-gpu` (my files in `a21/`).

## Tools (`C:/kelvin-build/tmp-speed-gpu/a21/`)

- `b.sh <cargo args>`: A19's cargo guard for this worktree (stops under 21 GB free on drive C, prints the `rustc` count, 590 s limit). `bd.sh <cargo args>`: the same for the build on drive D (stops under 60 GB free on drive D).
- `bin-start/`: `kelvin-app`, `pcb_bench`, `pcb_snap` of the start commit `20ce04136`. `bin-end/`: the same three programs of the end state.
- `actions.py <adapter> <tag> [snap] [end s]` (A13's script, work folder `a21/work`; `SAVE=1` adds Ctrl+S, `KEEP=1` keeps the board folder), `table.py <tag-adapter>...`: action frame (worst frame within 300 ms of the action, headless waits removed), swap frame (the frame that installs the thread's scene, minus the headless wait) and thread result ("ready": time from the action to the result; `<= N` means that the result was ready at the fixed frame N ms after the action).
- `loop.py drag 120`: the drag of U21, frame CPU per frame.
- `probes.py [undo]`: temporary timers (`kprobe <name> <ms>` on stderr), never committed. `breaks.py <clear|exact|flags> <break|mend>`: the break checks.
- `proof/`: `pxall.sh` (60 pictures), `dg.sh` (digests), `snaps.py`, `mem.py`.

## Changes

1. A19's `damage.patch` applied without conflict. `Pool::inherit` returns whether its ranges are exact; `Scene::inherit_upload` keeps the slot damage only when every pool is exact and the images and palettes are equal; `clear_emphasis` damages each slot that it clears; `patched` no longer forces a whole draw.
2. `BoardScene::update_items` paints the items in parallel (as `patched` and `show_items` do) and then rewrites or re-places them in item order. It replaces `update_item` in `Pcb::repaint` (action frame), `Pcb::connect` (thread) and `set_selected_footprints`. The painting reads only the board, the inputs and the view, so the result equals the serial loop.
3. `Pcb::connect` repaints only the pads and vias whose `(uuid, layer)` flag differs between the old and the new inputs (symmetric difference), not the union of both flag sets. The painting depends on the inputs only through that set, and every paint of the scene used the old inputs, so the other items keep equal bytes.
4. The free list of a pool is a map from length to starts (`BTreeMap<u32, Vec<u32>>`). A re-placed item takes the smallest free range that fits, without a walk over the whole list. The order of the choice differs from the old first-fit walk, so the slot places differ, but the drawn content does not (digest and pixel proofs below).
5. `model::kept_components` replaces `same_components`. When the footprints keep their uuid and path, the kept list is updated in the rows whose reference, value or footprint id changed (row k is footprint k, as `components` builds it). New test `a_footprint_value_edited_on_the_board_updates_its_row_of_the_kept_component_list`.
6. Split of a whole draw: `parts = ceil(full / budget)` (was `round`), also for the parts left. A draw estimated between 1 and 1.5 budgets was one frame over the budget; it now takes two parts. This is the resize case at a low clock (estimate 10–12 ms against a part budget of about 7.3 ms on the RTX card).
7. `Scene::hit_test` skips a shape whose bounds (widened by the reach and 2 nm) do not hold the point, before the exact shape test. New test `a_hit_test_finds_the_shapes_that_a_test_of_every_shape_finds` (a grid of shapes and points, slop 0, 2,500 and 14,000 nm, against a test of every shape).

Removed again: spare room in the pools (`with_room`, `keep_room`). It cut the allocation of the first re-placement after an edit (rotate: 6.9 to 2.8 ms), but it cost 13 to 38 MB at rest on jetson, over the 20 MB limit (measurements below).

## Decisions

- Item 6, track list chunks: not done. The track list has more than 40 sites; the brief says to do it only under about 40.
- Item 6, component list: done (change 5).
- Item 3, undo of a delete: timers measured (below). The action frame holds `hand_over` (65 ms) and the document rebuild (24 ms); no change in this slice brought it under the bar.
- Item 4, the thread result after a delete: done (changes 2 and 3).
- Item 5, the drag: the snap's hover hit test was the largest part (1.1 to 1.3 ms of 2.6 ms); change 7. The snap result is KiCad's: the same shapes are found (test of change 7), and the snaps tests pass.
- Item 7, resize at a low clock: change 6.

## Start state (dev `20ce04136`, the joined state of A19 and A20)

Measured 10:50–10:52, 1 `rustc` of another agent beside each run. Times in ms.

| Action | RTX action | RTX swap | RTX ready | UHD action | UHD swap | UHD ready |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| drop (move U21) | 42.9 | 10.7 | 846 | 42.7 | 8.9 | ≤ 592 |
| rotate | 57.6 | 11.7 | 679 | 55.8 | 12.6 | 520 |
| flip | 71.1 | 10.3 | 680 | 68.6 | 10.8 | ≤ 508 |
| undo | 57.7 | 13.2 | 664 | 54.6 | 10.2 | ≤ 500 |
| redo (palette) | 66.7 | 10.1 | 635 | 63.4 | 10.6 | ≤ 500 |
| lock | 88.5 | 12.2 | 654 | 75.1 | 10.9 | ≤ 500 |
| unlock | 81.8 | 11.5 | 641 | 64.8 | 11.3 | ≤ 508 |
| delete U21 | 63.0 | 27.0 | 1,809 | 58.9 | 30.3 | 1,301 |
| undo of the delete | 137.4 | 22.3 | 1,587 | 102.4 | 21.7 | 997 |
| track delete | 46.0 | 23.6 | 2,072 | 41.8 | 31.7 | 1,463 |

## End state against start, back to back

Start program `bin-start` and end program `bin-end`, one run each, one after the other, 13:41–13:45. Beside them: 1 to 2 `rustc` processes of other agents (RTX), 1 (UHD). Each cell is action / swap / ready, in ms.

| Action | RTX start | RTX end | UHD start | UHD end |
| --- | --- | --- | --- | --- |
| drop | 43.9 / 10.3 / 869 | 42.9 / 9.1 / 703 | 53.4 / 13.8 / ≤ 592 | 55.2 / 10.3 / ≤ 592 |
| rotate | 51.6 / 10.9 / 791 | 53.4 / 15.3 / ≤ 508 | 73.1 / 10.8 / 540 | 57.0 / 16.5 / ≤ 508 |
| flip | 114.5 / 11.6 / 617 | 61.6 / 9.0 / ≤ 508 | 78.5 / 11.2 / ≤ 508 | 76.7 / 11.2 / ≤ 508 |
| undo | 64.1 / 13.1 / 626 | 55.7 / 13.7 / ≤ 500 | 60.8 / 11.0 / ≤ 500 | 61.5 / 13.7 / ≤ 500 |
| redo (palette) | 59.9 / 8.0 / 1,192 | 53.3 / 11.1 / ≤ 500 | 57.6 / 12.9 / ≤ 500 | 57.4 / 8.5 / ≤ 500 |
| lock | 74.2 / 10.5 / 639 | 65.6 / 9.8 / ≤ 500 | 83.1 / 11.7 / ≤ 500 | 67.0 / 10.2 / ≤ 500 |
| unlock | 69.8 / 11.2 / 649 | 60.8 / 11.3 / ≤ 508 | 66.8 / 10.9 / ≤ 508 | 63.4 / 8.5 / ≤ 508 |
| delete U21 | 71.8 / 33.0 / 1,724 | 63.2 / 9.1 / 682 | 56.1 / 20.8 / 1,489 | 97.1 / 41.6 / ≤ 508 |
| undo of the delete | 119.0 / 24.0 / 1,502 | 129.8 / 12.2 / 665 | 139.4 / 27.1 / 1,269 | 136.2 / 50.7 / ≤ 508 |
| track delete | 39.8 / 25.7 / 1,836 | 48.1 / 8.5 / 652 | 37.9 / 24.1 / 1,501 | 34.6 / 22.3 / ≤ 508 |

A second pair (12:55–12:57, with the spare room still in, Ctrl+S at the end, 1 to 6 `rustc` beside) gave the same shape: ready after a delete 1,818 → 747 ms (RTX), 1,340 → 635 ms (UHD); after a track delete 1,870 → 765 ms (RTX), 1,716 → 581 ms (UHD); UHD swap of the delete 31.2 → 34.7 ms and of the undo of the delete 19.5 → 52.3 ms.

Summary:

- Thread result: after a delete, an undo of a delete and a track delete it is 2.2 to 2.8 times faster on the RTX card (1,502–1,836 → 652–682 ms) and ready at the first fixed frame on the UHD 770 (1,269–1,501 → ≤ 508 ms). After the other actions: ≤ 508 ms on both adapters.
- Swap frame: after a delete and a track delete on the RTX card 24–33 → 8.5–12.2 ms. Regression on the UHD 770: the swap frame of the delete and of the undo of the delete is 35–52 ms (was 20–31 ms). See "Still over the bar".
- Action frame: inside the run-to-run spread (the same action differs by up to 50 ms between two runs of one program).

## Drag frame (U21, `loop.py drag 120`, frame CPU in ms)

| | p50 | p95 | max | beside |
| --- | ---: | ---: | ---: | --- |
| RTX start | 12.13 | 29.87 | 39.24 | 4–5 compilers |
| RTX end | 9.99 | 16.40 | 17.66 | 4–5 compilers |
| UHD start | 11.55 | 18.49 | 24.33 | 2 |
| UHD end | 11.17 | 21.24 | 92.48 | 2 |

The UHD max of 92.48 ms is one frame; the p50 equals the start.

Parts at the start (RTX, p50, timers): all 4.1–4.2 (the move), snap 2.6 (anchors 0.68, engine 0.55, hover 1.3, of which the hit test 1.1–1.3: entries 0.3, the loop over the shapes 0.8), shades 1.3–1.5, view 1.5, render 0.5. Change 7 removes most of the loop over the shapes: the hit test now runs the exact shape test only on shapes whose bounds hold the point. The parts after the change were not timed again; the p50 of the whole frame fell 2.1 ms on the RTX card.

## Resize (`pcb_bench <jetson> --resize 20 --grow --split`, GPU ms)

Start and end programs back to back, 13:50–13:54, 1 `rustc` beside.

| | gesture frames p50 / max | exact after | exact frames max / sum |
| --- | --- | --- | --- |
| RTX start, run 1 | 2.00 / 2.18 | 1 frame | 0.02 / 0.02 |
| RTX start, run 2 | 0.05 / 0.05 | 1 frame | 10.23 / 10.23 |
| RTX end, runs 1 and 2 | 2.00 / 2.17–2.28 | 1 frame | 0.02 / 0.02 |
| UHD start, 3 runs | 0.43–0.46 / 0.48–0.51 | 4 frames | 14.92–15.09 / 48.2–48.8 |
| UHD end, 3 runs | 11.52–11.87 / 12.24–13.39 | 4 frames | 10.84–11.64 / 35.7–38.7 |

The start program sometimes draws the exact board in one frame after the gesture (RTX run 2: 10.23 ms, over the bar). With `ceil`, the draw is split in parts, and the gesture frames draw those parts, so the exact board is ready when the gesture ends. The largest frame falls from 10.23 to 2.28 ms (RTX) and from 15.09 to 13.39 ms (UHD). The gesture frames on the UHD 770 do more GPU work (0.4 → 11.9 ms each), but they stay under 16.7 ms. A test build of the end state with `round` in place of `ceil` gave the start numbers again (UHD gesture 0.44–0.47 ms, exact max 15.11–16.23 ms), so the change comes from `ceil`.

## Measured parts (timers, RTX)

- Rotate action frame: repaint 17–20 ms (paint 2 ms in parallel; 530 of 675 items do not fit their old place, so release 2.5–3.7 and place 7–15 ms), refresh 25 ms, sync 8–11 ms (pools 2.5–3.6, the sort of a layer of 240,000 shapes up to 3.3 ms), render 6 ms, view 1.6 ms.
- Swap frame of a move: inputs 2, poll 0.6, view 1.5, sync 1.2, render 3–4 (in place: 48,706 damage entries, 1 region, 5 % of the screen), about 5 ms not timed (Rune and the UI).
- Undo of a delete, action frame: `hand_over` 65 ms (hide 3.7, added items 7.7, show 53), document 24 ms.
- Undo of a delete, swap frame: inputs 6.1, view 3.7, sync 9.8, render 11.7 (36,720 damage entries).
- Thread: carried 82–333, rebuilt 320–373, connectivity 66–117 ms; changed flags 0–3,131.

## Proof (end state against start `20ce04136`)

- `px` (`proof/pxall.sh`): 60 of 60 pictures with 0 different pixels (both adapters; run before and after the removal of the spare room).
- `pcb_bench --digest`: 12 of 12 equal (6 boards × 2 adapters; run before and after the removal of the spare room).
- `snaps.py`: RTX 8 of 8 cases with 0 different pixels. UHD 7 of 8 with 0; the drag snapshot has 259 different pixels, and two runs of the start program differ by 121 pixels in it (not repeatable, as the brief says).
- Action script end state (`--snap` at 16 s, both adapters): 0 different pixels.
- Files saved with Ctrl+S after the action script: byte-identical on both adapters, except line 11,329 of `power.kicad_sch` (a random uuid, known). The local history (`.history`) differs: its autosave runs on the wall clock, so the start run on the UHD card made one more autosave commit after the track delete.
- Break checks (each one fails its test when broken and passes when mended):
  - `clear_emphasis` without damage: the GPU test of the patched scene fails.
  - `inherit_upload` always exact: the GPU test fails (the test now hides `400..800` at frame 2, so a kept damage list misses shapes).
  - The hit-test margin made smaller: `a_hit_test_finds_the_shapes_that_a_test_of_every_shape_finds` fails.
  - Changed flags only (intersection in place of the symmetric difference): no test fails on pic_programmer, because its flags never change a picture. A test for it was written and removed: it failed for a correct program too. The proof for change 3 is the argument above and the end-state pixel proof on jetson (up to 3,131 flags change there).
- `cargo test --profile perf -p kelvin-render`: 80 passed (79 at the start, plus the hit-test test).
- App test groups (`move snap select pick click drag save autosave history props group board stage inspector undo connect ratsnest kiway vcs footprint component net rebuild`): 807 passed, 1 failed (the known `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`), 7 ignored.
- Engine tests `core::` and `snap`: 841 passed, 0 failed, 2 ignored.
- `cargo check --profile perf --workspace --all-targets`: passes; no warning in a changed file.
- `comments` (`xtask comments`, built in `perf`): 0 forbidden in 0 files.
- Memory at rest on jetson (RTX, `mem.py`, 2–3 `rustc` beside), 5 pairs: start 1,362–1,369 MB (median 1,366), end 1,367–1,390 MB (median 1,380): +14 MB median, within 20 MB. With the spare room in: +28 to +38 MB; with a room of 1/64: +25 MB.

## Still over the bar (8.33 ms RTX, 16.7 ms UHD)

- Action frames, 43 to 140 ms on both adapters. The repaint and the document refresh run on the frame of the action (rotate: repaint 17–20 ms, refresh 25 ms, sync 8–11 ms). The undo of a delete adds `hand_over` (65 ms), which paints the restored footprint's items into the shown scene.
- Swap frames of move-type actions: 8.5 to 16.5 ms on both adapters. About 5 ms is outside the timed parts (Rune and the UI); render 3–4, view 1.5.
- Swap frame of a delete and of the undo of a delete on the UHD 770: 35 to 52 ms (regression from 20 to 31 ms). Cause: with more than 64 damage rectangles (36,720 entries for the undo of a delete), `merge_regions` joins them into one rectangle, and the in-place draw repaints that rectangle in one frame. The start program drew the whole board instead, split over several frames on this adapter. On the RTX card the in-place draw is faster (24–33 → 8.5–12.2 ms). The fix to try next: draw in place only while the estimate of the whole draw times the share of the screen in the damage regions stays under the part budget; else take the split whole draw. It needs a GPU test that fails when the choice is broken.
- Drag frame: p50 10.0 ms (RTX) and 11.2 ms (UHD); the RTX p50 is still over 8.33 ms.

## For the orchestrator

- Drive C under 21 GB from 10:51 (first refused cargo command, 20.2 GB) to 11:21 (19.6 GB). At 11:21 the build moved to `D:/kelvin/build/target-speed-ui` (rule 33; drive D 105 GB free; the folder holds A20's `perf` build). Drive C stayed at 15 to 18 GB free until the end.
