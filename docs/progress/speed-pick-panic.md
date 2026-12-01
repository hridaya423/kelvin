# Progress: the pick panic and edits during a rebuild (stream `speed-pick-panic`, item A35)

Branch `speed/pick-panic` (from `dev` `0afeb40b6`), worktree `t3-a516dbc4-bc77d7ef8ba88877`. Start 2026-11-30 about 22:50, time limit 4 hours.

Build directory `C:/kelvin-build/target-speed-undo`, profile `perf` only. Scratch `C:/kelvin-build/tmp-speed-undo/a35`. Run output under `D:/kelvin/build/run-pick-panic`.

## Tools (`C:/kelvin-build/tmp-speed-undo/a35/`)

- `b.sh <cargo args>`: A31's cargo guard, pointed at this worktree.
- `actions.py <adapter> <tag>`: A31's action script; `SEQ=<file>` loads another action list, `END` sets the end time, work folder `D:/kelvin/build/run-pick-panic/work`.
- `seq_var.py`: drop U21, delete, undo, redo (palette), undo at `UNDO_T`, click on U21 at `CLICK_T`. `loop.sh`: 28 runs of it over both adapters with full backtraces (the start program and its `kelvin_app.pdb` are copied to `D:/kelvin/build/run-pick-panic/bin-start`).

## Reproduction

