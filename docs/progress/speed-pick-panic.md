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
