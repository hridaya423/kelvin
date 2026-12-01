# Progress: every edit entry on the command thread (stream `speed-edit-entry`, item A44)

Branch `speed/edit-entry` (from `dev` `c01596ea3`), worktree `t3-e9a9b1cc-3ddb61ba31fcf4fb`. Start 2026-12-01 03:38, time limit 6 hours (09:38).

Build directory `C:/kelvin-build/target-speed-undo`, profile `perf` only. Scratch and tools `C:/kelvin-build/tmp-speed-undo/a44`: `b.sh` (cargo guard, 21 GB floor), `bd.sh` (detached build with log and exit file), `actions.py` (A39's action script; `SEQ=<file>` picks the action list, default `seq_e.py`), `conv1.py` (the scripted edit of the tool sites). Programs and run output under `D:/kelvin/build/run-edit-entry`: `bin-start/` (`c01596ea3`, built 03:51:18, before the first edit at 03:52:12), `bin-wip1/`, `bin-wip2/`.

## The design as built

1. **One dispatch: `State::engine_send(call, preview, then)`** (`shell/engine_away.rs`). When the engine may leave (`may_go_away`: a waker, after the first frame, board view, engine present, nothing away), the call runs on A39's command thread. `preview` is a change of the shown scene that is already in place (or that the send makes) and that the return undoes before the refresh: `Preview::Hidden` (A39's delete hide), `Preview::Moved` (the dragged items, translated by the drag). `then` is the rest of the caller's code after the old `engine_call`; it runs on the return after the toast, in the old order. Without a waker (tests) or off the board view, `engine_send` undoes the preview, runs `engine_call` and then `then` at once: the old path.
2. **`engine_send_after_undo(call, then)`**: the drop of a carried placement (footprint from the chooser, palette placement, paste, duplicate, pin wire). The thread runs the undo of the carried item and then the call; the return replays the old `put_back` (history refresh, empty selection) and then the call's tail, in the old order.
3. **The next frame for choices that close a panel: `run_soon(action)`, `send_soon(call, then)`, `State.next_step`.** A palette or menu pick and a form's Apply close their panel in the handler. Rune runs no view during a hold, so a command sent away in that handler would leave the palette drawn until the engine returns. The pick is kept as `next_step`; the frame commits with the panel closed; the next `poll` runs the step first (before the hand-back and everything else) and returns at once when the engine went away. Rune's new `AppSpec::hold_input` (`vendor/rune`: `tooling.rs`, `runtime.rs`, `hot.rs`, `runtime/frame.rs`) holds queued input in order while a step waits, but lets `poll`, views and commits run; Kelvin's `holds_input` is `next_step.is_some()`.
4. **The return** (`take_engine_back`, A39's hand-back): two lines changed: `undo_preview(preview)` replaces the delete-only unhide, and `then` runs after the toast. `tools::inline_drag::sync_block` does nothing while the engine is away (the drop's `then` runs it on the return, as the old code ran it after the command).

## Entry points

| Entry point | Group | Path |
| --- | --- | --- |
| Edit keys: undo, redo, delete, rotate, flip, lock | (a) | A39 |
| Drop of a move (board view; plain move, snapped or axis-constrained) | (a) | `tools::edit::commit` → `engine_send(item.move, Moved)` |
| Command palette pick of a deferred edit (undo, redo, delete, rotate, flip, lock) | (a) | `palette::activate` → `run_soon` |
| Menu bar and context menu pick of the same | (a) | `palette::menu::pick` → `run_soon` |
| Palette forms and the dialogs that apply through them (align, array, text, text box, barcode, outset, delete items, convert to zone ... every command form that is not modeless) | (a) | `palette::form::apply` → `send_soon` |
| Draw tools' commit: line, arc, rectangle, circle, polygon, zone, rule area, cutout, similar zone, table, dimension, point, bezier | (a) | `tools::draw::commit_then` → `engine_send` |
| Via placement (click, and the net card) | (a) | `engine_send(board.add_via)` |
| Paste (start of the carry) | (a) | `clipboard` → `engine_send`, the carry starts on the return |
| Duplicate (start of the carry) | (a) | `tools::edit::duplicate` → `engine_send` |
| Drop of a carried placement: footprint, palette placement, paste, duplicate, pin wire | (a) | `engine_send_after_undo` |
| Modeless forms (stay open, read the result) | (c) | old path: the form reads the result at once |
| Design block commands | (c) | old path: `engine_call` handles their summary itself |
| Footprint editor, symbol editor, schematic | not yet measured | `may_go_away` requires the board view |
| Inspector property edits | not yet measured | own path (`inspector::edit::send`, a transaction whose refusal goes into the row) |
| Route tool end | not yet measured | the router session in the engine |

## Measurements

Each engine command on the frame now logs `kelvin: engine command <ms> ms on the frame (<command>)`; a command on the thread logs `kelvin: engine command <ms> ms, back after <ms> ms`.

First run (`t1`, RTX, 4 rustc beside): the drop went to the thread (80.7 ms command, 89.2 ms to its return); the drop's worst frame 113.5 ms (start program, one run: 468.1 ms).

## Proof

Not run yet.

## Waiting on the disk

Drive C under the 21 GB floor from 04:30 to at least 05:10 (19.3 to 20.6 GB, other agents' builds; one short peak to 21.2 GB at 04:40 let one test build run). Every cargo command waited. I pruned my build folder's stale artifacts (`libkelvin_engine-4b0732a2f9b7dd12`, A41's test binary `kelvin_app-24faa42548f5c85c`, 470 MB). Rule 33 (a build on drive D after 30 minutes) was not used: drive D had 69.8 GB free against its 60 GB floor, and a new perf tree takes about 10 GB.

## What remains

- The order test with a drop (fixed the pointer coordinates; not yet run green).
- Item 4: flip view, sketch modes, zone display modes through a background job.
- Item 5: the waits of A35 (drag that starts an edit, double click, right click, edit key with several items).
- Item 6: rotate and flip previews by a transform of the prims.
- Measurements on both adapters, the end proof.
