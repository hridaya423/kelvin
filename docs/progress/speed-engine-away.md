# Progress: the engine away from the UI thread (stream `speed-engine-away`, item A39)

Branch `speed/engine-away` (from `dev` `324fc39c6`), worktree `t3-3eae548f-c4bf5f271549730e`. Start 2026-12-01 about 01:10 (UTC), time limit 6 hours. Board: jetson-agx-thor-baseboard from `C:/kelvin-build/bench/boards`, a fresh copy for each run.

Build directory `C:/kelvin-build/target-speed-drag`, profile `perf` only. Scratch `C:/kelvin-build/tmp-speed-drag` (my files in `a39/`). Programs and run output under `D:/kelvin/build/run-speed-away`.

## Tools (`C:/kelvin-build/tmp-speed-drag/a39/`)

- `b.sh <cargo args>`: the cargo guard (21 GB floor on drive C, prints the cargo and rustc counts, sets the build directory, `TMP`, `TEMP`, `KICAD_CLI`).
- `actions.py <adapter> <tag>`: A24's action script (drop, rotate, flip, undo, redo by the palette, lock, unlock, delete U21, undo, select a track, delete it), work folder `a39/actions`; `APP` names the program. It subtracts every `kelvin: headless <x> wait` line from its frame, so the engine wait of a headless run is not counted (see "How the frames are measured").
- `rounds.sh <prefix> <rounds> <bin>...`: alternating runs on both adapters, output in `a39/out/<prefix>.log`.
- `snaps.py`: A24's snapshot cases, output in `a39/snaps`.
- Programs: `D:/kelvin/build/run-speed-away/bin-start/kelvin-app.exe` (`324fc39c6`), `bin-wip1/` (`f08d62978`), later `bin-end/`. Each binary checked for the text `kelvin-engine-command` (absent in the start program, present in mine).

## The design as built

1. **Command thread.** `shell/engine_away.rs`. An edit key that A24 defers (undo, redo, delete, rotate, flip, lock; `edit_tail::defers`) on the board view, with a waker and after the first frame, takes the engine out of `State.engine` (`Option::take`) and runs the command on a new thread (`kelvin-engine-command`, 8 MB stack like the main thread, one spawn per command: a spawn costs well under 1 ms against commands of 15 to 125 ms). The thread wakes the UI when it ends. `State.away` holds the join handle. Paths: `engine_call` (`send_call_away`: the board edits and delete) and `history` (`send_history_away`). The command itself is the same code as before: `EngineCommand::run` is the former middle of `engine_apply_calls` (free pads, autoplace options, the batch, the auto zone fill), and `engine_applied`, `toast_applied`, `history_applied`, `history_toast` are its former tails, shared by both paths.
2. **The engine comes back** in `poll`: while the thread runs, `poll` returns at once (nothing else in `poll` runs). When it has ended, `take_engine_back` joins it, puts the engine back, runs the former tail (last output, last added, repeat, the refresh at once, the toast) and wakes the app again (the drain of Rune that waited, below). A panic on the thread is raised again on the UI thread, as before. A headless run (`--snap`, `--script`) joins in the next frame's `poll` and logs `kelvin: headless engine wait`, so its frames and pictures follow the same order as before.
3. **Frames and input while the engine is away: Rune's hold** (`vendor/rune`, `AppSpec::hold`, Kelvin's `shell::holds`: `State.away.is_some()`). While it is true:
   - `frame_step` runs `poll` and nothing else of the app: the queue of actions stays as it is (input arrives in it as before and waits in order). A handler that starts a hold in the middle of a frame stops the loop; the rest of that frame's actions go back in front of the queue (`hold_back`, which also undoes their count of open OS drags).
   - No commit (no view build): the dirty flags wait. The last built tree is presented again, and the canvas draws its scene as before.
   - `stale()` is false, so the window does not spin on held input; the thread's wake draws the next frame.
   - A modifier key that Rune would hand to a handler at once is queued instead (`physical_observation`).
   - The app's drain (`AppHandle` updates, pop-up and file dialog answers, clipboard) waits; the wake only asks for a frame (`Host::drain`). Kelvin wakes again when the engine is back.
   - After 100 ms the pointer shows the progress cursor (`Runtime::cursor`, a wake at 100 ms). The app's pick uses the same cursor after the same 100 ms (`tools::select::BUSY_DELAY`).
