# Progress: the return frame, the install frames and the coverage target (stream `speed-return-frame`, item A43)

Branch `speed/return-frame` (from `dev` `c01596ea3`), worktree `t3-5448c89b-35ccea4858d8086b`. Start 2026-12-01 about 03:35 (local), time limit 6 hours. Board: jetson-agx-thor-baseboard from `C:/kelvin-build/bench/boards`, a fresh copy for each run.

Build directory `C:/kelvin-build/target-speed-drag`, profile `perf` only. Scratch `C:/kelvin-build/tmp-speed-drag/a43`. Programs and run output under `D:/kelvin/build/run-return-frame`.

## State at the end (2026-12-01 09:05)

Commits: `846e0d43b` (carry and document on the command thread), `41297487f` (refresh one frame later), `170377486` (coverage target at the canvas size), the staged-upload commit and `b12e9e63c` (rebuild and restyle threads write large layer changes into new GPU buffers; replaced buffers dropped on another thread), `421912016` (one write for nearby dirty ranges), `4b54bfd84` (box the prepared document; test helper).

- Pictures and files: unchanged (see the end proof below). UHD `edit-click` 0 wrong of 40.
- Tests: `cargo check --profile perf --workspace --all-targets` exit 0; `kelvin-render` 84 passed; `kelvin-app` 1,534 passed, 6 failed (2 known, 3 that fail the same way on the start code, 1 caused here and fixed in `4b54bfd84`); `xtask comments`: 0 forbidden in 0 files.
- **The frame goals are not met** (8.33 ms RTX, 16.7 ms UHD). Return frames: RTX worst 438.6 → 27.1 ms, UHD 56.6 → 19.9 ms (quiet runs). Restyle install frames: RTX 108.2 → 31.4 ms, UHD 126.7 → 67.8 ms. Open frames: RTX 37 to 43 → 30 ms, UHD 177 to 202 → 61 to 88 ms. Memory at rest: unchanged within run-to-run noise. Remaining measured causes: see "Goal: not met" below.
- Signatures that A44 calls are unchanged (`engine_call`, `send_call_away`, `send_history_away`, `take_engine_back`, `finish_edit`). New: `hand_shown_board_over()`, which `poll` calls while the engine runs; anything that waits for the command thread without `poll` must call it, or the thread waits for the shown board.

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

## Cut 4: staged upload of large layer changes

Restyle install frames (A41's `seq_disp.py`, RTX, `bin-p2`, 6 rustc): 65 to 171 ms, of it `renderer.sync` 41 to 153 ms: the restyle changes whole layers (layer 4: 290,915 primitives, 11.4 ms; layers 20, 22, 65, 69, 71, 97, 100: 2 to 15 ms each). Design: the compositor publishes a `Stager` on the canvas (device, queue, the renderer's layouts and serial); the rebuild and restyle threads call `stager.stage(&mut scene)` after `share_with`, which writes each layer with 32,768 or more changed items into new GPU buffers and keeps them on the scene (`Scene.staged`). `inherit_upload` clears the dirty ranges of those layers (the new buffers hold the whole layer); `Renderer::sync` adopts the buffers, or marks the layers whole when the staged buffers belong to another renderer, and a scene replaced before its staged buffers were adopted marks those layers whole in its successor.

After cut 4 (RTX, `bin-p4`/`bin-p5` with timers inside `sync`, 3 rustc): adoption of the staged layers 0.07 to 0.19 ms; the restyle install frames 25 to 101 ms, of it the shared buffers 12 to 36 ms and the layers 6 to 47 ms. The shared buffers are `look_of` (one entry per primitive, 2.3 million): the restyle changes 1.3 to 1.8 million of them in 312 to 745 ranges, and each range is one `write_buffer` call (12.5 to 19 ms); one write of the whole buffer takes 2.6 to 4.7 ms.

## Cut 5: one write for nearby dirty ranges (`421912016`)

`Grown::write` joins dirty ranges whose gap is 64 KiB or less into one `write_buffer` call. The items in a gap hold on the CPU what the GPU buffer already holds (the dirty ranges are the only differences), so the buffer gets the same bytes. Measured (`bin-p6`, RTX, 16 rustc beside): `look_of` 12.5 → 4.4 ms (312 ranges), 19.0 → 3.8 ms (600 ranges), 16.9 → 2.7 ms (745 ranges).

