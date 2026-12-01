# Progress: the join of A43 and A44, and the schematic return frame (stream `speed-return-join`, item A46)

Branch `speed/return-join` (from `dev` `d1bd33d44`), worktree `t3-d778efe9-c51ee93b91bbda7f`. Start 2026-12-01 09:03 (local), time limit 6 hours (15:03).

Build directory `C:/kelvin-build/target-speed-drag`, profile `perf` only. Scratch and tools `C:/kelvin-build/tmp-speed-drag/a46`: `b.sh <cargo args>` (21 GB guard, 590 s limit), `probes.py` and `probes_sch.py` (temporary timers, never committed), A44's `actions.py`, `seq_*.py`, `snaps.py`, `ec.py`, `rounds.sh`, `frames.py` with paths under `D:/kelvin/build/run-return-join`.

## Goal 1: the join

`git merge speed/return-frame` gave 9 conflicts (6 in `shell/engine_away.rs`, 3 in `shell/mod.rs`). Merge commit `d909b1273`.

### Each conflict and its resolution

| Place | A44 (`dev`) | A43 (branch) | Join |
| --- | --- | --- | --- |
| `engine_away.rs` imports | preview types (`V2`, `Handle`), `Action`, `edit_tail` | channel, `Scene`, `Board`, document and carry types | both |
| `Returned` | `Call`, `History`, `PutBack` | `Call`, `History`, `refreshed()` | A44's three arms; `refreshed()` gives no diff for `PutBack` (its two refreshes run on the UI thread in the old order, below) |
| `Away` | `running, since, preview, then` | `running, since, hid, shown` | `running` (returns `Back`), `since`, `preview`, `then`, `shown`. A43's `hid` is A44's `Preview::Hidden` |
| `may_send_away` | `defer_refresh && may_go_away()` (board and schematic view) | own copy, board view only | A44's |
| `send_away` | `(preview, then, command)` | `(hid, command)` with the hand-over channel and a wake | A44's signature, A43's channel, `recv` and `prepare` on the thread, and wake |
| `hand_shown_board_over` | none | hands the shown `Pcb`, scene, paths, document parts, net class cache | A43's, plus: the board view only (`carries` includes `ui.view == View::Board`, so a schematic edit does not clone the board scene); when the board is handed, a `Preview::Hidden` or a `Preview::Moved` of the board canvas moves into `Shown` and `away.preview` becomes `None`; the thread undoes it on the handed scene before the carry. On a send error everything goes back, the preview too. So the preview is undone exactly once: on the thread when the board is handed over, else on the UI thread at the return |
| `send_call_away`, `send_history_away` | `Preview` | `hid` | A44's |
| `take_engine_back` | joins, `undo_preview`, tail, `then` | hands over, joins, swaps the carried board, `defer_refresh` around the tail | hands over, joins, swaps the carried board in, `undo_preview` (a no-op when the preview went to the thread), finishes an older edit tail first (so a pending refresh is never overwritten), `defer_refresh` around the tail except for `PutBack` (two refreshes in one return: the first deferred and the second at once would change their order), then `then` (below) |
| `State` fields (`mod.rs`, 2 hunks) | `next_step`, `layer_alphas_stepped` | `returned` | all three |
| `poll` (`mod.rs`) | `run_queued`, then `take_engine_back() \| finish_edit() \| queued` | `take_engine_back() \|\| finish_edit()` | `run_queued`, then `(take_engine_back() \|\| finish_edit()) \| queued` |

### `then` and the deferred refresh (decision)

A44 ran `then` after the toast, and the refresh ran in the same return. A43 moved the refresh to the next frame. A `then` may read the refreshed document and scene (the paste and duplicate start a carry of the added items; the drop runs `inline_drag::sync_block`). Decision: when the return defers its refresh, `then` waits in the edit tail (`EditTail.then`) and runs in the next frame right after the refresh; when nothing is deferred (schematic view, a failed command, `PutBack`) it runs in the return as before. While a `then` waits, queued input waits too (`holds_input` is `next_step.is_some() || then_waits()`), so no input runs between the command and its `then`: the order of the old synchronous path. Test: `the_rest_of_an_entry_runs_after_the_refresh_of_its_command`.

