# Progress: the join of A43 and A44, and the schematic return frame (stream `speed-return-join`, item A46)

Branch `speed/return-join` (from `dev` `d1bd33d44`), worktree `t3-d778efe9-c51ee93b91bbda7f`. Start 2026-12-01 09:03 (local), time limit 6 hours (15:03).

Build directory `C:/kelvin-build/target-speed-drag`, profile `perf` only. Scratch and tools `C:/kelvin-build/tmp-speed-drag/a46`: `b.sh <cargo args>` (21 GB guard, 590 s limit), `probes.py` and `probes_sch.py` (temporary timers, never committed), A44's `actions.py`, `seq_*.py`, `snaps.py`, `ec.py`, `rounds.sh`, `seqtab.py`, `final.sh`, `proof.sh`, `snaps_g3.sh`, `drop_rep.py` with paths under `D:/kelvin/build/run-return-join`.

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

- `065116ec4` gave A44's display thread (`pcb::spawn_display`) A43's `Stager`, as the rebuild and restyle threads have. `005a953ab` took it out again: in 2 of 3 rounds the sketch-pads row had one RTX frame of 25.9 to 27.2 ms about 100 ms after the pick (the thread's whole-layer writes contend with the UI frame for the queue), and the display install frame never needed it (it stayed under 8 ms in A44's program). The display thread is A44's again.
- A45's `Pcb::carry` (footprint boxes and pick geometry) runs on the command thread through the same `carry_over`; the drop test compares the footprint boxes of a thread carry with those of a frame carry, and A45's `board_rebuild_tests` pass.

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

### Three more rounds (`bin-g2` = `ad624b21b`, rounds 3 to 5, 1 to 3 rustc)

| Action | Join RTX | `bin-g2` RTX | Join UHD | `bin-g2` UHD |
| --- | --- | --- | --- | --- |
| rotate (sch) | 2.3 / 301.9 / 1.7 [542.8] | 1.8 / 11.5 / 1.6 [11.6] | 3.2 / 296.9 / 4.1 [813.5] | 2.2 / 13.3 / 4.0 [16.1] |
| undo (sch) | 1.5 / 279.0 / 1.8 [421.7] | 1.7 / 10.8 / 1.6 [12.5] | 2.9 / 285.1 / 8.4 [291.2] | 2.4 / 13.0 / 6.5 [16.2] |
| delete (sch) | 1.7 / 59.1 / 1.6 [328.8] | 1.8 / 15.1 / 1.8 [16.9] | 3.3 / 33.8 / 8.7 [40.9] | 2.6 / 20.7 / 6.6 [22.0] |
| undo del (sch) | 1.8 / 298.9 / 1.8 [316.7] | 1.3 / 7.8 / 1.7 [7.8] | 3.1 / 295.7 / 8.5 [305.9] | 2.4 / 8.2 / 8.3 [10.5] |

Parts of the return frame with cut 3 (`bin-p3`, timers, RTX, 5 rustc beside): rotate 14.0 ms = refresh 4.1 ms (prepared sheets and document 0.6, scene 0.6, sheet emphasis 1.4, selection 0.9), upload of the staged scene 2.6 ms (`s:layers` 2.1), the rest Rune's view build, layout and the present. The delete of the select-all set: 21.7 ms, of it 13.5 ms in the board part of `State::emphasize` (`em:board`) that `rebuild_sheet` calls: the footprints of the deleted symbols leave the board selection (`select_footprints`, `build_hit_index`). Removing that call would move the same work to `set_selection` right after it, so it stays.

**Not met:** the bar of 8.33 ms (RTX) holds only for the undo of the delete (7.8 ms); rotate (11.5), undo (10.8) and delete (15.1) are over it. On the UHD (16.7 ms) rotate (13.3), undo (13.0) and undo of delete (8.2) meet it; delete (20.7) does not. The cut from 240 to 300 ms to 8 to 21 ms is the measured gain.

