# Progress: the pick off the frame (stream `speed-click-3`, item A1c)

Branch `speed/click-3` (from `dev` `846ebadec`), worktree `orch-work`. Build directory `C:/kelvin-build/target-bench-app` (profile `perf`), scratch `C:/kelvin-build/tmp-bench-app`. The small cut is `C:/kelvin-build/tmp-bench-app/click/run.sh` (see `docs/progress/speed-click.md`).

`cargo check --workspace --all-targets` passed on `dev` `846ebadec` (the merges `speed/connectivity`, `speed/click-2`, `speed/uhd-gpu`, `speed/bench` together) before any edit: no repair was needed.

## The change

1. **The guess runs on a thread.** `tools::board::point` is split into `gather` (the collector: scene hit test, text hits, footprint boxes, filters, hierarchy, the footprint covers and the obscured prune; it reads the scene and `Pcb`), `decide` (`guess` and the menu labels; it reads only the board snapshot, the pick geometry and plain data) and `finish` (the footprint handles and the candidates). `point` runs the three in a row, as before; the tests and every other caller use it. At the release, the select tool runs `gather` on the frame and, when the heuristics run (more than one hit), hands `decide` to a thread (`shell::pcb::spawn_pick_job`, board snapshot and `PickGeometry` behind `Arc`). A later frame applies the result (`take_pick`, `choose`) when no newer press or Escape came and the board is the same (`Pcb::holds`); else it picks again.
2. **The guess needs no `Design`.** The engine's `coverage` and `coverage_ratios` take the board and a table of the flash state of each plated-through pad candidate on each of its layers (`pad_flashes`, read on the frame from the design's connectivity). `Scope::of_board` builds a scope from a board; `Scope::with_design` calls it. The map of the scope's items is built on first use (`OnceLock`); before, each `coverage` call built it over the whole board.
3. **`text_hits` lays out only the texts under the cursor.** It filters the cached hit boxes first and then resolves the text of each hit, in place of listing every text of the board on each click.
4. **The owner map of the footprints** (`single_footprint_of`) is built by the fill thread after each board load, not on the first click with a selection.
5. **Memory:** the fill no longer renders every text with the inside error (`rendered` held both errors). The text area of a text candidate renders its inside shape when needed and caches only the area.
6. **Headless waits:** a headless frame that waits for the pick thread prints `kelvin: headless pick wait <ms> ms at <t> ms`.
7. **Headless timing:** a pick that needs the warm-up and then the guess keeps the release time of its click, so a headless run waits 0.5 s once per click, as before (`pick_since`). Without it, the last click of the bench script applied after the snapshot frame.
8. **`cargo xtask bench-app`** reads the `headless pick wait` lines of the app and subtracts each wait from the frame that waited; the row note gives the count and the longest wait. The small cut does the same (`C:/kelvin-build/tmp-bench-app/click/run3.sh`).

## What was not done, and why

- **Share the board with `Arc` in place of the snapshot copy (item 2): not done.** `Design.board` behind an `Arc` with copy-on-write (`Arc::make_mut` at each mutation) would copy the whole board at each mutation while the app holds the snapshot. The drag path mutates the board on every frame of a footprint move: `Engine::dynamic_ratsnest` calls `ConnectivityData::local_build(&mut Board)`, which runs `propagate_nets` on the board. That path would copy the jetson board on every drag frame. The connectivity code needs an immutable `local_build` first (stream `speed/connectivity`). The snapshot copy stays. The memory cut of this branch is the inside-error text shapes only (item 5 of "The change").
- **Keep the cache across board edits (item 3): not done, not measured.** `State::refresh(board_changed: bool)` and `rebuild_board` still build `Pcb` and its `PickGeometry` again after each edit; the fill then runs again off the frame (5.7 to 6.6 s of CPU on jetson in these runs, on half the cores), and a click before it ends warms its own values off the frame. No frame waits for it in a window. The time of an edit was not measured for lack of time.

## The small cut (RTX card, jetson, frames of the click windows, headless waits taken out)

| Run | Code | Compilers | p50 | p95 | max |
| --- | --- | --- | --- | --- | --- |
| e1 (`speed-click-2`) | the pick on the frame after the warm-up | 8 | 9.53 ms | 17.52 ms | 265 ms |
| f1 | this branch, first state | 7 | 7.59 ms | 19.86 ms | 93.1 ms |

The max frame in a 60 ms window per click (the release frame at about click + 83 ms, and the apply frame 0.5 s later):

| Run | Release frames (ms) | Apply frames (ms) |
| --- | --- | --- |
| e1 | 10.6 to 28.5 | 7.3 to 264.6 (the pick ran here) |
| f1 | 7.9 to 38.0 (84.3 for the first click, during the board load) | 8.8 to 31.5 |

