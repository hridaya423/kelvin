# Progress: the frame of an edit, part 4 (stream `speed-edit-frame-4`, item A24)

Branch `speed/edit-frame-4` (from `dev` `2639494d6`), worktree `t3-49c8cbfc-57db89440e05c858`. Start 2026-11-30 13:57, time limit 5 hours. Board: jetson-agx-thor-baseboard, a fresh copy for each run.

Build directory `D:/kelvin/build/target-speed-ui`, profile `perf` only. Scratch `C:/kelvin-build/tmp-speed-ui` (my files in `a24/`). Run output under `D:/kelvin/build/run-speed-ui`.

## Tools (`C:/kelvin-build/tmp-speed-ui/a24/`)

- `bd.sh <cargo args>`: the cargo guard for drive D (prints the free space and the cargo and rustc counts; 590 s limit).
- `D:/kelvin/build/run-speed-ui/a24/bin-start/`: `kelvin-app`, `pcb_bench`, `pcb_snap` of the start commit `2639494d6`. `D:/kelvin/build/run-speed-ui/a24/bin-end/`: the same three programs of `6e5494bd1`. The scripts name them under `a24/`; set `APP` or edit the path.
- `actions.py <adapter> <tag> [snap]` (A21's script; `SAVE=1` adds Ctrl+S, `KEEP=1` keeps the board folder), `table.py <tag-adapter>...` (action, swap and ready columns, as in part 3), `loop.py` (the drag of U21).
- `probes.py [undo]` plus `probes_extra.py`: temporary timers (`kprobe <name> <ms>`), never committed.
- `proof/`: `pxall.sh` (60 pictures), `dg.sh` (12 digests), `snaps.py` (`ONLY=<case>` runs one case; the case `edit-click-redraw` is mine and has no start picture), `mem.py`.

## Changes

1. Item 1 (`26a0bd6f4`). The renderer draws an edit in place only while the estimated cost of its damage fits the part budget: `in_place_fits` compares `full_ms × damaged area` with `budget_ms × screen area`. Otherwise the frame takes the split or the whole path. The units, the whole-draw estimate and the budget are now computed before the in-place block. New GPU test `an_edit_whose_damage_costs_more_than_a_part_is_drawn_split_and_rests_on_a_whole_draw` (`crates/render/src/headless.rs`): a wide edit keeps the frame before the edit and then rests on a whole draw; a small edit is drawn in place and equals a whole draw. Break check: with the fit forced to `true`, the test fails.
2. Item 2 (`0de8b380a`, cut back in `6e5494bd1`). A key edit runs in two frames. Frame A runs the engine command and marks the event `live_only` (no view rebuild). The refresh (document, scene repaint, upload) waits in `State.edit_tail` and runs in the `poll` of the next frame (frame B). Each key, press, move, secondary press, `refresh_parts`, `engine_apply_calls` and `history_apply` first finishes a waiting tail, so the order of commands stays exact. Deferred: undo, redo, delete, rotate, flip and lock from a key (`edit_tail::defers`). Headless runs without a waker or before the first frame refresh at once, so `--scene` paths stay deterministic.
3. Item 3 (`0568c210f`). `Scene::first_hit` stops at the first accepted shape. `construction::hover_batch` uses it with its filter. The existing hit-test test also checks `first_hit` against a test of every shape. The gain is under the noise of the drag measurement.
4. The deferral of the drop of a drag was in `0de8b380a`; `6e5494bd1` removes it again (see "The edit-click difference").

## Decisions

- **No worker thread for the engine.** The view (`view(&State)`) reads `s.engine` directly at 864 sites. A worker that owns the engine needs a read copy for the UI. The design is behind an `Arc` only for the board (`board_snapshot`). The schematic and the undo stacks are not, so a read copy costs a deep clone per command (more than the 20 MB at rest, and more time than the command), or an engine change that puts the schematic and the undo stacks behind `Arc`. That engine change is outside my paths. Instead, the deferral splits one long frame into two shorter ones with the same order of commands. Prerequisite for a later worker: the schematic and the undo stacks behind `Arc`, and the view reading a snapshot in place of `s.engine`.
- **No busy state.** The worst frame is now under 100 ms for every action except one: the undo of a delete on the RTX card (frame B 93–111 ms). A busy state that shows in the same frame as the work would not be seen. It needs the worker.
- **The drop is not deferred** (`6e5494bd1`). With the deferral, the UHD `edit-click` snapshot differed in 10 to 40 % of runs. Without it, 15 of 15 runs were equal (details below).

## The edit-click difference (found and removed)

With `0de8b380a`, the UHD `edit-click` snapshot differed from the start picture in about 10 to 40 % of runs (2,107 to 3,397 pixels; pads of some nets and part of a GND disc brighter, at the click points). The RTX card was clean (8 of 8). The start program was clean (0 of 8, also under CPU load). A trace of the renderer's path decision for each frame (in place, split, whole, lit slots, damage count) was equal in a normal and an odd run (68 lines each, no difference), so the cause is in the data that reaches the scene, not in the draw path. The same program with only the drop's deferral switched off: 15 of 15 runs clean. With `6e5494bd1`: 10 of 10 runs clean. The cause in the data was not found; the drop refreshes in its own frame, as at the start.

## Action frames, start against end

Times in ms. "Action" is the worst frame within 300 ms of the action (headless waits removed), "swap" is the frame that installs the thread's scene, "ready" is the time from the action to the thread result (`≤ N`: ready at the fixed frame N ms after the action). The time to the first visible change is the end of frame B: frame A plus frame B, about the same as the one frame at the start. The gain of the deferral is the worst single frame: pan, zoom and hover get a frame between A and B. The time to the final picture is the "ready" column.

Quiet machine (0 cargo or rustc processes beside), program `0568c210f` (the drop still deferred; the key paths equal the end state), back to back with the start program. Each end cell is the worst frame of A or B.

| Action | RTX start | RTX end | UHD start | UHD end |
| --- | ---: | ---: | ---: | ---: |
| drop | 41.5 | 29.7 (now not deferred) | 48.7 | 34.1 (now not deferred) |
| rotate | 44.3 | 39.4 | 43.6 | 28.9 |
| flip | 59.7 | 50.2 | 61.1 | 43.3 |
| undo | 52.9 | 46.6 | 43.6 | 40.8 |
| redo (palette, not deferred) | 45.6 | 41.8 | 62.5 | 78.8 |
| lock | 70.8 | 48.0 | 63.1 | 47.0 |
| unlock | 65.9 | 45.5 | 72.1 | 46.3 |
| delete U21 | 53.0 | 39.5 | 83.0 | 70.6 |
| undo of the delete | 124.4 | 93.4 | 93.2 | 70.0 |
| track delete | 60.6 | 26.1 | 41.7 | 21.1 |

Frames A and B of that end run, from the timers: rotate 20.6 / 39.4 (RTX), 23.2 / 28.9 (UHD); flip 19.8 / 50.2, 20.3 / 43.3; undo 12.2 / 46.6, 11.8 / 40.8; lock 20.1 / 48.0, 19.4 / 47.0; unlock 24.4 / 45.5, 26.0 / 46.3; delete 19.6 / 39.5, 23.1 / 70.6; undo of the delete 44.5 / 93.4, 44.9 / 70.0; track delete 25.7 / 26.1, 21.1 / 20.4.

Final program `6e5494bd1`, back to back with the start program, 16:45–16:46, 5 cargo or rustc processes of other streams beside (noisy). Each cell is action / swap / ready.

| Action | RTX start | RTX end | UHD start | UHD end |
| --- | --- | --- | --- | --- |
| drop | 68.4 / 13.1 / 667 | 44.1 / 9.0 / 689 | 53.0 / 12.2 / ≤ 592 | 52.1 / 12.8 / ≤ 592 |
| rotate | 66.0 / 13.5 / ≤ 508 | 39.8 / 14.4 / 531 | 48.5 / 15.8 / ≤ 508 | 30.4 / 16.3 / ≤ 517 |
| flip | 72.6 / 10.4 / ≤ 508 | 60.5 / 11.6 / ≤ 517 | 66.6 / 12.5 / ≤ 508 | 56.0 / 12.2 / ≤ 517 |
| undo | 59.0 / 12.6 / ≤ 500 | 40.1 / 12.8 / ≤ 508 | 60.7 / 13.3 / ≤ 500 | 49.9 / 11.6 / ≤ 508 |
| redo (palette) | 60.4 / 11.0 / ≤ 500 | 60.8 / 14.4 / 503 | 64.8 / 11.3 / ≤ 500 | 71.9 / 11.6 / ≤ 500 |
| lock | 85.5 / 13.7 / ≤ 500 | 51.4 / 12.5 / ≤ 508 | 76.8 / 12.0 / ≤ 500 | 58.4 / 14.6 / ≤ 508 |
| unlock | 72.5 / 13.2 / ≤ 508 | 52.7 / 11.9 / ≤ 517 | 78.9 / 12.2 / ≤ 508 | 48.2 / 14.8 / ≤ 517 |
| delete U21 | 72.2 / 12.3 / 700 | 35.8 / 10.0 / 708 | 64.3 / 9.1 / 519 | 74.6 / 10.7 / 536 |
| undo of the delete | 182.5 / 14.7 / 736 | 110.7 / 17.1 / 764 | 132.7 / 12.9 / 590 | 92.4 / 16.6 / 683 |
| track delete | 89.6 / 9.8 / 690 | 49.5 / 9.2 / 741 | 42.7 / 19.9 / ≤ 508 | 28.7 / 10.8 / 539 |

The deferral adds one frame (8 to 17 ms) to "ready".

### Item 1, the UHD swap frame after a delete

The swap frame after a delete and after its undo on the UHD card: start 28.4 and 18.0 ms (quiet run), 9.1 and 12.9 ms (noisy run); end 29.3 and 30.7 ms (quiet run), 10.7 and 16.6 ms (noisy run). The rule of change 1 is in place and tested, but it did not cut this frame: the timers put the damage draw at about 5 % of it. Its parts on the UHD card: view 4.5–9.5 ms, scene sync 7.6 ms, render CPU 9.3 ms, `install_board` 4.2 ms. The 35–52 ms of the brief did not occur in my runs; the frame varies between 9 and 31 ms on both programs.

## Commands that still run on one frame

- The engine part of every command (frame A): `apply_batch` 11–30 ms; the engine undo of a delete 50–61 ms.
- The drop of a drag (both parts in one frame; see "The edit-click difference").
- Redo from the palette, and every edit from a menu, the inspector, a dialog or a tool other than the drag.
- Every edit outside the board view.

Parts of frame B (RTX timers, 6 compilers beside): repaint 7–35 ms (`update_items`: parallel paint 0.5–19 ms, placement 5–16 ms; no copy-on-write clone of the item lists), document rebuild 1–19 ms, scene sync 1–15 ms, render 1–8 ms. In the undo of a delete, `show_items` of the restored footprint takes 38–72 ms (`hand_over` → `h_show`); it is the largest single part left.

## The drag frame (item 3)

U21 on jetson, 120 frames. RTX timers, p50 / p95 in ms, program `0568c210f`:

| Part | p50 | p95 |
| --- | ---: | ---: |
| `move` handler (all) | 3.70 | 7.09 |
| snap (`best_snap_on`) | 2.26 | 5.65 |
| – anchors | 0.63 | 3.44 |
| – engine anchor | 0.52 | 1.04 |
| – hover batch | 1.15 | 1.36 |
| shades | 1.32 | 1.53 |
| view | 1.34 | 4.21 |
| render (CPU) | 0.44 | – |
| not timed (Rune layout and paint) | about 4.4 | – |

The anchors run twice per frame: once in the move handler and once in `cursor_view::view` through `pointer_snapped`. The p95 of the anchors (3.44 ms) is the largest named spike.

Whole drag frame, CPU ms, p50 / p95: RTX start 8.89–10.25 / 14.2–17.4, end 7.82–9.68 / 12.6–16.8 (several runs each, quiet machine). UHD start 11.22 / 16.77, end 11.46 / 17.18 (another kelvin-app ran beside). The change is inside the noise.

Not done: the index of the candidates of the items that do not move (built at drag start), the second snap in `cursor_view`, and the allocations of the view build.

## Proof (program `6e5494bd1` against `2639494d6`)

| Check | Result |
| --- | --- |
| snaps.py, RTX | 8 of 8 pictures, 0 different pixels |
| snaps.py, UHD | 7 of 8 with 0 pixels; `drag` 386 pixels (not repeatable: two runs of the start program differ by 363, two of an end program by 394) |
| UHD `edit-click`, 10 runs | 0 different pixels in all 10 |
| Action script end picture | 0 different pixels on both adapters |
| Saved files after Ctrl+S | 24 project files per adapter; equal except `power.kicad_sch` line 11,329 (the known uuid). The `.history` git files differ by commit time and hash. |
| Test of fast repeated input | `edits_sent_before_the_last_one_ends_leave_the_board_and_the_history_of_edits_run_one_at_a_time` (`crates/app/src/shell/edit_tail_tests.rs`): 9 steps on pic_programmer, sent without a refresh in between, against a run that refreshes at once; equal board text, drawn footprints, components, selection and undo depth, and equal board and footprints after each undo. Break check: with `finish_edit` that drops the refresh, the test fails. |
| px (60 pictures) | 0 different pixels in all 60 |
| Scene digests | 12 of 12 equal |
| `cargo test --profile perf -p kelvin-render` | 81 passed, 0 failed (80 at the start plus the test of change 1) |
| `cargo test --profile perf -p kelvin-app --bin kelvin-app` | 1,527 passed, 1 failed (the known `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`), 24 ignored |
| Engine `core::` and snap tests | 841 passed, 0 failed, 2 ignored |
| `cargo check --profile perf --workspace --all-targets` | passes (7 warnings in `kelvin-engine` tests, which this branch does not change) |
| `comments` | 0 forbidden in 0 files |
| Memory at rest, jetson, RTX | start 1,401 and 1,393 MB, end 1,388 and 1,379 MB (6 cargo or rustc processes beside) |

## Frames still over the bar

All frames of an action are over 8.33 ms (RTX) and 16.7 ms (UHD). Frame A holds the engine command (11–61 ms). Frame B holds the repaint, the document rebuild and the upload (parts listed above). The drag is over 8.33 ms at p50 on the RTX card in most runs; its parts are in the drag table. The next cuts, largest first: `show_items` in the undo of a delete (38–72 ms), the engine apply (11–30 ms), the repaint placement (5–16 ms), the document rebuild (up to 19 ms), and the second snap of the drag.

## For the orchestrator

- Merge order: no conflict with `dev` is expected outside `crates/app/src/shell` and `crates/render/src/renderer/frame.rs`.
- `0de8b380a` has the message "WIP deferred refresh"; its content is described in change 2 and cut back in `6e5494bd1`.
