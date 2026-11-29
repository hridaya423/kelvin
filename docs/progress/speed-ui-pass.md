# Progress: frame CPU and Rune's UI pass outside the board renderer (stream `speed-ui-pass`, item A10)

Branch `speed/ui-pass`, worktree `t3-9c551615-a4e1edc0daa4600d`. Build directory `C:/kelvin-build/target-speed-ui`, scratch `C:/kelvin-build/tmp-speed-ui`. Profile `perf`.

## The loop

`C:/kelvin-build/tmp-speed-ui/tools/loop.py <pan|drag|click|zoom> <n> <4070|UHD> <tag> [app args]` runs one gesture of `bench-app` on a copy of `jetson-agx-thor-baseboard` at 1440x900 and 120 frames per second, with the same scripts and the same frame windows as `xtask/src/bench_app.rs`, and prints the frame CPU p50, p95 and max, the `canvas:` GPU lines, and the count of `cargo`/`rustc` and `kelvin-app` processes of other agents. The program is `$APP` (default the build directory's `perf/kelvin-app.exe`).

The phase split comes from Rune's own profiler: `cargo build --profile perf -p kelvin-app --bin kelvin-app --features rune/frame-profile` and `RUNE_FRAME_LOG=<file>` (the loop sets it). `tools/split.py <gesture> <n> <frames.jsonl>` gives p50/p95 of each phase over the frames in the gesture windows. Sub-tree timings of the shell's view came from a temporary timing module (`tools/probes.patch`, never committed).

## The split before any change (RTX 4070 Ti, jetson, `dev` `8c4ddfd2d`)

Frames in the gesture windows, p50 (p95), ms. Machine loaded: 2 to 9 compiler processes of other agents.

| Part | pan | drag (as scored) |
| --- | --- | --- |
| whole frame | 6.98 (12.62) | 7.21 (12.36) |
| update (input, poll, commits) | 5.20 (9.88) | 6.27 (11.41) |
| commits in the frame | 2 | 2 |
| view phase (the shell's view function and its tree) | 3.37 (4.07) | 3.81 (8.56) |
| commit phase, view included | 4.24 (5.16) | 5.02 (10.04) |
| paint | 0.72 (0.93) | 0.90 (1.04) |
| apply | 0.43 (0.58) | 0.62 (0.83) |
| text shaping | 0.10 | 0.10 |
| layout | 0.01 | 0.01 |
| encode and submit (UI prepare, board passes, submit) | 1.90 (2.62) | 0.94 (1.09) |

The board renderer's own encode is 0.2 to 0.4 ms (the `canvas encode cpu` line). Allocation counts are 0.

Findings:

1. **Two commits in each frame with input.** The shell's `poll` returned "changed" on every frame. The cause: `navlib::connect` (the 3Dconnexion driver). Without the 3Dconnexion library the profile is refused, so the focused profile never equals the wanted one and `connect` reported busy on every poll. Rune then commits the poll's change before the input (the `split` of `frame_step`), and commits again after it: two view builds per frame, and one commit per frame also when nothing happens.
2. **One build of the shell's view costs 2.1 to 2.8 ms**, of which (each figure per build):
   - the crosshair (`cursor_view`): 1.0 to 1.4 ms. It runs the full snap search (`grid::best_snap`) with a throw-away snapper on every build. Of that, `construction::hover_batch` (the scene's `hit_test` at the pointer) takes 0.67 to 0.85 ms and only feeds a construction proposal into the throw-away snapper; the anchor query takes 0.16 to 0.34 ms (0.10 to 0.27 ms of it in `footprint_anchors`).
   - the group frames (`group_frame::overlay`): 0.35 to 0.56 ms. It collects every group of the board and its footprints and builds the group tree on every build, also when no group is selected or entered.
   - the grid dots (`grid_view`): 0.2 to 0.3 ms.
   - the layers panel: 0.13 to 0.23 ms; every other panel (properties, status bar, strips, toasts, history): under 0.1 ms each.
   - the poll's own work (read-outs, details, tool poll): under 0.03 ms.
3. **The scored "drag of one footprint" on jetson is not a drag.** `tools::bench_drag_scene` selects the footprint with the most pads, J1, which is locked: the move tool refuses ("Locked items"), and the gesture measures pointer moves over a selection. The scene now picks the movable footprint with the most pads.

4. **A real drag of one footprint on jetson costs 0.3 to 0.45 s a frame**, nearly all of it in the move tool's input handler, not in the UI (probe build, 20 frames, RTX card, 8 to 16 compiler processes of other agents):

| Part of a drag frame | ms |
| --- | --- |
| live courtyard check (`courtyard::shades`: the engine query `pcb.courtyard_conflicts`) | 185 to 195 |
| move tool snap (`grid::best_snap`; of it the engine query `board.snap` through `engine_anchor`: 117) | 119 to 132 |
| view: snap guides and construction lines (`grid::guides`, `construction::draw`: one `find_by_uuid`, which lists every item of the board) | 29 to 37 |
| scene translate of the moving handles | 2.5 |
| crosshair snap in the view | 1.5 to 1.8 |
| dynamic ratsnest | 0.8 to 1.1 |

The engine query `pcb.courtyard_conflicts` clones the whole board, loads the design and net settings, rebuilds the component classes and the DRC rules engine for every new offset (`crates/engine/src/core/pcb_courtyard_conflicts.rs`); only the courtyards are cached. `board.snap` with construction items is engine work too.

5. **Rune's UI pass on the UHD 770 (part b).** Instances of the UI in a click run: 4,114 (3,082 segments, most of them grid dots; 904 glyphs; 74 rects; 39 shadows, already drawn as bands around opaque panels; 7 offscreen layers of 0.08 Mpx). A pan run: 3,806. Leaving one kind out of the UI pass (a probe, `KPROBE_DROP`) on the UHD 770, click run, UI pass p50: none left out 13.3 to 14.7 ms; shadows 14.1; glyphs 14.1; segments 16.0; rects 9.0 to 11.3; **the board slot 6.5**. The board slot is the cost: on 681 of 899 still frames the slot drew the full 100-layer composite, not the cached board texture. Cause (probe in `crates/render/src/renderer.rs`, not committed): on the first frames after the board opens, the canvas sits in a fading Rune layer of format `Rgba16Float`, and `render_layers` makes the board texture in that format. Later frames draw into the `Rgba8Unorm` frame target; `composite` finds the format different and draws the full composite, while `render_layers` sees an unchanged key (view, tones, background, mirror, size: the target format is not in it) and never makes the texture again. A camera move rebuilds it, so a pan recovers after its first move, and a click or drag run that never moves the camera pays the full composite on every frame: that is why those runs cost twice a pan. The cure is in `crates/render` (this brief keeps out of it): put the target format and its linear flag in the key of `render_layers` (or set `changed` when `composite` finds the board texture in another format). Expected: the UI pass of a still frame on the UHD 770 from about 13 ms to about 6.5 ms (the figure with the slot left out, plus 0.2 ms for the texture draw).

What remains of the UI pass without the slot, 6.5 ms on the UHD 770, is not one kind of instance: leaving out shadows, glyphs or segments changed nothing measurable, rects about 2 to 5 ms (the full-window canvas background and the panel fills). The machine was shared with other agents' `kelvin-app` and `sch_snap`, which use the same GPU; UHD readings varied by about 20 % between back-to-back runs.

## What changed

1. `navlib/host.rs`: `connect` reports a change only when the focused profile changed (commit `924ef572f`).
2. `tools/mod.rs`: `bench_drag_scene` picks the movable footprint with the most pads (commit `ddd2d7fb3`).
3. `tools/group_frame.rs`: keeps only the groups that are selected or entered before it builds the group tree; with none, it returns at once. Same output (commit `dc3a2798c`).
4. `tools/grid.rs`, `tools/pick.rs`: `grid::snap_point` is the snap of a throw-away snapper (the crosshair and the pick tool); it skips the construction proposal, whose only effect is on that snapper. Same point (commit `dc3a2798c`).

Tried and not kept: one pass over the board for all construction items in `construction::draw` (no measured gain: of the two items in a footprint drag, one is a clone). `vendor/rune` is unchanged.

## Numbers

### Loop, back to back (jetson, RTX 4070 Ti, frames in the gesture windows, p50 / p95 / max ms)

Rune's profiler build (`frame-profile`), the same machine load class (2 to 9 compiler processes of other agents):

| Gesture | `dev` | navlib fix | navlib fix and view cures |
| --- | --- | --- | --- |
| pan | 6.98 / 12.62 / 17.71 | 5.58 / 7.04 / 8.69 | 5.58 / 6.61 / 7.82 |
| drag as scored (pointer moves over the locked J1) | 7.22 / 12.36 / 13.58 | 5.46 / 8.72 / 9.39 | 5.36 / 8.39 / 9.10 |
| commits in a frame with input | 2 | 1 | 1 |
| view phase p50 (pan) | 3.37 | 2.12 | |
| one build of the shell's view | 2.1 to 2.8 | | 1.9 to 2.0 (crosshair 1.0 of it before the snap cure) |

Plain `perf` builds, `dev` plus the scene fix (`before`) against all cures (`after1`), on a machine with 10 to 26 compiler processes of other agents: pan 11.81 / 19.70 / 39.17 against 9.71 / 16.31 / 58.68; real drag 399 / 667 / 1,011 against 311 / 936 / 2,621 (the drag is bound by the engine queries above, and the second run had 26 compiler processes beside it). UHD 770, UI pass p50 of the canvas timer: pan 6.47 against 6.42; click 25.2 against 15.6 (the click run no longer commits on every idle frame).

### `cargo xtask bench-app` (2026-11-29 21:00, branch at `dc3a2798c` plus the construction pass that was then taken out, 13 compiler processes of other agents at the start)

The table is kept in `C:/kelvin-build/tmp-speed-ui/scoreboard-app-after.md`; `docs/speed/scoreboard-app.md` is not changed on this branch. Load reference, a row this branch does not touch: open jetson, first frame CPU 4,290 ms (RTX) against 870 ms in the committed scoreboard, and app start 1.7 to 2.5 s against 0.57 s: the machine was about 2 to 5 times slower than for the committed run.

Frame CPU on jetson, p50 / p95 / max ms, committed scoreboard (`9397b8baf`, 1 compiler process) against this run:

| Gesture | RTX before | RTX after | UHD 770 before | UHD 770 after |
| --- | --- | --- | --- | --- |
| pan | 10.4 / 13.8 / 25.5 | 5.5 / 8.6 / 29.0 | 11.7 / 14.5 / 23.9 | 7.2 / 12.0 / 20.8 |
| zoom step | 6.4 / 8.3 / 27.0 | 1.9 / 4.1 / 58.7 | 9.2 / 11.2 / 28.9 | 1.9 / 6.0 / 361.7 |
| zoom to fit | 6.8 / 8.0 / 10.4 | 4.7 / 6.4 / 23.1 | 9.3 / 11.0 / 11.8 | 7.3 / 15.2 / 37.3 |
| click (selection) | 7.9 / 14.6 / 780.9 | 2.2 / 9.0 / 1,595.1 | 11.2 / 18.3 / 862.0 | 2.2 / 8.1 / 1,037.1 |
| drag of one footprint | 10.1 / 15.3 / 19.9 (no drag: J1 is locked) | 320.4 / 457.3 / 630.2 (a real drag of U21) | 12.5 / 18.6 / 23.1 | 358.1 / 587.5 / 957.0 |
| window resize | 7.0 / 8.5 / 10.8 | 4.9 / 7.6 / 20.9 | 8.8 / 11.1 / 20.1 | 6.1 / 9.0 / 18.5 |

The p50 of zoom step and click fell most: their windows hold many frames without input, and those frames no longer commit. The max of click is the pick at a click (item A1b, `speed/click-2`). UI pass on the UHD 770 (canvas timer, `ui+composite` p50): pan 6.41, zoom step 6.46, click 13.35, drag 15.91, resize 6.00; the click and drag figures carry the board composite of the stale cache (finding 5).

## Pixels

`tools/snaps.py` snaps jetson at 1440x900 on the RTX card with the `before` and `after` programs: the board open, `--scene selection` (one item selected, the properties panel), `--scene board-tools-flyout` (a menu open), and `--scene bench-drag` with 30 pointer moves (a drag in progress, crosshair, courtyard shade). **0 different pixels in each of the 4 pairs.** Files: `C:/kelvin-build/tmp-speed-ui/snaps/before/*.png`, `C:/kelvin-build/tmp-speed-ui/snaps/after/*.png`; `after/drag.png` was opened and shows U21 moving with its conflict shade.

## Tests

`cargo check --workspace --all-targets`: passes. App tests (`cargo test --profile perf -p kelvin-app --bin kelvin-app`, with `KELVIN_REF` set) filtered on the touched code: navlib 27, tools::grid 6, snap 29, group 40, extension 8, pick 41, cursor 38, crosshair 5, courtyard 2, move 106: all pass. `cargo xtask comments`: 0 forbidden. `vendor/rune` is unchanged, so Rune's tests were not run.

## Still over the bar, and why

- **Drag of one footprint: 0.3 to 0.45 s a frame**, in the engine: `pcb.courtyard_conflicts` (185 to 195 ms: a board clone, settings loads and a DRC rules engine for every offset) and `board.snap` with construction items (117 ms). Cure in `crates/engine` (outside this brief): keep the cloned board, the settings, the component classes and the rules engine over the moves of one footprint (keyed by the engine revision, as the courtyards already are) and move only the moving footprints; find the construction items without listing every board item. Then the 29 to 37 ms of `construction::draw` in the view (also one `find_by_uuid` for each item).
- **UI pass on the UHD 770 in click and drag runs: about 13 to 16 ms**, from the stale board cache in `crates/render` (finding 5). The fix is two lines in `renderer.rs`; expected about 6.5 ms.
- **Pan p95 on the RTX card: 8.6 ms in the loaded bench run** (6.6 to 7.0 ms in the loop). What is left of a pan frame: one view build of about 1.9 ms (crosshair snap about 0.3 to 0.5 ms after the cure, grid dots 0.2 to 0.3, layers panel 0.15), Rune's commit, paint and apply about 1.5 ms, and the encode and submit of the board passes 1.9 to 2.2 ms. Next steps there: `memo` for the panels that do not change during a gesture (Rune has it; Kelvin uses it nowhere), and the anchor query of the crosshair (`footprint_anchors`, 0.1 to 0.27 ms).
- **The click max** (1.0 to 1.6 s on a loaded machine): the pick at a click, item A1b.
