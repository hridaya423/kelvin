# Progress: the frame of an edit, part 3 (stream `speed-edit-frame-3`, item A21)

Branch `speed/edit-frame-3` (from `dev` `20ce04136`), worktree `t3-33797968-3df9a0fc59906103`. Start 2026-11-30 10:42, time limit 4 hours. Board: jetson-agx-thor-baseboard, a fresh copy for each run.

Build directory `C:/kelvin-build/target-speed-gpu` (profile `perf` only). Scratch `C:/kelvin-build/tmp-speed-gpu` (my files in `a21/`).

## Tools (`C:/kelvin-build/tmp-speed-gpu/a21/`)

- `b.sh <cargo args>`: A19's cargo guard for this worktree (stops under 21 GB free on drive C, prints the `rustc` count, 590 s limit).
- `bin-start/`: `kelvin-app`, `pcb_bench`, `pcb_snap` of the start commit `20ce04136` (built 10:50, 7.6 min).
- `actions.py <adapter> <tag>` (A13's script, work folder `a21/work`), `table.py <tag-adapter>...`: action frame (worst frame within 300 ms of the action, headless waits removed), swap frame (the frame that installs the thread's scene, minus the headless wait) and thread result ("ready": time from the action to the result; `<= N` means that the result was ready at the fixed frame N ms after the action).
- `probes.py [undo]`: temporary timers (`kprobe <name> <ms>` on stderr), never committed.

## Start state (dev `20ce04136`, the joined state of A19 and A20)

Measured 10:50–10:52, 1 `rustc` of another agent beside each run. Times in ms.

| Action | RTX action | RTX swap | RTX ready | UHD action | UHD swap | UHD ready |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| drop (move U21) | 42.9 | 10.7 | 846 | 42.7 | 8.9 | ≤ 592 |
| rotate | 57.6 | 11.7 | 679 | 55.8 | 12.6 | 520 |
| flip | 71.1 | 10.3 | 680 | 68.6 | 10.8 | ≤ 508 |
| undo | 57.7 | 13.2 | 664 | 54.6 | 10.2 | ≤ 500 |
| redo (palette) | 66.7 | 10.1 | 635 | 63.4 | 10.6 | ≤ 500 |
| lock | 88.5 | 12.2 | 654 | 75.1 | 10.9 | ≤ 500 |
| unlock | 81.8 | 11.5 | 641 | 64.8 | 11.3 | ≤ 508 |
| delete U21 | 63.0 | 27.0 | 1,809 | 58.9 | 30.3 | 1,301 |
| undo of the delete | 137.4 | 22.3 | 1,587 | 102.4 | 21.7 | 997 |
| track delete | 46.0 | 23.6 | 2,072 | 41.8 | 31.7 | 1,463 |

## Disk

Drive C fell under 21 GB at about 10:50 (20.2 GB; other streams' builds). The guard stopped the first test build.

Drag of U21 (`loop.py drag 120`), start program, frame CPU: RTX p50 10.43, p95 20.72, max 37.51 ms; UHD 770 p50 11.17, p95 19.03, max 45.82 ms (1 `rustc` beside each).

## Changes written (not yet built: drive C under the floor)

1. A19's `damage.patch` applied without conflict (`Pool::inherit` returns whether its ranges are exact; `Scene::inherit_upload` keeps the slot damage only when every pool is exact and the images and palettes are equal; `clear_emphasis` damages each slot that it clears; `patched` no longer forces a whole draw).
2. `BoardScene::update_items` paints the items in parallel (as `patched` and `show_items` do) and then rewrites or re-places them in item order; it replaces `update_item` in `Pcb::repaint` (action frame), `Pcb::connect` (thread) and `set_selected_footprints`. The painting reads only the board, the inputs and the view, so the result equals the serial loop.
3. `Pcb::connect` repaints only the pads and vias whose `(uuid, layer)` flag differs between the old and the new inputs (symmetric difference), not the union of both flag sets. The painting depends on the inputs only through that set, and every paint of the scene used the old inputs, so the other items keep equal bytes.
4. `model::kept_components` replaces `same_components`: when the footprints keep their uuid and path, the kept list is updated in the rows whose reference, value or footprint id changed (row k is footprint k, as `components` builds it). New test `a_footprint_value_edited_on_the_board_updates_its_row_of_the_kept_component_list`.
5. Split of a whole draw: `parts = ceil(full / budget)` (was `round`), also for the parts left. A draw estimated between 1 and 1.5 budgets was one frame over the budget; it now takes two parts. This is the resize case at a low clock (estimate 10–12 ms against a part budget of about 7.3 ms on the RTX card).

## For the orchestrator

- Drive C under 21 GB from 10:51 (first refused cargo command, 20.2 GB) to 11:21 (19.6 GB). At 11:21 the build moved to `D:/kelvin/build/target-speed-ui` (rule 33; drive D 105 GB free; the folder holds A20's `perf` build).
