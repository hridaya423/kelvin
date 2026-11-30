# Progress: render cost of an edit and scene memory (stream `speed-render-scene`, item A28)

Branch `speed/render-scene` (from `dev` `60555b3d1`), worktree `t3-d8e535d5-29dac77ac654760f`. Start 2026-11-30 about 17:05, time limit 5 hours. Board: jetson-agx-thor-baseboard, copied from `C:/kelvin-build/bench/boards` for each run.

Build directory `C:/kelvin-build/target-speed-scene`, profile `perf` only. Scratch `C:/kelvin-build/tmp-speed-scene` (my files in `a28/`). Run output under `D:/kelvin/build/run-speed-scene`.

## Tools (`C:/kelvin-build/tmp-speed-scene/a28/`)

- `b.sh <cargo args>`: the cargo guard (stops under 21 GB free on drive C, prints the cargo and rustc counts, sets the build directory, `TMP`, `TEMP` and `KICAD_CLI`; `TL` sets the time limit, default 590 s). `bb.sh`: the one build command that I use for the app and the two examples together (a build with `-p kelvin-render` alone compiles the engine once more, 9 minutes).
- `bin-start/`: `kelvin-app`, `pcb_bench`, `pcb_snap` of the start commit `60555b3d1`. `bin-start-p/`: the start app with the timers of `probes.patch`. `bin-end/`: the final programs.
- `actions.py <adapter> <tag> [snap]`: A24's action script, work folder `D:/kelvin/build/run-speed-scene/work`.
- `probes.patch`: temporary timers in `show_items` and `update_items` (`kprobe show paint .. insert ..`, `kprobe update paint .. place ..`), never committed.
- `pcb_bench --rebuild U21,1,0.5` (committed): besides A19's patch times, it now times the show of the restored footprint after a delete patch (the app's undo path: a thread copy, `patched`, `share_with`, `inherit_upload`, then `show_items`), and the repaint of a move with and without a copy that a thread holds.

## Changes

1. `266cfb81e` Scene: `Scene::insert_more` places the encoded shapes of one painted item in one pass. Per shape: one bounds pass that also gives the chunk boxes, no write of an emphasis, lod or tint that equals the value in place, the layer of the previous shape reused (also in `fits`). `place_box` computes the chunk boxes once. The hit index takes new entries into a list (`fresh`) that a query scans with the cell rule of the grid (`admits`), so a query returns the same entries as before; at 16,384 entries the list goes into the cells in parallel bands. The slot layout is the same as before: the same slot ids and pool ranges in the same order.
2. `88d31c7c9` Hit index: the cells are one flat entry array with an offset table (built in two parallel passes); entries added later go into per-cell lists that are made at the first flush.

## Decisions

- **The slowness of the undo of a delete in the app is mostly contention.** In isolation (`pcb_bench`, quiet machine) the show of U21 (675 items, 11,960 shapes) took 8 to 16 ms at the start and 3.4 to 6 ms after change 1. In the app the same call took 25 ms at the start and 25 ms after the change (paint 10, insert 15 to 17). The scene was not shared (I probed the `Arc` counts of the slots and of every pool: no copy-on-write), the free slots and free ranges were enough (no growth). The difference: the pick geometry of the delete (`spawn_pick_fill` in `crates/app/src/shell/pcb.rs`, a full refill after a hand-over, 1.6 to 3.9 s on all cores) runs while the undo's frame B runs. A dedicated thread pool for the paint did not help (tried, removed). This is outside my paths; the next item for the app: keep the pick geometry on a delete (carry it as for a move) or run the refill with fewer threads or at a lower priority.
- **A copy held by a thread costs 115 to 190 ms** for any edit of the UI scene (the layer pools and the slots are cloned). In the app it does not occur on the edit path, because `prepare_board_rebuild` first waits for the running rebuild (`finish_board_rebuild` blocks on the channel). That wait itself (up to the rest of the rebuild, about 0.7 s) is the larger fault; it is outside my paths.
- **Kept geometry for the undo: not done.** The paint is 1 to 3 ms of the show on a quiet machine. The plan: `patched` keeps the encoded shapes of the released items with their item value (`Arc<Footprint>`), and `show_items` takes them when the restored item is equal and the painting view is the same.
- **No change to the GPU formats.** A smaller prim (48 bytes) changes the shaders; the time of this item did not allow a pixel-checked port.

## Measurements

Bench (`pcb_bench --rebuild U21,1,0.5`, jetson, 0 to 6 rustc beside):

| Part | Start | End |
| --- | ---: | ---: |
| Show of the restored U21 (paint + insert) | 7.9 to 16.2 ms (insert 7 to 12.6) | 3.4 to 6.1 ms (insert 1.6 to 2.9) |
| Repaint of the move of U21, placement part | 4.4 to 9.4 ms | 2.3 to 3.3 ms |
| Repaint with a copy held by a thread | 153 to 195 ms | 115 to 150 ms |
| Hit index build | 118 ms, 60 MB held | 104 ms, 44 MB held |