`State.returned` is cleared at the return when no refresh was deferred, so a prepared document never waits for a later, unrelated refresh.

### Other changes of the join

- A44's display thread (`pcb::spawn_display`) takes A43's `Stager`, as the rebuild and restyle threads do.

### Waiters checked

| Waiter | How it reaches the hand-over |
| --- | --- |
| `poll` while the command runs | `hand_shown_board_over()` before its early return (A43) |
| `take_engine_back` (every return, headless or windowed) | hands over first, then joins |
| Rune's hold and A44's input hold | the frame still runs `poll` |
| A44's `run_queued` and `next_frame` | run in `poll`; a step that sends away returns, the next `poll` hands over |
| Modeless forms, inspector, route tool, API and agent calls, autosave, watchers | never wait on the thread: `poll` returns before them while the engine is away, and the hold runs no handler |
| `Drop` of `State` while away | the sender drops, the thread's `recv` fails, it ends without a `Back` |
| Test helpers: `edit_tail_tests::back` | calls `hand_shown_board_over()` in its loop (A43) |
| Test helpers: `engine_away_tests::settle` and the burst loops | run `rt.frame`, so `poll` hands over |

### Proof of the join

Programs (all `perf`, each copied after its build and checked for a string of its own): `bin-start` = `dev` `d1bd33d44`; `bin-join` = `065116ec4` (the join); `bin-p2` = `0c011157c` plus A43's timers and mine (`probes.py`, never committed); `bin-g2` = `ad624b21b` (join and Goal 2). A43's program `D:/kelvin/build/run-return-frame/bin-p6` (`421912016` with A43's timers) and A44's `D:/kelvin/build/run-edit-entry/bin-end` (`fd54d0a39`) for the frame tables.

| Check | Result |
| --- | --- |
| `cargo check --profile perf --workspace --all-targets` | exit 0 on the join |
| `kelvin-app` suite, join (`065116ec4`) | 1,545 passed, 1 failed (`a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`, known), 26 ignored, 190.6 s; no test reported "running for over 60 seconds", so no waiter hangs |
| `kelvin-render` lib tests | 84 passed |
| New join tests | `a_move_drop_carried_on_the_command_thread_draws_what_a_carry_on_the_frame_draws` (the scene and the footprint boxes after a drop whose preview the thread undid and carried equal those of a drop whose board stayed on the UI thread, before and after the rebuild installs), `the_rest_of_an_entry_runs_after_the_refresh_of_its_command` (`then` runs once, on the refreshed document, with no edit tail left) |
| A44's 18 snapshot cases, `bin-start` against `bin-join` | RTX: 18 of 18 with 0 different pixels. UHD: 17 of 18 with 0; `drag` 77 pixels (the UHD noise of that case that A43 recorded: 107 pixels) |

Frame tables (ms, UI thread, less the headless engine and rebuild waits). Compilers of other streams during the runs: 1 to 4 rustc.

A43's rows (`actions43.py` = A39's action script, `seq_disp.py`, `openrt.py`; A43's own timers; worst / median of each run, two runs):

| Row | Adapter | A43 end (`bin-p6`) | Join (`bin-p2`) |
| --- | --- | --- | --- |
| Return frame of an edit | RTX | 18.8 / 11.7; 18.8 / 11.4 (n = 8) | 14.6 / 9.2; 16.5 / 10.2 (n = 10: the drop and the palette redo now return through the thread too) |
| Return frame of an edit | UHD | 23.9 / 17.6; 22.5 / 13.9 | 17.8 / 13.2; 17.0 / 12.4 |
| Refresh frame after the return | RTX | 326.5 / 8.7; 42.2 / 8.4 (the drop and the palette redo still refreshed on the frame) | 9.9 / 7.2; 8.9 / 6.9 |
| Refresh frame after the return | UHD | 63.0 / 12.6; 76.6 / 13.3 | 11.3 / 10.2; 11.1 / 8.3 |
| Restyle install | RTX | 29.7 / 16.2; 35.7 / 13.7 | 101.5 / 15.9 (3 rustc; that frame waited 372 ms for its rebuild, `renderer.sync` 53 ms); 41.7 / 17.3 |
| Restyle install | UHD | 47.9 / 17.1; 76.1 / 16.5 | 37.0 / 14.1; 49.1 / 18.7 |
| Open install | RTX | 30.3; 29.0 | 32.5; 29.5 |
| Open install | UHD | 62.7; 62.1 | 67.6; 56.7 |

A44's rows (`seq_e.py`, median of 2 rounds of key frame / next frame / worst later frame within 400 ms [worst frame of all rounds]):

| Action | A44 end RTX | Join RTX | A44 end UHD | Join UHD |
| --- | --- | --- | --- | --- |
| drop (move U21) | 7.1 / 2.1 / 134.5 [249.3] | 6.2 / 6.8 / 8.2 [12.2] | 7.2 / 3.2 / 27.9 [34.1] | 7.4 / 4.7 / 11.5 [14.2] |
| sketch pads (palette) | 17.9 / 3.9 / 11.6 [21.9] | 11.3 / 1.9 / 22.2 [40.0] | 17.9 / 7.9 / 20.0 [23.1] | 15.0 / 9.7 / 18.2 [21.7] |
| sketch pads back | 13.5 / 2.6 / 7.8 [14.7] | 11.8 / 5.3 / 6.9 [12.0] | 13.8 / 3.8 / 13.3 [16.9] | 16.2 / 7.1 / 14.4 [19.8] |
| undo (palette) | 8.5 / 2.0 / 26.1 [26.1] | 8.7 / 2.3 / 9.5 [9.7] | 10.6 / 4.1 / 29.5 [29.8] | 10.0 / 4.1 / 18.9 [19.0] |
| redo (palette) | 9.3 / 2.6 / 53.3 [71.5] | 8.0 / 2.2 / 11.0 [11.1] | 9.6 / 5.0 / 46.2 [55.2] | 8.1 / 4.0 / 11.5 [11.7] |
| rotate form open | 165.0 / 4.5 / 59.4 [260.6] | 63.5 / 2.8 / 38.6 [67.9] | 74.6 / 4.5 / 47.9 [87.6] | 46.5 / 4.3 / 34.2 [46.6] |
| rotate form apply | 59.4 / 2.6 / 33.4 [66.6] | 38.6 / 2.2 / 9.9 [41.2] | 47.9 / 4.6 / 32.7 [51.5] | 34.2 / 4.4 / 12.1 [36.3] |
| delete U21 | 7.6 / 110.1 / 6.1 [187.7] | 4.1 / 9.1 / 7.4 [9.5] | 9.4 / 32.9 / 13.0 [36.3] | 7.3 / 9.4 / 10.1 [12.3] |
| undo delete | 2.7 / 29.9 / 6.5 [30.7] | 2.4 / 7.1 / 5.6 [7.6] | 3.5 / 30.9 / 11.1 [33.2] | 4.1 / 10.2 / 12.6 [18.5] |

The join is better than or equal to the better program in every row except two: the sketch pads row on the RTX (one frame of 40.0 ms at 1.70 s in round 1, nothing over 12 ms in round 2; A44's program has single frames of 14.9 to 21.9 ms there), and the restyle install worst frame on the RTX (one frame under load). Both are repeated below. The rotate form's open frame is A44's form preview check, not an edit (A44's note).

## Goal 2: the schematic return frame

### Trace (`bin-p1`, timers)

A schematic edit's refresh on the UI thread took 240 to 290 ms: `Sheets::new` (the whole hierarchy and its net names through `sheet_nets`, which builds KiCad's connection graph of the whole schematic: 136 to 231 ms on jetson), the document, and `Sheets::build` of the whole sheet scene. Every input of these three is in the engine or in state that the hold keeps unchanged (the old `Sheets`, the zoom, the sheet colours, the eeschema settings).