The 93 ms frame of f1 and the frames over 40 ms before 0.9 s are frames of the board load, before the first release. The frames of 6.6 to 6.7 s (up to 59 ms) come at the end of the fill, with no click in them.

## Results: the whole `cargo xtask bench-app` (2026-11-29 21:17 to 21:35, `speed/click-3` `3838ff2bb`, 12 `cargo`/`rustc` processes of other agents at the start)

Before: the run of `docs/progress/speed-click-2.md` (15 processes at the start). The table of this run is in `C:/kelvin-build/tmp-bench-app/click/scoreboard-app-c3.md`; `docs/speed/scoreboard-app.md` is unchanged (the orchestrator's file).

| Row (jetson) | Adapter | Before p50 / p95 / max | After p50 / p95 / max |
| --- | --- | --- | --- |
| click (selection) frame CPU | RTX 4070 Ti | 8.9 / 18.5 / 46.6 ms | 8.3 / 17.1 / 29.2 ms |
| click (selection) frame CPU | UHD 770 | 12.4 / 22.5 / 38.6 ms | 8.5 / 20.0 / 65.2 ms |
| pan frame CPU (load reference, untouched) | RTX 4070 Ti | 10.9 / 14.3 / 22.6 ms | 11.9 / 24.9 / 38.9 ms |
| pan frame CPU (load reference, untouched) | UHD 770 | 14.0 / 19.2 / 46.5 ms | 11.4 / 17.3 / 332.0 ms |
| memory at rest (working set) | RTX 4070 Ti | 1,661 MB | 1,564 MB |
| memory at rest (working set) | UHD 770 | 2,492 MB | 2,287 to 2,296 MB |

The click rows take out 16 headless waits for the pick thread (longest 252 ms on the RTX card, 213 ms on the UHD 770): a window shows no such frame. The pan row, which this branch does not touch, has a p95 of 24.9 ms and a max of 332 ms in this run: the machine was busier than in the run before, and the click maxima are within the noise of the pan row.

## Proof of identical results

- The recorded replay `clicks_on_fixed_points_choose_the_recorded_candidates_in_the_recorded_order` passes with the recorded list unchanged. Its two direct calls of the engine API take the new arguments (`design.pcb()` and `pad_flashes`). `cargo test -p kelvin-app --bin kelvin-app -- tools::board tools::select board_pick click autostart select_actions`: 126 passed, 2 ignored. `cargo te -- select`: 73 passed, 2 ignored (among them the `pcb_select_point` tests). `cargo te -- pcb_select knockout text_polygons footprint_hull pcb_expand`: 11 passed.
- Snapshots (`C:/kelvin-build/tmp-bench-app/click/snap.sh g2`): `menu-g2.png` equals `menu-before.png` byte for byte, and `end-g2.png` equals `end-before.png` byte for byte. Judged by eye: the end state shows the segment /Recovery USB/USBC2_ID on In7.Cu with its properties. The first build (`g1`) failed the end snapshot: the last click applied after the snapshot frame; item 7 of "The change" fixed it.
- The `text_to_poly_set` split of `speed-click-2`: the perf `kelvin` of `84f15f1a5` (`dev` before `speed/click-2`) and of this branch ran `pcb drc --format json --severity-all`, `pcb export gerbers` and `pcb export svg -l F.Cu,F.Silkscreen,B.Silkscreen,F.Fab,Edge.Cuts` on jetson-agx-thor-baseboard, vme-wren, video, cm5_minima, openair-max and royalblue54L_feather (copies on drive C, script `C:/kelvin-build/tmp-bench-app/click/cmp_out.sh`). All 215 files are equal after the lines that hold the date of the run are removed (`%TF.CreationDate`, the `G04 Created by` line, the SVG title, `CreationDate` of the job file); the 6 DRC reports are byte-identical.
- `cargo check --workspace --all-targets` passes. `cargo xtask comments`: 0 forbidden.

## What is still over the bar, and why

- **The release frame: 8 to 38 ms on a loaded machine.** It still runs `warm_later` and `gather` on the frame: the scene hit test, the text hits, the footprint box loop, the footprint covers and the hierarchy filter, and `warm_later` repeats the hit test and the box loop. No timers ran in this branch. The next step is a split of those two by timers, then one shared pass for both, or the scene hit list as the only frame work.
- **The apply frame: 9 to 32 ms.** It runs `finish` (footprint handles, candidates) and `choose` (`set_selection`, the emphasis write, the properties panel text, about 18 ms by the first agent's table). The panel text off the frame was not done.
- **Memory at rest: 390 MB over the number before the pick cache** (1,564 MB against 1,173 MB on the RTX card), against a target of 100 MB. The board snapshot stays (see "What was not done"). The other caches that stay are the outside-error text shapes of the footprint texts (5,659 on jetson, used by the footprint covers) and the text covers.
- **Cache across edits:** not done (see "What was not done").