App, actions script on the RTX 4070 Ti (start with timers against the branch with timers, 2 rustc beside), U21 rows:

| Timer | Start | End |
| --- | --- | --- |
| show of the undo of the delete (paint / insert) | 44.4 / 18.3 ms | 7.8 to 11.8 / 15.2 to 21.7 ms |
| update of 675 items, placement | 5.3 to 15.4 ms | 3.6 to 14.8 ms |

The app numbers vary by a factor of 3 between runs of the same program; the bar (2 ms RTX, 4 ms UHD) is not met in the app.

Final programs without timers, actions script, worst frame of each action (one run each, 4 rustc beside), start → end: RTX drop 55.7 → 47.1, rotate 53.0 → 36.3, flip 91.7 → 73.1, undo 67.0 → 44.2, lock 59.5 → 58.2, delete U21 58.8 → 42.0, undo of the delete 155.3 → 84.8, track delete 59.6 → 47.0 ms; UHD drop 87.1 → 97.1, rotate 46.2 → 32.3, flip 106.6 → 68.2, undo 78.2 → 64.8, lock 147.6 → 52.3, delete U21 75.4 → 55.3, undo of the delete 231.5 → 97.7, track delete 50.3 → 30.9 ms. These frames also hold the engine command and the view; the spread between runs is large.

## Remaining

- Kept geometry for the undo (see above).
- Memory: only the hit index (−16 MB heap). The other render holders stay as A23 described.

## Memory at rest (`mem.py rest`, jetson 1440x900, start and end back to back, 3 rustc beside)

| Adapter | Start | End | Target |
| --- | ---: | ---: | ---: |
| RTX 4070 Ti | 1,267, 1,266 MB | 1,238, 1,237 MB | 700 MB: not met |
| UHD 770 | 1,756, 1,754 MB | 1,728, 1,727 MB | 1,000 MB: not met |

## Frames, start against end (`loop.py`, frame CPU p50 / p95 ms, 2 to 9 cargo or rustc beside, another kelvin-app beside most runs)

| Gesture | Start | End |
| --- | --- | --- |
| drag U21, RTX | 9.59 / 16.47, 9.09 / 15.59 | 9.43 / 16.52, 10.01 / 20.80 |
| drag U21, UHD | 12.30 / 23.67, 15.15 / 35.79 | 12.25 / 21.96, 12.68 / 20.68 |
| pan, RTX | 7.35 / 11.46, 7.43 / 11.14 | 7.66 / 11.69, 7.41 / 9.94 |
| pan, UHD | 9.78 / 12.91, 9.68 / 13.58 | 10.45 / 14.64, 10.28 / 14.47 |

- Drag and RTX pan: the differences are inside the spread of two runs of one program.
- **UHD pan: the end program was slower in both pairs (p50 +6 %, p95 +7 to 13 %).** Not resolved. The start program always ran first, and A23 saw an order effect on the UHD card before. A pan after the open has no added hit-index entries, so the only changed code on that path is the query of the flat cell array. Next step: run the pairs in reversed order, then profile the hover query if the difference stays.
- Zoom: not measured (the time limit ended during the pan runs).

## Proof (end `88d31c7c9` against start `60555b3d1`)

| Check | Result |
| --- | --- |
| px (`proof/pxall.sh`, 60 `pcb_snap` pictures, 6 variants of 5 pictures on each adapter) | 0 different pixels in all 60 |
| Scene digests (`proof/dg.sh`, 6 boards, 2 adapters) | 12 of 12 equal |
| `snaps.py`, RTX | 9 of 9 with 0 different pixels |
| `snaps.py`, UHD | 8 of 9 with 0; `drag` 132 pixels (the known noise of this case: 130 to 4,000 pixels between runs of one program) |
| Action script end picture | 0 different pixels on both adapters |
| `kelvin pcb render` (pic_programmer, video) | byte-identical PNG files |
| Pictures judged by eye | `work/f-end-UHD.png` (board after the ten actions), `proof/snaps/end-UHD/drag.png` (U21 dragged): board, highlight and panels drawn as at the start |
| `cargo test --profile perf -p kelvin-render` | 81 passed, 0 failed |
| `cargo test --profile perf -p kelvin-app --bin kelvin-app` | 1,527 passed, 1 failed (the known `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`), 24 ignored |
| `cargo check --profile perf --workspace --all-targets` | passes |
| Comments | no added line of the branch contains `//` (the xtask check was not built: its build compiles the engine once more) |

Run output: `D:/kelvin/build/run-speed-scene/` (`px.txt`, `dg.txt`, `snaps.txt`, `work/`, `proof/`, `render/`).
