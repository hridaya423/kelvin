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

## Goal 2: the schematic return frame

(in progress)

## Proof

(in progress)