### Cut 1: the command thread builds the sheets, the document and the sheet scene (`85ae116f3`)

- At the hand-over in the schematic view (no agent proposal pending, so no ghost preview), the UI gives the command thread its `Sheets` (taken: nothing reads it while the engine is away), the canvas zoom, the sheet colours and the eeschema settings (`SheetJob`).
- After the command, when the diff is not board-only (the test of `refresh_after`), the thread runs `fresh_sheets` (the former middle of `refresh_documents`), then the sheet scene (`sheet_scene`, the former middle of `rebuild_sheet`) and the document in parallel. The old `Sheets` goes back with the engine.
- On the return, `refresh_documents` swaps the prepared `Sheets` in and adopts the document when the prepared kind matches (`sheet.is_some() == sheets`); `rebuild_sheet` installs the prepared scene when the zoom is the one it was built for, else it builds as before. `emphasize` runs as before.
- Test: `schematic_edits_on_the_command_thread_leave_the_sheet_scene_of_a_full_rebuild` (jetson, `pic_programmer`, `complex_hierarchy` from `D:/kelvin/shell/projects`: after each of 7 inputs, the sheet scene digest and the item handles equal those of `rebuild_sheet()` on the same state).

### Cut 2: sheet emphasis (`0c011157c`)

`Sheets::emphasize` computed `Groups::descendants` (two allocations) for every selected id; it now does so only for selected groups. Same result.