## End proof (programs: start `bin-start` = `c01596ea3`; end `bin-end` = `421912016`, no timers)

- `cargo check --profile perf --workspace --all-targets`: exit 0 (121 s); no warning in a file of this branch.
- `cargo test --profile perf -p kelvin-render`: 84 passed, 0 failed (08:54, 44 s). `xtask comments` (built in `perf`, not the alias): 0 forbidden in 0 files.
- Snapshots (`a43/snaps2.py`, the 14 cases: board, selection, menu, drag, dropped, edit-click, click-menu, click-end and A41's hc1, hc2, hc3, hc-layer, hc-select, hc-delete; start against end): RTX 0 different pixels in all 14. UHD 0 in 12; `drag` 107 (the known UHD noise); `edit-click` 22,036 in that one run, spread thinly over the whole window including panels (a picture at another animation step).
- UHD `edit-click`, 40 runs of the end program against the start program's picture (`a43/ec.py`): **0 wrong of 40**.
- `px` (`a43/pxall.sh`, `pcb_snap` of `c01596ea3` against `pcb_snap` of the end, plain, drag, dim, first selection, deselection, first picture x board, footprint, pad, flip, pic x both adapters): **60 of 60 with 0 different pixels**, largest channel delta 0. (The earlier `px2.sh` passed the branch flags to the start program too; fixed before this run.)
- Action script with save (`tmp-speed-ui/tools/actions.py`, copied to `a43/save_actions.py` with its work folder under `D:/kelvin/build/run-return-frame/save`; `SAVE=1 KEEP=1`): the saved `jetson-agx-thor-baseboard.kicad_pcb` is byte-identical between start and end on both adapters, and the final pictures have 0 different pixels. `power.kicad_sch` differs in one line: the `uuid` of a table (line 11329). It also differs between two runs of the start program (RTX against UHD): a fresh UUID for each load, not a change of this branch.
- Early input after an open (`a43/early.py`: click, hover, Cmd+F at 0.5, 2.0, 6.0 s; compared on RGB, because `early.py`'s own check uses `getbbox()` of an RGBA picture, which looks at alpha only and always says 0): at 2.0 and 6.0 s start and end are identical on both adapters, and equal to each other's 6.0 s picture. At 0.5 s (before the first full frame at 0.75 to 1.0 s) both programs give one of three pictures from run to run: the 6.0 s picture, the picture without the click's menu (74,305 to 75,224 pixels), or the find palette state (1,294,353 pixels). Four runs each: start RTX 2 of 4 equal, end RTX 4 of 4; start UHD 0 of 4, end UHD 0 of 4. The start program shows every outcome that the end program shows; the race is older than this branch.

- Whole `kelvin-app` suite (08:39, with the fixed helper, before the boxing below): 1,534 passed, 6 failed, 26 ignored (384 s). The failures: `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in` (known); `the_plot_fills_while_the_run_goes_and_the_end_of_the_run_gives_the_final_traces` (the known simulator timing test, under load); the two `edit_tail_tests` above and `board_rebuild_tests::a_selected_footprint_deleted_while_a_rebuild_runs_is_described_from_the_shown_board_without_a_panic` (:148, "a click picks from the drawn board"): **all three fail the same way on the start code** (run at 08:38 and 08:52 on `c01596ea3`'s `crates`); and `stack_tests::state_stays_small_...` ("State is 31680 bytes", limit 28,864): **caused by this branch** (`State.returned` held the prepared `Document` inline). Fixed in `4b54bfd84` (`Option<Box<Prepared>>`); the re-run of `stack_tests`, `board_rebuild_tests` and `engine_away` gives 7 passed and the one old `board_rebuild` failure.
- The end programs of the picture checks (`bin-end`) are `421912016`; `4b54bfd84` changes only where the prepared document is stored (a box) and a test helper.

## Frame times, start against end

Programs with the same timers: `bin-p0` (`c01596ea3` + timers) and `bin-p6` (`421912016` + timers). Frame time on the UI thread, less the headless engine and rebuild waits (`a43/frames.py`). Runs `q*` at 08:25 to 08:30 with 1 to 2 rustc of other streams beside; other runs as named. With n = 8 or fewer frames per run, p95 is the worst frame of the run. Raw logs: `D:/kelvin/build/run-return-frame/{actions,disp,open}`.

**1. Return frame of an edit** (A39's action script, 8 edits through the command thread per run; worst / median):

| Adapter | Start | End |
| --- | --- | --- |
| RTX 4070 Ti | 438.6 / 44.4 (`q`, 1 rustc); 43.8 / 30.6 (`p0`, 2 to 4); 62.8 / 43.4 (`m-3`, 10) | 27.1 / 18.3 (`q`, 1); 27.0 / 13.5 (`m-2`, 2); 34.8 / 16.5 (`m-3`, 3) |
| UHD 770 | 56.6 / 41.7 (`q`, 1); 54.7 / 42.3 (`p0`); 46.9 / 31.1 (`m`, 2) | 19.9 / 16.2 (`q`, 1); 18.1 / 12.6 (`m`, 2) |

Since cut 2 the refresh runs in the next frame. That frame, end program: RTX 6.0 to 17.2 ms, UHD 7.9 to 14.0 ms. The two edits that do not go through the command thread (the drop at 0.5 s and the palette redo at 5.4 s, A44's entry points) still refresh in their own frame: 34 to 209 ms in both programs.

**2. Install frame of a background restyle or rebuild** (A41's `seq_disp.py`, 7 install frames per run; worst / median):

| Adapter | Start | End |
| --- | --- | --- |
| RTX 4070 Ti | 108.2 / 47.1 (`q`, 1); 190.9 / 42.1 (`m`, 6) | 31.4 / 16.1 (`q`, 2); 53.1 / 12.6 (`m`, 2) |
| UHD 770 | 126.7 / 49.2 (`q`, 2); 84.9 / 36.3 (`m`, 3) | 67.8 / 15.4 (`q`, 2; 36.7 ms of it is the coverage target made again for 24 slices); 38.3 / 12.4 (`m`, 2) |

The plain rebuild installs of A39's script: RTX 14.9 / 11.4 → 92.0 / 14.4 (`q`); UHD 15.7 / 11.8 → 13.4 / 10.7. The 92.0 ms frame (`qp6-4070`, 2.1 s): `take_rebuilt` 137.9 ms against a headless rebuild wait of 79.4 ms and an install of 1.7 ms; about 57 ms are not covered by any timer. Not explained; the other 9 installs of that run are 6.4 to 14.4 ms.

**3. Install frame of a board open** (real-time open, `a43/openrt.py`, two runs each):

| Adapter | Start | End |
| --- | --- | --- |
| RTX 4070 Ti | 42.8, 37.1 ms (3 to 4 rustc) | 30.4 ms; 423.3 ms in one run where `install` took 380 ms against 4 ms in every other run (a stall of the machine) (2 rustc) |
| UHD 770 | 202.4, 176.7 ms (coverage target 89 to 95 ms) (3 rustc) | 61.2, 87.6 ms (coverage target 13 to 21 ms) (2 rustc) |

Runs where the whole machine stalled are not in the tables: in `m*-4070` (08:08) every part took 100 to 1,000 times its usual time (`in:to_appearance` 1,043 ms against under 1 ms; open frame 79.7 s), and frames of 2 to 6.6 s appeared where the timed parts summed to under 30 ms.

**Memory at rest** (`a43/mem.py rest`, working set 19 s after the first full frame, MB): RTX start 1,090, 1,093, 1,091; end 1,130, 1,090, 1,086. UHD start 1,443, 1,487; end 1,422, 1,474. Four earlier RTX runs at 08:20 never reached a first full frame within 60 s (another stream's GPU timing test ran) and are not counted.

**Goal: not met.** The frames are under 8.33 ms (RTX) and 16.7 ms (UHD) only in the refresh frame after an away edit on the UHD and in some medians. Measured remaining causes:

- Rune's view build and layout: 3 to 6 ms in every frame whose UI state changes, plus the present. Rune's `ui_prepare` in the open frame: 4 to 12 ms. Outside this item's paths.
- The coverage target: made in the open frame (UHD 13 to 21 ms, RTX 3.6 to 10 ms), and made again when the visible slice count grows (UHD 36.7 ms, RTX 6 to 8.6 ms). A38 measured that making it on the open thread contends with the UI thread in the driver.
- Restyle installs: many small layer writes (5 to 14 ms in sum), and a whole `look_of` write (2.3 million entries, 2.6 to 9 ms) when the restyle's base is not the uploaded scene.
- The lean-list sort of a layer whose dirty range changes the list (up to 1.5 to 7.7 ms).
- The edits that A44 has not yet routed through the command thread (drop, palette): 34 to 209 ms.

## The coverage target (for A36)

- Size: `target_capacity` (`crates/render/src/renderer/frame.rs`) gives the first target exactly the canvas size (`None => need`), not the size rounded up to 256 pixels. A target is kept while it holds the canvas and is at most `SHRINK_SLACK` larger than the fitted size; a growth past it makes `fit + TARGET_STEP`. Jetson at 1440x900: canvas 1440x872, 23 to 24 slices of `Rgba8Unorm` (4 layers per slice, one byte per layer per pixel): 115 to 120 MB, against 145 MB at 1536x1024.
- Why it is large: one byte per visible layer per pixel; jetson shows 92 to 96 layers. A smaller format cannot hold the same picture: the coverage is 8 bits per layer and the format packs 4 layers per texel, so there is no padding to remove.
- Made once and reused: yes while the size and slice count hold; made again when the slice count grows (a restyle that shows one more layer) or the window grows.
- The composite reads coverage, lit and paint with `textureLoad` at the pixel, so the target size never changes a pixel (`px` and the snapshots above: 0 different pixels).
- Measured: the UHD open frame's `Coverage::new` went from 89 to 95 ms to 13 to 21 ms with the exact size.

## For the orchestrator

- 2026-12-01 04:40: drive C at 20.0 to 20.6 GB free, under the 21 GB floor; my cargo commands wait. I pruned my build folder's artifacts older than 3 hours (rule 15).
- 2026-12-01 04:49: the probed build `p4` refused (drive C under 21 GB). 05:03: drive C 19.4 GB free, still refused; drive D 69.8 GB free. 05:26: drive C 27.8 GB free; the build ran again.
- 2026-12-01 06:02 to 08:02: the first run of the whole `kelvin-app` suite hung for two hours (my test binary, pid 58264, stopped by me at 08:02). Cause: the helper `back()` of `shell/edit_tail_tests.rs` loops on `engine_running()` and never polls; since cut 1 the command thread waits for the shown board, which `poll` hands over, so that loop never ends. The helper now calls `hand_shown_board_over()` in its loop, as `poll` does. In the app every poll while the engine runs hands the board over (`poll`'s early return), and `take_engine_back` hands it over before its join.
- 2026-12-01 08:05: drive C 16 GB free; the re-run of the tests refused; waiting. 08:27: 26 GB free; the tests ran.
- `edit_tail` and `engine_away` groups with the fixed helper (08:30): 4 passed, 2 failed: `a_view_key_sent_while_a_rebuild_runs_does_not_wait_and_ends_on_the_scene_of_keys_run_one_at_a_time` (edit_tail_tests.rs:233, "key 0 (pcbnew.InteractiveEdit.rotateCcw) leaves the first rebuild running") and `a_third_edit_key_on_one_selected_item_waits_beside_the_rebuild_and_ends_on_the_scene_of_edits_run_one_at_a_time` (:199, "rotateCcw rebuilds the board on a thread"). **The same two fail on the start code** (`c01596ea3`'s `crates`, built and run at 08:38: 4 passed, 2 failed, the same asserts at lines 232 and 198). Cause, read with a debug print: the state has a waker, so the rotate key goes to the command thread (`away` true), and the test then calls `finish_edit()` and expects a rebuild, but nothing takes the engine back between the key and the assert. They are older than this branch (A24's tests on A39's command thread); they belong to the edit entry points (A44).
