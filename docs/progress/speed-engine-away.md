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

## Measurements

(in progress)

## Proof

(in progress)
