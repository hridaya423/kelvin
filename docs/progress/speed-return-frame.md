# Progress: the return frame, the install frames and the coverage target (stream `speed-return-frame`, item A43)

Branch `speed/return-frame` (from `dev` `c01596ea3`), worktree `t3-5448c89b-35ccea4858d8086b`. Start 2026-12-01 about 03:35 (local), time limit 6 hours. Board: jetson-agx-thor-baseboard from `C:/kelvin-build/bench/boards`, a fresh copy for each run.

Build directory `C:/kelvin-build/target-speed-drag`, profile `perf` only. Scratch `C:/kelvin-build/tmp-speed-drag/a43`. Programs and run output under `D:/kelvin/build/run-return-frame`.

## Tools (`C:/kelvin-build/tmp-speed-drag/a43/`)

- `b.sh <cargo args>`: the cargo guard (21 GB floor, 590 s limit). `go.ps1 -tag <t> -cargs "<cargo args>"`: the same command as a detached process (`bd.sh`), log `log/<t>.log`, exit line `log/<t>.exit`. The app link takes more than 590 s under load.
- `probes.py <worktree>`: applies temporary timers (never committed). With `KPROBE=1` each timed part prints `kprobe <name> <ms>`; Rune's headless loop prints `kprobe f:update` and `kprobe f:frame <ms> t <ms>` at the end of each frame.
- `actions.py <adapter> <tag>`: A39's action script (open, drop U21, rotate, flip, undo, redo by the palette, lock, unlock, delete, undo, select a track, delete it); `WORK` sets the work folder.
- `parts.py <log> [min ms]`: the parts of each frame over the limit.

## Trace of the start program (`c01596ea3`, probed copy `bin-p0`, jetson, 1440x900, 2 to 4 rustc of other agents)

Headless action script, ms on the UI thread (the headless engine and rebuild waits are subtracted).

**Return frame of an edit** (the frame where the engine comes back), RTX: frame 19.6 to 43.8 ms. Parts: `refresh_parts` 11.7 to 25.7 ms, of it `prepare_board_rebuild_beside` 10.3 to 23.3 ms: the carry of the shown board (`carry_over`, on a scoped thread) 9.2 to 21.6 ms, while the document rebuild runs beside it on the UI thread (1.6 to 10.5 ms; the UI waits for the carry 1.4 to 15.8 ms more); `uploaded: canvas.scene.clone()` 0.3 to 1.1 ms; `set_selection` 0.7 to 1.7 ms; `start_board_rebuild` 0.4 ms; net navigator, net inspector, search pane, sheet, footprint and symbol editors: under 0.3 ms each (panels closed). Rune's view build and layout of that frame: 3 to 6 ms. Upload (`renderer.sync`) 0.7 to 6.0 ms, layer recording (`render_layers`) 0.8 to 5.4 ms. UHD: frame 20.8 to 54.7 ms, carry 8.3 to 24.0 ms, upload 1.0 to 14.2 ms.

**Install frame of a background rebuild** (`install_board`) in this script: 12 to 28 ms; `install_board` itself 1.6 to 5.6 ms (emphasis, net colours, alphas), the rest is Rune's view build (about 4 ms) and the draw. A41's 43 to 122 ms install frames came from the restyle of high contrast (`seq_disp.py`), not measured here yet.

**Install frame of a board open** (headless; the headless open uploads the whole scene in the install frame because the GPU parts reach the open thread too late): RTX 151 ms (install 28, upload 57, coverage target 4.2 ms for 1536x1024x23 slices, layer recording 8); UHD 191 ms (install 27, upload 72, coverage target 17.5 ms, layer recording 29).

## Cut 1: the command thread carries the shown board and builds the document (`846e0d43b`)

- At the first poll after the key frame (`hand_shown_board_over`, called from `poll` while the engine runs, and from `take_engine_back` in a headless run) the UI hands the shown `Pcb`, the shown scene, the sheet paths, the document's board and components and the net class cache to the command thread. It keeps drawing a clone of the scene; the hold runs no handler, so nothing hit-tests or writes that clone. The key frame has already uploaded the scene's dirty ranges, so the handed scene and the clone hold the same pending state.
- After the command, the thread (`Shown::prepare`) undoes a delete's hide, computes the board change from the diff as `refresh_after` does (`board_change`, `board_only`, now free functions), runs `carry_over` and builds the document (`built_document`, the former middle of `refresh_documents`) in parallel.
- At the return, `take_engine_back` swaps the carried `Pcb` and scene in (the clone is dropped on another thread) and leaves the carry and the document in `State.returned`; `prepare_board_rebuild_beside` uses the carry when it is for the same change and the same board `Arc`, and `refresh_documents` adopts the document (`adopt_document`, the former tail).
- Conditions: the carry moves only when the board would be carried in the background (waker, first frame, no tool, no running rebuild or waiting change); else the old path runs. A refresh with sheet changes builds its document on the UI thread as before.