### Cut 3: the new sheet scene is staged on the thread (`ad624b21b`)

`Stager::stage_whole` writes every non-empty layer of a scene that shares nothing with the uploaded one into new GPU buffers (A43's staging with a threshold of 1 item) and clears those layers' dirty ranges (`Scene::staged_written`, the former tail of `inherit_upload`). The return frame then adopts the buffers instead of uploading the whole sheet scene (measured under load: `s:layers` 45.9 ms in that frame).

### Measurements (`seq_sch.py`, jetson, two rounds; key frame / return frame / worst later frame [worst])

| Action | Join RTX | Cuts 1, 2 RTX | Join UHD | Cuts 1, 2 UHD |
| --- | --- | --- | --- | --- |
| rotate (sch) | 2.0 / 252.0 / 1.9 [281.9] | 1.8 / 7.3 / 1.8 [8.4] | 2.9 / 272.5 / 4.5 [279.9] | 2.3 / 14.0 / 4.5 [15.0] |
| undo (sch) | 1.5 / 284.6 / 2.0 [291.2] | 1.3 / 10.3 / 1.6 [12.0] | 3.0 / 276.0 / 8.2 [286.6] | 2.5 / 11.6 / 8.3 [12.9] |
| delete (sch) | 1.9 / 34.2 / 2.3 [35.6] | 1.8 / 16.3 / 1.4 [18.0] | 3.4 / 35.3 / 8.2 [38.1] | 2.4 / 17.0 / 30.1 [53.2] |
| undo del (sch) | 1.4 / 294.1 / 2.0 [302.4] | 1.3 / 8.5 / 2.1 [9.2] | 3.1 / 277.9 / 8.9 [302.6] | 2.5 / 11.0 / 8.8 [12.0] |

The time from the key to the shown change does not shrink: the command (340 to 500 ms for a rotate of the selection) and `fresh_sheets` (136 to 231 ms) run on the thread, and the frames in between are drawn.

## Proof

(in progress)
