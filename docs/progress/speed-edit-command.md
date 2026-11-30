# Progress: the engine command of an edit (stream `speed-edit-command`, item A32)

Branch `speed/edit-command` (from `dev` `e19ec16fc`), worktree `t3-58f4011f-dbe30e83d4d58202`. Start 2026-11-30 21:45, time limit 6 hours. Board: jetson-agx-thor-baseboard from `C:/kelvin-build/bench/boards`, copied to a fresh folder in the scratch folder for each run.

Build directory `C:/kelvin-build/target-speed-worker`, profile `perf` only. Scratch `C:/kelvin-build/tmp-speed-worker` (my files in `a32/`: `c.sh` the cargo guard with the 21 GB floor, `blong.sh <tag> <cargo args>` the same as a detached run with `<tag>.log` and `<tag>.exit`, `sum.py <log>` the table of the timers).

## The engine-only loop

`crates/engine/src/core/edit_speed_tests.rs`, test `the_engine_time_of_each_edit_on_jetson` (ignored): opens a copy of jetson with `set_ratsnest_later(true)` as the app does, holds a board snapshot during each command as the app does, and runs the app's calls for move, rotate, flip, undo, redo, lock toggle, lock toggle, delete, undo, track delete, three rounds. Run the test program directly: `kelvin_engine-<hash>.exe edit_speed --ignored --nocapture --test-threads=1` with `TMP`, `TEMP` and `KICAD_CLI` set. Temporary timers (`kprobe <name> <ms>`) are never committed.

## Where the time of frame A goes (start commit, timers, 3 compilers beside, round 2)

| Command | total ms | parts |
| --- | ---: | --- |
| move | 47.6 | commands 13.7 (find 3.1), hooks 3.7, net recalculation 11.1, zone damage 15.7 |
| rotate | 79.4 | commands 44.6 (find 3 × 9.4), hooks 5.0, net recalculation 17.2, zone damage 11.9 |
| flip | 62.8 | commands 32.7 (find 4 × 4.0), hooks 4.5, net recalculation 14.0, zone damage 11.0 |
| undo | 18.8 | invert 8.6, net recalculation 9.8 |
| redo | 16.3 | invert 7.8, net recalculation 8.3 |
| lock toggle (unlocks U21) | 287.6 | commands 263.3 (the unlock of 11,500 children with a linear search for each), net recalculation 7.8, zone damage 13.1 |
| lock toggle (locks) | 56.8 | commands 24.5, hooks 4.2, net recalculation 11.7, zone damage 15.8 |
| delete U21 | 22.4 | commands 9.8, net recalculation 6.6, zone damage 4.0 |
| undo of the delete | 14.9 | invert 7.2, net recalculation 7.5 |
| track delete | 20.4 | commands 12.6, net recalculation 6.3 (clusters 27.8 inside the step's own propagation) |

Net recalculation parts: invalid net references 1.2–2.2, jumper pads 0.3–0.5, connection search 2–4, clusters 3–6, propagation 0.3–4.4.

## Changes (each is exact by construction)

1. `Design::find` and `Design::locate` use a uuid index per board and per screen (`design.rs`, `UuidIndex`). A screen's map is dropped on every mutable access to that screen (`screen_mut`) and all screen maps on every mutable access to the schematic (`schematic_mut`, `relink_sheets`). The board map is dropped on `pcb_mut` and `board_and_connectivity_mut`, and kept current by `insert`, `take` and `swap` (the commit paths), which shift the slots of the changed list. The net writes of the propagation do not change uuids or slots. The slots of one uuid stay in scan order, so `find` returns the same list in the same order as the scan. Test `the_uuid_index_of_find_equals_a_scan_of_every_document_after_each_edit_undo_and_redo` compares the index with a scan after each step of an edit sequence on two corpus projects.
2. Zone damage (`pcb_zone_damage.rs`): borrows the item after the change (`Design::board_ref`) instead of cloning it (a deep copy of 11,500 children for U21), and skips the bounding box of a damage whose layers reach no copper (the same test as before, done first).
3. `Commit::modify_with` clones the item for the unchanged-comparison only when the comparison is asked for.
4. Toggle lock that unlocks a footprint: the children are found through an index built once (`Children`, first match in the order of `child_view`) instead of a linear search per child (11,500 × 11,500 on U21).
5. `Commit::touched` filters the pickers by document before it clones items: the wire hook skips board items and cloned them first.
6. The drag's courtyard query (`pcb_courtyard_conflicts.rs`): the moved copy of the moving footprint stays in the cache and moves by the difference of the offsets, instead of a fresh deep copy each frame. Only for distinct footprints without dimensions (whose `update` could round differently after two moves); otherwise the old path. The app calls a typed `Engine::courtyard_conflicts` (no JSON); the JSON query wraps it. Proof: the existing corpus test (cached against fresh engine, the same footprint at four offsets in a row) and `the_courtyard_shades_of_a_drag_on_jetson_equal_those_of_a_fresh_cache` (40 positions).
7. Net propagation with the later ratsnest: the removal of invalid net references runs on the ratsnest thread before the ratsnest rebuild (`StaleNetRefs`), not on the UI thread. It reads only the validity flags, which the propagation does not change, and every reader of the nets joins the thread first.
8. The cluster search (`algo.rs`, `collect_clusters`) runs in parallel: a lock-free union-find over the same edges that the breadth-first search walks finds the components; the roots are the first item of each component in the old root order; each root's breadth-first search runs on its own thread with the old serial (`first serial + position`) and the old item order inside the cluster; the sort by origin net is unchanged. Proof: `the_parallel_cluster_search_equals_the_sequential_search_after_each_edit_undo_and_redo` compares five searches (propagate, ratsnest, connectivity check, one net) with a copy of the old sequential search after each step on three corpus projects, and the ignored `..._on_jetson` does the same on jetson.
9. A footprint's pads enter the connectivity with their effective shapes built in parallel (`add_footprint_pads`), then added one by one in the old order.
10. `Commit::add` asks for the reader ids of the new items only (`reader_ids_among`) instead of building the sorted set of every id on the board.

Tried and reverted: the bounding boxes of zone damage in parallel. Median 5.7 ms, but tails up to 1.4 s while compilers ran beside.

## What remains

(in progress)