## Goal 3

Not done. Measured, for the next item:

- Rune's commit split (`RUNE_COMMIT_BUDGET_MS=3`, `seq_e.py`, `bin-g3`, RTX): ordinary commits 3.3 to 6.9 ms (view 1.7 to 5.2, layout 0.5 to 2.3, apply 0.5 to 0.7). The worst UI frames of `seq_e.py` are the first typing frame of each palette query (52 to 65 ms at 1.3, 2.5, 3.7, 4.9 and 5.9 s, 0.3 s before each palette action), 95 % in the view phase: the palette's view, which is PB's palette ranking work now. Not changed here.
- Restyle installs (`seq_disp.py`, three rounds, unprobed A43 end against `bin-g2`): the join is better than or equal to A43's end in every row (high contrast dimmed later frame 14.2 → 4.5 ms RTX median, 31.4 → 24.0 UHD), so no batching was added. Staging more layers on a thread is not free: the display-thread case above shows that whole-layer writes from a thread can delay a UI frame on the RTX.

## End proof (final program `bin-g3` = `005a953ab`)

| Check | Result |
| --- | --- |
| `cargo check --profile perf --workspace --all-targets` | exit 0 |
| `kelvin-app` suite | 1,545 passed, 1 failed (`a_dropped_svg_...`, known), 26 ignored, 170.1 s; no test over 60 s |
| `kelvin-render` lib tests | 84 passed |
| `xtask comments` (built in `perf`) | 0 forbidden in 0 files |
| A44's 18 snapshot cases, `bin-start` against `bin-g3` | RTX 18 of 18 with 0 different pixels. UHD 16 of 18 with 0; `drag` 27 (the known UHD noise of that case, A43 recorded 107); `dropped` 22,890 in that run, of which 60,150 channel differences are 1 of 255 and the largest is 10, spread over the whole frame. The `dropped` case run again 3 times for each of `bin-start`, `bin-g2` and `bin-g3` on the UHD: 9 of 9 with 0 different pixels against the first start picture, so the one run was capture noise |
| Schematic pictures (`seq_sch.py` stopped after rotate, undo, delete, undo of delete; `bin-start` against `bin-g2`; the schematic path of `bin-g3` is the same code) | 8 of 8 with 0 different pixels (4 per adapter) |
| Action scripts with save (`SAVE=1 KEEP=1`): `seq_e.py`, `seq_sch.py`, `seq_i.py` (A44) and A39's script (A43's `save_actions.py`), both adapters, `bin-start` against `bin-g2` | end pictures 8 of 8 with 0 different pixels; every saved file equal except `power.kicad_sch` in 6 of 8 runs, each time only line 11,329 (the random uuid of a table that the loader makes; it differs between two start runs too) |
| UHD `edit-click`, 40 runs of `bin-g2` against the start program's picture | 0 wrong of 40 |
| Sketch pads row after `005a953ab` (`seq_e.py`, rounds 6 to 8, A44 end against `bin-g3`) | RTX later frame median 18.9 → 14.8 ms, UHD 19.1 → 15.0; single frames of 10 to 26 ms after the pick in both programs, one pick frame of 57.0 ms in one `bin-g3` round. Every other row: medians better or equal (drop later frame 23.6 → 8.6 RTX, 28.8 → 9.6 UHD; delete return 29.1 → 8.5 RTX) |

A load-dependent test: `drops_palette_picks_keys_and_clicks_sent_while_the_engine_is_away_end_as_inputs_sent_one_at_a_time` failed once at "the toasts" in a run of 172 tests beside 5 rustc and passed 4 times alone and in both whole-suite runs. Its burst runtime spends more frames (each 1/120 s of simulated time) waiting on the real command thread under load, so an early toast can expire there and not in the sequential runtime. That is A44's test design, not a change of the order of results.

## Proof after the merge of dev (program `bin-j2`)