- The app sequence (drop U21, delete, undo, redo, undo, click on U21) did not panic in 44 runs of the start program (`0afeb40b6`, loops L and M: 28 runs of `seq_var.py` with the click from 5.6 to 6.4 s, 16 runs of `seq_a31.py` with A31's present action list and with the delete-undo pair first). The fault depends on thread timing.
- An instrumented program (`D:/kelvin/build/run-pick-panic/bin-dbg`, not committed) logged each frame where the shown `Pcb` does not index the engine's board. Such frames exist: after A31's second rotate 150 ms after the first, 43 frames (1.758 to 2.08 s) have `rebuilding` and `board_waiting` set and the shown board one revision behind the engine. In those runs the click itself came after the window (gather, warm and finish all saw a matching board).
- Deterministic test without a GPU: `a_selected_footprint_deleted_while_a_rebuild_runs_is_described_from_the_shown_board_without_a_panic` (`shell/board_rebuild_tests.rs`). Select the footprint with the most pads, rotate it (the rebuild runs, the shown board is kept), delete it (the delete waits beside the rebuild). The refresh describes the selection: `shown_selection` still finds the footprint on the shown board, `tools::board::description` does not find it on the engine's board and takes the child path, which reads the shown board's pad ids against the engine's board. On the start program the test panics at `crates/engine/src/pcb/expr/item.rs:61:79` ("index out of bounds: the len is 8 but the index is 8"), the line of the app panic.

## Cause

`tools::board::host` paired the shown `Pcb` (its scene handles, painted ids, pick geometry and footprint boxes, all indexed by the board that it was built from) with the engine's current board. Between an edit and the install of its rebuild, the engine's board can be newer than the shown one (a background rebuild with a kept board, an edit that waits beside it since A31, a deferred edit tail), and its lists can be in another order. Every index-based read through `host` in that window (hit test, gather, warm, finish of a pick job, description, net at a point, selection nets, local ratsnest) applied ids of one board to another. The same mismatch existed outside `host`: `take_connected` applied a connectivity result to the shown `Pcb` with the engine's board, without a check that the result belongs to that `Pcb`.

## Fix

1. **The shown board is paired with its own board.** `Pcb::board()` (replaces A31's `drawn_board`) is the board that the shown `Pcb` indexes: the carried board after an in-place carry, else its snapshot. `tools::board::host` gives `board: pcb.board()`, so every pick read (hit test, gather, warm, the pick job's finish, description, cell lookups, moving set) uses ids and board of one revision. The two lookups that need the engine's current board say so: `item_by_uuid` uses the engine's id cache only when the engine's board is the host's board (else it searches the host's board), and `description` labels an item found on the engine's board with the engine's board. `stage::emphasize`, `refresh_net_colors`, `highlight_net_selection`, `pick_net_at`, `net_in_ratsnest` and `local_ratsnest_click` use `pcb.board()` too. In steady state `pcb.board()` is the engine's board (the same `Arc`), so nothing changes there.
2. **A connectivity result carries its board.** `Connected.board` is the snapshot it was computed from; `take_connected` applies it only when the shown `Pcb` holds that board, and with that board.

The hand-over points and how each is tied to its board revision:

| Background result | Computed from | Applied to | Tie |
| --- | --- | --- | --- |
| `spawn_rebuild` | `job.snapshot` | `install_board` | the rebuilt `Pcb` holds its snapshot; a newer engine board starts the waiting change from it (A31) |
| `spawn_pick_fill` | the `Pcb`'s snapshot | the `Pcb`'s own geometry | one `Arc<PickGeometry>` per `Pcb`; carried by uuid (`PickGeometry::carried`, A31) |
| `spawn_pick_job` (guess) | `pcb.snapshot`, `pcb.geometry` | `finish_later` | `pcb.holds(geometry)`, and the finish reads `host.board` = the same `Pcb`'s board (fix 1) |
| `spawn_pick_warm` | items of `host.board` | `pcb.geometry` | items now from the `Pcb`'s board (fix 1) |
| `spawn_connectivity` (open, foreground rebuild) | a snapshot | `take_connected` | `Connected.board` checked against the shown `Pcb` (fix 2) |
| `Engine::set_ratsnest_later` | the engine's board at the commit | the engine's `LiveConnectivity` | joined before the next commit reads or writes it (`LiveConnectivity::get`) |
| `prepare_board_lookups_later` | board and revision | `RevisionCache` | keyed by the engine revision, which every recorded change bumps; `get` builds anew for another revision |
3. **Edits and view changes that no longer wait for a running rebuild (Goal 2).**
   - A mouse press with no active tool does not wait (`tools::primary`). The click picks from the shown board (fix 1). A drag that starts an edit (point edit, table cells, move, area) and a double click settle the board first (`select.rs`), because they edit from the board's present state.
   - A third quick edit key: `key_beside_rebuild` (was `edit_key_on_shown_board`) also lets a deferred edit key pass when the shown board is behind the engine's, if the shown selection is exactly one item that is a top-level item of the engine's board and every other selected id is a schematic symbol of a component. Then the key's ids and its rotation centre (none for one item) equal those after the wait. A selection of several items still waits (the rotation centre comes from the shown bounds).
   - The high contrast keys and the active-layer keys (`LayerNext`, `LayerPrev`, `LayerTop`, `LayerBottom`) do not wait. `show_layers` and `show_appearance` during a rebuild only mark the view; `install_board` applies them once to the installed board when no change waits; a waiting change is prepared with the new view and applies them at its own install. Flip and display options still settle first (they rebuild the scene themselves).
4. **The interrupted fill stops.** `carry_over` stops the pick fill of the board that it replaces (`Pcb::stop_fill`). Its geometry was copied into the carry when the rebuild started; work after that copy was lost.

## Tests (each fails on the start program's app code, passes now)

Run on the start code (the app sources of `0afeb40b6` with these test files): 4 of 4 fail as listed; on `speed/pick-panic`: 9 of 9 in `board_rebuild_tests` and `edit_tail_tests` pass.

| Test | Hand-over point | Before |
| --- | --- | --- |
| `board_rebuild_tests::a_selected_footprint_deleted_while_a_rebuild_runs_is_described_from_the_shown_board_without_a_panic` (also picks the footprint by a click in the window) | description and pick through `host` | panic at `item.rs:61:79` ("the len is 8 but the index is 8") |
| `board_rebuild_tests::a_connectivity_result_for_an_older_board_is_dropped_and_not_applied_by_index` | `take_connected` | applied to the newer board (`take_connected` returned `true`) |
| `edit_tail_tests::a_third_edit_key_on_one_selected_item_waits_beside_the_rebuild_and_ends_on_the_scene_of_edits_run_one_at_a_time` (rotate ×3; lock, lock, rotate; rotate, rotate, delete) | third key | key 2 waited (`board_waiting` empty) |
| `edit_tail_tests::a_view_key_sent_while_a_rebuild_runs_does_not_wait_and_ends_on_the_scene_of_keys_run_one_at_a_time` (rotate, h; rotate, h, rotate, h; rotate, h, h) | view keys | key 1 (`h`) waited (`rebuilding` empty) |

The pick job's finish and the warm job are covered by the first test through `tools::board::point` (gather, decide and finish on one host).

## Measurements

Programs: start = `0afeb40b6` (the app built from the start's app sources; engine and render are unchanged on this branch), end = `e470ce5aa`. `actions.py` with `seq_g2.py`, worst CPU frame of each action in ms (headless rebuild waits removed), window from the action to the next action or 400 ms. Run m2, no cargo process beside; one run per cell, the spread between runs is large (compare m1 in `C:/kelvin-build/tmp-speed-undo/a35/m1.out`).

| Case | RTX start | RTX end | UHD start | UHD end |
| --- | ---: | ---: | ---: | ---: |
| click on U21 100 ms after a rotate | 1,257.6 | 11.7 | 640.1 | 32.6 |
| click on empty board 100 ms after a delete | 1,295.4 | 4.3 | 1,035.6 | 17.9 |
| third rotate 300 ms after the first | 3,176.9 | 217.5 | 1,836.0 | 66.6 (swap frame) |
| third lock toggle 300 ms after the first | 1,212.9 | 141.3 | 1,253.2 | 64.2 (swap frame) |
| high contrast 250 ms after a rotate pair | 4,167.5 | 69.6 | 2,596.6 | 48.2 |
| high contrast 100 ms after a delete | 3,433.5 | 5.0 (applied at the install: 2,195.7) | 3,484.4 | 9.8 (applied at the install: 1,892.6) |

m1 (a cargo test build beside): click on U21 1,514.0 → 15.8 (RTX), 798.4 → 25.9 (UHD); third rotate 1,912.0 → 67.3, 552.9 → 57.6; third lock 897.0 → 72.6, 548.2 → 80.8.

The high contrast change itself (`Pcb::appear` on jetson) takes 1.9 to 4.5 s on the UI thread in both programs. After a delete (a hand-over, no shown board) the change is applied when the rebuild installs, so that frame still carries its whole cost; after a rotate pair the waiting change is built with the new view on the rebuild thread and the install frame is 120 to 300 ms. The cost of `appear` is a separate item (not in this item's paths).

Pick fill threads in A31's action script (`kelvin: pick geometry`, ms, one run each): RTX start 1,954 / 2,706 / 2,183 / 1,409 / 230 / 1,530 / 168 / 170, end 910 / 890 / 117 / 631 / 74 / 1,018 / 182 / 249; UHD start 2,361 / 345 / 103 / 115 / 183 / 164 / 181 / 185, end 2,754 / 121 / 104 / 116 / 143 / 179 / 218 / 185.

## Proof (end `e470ce5aa` against start `0afeb40b6`)

| Check | Result |
| --- | --- |
| `cargo check --profile perf --workspace --all-targets` | passes |
| `cargo test --profile perf -p kelvin-app --bin kelvin-app` | 1,533 passed, 1 failed (the known `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`), 26 ignored |
| `cargo test --profile perf -p kelvin-render` | 82 passed, 0 failed |
| `cargo test --profile perf -p kelvin-engine --lib core::` | 805 passed, 0 failed, 2 ignored |
| Crash sequences, 20 runs per adapter (`crash20.sh`: `seq_a31.py` with the delete-undo pair and `seq_var.py`, each ending with a click on U21) | 0 panics in 40 runs. The start program did not panic in 44 runs of the same sequences either, so these runs alone do not prove the fix; the deterministic test does. |
| `snaps.py`, RTX | 9 of 9 with 0 different pixels |
| `snaps.py`, UHD | 8 of 9 with 0; `menu` 297,417 pixels: the board canvas is empty in the end runs and in a second run of the start program (start against start: 297,417 pixels, second start against end: 0). The `menu` picture depends on whether the board upload is done at the snap; it ran beside a `cargo check`. |
| A31's action script, end picture | 0 different pixels on both adapters |
| px (`pcb_snap`, 60 pictures) and scene digests (`pcb_bench`) | not run: this branch changes only `crates/app` (`git diff --stat 0afeb40b6 HEAD -- crates/engine crates/render crates/cli xtask` is empty), and the render examples do not link the app, so their programs are the same code |
| `cargo run --profile perf -p xtask -- comments` | 0 forbidden in 0 files |
| Pictures judged by eye | `D:/kelvin/build/run-pick-panic/work/f-end-UHD.png` (U21 back with its ratsnest, history and toasts) and `D:/kelvin/build/run-pick-panic/snaps/end-4070/edit-click.png` (R351 selected, board dimmed, inspector): drawn as at the start |
| Saved files | not checked: no change touches a writer |

## Found, not fixed

- **A tool can leave the shown board behind the engine's with nothing pending.** With the instrumented start program, a ctrl+shift+z in the Kelvin keymap opened the zone tool (it is not Redo there); from that frame to the end of the run (179 frames) the shown `Pcb` did not index the engine's board while no rebuild, waiting change or edit tail existed (`D:/kelvin/build/run-pick-panic/work/Cd-4070.log`). On the start program every read through `host` in such a state paired two boards; after this branch they read the shown board. Whether the drawn board is then stale for the user was not checked.
- **The A31 app panic was not reproduced in the app** (84 runs over both programs). Its cause in A31's run is not proven; the mechanism above is the only index mismatch found, and it gives the same panic line in a test.
- **`Pcb::appear` (high contrast cycle) takes 1.9 to 4.5 s** on jetson on the UI thread.
- **Hidden nets after a background rebuild**: `Pcb::rebuilt` starts with no hidden nets and `install_board` does not call `hide_nets`; only a later `show_appearance` hides them again. Not checked in the app.
- **A33's stale highlight**: not seen in these runs (`edit-click` 0 pixels on both adapters, one run each). The highlight paths (`stage::emphasize`, `refresh_net_colors`) now read `pcb.board()`; on the start program they already used the shown board when it did not index the engine's (A31), so this branch does not change them in that window.

## Remaining

- A drag that starts an edit, a double click, a right click and a key that runs an edit on several selected items still wait for the running rebuild.
- Flip and display options still settle the board first.
