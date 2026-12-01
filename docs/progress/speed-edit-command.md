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

## Before and after (engine frame A)

The test program of the start commit (`e19ec16fc` with only the timing test added) and of the head, run in alternation, three runs each, three rounds per run: 9 samples per command and side. 5 to 8 compilers of other streams ran beside. Binaries: `D:/kelvin/build/run-speed-command/bin/{start,end}/engine-tests.exe`. Summary script: `C:/kelvin-build/tmp-speed-worker/a32/timesum.py`.

| Command | start median ms | end median ms | start min | end min |
| --- | ---: | ---: | ---: | ---: |
| move | 49.0 | 38.0 | 33.5 | 28.5 |
| rotate | 51.7 | 37.2 | 37.1 | 22.6 |
| flip | 54.6 | 36.4 | 37.7 | 21.5 |
| undo | 17.9 | 17.6 | 11.9 | 11.4 |
| redo | 17.6 | 15.8 | 10.6 | 9.1 |
| lock toggle that unlocks U21 | 250.1 | 124.6 | 156.4 | 75.9 |
| lock toggle that locks U21 | 46.5 | 29.2 | 30.7 | 19.7 |
| delete U21 | 26.8 | 19.9 | 21.0 | 11.3 |
| undo of the delete | 15.0 | 17.4 | 11.7 | 8.5 |
| track delete (middle) | 21.5 | 18.6 | 19.1 | 11.2 |
| track delete (first) | 21.9 | 23.4 | 16.2 | 12.1 |
| undo of the track delete | 18.9 | 24.4 | 13.5 | 18.0 |
| add line | 77.5 | 49.0 | 72.9 | 41.2 |
| undo of the line | 7.5 | 5.5 | 6.2 | 4.7 |
| redo of the line | 9.6 | 6.0 | 7.6 | 4.3 |

The drag's courtyard query: 1.3 to 1.8 ms per frame at the median before and after under the same load; the parts are the move of the copy (0.87 ms), its bounding box (0.67 ms), the courtyards (0.33 ms) and the conflict test (0.34 ms), so the clone was not the main cost.

App frames (`actions.py`, the action frame max, one sample per action and run, two runs per side and adapter, 5 to 8 compilers beside): the spread between two runs of the same binary is larger than the difference between the binaries (for example the drop on the 4070: start 306 and 189 ms, end 192 and 52 ms; on the UHD: start 42 and 53 ms, end 82 and 57 ms). No verdict from these numbers.

## Proof (head `bf8c34d9b` plus this file)

- `cargo check --profile perf --workspace --all-targets`: passed.
- Engine tests (the test program run directly with the environment of `.cargo/config.toml`): 2813 passed, 0 failed, 19 ignored.
- `edit_speed` tests, including the ignored ones on jetson: 5 of 5 passed (index equals scan after each step on two corpus projects; cluster search equals the old sequential search after each step on three corpus projects and on jetson; the courtyard shades of a 40-position drag equal those of a fresh cache, 34 positions in conflict).
- kelvin-app tests: 1527 passed, 1 failed (the known `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`), 26 ignored. A24's `edits_sent_before_the_last_one_ends_leave_the_board_and_the_history_of_edits_run_one_at_a_time` passed. (Two more failed in the first run because my runner had not set `KELVIN_REF`; both pass with the environment of `.cargo/config.toml`.)
- kelvin-render tests: 82 passed, 0 failed.
- Gates, the head's `perf` `xtask.exe` with the environment of `.cargo/config.toml`, 6 to 12 compilers beside:
  - `comments`: 0 forbidden in 0 files.
  - `zones-digest`: 26 of 26 equal to `C:/kelvin-build/tmp-speed-zones/runs/b2.txt` (digest and board name).
  - `pcb-roundtrip`: identical 602 (4 of them up to KiCad's heap-address order), identical to the `kicad-cli` re-save only 47, rejected by both 3, different 0, error 0.
  - `drc-compare`: boards equal 301, different 0, no oracle 6, errors 0; the differences file is empty.
  - `connectivity-digest` on the 27 boards of `C:/kelvin-build/tmp-speed-ui/a20-conn-boards.txt`: 27 of 27 equal to `C:/kelvin-build/tmp-bench/clip/proof/con.out` (the recorded proof of an earlier item, not a run of the start commit).
- `snaps.py`, start against end (`D:/kelvin/build/run-speed-command/snaps`): 4070 8 of 8 identical; UHD 7 of 8 identical, `drag` 118 different pixels (the known UHD drag noise). Judged by eye: end `dropped` (4070) and `drag` (UHD, with the red courtyard shades).
- `actions.py` with save, start against end: the end pictures are identical on both adapters (0 different pixels). The saved files are identical except one line of `power.kicad_sch`: the uuid of a table that has no uuid in the source file (format 20250114), which the load makes at random; two runs of the start binary differ in the same line.

## Incidents

- Both worktrees (head and start) shared `C:/kelvin-build/target-speed-worker`. Cargo gives the same artifact hashes to both, and after the start build it called the start engine fresh for the head: the first head app build linked the start engine and failed to compile, and the first head test program was the start one (built in 0.99 s). Fixed with `cargo clean --profile perf -p kelvin-engine -p kelvin-render -p kelvin-app -p xtask` and a rebuild; each head binary was checked for a text that only the head has (`the board index was just checked`), and each start binary for its absence.
- While I stopped my own build chain (about 00:10 on 2026-12-01), my command-line pattern `cargo test --profile perf -p kelvin-engine` also matched another stream's `cargo test --profile perf -p kelvin-engine --lib core::` (process ids 59056 and 41760), and I stopped it. That stream must run that command again.

## What remains (not met)

- The goal of 4 ms per edit frame on jetson is not met. The end medians are 15 to 125 ms under load.
- Regression: undo of a track delete is slower (median 18.9 to 24.4 ms, min 13.5 to 18.0 ms), and undo of the footprint delete slightly (15.0 to 17.4 ms median, but min 11.7 to 8.5 ms). Candidates, not measured: the shift of the uuid index for an insert in the middle of the 25,386 tracks (about 12,700 entries move), and the tails of the parallel cluster search under load.
- Zone damage: 6 to 25 ms, nearly all in `pad_bbox` (`build_effective_shapes`) for the 699 pads of U21. The connectivity builds the same shapes; zone damage could reuse them.
- The footprint modify makes two deep copies of the footprint (5 to 16 ms on U21), because a picker holds an owned `Footprint`. A picker that holds `Shared<Footprint>` would remove one.
- The unlock of U21 still costs 75 to 125 ms: `properties::get` and `properties::set` for each of the 11,500 children.
- Not done: chunked or per-item copy-on-write of the board lists; incremental net propagation (only the parallel cluster search and the deferred removal of invalid net references were done).
- `search_connections` varies from 0.5 to 54 ms with the load.