After the usage limit, `dev` (three polish branches and later progress notes) was merged into the branch: merge commits `0236b85f0` and `ac546aefc` (the second changes `progress.md` only), no conflict. Reference program `bin-dev` = `dev` at `8d7987816`, built in this build directory. Drive D is under its floor, so all builds ran on drive C. The test of the toasts: see "The toast test" below.

| Check | Result |
| --- | --- |
| `cargo check --profile perf --workspace --all-targets` | exit 0 |
| `kelvin-app` suite, own watchdog (120 s per test) | 1,567 passed, 1 failed (`a_dropped_svg_...`, known), 2 more failed only because the test program ran outside cargo without `KELVIN_REF` (`import::...several_schematics...`, `net_collision::...`); both pass with `KELVIN_REF=D:/kelvin/ref`. 225.6 s. Tests over 60 s: `focus_tests::every_dialog_opens...`, `menu::edit::tests::the_context_menu_of_the_board...`, three `plot_tests` (polish branches, not this item); none over 120 s |
| `kelvin-render` lib tests | 84 passed |
| `xtask comments` | 0 forbidden in 0 files |
| A44's 18 snapshot cases, `bin-dev` against `bin-j2` | RTX 18 of 18 with 0 different pixels. UHD 16 of 18 with 0; `drag` 92 (the known UHD noise of that case: 77, 107 and 27 in earlier runs); `click-end` 21,550 in that one run (the same one-run capture noise that `dropped` showed in the earlier end proof: 9 of 9 repeats had 0) |
| Schematic pictures after each edit (ends 4.5, 5.8, 7.0, 8.3 of `seq_sch.py`), both adapters | 8 of 8 with 0 different pixels |
| Action scripts with save (`seq_e.py`, `seq_sch.py`, `seq_i.py`, A39's script), both adapters | end pictures 8 of 8 with 0 different pixels; saved files equal except `power.kicad_sch` line 11,329 (the random table uuid) in the 6 of 8 runs that write it |
| UHD `edit-click`, 40 runs of `bin-j2` against the `bin-dev` picture | 0 wrong of 40 |

### The toast test

`drops_palette_picks_keys_and_clicks_sent_while_the_engine_is_away_end_as_inputs_sent_one_at_a_time` failed once on `dev` at its toast assert. The join did not remove it: the cause is in the test's loops. A toast lives 4 s of simulated time (`toasts::LIFETIME`, 480 frames of 1/120 s), and the test spent one simulated frame for each 1 ms of real waiting on the command thread, so a slow command under load (a debug command of 400 to 500 ms is 400 to 500 frames) let a toast expire in one runtime and not in the other. Fixed in the test only: `wait_frame` in `engine_away_tests.rs` steps 1 microsecond of simulated time while the engine is away and 1/120 s otherwise (`settle` and the burst loop use it). The 7 `engine_away` tests pass; 8 parallel copies of the 7 tests, one test thread each, passed 8 of 8 beside a compile. I could not make the old test fail on demand here, so the cause is the one found by reading the code, not by a reproduction.

### Frame tables of the merged branch (3 rounds, 1 to 3 rustc of other streams beside; key frame / return frame / worst later frame [worst])

Same columns as before. `seq_e.py` (A44's rows), `bin-dev` against `bin-j2`; medians, RTX then UHD:

| Row | dev RTX | j2 RTX | dev UHD | j2 UHD |
| --- | --- | --- | --- | --- |
| drop | 2.2 / 29.8 | 1.6 / 7.5 | 2.9 / 29.6 | 3.7 / 9.6 |
| undo (palette) | 2.3 / 35.1 | 1.7 / 19.8 | 4.5 / 31.4 | 4.3 / 12.6 |
| redo (palette) | 1.7 / 25.5 | 2.1 / 11.2 | 3.1 / 28.0 | 2.8 / 10.9 |
| delete U21 | 18.8 | 9.3 | 20.7 | 9.5 |
| undo delete | 19.3 | 8.1 | 18.4 | 9.0 |
| rotate form apply (return) | 6.3 | 6.5 | 8.0 | 8.3 |

`seq_sch.py`: the schematic return frame of `dev` is 261 to 352 ms (rotate, undo, undo of delete) and 37 ms (delete), of `bin-j2` 10.2, 11.2, 7.2 and 18.4 ms on the RTX, 15.7, 14.0, 8.9 and 19.2 ms on the UHD. The delete frame stays over the bar (see "What remains"). `seq_disp.py` (A43's restyle rows) against A43's end program: the join is better than or equal in every row except noise (`delete U21` RTX return 26.4 → 9.1; `drop` worst frame 225.9 → 11.5).

One row looked slower: the "later frame" of `sketch pads (palette)` on the RTX (dev 4.4 to 45.8 ms in 6 rounds, bimodal; `bin-j2` 13.2 to 38.9 ms, 5 of 6 rounds about 35 ms). Probes (`bin-p7`) show that this is not a frame of Kelvin: `install_board` takes 1.4 ms in total (`ib:inherit` 0.13, `ib:emphasize` 0.7, `ib:tail` 0.3), and the large number is the headless harness. `seqtab.py` subtracts the wall time of `kelvin: headless rebuild wait` from the frame's CPU time, while the display thread burns CPU in parallel during that wait, so the remainder is the thread's CPU time, which depends on whether the thread ends before or after the frame polls. The row measures the harness, in both programs, and the real install frame is the same code in both. A frame of 40 to 70 ms at simulated 2.5 s in the probe runs (`f:update` with none of my timers in it) is also there in `dev`; it is outside this item.

Tried and reverted after the end proof: `drop_later` for the old sheet scene and the returned state (old `Sheets`) at the end of the refresh (`bin-j3`, 3 rounds against `bin-j2`): rotate 12.2 → 10.0 ms, undo 11.5 → 10.6, delete 17.3 → 18.8, undo of delete 7.2 → 8.8 on the RTX; no change outside the noise, so it is not in the branch.

## What remains

1. The schematic return frame over the bar: rotate and undo on the RTX (10.8 to 11.5 ms), delete on both adapters (the board emphasis of a large deleted selection). The delete part, measured after the end proof with finer timers (`bin-p4`, RTX): `em:board` 11.1 to 15.2 ms is `set_selected_footprints` (`sf:set` 10.3 to 12.8 ms, the hit index 0.002 ms, `pcb.emphasize` 0.6 to 2.0 ms). The select-all set holds the footprints of the selected symbols (`set_selection` adds each component's `footprint_id`), so the delete deselects real footprints, and `BoardScene::set_selected_footprints` paints every visible field of those footprints again, glyphs included (`render/src/pcb/paint/text.rs`, `paint_text` sets `deps::SELECTION` on every field), although the selection changes only the field's LOD (`text_lod`, `force_show_fields_when_fp_selected`). An LOD-only update of those handles would remove most of it. That code is the board scene in `crates/render/src/pcb`, outside this item's paths, so it is the next item. Tried and reverted: keeping only footprint ids in the scene's set (`bin-g4`, `bin-p5`): `em:select_fp` stayed 12.5 to 14.5 ms, so the scan over all items was not the cost. Not tried: painting the board selection only when the board is shown, because many places (the palette, the menu bar, the footprint editor, the tools) set `ui.view` without `set_view` and a missed one would show stale fields.
2. The time from a schematic key to its shown change is unchanged: the command (340 to 500 ms for a rotate of the select-all set on jetson) and `fresh_sheets` (136 to 231 ms, KiCad's connection graph of the whole schematic, built again by `sheet_nets` although the engine's command built it too).
3. The palette's first typing frame (52 to 65 ms, view phase), for PB or a later item.
4. The PutBack return (drop of a carried placement) refreshes on the UI thread as before: its two refreshes (the undo of the carried item, then the call) would need two prepared states.