4. **Instant feedback.** A delete hides the deleted items in the shown scene in the key's frame (`Pcb::hide`, the hide of the route tool), and the return undoes the hide before the normal refresh, so the refresh starts from the same scene as before. Rotate, flip, lock, undo and redo show when the command returns (no exact preview without the engine).
5. **Every other engine access** runs from `poll` (autosave, agents and MCP, API, the rebuild and ratsnest hand-overs, file and VCS watchers, 3D builds, plugins), from a handler, or from the view. None of them can run while the engine is away: `poll` returns before them, and Rune runs no handler and no view. The compositor (canvases, 3D viewer, `frame_drawn`, the remote panel host) reads no engine. So the absence is one state (`State.away`) and one guard at the top of `poll`, plus Rune's hold.

## Not on the new path (old synchronous path)

- The drop of a drag: `tools::edit::drop` restores the dragged items before its command (`restore`), so the items would jump back to their start until the engine returns; and A24 tied the UHD `edit-click` race to a deferred drop. It needs the restore moved after the command.
- Edits from the palette, menus, the inspector, dialogs, tools other than the edit keys, the footprint and symbol editors, the schematic.

## How the frames are measured

`actions.py` reads `cpu_ms` of each frame from `--frame-log` and subtracts every `kelvin: headless <x> wait N ms at T ms` line within 4.5 ms of the frame. A headless run joins the command thread in the next frame (so its pictures keep the old order); the wait is the command's time, which a windowed run spends on the thread. `visible.py` adds the thread time back for the key-to-change time. Load: 5 to 9 rustc of other agents ran beside every round (counted by `b.sh` and `rounds.sh`); nothing here was measured on a quiet machine.

## Measurements (jetson, rounds e1 to e3, start `324fc39c6` against end `0fb5e0167`)

Median ms of the key frame (f0), the next frame (f1: the engine comes back and the refresh runs), and the worst later frame within 400 ms (rest):

| Action | RTX start | RTX end | UHD start | UHD end |
| --- | --- | --- | --- | --- |
| drop | 8.1 / 3.1 / 132.0 | 5.9 / 2.0 / 149.8 | 10.7 / 4.6 / 263.9 | 10.0 / 4.2 / 170.2 |
| rotate | 64.8 / 57.8 / 25.3 | 5.6 / 68.1 / 14.4 | 98.0 / 55.2 / 69.3 | 4.7 / 46.3 / 31.4 |
| flip | 40.6 / 86.8 / 11.1 | 3.1 / 60.8 / 9.9 | 67.6 / 112.7 / 26.7 | 7.0 / 88.8 / 34.2 |
| undo | 31.6 / 62.5 / 13.9 | 3.4 / 53.2 / 12.3 | 91.0 / 167.6 / 42.0 | 5.6 / 153.1 / 74.7 |
| redo (palette) | 195.5 / 3.2 / 16.7 | 128.5 / 2.6 / 64.0 | 61.4 / 7.8 / 36.4 | 141.8 / 9.2 / 51.8 |
| lock | 104.5 / 565.6 / 15.0 | 4.4 / 68.3 / 11.6 | 98.7 / 85.2 / 30.6 | 5.5 / 141.5 / 30.4 |
| unlock | 50.6 / 48.9 / 17.5 | 4.5 / 60.1 / 19.3 | 73.7 / 69.3 / 47.7 | 8.6 / 76.3 / 41.7 |
| delete | 30.0 / 48.1 / 23.4 | 10.6 / 95.1 / 7.0 | 29.9 / 48.3 / 30.2 | 18.6 / 60.6 / 102.1 |
| undo of delete | 36.1 / 37.4 / 11.7 | 3.2 / 63.1 / 15.3 | 108.1 / 45.6 / 30.0 | 4.1 / 40.7 / 37.3 |
| track delete | 56.5 / 27.2 / 9.8 | 4.5 / 21.9 / 21.7 | 32.9 / 23.0 / 27.7 | 8.2 / 25.8 / 29.3 |