Return frame after cut 1 (RTX, `bin-p1`, 4 rustc): `refresh_parts` 1.5 to 4.9 ms (was 11.7 to 25.7); the frame 12.0 to 28.5 ms. The thread's added time (carry and document, after the command): 23 to 81 ms under that load.

## Cut 2: the refresh one frame later (`41297487f`)

`take_engine_back` sets `defer_refresh` around the former tail, so `refresh_later` stores A24's edit tail and wakes; `poll` runs `take_engine_back() || finish_edit()`, so the tail runs in the next frame's poll. The return frame holds the join, the swap of the carried board, the toast, Rune's view build, the upload and the draw; the next frame holds the refresh (document adoption, selection, panels, the rebuild start). `refresh_parts` clears `State.returned` at its end.

RTX, `bin-p2`, 5 to 6 rustc beside (rebuild waits of 300 to 500 ms show the load): return frames 6.9 to 32.0 ms (the parts: own work 0.2 to 1.3 ms, Rune's view build and layout 3 to 6 ms, upload 0.9 to 13.6 ms, layer recording 0.7 to 7.9 ms); refresh frames 9.1 to 16.6 ms (`refresh_parts` 1.9 to 7.5 ms, Rune 4 to 6 ms).

## Cut 3: the coverage target's first size (`170377486`)

`target_capacity` gives the first target the canvas size, not the size rounded up to 256 pixels; a target is kept while it holds the canvas (`have >= need`, which is the old test for sizes in 256-pixel steps). The composite reads the coverage, lit and paint targets with `textureLoad` at the pixel, so the size of the target does not change a pixel. The resize test gives the same counts (3 makes for a growth of 700 points, 1 for a shrink). Measured size and memory: see the end proof.

## Cut 4 (in progress): staged upload of large layer changes

Restyle install frames (A41's `seq_disp.py`, RTX, `bin-p2`, 6 rustc): 65 to 171 ms, of it `renderer.sync` 41 to 153 ms: the restyle changes whole layers (layer 4: 290,915 primitives, 11.4 ms; layers 20, 22, 65, 69, 71, 97, 100: 2 to 15 ms each). Design: the compositor publishes a `Stager` on the canvas (device, queue, the renderer's layouts and serial); the rebuild and restyle threads call `stager.stage(&mut scene)` after `share_with`, which writes each layer with 32,768 or more changed items into new GPU buffers and keeps them on the scene (`Scene.staged`). `inherit_upload` clears the dirty ranges of those layers (the new buffers hold the whole layer); `Renderer::sync` adopts the buffers, or marks the layers whole when the staged buffers belong to another renderer, and a scene replaced before its staged buffers were adopted marks those layers whole in its successor.

After cut 4 (RTX, `bin-p4`/`bin-p5` with timers inside `sync`, 3 rustc): adoption of the staged layers 0.07 to 0.19 ms; the restyle install frames 25 to 101 ms, of it the shared buffers 12 to 36 ms and the layers 6 to 47 ms. The shared buffers are `look_of` (one entry per primitive, 2.3 million): the restyle changes 1.3 to 1.8 million of them in 312 to 745 ranges, and each range is one `write_buffer` call (12.5 to 19 ms); one write of the whole buffer takes 2.6 to 4.7 ms.

## Cut 5 (in progress): one write for nearby dirty ranges

`Grown::write` joins dirty ranges whose gap is 64 KiB or less into one `write_buffer` call. The items in a gap hold on the CPU what the GPU buffer already holds (the dirty ranges are the only differences), so the buffer gets the same bytes.

## For the orchestrator

- 2026-12-01 04:40: drive C at 20.0 to 20.6 GB free, under the 21 GB floor; my cargo commands wait. I pruned my build folder's artifacts older than 3 hours (rule 15).
- 2026-12-01 04:49: the probed build `p4` refused (drive C under 21 GB). 05:03: drive C 19.4 GB free, still refused; drive D 69.8 GB free. 05:26: drive C 27.8 GB free; the build ran again.