- The key frame of the edit keys fell from 30 to 108 ms to 3 to 19 ms. The drop and the palette redo are not on the new path (their numbers are noise of the load).
- The return frame (f1, the refresh: `refresh_parts`, the carry, `start_board_rebuild`) is still 22 to 153 ms and is now the worst frame of each action. **The bar (8.33 ms RTX, 16.7 ms UHD) is not met.**
- The delete's f1 on the RTX per round: start 33.0, 48.1, 58.4; end 43.3, 95.1, 104.0. On the UHD: start 34.9, 263.7, 48.3; end 60.6, 60.3, 150.1. The end may be higher (the return frame of a delete also undoes the hide before the refresh); three rounds under load cannot tell it from noise.
- p95: not reported separately. Each action has one key frame and one return frame in a run, so the scripts give per-frame maxima and medians over rounds, not a distribution per action.

Key to the first frame that shows the change, median ms (end: key frame + thread command + return frame; delete: key frame, the hide shows in it):

| Action | RTX start | RTX end | UHD start | UHD end | thread command RTX / UHD |
| --- | ---: | ---: | ---: | ---: | ---: |
| rotate | 111.4 | 142.7 | 166.7 | 79.7 | 69.6 / 28.2 |
| flip | 127.4 | 121.9 | 180.2 | 208.1 | 55.8 / 99.3 |
| undo | 107.8 | 96.3 | 258.6 | 176.1 | 33.1 / 35.9 |
| lock | 622.0 | 199.4 | 190.1 | 296.1 | 78.1 / 96.3 |
| unlock | 99.5 | 118.7 | 127.8 | 143.0 | 56.2 / 59.6 |
| delete | 88.1 | 10.6 | 70.8 | 18.6 | 41.0 / 55.9 |
| undo of delete | 73.9 | 105.1 | 153.7 | 74.1 | 41.4 / 30.3 |
| track delete | 85.9 | 86.1 | 55.9 | 66.0 | 57.3 / 32.0 |

Only the delete shows its change sooner. The others show it at about the same time: the command's time moved off the UI thread but did not shrink, and the frames in between are now drawn.

## Proof

| Check | Result |
| --- | --- |
| `snaps.py`, start against end, RTX | 8 of 8 cases, 0 different pixels |
| `snaps.py`, start against end, UHD | 8 of 8 cases, 0 different pixels |
| Action script with save, both adapters | end picture 0 different pixels; 24 saved files equal except the known random uuid of `power.kicad_sch` line 11,329; the end runs went through the thread 8 times each, the start runs 0 times |
| UHD `edit-click`, 40 runs | 0 of 40 differ from the start picture |
| New tests (`engine_away_tests`, `edit_tail_tests`) | 4 of 4 pass; with the hold off (`hold = None`) the burst test fails on "the board" |
| kelvin-app suite (final test binary, with the long-command test) | 1,530 passed, 2 failed, 26 ignored (277 s). The 2 failures are the same as in the earlier run: `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in` (select_actions_tests.rs:182) and `the_plot_fills_while_the_run_goes_and_the_end_of_the_run_gives_the_final_traces` (simulator_tests.rs:929); the simulator test passes when run alone. Neither test touches an edit key or the hold. |
| kelvin-render tests | 83 passed |
| `cargo check --profile perf --workspace --all-targets` | passes on `a653b412a` |
| Comments check (`xtask comments`) | 0 forbidden comments |
| Delete preview by eye | key frame: start still draws U21, end hides it and keeps its ratsnest (`D:/kelvin/build/run-speed-away/actions/key-pair.png`) |
| px | not run: `kelvin-render` does not depend on Rune and did not change, so `pcb_snap` is the same program |
| Memory at rest | not measured: no new state; each command makes one thread that ends |

## What remains

1. **Frame B, the refresh after the engine comes back** (22 to 153 ms). It is the worst frame of every edit now. Candidates: the scene clone `uploaded: canvas.scene.clone()` in `prepare_board_rebuild_beside` (not measured); `refresh_parts` and the document rebuild on the command thread (small: it already runs beside the carry); the carry itself. The code is in A35's part of `shell/mod.rs` and `shell/pcb.rs`.
2. **The drop** stays synchronous: `tools::edit::drop` restores the items before its command, so they would jump back until the engine returns. Move the restore after the command first.
3. **Palette, menus, inspector, dialogs, other tools, the editors, the schematic** stay on the old path. The palette would stay open during the hold.
4. **Previews** for rotate and flip: none without the engine.
5. A measurement on a quiet machine, more rounds, and a p95 over many repeats of one action.
